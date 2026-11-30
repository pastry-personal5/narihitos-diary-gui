//! Closed, body-less progress projection. Import and harness jobs have no progress.
use super::{Job, JobKind, JobOrigin, JobState, generation, valid_id};
use diary_application::agent::{AgentErrorCode, Locale};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AiProgress {
    Illustrated(IllustratedProgress),
    Generation(generation::Progress),
    /// Chat and paragraph-review progress share one shape; `kind` tells them apart.
    Chat(ChatProgress),
    Export(ExportProgress),
    Render(RenderProgress),
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportProgress {
    pub kind: String,
    pub job_id: String,
    pub instance_id: String,
    pub session_id: String,
    pub target: String,
    pub content_kind: String,
    pub date: String,
    pub reason: Option<String>,
    pub stage: Option<String>,
    pub photos_uploaded: u32,
    pub paused: bool,
    pub uncertain: bool,
}

/// `slot` is 0-based.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderProgress {
    pub kind: String,
    pub job_id: String,
    pub instance_id: String,
    pub session_id: String,
    pub date: String,
    pub set_id: String,
    pub slot: u32,
}
/// Photos per Illustrated version (`diary_domain::illustrated::MAX_PHOTOS`).
const MAX_PHOTOS: u32 = 99;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IllustratedProgress {
    pub job_id: String,
    pub instance_id: String,
    pub session_id: String,
    pub kind: String,
    pub origin_date: String,
    pub phase: String,
    pub photo_index: usize,
    pub photo_count: usize,
    pub error_code: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatProgress {
    pub kind: String,
    pub job_id: String,
    pub request_id: String,
    pub instance_id: String,
    pub session_id: String,
    pub chat_id: String,
    pub origin_date: Option<String>,
    pub profile_id: String,
    pub locale: String,
    pub phase: Option<String>,
    pub elapsed_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silence_ms: Option<u64>,
    pub last_agent_activity_at: Option<u64>,
    pub cancellation_requested: bool,
    pub error_code: Option<String>,
}

#[derive(Deserialize)]
pub struct WireJob {
    id: String,
    sequence: u64,
    state: JobState,
    kind: JobKind,
    #[serde(default)]
    lane: Option<super::types::Lane>,
    #[serde(default)]
    origin: Option<JobOrigin>,
    #[serde(default, deserialize_with = "super::types::job_error")]
    error_code: Option<String>,
    progress: Option<AiProgress>,
    #[serde(default)]
    queue_position: Option<u16>,
    #[serde(default, deserialize_with = "completion_order")]
    completion_order: Option<u64>,
}

// A missing read field is allowed for older servers. An explicit null is malformed.
fn completion_order<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    u64::deserialize(d).map(Some)
}

