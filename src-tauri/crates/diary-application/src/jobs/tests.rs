use super::*;

const DIGEST: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
fn setup() -> Coordinator {
    let mut c = Coordinator::new(
        "instance".into(),
        Limits {
            optional_jobs: 1,
            replay_events: 2,
            replay_bytes: 100,
            event_bytes: 60,
            ..Limits::default()
        },
    );
    c.open("client", 0).unwrap();
    c
}
fn admit(c: &mut Coordinator) -> Job {
    c.admit(
        "client",
        0,
        crate::jobs::Admission::new("request", DIGEST, "job", 100, crate::jobs::JobKind::Import),
    )
    .unwrap()
}

#[test]
fn lease_excludes_competitors_and_expiry_erases_state() {
    let mut c = setup();
    admit(&mut c);
    assert_eq!(c.open("other", 1), Err(Error::ClientBusy));
    c.open("client", 5_000).unwrap();
    c.heartbeat("client", 10_000).unwrap();
    assert!(!c.expire(39_999));
    assert!(c.expire(40_000));
    c.open("other", 40_000).unwrap();
    assert_eq!(c.get("other", 40_000, "job"), Err(Error::NotFound));
    assert_eq!(c.get("client", 40_000, "job"), Err(Error::SessionExpired));
}

#[test]
fn retry_recovers_lost_admission_reply_even_at_capacity() {
    let mut c = setup();
    let job = admit(&mut c);
    assert_eq!(
        c.admit(
            "client",
            1,
            crate::jobs::Admission::new(
                "second",
                DIGEST,
                "second-job",
                100,
                crate::jobs::JobKind::Import
            )
        ),
        Err(Error::Limit)
    );
    assert_eq!(
        c.admit(
            "client",
            1,
            crate::jobs::Admission::new(
                "request",
                DIGEST,
                "unused-new-id",
                usize::MAX,
                crate::jobs::JobKind::Import
            )
        ),
        Ok(job)
    );
    assert_eq!(
        c.admit(
            "client",
            1,
            crate::jobs::Admission::new(
                "request",
                &"b".repeat(64),
                "unused",
                0,
                crate::jobs::JobKind::Import
            )
        ),
        Err(Error::RequestMismatch)
    );
    assert_eq!(c.list("client", 1, None, 200).unwrap().len(), 1);
}

#[test]
fn cancellation_remains_available_under_saturation_and_is_idempotent() {
    let mut c = setup();
    admit(&mut c);
    c.transition("client", 0, "job", JobState::Running).unwrap();
    let cancelled = c.cancel("client", 0, "job").unwrap();
    assert_eq!(cancelled.sequence, 3);
    assert_eq!(c.cancel("client", 0, "job"), Ok(cancelled));
    assert_eq!(
        c.transition("client", 0, "job", JobState::Running),
        Err(Error::InvalidTransition)
    );
    c.heartbeat("client", 5_000).unwrap();
    c.admit(
        "client",
        5_000,
        crate::jobs::Admission::new("next", DIGEST, "next-job", 0, crate::jobs::JobKind::Import),
    )
    .unwrap();
}

#[test]
fn ordered_replay_reports_gap_even_when_notification_was_lost() {
    let mut c = setup();
    admit(&mut c);
    let first = c.publish("client", 0, "job", 40).unwrap();
    c.transition("client", 0, "job", JobState::Running).unwrap();
    let second = c.publish("client", 0, "job", 40).unwrap();
    c.cancel("client", 0, "job").unwrap();
    let third = c.publish("client", 0, "job", 40).unwrap();
    assert!(first.event_id < second.event_id && second.event_id < third.event_id);
    assert_eq!(
        c.replay("client", 0, "instance", 0),
        Ok(Replay::ResyncRequired)
    );
    assert_eq!(
        c.replay("client", 0, "old-instance", third.event_id),
        Ok(Replay::ResyncRequired)
    );
    assert_eq!(
        c.replay("client", 0, "instance", first.event_id),
        Ok(Replay::Events(vec![second, third]))
    );
    assert_eq!(
        c.get("client", 0, "job").unwrap().state,
        JobState::Cancelled
    );
}

