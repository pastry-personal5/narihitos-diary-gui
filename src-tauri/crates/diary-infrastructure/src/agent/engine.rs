//! Diary profile dispatch, prompt preparation, run events, validation and redacted diagnostics.
use super::{
    apple::Apple,
    host::{Host, RunDir},
    output::{validate_generation, validate_reply},
    process::{Exit, Outcome, Report, Spec, Stop, Supervisor},
    profiles::{Entry, ProfileTable},
    prompts::EmbeddedPromptCatalog,
};
use agent_connectors as cli;
use diary_application::{
    agent::*,
    diagnostics::{
        ActionTag, AgentDetail, EventCode, ExitTag, Level, PhaseTag, Record, StatusTag, StopTag,
    },
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Instant,
};

/// The status a reason implies; the one table every adapter shares.
pub fn status_of(r: Reason) -> ProfileStatus {
    match r {
        Reason::ExecutableMissing => ProfileStatus::Missing,
        Reason::VersionUnsupported => ProfileStatus::UnsupportedVersion,
        Reason::HostBusy => ProfileStatus::Busy,
        Reason::ProbeFailed
        | Reason::ProbeTimedOut
        | Reason::SpawnFailed
        | Reason::VersionUnreadable
        | Reason::RunDirUnavailable
        | Reason::HelperFailed => ProfileStatus::Failed,
        _ => ProfileStatus::Unavailable,
    }
}
fn check_of(r: Reason) -> ProfileCheck {
    ProfileCheck {
        status: status_of(r),
        reason: Some(r),
    }
}
/// Why a status probe that did not finish cleanly failed.
pub fn probe_fault(o: &Outcome) -> Reason {
    match o.stop {
        Some(Stop::Inactivity | Stop::Wall) => Reason::ProbeTimedOut,
        _ => Reason::ProbeFailed,
    }
}

/// Counts events and remembers the last phase for the run record.
struct Watch<'a> {
    inner: &'a mut dyn EventSink,
    events: u32,
    phase: Option<PhaseTag>,
}
impl EventSink for Watch<'_> {
    fn event(&mut self, e: AgentEvent) {
        self.events = self.events.saturating_add(1);
        if let AgentEvent::Phase(p) = &e {
            self.phase = Some((*p).into());
        }
        self.inner.event(e);
    }
}

/// What the run record needs besides the sink's counts.
#[derive(Default)]
struct Diag {
    validation: Option<diary_application::illustrated::ValidationFailure>,
    reason: Option<Reason>,
    stop: Option<StopTag>,
    exit: Option<(ExitTag, Option<i32>)>,
    escaped: u32,
    input: u32,
    output: u32,
    spawned: bool,
}
impl Diag {
    fn fail(&mut self, reason: Reason, code: AgentErrorCode) -> AgentError {
        self.reason = Some(reason);
        code.into()
    }
}

enum Backend {
    Cli(cli::Provider),
    Apple(Apple),
}

pub struct Adapter {
    table: Arc<ProfileTable>,
    catalog: EmbeddedPromptCatalog,
    host: Arc<Host>,
    backend: Backend,
    /// Last `(status, reason)` per alias, so a check record can say whether the reason changed.
    last: Mutex<HashMap<String, (ProfileStatus, Option<Reason>)>>,
}

impl Adapter {
    pub fn cli(table: Arc<ProfileTable>, host: Arc<Host>, provider: cli::Provider) -> Self {
        Self::cli_with_catalog(table, host, provider, EmbeddedPromptCatalog::embedded())
    }

    pub fn cli_with_catalog(
        table: Arc<ProfileTable>,
        host: Arc<Host>,
        provider: cli::Provider,
        catalog: EmbeddedPromptCatalog,
    ) -> Self {
        Self::from_backend(table, host, Backend::Cli(provider), catalog)
    }

    pub(super) fn apple(table: Arc<ProfileTable>, host: Arc<Host>, apple: Apple) -> Self {
        Self::from_backend(
            table,
            host,
            Backend::Apple(apple),
            EmbeddedPromptCatalog::embedded(),
        )
    }

    fn from_backend(
        table: Arc<ProfileTable>,
        host: Arc<Host>,
        backend: Backend,
        catalog: EmbeddedPromptCatalog,
    ) -> Self {
        Self {
            table,
            host,
            catalog,
            backend,
            last: Mutex::new(HashMap::new()),
        }
    }

