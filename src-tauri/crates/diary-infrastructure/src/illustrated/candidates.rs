//! Private candidate manifests share the Illustrated publication lock and filesystem primitives.
use super::*;
use diary_application::illustrated::{
    Candidate, CandidateSet, CandidateSlot, Candidates, RenderTask,
};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    generation: u64,
    schema: u8,
    entry: String,
    published: bool,
    slots: Vec<Slot>,
    requests: Vec<String>,
    cursor: usize,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Slot {
    alt: String,
    candidates: Vec<Image>,
    pick: Option<String>,
    owed: usize,
    pending: usize,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Image {
    id: String,
    seed: u32,
}
const MANIFEST_BYTES: u64 = 6 * 1024 * 1024;
impl Store {
    fn candidates_root(&self) -> PathBuf {
        self.root.join(".diary/illustrated-candidates")
    }
    fn candidate_dir(&self, date: DiaryDate) -> PathBuf {
        self.candidates_root().join(date.to_string())
    }
    fn manifest(&self, date: DiaryDate) -> Result<Option<(Manifest, Entry)>, Error> {
        let dir = self.candidate_dir(date);
        match std::fs::symlink_metadata(&dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Ok(m) if m.is_dir() => (),
            _ => return Err(Error::Storage),
        }
        let Some(b) = io(fs::read_bounded(&dir.join("manifest.json"), MANIFEST_BYTES))? else {
            return Ok(None);
        };
        let m: Manifest = serde_json::from_slice(&b.bytes).map_err(|_| Error::Storage)?;
        let e = Entry::parse(m.entry.as_bytes(), date).map_err(|_| Error::Storage)?;
        if m.schema != 1
            || m.slots.len() != e.photos.len()
            || m.cursor >= m.slots.len()
            || m.generation == 0
            || m.requests.len() > 1024
            || m.slots.iter().any(|s| {
                s.candidates.len() + s.owed + s.pending > 24
                    || s.candidates.iter().any(|c| !valid_uuid(&c.id))
                    || s.pick
                        .as_ref()
                        .is_some_and(|id| !s.candidates.iter().any(|c| &c.id == id))
            })
        {
            return Err(Error::Storage);
        }
        Ok(Some((m, e)))
    }
    fn require_set(&self, date: DiaryDate, id: &str) -> Result<(Manifest, Entry), Error> {
        self.manifest(date)?
            .filter(|(m, e)| e.id == id && !m.published)
            .ok_or(Error::NotFound)
    }
    fn write_manifest(&self, date: DiaryDate, m: &Manifest) -> Result<(), Error> {
        let dir = self.candidate_dir(date);
        let bytes = serde_json::to_vec(m).map_err(|_| Error::Storage)?;
        if bytes.len() as u64 > MANIFEST_BYTES {
            return Err(Error::Invalid);
        }
        let tmp = dir.join("manifest.tmp");
        io(fs::remove(&tmp))?;
        io(fs::create_new(&tmp, &bytes))?;
        io(fs::sync_file(&tmp))?;
        io(fs::rename_replace(&tmp, &dir.join("manifest.json")))?;
        io(fs::sync_path(&dir))
    }
    fn remove_set(&self, date: DiaryDate) -> Result<(), Error> {
        io(std::fs::remove_dir_all(self.candidate_dir(date)))?;
        io(fs::sync_path(&self.candidates_root()))
    }
    pub(super) fn recover_candidates(&self) -> Result<(), Error> {
        io(fs::ensure_dirs(
            &self.root,
            &[".diary", "illustrated-candidates"],
        ))?;
        for item in io(std::fs::read_dir(self.candidates_root()))? {
            let item = io(item)?;
            if hidden(&item) {
                continue;
            }
            if !io(item.file_type())?.is_dir() {
                return Err(Error::Storage);
            }
            let date =
                DiaryDate::parse(&item.file_name().to_string_lossy()).ok_or(Error::Storage)?;
            let Some((mut m, e)) = self.manifest(date)? else {
                self.remove_set(date)?;
                continue;
            };
            if m.published
                || self
                    .load(date)?
                    .is_some_and(|published| published.id == e.id)
            {
                self.remove_set(date)?;
                continue;
            }
            for child in io(std::fs::read_dir(item.path()))? {
                let child = io(child)?;
                if !io(child.file_type())?.is_file() {
                    return Err(Error::Storage);
                }
                let name = child.file_name().to_string_lossy().into_owned();
                if name == "manifest.json" {
                    continue;
                }
                let known = m.slots.iter().enumerate().any(|(i, s)| {
                    s.candidates
                        .iter()
                        .any(|c| name == format!("{:02}-{}.png", i + 1, c.id))
                });
                if !known {
                    io(fs::remove(&child.path()))?;
                }
            }
            m.generation = m.generation.checked_add(1).ok_or(Error::Storage)?;
            for slot in &mut m.slots {
                slot.owed = 0;
                slot.pending = 0;
            }
            self.write_manifest(date, &m)?;
        }
        Ok(())
    }
}
impl Candidates for Store {
    fn dates(&self) -> Result<Vec<DiaryDate>, Error> {
        let _gate = self.gate.lock().unwrap();
        let mut dates = Vec::new();
        for item in io(std::fs::read_dir(self.candidates_root()))? {
            let item = io(item)?;
            if hidden(&item) {
                continue;
            }
            if !io(item.file_type())?.is_dir() {
                return Err(Error::Storage);
            }
            let date =
                DiaryDate::parse(&item.file_name().to_string_lossy()).ok_or(Error::Storage)?;
            if self.manifest(date)?.is_some_and(|(m, _)| !m.published) {
                dates.push(date);
            }
        }
        dates.sort();
        Ok(dates)
    }
    fn get(&self, date: DiaryDate) -> Result<Option<CandidateSet>, Error> {
        let _gate = self.gate.lock().unwrap();
        let Some((m, entry)) = self.manifest(date)? else {
            return Ok(None);
        };
        if m.published {
            return Ok(None);
        }
        let mut bytes = 0;
        for (i, s) in m.slots.iter().enumerate() {
            for c in &s.candidates {
                let p = self
                    .candidate_dir(date)
                    .join(format!("{:02}-{}.png", i + 1, c.id));
                let metadata = io(std::fs::symlink_metadata(p))?;
                if !metadata.is_file() {
                    return Err(Error::Storage);
                }
                bytes += metadata.len();
            }
        }
        Ok(Some(CandidateSet {
            entry,
            bytes,
            slots: m
                .slots
                .into_iter()
                .map(|s| CandidateSlot {
                    alt: s.alt,
                    candidates: s
                        .candidates
                        .into_iter()
                        .map(|c| Candidate {
                            id: c.id,
                            seed: c.seed,
                        })
                        .collect(),
                    pick: s.pick,
                    owed: s.owed,
                    pending: s.pending,
                })
                .collect(),
        }))
    }
    fn create(&self, entry: Entry, alts: Vec<String>, count: usize) -> Result<(), Error> {
        let _gate = self.gate.lock().unwrap();
        if self.manifest(entry.date)?.is_some() {
            return Err(Error::Busy);
        }
        if !(1..=12).contains(&count) || alts.len() != entry.photos.len() {
            return Err(Error::Invalid);
        }
        let text = String::from_utf8(entry.render().map_err(|_| Error::Invalid)?)
            .map_err(|_| Error::Invalid)?;
        io(fs::ensure_dirs(
            &self.candidates_root(),
            &[&entry.date.to_string()],
        ))?;
        self.write_manifest(
            entry.date,
            &Manifest {
                generation: 1,
                schema: 1,
                entry: text,
                published: false,
                requests: vec![],
                cursor: 0,
                slots: alts
                    .into_iter()
                    .map(|alt| Slot {
                        alt,
                        candidates: vec![],
                        pick: None,
                        owed: count,
                        pending: 0,
                    })
                    .collect(),
            },
        )
    }
    fn next(&self) -> Result<Option<RenderTask>, Error> {
        let _gate = self.gate.lock().unwrap();
        for item in io(std::fs::read_dir(self.candidates_root()))? {
            let item = io(item)?;
            if hidden(&item) {
                continue;
            }
            let date =
                DiaryDate::parse(&item.file_name().to_string_lossy()).ok_or(Error::Storage)?;
            let Some((mut m, e)) = self.manifest(date)? else {
                continue;
            };
            if m.published {
                continue;
            }
            let n = m.slots.len();
            if let Some(i) = (0..n)
                .map(|offset| (m.cursor + offset) % n)
                .find(|i| m.slots[*i].owed > 0)
            {
                m.slots[i].owed -= 1;
                m.slots[i].pending += 1;
                m.cursor = (i + 1) % n;
                self.write_manifest(date, &m)?;
                return Ok(Some(RenderTask {
                    generation: m.generation,
                    date,
                    set_id: e.id,
                    slot: i,
                    engine: e.image_engine,
                    prompt: e.photos[i].prompt.clone(),
                }));
            }
        }
        Ok(None)
    }
    fn defer(&self, task: &RenderTask) -> Result<(), Error> {
        let _gate = self.gate.lock().unwrap();
        let (mut m, _) = self.require_set(task.date, &task.set_id)?;
        if m.generation != task.generation {
            return Err(Error::NotFound);
        }
        let slot = m.slots.get_mut(task.slot).ok_or(Error::Invalid)?;
        if slot.pending == 0 {
            return Err(Error::Invalid);
        }
        slot.pending -= 1;
        slot.owed += 1;
        self.write_manifest(task.date, &m)
    }
    fn completed(&self, task: &RenderTask, image: Option<(&str, u32, &Path)>) -> Result<(), Error> {
        let _gate = self.gate.lock().unwrap();
        let (mut m, _) = self.require_set(task.date, &task.set_id)?;
        if task.generation != m.generation {
            return Err(Error::NotFound);
        }
        let s = m.slots.get_mut(task.slot).ok_or(Error::Invalid)?;
        s.pending = s.pending.saturating_sub(1);
        if let Some((id, seed, path)) = image {
            if !valid_uuid(id) || s.candidates.len() >= 24 {
                return Err(Error::Invalid);
            }
            let bytes = io(fs::read_bounded(path, 32 * 1024 * 1024))?
                .ok_or(Error::Storage)?
                .bytes;
            if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err(Error::Invalid);
            }
            let target = self
                .candidate_dir(task.date)
                .join(format!("{:02}-{id}.png", task.slot + 1));
            io(fs::create_new(&target, &bytes))?;
            io(fs::sync_file(&target))?;
            io(fs::sync_path(&self.candidate_dir(task.date)))?;
            s.candidates.push(Image {
                id: id.into(),
                seed,
            });
        }
        self.write_manifest(task.date, &m)
    }
    fn reroll(
        &self,
        date: DiaryDate,
        set: &str,
        slot: usize,
        count: usize,
        request: &str,
    ) -> Result<(), Error> {
        let _gate = self.gate.lock().unwrap();
        let (mut m, _) = self.require_set(date, set)?;
        if m.requests.iter().any(|id| id == request) {
            return Ok(());
        }
        let s = m.slots.get_mut(slot).ok_or(Error::Invalid)?;
        if !(1..=12).contains(&count)
            || s.candidates.len() + s.owed + s.pending + count > 24
            || m.requests.len() >= 1024
        {
            return Err(Error::Invalid);
        }
        s.owed += count;
        m.requests.push(request.into());
        self.write_manifest(date, &m)
    }
    fn pick(&self, date: DiaryDate, set: &str, slot: usize, candidate: &str) -> Result<(), Error> {
        let _gate = self.gate.lock().unwrap();
        let (mut m, _) = self.require_set(date, set)?;
        let s = m.slots.get_mut(slot).ok_or(Error::Invalid)?;
        if !s.candidates.iter().any(|c| c.id == candidate) {
            return Err(Error::NotFound);
        }
        s.pick = Some(candidate.into());
        self.write_manifest(date, &m)
    }
    fn photo(
        &self,
        date: DiaryDate,
        set: &str,
        slot: usize,
        candidate: &str,
    ) -> Result<Vec<u8>, Error> {
        let _gate = self.gate.lock().unwrap();
        let (m, _) = self.require_set(date, set)?;
        if !m
            .slots
            .get(slot)
            .is_some_and(|s| s.candidates.iter().any(|c| c.id == candidate))
        {
            return Err(Error::NotFound);
        }
        io(fs::read_bounded(
            &self
                .candidate_dir(date)
                .join(format!("{:02}-{candidate}.png", slot + 1)),
            32 * 1024 * 1024,
        ))?
        .map(|b| b.bytes)
        .ok_or(Error::NotFound)
    }
    fn publish(&self, date: DiaryDate, set: &str) -> Result<(), Error> {
        let mut ready = self.gate.lock().unwrap();
        if !*ready {
            return Err(Error::Unavailable);
        }
        if self.load(date)?.is_some_and(|entry| entry.id == set) {
            return Ok(());
        }
        let (mut m, mut entry) = self.require_set(date, set)?;
        let mut paths = vec![];
        for (i, s) in m.slots.iter().enumerate() {
            let pick = s
                .pick
                .as_ref()
                .and_then(|id| s.candidates.iter().find(|c| &c.id == id))
                .ok_or(Error::Invalid)?;
            entry.photos[i].seed = pick.seed;
            paths.push(
                self.candidate_dir(date)
                    .join(format!("{:02}-{}.png", i + 1, pick.id)),
            );
        }
        self.validate_existing(date)?;
        let result = self.transaction(date, Some((&entry, &paths)), &CancelToken::default());
        if result.is_err() {
            *ready = false;
            return result;
        }
        m.published = true;
        self.write_manifest(date, &m)?;
        self.remove_set(date)
    }
    fn discard(&self, date: DiaryDate, set: &str) -> Result<(), Error> {
        let _gate = self.gate.lock().unwrap();
        self.require_set(date, set)?;
        self.remove_set(date)
    }
    fn drop_waiting(&self) -> Result<(), Error> {
        let _gate = self.gate.lock().unwrap();
        for item in io(std::fs::read_dir(self.candidates_root()))? {
            let item = io(item)?;
            if hidden(&item) {
                continue;
            }
            let date =
                DiaryDate::parse(&item.file_name().to_string_lossy()).ok_or(Error::Storage)?;
            if let Some((mut m, _)) = self.manifest(date)? {
                m.generation = m.generation.checked_add(1).ok_or(Error::Storage)?;
                for s in &mut m.slots {
                    s.owed = 0;
                    s.pending = 0;
                }
                self.write_manifest(date, &m)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{NEW, OLD, entry};
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    fn setup() -> (tempfile::TempDir, Store, Entry) {
        let t = tempfile::tempdir().unwrap();
        let s = Store::open(t.path().into()).unwrap();
        let e = entry(OLD);
        (t, s, e)
    }
    // M40 B03: a cancelled render (completed without an image) is not owed again, so the
    // top-up never re-admits it; the set's remaining owed renders still come next.
    #[test]
    fn a_cancelled_render_is_never_handed_out_again() {
        let (_t, s, e) = setup();
        Candidates::create(&s, e.clone(), vec!["walk".into()], 2).unwrap();
        let first = Candidates::next(&s).unwrap().unwrap();
        Candidates::completed(&s, &first, None).unwrap();
        let second = Candidates::next(&s).unwrap().unwrap();
        assert_eq!(second.slot, first.slot, "the other owed render of the slot");
        Candidates::completed(&s, &second, None).unwrap();
        assert!(Candidates::next(&s).unwrap().is_none());
        let slot = &Candidates::get(&s, e.date).unwrap().unwrap().slots[0];
        assert_eq!((slot.owed, slot.pending), (0, 0));
    }
    #[test]
    fn candidates_reroll_pick_publish_and_restart_preserve_finished_images() {
        let (t, s, e) = setup();
        Candidates::create(&s, e.clone(), vec!["walk".into()], 3).unwrap();
        assert!(Candidates::create(&s, e.clone(), vec!["walk".into()], 3).is_err());
        let task = Candidates::next(&s).unwrap().unwrap();
        let png = t.path().join("image.png");
        std::fs::write(&png, b"\x89PNG\r\n\x1a\nfinished").unwrap();
        Candidates::completed(&s, &task, Some((NEW, 42, &png))).unwrap();
        assert!(Candidates::publish(&s, e.date, OLD).is_err());
        Candidates::reroll(&s, e.date, OLD, 0, 3, "retry").unwrap();
        Candidates::reroll(&s, e.date, OLD, 0, 3, "retry").unwrap();
        assert_eq!(
            Candidates::get(&s, e.date).unwrap().unwrap().slots[0].owed,
            5
        );
        drop(s);
        let s = Store::open(t.path().into()).unwrap();
        let set = Candidates::get(&s, e.date).unwrap().unwrap();
        assert_eq!(set.slots[0].candidates.len(), 1);
        assert_eq!(set.slots[0].owed + set.slots[0].pending, 0);
        Candidates::pick(&s, e.date, OLD, 0, NEW).unwrap();
        Candidates::publish(&s, e.date, OLD).unwrap();
        assert!(Candidates::get(&s, e.date).unwrap().is_none());
        assert_eq!(Port::read(&s, e.date).unwrap().unwrap().photos[0].seed, 42);
        assert!(
            Port::photo(&s, e.date, OLD, 1)
                .unwrap()
                .ends_with(b"finished")
        );
        assert!(Candidates::completed(&s, &task, Some((NEW, 42, &png))).is_err());
    }
    #[test]
    fn orphan_write_steps_are_recovered_and_private_symlinks_are_refused() {
        let (t, s, e) = setup();
        Candidates::create(&s, e.clone(), vec!["walk".into()], 3).unwrap();
        let dir = s.candidate_dir(e.date);
        assert_eq!(
            std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(dir.join("manifest.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        for name in ["manifest.tmp", "01-orphan.png"] {
            std::fs::write(dir.join(name), b"partial").unwrap();
        }
        drop(s);
        let s = Store::open(t.path().into()).unwrap();
        assert!(!dir.join("manifest.tmp").exists());
        assert!(!dir.join("01-orphan.png").exists());
        Candidates::discard(&s, e.date, OLD).unwrap();
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("partial.png"), b"partial").unwrap();
        drop(s);
        let s = Store::open(t.path().into()).unwrap();
        assert!(!dir.exists());
        std::os::unix::fs::symlink(t.path(), &dir).unwrap();
        assert!(Candidates::get(&s, e.date).is_err());
        assert!(Store::open(t.path().into()).is_err());
    }
    #[test]
    fn late_worker_from_ended_lease_cannot_consume_new_render_reservations() {
        let (_t, s, e) = setup();
        Candidates::create(&s, e.clone(), vec!["walk".into()], 3).unwrap();
        let old = Candidates::next(&s).unwrap().unwrap();
        Candidates::drop_waiting(&s).unwrap();
        Candidates::reroll(&s, e.date, OLD, 0, 3, "new-lease").unwrap();
        let new = Candidates::next(&s).unwrap().unwrap();
        assert_ne!(old.generation, new.generation);
        assert_eq!(Candidates::completed(&s, &old, None), Err(Error::NotFound));
        assert_eq!(
            Candidates::get(&s, e.date).unwrap().unwrap().slots[0].pending,
            1
        );
    }
    #[test]
    fn restart_discards_a_set_published_before_its_manifest_receipt() {
        let (t, s, e) = setup();
        Candidates::create(&s, e.clone(), vec!["walk".into()], 3).unwrap();
        let png = t.path().join("input.png");
        std::fs::write(&png, b"PNG published bytes").unwrap();
        Port::publish(&s, &e, &[png], &CancelToken::default()).unwrap();
        assert!(Candidates::get(&s, e.date).unwrap().is_some());
        drop(s);
        let s = Store::open(t.path().into()).unwrap();
        assert!(Candidates::get(&s, e.date).unwrap().is_none());
        assert_eq!(Port::read(&s, e.date).unwrap().unwrap().id, e.id);
    }
    #[test]
    fn round_robin_and_slot_cap_include_owed_and_pending_renders() {
        let (_t, s, mut e) = setup();
        e.theme_count = 2;
        e.photos.push(e.photos[0].clone());
        e.body.push_str("\n![Tea](2026-11-13/02.png)\n");
        Candidates::create(&s, e.clone(), vec!["walk".into(), "tea".into()], 3).unwrap();
        let order: Vec<_> = (0..6)
            .map(|_| Candidates::next(&s).unwrap().unwrap().slot)
            .collect();
        assert_eq!(order, vec![0, 1, 0, 1, 0, 1]);
        assert!(Candidates::next(&s).unwrap().is_none());
        for i in 0..7 {
            Candidates::reroll(&s, e.date, OLD, 0, 3, &format!("r{i}")).unwrap();
        }
        assert!(Candidates::reroll(&s, e.date, OLD, 0, 3, "overflow").is_err());
    }
}
