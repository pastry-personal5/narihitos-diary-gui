//! Status probe and the client session lifecycle: open, heartbeat, close.
use super::*;
use diary_application::jobs::{
    HEARTBEAT_INTERVAL_MS, LEASE_DURATION_MS, MAX_BUSINESS_JOBS, MAX_EVENT_BYTES, MAX_REPLAY_BYTES,
    MAX_REPLAY_EVENTS, MAX_TRANSIENT_BYTES, RESERVED_SAVE_SLOTS,
};

pub(crate) async fn status(State(s): State<Arc<ServerState>>) -> Json<Value> {
    Json(
        json!({"instance_id":s.instance_id,"workspace_key":s.workspace_key,"server_version":env!("CARGO_PKG_VERSION"),"api_version":1,"api_minor":0,"config_schema_version":1,"storage_ready":s.storage_ready,"capabilities":["status","sessions","jobs","events","chat","generation","candidate_review"],"limits":{"http_bytes":10485760,"event_bytes":MAX_EVENT_BYTES,"replay_events":MAX_REPLAY_EVENTS,"replay_bytes":MAX_REPLAY_BYTES,"transient_bytes":MAX_TRANSIENT_BYTES,"business_jobs":MAX_BUSINESS_JOBS,"reserved_save_slots":RESERVED_SAVE_SLOTS,"agent_lane_depth":diary_application::jobs::Lane::Agent.depth(),"image_lane_depth":diary_application::jobs::Lane::Image.depth(),"illustrated_slot_candidates":24,"sse_connections":4,"candidate_jobs":5,"candidate_bytes":8388608}}),
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpenSession {
    session_id: Option<String>,
}
pub(crate) async fn open_session(
    State(s): State<Arc<ServerState>>,
    Extension(trace): Extension<TraceId>,
    payload: Result<Json<OpenSession>, axum::extract::rejection::JsonRejection>,
) -> Response {
    s.expire_leases(s.now());
    let input = match payload {
        Ok(Json(input)) => input,
        Err(error) => {
            return failure(
                if error.status() == StatusCode::UNSUPPORTED_MEDIA_TYPE {
                    StatusCode::UNSUPPORTED_MEDIA_TYPE
                } else if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
                    StatusCode::PAYLOAD_TOO_LARGE
                } else {
                    StatusCode::BAD_REQUEST
                },
                "invalid_input",
            );
        }
    };
    let id = input
        .session_id
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    if Uuid::parse_str(&id).is_err() {
        return failure(StatusCode::BAD_REQUEST, "invalid_input");
    }
    let mut coordinator = s.coordinator.lock().expect("coordinator poisoned");
    match coordinator.open(&id, s.now()) {
        Ok(()) => {
            #[cfg(feature = "scaffold-smoke")]
            if let Err(error) = smoke::admit(&mut coordinator, &id, s.now()) {
                return app_error(error);
            }
            s.log(in_session(
                traced(EventCode::SessionOpened, Level::Info, &trace),
                &id,
            ));
            Json(json!({"session_id":id,"heartbeat_interval_ms":HEARTBEAT_INTERVAL_MS,"lease_duration_ms":LEASE_DURATION_MS}))
                .into_response()
        }
        Err(e) => {
            if e == Error::ClientBusy {
                s.log(traced(EventCode::ClientBusy, Level::Warn, &trace).error(ErrorTag::Busy));
            }
            app_error(e)
        }
    }
}
pub(crate) fn session(headers: &HeaderMap) -> Result<&str, Error> {
    header(headers, "x-diary-session")
        .filter(|id| Uuid::parse_str(id).is_ok())
        .ok_or(Error::SessionExpired)
}
pub(crate) async fn heartbeat(
    State(s): State<Arc<ServerState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if session(&headers).ok() != Some(id.as_str()) {
        return failure(StatusCode::UNAUTHORIZED, "session_expired");
    }
    match s
        .coordinator
        .lock()
        .expect("coordinator poisoned")
        .heartbeat(&id, s.now())
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => app_error(e),
    }
}
pub(crate) async fn close_session(
    State(s): State<Arc<ServerState>>,
    Extension(trace): Extension<TraceId>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if session(&headers).ok() != Some(id.as_str()) {
        return failure(StatusCode::UNAUTHORIZED, "session_expired");
    }
    let active = {
        let mut c = s.coordinator.lock().expect("coordinator poisoned");
        let active = match c.begin_close(&id, s.now()) {
            Ok(job) => job,
            Err(e) => return app_error(e),
        };
        for job in &active {
            if job.state == JobState::Queued {
                s.starters.lock().unwrap().remove(&job.id);
                let _ = c.cancel(&id, s.now(), &job.id);
                s.illustrated_jobs.lock().unwrap().remove(&job.id);
                s.render_jobs.lock().unwrap().remove(&job.id);
            }
            if let Some(render) = s.render_jobs.lock().unwrap().get(&job.id) {
                diary_application::agent::Run::from(render.cancel.clone()).request_cancel();
            }
            if let Some(p) = s.illustrated_jobs.lock().unwrap().get(&job.id) {
                p.run.request_cancel();
            }
            s.generations
                .lock()
                .expect("generations poisoned")
                .cancel_job(&id, &job.id);
            s.conversations.each(|chat| {
                chat.cancel_job(&job.id);
            });
        }
        active
    };
    for job in active {
        let acknowledgement = tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                let state =
                    s.coordinator
                        .lock()
                        .expect("coordinator poisoned")
                        .get(&id, s.now(), &job.id);
                match state {
                    Ok(job) if job.state.is_terminal() => break,
                    Err(_) => break,
                    _ => {}
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await;
        if acknowledgement.is_err() {
            return failure(StatusCode::SERVICE_UNAVAILABLE, "busy");
        }
    }
    match s
        .coordinator
        .lock()
        .expect("coordinator poisoned")
        .close(&id, s.now())
    {
        Ok(()) => {
            s.lease_ended();
            s.log(in_session(
                traced(EventCode::SessionClosed, Level::Info, &trace),
                &id,
            ));
            StatusCode::NO_CONTENT.into_response()
        }
        Err(e) => app_error(e),
    }
}