    fn kind(&self) -> AgentKind {
        match self.backend {
            Backend::Cli(cli::Provider::Codex) => AgentKind::Codex,
            Backend::Cli(cli::Provider::Claude) => AgentKind::Claude,
            Backend::Cli(cli::Provider::Qwen) => AgentKind::Qwen,
            Backend::Apple(_) => AgentKind::AppleFoundationModels,
        }
    }

    fn check_entry(&self, entry: &Entry) -> ProfileCheck {
        if self.host.is_busy() {
            return check_of(Reason::HostBusy);
        }
        let stop = self.host.stop_flag();
        let cancelled = || stop.cancelled();
        match &self.backend {
            Backend::Cli(provider) => match self
                .host
                .connector
                .check(cli_profile(*provider, entry), &cancelled)
            {
                Ok(cli::Check::Ready) => ProfileStatus::Ready.into(),
                Ok(cli::Check::Unauthenticated) => ProfileStatus::Unauthenticated.into(),
                Err(cli::Reason::Stopped) => check_of(Reason::ProbeFailed),
                Err(reason) => check_of(cli_reason(reason)),
            },
            Backend::Apple(apple) => {
                let result = (|| {
                    let exe = apple.executable(&self.host)?;
                    let dir = RunDir::create(&self.host.runtime_root)
                        .map_err(|_| Reason::RunDirUnavailable)?;
                    apple.availability(&self.host, &exe, &dir, &cancelled)
                })();
                match result {
                    Ok(()) => ProfileStatus::Ready.into(),
                    Err(reason) => check_of(reason),
                }
            }
        }
    }

    fn log_check(&self, profile: &ProfileHandle, c: ProfileCheck, started: Instant) {
        let changed = {
            let mut last = self.last.lock().expect("check log poisoned");
            let now = (c.status, c.reason);
            last.insert(profile.alias.clone(), now) != Some(now)
        };
        let mut d = AgentDetail::new(self.kind());
        d.action = Some(ActionTag::Check);
        d.status = Some(StatusTag::from(c.status));
        d.reason = c.reason;
        d.changed = Some(changed);
        let level = match c.status {
            ProfileStatus::Ready => Level::Info,
            ProfileStatus::Busy | ProfileStatus::Unauthenticated => Level::Info,
            _ => Level::Warn,
        };
        self.host.emit(
            Record::new(EventCode::AgentCheck, level)
                .count(elapsed_ms(started))
                .agent(d),
        );
    }

