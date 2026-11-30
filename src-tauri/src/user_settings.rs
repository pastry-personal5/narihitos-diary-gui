//! Client-owned user preferences in `user_settings.json` (see docs/architecture/user-settings.md).
//! The server never reads this file. Nothing here logs or returns section contents or paths.
use diary_logging::private_fs::{FsError, PrivateDir};
use serde::{Deserialize, Serialize, de};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    sync::Mutex,
};

mod keybindings;
mod locale;
pub use locale::canonical_tag;

const FILE: &str = "user_settings.json";
// Older clients stage into user_settings.json.tmp without taking the lock.
const TEMP: &str = "user_settings.json.v2.tmp";
const LOCK: &str = "user_settings.json.lock";
const MAX_BYTES: usize = 256 * 1024;
const SECTIONS: [&str; 5] = [
    "keybindings",
    "writing",
    "generation",
    "status_line",
    "agent_progress",
];

/// Per-profile display preferences. An absent alias means enabled.
pub type AgentProgress = BTreeMap<String, bool>;
pub fn agent_progress(value: &Value) -> Option<AgentProgress> {
    let map = value.as_object().filter(|m| m.len() <= 512)?;
    map.iter()
        .map(|(alias, enabled)| {
            if alias.is_empty()
                || alias.len() > 64
                || !alias
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return None;
            }
            Some((alias.clone(), enabled.as_bool()?))
        })
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StatusLine {
    pub generate_ready: bool,
    pub paragraph_review_ready: bool,
    pub chat_ready: bool,
}
impl Default for StatusLine {
    fn default() -> Self {
        Self {
            generate_ready: true,
            paragraph_review_ready: true,
            chat_ready: true,
        }
    }
}
pub fn status_line(value: &Value) -> Option<StatusLine> {
    serde_json::from_value(value.clone()).ok()
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Updated,
    Failed,
    Uncertain,
}
/// The session's latest conversion of a version 1 file. `id` grows with each new result.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Migration {
    pub id: u32,
    pub outcome: Outcome,
}
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub section: &'static str,
    pub code: &'static str,
}
#[derive(Serialize, Clone, Debug)]
pub struct Snapshot {
    pub revision: String,
    pub read_only: bool,
    /// True when an explicit `Recover` can replace the file (invalid or newer schema).
    pub recoverable: bool,
    pub warnings: Vec<Warning>,
    pub writing_locale: Option<String>,
    pub generation_count: u8,
    pub status_line: StatusLine,
    pub agent_progress: AgentProgress,
    /// Stored overrides, verbatim (unknown and invalid entries included).
    pub keybindings: Value,
    /// Defaults merged with valid, conflict-free overrides, one list per registry action.
    pub effective_keybindings: Value,
    pub keybinding_issues: Vec<keybindings::Issue>,
    pub migration: Option<Migration>,
}
pub enum Change {
    /// A user-chosen language tag (validated and canonicalised here).
    Writing(String),
    /// Explicit replacement of the generation section, including an invalid saved section.
    Generation(u8),
    StatusLine(StatusLine),
    AgentProgress(AgentProgress),
    /// First run: store the first valid tag of the system's preferred list, only if none is saved.
    InitWriting(Vec<String>),
    /// `{"set": {id: [shortcut..] | null}}` or `{"reset_all": true}`; see `keybindings::apply`.
    Keybindings(Value),
    /// Back the original up privately, then replace an invalid or newer-schema file with defaults.
    Recover,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Conflict,
    ReadOnly,
    FileInvalid,
    Invalid,
    Unresolved,
    /// The write may or may not have been published: reload before the next update.
    Uncertain,
    Unavailable,
}
impl Error {
    pub fn code(self) -> &'static str {
        match self {
            Self::Conflict => "conflict",
            Self::ReadOnly => "read_only",
            Self::FileInvalid => "file_invalid",
            Self::Invalid => "invalid_input",
            Self::Unresolved => "language_unresolved",
            Self::Uncertain => "uncertain",
            Self::Unavailable => "unavailable",
        }
    }
}

