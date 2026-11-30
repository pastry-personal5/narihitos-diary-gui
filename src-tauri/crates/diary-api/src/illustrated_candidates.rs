//! Durable picks and independently scheduled image candidates.
use super::*;
use axum::extract::rejection::JsonRejection;
use diary_application::{
    agent::CancelToken,
    illustrated::{Error as CandidateError, RenderTask},
    jobs::Lane,
};
use diary_domain::authentic::DiaryDate;
pub(super) struct RenderJob {
    pub session: String,
    pub task: RenderTask,
    pub cancel: CancelToken,
}
fn date(s: &str) -> Result<DiaryDate, Response> {
    DiaryDate::parse(s).ok_or_else(|| failure(StatusCode::BAD_REQUEST, "invalid_input"))
}
fn error(e: CandidateError) -> Response {
    failure(
        match e {
            CandidateError::NotFound => StatusCode::NOT_FOUND,
            CandidateError::Invalid => StatusCode::BAD_REQUEST,
            CandidateError::Busy => StatusCode::CONFLICT,
            _ => StatusCode::SERVICE_UNAVAILABLE,
        },
        match e {
            CandidateError::NotFound => "not_found",
            CandidateError::Invalid => "invalid_input",
            CandidateError::Busy => "busy",
            _ => "unavailable",
        },
    )
}
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, CandidateError> + Send + 'static,
) -> Result<T, CandidateError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| CandidateError::Storage)?
}
/// Where a render job is in its set; never its prompt or engine. `slot` is 0-based.
pub(super) fn render_progress(s: &ServerState, session: &str, id: &str) -> Option<Value> {
    let jobs = s.render_jobs.lock().unwrap();
    let r = jobs.get(id).filter(|r| r.session == session)?;
    Some(json!({
        "kind":"illustrated_render", "job_id":id, "instance_id":s.instance_id,
        "session_id":session, "date":r.task.date.to_string(), "set_id":r.task.set_id,
        "slot":r.task.slot,
    }))
}
pub(super) fn schedule(s: &Arc<ServerState>, session: &str) {
    let s = s.clone();
    let session = session.to_owned();
    tokio::task::spawn_blocking(move || top_up(&s, &session));
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SetInput {
    set_id: String,
    request_id: Option<String>,
    candidate_id: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PhotoQuery {
    set_id: String,
}

pub(super) fn top_up(s: &Arc<ServerState>, session: &str) {
    let Some(store) = s.candidates.clone() else {
        return;
    };
    // Serializes admissions only, never rendering; no filesystem I/O under coordinator lock.
    let _admission = s.render_admission.lock().unwrap();
    loop {
        let available = {
            s.coordinator
                .lock()
                .unwrap()
                .lane_available(session, s.now(), Lane::Image)
                .unwrap_or(false)
        };
        if !available {
            break;
        }
        let task = match store.next() {
            Ok(Some(t)) => t,
            _ => break,
        };
        let id = Uuid::new_v4().to_string();
        let mut c = s.coordinator.lock().unwrap();
        let job = match c.admit(
            session,
            s.now(),
            diary_application::jobs::Admission::new(
                &id,
                &"a".repeat(64),
                &id,
                0,
                JobKind::IllustratedRender,
            )
            .origin(JobOrigin::Date(task.date)),
        ) {
            Ok(j) => j,
            Err(_) => {
                drop(c);
                let _ = store.defer(&task);
                break;
            }
        };
        let cancel = CancelToken::default();
        s.render_jobs.lock().unwrap().insert(
            id.clone(),
            RenderJob {
                session: session.into(),
                task: task.clone(),
                cancel: cancel.clone(),
            },
        );
        let worker = s.clone();
        let lease = session.to_owned();
        let candidates = store.clone();
        jobs::register(
            s,
            &job,
            Box::new(move || {
                tokio::task::spawn_blocking(move || {
                    let seed =
                        u32::from_le_bytes(Uuid::new_v4().as_bytes()[..4].try_into().unwrap());
                    let result = if cancel.is_cancelled() {
                        Err(diary_application::image::EngineError::Cancelled)
                    } else {
                        worker.images.render(
                            &task.engine,
                            &diary_application::image::RenderRequest {
                                prompt: task.prompt.clone(),
                                seed,
                                cancel: cancel.clone(),
                            },
                        )
                    };
                    let (state, code) = match result {
                        Ok(image) => {
                            let candidate = Uuid::new_v4().to_string();
                            if cancel.is_cancelled() {
                                let _ = candidates.completed(&task, None);
                                (JobState::Cancelled, None)
                            } else {
                                match candidates
                                    .completed(&task, Some((&candidate, image.seed, &image.path)))
                                {
                                    Ok(()) => (JobState::Succeeded, None),
                                    Err(CandidateError::NotFound) => (JobState::Cancelled, None),
                                    Err(_) => (JobState::Failed, Some("storage_failed")),
                                }
                            }
                        }
                        Err(e) => {
                            let _ = candidates.completed(&task, None);
                            if cancel.is_cancelled()
                                || e == diary_application::image::EngineError::Cancelled
                            {
                                (JobState::Cancelled, None)
                            } else {
                                (
                                    JobState::Failed,
                                    Some(match e {
                                        diary_application::image::EngineError::Busy => {
                                            "engine_busy"
                                        }
                                        diary_application::image::EngineError::Unavailable => {
                                            "engine_unavailable"
                                        }
                                        _ => "render_failed",
                                    }),
                                )
                            }
                        }
                    };
                    let mut record = Record::new(
                        EventCode::JobFinished,
                        if state == JobState::Failed {
                            Level::Warn
                        } else {
                            Level::Info
                        },
                    );
                    record.job = OpaqueId::parse(&id);
                    record.session = OpaqueId::parse(&lease);
                    if let Some(code) = code {
                        record = record.error(match code {
                            "engine_busy" => ErrorTag::EngineBusy,
                            "engine_unavailable" => ErrorTag::EngineUnavailable,
                            "storage_failed" => ErrorTag::StorageFailed,
                            _ => ErrorTag::RenderFailed,
                        });
                    }
                    worker.log(record);
                    worker.render_jobs.lock().unwrap().remove(&id);
                    if let Some(code) = code {
                        let _ = worker.coordinator.lock().unwrap().fail(
                            &lease,
                            worker.now(),
                            &id,
                            code,
                        );
                    }
                    jobs::finish(&worker, &lease, &id, state);
                    top_up(&worker, &lease);
                });
            }),
        );
        imports::publish(s, &mut c, session, &job);
    }
    drop(_admission);
    jobs::advance(s, session, Lane::Image);
}
pub(super) fn cancel(
    s: &ServerState,
    c: &mut Coordinator,
    session: &str,
    current: &Job,
) -> Option<Response> {
    let renders = s.render_jobs.lock().unwrap();
    let j = renders.get(&current.id)?;
    if j.session != session {
        return None;
    }
    let changed = diary_application::agent::Run::from(j.cancel.clone()).request_cancel();
    if changed && let Ok(j) = c.touch(session, s.now(), &current.id) {
        imports::publish(s, c, session, &j);
    }
    Some(match c.get(session, s.now(), &current.id) {
        Ok(job) => Json(JobDto::from(job)).into_response(),
        Err(e) => app_error(e),
    })
}
fn cancel_set(s: &Arc<ServerState>, session: &str, set: &str) {
    let mut c = s.coordinator.lock().unwrap();
    let mut renders = s.render_jobs.lock().unwrap();
    let ids: Vec<_> = renders
        .iter()
        .filter(|(_, r)| r.task.set_id == set)
        .map(|(id, _)| id.clone())
        .collect();
    for id in ids {
        if let Some(r) = renders.get(&id) {
            diary_application::agent::Run::from(r.cancel.clone()).request_cancel();
        }
        if c.get(session, s.now(), &id)
            .is_ok_and(|j| j.state == JobState::Queued)
        {
            s.starters.lock().unwrap().remove(&id);
            renders.remove(&id);
            if let Ok(j) = c.cancel(session, s.now(), &id) {
                imports::publish(s, &mut c, session, &j);
            }
        }
    }
}
pub(super) async fn get(
    State(s): State<Arc<ServerState>>,
    Path(d): Path<String>,
    headers: HeaderMap,
) -> Response {
    let session = match imports::authorize(&s, &headers) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let d = match date(&d) {
        Ok(d) => d,
        Err(r) => return r,
    };
    let Some(store) = s.candidates.clone() else {
        return error(CandidateError::Unavailable);
    };
    let set = match blocking(move || store.get(d)).await {
        Ok(Some(v)) => v,
        Ok(None) => return error(CandidateError::NotFound),
        Err(e) => return error(e),
    };
    let authentic = s.authentic.clone();
    let current = blocking(move || Ok(authentic.and_then(|a| a.capture_saved(&d).ok())))
        .await
        .ok()
        .flatten();
    let stale = match current {
        Some(diary_application::authentic::Loaded::File { revision, .. }) => {
            revision.sequence != set.entry.source_revision
                || revision.sha256 != set.entry.source_sha256
        }
        Some(diary_application::authentic::Loaded::Virtual(_)) => true,
        None => false,
    };
    let renders = {
        let mut c = s.coordinator.lock().unwrap();
        s.render_jobs.lock().unwrap().iter().filter(|(_,r)| r.session==session && r.task.set_id==set.entry.id)
            .filter_map(|(id,r)| c.get(&session,s.now(),id).ok().map(|j| json!({"id":id,"slot":r.task.slot+1,"state":if j.state==JobState::Queued {"queued"} else {"running"}}))).collect::<Vec<_>>()
    };
    Json(json!({"date":d.to_string(),"set_id":set.entry.id,"created_at":set.entry.created_at,"markdown":set.entry.body,"stale":stale,"bytes":set.bytes,"renders":renders,
        "slots":set.slots.iter().enumerate().map(|(i,slot)|json!({"index":i+1,"alt":slot.alt,"pick":slot.pick,"queued":slot.owed+slot.pending,"candidates":slot.candidates.iter().map(|c|json!({"id":c.id,"seed":c.seed})).collect::<Vec<_>>()})).collect::<Vec<_>>() })).into_response()
}
pub(super) async fn reroll(
    State(s): State<Arc<ServerState>>,
    Path((d, slot)): Path<(String, usize)>,
    headers: HeaderMap,
    b: Result<Json<SetInput>, JsonRejection>,
) -> Response {
    let session = match imports::authorize(&s, &headers) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let b = match imports::body(b) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let d = match date(&d) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(request) = b.request_id.filter(|r| imports::opaque(r)) else {
        return error(CandidateError::Invalid);
    };
    let Some(store) = s.candidates.clone() else {
        return error(CandidateError::Unavailable);
    };
    let count = s
        .illustrated
        .as_ref()
        .map(|(_, s)| s.candidates)
        .unwrap_or(3);
    match blocking(move || store.reroll(d, &b.set_id, slot.wrapping_sub(1), count, &request)).await
    {
        Ok(()) => {
            schedule(&s, &session);
            Json(json!({"ok":true})).into_response()
        }
        Err(e) => error(e),
    }
}
pub(super) async fn pick(
    State(s): State<Arc<ServerState>>,
    Path((d, slot)): Path<(String, usize)>,
    headers: HeaderMap,
    b: Result<Json<SetInput>, JsonRejection>,
) -> Response {
    if let Err(r) = imports::authorize(&s, &headers) {
        return r;
    }
    let b = match imports::body(b) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let d = match date(&d) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(store) = s.candidates.clone() else {
        return error(CandidateError::Unavailable);
    };
    match blocking(move || {
        store.pick(
            d,
            &b.set_id,
            slot.wrapping_sub(1),
            b.candidate_id.as_deref().unwrap_or(""),
        )
    })
    .await
    {
        Ok(()) => Json(json!({"ok":true})).into_response(),
        Err(e) => error(e),
    }
}
pub(super) async fn publish(
    State(s): State<Arc<ServerState>>,
    Path(d): Path<String>,
    headers: HeaderMap,
    b: Result<Json<SetInput>, JsonRejection>,
) -> Response {
    finish_set(s, d, headers, b, true).await
}
pub(super) async fn discard(
    State(s): State<Arc<ServerState>>,
    Path(d): Path<String>,
    headers: HeaderMap,
    b: Result<Json<SetInput>, JsonRejection>,
) -> Response {
    finish_set(s, d, headers, b, false).await
}
async fn finish_set(
    s: Arc<ServerState>,
    d: String,
    headers: HeaderMap,
    b: Result<Json<SetInput>, JsonRejection>,
    publish: bool,
) -> Response {
    let session = match imports::authorize(&s, &headers) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let b = match imports::body(b) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let d = match date(&d) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(store) = s.candidates.clone() else {
        return error(CandidateError::Unavailable);
    };
    let set_id = b.set_id.clone();
    let result = blocking(move || {
        if publish {
            store.publish(d, &set_id)
        } else {
            store.discard(d, &set_id)
        }
    })
    .await;
    match result {
        Ok(()) => {
            cancel_set(&s, &session, &b.set_id);
            schedule(&s, &session);
            Json(json!({"ok":true})).into_response()
        }
        Err(e) => error(e),
    }
}
pub(super) async fn photo(
    State(s): State<Arc<ServerState>>,
    Path((d, slot, candidate)): Path<(String, usize, String)>,
    Query(q): Query<PhotoQuery>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = imports::authorize(&s, &headers) {
        return r;
    }
    let d = match date(&d) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(store) = s.candidates.clone() else {
        return error(CandidateError::Unavailable);
    };
    match blocking(move || store.photo(d, &q.set_id, slot.wrapping_sub(1), &candidate)).await {
        Ok(bytes) => (
            [("content-type", "image/png"), ("cache-control", "no-store")],
            bytes,
        )
            .into_response(),
        Err(e) => error(e),
    }
}
