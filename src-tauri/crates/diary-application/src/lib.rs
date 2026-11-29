//! Transport-independent, bounded transient session/job coordination.
//!
//! Callers supply monotonic elapsed milliseconds and opaque IDs from infrastructure.
//! No state in this module survives restart and no job implies a durable content operation;
//! durable operations live in [`operations`].

pub mod agent;
pub mod authentic;
pub mod chat;
pub mod diagnostics;
pub mod export;
pub mod generation;
pub mod operations;
pub mod review;
pub mod run;
pub mod source_trash;
use std::collections::{BTreeMap, VecDeque};

pub const HEARTBEAT_INTERVAL_MS: u64 = 5_000;
pub const LEASE_DURATION_MS: u64 = 30_000;
pub const MAX_BUSINESS_JOBS: usize = 32;
pub const RESERVED_SAVE_SLOTS: usize = 8;
pub const MAX_TRANSIENT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_REPLAY_EVENTS: usize = 2_048;
pub const MAX_REPLAY_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_EVENT_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    ClientBusy,
    /// The session is closing, or a per-feature rule refuses a second run.
    Busy,
    SessionExpired,
    RequestMismatch,
    NotFound,
    Limit,
    InvalidTransition,
    InvalidInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}

/// What a job is. Server-internal: dispatch and lanes follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Chat,
    ParagraphReview,
    Generation,
    /// Illustrated text job: writes the entry text and slot prompts.
    Illustrated,
    /// One Illustrated photo candidate render.
    IllustratedRender,
    IcloudExport,
    NotionExport,
    Import,
    /// Synthetic native-harness job (`scaffold-smoke` builds only).
    Harness,
}
impl JobKind {
    /// The queue a job waits in; kinds without a lane run as soon as they are admitted.
    pub fn lane(self) -> Option<Lane> {
        match self {
            Self::Chat | Self::ParagraphReview | Self::Generation | Self::Illustrated => {
                Some(Lane::Agent)
            }
            Self::IllustratedRender => Some(Lane::Image),
            Self::IcloudExport | Self::NotionExport | Self::Import | Self::Harness => None,
        }
    }
    /// Interactive agent jobs start before queued long jobs.
    fn interactive(self) -> bool {
        matches!(self, Self::Chat | Self::ParagraphReview)
    }
}

/// One running job per lane per client; the rest wait in admission order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lane {
    /// One AI CLI run at a time: chat, paragraph review, generation, Illustrated text.
    Agent,
    /// One image render at a time.
    Image,
}
impl Lane {
    /// Waiting jobs a lane accepts; a safety bound, not a user-facing queue size.
    pub fn depth(self) -> usize {
        match self {
            Self::Agent => 8,
            Self::Image => 64,
        }
    }
}

#[derive(Default)]
struct LaneState {
    /// Started job whose worker has not exited yet; it may already be terminal.
    running: Option<String>,
    queue: VecDeque<String>,
}

/// What a job works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobOrigin {
    None,
    Date(diary_domain::authentic::DiaryDate),
    Chat(String),
    Operation(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub sequence: u64,
    pub state: JobState,
    pub kind: JobKind,
    pub origin: JobOrigin,
    /// Stable failure code set with the `Failed` transition.
    pub error_code: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    JobChanged,
    CandidateReady,
}
impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::JobChanged => "job_changed",
            Self::CandidateReady => "candidate_ready",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub kind: EventKind,
    pub instance_id: String,
    pub session_id: String,
    pub event_id: u64,
    pub job: Job,
}

/// Events already encoded by the outbound adapter are bounded by their wire size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Replay {
    Events(Vec<Event>),
    ResyncRequired,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub optional_jobs: usize,
    pub retained_bytes: usize,
    pub replay_events: usize,
    pub replay_bytes: usize,
    pub event_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            optional_jobs: MAX_BUSINESS_JOBS - RESERVED_SAVE_SLOTS,
            retained_bytes: MAX_TRANSIENT_BYTES,
            replay_events: MAX_REPLAY_EVENTS,
            replay_bytes: MAX_REPLAY_BYTES,
            event_bytes: MAX_EVENT_BYTES,
        }
    }
}