#[test]
fn encoded_byte_bounds_force_resync_without_losing_current_state() {
    let mut c = setup();
    admit(&mut c);
    c.publish("client", 0, "job", 60).unwrap();
    c.transition("client", 0, "job", JobState::Running).unwrap();
    c.publish("client", 0, "job", 60).unwrap();
    assert_eq!(
        c.replay("client", 0, "instance", 0),
        Ok(Replay::ResyncRequired)
    );
    c.cancel("client", 0, "job").unwrap();
    assert_eq!(c.publish("client", 0, "job", 61), Err(Error::Limit));
    assert_eq!(
        c.replay("client", 0, "instance", 2),
        Ok(Replay::ResyncRequired)
    );
    assert_eq!(
        c.get("client", 0, "job").unwrap().state,
        JobState::Cancelled
    );
}

#[test]
fn terminal_metadata_and_reserved_results_remain_bounded() {
    let mut c = Coordinator::new(
        "instance".into(),
        Limits {
            retained_bytes: 2500,
            ..Limits::default()
        },
    );
    c.open("client", 0).unwrap();
    admit(&mut c);
    c.cancel("client", 0, "job").unwrap();
    assert_eq!(
        c.admit(
            "client",
            0,
            crate::jobs::Admission::new(
                "next",
                DIGEST,
                "next-job",
                0,
                crate::jobs::JobKind::Import
            )
        ),
        Err(Error::Limit)
    );
    assert_eq!(
        c.admit(
            "client",
            0,
            crate::jobs::Admission::new(
                "request",
                DIGEST,
                "ignored",
                0,
                crate::jobs::JobKind::Import
            )
        )
        .unwrap()
        .state,
        JobState::Cancelled
    );
    c.close("client", 0).unwrap();
    c.open("client-new", 0).unwrap();
    c.admit(
        "client-new",
        0,
        crate::jobs::Admission::new("next", DIGEST, "next-job", 0, crate::jobs::JobKind::Import),
    )
    .unwrap();
}

#[test]
fn optional_admission_preserves_save_reserve_and_control_access() {
    let mut c = Coordinator::new("instance".into(), Limits::default());
    c.open("client", 0).unwrap();
    for n in 0..24 {
        c.admit(
            "client",
            0,
            crate::jobs::Admission::new(
                &format!("request-{n}"),
                DIGEST,
                &format!("job-{n}"),
                0,
                crate::jobs::JobKind::Import,
            ),
        )
        .unwrap();
    }
    assert_eq!(
        c.admit(
            "client",
            0,
            crate::jobs::Admission::new(
                "overflow",
                DIGEST,
                "overflow",
                0,
                crate::jobs::JobKind::Import
            )
        ),
        Err(Error::Limit)
    );
    c.heartbeat("client", HEARTBEAT_INTERVAL_MS).unwrap();
    assert_eq!(
        c.list("client", HEARTBEAT_INTERVAL_MS, None, 200)
            .unwrap()
            .len(),
        24
    );
    c.cancel("client", HEARTBEAT_INTERVAL_MS, "job-0").unwrap();
}

#[test]
fn notification_retry_does_not_fabricate_new_job_sequences_or_events() {
    let mut c = setup();
    admit(&mut c);
    let first = c.publish("client", 0, "job", 40).unwrap();
    assert_eq!(c.publish("client", 0, "job", 40).unwrap(), first);
    assert_eq!(c.event_cursor(), first.event_id);
    c.cancel("client", 0, "job").unwrap();
    let cancelled = c.publish("client", 0, "job", 40).unwrap();
    c.cancel("client", 0, "job").unwrap();
    assert_eq!(c.publish("client", 0, "job", 40).unwrap(), cancelled);
    assert_eq!(
        c.replay("client", 0, "instance", 0),
        Ok(Replay::Events(vec![first, cancelled]))
    );
}

