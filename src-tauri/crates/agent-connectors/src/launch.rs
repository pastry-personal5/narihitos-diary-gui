use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn select_executable(
    override_path: Option<&Path>,
    default: &str,
    launch_path: &std::ffi::OsStr,
    launch_cwd: &Path,
) -> Option<PathBuf> {
    fn executable(path: &Path) -> Option<PathBuf> {
        use std::os::unix::ffi::OsStrExt;
        let path = fs::canonicalize(path).ok()?;
        if !path.is_absolute() || !fs::metadata(&path).ok()?.is_file() {
            return None;
        }
        let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: access checks a live, terminated path; it does not execute it.
        if unsafe { libc::access(c.as_ptr(), libc::X_OK) } != 0 {
            return None;
        }
        Some(path)
    }
    if let Some(path) = override_path {
        return executable(&launch_cwd.join(path));
    }
    std::env::split_paths(launch_path)
        .find_map(|directory| executable(&launch_cwd.join(directory).join(default)))
}