struct Request {
    digest: String,
    job_id: String,
}

struct Session {
    id: String,
    last_heartbeat: u64,
    closing: bool,
    jobs: BTreeMap<String, Job>,
    lanes: BTreeMap<Lane, LaneState>,
    requests: BTreeMap<String, Request>,
    published: BTreeMap<String, Event>,
    retained_bytes: usize,
    result_bytes: BTreeMap<String, usize>,
    events: VecDeque<(Event, usize)>,
    replay_bytes: usize,
    /// The last event no longer available, even if its gap notification was lost.
    replay_floor: u64,
}

pub struct Coordinator {
    instance_id: String,
    limits: Limits,
    session: Option<Session>,
    event_id: u64,
}

/// One admission request. `reserved_bytes` accounts for the maximum result/metadata owned by the run.
#[derive(Debug, Clone)]
pub struct Admission<'a> {
    pub request_id: &'a str,
    pub digest: &'a str,
    pub job_id: &'a str,
    pub reserved_bytes: usize,
    pub kind: JobKind,
    pub origin: JobOrigin,
}
impl<'a> Admission<'a> {
    pub fn new(
        request_id: &'a str,
        digest: &'a str,
        job_id: &'a str,
        reserved_bytes: usize,
        kind: JobKind,
    ) -> Self {
        Self {
            request_id,
            digest,
            job_id,
            reserved_bytes,
            kind,
            origin: JobOrigin::None,
        }
    }
    pub fn origin(mut self, origin: JobOrigin) -> Self {
        self.origin = origin;
        self
    }
}

impl Coordinator {
    pub fn new(instance_id: String, limits: Limits) -> Self {
        Self {
            instance_id,
            limits,
            session: None,
            event_id: 0,
        }
    }

    pub fn has_session(&self) -> bool {
        self.session.is_some()
    }

    /// A production clock adapter must provide monotonic time, including wake gaps.
    pub fn expire(&mut self, now: u64) -> bool {
        if self
            .session
            .as_ref()
            .is_some_and(|s| now.saturating_sub(s.last_heartbeat) >= LEASE_DURATION_MS)
        {
            // Dropping the session also erases all transient requests and jobs.
            self.session = None;
            true
        } else {
            false
        }
    }

    /// Only the bridge possessing the current ID may reconnect to that lease.
    pub fn open(&mut self, proposed_id: &str, now: u64) -> Result<(), Error> {
        validate_id(proposed_id)?;
        self.expire(now);
        match self.session.as_mut() {
            Some(session) if session.id == proposed_id && !session.closing => {
                session.last_heartbeat = now;
                Ok(())
            }
            Some(_) => Err(Error::ClientBusy),
            None => {
                self.session = Some(Session {
                    id: proposed_id.into(),
                    last_heartbeat: now,
                    closing: false,
                    jobs: BTreeMap::new(),
                    lanes: BTreeMap::new(),
                    requests: BTreeMap::new(),
                    published: BTreeMap::new(),
                    retained_bytes: 0,
                    result_bytes: BTreeMap::new(),
                    events: VecDeque::new(),
                    replay_bytes: 0,
                    replay_floor: self.event_id,
                });
                Ok(())
            }
        }
    }

    fn authorized(&mut self, id: &str, now: u64) -> Result<&mut Session, Error> {
        self.expire(now);
        self.session
            .as_mut()
            .filter(|s| s.id == id)
            .ok_or(Error::SessionExpired)
    }

    /// Marks the session closing (nothing starts any more) and returns every non-terminal laned
    /// job, running or queued, for the caller to cancel. Unlaned jobs keep their own close path.
    pub fn begin_close(&mut self, id: &str, now: u64) -> Result<Vec<Job>, Error> {
        let session = self.authorized(id, now)?;
        session.closing = true;
        Ok(session
            .jobs
            .values()
            .filter(|j| j.kind.lane().is_some() && !j.state.is_terminal())
            .cloned()
            .collect())
    }
    pub fn closing(&mut self, id: &str, now: u64) -> Result<bool, Error> {
        Ok(self.authorized(id, now)?.closing)
    }