impl TryFrom<WireJob> for Job {
    type Error = &'static str;
    fn try_from(w: WireJob) -> Result<Self, Self::Error> {
        if !valid_id(&w.id) || w.sequence == 0 {
            return Err("invalid job identity");
        }
        let expected_lane = match w.kind {
            JobKind::Chat
            | JobKind::ParagraphReview
            | JobKind::Generation
            | JobKind::Illustrated => Some(super::Lane::Agent),
            JobKind::IllustratedRender => Some(super::Lane::Image),
            _ => None,
        };
        if w.lane.is_some() && w.lane != expected_lane {
            return Err("invalid job lane");
        }
        let valid = match &w.progress {
            Some(AiProgress::Illustrated(p)) => {
                p.job_id == w.id
                    && valid_id(&p.instance_id)
                    && valid_id(&p.session_id)
                    && p.kind == "illustrated"
                    && super::validate::date_shape(&p.origin_date)
                    && p.photo_index <= p.photo_count
                    && p.photo_count <= 99
                    && (p.phase != "photo" || p.photo_index > 0)
                    && (p.phase != "text" || (p.photo_index == 0 && p.photo_count == 0))
                    && ["text", "photo", "stopping", "finished"].contains(&p.phase.as_str())
                    && p.error_code.as_deref().is_none_or(|e| {
                        [
                            "cancelled",
                            "agent_failed",
                            "render_failed",
                            "no_authentic",
                            "invalid_illustrated",
                            "unavailable",
                            "profile_unavailable",
                            "engine_unavailable",
                            "source_busy",
                            "input_changed",
                            "review_active",
                            "engine_busy",
                        ]
                        .contains(&e)
                    })
            }
            None => true,
            Some(AiProgress::Chat(p)) => {
                ["chat", "paragraph_review"].contains(&p.kind.as_str())
                    && p.job_id == w.id
                    && valid_id(&p.chat_id)
                    && p.origin_date
                        .as_deref()
                        .is_none_or(super::validate::date_shape)
                    && common(
                        &p.request_id,
                        &p.instance_id,
                        &p.session_id,
                        &p.profile_id,
                        &p.locale,
                        p.phase.as_deref(),
                        p.error_code.as_deref(),
                    )
            }
            Some(AiProgress::Generation(p)) => {
                let n = u16::from(p.requested_count);
                p.kind == "generation"
                    && p.job_id == w.id
                    && (1..=5).contains(&n)
                    && super::validate::date_shape(&p.origin_date)
                    && common(
                        &p.request_id,
                        &p.instance_id,
                        &p.session_id,
                        &p.profile_id,
                        &p.locale,
                        p.phase.as_deref(),
                        p.error_code.as_deref(),
                    )
                    && u16::from(p.finished_count)
                        == u16::from(p.ready_count)
                            + u16::from(p.failed_count)
                            + u16::from(p.cancelled_count)
                    && u16::from(p.finished_count) + u16::from(p.not_started_count) <= n
                    && p.candidate_index.is_none_or(|i| i > 0 && u16::from(i) <= n)
                    && p.candidate_ids.len() == usize::from(p.ready_count)
                    && p.candidate_ids
                        .iter()
                        .all(|id| (1..=n).any(|i| *id == format!("{}-{i}", w.id)))
                    && p.candidate_ids
                        .iter()
                        .collect::<std::collections::HashSet<_>>()
                        .len()
                        == p.candidate_ids.len()
                    && p.baseline_revision.as_ref().is_none_or(|r| {
                        r.sequence > 0
                            && r.sha256.len() == 64
                            && r.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                    })
            }
            Some(AiProgress::Export(p)) => {
                p.kind == "export"
                    && p.job_id == w.id
                    && valid_id(&p.instance_id)
                    && valid_id(&p.session_id)
                    && super::validate::date_shape(&p.date)
                    && ["authentic", "illustrated"].contains(&p.content_kind.as_str())
                    && p.reason.as_deref().is_none_or(tag)
                    && p.stage.as_deref().is_none_or(tag)
                    && p.photos_uploaded <= MAX_PHOTOS
                    && !(p.paused && p.uncertain)
            }
            Some(AiProgress::Render(p)) => {
                p.kind == "illustrated_render"
                    && p.job_id == w.id
                    && valid_id(&p.instance_id)
                    && valid_id(&p.session_id)
                    && valid_id(&p.set_id)
                    && super::validate::date_shape(&p.date)
                    && p.slot < MAX_PHOTOS
            }
        };
        // Progress belongs to the job's own kind.
        let matches_kind = match &w.progress {
            None => true,
            Some(AiProgress::Illustrated(_)) => w.kind == JobKind::Illustrated,
            Some(AiProgress::Generation(_)) => w.kind == JobKind::Generation,
            Some(AiProgress::Chat(p)) => match p.kind.as_str() {
                "chat" => w.kind == JobKind::Chat,
                _ => w.kind == JobKind::ParagraphReview,
            },
            Some(AiProgress::Export(p)) => match p.target.as_str() {
                "icloud" => w.kind == JobKind::IcloudExport,
                "notion" => w.kind == JobKind::NotionExport,
                _ => false,
            },
            Some(AiProgress::Render(_)) => w.kind == JobKind::IllustratedRender,
        };
        if !valid || !matches_kind {
            return Err("invalid job progress");
        }
        let depth = match expected_lane {
            Some(super::Lane::Agent) => 8,
            Some(super::Lane::Image) => 64,
            None => 0,
        };
        if w.queue_position
            .is_some_and(|p| p == 0 || p > depth || !matches!(w.state, JobState::Queued))
        {
            return Err("invalid queue position");
        }
        if w.completion_order.is_some_and(|order| {
            order == 0
                || order > diary_application::jobs::MAX_COMPLETION_ORDER
                || matches!(w.state, JobState::Queued | JobState::Running)
        }) {
            return Err("invalid completion order");
        }
        let origin_valid = match &w.origin {
            None => true,
            Some(JobOrigin::Date(d)) => super::validate::date_shape(d),
            Some(JobOrigin::ChatId(id) | JobOrigin::OperationId(id)) => valid_id(id),
        };
        if !origin_valid {
            return Err("invalid job origin");
        }
        Ok(Job {
            id: w.id,
            sequence: w.sequence,
            state: w.state,
            kind: w.kind,
            lane: w.lane,
            origin: w.origin,
            error_code: w.error_code,
            progress: w.progress,
            queue_position: w.queue_position,
            completion_order: w.completion_order,
        })
    }
}

