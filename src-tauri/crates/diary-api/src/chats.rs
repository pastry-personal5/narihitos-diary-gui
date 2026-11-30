//! Memory-only AI chat. The server holds one chat per client lease: fixed profile and locale, the
//! transcript and at most one running turn. Events carry only job state; clients query the chat
//! for the stage and provisional text, so a lost event never loses text. Responses and errors
//! carry codes, never model text beyond the validated reply itself.
use super::{JobDto, ServerState, app_error, failure, imports};
use axum::{
    Json,
    extract::{Path, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use diary_application::agent::{AgentErrorCode, ChatDocument, DocumentKind, Locale, Phase, Role};
use diary_application::chat::{Outcome, conversations::Purpose, workflow};
use diary_application::jobs::{Coordinator, Job};
use diary_domain::authentic::DiaryDate;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

/// Request bodies carry up to a 1 MiB document plus the message.
pub(super) const BODY_LIMIT: usize = 1_300_000;
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PurposeDto {
    #[default]
    Chat,
    ParagraphReview,
}
impl From<PurposeDto> for diary_application::chat::conversations::Purpose {
    fn from(value: PurposeDto) -> Self {
        match value {
            PurposeDto::Chat => Self::Chat,
            PurposeDto::ParagraphReview => Self::ParagraphReview,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Open {
    profile: String,
    locale: String,
    #[serde(default)]
    purpose: PurposeDto,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Doc {
    kind: String,
    date: String,
    unsaved: bool,
    body: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Turn {
    request_id: String,
    message: String,
    document: Option<Doc>,
    baseline_date: Option<String>,
}

pub(super) fn phase(p: Option<Phase>) -> Value {
    json!(p.map(|p| match p {
        Phase::PreparingContext => "preparing_context",
        Phase::StartingAgent => "starting_agent",
        Phase::WaitingForOutput => "waiting_for_output",
        Phase::ReceivingOutput => "receiving_output",
        Phase::ValidatingOutput => "validating_output",
        Phase::BetweenCandidates => "between_candidates",
        Phase::Stopping => "stopping",
        Phase::Finished => "finished",
    }))
}

fn runner(
    s: &ServerState,
) -> Result<Arc<dyn diary_application::agent::AgentRunner + Send + Sync>, Response> {
    s.agent_runner
        .clone()
        .ok_or_else(|| failure(StatusCode::SERVICE_UNAVAILABLE, "unavailable"))
}
fn json_body<T>(b: Result<Json<T>, JsonRejection>) -> Result<T, Response> {
    imports::body(b)
}

pub(super) async fn open(
    State(s): State<Arc<ServerState>>,
    headers: HeaderMap,
    b: Result<Json<Open>, JsonRejection>,
) -> Response {
    let session = match imports::authorize(&s, &headers) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let b = match json_body(b) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let (Ok(locale), true) = (Locale::parse(&b.locale), imports::opaque(&b.profile)) else {
        return failure(StatusCode::BAD_REQUEST, "invalid_input");
    };
    if runner(&s).is_err() {
        return failure(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
    }
    let Some(profiles) = s.profiles.clone() else {
        return failure(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
    };
    let chat = tokio::task::spawn_blocking(move || {
        workflow::open(
            &*profiles,
            &b.profile,
            locale,
            diary_application::chat::conversations::Purpose::from(b.purpose)
                .conversation_id(&Uuid::new_v4().to_string()),
            session,
        )
    })
    .await;
    let chat = match chat {
        Ok(Ok(chat)) => chat,
        Ok(Err(e)) => return workflow_error(&s, e),
        Err(_) => return failure(StatusCode::NOT_FOUND, "not_found"),
    };
    let response =
        json!({"chat_id":chat.id,"profile":chat.profile.alias,"locale":chat.locale.as_str()});
    workflow::replace(
        &mut s
            .conversations
            .for_id(&chat.id)
            .lock()
            .expect("chat poisoned"),
        chat,
    );
    (StatusCode::CREATED, Json(response)).into_response()
}

fn preparation_failure(
    s: &ServerState,
    kind: diary_application::agent::AgentKind,
    error: diary_application::agent::AgentError,
) -> Response {
    use diary_application::diagnostics::{
        ActionTag, AgentDetail, ErrorTag, EventCode, Level, Record,
    };
    let mut detail = AgentDetail::new(kind);
    detail.action = Some(ActionTag::Chat);
    detail.code = Some(error.0);
    s.log(
        Record::new(EventCode::AgentBlocked, Level::Warn)
            .agent(detail)
            .error(if error.0 == AgentErrorCode::Context {
                ErrorTag::Context
            } else {
                ErrorTag::Unavailable
            }),
    );
    failure(StatusCode::UNPROCESSABLE_ENTITY, error.0.as_str())
}

fn workflow_error(s: &ServerState, error: workflow::Error) -> Response {
    match error {
        workflow::Error::NotFound => failure(StatusCode::NOT_FOUND, "not_found"),
        workflow::Error::ProfileNotReady => failure(StatusCode::CONFLICT, "profile_not_ready"),
        workflow::Error::Packet(e) => failure(StatusCode::UNPROCESSABLE_ENTITY, e.0.as_str()),
        workflow::Error::Preparation { kind, error } => preparation_failure(s, kind, error),
        workflow::Error::Coordination(e) => app_error(e),
    }
}

pub(super) async fn turn(
    State(s): State<Arc<ServerState>>,
    Path(chat_id): Path<String>,
    headers: HeaderMap,
    b: Result<Json<Turn>, JsonRejection>,
) -> Response {
    let session = match imports::authorize(&s, &headers) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let b = match json_body(b) {
        Ok(b) => b,
        Err(r) => return r,
    };
    if !imports::opaque(&b.request_id) || b.message.trim().is_empty() {
        return failure(StatusCode::BAD_REQUEST, "invalid_input");
    }
    let document = match b.document.map(|d| {
        let kind = match d.kind.as_str() {
            "authentic" => DocumentKind::Authentic,
            "source" => DocumentKind::Source,
            _ => return None,
        };
        Some(ChatDocument {
            kind,
            date: DiaryDate::parse(&d.date)?,
            unsaved: d.unsaved,
            body: d.body,
        })
    }) {
        Some(None) => return failure(StatusCode::BAD_REQUEST, "invalid_input"),
        Some(Some(d)) => Some(d),
        None => None,
    };
    let runner = match runner(&s) {
        Ok(r) => r,
        Err(r) => return r,
    };
    let conversation_id = chat_id.clone();
    let baseline = if let Some(date) = b.baseline_date.as_ref() {
        let Some(date) = DiaryDate::parse(date) else {
            return failure(StatusCode::BAD_REQUEST, "invalid_input");
        };
        let Some(authentic) = &s.authentic else {
            return failure(StatusCode::SERVICE_UNAVAILABLE, "unavailable");
        };
        match authentic.capture_saved(&date) {
            Ok(diary_application::authentic::Loaded::File { revision, .. }) => {
                Some((date, Some(revision)))
            }
            Ok(diary_application::authentic::Loaded::Virtual(_)) => Some((date, None)),
            _ => return failure(StatusCode::CONFLICT, "source_busy"),
        }
    } else {
        None
    };
    let input = workflow::TurnRequest {
        chat_id,
        request_id: b.request_id,
        message: b.message,
        document,
        baseline_date: b.baseline_date,
    };
    let request = match input.request(
        &s.conversations
            .for_id(&conversation_id)
            .lock()
            .expect("chat poisoned"),
        &session,
    ) {
        Ok(request) => request,
        Err(e) => return workflow_error(&s, e),
    };
    let prepared = match input.prepare(request, &*runner) {
        Ok(prepared) => prepared,
        Err(e) => return workflow_error(&s, e),
    };
    let job_id = Uuid::new_v4().to_string();
    let mut c = s.coordinator.lock().expect("coordinator poisoned");
    let job = match prepared.admit(&mut c, &session, s.now(), &job_id) {
        Ok(j) => j,
        Err(e) => return workflow_error(&s, e),
    };
    let response = json!({"job":JobDto::from(job.clone())});
    if job.id != job_id {
        return (StatusCode::ACCEPTED, Json(response)).into_response();
    }
    let started = prepared.start(
        &mut c,
        &mut s
            .conversations
            .for_id(&conversation_id)
            .lock()
            .expect("chat poisoned"),
        &session,
        s.now(),
        &job,
    );
    let workflow::StartedTurn {
        running,
        prepared,
        run,
        shared,
    } = match started {
        workflow::StartOutcome::Running(started) => *started,
        workflow::StartOutcome::Closed(cancelled) => {
            if let Some(job) = cancelled {
                imports::publish(&s, &mut c, &session, &job);
            }
            return failure(StatusCode::NOT_FOUND, "not_found");
        }
    };
    imports::publish(&s, &mut c, &session, &running);
    let worker = s.clone();
    let worker_session = session.clone();
    // Register under the coordinator lock so promotion cannot race admission.
    super::jobs::register(
        &s,
        &job.clone(),
        Box::new(move || {
            let s = worker;
            tokio::task::spawn_blocking(move || {
                if let Some(chat) = s
                    .conversations
                    .for_id(&conversation_id)
                    .lock()
                    .unwrap()
                    .as_mut()
                {
                    chat.observe_started(&job.id, s.now());
                }
                let notify_state = s.clone();
                let (notify_session, notify_job) = (session.clone(), job.id.clone());
                let mut notify = move || {
                    let mut c = notify_state
                        .coordinator
                        .lock()
                        .expect("coordinator poisoned");
                    if let Ok(j) = c.touch(&notify_session, notify_state.now(), &notify_job) {
                        imports::publish(&notify_state, &mut c, &notify_session, &j);
                    }
                };
                let clock_state = s.clone();
                let profile = prepared.request().profile().clone();
                let input_changed = baseline.is_some_and(|(date, expected)| {
                    match s
                        .authentic
                        .as_ref()
                        .and_then(|a| a.capture_saved(&date).ok())
                    {
                        Some(diary_application::authentic::Loaded::File { revision, .. }) => {
                            expected.as_ref() != Some(&revision)
                        }
                        Some(diary_application::authentic::Loaded::Virtual(_)) => {
                            expected.is_some()
                        }
                        _ => true,
                    }
                });
                let result = if run.token().is_cancelled() {
                    Err(diary_application::agent::AgentErrorCode::Cancelled.into())
                } else if input_changed {
                    {
                        let mut c = s.coordinator.lock().unwrap();
                        let _ = c.fail(&session, s.now(), &job.id, "input_changed");
                    }
                    Err(diary_application::agent::AgentErrorCode::Unavailable.into())
                } else if runner.check(&profile).status
                    != diary_application::agent::ProfileStatus::Ready
                {
                    {
                        let mut c = s.coordinator.lock().unwrap();
                        let _ = c.fail(&session, s.now(), &job.id, "profile_unavailable");
                    }
                    Err(diary_application::agent::AgentErrorCode::Unavailable.into())
                } else {
                    diary_application::run::execute(
                        &*runner,
                        prepared,
                        &run,
                        &shared,
                        &move || clock_state.now(),
                        &mut notify,
                    )
                };
                let terminal = workflow::finish(
                    &mut s
                        .conversations
                        .for_id(&conversation_id)
                        .lock()
                        .expect("chat poisoned"),
                    &job.id,
                    result,
                    s.now(),
                );
                super::jobs::finish(&s, &session, &job.id, terminal);
            });
        }),
    );
    drop(c);
    super::jobs::advance(&s, &worker_session, diary_application::jobs::Lane::Agent);
    (StatusCode::ACCEPTED, Json(response)).into_response()
}

pub(super) async fn get(
    State(s): State<Arc<ServerState>>,
    Path(chat_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let session = match imports::authorize(&s, &headers) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let mut coordinator = s.coordinator.lock().unwrap();
    let guard = s
        .conversations
        .for_id(&chat_id)
        .lock()
        .expect("chat poisoned");
    let Some(chat) = guard
        .as_ref()
        .filter(|c| c.id == chat_id && c.session == session)
    else {
        return failure(StatusCode::NOT_FOUND, "not_found");
    };
    let turn = chat.turn().map(|t| {
        let snap = t.shared.lock().expect("snapshot poisoned");
        let (state, code) = match t.outcome {
            Outcome::Running => (
                if coordinator
                    .get(&session, s.now(), &t.job_id)
                    .is_ok_and(|j| j.state == diary_application::jobs::JobState::Queued)
                {
                    "queued"
                } else {
                    "running"
                },
                None,
            ),
            Outcome::Done => ("done", None),
            Outcome::Failed(AgentErrorCode::Cancelled) => ("cancelled", None),
            Outcome::Failed(c) => ("failed", Some(c.as_str())),
        };
        let code = coordinator
            .get(&session, s.now(), &t.job_id)
            .ok()
            .and_then(|j| j.error_code)
            .or(code);
        json!({"job_id":t.job_id,"state":state,"error_code":code,"stage":phase(snap.phase),
            "revision":snap.revision,
            "provisional":(t.outcome == Outcome::Running).then(|| snap.text.clone())})
    });
    Json(json!({
        "chat_id":chat.id,"profile":chat.profile.alias,"type":chat.profile.kind.asset_dir(),
        "locale":chat.locale.as_str(),
        "transcript":chat.transcript().iter().map(|t| json!({"role":match t.role {
            Role::User => "user", Role::Assistant => "assistant"}, "text":t.text})).collect::<Vec<_>>(),
        "turn":turn,
    }))
    .into_response()
}

pub(super) async fn close(
    State(s): State<Arc<ServerState>>,
    Path(chat_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let session = match imports::authorize(&s, &headers) {
        Ok(id) => id,
        Err(r) => return r,
    };
    let mut c = s.coordinator.lock().unwrap();
    let kind = match diary_application::chat::conversations::Purpose::of(&chat_id) {
        diary_application::chat::conversations::Purpose::Chat => {
            diary_application::jobs::JobKind::Chat
        }
        _ => diary_application::jobs::JobKind::ParagraphReview,
    };
    if let Ok(Some(job)) = c.active_for(
        &session,
        s.now(),
        kind,
        &diary_application::jobs::JobOrigin::Chat(chat_id.clone()),
    ) && job.state == diary_application::jobs::JobState::Queued
    {
        s.starters.lock().unwrap().remove(&job.id);
        if let Ok(j) = c.cancel(&session, s.now(), &job.id) {
            imports::publish(&s, &mut c, &session, &j);
        }
    }
    workflow::close(
        &mut s
            .conversations
            .for_id(&chat_id)
            .lock()
            .expect("chat poisoned"),
        &session,
        &chat_id,
    );
    Json(json!({})).into_response()
}

#[cfg(test)]
mod tests;

/// Cancels the active turn that owns this job; `None` otherwise (generic path, as for a
/// finished turn).
pub(super) fn cancel(
    s: &ServerState,
    c: &mut Coordinator,
    id: &str,
    current: &Job,
) -> Option<Response> {
    let mut owned = false;
    s.conversations.each(|chat| {
        owned |= chat.turn().is_some_and(|t| t.job_id == current.id);
    });
    if !owned || current.state.is_terminal() {
        return None;
    }
    s.conversations.each(|chat| {
        chat.cancel_job(&current.id);
    });
    if let Ok(j) = c.touch(id, s.now(), &current.id) {
        imports::publish(s, c, id, &j);
    }
    Some(match c.get(id, s.now(), &current.id) {
        Ok(j) => Json(JobDto::from(j)).into_response(),
        Err(e) => app_error(e),
    })
}
/// Discovery never includes transcript, document, prompt or provisional output.
pub(super) fn progress(
    s: &ServerState,
    session: &str,
    job: &diary_application::jobs::Job,
) -> Option<Value> {
    // User-chat discovery must never adopt a Paragraph Review conversation: its progress has
    // its own kind.
    purpose_progress(s, session, job, Purpose::Chat, "chat")
}
pub(super) fn paragraph_review_progress(
    s: &ServerState,
    session: &str,
    job: &diary_application::jobs::Job,
) -> Option<Value> {
    purpose_progress(
        s,
        session,
        job,
        Purpose::ParagraphReview,
        "paragraph_review",
    )
}
fn purpose_progress(
    s: &ServerState,
    session: &str,
    job: &diary_application::jobs::Job,
    purpose: Purpose,
    kind: &str,
) -> Option<Value> {
    let guard = s
        .conversations
        .slot(purpose)
        .lock()
        .expect("conversation poisoned");
    conversation_progress(s, session, job, guard.as_ref()?, kind)
}
fn conversation_progress(
    s: &ServerState,
    session: &str,
    job: &diary_application::jobs::Job,
    chat: &diary_application::chat::Chat,
    kind: &str,
) -> Option<Value> {
    if chat.session != session {
        return None;
    }
    let turn = chat.turn().filter(|t| t.job_id == job.id)?;
    let request_id = turn.request_id.as_ref()?;
    let snap = turn.shared.lock().expect("snapshot poisoned");
    let code = match turn.outcome {
        Outcome::Failed(code) => Some(code.as_str()),
        _ => None,
    };
    let code = job.error_code.or(code);
    Some(json!({
        "kind":kind, "job_id":job.id, "request_id":request_id,
        "instance_id":s.instance_id, "session_id":session, "chat_id":chat.id,
        "origin_date":turn.origin_date, "profile_id":chat.profile.alias,
        "locale":chat.locale.as_str(), "phase":phase(snap.phase),
        "elapsed_ms":if job.state == diary_application::jobs::JobState::Queued { 0 } else { turn.finished_at.unwrap_or_else(||s.now()).saturating_sub(turn.started_at) },
        "last_agent_activity_at":snap.last_activity_at,
        "silence_ms":turn.finished_at.unwrap_or_else(||s.now()).saturating_sub(snap.last_activity_at.unwrap_or(turn.started_at)),
        "cancellation_requested":turn.run.token().is_cancelled(), "error_code":code
    }))
}
