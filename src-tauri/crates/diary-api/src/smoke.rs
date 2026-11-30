//! Native harness composition only: deterministic in-memory jobs through application ports.
use diary_application::jobs::{Admission, Coordinator, Error, JobKind, JobState};
pub fn admit(coordinator: &mut Coordinator, session: &str, now: u64) -> Result<(), Error> {
    if std::env::var("DIARY_ACTIVITIES_GUI_SMOKE").is_ok_and(|v| v == "1") {
        return activities(coordinator, session, now);
    }
    let job = coordinator.admit(
        session,
        now,
        diary_application::jobs::Admission::new(
            "scaffold-fake-request",
            &"a".repeat(64),
            "scaffold-fake-job",
            0,
            diary_application::jobs::JobKind::Harness,
        ),
    )?;
    // Reopening the same lease returns the admitted job, including a terminal state.
    if job.state != JobState::Queued {
        return Ok(());
    }
    coordinator.publish(session, now, &job.id, 512)?;
    coordinator.transition(session, now, &job.id, JobState::Running)?;
    coordinator.publish(session, now, &job.id, 512)?;
    Ok(())
}

fn activities(c: &mut Coordinator, session: &str, now: u64) -> Result<(), Error> {
    if c.get(session, now, "activities-finished-00").is_ok() {
        return Ok(());
    }
    let digest = "a".repeat(64);
    for (name, kind, state, count) in [
        ("finished", JobKind::Import, JobState::Succeeded, 40),
        ("running", JobKind::Import, JobState::Running, 15),
        ("waiting", JobKind::Import, JobState::Queued, 7),
        ("review", JobKind::ParagraphReview, JobState::Queued, 8),
    ] {
        for index in (0..count).rev() {
            let id = format!("activities-{name}-{index:02}");
            c.admit(session, now, Admission::new(&id, &digest, &id, 0, kind))?;
            if state != JobState::Queued {
                c.transition(session, now, &id, JobState::Running)?;
            }
            if state == JobState::Succeeded {
                c.transition(session, now, &id, state)?;
            }
        }
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct FolderCheck {
    pub alias: String,
    pub outcome: String,
}