    pub fn heartbeat(&mut self, id: &str, now: u64) -> Result<(), Error> {
        self.authorized(id, now)?.last_heartbeat = now;
        Ok(())
    }

    pub fn close(&mut self, id: &str, now: u64) -> Result<(), Error> {
        self.authorized(id, now)?;
        self.session = None;
        Ok(())
    }

    /// Application port for admission; it is deliberately not an HTTP endpoint. A laned job is
    /// returned `Queued` and waits in its lane until [`Self::start_next`] starts it.
    pub fn admit(&mut self, id: &str, now: u64, admission: Admission<'_>) -> Result<Job, Error> {
        let Admission {
            request_id,
            digest,
            job_id,
            reserved_bytes,
            kind,
            origin,
        } = admission;
        validate_id(request_id)?;
        validate_id(job_id)?;
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::InvalidInput);
        }
        let limits = self.limits;
        let session = self.authorized(id, now)?;
        // Lookup precedes busy/capacity checks, so a lost reply is recoverable.
        if let Some(request) = session.requests.get(request_id) {
            return if request.digest == digest {
                session
                    .jobs
                    .get(&request.job_id)
                    .cloned()
                    .ok_or(Error::NotFound)
            } else {
                Err(Error::RequestMismatch)
            };
        }
        if session.closing {
            return Err(Error::Busy);
        }
        if session.jobs.contains_key(job_id) {
            return Err(Error::InvalidInput);
        }
        let lane = kind.lane();
        if lane.is_some_and(|l| {
            session
                .lanes
                .get(&l)
                .is_some_and(|q| q.queue.len() >= l.depth())
        }) {
            return Err(Error::Limit);
        }
        let metadata_bytes = request_id.len() + digest.len() + job_id.len() + 2048;
        let bytes = reserved_bytes
            .checked_add(metadata_bytes)
            .ok_or(Error::Limit)?;
        let total = session
            .retained_bytes
            .checked_add(bytes)
            .ok_or(Error::Limit)?;
        // Terminal jobs are retained for retries; bytes bound their metadata too. Queued laned
        // jobs count toward their lane depth instead.
        if (lane.is_none()
            && session
                .jobs
                .values()
                .filter(|j| !j.state.is_terminal() && !waiting(j))
                .count()
                >= limits.optional_jobs)
            || total > limits.retained_bytes
        {
            return Err(Error::Limit);
        }
        let job = Job {
            id: job_id.into(),
            sequence: 1,
            state: JobState::Queued,
            kind,
            origin,
            error_code: None,
        };
        session.retained_bytes = total;
        session.result_bytes.insert(job_id.into(), reserved_bytes);
        session.requests.insert(
            request_id.into(),
            Request {
                digest: digest.into(),
                job_id: job_id.into(),
            },
        );
        session.jobs.insert(job_id.into(), job.clone());
        if let Some(lane) = lane {
            session
                .lanes
                .entry(lane)
                .or_default()
                .queue
                .push_back(job_id.into());
        }
        Ok(job)
    }

    pub fn lane_available(&mut self, id: &str, now: u64, lane: Lane) -> Result<bool, Error> {
        let session = self.authorized(id, now)?;
        Ok(!session.closing
            && session
                .lanes
                .get(&lane)
                .is_none_or(|q| q.queue.len() < lane.depth()))
    }
    /// Starts the lane's next job when nothing runs in it: the first interactive job in the
    /// agent lane, otherwise the oldest. The only way a laned job becomes `Running`. Nothing
    /// starts in a closing session.
    pub fn start_next(&mut self, id: &str, now: u64, lane: Lane) -> Result<Option<Job>, Error> {
        let session = self.authorized(id, now)?;
        if session.closing {
            return Ok(None);
        }
        let jobs = &mut session.jobs;
        let Some(state) = session.lanes.get_mut(&lane) else {
            return Ok(None);
        };
        if state.running.is_some() {
            return Ok(None);
        }
        let Some(job_id) = state.queue.remove(next_waiter(&state.queue, jobs)) else {
            return Ok(None);
        };
        let job = jobs.get_mut(&job_id).ok_or(Error::NotFound)?;
        job.sequence = job.sequence.checked_add(1).ok_or(Error::Limit)?;
        job.state = JobState::Running;
        state.running = Some(job_id);
        Ok(Some(job.clone()))
    }

    /// The lane's waiting job IDs in the order [`Self::start_next`] would start them.
    pub fn queue_positions(
        &mut self,
        id: &str,
        now: u64,
        lane: Lane,
    ) -> Result<Vec<String>, Error> {
        let session = self.authorized(id, now)?;
        let Some(state) = session.lanes.get(&lane) else {
            return Ok(Vec::new());
        };
        let mut queue = state.queue.clone();
        let mut order = Vec::with_capacity(queue.len());
        while let Some(job) = queue.remove(next_waiter(&queue, &session.jobs)) {
            order.push(job);
        }
        Ok(order)
    }

    /// The started job's worker exited: its lane may start the next job. Returns the lane.
    pub fn release(&mut self, id: &str, now: u64, job_id: &str) -> Result<Option<Lane>, Error> {
        let session = self.authorized(id, now)?;
        Ok(session.lanes.iter_mut().find_map(|(lane, state)| {
            (state.running.as_deref() == Some(job_id)).then(|| {
                state.running = None;
                *lane
            })
        }))
    }

    /// Whether any job other than a queued laned one is unfinished (settings reload).
    pub fn has_active(&mut self, id: &str, now: u64) -> Result<bool, Error> {
        Ok(self
            .authorized(id, now)?
            .jobs
            .values()
            .any(|j| !j.state.is_terminal() && !waiting(j)))
    }

    /// The unfinished job with this origin and kind, if any (one turn per chat, one creation
    /// per date).
    pub fn active_for(
        &mut self,
        id: &str,
        now: u64,
        kind: JobKind,
        origin: &JobOrigin,
    ) -> Result<Option<Job>, Error> {
        Ok(self
            .authorized(id, now)?
            .jobs
            .values()
            .find(|j| j.kind == kind && &j.origin == origin && !j.state.is_terminal())
            .cloned())
    }

    /// Retry lookup before fresh source/profile/capacity checks. Authorizes before inspecting IDs.
    pub fn lookup_request(
        &mut self,
        id: &str,
        now: u64,
        request_id: &str,
        digest: &str,
    ) -> Result<Option<Job>, Error> {
        let session = self.authorized(id, now)?;
        let Some(request) = session.requests.get(request_id) else {
            return Ok(None);
        };
        if request.digest != digest {
            return Err(Error::RequestMismatch);
        }
        Ok(session.jobs.get(&request.job_id).cloned())
    }

    /// Shrinks a terminal result reservation, preserving admission metadata and retry identity.
    pub fn settle_result(
        &mut self,
        id: &str,
        now: u64,
        job_id: &str,
        bytes: usize,
    ) -> Result<(), Error> {
        let session = self.authorized(id, now)?;
        let job = session.jobs.get(job_id).ok_or(Error::NotFound)?;
        if !job.state.is_terminal() {
            return Err(Error::InvalidTransition);
        }
        let reserved = session
            .result_bytes
            .get_mut(job_id)
            .ok_or(Error::NotFound)?;
        if bytes > *reserved {
            return Err(Error::Limit);
        }
        session.retained_bytes -= *reserved - bytes;
        *reserved = bytes;
        Ok(())
    }

    pub fn get(&mut self, id: &str, now: u64, job_id: &str) -> Result<Job, Error> {
        self.authorized(id, now)?
            .jobs
            .get(job_id)
            .cloned()
            .ok_or(Error::NotFound)
    }

    /// Stable bounded pagination; adapters map `after` to a validated opaque cursor.
    pub fn event_cursor(&self) -> u64 {
        self.event_id
    }

    pub fn list(
        &mut self,
        id: &str,
        now: u64,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Job>, Error> {
        if limit == 0 || limit > 200 {
            return Err(Error::Limit);
        }
        Ok(self
            .authorized(id, now)?
            .jobs
            .values()
            .filter(|job| after.is_none_or(|cursor| job.id.as_str() > cursor))
            .take(limit)
            .cloned()
            .collect())
    }

    pub fn transition(
        &mut self,
        id: &str,
        now: u64,
        job_id: &str,
        state: JobState,
    ) -> Result<Job, Error> {
        let job = self
            .authorized(id, now)?
            .jobs
            .get_mut(job_id)
            .ok_or(Error::NotFound)?;
        if job.state == state {
            return Ok(job.clone());
        }
        let laned = job.kind.lane();
        if job.state.is_terminal()
            || (job.state == JobState::Queued && state == JobState::Succeeded)
            // Only `start_next` starts a laned job.
            || (laned.is_some() && state == JobState::Running)
        {
            return Err(Error::InvalidTransition);
        }
        let leaves_queue = job.state == JobState::Queued;
        job.sequence = job.sequence.checked_add(1).ok_or(Error::Limit)?;
        job.state = state;
        let job = job.clone();
        // A queued job that ends never starts; a running one keeps its lane until `release`.
        if let Some(lane) = laned.filter(|_| leaves_queue)
            && let Some(q) = self.authorized(id, now)?.lanes.get_mut(&lane)
        {
            q.queue.retain(|j| *j != job.id);
        }
        Ok(job)
    }

    /// Fails a job with a stable code, kept on the job for `get`. Like `transition`, failing an
    /// already failed job is idempotent and keeps its first code.
    pub fn fail(
        &mut self,
        id: &str,
        now: u64,
        job_id: &str,
        code: &'static str,
    ) -> Result<Job, Error> {
        let before = self.get(id, now, job_id)?;
        if before.state == JobState::Failed {
            return Ok(before);
        }
        let job = self.transition(id, now, job_id, JobState::Failed)?;
        let stored = self
            .authorized(id, now)?
            .jobs
            .get_mut(job_id)
            .ok_or(Error::NotFound)?;
        stored.error_code = Some(code);
        Ok(Job {
            error_code: Some(code),
            ..job
        })
    }

    /// Records observable progress (stage or provisional text) so a new event can be published.
    pub fn touch(&mut self, id: &str, now: u64, job_id: &str) -> Result<Job, Error> {
        let job = self
            .authorized(id, now)?
            .jobs
            .get_mut(job_id)
            .ok_or(Error::NotFound)?;
        if job.state.is_terminal() {
            return Err(Error::InvalidTransition);
        }
        job.sequence = job.sequence.checked_add(1).ok_or(Error::Limit)?;
        Ok(job.clone())
    }

    pub fn cancel(&mut self, id: &str, now: u64, job_id: &str) -> Result<Job, Error> {
        let job = self.get(id, now, job_id)?;
        if job.state.is_terminal() {
            return Ok(job);
        }
        self.transition(id, now, job_id, JobState::Cancelled)
    }

    /// The API adapter supplies the actual encoded envelope size. State is already
    /// authoritative before publication. A dropped oversized event forces resync.
    pub fn publish(
        &mut self,
        id: &str,
        now: u64,
        job_id: &str,
        encoded_bytes: usize,
    ) -> Result<Event, Error> {
        self.publish_kind(id, now, job_id, encoded_bytes, EventKind::JobChanged)
    }
    pub fn publish_kind(
        &mut self,
        id: &str,
        now: u64,
        job_id: &str,
        encoded_bytes: usize,
        kind: EventKind,
    ) -> Result<Event, Error> {
        let job = self.get(id, now, job_id)?;
        if let Some(event) = self.authorized(id, now)?.published.get(job_id)
            && event.job.sequence == job.sequence
        {
            return Ok(event.clone());
        }
        let next = self.event_id.checked_add(1).ok_or(Error::Limit)?;
        self.event_id = next;
        let event = Event {
            kind,
            instance_id: self.instance_id.clone(),
            session_id: id.into(),
            event_id: next,
            job,
        };
        let limits = self.limits;
        let session = self.authorized(id, now)?;
        if encoded_bytes > limits.event_bytes
            || encoded_bytes > limits.replay_bytes
            || limits.replay_events == 0
        {
            session.events.clear();
            session.replay_bytes = 0;
            session.replay_floor = next;
            return Err(Error::Limit);
        }
        while session.events.len() >= limits.replay_events
            || session.replay_bytes.saturating_add(encoded_bytes) > limits.replay_bytes
        {
            if let Some((old, bytes)) = session.events.pop_front() {
                session.replay_bytes -= bytes;
                session.replay_floor = old.event_id;
            } else {
                break;
            }
        }
        session.replay_bytes += encoded_bytes;
        session.events.push_back((event.clone(), encoded_bytes));
        session.published.insert(job_id.into(), event.clone());
        Ok(event)
    }

    /// Read one notification without cloning the entire retained replay ring.
    pub fn next_event(
        &mut self,
        id: &str,
        now: u64,
        instance_id: &str,
        after: u64,
    ) -> Result<Replay, Error> {
        let same = instance_id == self.instance_id;
        let latest = self.event_id;
        let session = self.authorized(id, now)?;
        if !same || after < session.replay_floor || after > latest {
            return Ok(Replay::ResyncRequired);
        }
        Ok(Replay::Events(
            session
                .events
                .iter()
                .find(|(event, _)| event.event_id > after)
                .map(|(event, _)| vec![event.clone()])
                .unwrap_or_default(),
        ))
    }

    pub fn replay(
        &mut self,
        id: &str,
        now: u64,
        instance_id: &str,
        after: u64,
    ) -> Result<Replay, Error> {
        let same_instance = instance_id == self.instance_id;
        let latest = self.event_id;
        let session = self.authorized(id, now)?;
        if !same_instance || after < session.replay_floor || after > latest {
            return Ok(Replay::ResyncRequired);
        }
        Ok(Replay::Events(
            session
                .events
                .iter()
                .filter(|(e, _)| e.event_id > after)
                .map(|(e, _)| e.clone())
                .collect(),
        ))
    }
}