enum Disk {
    Missing,
    Valid(Map<String, Value>),
    Invalid,
    Newer,
    Unsafe,
}
struct Observed {
    revision: String,
    disk: Disk,
    /// Original bytes of a valid version 1 file. `disk` holds its converted sections.
    v1_source: Option<Vec<u8>>,
}
impl Observed {
    fn missing() -> Self {
        Self {
            revision: "missing".into(),
            disk: Disk::Missing,
            v1_source: None,
        }
    }

    fn unsafe_location() -> Self {
        Self {
            revision: "unsafe".into(),
            disk: Disk::Unsafe,
            v1_source: None,
        }
    }
}

/// Top-level object that refuses duplicate keys.
struct Top(Vec<(String, Value)>);
impl<'de> Deserialize<'de> for Top {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> de::Visitor<'de> for V {
            type Value = Top;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut m: A) -> Result<Top, A::Error> {
                let mut items: Vec<(String, Value)> = Vec::new();
                while let Some((k, v)) = m.next_entry::<String, Value>()? {
                    if items.iter().any(|(seen, _)| *seen == k) {
                        return Err(de::Error::custom("duplicate key"));
                    }
                    items.push((k, v));
                }
                Ok(Top(items))
            }
        }
        d.deserialize_map(V)
    }
}

