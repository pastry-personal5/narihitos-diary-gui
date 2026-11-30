//! Diary process budgets and the shared connector supervisor.
pub use agent_connectors::process::*;
use diary_application::agent::{
    INACTIVITY_SECS, MAX_PROCESS_OUTPUT_BYTES, MAX_PROTOCOL_RECORD_BYTES, WALL_SECS,
};
use std::time::Duration;

pub const fn production_limits() -> Limits {
    Limits {
        inactivity: Duration::from_secs(INACTIVITY_SECS),
        wall: Duration::from_secs(WALL_SECS),
        record: MAX_PROTOCOL_RECORD_BYTES,
        total: MAX_PROCESS_OUTPUT_BYTES,
        grace: Duration::from_secs(2),
        drain: Duration::from_secs(1),
    }
}
/// Status probes: a few seconds and a small output bound.
pub const fn probe_limits() -> Limits {
    Limits {
        inactivity: Duration::from_secs(5),
        wall: Duration::from_secs(5),
        record: 4096,
        total: 16 * 1024,
        grace: Duration::from_millis(500),
        drain: Duration::from_millis(500),
    }
}
