//! Private scratch storage shared by all agent invocations.
use std::{
    ffi::{CString, OsStr, OsString},
    fs,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::DirBuilderExt,
    },
    path::{Path, PathBuf},
};

/// Fresh owner-private directory under `<runtime_root>/agent-runs`, removed on drop.
/// The caller must own the private runtime root and coordinate any startup sweep.
pub struct RunDir(PathBuf);

impl RunDir {
    pub fn create(runtime_root: &Path) -> std::io::Result<Self> {
        let parent = runtime_root.join("agent-runs");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&parent)?;
        let template = parent.canonicalize()?.join("run-XXXXXX");
        let mut name = CString::new(template.as_os_str().as_bytes())?.into_bytes_with_nul();
        // SAFETY: mkdtemp replaces the six trailing Xs in this writable, NUL-terminated template.
        // It atomically creates the directory with owner-only permissions.
        if unsafe { libc::mkdtemp(name.as_mut_ptr().cast()) }.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        name.pop();
        Ok(Self(PathBuf::from(OsString::from_vec(name))))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for RunDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Removes scratch directories after the caller has acquired exclusive ownership of the root.
pub fn sweep_stale_runs(runtime_root: &Path) {
    let _ = fs::remove_dir_all(runtime_root.join("agent-runs"));
}

/// Builds the allowlisted base environment for CLI and native agent processes.
pub fn child_environment(
    executable: &Path,
    tmp: &Path,
    launch_path: &OsStr,
    home: Option<&OsStr>,
    lang: Option<&OsStr>,
    extra: Vec<(OsString, OsString)>,
) -> Vec<(OsString, OsString)> {
    // A symlinked shim such as `#!/usr/bin/env node` may need the captured PATH.
    let mut dirs: Vec<PathBuf> = executable
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    dirs.extend(std::env::split_paths(launch_path).filter(|d| d.is_absolute()));
    dirs.extend(["/usr/bin", "/bin", "/usr/sbin", "/sbin"].map(PathBuf::from));
    let mut env = vec![
        (
            "PATH".into(),
            std::env::join_paths(dirs).unwrap_or_default(),
        ),
        ("TMPDIR".into(), tmp.as_os_str().to_owned()),
    ];
    env.extend(extra);
    env.extend(home.map(|value| ("HOME".into(), value.to_owned())));
    env.extend(lang.map(|value| ("LANG".into(), value.to_owned())));
    env
}