/// Renames the saved names that changed after version 1. Other data stays as saved.
fn convert_v1(map: &mut Map<String, Value>) {
    if let Some(section) = map.get_mut("status_line").and_then(Value::as_object_mut)
        && section.len() == 3
        && ["generate_ready", "review_ready", "chat_ready"]
            .iter()
            .all(|key| section.get(*key).is_some_and(Value::is_boolean))
        && let Some(value) = section.remove("review_ready")
    {
        section.insert("paragraph_review_ready".into(), value);
    }
    if map.get("keybindings").and_then(valid_keybindings).is_some()
        && let Some(section) = map.get_mut("keybindings").and_then(Value::as_object_mut)
        && let Some(value) = section.remove("ai.activity.open")
    {
        // If both names are saved, the new one wins.
        section.entry("activities.open").or_insert(value);
    }
}
/// The file's contents, and whether it is a valid version 1 file (already converted here).
fn parse(bytes: &[u8]) -> (Disk, bool) {
    if bytes.len() > MAX_BYTES {
        return (Disk::Invalid, false);
    }
    let Ok(Top(items)) = serde_json::from_slice::<Top>(bytes) else {
        return (Disk::Invalid, false);
    };
    let version = items.iter().find(|(k, _)| k == "schema_version");
    let v1 = match version.map(|(_, v)| v.as_u64()) {
        Some(Some(1)) => true,
        Some(Some(2)) => false,
        Some(Some(n)) if n > 2 => return (Disk::Newer, false),
        _ => return (Disk::Invalid, false),
    };
    let mut map = Map::new();
    for (k, v) in items {
        if k == "schema_version" {
            continue;
        }
        if !SECTIONS.contains(&k.as_str()) {
            return (Disk::Invalid, false);
        }
        map.insert(k, v);
    }
    if v1 {
        convert_v1(&mut map);
    }
    (Disk::Valid(map), v1)
}
fn encode(map: Map<String, Value>) -> Result<Vec<u8>, Error> {
    let mut object = Map::new();
    object.insert("schema_version".into(), json!(2));
    object.extend(map);
    let object = Value::Object(object);
    let mut bytes = serde_json::to_vec_pretty(&object).map_err(|_| Error::Invalid)?;
    bytes.push(b'\n');
    if bytes.len() > MAX_BYTES {
        bytes = serde_json::to_vec(&object).map_err(|_| Error::Invalid)?;
    }
    if bytes.len() > MAX_BYTES {
        return Err(Error::Invalid);
    }
    Ok(bytes)
}
fn valid_writing(v: &Value) -> Option<String> {
    let object = v.as_object().filter(|o| o.len() == 1)?;
    canonical_tag(object.get("locale")?.as_str()?)
}
pub fn generation_count(v: &Value) -> Option<u8> {
    let object = v.as_object().filter(|o| o.len() == 1)?;
    let count = object.get("count")?.as_u64()?;
    (1..=5).contains(&count).then_some(count as u8)
}
fn valid_keybindings(v: &Value) -> Option<&Map<String, Value>> {
    v.as_object().filter(|o| o.len() <= 512)
}
fn revision(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn snapshot_of(r: &Observed, migration: Option<Migration>) -> Snapshot {
    let warn = |section, code| Warning { section, code };
    let mut s = Snapshot {
        revision: r.revision.clone(),
        read_only: false,
        recoverable: false,
        warnings: Vec::new(),
        writing_locale: None,
        generation_count: 3,
        status_line: StatusLine::default(),
        agent_progress: AgentProgress::new(),
        keybindings: json!({}),
        effective_keybindings: Value::Null,
        keybinding_issues: Vec::new(),
        migration,
    };
    let mut overrides = Map::new();
    match &r.disk {
        Disk::Missing => {}
        Disk::Invalid => {
            s.recoverable = true;
            s.warnings.push(warn("file", "file_invalid"));
        }
        Disk::Newer => {
            s.read_only = true;
            s.recoverable = true;
            s.warnings.push(warn("file", "newer_schema"));
        }
        Disk::Unsafe => {
            s.read_only = true;
            s.warnings.push(warn("file", "location_unsafe"));
        }
        Disk::Valid(map) => {
            if let Some(v) = map.get("writing") {
                match valid_writing(v) {
                    Some(tag) => s.writing_locale = Some(tag),
                    None => s.warnings.push(warn("writing", "section_invalid")),
                }
            }
            if let Some(v) = map.get("agent_progress") {
                match agent_progress(v) {
                    Some(value) => s.agent_progress = value,
                    None => s.warnings.push(warn("agent_progress", "section_invalid")),
                }
            }
            if let Some(v) = map.get("status_line") {
                match status_line(v) {
                    Some(value) => s.status_line = value,
                    None => s.warnings.push(warn("status_line", "section_invalid")),
                }
            }
            if let Some(v) = map.get("generation") {
                match generation_count(v) {
                    Some(count) => s.generation_count = count,
                    None => s.warnings.push(warn("generation", "section_invalid")),
                }
            }
            if let Some(v) = map.get("keybindings") {
                if let Some(o) = valid_keybindings(v) {
                    s.keybindings = v.clone();
                    overrides = o.clone();
                } else {
                    s.warnings.push(warn("keybindings", "section_invalid"));
                }
            }
        }
    }
    let (effective, issues) = keybindings::effective(&overrides);
    s.effective_keybindings = Value::Object(effective);
    s.keybinding_issues = issues;
    s
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    None,
    Backup,
    /// Another program edits the file after the replacement has been staged.
    ExternalEdit(&'static str),
    BeforeRename,
    AfterRename,
}
struct Inner {
    uncertain: bool,
    migration: Option<Migration>,
    #[cfg(test)]
    fault: Fault,
}
impl Inner {
    fn record(&mut self, outcome: Outcome) {
        let id = self.migration.map_or(1, |m| m.id + 1);
        self.migration = Some(Migration { id, outcome });
    }
}
pub struct Store {
    dir: PathBuf,
    inner: Mutex<Inner>,
}
impl Store {
    /// `dir` is the absolute app config directory; it is created 0700 on the first write.
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            inner: Mutex::new(Inner {
                uncertain: false,
                migration: None,
                #[cfg(test)]
                fault: Fault::None,
            }),
        }
    }
    #[cfg(test)]
    pub(crate) fn set_fault(&self, fault: Fault) {
        self.inner.lock().expect("settings state poisoned").fault = fault;
    }

    fn read(&self) -> Observed {
        match std::fs::symlink_metadata(&self.dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Observed::missing(),
            Err(_) => return Observed::unsafe_location(),
            Ok(_) => {}
        }
        match PrivateDir::open(&self.dir) {
            Ok(dir) => Self::read_from(&dir),
            Err(_) => Observed::unsafe_location(),
        }
    }

    fn read_from(dir: &PrivateDir) -> Observed {
        match dir.list() {
            Ok(names) if names.iter().any(|n| n == FILE) => {}
            Ok(_) => return Observed::missing(),
            Err(_) => return Observed::unsafe_location(),
        }
        let Ok(file) = dir.read(FILE) else {
            return Observed::unsafe_location();
        };
        let mut bytes = Vec::new();
        if file
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .is_err()
        {
            return Observed::unsafe_location();
        }
        let (disk, v1) = parse(&bytes);
        Observed {
            revision: revision(&bytes),
            disk,
            v1_source: v1.then_some(bytes),
        }
    }

    /// The effective settings. Also clears an earlier uncertain write: this is the reload.
    pub fn snapshot(&self) -> Snapshot {
        let mut inner = self.inner.lock().expect("settings state poisoned");
        inner.uncertain = false;
        snapshot_of(&self.read(), inner.migration)
    }

    /// Converts a valid version 1 file at startup. `None` means there was nothing to convert.
    /// After a failure, the converted settings still apply and the next save tries again.
    pub fn migrate(&self) -> Option<Result<(), Error>> {
        let mut inner = self.inner.lock().expect("settings state poisoned");
        let current = self.read();
        let Disk::Valid(map) = &current.disk else {
            return None;
        };
        current.v1_source.as_ref()?;
        let result = self
            .write(&mut inner, &current, map.clone(), false)
            .map(|_| ());
        if result.is_err_and(|e| e != Error::Uncertain) {
            inner.record(Outcome::Failed);
        }
        Some(result)
    }

    pub fn update(&self, expected: &str, change: Change) -> Result<Snapshot, Error> {
        let mut inner = self.inner.lock().expect("settings state poisoned");
        if inner.uncertain {
            return Err(Error::Uncertain);
        }
        let current = self.read();
        if current.revision != expected {
            return Err(Error::Conflict);
        }
        let recover = matches!(change, Change::Recover);
        let mut map = match (&change, &current.disk) {
            (_, Disk::Unsafe) => return Err(Error::Unavailable),
            (Change::Recover, Disk::Invalid | Disk::Newer) => Map::new(),
            (Change::Recover, _) => return Err(Error::Invalid),
            (_, Disk::Newer) => return Err(Error::ReadOnly),
            (_, Disk::Invalid) => return Err(Error::FileInvalid),
            (_, Disk::Missing) => Map::new(),
            (_, Disk::Valid(map)) => map.clone(),
        };
        match change {
            Change::Recover => {}
            Change::AgentProgress(value) => {
                let value = json!(value);
                agent_progress(&value).ok_or(Error::Invalid)?;
                map.insert("agent_progress".into(), value);
            }
            Change::StatusLine(value) => {
                map.insert("status_line".into(), json!(value));
            }
            Change::Generation(count) => {
                if !(1..=5).contains(&count) {
                    return Err(Error::Invalid);
                }
                map.insert("generation".into(), json!({ "count": count }));
            }
            Change::Writing(raw) => {
                let tag = canonical_tag(&raw).ok_or(Error::Invalid)?;
                map.insert("writing".into(), json!({ "locale": tag }));
            }
            Change::InitWriting(preferred) => {
                // Any saved section, even an invalid one, is the user's data: never replace it.
                if map.contains_key("writing") {
                    return Ok(snapshot_of(&current, inner.migration));
                }
                let tag = preferred
                    .iter()
                    .take(32)
                    .find_map(|p| canonical_tag(p))
                    .ok_or(Error::Unresolved)?;
                map.insert("writing".into(), json!({ "locale": tag }));
            }
            Change::Keybindings(value) => {
                let mut corrupt = false;
                let stored = match map.get("keybindings") {
                    None => Map::new(),
                    // Only Reset all may replace a corrupt (non-object) section.
                    Some(v) => valid_keybindings(v).cloned().unwrap_or_else(|| {
                        corrupt = true;
                        Map::new()
                    }),
                };
                if corrupt && value.get("reset_all").is_none() {
                    return Err(Error::Invalid);
                }
                let next = keybindings::apply(&stored, &value).ok_or(Error::Invalid)?;
                map.insert("keybindings".into(), Value::Object(next));
            }
        }
        let saved = self.write(&mut inner, &current, map, recover)?;
        // Read back what is on disk; memory never runs ahead of a confirmed publication.
        Ok(snapshot_of(&saved, inner.migration))
    }

    /// Every save ends here, so a version 1 file is never replaced without a backup.
    fn write(
        &self,
        inner: &mut Inner,
        current: &Observed,
        map: Map<String, Value>,
        recover: bool,
    ) -> Result<Observed, Error> {
        let bytes = encode(map)?;
        let dir = self.open_for_write()?;
        // Keep a stable lock file across renames and hold the lock through readback.
        let _lock = dir.lock(LOCK).map_err(|error| match error {
            FsError::Busy => Error::Conflict,
            _ => Error::Unavailable,
        })?;
        if Self::read_from(&dir).revision != current.revision {
            return Err(Error::Conflict);
        }
        if let Some(original) = &current.v1_source {
            #[cfg(test)]
            if inner.fault == Fault::Backup {
                return Err(Error::Unavailable);
            }
            Self::backup(&dir, original.as_slice())?;
        } else if recover {
            let original = dir.read(FILE).map_err(|_| Error::Unavailable)?;
            Self::backup(&dir, original)?;
        }
        let result = self.publish(inner, &dir, &current.revision, &bytes);
        if current.v1_source.is_some() {
            match result {
                Ok(()) => inner.record(Outcome::Updated),
                Err(Error::Uncertain) => inner.record(Outcome::Uncertain),
                Err(_) => {}
            }
        }
        result.map(|()| Self::read_from(&dir))
    }

    fn open_for_write(&self) -> Result<PrivateDir, Error> {
        if !self.dir.is_dir() {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&self.dir)
                .map_err(|_| Error::Unavailable)?;
        }
        PrivateDir::open(&self.dir).map_err(|_| Error::Unavailable)
    }
    fn backup(dir: &PrivateDir, mut source: impl Read) -> Result<(), Error> {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        for n in 0..100 {
            let name = format!("{FILE}.bak-{secs}-{n}");
            if let Ok(mut target) = dir.create(&name) {
                std::io::copy(&mut source, &mut target).map_err(|_| Error::Unavailable)?;
                target.sync_all().map_err(|_| Error::Unavailable)?;
                return dir.sync().map_err(|_| Error::Unavailable);
            }
        }
        Err(Error::Unavailable)
    }
    fn publish(
        &self,
        inner: &mut Inner,
        dir: &PrivateDir,
        expected: &str,
        bytes: &[u8],
    ) -> Result<(), Error> {
        let _ = dir.remove(TEMP);
        let abandon = |error| {
            let _ = dir.remove(TEMP);
            error
        };
        let mut file = dir.create(TEMP).map_err(|_| Error::Unavailable)?;
        if file.write_all(bytes).is_err() || file.sync_all().is_err() {
            return Err(abandon(Error::Unavailable));
        }
        #[cfg(test)]
        if inner.fault == Fault::BeforeRename {
            return Err(abandon(Error::Unavailable));
        }
        #[cfg(test)]
        if let Fault::ExternalEdit(text) = inner.fault {
            std::fs::write(self.dir.join(FILE), text).expect("external edit");
        }
        if self.read().revision != expected {
            return Err(abandon(Error::Conflict));
        }
        if dir.rename(TEMP, FILE, false).is_err() {
            return Err(abandon(Error::Unavailable));
        }
        #[cfg(test)]
        let forced = inner.fault == Fault::AfterRename;
        #[cfg(not(test))]
        let forced = false;
        if forced || dir.sync().is_err() {
            inner.uncertain = true;
            return Err(Error::Uncertain);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