/// Promotion rule shared by `start_next` and `queue_positions`: the first interactive waiter,
/// otherwise the oldest.
fn next_waiter(queue: &VecDeque<String>, jobs: &BTreeMap<String, Job>) -> usize {
    queue
        .iter()
        .position(|j| jobs.get(j).is_some_and(|j| j.kind.interactive()))
        .unwrap_or(0)
}

/// A laned job still waiting for its lane.
fn waiting(job: &Job) -> bool {
    job.state == JobState::Queued && job.kind.lane().is_some()
}

fn validate_id(value: &str) -> Result<(), Error> {
    if value.is_empty()
        || value.len() > 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        Err(Error::InvalidInput)
    } else {
        Ok(())
    }
}

/// A redacted reload problem: a coarse config area and a stable code, never a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReloadIssue {
    pub path: &'static str,
    pub code: &'static str,
}
pub enum ReloadOutcome {
    /// The new snapshot is validated and adopted.
    Applied(StartupSummary),
    /// A change needs a restart; the last config stays in force.
    RestartRequired(Vec<ReloadIssue>),
    /// Profile or export settings changed while an operation may be using them.
    Busy,
    /// The new snapshot is invalid; the last config stays in force.
    Rejected(Vec<ReloadIssue>),
}
/// Re-reads and validates the private server config. `busy` is true while any job is not terminal.
pub trait ConfigReloader: Send + Sync {
    fn reload(&self, busy: bool) -> ReloadOutcome;
}

#[cfg(test)]
mod tests;

/// Content-free startup observations. A readable source folder is available because both
/// known source adapters are verified for reading; agent profiles stay unverified.
#[derive(Default, Clone)]
pub struct StartupSummary {
    pub sources: Vec<Availability>,
    pub profiles: Vec<Availability>,
}
#[derive(Clone)]
pub struct Availability {
    pub alias: String,
    /// `None` means available.
    pub reason: Option<UnavailableReason>,
}
#[derive(Clone, Copy)]
pub enum UnavailableReason {
    SourceRootMissing,
    SourceRootDenied,
    ProfileHomeMissing,
    ProfileHomeDenied,
    ExecutableMissing,
    AgentAdapterUnverified,
    NativeAdapterUnverified,
}

pub mod imports;
pub mod source;

pub mod image;

pub mod illustrated;