    fn execute(
        &self,
        prepared: &PreparedAgentRun,
        events: &mut dyn EventSink,
        run: &Run,
        diag: &mut Diag,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<AgentOutput, AgentError> {
        use AgentErrorCode as C;
        let request = prepared.request();
        if cancelled() {
            return Err(self.cancel_before_spawn(run, diag));
        }
        let handle = request.profile();
        if handle.kind != self.kind() {
            return Err(diag.fail(Reason::KindMismatch, C::Unavailable));
        }
        let entry = match self.table.get(&handle.alias) {
            None => return Err(diag.fail(Reason::ProfileUnknown, C::Unavailable)),
            Some(e) if e.kind != self.kind() => {
                return Err(diag.fail(Reason::KindMismatch, C::Unavailable));
            }
            Some(e) => e,
        };

        let out = match &self.backend {
            Backend::Cli(provider) => {
                let model = cli_model(prepared.settings());
                provider
                    .validate_model(&model)
                    .map_err(|reason| diag.fail(cli_reason(reason), C::AssetsUnavailable))?;
                let prompt = prepared.task();
                diag.input = count(prompt.len());
                let response = match request.mode() {
                    Mode::Chat(_) => cli::Response::Text,
                    Mode::Candidate { .. } => {
                        cli::Response::JsonSchema(super::host::GENERATION_SCHEMA)
                    }
                    Mode::Illustrated(_) => {
                        cli::Response::JsonSchema(super::host::ILLUSTRATED_SCHEMA)
                    }
                };
                let result = self.host.connector.run(
                    cli::Request {
                        profile: cli_profile(*provider, &entry),
                        model,
                        prompt,
                        response,
                    },
                    cancelled,
                    &mut |event| {
                        emit(
                            run,
                            events,
                            match event {
                                cli::Event::Starting => AgentEvent::Phase(Phase::StartingAgent),
                                cli::Event::WaitingForOutput => {
                                    AgentEvent::Phase(Phase::WaitingForOutput)
                                }
                                cli::Event::ReceivingOutput => {
                                    AgentEvent::Phase(Phase::ReceivingOutput)
                                }
                                cli::Event::Delta(text) => AgentEvent::Delta(text),
                                cli::Event::Collecting => {
                                    AgentEvent::Phase(Phase::ValidatingOutput)
                                }
                            },
                        )
                    },
                );
                match result {
                    Ok(completed) => {
                        self.process_report(completed.process, run, diag)?;
                        completed.output
                    }
                    Err(failure) => {
                        if let Some(report) = failure.process {
                            self.process_report(report, run, diag)?;
                        }
                        if failure.code == cli::FailureCode::Cancelled {
                            return Err(self.cancel_before_spawn(run, diag));
                        }
                        return Err(diag.fail(cli_reason(failure.reason), cli_error(failure.code)));
                    }
                }
            }
            Backend::Apple(apple) => {
                let stdin = apple
                    .stdin(prepared)
                    .map_err(|r| diag.fail(r, C::AssetsUnavailable))?;
                diag.input = count(stdin.len());
                let exe = apple
                    .executable(&self.host)
                    .map_err(|r| diag.fail(r, C::Unavailable))?;
                let dir = RunDir::create(&self.host.runtime_root)
                    .map_err(|_| diag.fail(Reason::RunDirUnavailable, C::Failed))?;
                emit(run, events, AgentEvent::Phase(Phase::StartingAgent));
                let available = apple.availability(&self.host, &exe, &dir, cancelled);
                if cancelled() {
                    return Err(self.cancel_before_spawn(run, diag));
                }
                available.map_err(|r| diag.fail(r, C::Unavailable))?;
                let spec = Spec {
                    argv: vec!["run".into()],
                    env: self.host.env(&exe, dir.path()),
                    executable: exe,
                    stdin,
                    cwd: dir.path().to_path_buf(),
                    limits: self.host.limits,
                };
                let chat = matches!(request.mode(), Mode::Chat(_));
                let mut stream = super::apple::AppleStream::default();
                let outcome = Supervisor::run(spec, cancelled, &mut |rec| {
                    stream.record(rec, chat, run, events)
                })
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::Interrupted && cancelled() {
                        self.cancel_before_spawn(run, diag)
                    } else {
                        diag.fail(Reason::SpawnFailed, C::Unavailable)
                    }
                })?;
                self.process_report(Report::from(&outcome), run, diag)?;
                stream.conclude(&outcome).map_err(|e| {
                    let reason = stream.hint().unwrap_or(if outcome.exit == Exit::Success {
                        Reason::ResultMissing
                    } else {
                        Reason::ExitNonzero
                    });
                    diag.fail(reason, e.0)
                })?;
                emit(run, events, AgentEvent::Phase(Phase::ValidatingOutput));
                stream.collect()
            }
        };
        match request.mode() {
            Mode::Illustrated(p) => {
                super::output::validate_illustrated_detailed(&out.bytes, p.max_photos)
                    .map(AgentOutput::Illustrated)
                    .map_err(|failure| {
                        diag.validation = Some(failure);
                        C::InvalidOutput.into()
                    })
            }
            Mode::Candidate { packet, .. } => {
                if out.structured == Some(false) {
                    return Err(C::InvalidOutput.into());
                }
                validate_generation(&out.bytes, packet.snippets().len()).map(AgentOutput::Candidate)
            }
            Mode::Chat(_) => {
                let text =
                    String::from_utf8(out.bytes).map_err(|_| AgentError::from(C::InvalidOutput))?;
                if text.trim().is_empty() {
                    return Err(C::InvalidOutput.into());
                }
                validate_reply(text)
            }
        }
    }
    fn cancel_before_spawn(&self, run: &Run, diag: &mut Diag) -> AgentError {
        let reason = if self.host.is_shutdown() {
            Reason::HostShuttingDown
        } else if run.token().is_cancelled() {
            Reason::CancelledBeforeStart
        } else {
            Reason::LeaseEnded
        };
        diag.fail(reason, AgentErrorCode::Cancelled)
    }

    fn process_report(&self, report: Report, run: &Run, diag: &mut Diag) -> Result<(), AgentError> {
        use AgentErrorCode as C;
        diag.spawned = true;
        diag.escaped = count(report.escaped);
        diag.output = count(report.output_bytes);
        diag.exit = Some(match report.exit {
            Exit::Success => (ExitTag::Success, None),
            Exit::Status(c) => (ExitTag::Code, Some(c)),
            Exit::Signal(s) => (ExitTag::Signal, Some(s)),
        });
        if let Some(stop) = report.stop {
            diag.stop = Some(match stop {
                Stop::Cancelled => StopTag::Cancelled,
                Stop::Inactivity => StopTag::Inactivity,
                Stop::Wall => StopTag::Wall,
                Stop::RecordTooLarge => StopTag::RecordTooLarge,
                Stop::OutputTooLarge => StopTag::OutputTooLarge,
            });
            diag.reason = match stop {
                Stop::Cancelled if self.host.is_shutdown() => Some(Reason::HostShuttingDown),
                Stop::Cancelled if !run.token().is_cancelled() => Some(Reason::LeaseEnded),
                Stop::RecordTooLarge => Some(Reason::RecordTooLarge),
                Stop::OutputTooLarge => Some(Reason::OutputTooLarge),
                _ => None,
            };
            return Err(match stop {
                Stop::Cancelled => C::Cancelled,
                Stop::Inactivity | Stop::Wall => C::Timeout,
                Stop::RecordTooLarge | Stop::OutputTooLarge => C::InvalidOutput,
            }
            .into());
        }
        if report.escaped > 0 {
            return Err(diag.fail(Reason::EscapedDescendants, C::Failed));
        }
        Ok(())
    }
}

