use crate::{
    Check, Connector, Event, FailureCode, Model, Output, Profile, Reason,
    process::{Outcome, Spec, Stop, Supervisor},
    runtime::{RunDir, child_environment},
    select_executable,
};
use std::{ffi::OsString, path::PathBuf};

pub(crate) struct Context<'a> {
    pub host: &'a Connector,
    pub exe: PathBuf,
    pub home: PathBuf,
    pub dir: RunDir,
    pub environment: Vec<(OsString, OsString)>,
    cancelled: &'a dyn Fn() -> bool,
}

impl<'a> Context<'a> {
    pub fn prepare(
        host: &'a Connector,
        profile: Profile<'a>,
        cancelled: &'a dyn Fn() -> bool,
    ) -> Result<Self, Reason> {
        let exe = select_executable(
            profile.executable,
            profile.provider.executable_name(),
            &host.launch.path,
            &host.launch.cwd,
        )
        .ok_or(Reason::ExecutableMissing)?;
        let home = profile
            .home
            .map(|home| host.launch.cwd.join(home))
            .ok_or(Reason::ProfileHomeMissing)?;
        if !home.is_dir() {
            return Err(if home.exists() {
                Reason::ProfileHomeNotDirectory
            } else {
                Reason::ProfileHomeMissing
            });
        }
        let dir =
            RunDir::create(&host.launch.runtime_root).map_err(|_| Reason::RunDirUnavailable)?;
        let mut context = Self {
            host,
            exe,
            home,
            dir,
            environment: Vec::new(),
            cancelled,
        };
        context.environment = profile.provider.protocol().env(&context);
        Ok(context)
    }

    pub fn env(&self, extra: Vec<(OsString, OsString)>) -> Vec<(OsString, OsString)> {
        child_environment(
            &self.exe,
            self.dir.path(),
            &self.host.launch.path,
            self.host.home.as_deref(),
            self.host.lang.as_deref(),
            extra,
        )
    }

    pub fn probe(&self, args: &[&str]) -> Option<(Outcome, String)> {
        let spec = Spec {
            executable: self.exe.clone(),
            argv: args.iter().map(OsString::from).collect(),
            env: self.environment.clone(),
            stdin: Vec::new(),
            cwd: self.dir.path().to_path_buf(),
            limits: self.host.limits.probe,
        };
        let mut text = String::new();
        let outcome = Supervisor::run(spec, self.cancelled, &mut |record| {
            text.push_str(&String::from_utf8_lossy(record));
            text.push('\n');
        })
        .ok()?;
        text.push_str(&String::from_utf8_lossy(&outcome.stderr_tail));
        Some((outcome, text))
    }
}

pub(crate) struct Invocation {
    pub argv: Vec<OsString>,
    pub result_file: Option<PathBuf>,
}

pub(crate) trait Protocol {
    fn env(&self, ctx: &Context<'_>) -> Vec<(OsString, OsString)>;
    fn version(&self, ctx: &Context<'_>) -> Result<(), Reason>;
    fn auth(&self, _ctx: &Context<'_>) -> Result<Check, Reason> {
        Ok(Check::Ready)
    }
    fn validate_model(&self, _model: &Model<'_>) -> Result<(), Reason> {
        Ok(())
    }
    fn invocation(
        &self,
        dir: &RunDir,
        model: &Model<'_>,
        schema: Option<&str>,
    ) -> Result<Invocation, FailureCode>;
    fn stream(&self) -> Box<dyn Stream>;
}

pub(crate) trait Stream {
    fn record(&mut self, record: &[u8], text: bool, emit: &mut dyn FnMut(Event));
    fn conclude(
        &mut self,
        outcome: &Outcome,
        inv: &Invocation,
        model: &Model<'_>,
        limit: usize,
    ) -> Result<(), FailureCode>;
    fn collect(&mut self, inv: &Invocation, limit: usize) -> Result<Output, FailureCode>;
    fn hint(&self) -> Option<Reason> {
        None
    }
}

pub(crate) fn probe_fault(o: &Outcome) -> Reason {
    match o.stop {
        Some(Stop::Inactivity | Stop::Wall) => Reason::ProbeTimedOut,
        _ => Reason::ProbeFailed,
    }
}

pub(crate) fn auth_failed(o: Option<&Outcome>) -> Result<Check, Reason> {
    Err(o.map_or(Reason::SpawnFailed, probe_fault))
}