/// A short lower-case code such as `send_upload` or `apply_failed`.
fn tag(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

fn common(
    request: &str,
    instance: &str,
    session: &str,
    profile: &str,
    locale: &str,
    phase: Option<&str>,
    code: Option<&str>,
) -> bool {
    valid_id(request)
        && valid_id(instance)
        && valid_id(session)
        && super::profiles::valid_alias(profile)
        && Locale::parse(locale).is_ok()
        && phase.is_none_or(|p| super::chat::STAGES.contains(&p))
        && code.is_none_or(|c| {
            AgentErrorCode::parse(c).is_some()
                || [
                    "input_changed",
                    "review_active",
                    "engine_busy",
                    "profile_unavailable",
                ]
                .contains(&c)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn chat() -> serde_json::Value {
        json!({"id":"j","sequence":2,"state":"running","kind":"chat","progress":{
            "kind":"chat","job_id":"j","request_id":"r","instance_id":"i","session_id":"s",
            "chat_id":"c","origin_date":null,"profile_id":"main","locale":"en-US",
            "phase":"waiting_for_output","elapsed_ms":100,"last_agent_activity_at":null,
            "cancellation_requested":false,"error_code":null}})
    }
    #[test]
    fn chat_progress_round_trips_without_text() {
        let value = chat();
        let job: Job = serde_json::from_value(value.clone()).unwrap();
        assert!(job.owned_by("i", "s"));
        assert!(!job.owned_by("i", "foreign"));
        assert_eq!(serde_json::to_value(job).unwrap(), value);
    }
    #[test]
    fn completion_order_round_trips_only_on_terminal_reads() {
        let mut wire = chat();
        let max = diary_application::jobs::MAX_COMPLETION_ORDER;
        wire["completion_order"] = json!(1);
        assert!(serde_json::from_value::<Job>(wire.clone()).is_err());
        wire["state"] = json!("succeeded");
        wire["completion_order"] = json!(max);
        let job: Job = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(job).unwrap(), wire);
        for invalid in [json!(0), json!(null), json!(-1), json!(1.5), json!(max + 1)] {
            wire["completion_order"] = invalid;
            assert!(serde_json::from_value::<Job>(wire.clone()).is_err());
        }
        wire.as_object_mut().unwrap().remove("completion_order");
        assert_eq!(
            serde_json::from_value::<Job>(wire)
                .unwrap()
                .completion_order,
            None
        );
    }
    #[test]
    fn illustrated_progress_round_trips_and_rejects_inconsistent_photo_steps() {
        let progress = json!({"kind":"illustrated","job_id":"j","instance_id":"i","session_id":"s","origin_date":"2026-11-13","phase":"photo","photo_index":1,"photo_count":2,"error_code":null});
        let wire = json!({"id":"j","sequence":2,"state":"running","kind":"illustrated","progress":progress});
        let job: Job = serde_json::from_value(wire.clone()).unwrap();
        assert!(job.owned_by("i", "s"));
        assert!(!job.owned_by("i", "foreign"));
        assert_eq!(serde_json::to_value(job).unwrap(), wire);
        for (field, value) in [
            ("photo_index", json!(0)),
            ("photo_count", json!(100)),
            ("phase", json!("text")),
            ("error_code", json!("private details")),
            ("job_id", json!("other")),
        ] {
            let mut invalid = wire.clone();
            invalid["progress"][field] = value;
            assert!(serde_json::from_value::<Job>(invalid).is_err(), "{field}");
        }
    }
    #[test]
    fn ordinary_jobs_remain_compatible() {
        let job: Job =
            serde_json::from_value(json!({"id":"j","sequence":1,"state":"queued","kind":"import"}))
                .unwrap();
        assert!(job.progress.is_none());
    }
    #[test]
    fn every_kind_and_origin_round_trips() {
        for (kind, origin) in [
            (
                "chat",
                json!({"chat_id":"0c6f4b2e-8f3e-4f38-9d8c-1d2b3c4d5e6f"}),
            ),
            (
                "paragraph_review",
                json!({"chat_id":"paragraph-0c6f4b2e-8f3e-4f38-9d8c-1d2b3c4d5e6f"}),
            ),
            ("generation", json!({"date":"2026-11-16"})),
            ("illustrated", json!({"date":"2026-11-16"})),
            ("icloud_export", json!({"operation_id":"op"})),
            ("notion_export", json!({"operation_id":"op"})),
            ("import", json!({"date":"2026-11-16"})),
            ("harness", serde_json::Value::Null),
        ] {
            let mut wire = json!({"id":"j","sequence":1,"state":"queued","kind":kind});
            if !origin.is_null() {
                wire["origin"] = origin;
            }
            let job: Job = serde_json::from_value(wire.clone()).unwrap();
            assert_eq!(serde_json::to_value(job).unwrap(), wire, "{kind}");
        }
    }
    #[test]
    fn unknown_kinds_and_malformed_origins_are_refused() {
        let base = json!({"id":"j","sequence":1,"state":"queued","kind":"import"});
        let mut missing = base.clone();
        missing.as_object_mut().unwrap().remove("kind");
        let mut cases = vec![missing];
        for (field, value) in [
            ("kind", json!("unknown")),
            ("kind", json!(null)),
            ("origin", json!({})),
            ("origin", json!({"date":"2026-11-16","chat_id":"c"})),
            ("origin", json!({"session":"s"})),
            ("origin", json!({"date":"16-11-2026"})),
            ("origin", json!({"chat_id":"../private"})),
            ("origin", json!({"operation_id":"x".repeat(65)})),
            ("origin", json!("2026-11-16")),
        ] {
            let mut wire = base.clone();
            wire[field] = value;
            cases.push(wire);
        }
        for wire in cases {
            assert!(
                serde_json::from_value::<Job>(wire.clone()).is_err(),
                "{wire}"
            );
            let text = wire.to_string();
            assert!(serde_json::from_str::<Job>(&text).is_err(), "{text}");
        }
        // Progress must belong to the job's own kind.
        let mut wire = chat();
        wire["kind"] = json!("paragraph_review");
        assert!(serde_json::from_value::<Job>(wire).is_err());
    }
    #[test]
    fn export_review_and_render_progress_round_trip_and_match_their_kind() {
        let export = json!({"id":"j","sequence":2,"state":"running","kind":"notion_export",
            "origin":{"operation_id":"op"},"progress":{"kind":"export","job_id":"j",
            "instance_id":"i","session_id":"s","target":"notion","content_kind":"illustrated",
            "date":"2026-11-15","reason":null,
            "stage":"send_upload","photos_uploaded":3,"paused":false,"uncertain":false}});
        let mut review = chat();
        review["kind"] = json!("paragraph_review");
        review["progress"]["kind"] = json!("paragraph_review");
        let render = json!({"id":"j","sequence":1,"state":"queued","kind":"illustrated_render",
            "lane":"image","queue_position":64,"progress":{"kind":"illustrated_render",
            "job_id":"j","instance_id":"i","session_id":"s","date":"2026-11-16",
            "set_id":"set","slot":98}});
        for wire in [&export, &review, &render] {
            let job: Job = serde_json::from_value(wire.clone()).unwrap();
            assert!(job.owned_by("i", "s") && !job.owned_by("i", "foreign"));
            assert_eq!(&serde_json::to_value(job).unwrap(), wire);
        }
        let bad = |wire: &serde_json::Value, path: &[&str], value: serde_json::Value| {
            let mut w = wire.clone();
            let mut at = &mut w;
            for key in &path[..path.len() - 1] {
                at = &mut at[*key];
            }
            at[path[path.len() - 1]] = value;
            serde_json::from_value::<Job>(w).is_err()
        };
        for (wire, path, value) in [
            (&export, &["kind"][..], json!("icloud_export")),
            (&export, &["progress", "target"][..], json!("dropbox")),
            (&export, &["progress", "photos_uploaded"][..], json!(100)),
            (&export, &["progress", "date"][..], json!("15-11-2026")),
            (&export, &["progress", "stage"][..], json!("../x")),
            (&export, &["progress", "reason"][..], json!("Private Text")),
            (&export, &["progress", "content_kind"][..], json!("audio")),
            (&export, &["progress", "job_id"][..], json!("other")),
            (&export, &["progress", "title"][..], json!("private")),
            (&review, &["kind"][..], json!("chat")),
            (&review, &["progress", "kind"][..], json!("review")),
            (&render, &["kind"][..], json!("illustrated")),
            (&render, &["progress", "slot"][..], json!(99)),
            (&render, &["progress", "prompt"][..], json!("private")),
            (&render, &["queue_position"][..], json!(65)),
            (&render, &["queue_position"][..], json!(0)),
            (&render, &["state"][..], json!("running")),
        ] {
            assert!(bad(wire, path, value.clone()), "{path:?} = {value}");
        }
        let mut both = export.clone();
        both["progress"]["paused"] = json!(true);
        both["progress"]["uncertain"] = json!(true);
        assert!(serde_json::from_value::<Job>(both).is_err());
        // Agent lane depth is 8; unlaned jobs never carry a position.
        let queued = |kind: &str, position: u16| {
            serde_json::from_value::<Job>(json!({"id":"j","sequence":1,"state":"queued",
                "kind":kind,"queue_position":position}))
        };
        assert!(queued("generation", 8).is_ok());
        assert!(queued("generation", 9).is_err());
        assert!(queued("import", 1).is_err());
    }
    #[test]
    fn invalid_progress_is_refused() {
        for (field, value) in [
            ("kind", json!("unknown")),
            ("phase", json!("thinking")),
            ("job_id", json!("other")),
            ("session_id", json!("../private")),
            ("locale", json!("")),
            ("provisional", json!("secret")),
        ] {
            let mut wire = chat();
            wire["progress"][field] = value;
            assert!(serde_json::from_value::<Job>(wire).is_err(), "{field}");
        }
    }
}

#[cfg(test)]
mod page_tests {
    use crate::bridge::JobList;
    use serde_json::json;
    #[test]
    fn page_bounds_duplicates_and_nonadvancing_cursor_refused() {
        let j = json!({"id":"j","sequence":1,"state":"queued","kind":"import"});
        for value in [
            json!({"jobs":[j.clone(),j.clone()],"next_cursor":null,"event_cursor":0}),
            json!({"jobs":vec![j.clone();201],"next_cursor":null,"event_cursor":0}),
            json!({"jobs":[j],"next_cursor":"j","event_cursor":0}),
        ] {
            let page: JobList = serde_json::from_value(value).unwrap();
            assert!(page.validate(Some("j"), None).is_err());
        }
    }
    #[test]
    fn bounded_ordinary_pages_remain_compatible() {
        let page: JobList = serde_json::from_value(json!({"jobs":[{"id":"k","sequence":1,"state":"queued","kind":"import"}],"next_cursor":"k","event_cursor":12})).unwrap();
        assert!(
            page.validate(Some("j"), Some(("instance", "session")))
                .is_ok()
        );
    }
}

/// Fixed authenticated route used only to reconcile body-less jobs changed during pagination.
pub(super) async fn reconcile_job(
    client: &reqwest::Client,
    origin: &str,
    token: &str,
    instance: &str,
    session: &str,
    id: &str,
) -> Result<Job, &'static str> {
    if !valid_id(id) {
        return Err("invalid_job_id");
    }
    let mut response = client
        .get(format!("{origin}/api/v1/jobs/{id}"))
        .bearer_auth(token)
        .header("x-diary-session", session)
        .send()
        .await
        .map_err(|_| "server_unavailable")?;
    if !response.status().is_success()
        || response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_none_or(|v| v.split(';').next() != Some("application/json"))
    {
        return Err("invalid_response");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "invalid_response")? {
        if bytes.len().saturating_add(chunk.len()) > 65536 {
            return Err("response_limit");
        }
        bytes.extend_from_slice(&chunk);
    }
    let job: Job = serde_json::from_slice(&bytes).map_err(|_| "invalid_response")?;
    if job.id != id || !job.owned_by(instance, session) {
        return Err("invalid_response");
    }
    Ok(job)
}