fn emit(run: &Run, sink: &mut dyn EventSink, event: AgentEvent) {
    if let Some(event) = run.accept(event) {
        sink.event(event);
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn elapsed_ms(started: Instant) -> u32 {
    u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX)
}

fn cli_model(settings: &AgentExecutionSettings) -> cli::Model<'_> {
    cli::Model {
        name: &settings.model,
        reasoning_effort: &settings.reasoning_effort,
    }
}

fn cli_profile(provider: cli::Provider, entry: &Entry) -> cli::Profile<'_> {
    cli::Profile {
        provider,
        executable: entry.executable.as_deref(),
        home: entry.home.as_deref(),
    }
}

fn cli_reason(reason: cli::Reason) -> Reason {
    use cli::Reason as R;
    match reason {
        R::ExecutableMissing => Reason::ExecutableMissing,
        R::ProfileHomeMissing => Reason::ProfileHomeMissing,
        R::ProfileHomeNotDirectory => Reason::ProfileHomeNotDirectory,
        R::RunDirUnavailable => Reason::RunDirUnavailable,
        R::VersionUnsupported => Reason::VersionUnsupported,
        R::VersionUnreadable => Reason::VersionUnreadable,
        R::ProbeFailed | R::Stopped => Reason::ProbeFailed,
        R::ProbeTimedOut => Reason::ProbeTimedOut,
        R::SpawnFailed => Reason::SpawnFailed,
        R::InvalidModel => Reason::PromptPinRejected,
        R::EscapedDescendants => Reason::EscapedDescendants,
        R::ExitNonzero => Reason::ExitNonzero,
        R::ResultMissing => Reason::ResultMissing,
        R::InitMismatch => Reason::InitMismatch,
    }
}

fn cli_error(code: cli::FailureCode) -> AgentErrorCode {
    use cli::FailureCode as C;
    match code {
        C::Cancelled => AgentErrorCode::Cancelled,
        C::Timeout => AgentErrorCode::Timeout,
        C::Context => AgentErrorCode::Context,
        C::InvalidOutput => AgentErrorCode::InvalidOutput,
        C::Unavailable => AgentErrorCode::Unavailable,
        C::InvalidSettings => AgentErrorCode::AssetsUnavailable,
        C::RateLimited => AgentErrorCode::RateLimited,
        C::Failed => AgentErrorCode::Failed,
    }
}

impl AgentRunner for Adapter {
    fn check(&self, profile: &ProfileHandle) -> ProfileCheck {
        let started = Instant::now();
        let c = match self.table.get(&profile.alias) {
            Some(e) if e.kind == self.kind() => self.check_entry(&e),
            Some(_) => check_of(Reason::KindMismatch),
            None => check_of(Reason::ProfileUnknown),
        };
        self.log_check(profile, c, started);
        c
    }
    fn run_prepared(
        &self,
        prepared: PreparedAgentRun,
        events: &mut dyn EventSink,
        cancel: &CancelToken,
    ) -> Result<AgentOutput, AgentError> {
        self.run_logged(
            prepared.request(),
            events,
            cancel,
            |events, run, diag, cancelled| self.execute(&prepared, events, run, diag, cancelled),
        )
    }
    fn run(
        &self,
        request: AgentRequest,
        events: &mut dyn EventSink,
        cancel: &CancelToken,
    ) -> Result<AgentOutput, AgentError> {
        self.run_logged(&request, events, cancel, |events, run, diag, cancelled| {
            if cancelled() {
                return Err(self.cancel_before_spawn(run, diag));
            }
            // Standalone clients resolve at invocation; admitted jobs pass their captured definition.
            let selection = PromptSelection::for_request(&request);
            let prompt = self.resolve(selection).map_err(|e| {
                let states = self.catalog.state(selection.provider, selection.action);
                diag.fail(
                    if states.contains(&AssetState::Invalid) {
                        Reason::AssetsInvalid
                    } else {
                        Reason::AssetsMissing
                    },
                    e.0,
                )
            })?;
            if let Backend::Cli(provider) = self.backend {
                provider
                    .validate_model(&cli_model(prompt.settings()))
                    .map_err(|r| diag.fail(cli_reason(r), AgentErrorCode::AssetsUnavailable))?;
            }
            let prepared = prompt.prepare(request.clone()).map_err(|e| {
                diag.fail(
                    if e.0 == AgentErrorCode::Context {
                        Reason::PacketTooLarge
                    } else {
                        Reason::AssetsInvalid
                    },
                    e.0,
                )
            })?;
            self.execute(&prepared, events, run, diag, cancelled)
        })
    }
}

