//! Job list/get/cancel routes and the server-sent event stream.
use super::*;

#[derive(Serialize)]
pub(crate) struct JobDto {
    id: String,
    sequence: u64,
    state: &'static str,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    lane: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<OriginDto>,
}
/// Externally tagged: `{"date": …}`, `{"chat_id": …}` or `{"operation_id": …}`.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum OriginDto {
    Date(String),
    ChatId(String),
    OperationId(String),
}
impl From<Job> for JobDto {
    fn from(job: Job) -> Self {
        Self {
            lane: job.kind.lane().map(|l| match l {
                diary_application::Lane::Agent => "agent",
                diary_application::Lane::Image => "image",
            }),
            kind: match job.kind {
                JobKind::Chat => "chat",
                JobKind::ParagraphReview => "paragraph_review",
                JobKind::Generation => "generation",
                JobKind::Illustrated => "illustrated",
                JobKind::IllustratedRender => "illustrated_render",
                JobKind::IcloudExport => "icloud_export",
                JobKind::NotionExport => "notion_export",
                JobKind::Import => "import",
                JobKind::Harness => "harness",
            },
            origin: match job.origin {
                JobOrigin::None => None,
                JobOrigin::Date(date) => Some(OriginDto::Date(date.to_string())),
                JobOrigin::Chat(id) => Some(OriginDto::ChatId(id)),
                JobOrigin::Operation(id) => Some(OriginDto::OperationId(id)),
            },
            id: job.id,
            sequence: job.sequence,
            state: match job.state {
                JobState::Queued => "queued",
                JobState::Running => "running",
                JobState::Succeeded => "succeeded",
                JobState::Failed => "failed",
                JobState::Cancelled => "cancelled",
            },
        }
    }
}
pub(crate) fn job_value(s: &ServerState, session: &str, job: Job) -> Value {
    let progress = match job.kind {
        JobKind::Generation => generations::progress(s, session, &job),
        JobKind::Chat => chats::progress(s, session, &job),
        JobKind::Illustrated => illustrated::progress(s, session, &job.id),
        JobKind::ParagraphReview => chats::review_progress(s, session, &job),
        JobKind::IllustratedRender => {
            super::illustrated_candidates::render_progress(s, session, &job.id)
        }
        JobKind::IcloudExport | JobKind::NotionExport => exports::progress(s, session, &job.id),
        JobKind::Import | JobKind::Harness => None,
    };
    with_progress(JobDto::from(job), progress)
}
/// 1-based promotion order of every queued laned job. Read under the coordinator lock with the
/// job values it belongs to; not part of `JobDto`, so events stay unchanged.
fn queue_positions(
    c: &mut Coordinator,
    s: &ServerState,
    session: &str,
) -> std::collections::BTreeMap<String, usize> {
    [
        diary_application::Lane::Agent,
        diary_application::Lane::Image,
    ]
    .into_iter()
    .flat_map(|lane| {
        let ids = c
            .queue_positions(session, s.now(), lane)
            .unwrap_or_default();
        ids.into_iter().zip(1..)
    })
    .collect()
}
fn with_position(mut value: Value, positions: &std::collections::BTreeMap<String, usize>) -> Value {
    if let Some(p) = value["id"].as_str().and_then(|id| positions.get(id)) {
        value["queue_position"] = json!(p);
    }
    value
}
/// Flattens progress into the job value. `JobDto` keys go in last, so `kind`, `state`, `id` and
/// `sequence` always come from the job.
fn with_progress(dto: JobDto, progress: Option<Value>) -> Value {
    let Value::Object(dto) = serde_json::to_value(dto).expect("fixed DTO") else {
        unreachable!("JobDto is an object")
    };
    let mut value = match progress {
        Some(Value::Object(p)) => {
            let mut value = p.clone();
            value.insert("progress".into(), Value::Object(p));
            value
        }
        _ => serde_json::Map::new(),
    };
    value.extend(dto);
    Value::Object(value)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JobQuery {
    cursor: Option<String>,
}
pub(crate) async fn list_jobs(
    State(s): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(query): Query<JobQuery>,
) -> Response {
    let id = match session(&headers) {
        Ok(id) => id,
        Err(e) => return app_error(e),
    };
    let cursor = query.cursor.as_deref();
    let mut coordinator = s.coordinator.lock().expect("coordinator poisoned");
    match coordinator.list(id, s.now(), cursor, 200) {
        Ok(jobs) => {
            let next = if jobs.len() == 200 {
                jobs.last().map(|job| job.id.clone())
            } else {
                None
            };
            let positions = queue_positions(&mut coordinator, &s, id);
            Json(json!({"jobs":jobs.into_iter().map(|j| with_position(job_value(&s,id,j),&positions)).collect::<Vec<_>>(),"next_cursor":next,"event_cursor":coordinator.event_cursor()})).into_response()
        }
        Err(e) => app_error(e),
    }
}
pub(crate) async fn get_job(
    State(s): State<Arc<ServerState>>,
    Path(job): Path<String>,
    headers: HeaderMap,
) -> Response {
    let id = match session(&headers) {
        Ok(id) => id,
        Err(e) => return app_error(e),
    };
    let mut c = s.coordinator.lock().expect("coordinator poisoned");
    match c.get(id, s.now(), &job) {
        Ok(job) => {
            let code = job.error_code;
            let positions = queue_positions(&mut c, &s, id);
            let mut value = with_position(job_value(&s, id, job), &positions);
            if let Some(code) = code {
                value["error_code"] = json!(code);
            }
            Json(value).into_response()
        }
        Err(e) => app_error(e),
    }
}
pub(crate) async fn cancel_job(
    State(s): State<Arc<ServerState>>,
    Extension(trace): Extension<TraceId>,
    Path(job): Path<String>,
    headers: HeaderMap,
) -> Response {
    let id = match session(&headers) {
        Ok(id) => id,
        Err(e) => return app_error(e),
    };
    // Export cancellation awaits the export service, so the coordinator guard is released first.
    let handled = {
        let mut c = s.coordinator.lock().expect("coordinator poisoned");
        // Validate lease/job ownership before signalling a worker.
        match c.get(id, s.now(), &job) {
            // An export the coordinator could not admit is still cancellable, but only by a
            // live lease: `exports::sync` rebinds the export's events to the caller's session.
            Err(Error::NotFound) if exports::is_export_job(&s, &job) => None,
            Err(e) => return app_error(e),
            Ok(current)
                if matches!(current.kind, JobKind::IcloudExport | JobKind::NotionExport) =>
            {
                None
            }
            Ok(current) if current.state == JobState::Queued && current.kind.lane().is_some() => {
                s.starters.lock().unwrap().remove(&current.id);
                if current.kind == JobKind::Generation {
                    let store = s.generations.lock().unwrap();
                    if let Some(g) = store.get(id, &current.id) {
                        let mut g = g.lock().unwrap();
                        g.cancel();
                        g.terminal = Some(JobState::Cancelled);
                        g.finished_at = Some(s.now());
                    }
                }
                if let JobOrigin::Chat(chat_id) = &current.origin {
                    let _ = diary_application::chat::workflow::finish(
                        &mut s.conversations.for_id(chat_id).lock().unwrap(),
                        &current.id,
                        Err(diary_application::agent::AgentErrorCode::Cancelled.into()),
                        s.now(),
                    );
                }

                if let Some(render) = s.render_jobs.lock().unwrap().remove(&current.id)
                    && let Some(store) = &s.candidates
                {
                    let _ = store.completed(&render.task, None);
                }
                if let Some(p) = s.illustrated_jobs.lock().unwrap().get_mut(&current.id) {
                    p.terminal = true;
                    p.error = Some(diary_application::illustrated::Error::Cancelled);
                }
                let response = cancel_generic(&s, &mut c, id, &current, &trace);
                if current.kind == JobKind::Generation {
                    let _ = s
                        .generations
                        .lock()
                        .unwrap()
                        .settle(&mut c, id, s.now(), &current.id);
                }
                Some(response)
            }
            // Feature arms return `None` when their worker state is gone: generic path.
            Ok(current) => Some(
                match current.kind {
                    JobKind::Illustrated => illustrated::cancel(&s, &mut c, id, &current),
                    JobKind::Generation => generations::cancel(&s, &mut c, id, &current),
                    JobKind::Chat | JobKind::ParagraphReview => {
                        chats::cancel(&s, &mut c, id, &current)
                    }
                    JobKind::IllustratedRender => {
                        super::illustrated_candidates::cancel(&s, &mut c, id, &current)
                    }
                    JobKind::IcloudExport
                    | JobKind::NotionExport
                    | JobKind::Import
                    | JobKind::Harness => None,
                }
                .unwrap_or_else(|| cancel_generic(&s, &mut c, id, &current, &trace)),
            ),
        }
    };
    let current = { s.coordinator.lock().unwrap().get(id, s.now(), &job) };
    if let Ok(current) = current
        && current.state.is_terminal()
        && let Some(lane) = current.kind.lane()
    {
        advance(&s, id, lane);
        if lane == diary_application::Lane::Image {
            super::illustrated_candidates::schedule(&s, id);
        }
    }
    match handled {
        Some(response) => response,
        None => exports::cancel(&s, id, &job).await,
    }
}
/// Generic cancellation: the coordinator state is the whole job (also the fallback for feature
/// jobs whose worker state is gone).
fn cancel_generic(
    s: &ServerState,
    c: &mut Coordinator,
    id: &str,
    current: &Job,
    trace: &TraceId,
) -> Response {
    let was_terminal = current.state.is_terminal();
    match c.cancel(id, s.now(), &current.id) {
        Ok(job) => {
            s.conversations.each(|chat| {
                chat.cancel_job(&job.id);
            });
            // Compute the exact encoded envelope size before retaining notification.
            let dto = JobDto::from(job.clone());
            let bytes = serde_json::to_vec(&json!({"instance_id":s.instance_id,"session_id":id,"event_id":u64::MAX,"job_id":job.id,"job_sequence":job.sequence,"kind":"job_changed","payload":dto})).expect("fixed DTO").len();
            let _ = c.publish(id, s.now(), &job.id, bytes);
            if job.state.is_terminal() && !was_terminal {
                let mut record = in_session(traced(EventCode::JobFinished, Level::Info, trace), id);
                // Fixture job IDs are not opaque IDs; real (UUID) job IDs are recorded.
                record.job = OpaqueId::parse(&job.id);
                s.log(record);
            }
            Json(JobDto::from(job)).into_response()
        }
        Err(e) => app_error(e),
    }
}
pub(crate) async fn events(State(s): State<Arc<ServerState>>, headers: HeaderMap) -> Response {
    let id = match session(&headers) {
        Ok(id) => id.to_owned(),
        Err(e) => return app_error(e),
    };
    let after = match header(&headers, "last-event-id") {
        Some(v) => match v.parse::<u64>() {
            Ok(n) => n,
            Err(_) => return failure(StatusCode::BAD_REQUEST, "invalid_cursor"),
        },
        None => 0,
    };
    let instance = header(&headers, "x-diary-instance")
        .unwrap_or(&s.instance_id)
        .to_owned();
    if let Err(e) = s
        .coordinator
        .lock()
        .expect("coordinator poisoned")
        .list(&id, s.now(), None, 1)
    {
        return app_error(e);
    }
    let permit = match s.sse_slots.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => return failure(StatusCode::TOO_MANY_REQUESTS, "stream_limit"),
    };
    let reconcile = header(&headers, "x-diary-reconcile") == Some("1");
    let start = s.authentic_epoch.load(std::sync::atomic::Ordering::SeqCst);
    let stream = futures_util::stream::unfold(
        (s, id, instance, after, false, permit, start, !reconcile),
        |(s, id, instance, mut after, done, permit, mut seen, ready)| async move {
            if done {
                return None;
            }
            loop {
                let epoch = s.authentic_epoch.load(std::sync::atomic::Ordering::SeqCst);
                if epoch != seen {
                    seen = epoch;
                    // No id, no path, no content: the receiver always rescans.
                    return Some((
                        Ok::<_, Infallible>(
                            SseEvent::default().event("authentic_changed").data("{}"),
                        ),
                        (s, id, instance, after, false, permit, seen, ready),
                    ));
                }
                let replay = s
                    .coordinator
                    .lock()
                    .expect("coordinator poisoned")
                    .next_event(&id, s.now(), &instance, after);
                match replay {
                    Err(_) => return None,
                    Ok(Replay::ResyncRequired) => {
                        return Some((
                            Ok::<_, Infallible>(
                                SseEvent::default().event("resync_required").data("{}"),
                            ),
                            (s, id, instance, after, true, permit, seen, ready),
                        ));
                    }
                    Ok(Replay::Events(events)) => {
                        if let Some(event) = events.first() {
                            after = event.event_id;
                            let data = json!({"instance_id":event.instance_id,"session_id":event.session_id,"event_id":event.event_id,"job_id":event.job.id,"job_sequence":event.job.sequence,"kind":event.kind.as_str(),"payload":JobDto::from(event.job.clone())});
                            let item = SseEvent::default()
                                .id(after.to_string())
                                .event(event.kind.as_str())
                                .json_data(data)
                                .expect("fixed DTO");
                            return Some((
                                Ok(item),
                                (s, id, instance, after, false, permit, seen, ready),
                            ));
                        }
                        if !ready {
                            return Some((
                                Ok(SseEvent::default().event("replay_complete").data("{}")),
                                (s, id, instance, after, false, permit, seen, true),
                            ));
                        }
                    }
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        },
    );
    let mut response = Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
        .into_response();
    if reconcile {
        response
            .headers_mut()
            .insert("x-diary-reconcile", "1".parse().expect("fixed header"));
    }
    response
}

#[cfg(test)]
mod dto_tests {
    use super::*;
    use diary_domain::authentic::DiaryDate;

    fn job(kind: JobKind, origin: JobOrigin) -> Job {
        Job {
            id: "job".into(),
            sequence: 1,
            state: JobState::Running,
            kind,
            origin,
            error_code: None,
        }
    }

    #[test]
    fn every_kind_and_origin_is_mapped() {
        let date = DiaryDate::parse("2026-11-16").unwrap();
        let chat = JobOrigin::Chat("paragraph-0123".into());
        let op = JobOrigin::Operation("op".into());
        let day = json!({"date":"2026-11-16"});
        for (kind, origin, name, expected) in [
            (
                JobKind::Chat,
                chat.clone(),
                "chat",
                json!({"chat_id":"paragraph-0123"}),
            ),
            (
                JobKind::ParagraphReview,
                chat,
                "paragraph_review",
                json!({"chat_id":"paragraph-0123"}),
            ),
            (
                JobKind::Generation,
                JobOrigin::Date(date),
                "generation",
                day.clone(),
            ),
            (
                JobKind::Illustrated,
                JobOrigin::Date(date),
                "illustrated",
                day.clone(),
            ),
            (
                JobKind::IcloudExport,
                op.clone(),
                "icloud_export",
                json!({"operation_id":"op"}),
            ),
            (
                JobKind::NotionExport,
                op,
                "notion_export",
                json!({"operation_id":"op"}),
            ),
            (JobKind::Import, JobOrigin::Date(date), "import", day),
            (JobKind::Harness, JobOrigin::None, "harness", Value::Null),
        ] {
            let value = serde_json::to_value(JobDto::from(job(kind, origin))).unwrap();
            assert_eq!(value["kind"], name);
            assert_eq!(value["origin"], expected);
            assert_eq!(value.get("origin").is_some(), !expected.is_null());
        }
    }

    #[test]
    fn job_fields_win_over_flattened_progress() {
        let progress = json!({"kind":"chat","state":"x","id":"other","sequence":9,"phase":"p"});
        let dto = JobDto::from(job(JobKind::Generation, JobOrigin::None));
        let value = with_progress(dto, Some(progress.clone()));
        assert_eq!(value["kind"], "generation");
        assert_eq!(value["state"], "running");
        assert_eq!(value["id"], "job");
        assert_eq!(value["sequence"], 1);
        assert_eq!(value["phase"], "p");
        assert_eq!(value["progress"], progress);
        // Import jobs carry no progress.
        let dto = JobDto::from(job(JobKind::Import, JobOrigin::None));
        assert!(with_progress(dto, None).get("progress").is_none());
    }

    #[test]
    fn job_changed_with_longest_origin_fits_event_limit() {
        let id = "a".repeat(64);
        let mut j = job(JobKind::NotionExport, JobOrigin::Operation(id.clone()));
        j.id = id.clone();
        let envelope = json!({"instance_id":id,"session_id":id,"event_id":u64::MAX,"job_id":id,"job_sequence":u64::MAX,"kind":"job_changed","payload":JobDto::from(j)});
        let bytes = serde_json::to_vec(&envelope).unwrap().len();
        assert!(bytes < diary_application::MAX_EVENT_BYTES);
    }
}

/// Called with the coordinator held, after admission and before releasing it.
pub(crate) fn register(s: &ServerState, job: &Job, starter: Box<dyn FnOnce() + Send>) {
    let old = s.starters.lock().unwrap().insert(job.id.clone(), starter);
    assert!(old.is_none(), "one starter per admission");
}
pub(crate) fn advance(s: &Arc<ServerState>, session: &str, lane: diary_application::Lane) {
    let starter = {
        let mut c = s.coordinator.lock().unwrap();
        let Ok(Some(job)) = c.start_next(session, s.now(), lane) else {
            return;
        };
        imports::publish(s, &mut c, session, &job);
        s.starters.lock().unwrap().remove(&job.id)
    };
    // Fixtures may admit jobs without workers; production routes always register one.
    if let Some(start) = starter {
        start();
    }
}
/// Worker acknowledgement: terminal notification precedes releasing the shared execution host.
pub(crate) fn finish(s: &Arc<ServerState>, session: &str, id: &str, state: JobState) {
    let lane = {
        let mut c = s.coordinator.lock().unwrap();
        if let Ok(j) = c.transition(session, s.now(), id, state) {
            imports::publish(s, &mut c, session, &j);
        }
        c.release(session, s.now(), id).ok().flatten()
    };
    if let Some(lane) = lane {
        advance(s, session, lane);
    }
}

#[cfg(test)]
mod lane_tests {
    use super::*;
    use diary_application::{Admission, Lane};
    use std::sync::atomic::{AtomicUsize, Ordering};
    const SESSION: &str = "07249746-e280-4d51-a86a-cbcb198ee101";
    #[test]
    fn starters_run_once_after_each_acknowledgement_and_cancelled_waiters_never_run() {
        let s = crate::tests::state();
        let calls = Arc::new(AtomicUsize::new(0));
        {
            let mut c = s.coordinator.lock().unwrap();
            c.open(SESSION, s.now()).unwrap();
            for id in ["first", "second", "cancelled", "last"] {
                let j = c
                    .admit(
                        SESSION,
                        s.now(),
                        Admission::new(id, &"a".repeat(64), id, 0, JobKind::Generation),
                    )
                    .unwrap();
                let calls = calls.clone();
                register(
                    &s,
                    &j,
                    Box::new(move || {
                        calls.fetch_add(1, Ordering::SeqCst);
                    }),
                );
            }
            c.cancel(SESSION, s.now(), "cancelled").unwrap();
            s.starters.lock().unwrap().remove("cancelled");
        }
        advance(&s, SESSION, Lane::Agent);
        advance(&s, SESSION, Lane::Agent);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        finish(&s, SESSION, "first", JobState::Succeeded);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        finish(&s, SESSION, "second", JobState::Failed);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        finish(&s, SESSION, "last", JobState::Cancelled);
        advance(&s, SESSION, Lane::Agent);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        assert!(s.starters.lock().unwrap().is_empty());
    }
    #[tokio::test]
    async fn close_removes_queued_render_starters_and_does_not_leave_a_worker_to_drain() {
        use tower::ServiceExt;
        let s = crate::tests::state();
        let date = diary_domain::authentic::DiaryDate::parse("2026-11-16").unwrap();
        {
            let mut c = s.coordinator.lock().unwrap();
            c.open(SESSION, s.now()).unwrap();
            let job = c
                .admit(
                    SESSION,
                    s.now(),
                    Admission::new(
                        "waiting-render",
                        &"a".repeat(64),
                        "waiting-render",
                        0,
                        JobKind::IllustratedRender,
                    ),
                )
                .unwrap();
            s.render_jobs.lock().unwrap().insert(
                job.id.clone(),
                super::super::illustrated_candidates::RenderJob {
                    session: SESSION.into(),
                    cancel: diary_application::agent::CancelToken::default(),
                    task: diary_application::illustrated::RenderTask {
                        generation: 1,
                        date,
                        set_id: "set".into(),
                        slot: 0,
                        engine: "engine".into(),
                        prompt: "stored".into(),
                    },
                },
            );
            register(
                &s,
                &job,
                Box::new(|| panic!("closing waiter must not start")),
            );
        }
        let mut request = crate::tests::request("DELETE", &format!("/api/v1/sessions/{SESSION}"));
        request
            .headers_mut()
            .insert("x-diary-session", SESSION.parse().unwrap());
        let response = router(s.clone()).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert!(s.render_jobs.lock().unwrap().is_empty());
        assert!(s.starters.lock().unwrap().is_empty());
        tokio::time::timeout(Duration::from_secs(1), s.drain_illustrated())
            .await
            .unwrap();
    }
    async fn get(s: &Arc<ServerState>, path: &str) -> Value {
        use tower::ServiceExt;
        let mut request = crate::tests::request("GET", path);
        request
            .headers_mut()
            .insert("x-diary-session", SESSION.parse().unwrap());
        let response = router(s.clone()).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }
    #[tokio::test]
    async fn reads_carry_queue_position_and_render_progress_without_prompt() {
        let s = crate::tests::state();
        let date = diary_domain::authentic::DiaryDate::parse("2026-11-16").unwrap();
        {
            let mut c = s.coordinator.lock().unwrap();
            c.open(SESSION, s.now()).unwrap();
            for (id, kind) in [
                ("gen", JobKind::Generation),
                ("chat", JobKind::Chat),
                ("render", JobKind::IllustratedRender),
            ] {
                c.admit(
                    SESSION,
                    s.now(),
                    Admission::new(id, &"a".repeat(64), id, 0, kind),
                )
                .unwrap();
            }
            s.render_jobs.lock().unwrap().insert(
                "render".into(),
                super::super::illustrated_candidates::RenderJob {
                    session: SESSION.into(),
                    cancel: diary_application::agent::CancelToken::default(),
                    task: diary_application::illustrated::RenderTask {
                        generation: 1,
                        date,
                        set_id: "set".into(),
                        slot: 2,
                        engine: "private-engine".into(),
                        prompt: "private prompt".into(),
                    },
                },
            );
        }
        let list = get(&s, "/api/v1/jobs").await;
        let position = |id: &str| {
            list["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["id"] == id)
                .unwrap()["queue_position"]
                .clone()
        };
        // The later interactive job is promoted first.
        assert_eq!((position("chat"), position("gen")), (json!(1), json!(2)));
        assert_eq!(position("render"), json!(1));
        let render = get(&s, "/api/v1/jobs/render").await;
        assert_eq!(
            render["progress"],
            json!({"kind":"illustrated_render","job_id":"render","instance_id":s.instance_id,
                "session_id":SESSION,"date":"2026-11-16","set_id":"set","slot":2})
        );
        assert_eq!(render["kind"], "illustrated_render");
        assert!(!list.to_string().contains("private"));
        s.coordinator
            .lock()
            .unwrap()
            .start_next(SESSION, s.now(), Lane::Agent)
            .unwrap();
        let chat = get(&s, "/api/v1/jobs/chat").await;
        assert!(
            chat.get("queue_position").is_none(),
            "running jobs have none"
        );
        assert_eq!(get(&s, "/api/v1/jobs/gen").await["queue_position"], 1);
    }
    #[test]
    fn lease_end_drops_never_started_illustrated_date_reservations() {
        let s = crate::tests::state();
        let date = diary_domain::authentic::DiaryDate::parse("2026-11-16").unwrap();
        {
            let mut c = s.coordinator.lock().unwrap();
            c.open(SESSION, s.now()).unwrap();
            let j = c
                .admit(
                    SESSION,
                    s.now(),
                    Admission::new("queued", &"a".repeat(64), "queued", 0, JobKind::Illustrated),
                )
                .unwrap();
            s.illustrated_jobs.lock().unwrap().insert(
                j.id.clone(),
                diary_application::illustrated::JobProgress::new(SESSION.into(), date),
            );
            register(
                &s,
                &j,
                Box::new(|| panic!("ended lease must not start queued work")),
            );
        }
        s.lease_ended();
        assert!(s.starters.lock().unwrap().is_empty());
        assert!(s.illustrated_jobs.lock().unwrap().is_empty());
    }
}