#[test]
fn all_kinds_record_kind_and_origin_and_agent_jobs_queue() {
    for (kind, _agent) in [
        (JobKind::Chat, true),
        (JobKind::ParagraphReview, true),
        (JobKind::Generation, true),
        (JobKind::Illustrated, true),
        (JobKind::IcloudExport, false),
        (JobKind::NotionExport, false),
        (JobKind::Import, false),
        (JobKind::Harness, false),
    ] {
        let mut c = Coordinator::new("instance".into(), Limits::default());
        c.open("client", 0).unwrap();
        c.admit(
            "client",
            0,
            Admission::new("r1", DIGEST, "j1", 0, JobKind::Generation),
        )
        .unwrap();
        let origin = JobOrigin::Operation("op".into());
        let second = c.admit(
            "client",
            0,
            Admission::new("r2", DIGEST, "j2", 0, kind).origin(origin.clone()),
        );
        {
            let job = second.unwrap();
            assert_eq!((job.kind, job.origin), (kind, origin), "{kind:?}");
            assert_eq!(c.get("client", 0, "j2").unwrap().kind, kind);
        }
    }
}

#[test]
fn fail_keeps_its_code_on_the_job() {
    let mut c = setup();
    admit(&mut c);
    c.transition("client", 0, "job", JobState::Running).unwrap();
    let failed = c.fail("client", 0, "job", "limit").unwrap();
    assert_eq!(
        (failed.state, failed.error_code),
        (JobState::Failed, Some("limit"))
    );
    assert_eq!(c.get("client", 0, "job").unwrap().error_code, Some("limit"));
    assert_eq!(
        c.fail("client", 0, "job", "other").unwrap().error_code,
        Some("limit"),
        "a failed job keeps its first code"
    );
    assert_eq!(c.get("client", 0, "job").unwrap().error_code, Some("limit"));
}

#[test]
fn lanes_prioritize_interactive_work_and_hold_running_until_worker_acknowledges() {
    let mut c = setup();
    for (id, kind) in [
        ("one", JobKind::Generation),
        ("two", JobKind::Illustrated),
        ("three", JobKind::Chat),
        ("four", JobKind::ParagraphReview),
    ] {
        c.admit("client", 0, Admission::new(id, DIGEST, id, 0, kind))
            .unwrap();
    }
    assert_eq!(
        c.transition("client", 0, "one", JobState::Running),
        Err(Error::InvalidTransition)
    );
    assert_eq!(
        c.start_next("client", 0, Lane::Agent).unwrap().unwrap().id,
        "three"
    );
    c.cancel("client", 0, "three").unwrap();
    assert!(c.start_next("client", 0, Lane::Agent).unwrap().is_none());
    c.release("client", 0, "three").unwrap();
    assert_eq!(
        c.start_next("client", 0, Lane::Agent).unwrap().unwrap().id,
        "four"
    );
    c.transition("client", 0, "four", JobState::Succeeded)
        .unwrap();
    c.release("client", 0, "four").unwrap();
    c.cancel("client", 0, "two").unwrap();
    assert_eq!(
        c.start_next("client", 0, Lane::Agent).unwrap().unwrap().id,
        "one"
    );
}
#[test]
fn lane_depth_retry_reload_and_close_cover_all_waiting_jobs() {
    let mut c = setup();
    for i in 0..64 {
        let id = format!("render-{i}");
        let job = c
            .admit(
                "client",
                0,
                Admission::new(&id, DIGEST, &id, 0, JobKind::IllustratedRender),
            )
            .unwrap();
        assert_eq!(job.state, JobState::Queued);
    }
    assert!(!c.has_active("client", 0).unwrap());
    assert_eq!(
        c.admit(
            "client",
            0,
            Admission::new(
                "overflow",
                DIGEST,
                "overflow",
                0,
                JobKind::IllustratedRender
            )
        ),
        Err(Error::Limit)
    );
    assert_eq!(
        c.admit(
            "client",
            0,
            Admission::new("render-0", DIGEST, "retry", 0, JobKind::IllustratedRender)
        )
        .unwrap()
        .id,
        "render-0"
    );
    c.cancel("client", 0, "render-0").unwrap();
    c.admit(
        "client",
        0,
        Admission::new(
            "replacement",
            DIGEST,
            "replacement",
            0,
            JobKind::IllustratedRender,
        ),
    )
    .unwrap();
    c.start_next("client", 0, Lane::Image).unwrap();
    assert!(c.has_active("client", 0).unwrap());
    assert_eq!(c.begin_close("client", 0).unwrap().len(), 64);
    assert!(c.start_next("client", 0, Lane::Image).unwrap().is_none());
}