impl PromptResolver for Adapter {
    fn resolve(&self, selection: PromptSelection) -> Result<ResolvedPrompt, AgentError> {
        self.catalog.resolve(selection)
    }
}

impl Adapter {
    fn run_logged(
        &self,
        request: &AgentRequest,
        events: &mut dyn EventSink,
        cancel: &CancelToken,
        work: impl FnOnce(
            &mut dyn EventSink,
            &Run,
            &mut Diag,
            &dyn Fn() -> bool,
        ) -> Result<AgentOutput, AgentError>,
    ) -> Result<AgentOutput, AgentError> {
        let stop = self.host.stop_flag();
        let cancelled = || stop.cancelled() || cancel.is_cancelled();
        let _active = self.host.enter();
        let started = Instant::now();
        let run = Run::from(cancel.clone());
        let mut diag = Diag::default();
        let mut watch = Watch {
            inner: events,
            events: 0,
            phase: None,
        };
        let result = work(&mut watch, &run, &mut diag, &cancelled);
        let result = if result.is_ok() && stop.cancelled() {
            let reason = if self.host.is_shutdown() {
                Reason::HostShuttingDown
            } else {
                Reason::LeaseEnded
            };
            Err(diag.fail(reason, AgentErrorCode::Cancelled))
        } else {
            run.finish(result)
        };
        let last_phase = watch.phase;
        if let Some(e) = run.accept(AgentEvent::Phase(Phase::Finished)) {
            watch.event(e);
        }
        let mut d = AgentDetail::new(self.kind());
        d.action = Some(match request.mode() {
            Mode::Illustrated(_) => ActionTag::Generate,
            Mode::Chat(_) => ActionTag::Chat,
            Mode::Candidate { .. } => ActionTag::Generate,
        });
        if let Mode::Candidate {
            index,
            count,
            packet,
        } = request.mode()
        {
            d.candidate_index = Some((*index).into());
            d.requested = Some((*count).into());
            d.style = Some(packet.style());
        }
        // The last phase before `Finished`, which every run reaches.
        d.phase = last_phase;
        d.code = result.as_ref().err().map(|e| e.0);
        d.stop = diag.stop;
        d.exit = diag.exit.map(|(t, _)| t);
        d.exit_number = diag.exit.and_then(|(_, n)| n);
        d.reason = diag.reason;
        d.validation = diag.validation.map(|v| v.rule);
        d.group_index = diag.validation.and_then(|v| v.group_index);
        d.escaped = Some(diag.escaped);
        d.events = Some(watch.events);
        d.input_bytes = Some(diag.input);
        d.output_bytes = Some(diag.output);
        let (code, level) = match &result {
            Ok(_) => (EventCode::AgentRun, Level::Info),
            Err(e) if e.0 == AgentErrorCode::Cancelled => (
                if diag.spawned {
                    EventCode::AgentRun
                } else {
                    EventCode::AgentBlocked
                },
                Level::Info,
            ),
            Err(_) if diag.reason == Some(Reason::EscapedDescendants) => {
                (EventCode::AgentRun, Level::Error)
            }
            Err(_) => (
                if diag.spawned {
                    EventCode::AgentRun
                } else {
                    EventCode::AgentBlocked
                },
                Level::Warn,
            ),
        };
        let mut rec = Record::new(code, level).count(elapsed_ms(started)).agent(d);
        if let Err(e) = &result {
            rec = rec.error(super::host::code_tag(e.0));
        }
        self.host.emit(request.diagnostics().attach(rec));
        result
    }
}
