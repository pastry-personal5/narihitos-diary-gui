use crate::FailureCode;
use std::{fs::OpenOptions, io::Read, os::unix::fs::OpenOptionsExt, path::Path};

/// Fixed class patterns recorded with the fixtures. Observed and synthetic groups are named in each
/// protocol's fixture README.
pub fn classify(message: &str) -> FailureCode {
    let m = message.to_ascii_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| m.contains(n));
    // Status codes match whole tokens only, so "req_14290" is not a 429.
    let code = |c: &str| {
        m.split(|ch: char| !ch.is_ascii_alphanumeric())
            .any(|t| t == c)
    };
    if has(&["usage limit", "rate limit", "too many requests"]) || code("429") {
        FailureCode::RateLimited
    } else if has(&["context window", "context length", "maximum context"]) {
        FailureCode::Context
    } else if code("401") || has(&["unauthorized", "not logged in", "log in", "sign in"]) {
        FailureCode::Unavailable
    } else {
        FailureCode::Failed
    }
}

pub fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, FailureCode> {
    // Opening a FIFO for reading can block before metadata is available.
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
        .map_err(|_| FailureCode::Failed)?;
    if !f.metadata().map_err(|_| FailureCode::Failed)?.is_file() {
        return Err(FailureCode::InvalidOutput);
    }
    let mut buf = Vec::new();
    f.take((limit as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|_| FailureCode::Failed)?;
    if buf.len() > limit {
        return Err(FailureCode::InvalidOutput);
    }
    Ok(buf)
}