#[test]
fn queue_positions_follow_promotion_order() {
    let mut c = setup();
    for (id, kind) in [
        ("gen", JobKind::Generation),
        ("chat1", JobKind::Chat),
        ("ill", JobKind::Illustrated),
    ] {
        c.admit("client", 0, Admission::new(id, DIGEST, id, 0, kind))
            .unwrap();
    }
    let order = |c: &mut Coordinator| c.queue_positions("client", 0, Lane::Agent).unwrap();
    assert_eq!(order(&mut c), ["chat1", "gen", "ill"]);
    // A later interactive job goes behind the earlier interactive one, ahead of the rest.
    c.admit(
        "client",
        0,
        Admission::new("chat2", DIGEST, "chat2", 0, JobKind::ParagraphReview),
    )
    .unwrap();
    assert_eq!(order(&mut c), ["chat1", "chat2", "gen", "ill"]);
    for expected in ["chat1", "chat2", "gen"] {
        let started = c.start_next("client", 0, Lane::Agent).unwrap().unwrap();
        assert_eq!(started.id, expected);
        c.transition("client", 0, expected, JobState::Succeeded)
            .unwrap();
        c.release("client", 0, expected).unwrap();
    }
    assert_eq!(order(&mut c), ["ill"]);
    assert!(
        c.queue_positions("client", 0, Lane::Image)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn completion_order_spans_lanes_and_survives_retries_and_settlement() {
    let mut c = Coordinator::new("instance".into(), Limits::default());
    c.open("client", 0).unwrap();
    for (id, kind) in [
        ("a-import", JobKind::Import),
        ("b-agent", JobKind::Chat),
        ("c-render", JobKind::IllustratedRender),
        ("d-export", JobKind::NotionExport),
    ] {
        assert_eq!(
            c.admit("client", 0, Admission::new(id, DIGEST, id, 100, kind))
                .unwrap()
                .completion_order,
            None
        );
    }
    c.start_next("client", 0, Lane::Agent).unwrap().unwrap();
    c.transition("client", 0, "d-export", JobState::Running)
        .unwrap();
    assert_eq!(
        c.touch("client", 0, "d-export").unwrap().completion_order,
        None
    );
    let cancelled = c.cancel("client", 0, "c-render").unwrap();
    assert_eq!(cancelled.completion_order, Some(1));
    assert_eq!(c.cancel("client", 0, "c-render"), Ok(cancelled));
    let failed = c.fail("client", 0, "d-export", "uncertain").unwrap();
    assert_eq!(failed.completion_order, Some(2));
    assert_eq!(
        c.transition("client", 0, "d-export", JobState::Succeeded),
        Err(Error::InvalidTransition)
    );
    c.transition("client", 0, "b-agent", JobState::Succeeded)
        .unwrap();
    c.settle_result("client", 0, "b-agent", 0).unwrap();
    c.transition("client", 0, "a-import", JobState::Running)
        .unwrap();
    c.transition("client", 0, "a-import", JobState::Succeeded)
        .unwrap();
    assert_eq!(
        c.list("client", 0, None, 4)
            .unwrap()
            .iter()
            .map(|job| job.completion_order)
            .collect::<Vec<_>>(),
        [Some(4), Some(3), Some(1), Some(2)]
    );
    c.close("client", 0).unwrap();
    c.open("next", 0).unwrap();
    c.admit(
        "next",
        0,
        Admission::new("r", DIGEST, "j", 0, JobKind::Import),
    )
    .unwrap();
    assert_eq!(c.cancel("next", 0, "j").unwrap().completion_order, Some(1));
}

#[test]
fn completion_limit_leaves_the_waiting_job_and_lane_intact() {
    let mut c = setup();
    let job = c
        .admit(
            "client",
            0,
            Admission::new("r", DIGEST, "j", 0, JobKind::Chat),
        )
        .unwrap();
    c.session.as_mut().unwrap().completion_order = MAX_COMPLETION_ORDER;
    assert_eq!(c.cancel("client", 0, "j"), Err(Error::Limit));
    assert_eq!(c.get("client", 0, "j"), Ok(job));
    assert_eq!(c.queue_positions("client", 0, Lane::Agent).unwrap(), ["j"]);
}
