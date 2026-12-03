//! The one `AgentRunner` the rest of the code holds: dispatches on `profile.kind` to the registered
//! adapters, shares one `Host` (cancel/shutdown/busy) and one set of prompt assets.
use super::cli::Cli as Provider;
use super::{
    apple::AppleAdapter, engine::Adapter, host::Host, profiles::ProfileTable,
    prompts::EmbeddedPromptCatalog,
};
use diary_application::agent::*;
use std::sync::Arc;

pub type Runner = Arc<dyn AgentRunner + Send + Sync>;

pub struct Agents {
    host: Arc<Host>,
    catalog: EmbeddedPromptCatalog,
    runners: Vec<(AgentKind, Runner)>,
}

impl Agents {
    /// Every adapter this build ships, in one place.
    pub fn standard(table: Arc<ProfileTable>, host: Arc<Host>) -> Self {
        let runners: Vec<(AgentKind, Runner)> = vec![
            (
                AgentKind::AppleFoundationModels,
                Arc::new(AppleAdapter::new(table.clone(), host.clone())),
            ),
            (
                AgentKind::Codex,
                Arc::new(Adapter::cli(table.clone(), host.clone(), Provider::Codex)),
            ),
            (
                AgentKind::Claude,
                Arc::new(Adapter::cli(table.clone(), host.clone(), Provider::Claude)),
            ),
            (
                AgentKind::Qwen,
                Arc::new(Adapter::cli(table, host.clone(), Provider::Qwen)),
            ),
        ];
        Self::new(host, runners)
    }
    /// Any set of runners; `standard` is the production set.
    pub fn new(host: Arc<Host>, runners: Vec<(AgentKind, Runner)>) -> Self {
        Self {
            host,
            catalog: EmbeddedPromptCatalog::embedded(),
            runners,
        }
    }
    pub fn registered(&self, kind: AgentKind) -> bool {
        self.runners.iter().any(|(k, _)| *k == kind)
    }
    pub fn catalog(&self) -> &EmbeddedPromptCatalog {
        &self.catalog
    }
    pub fn shutdown(&self) {
        self.host.shutdown();
    }
    /// Shuts down, waits for runs to return and drops the `alt-ai` client so no connector
    /// process outlives the server. Blocking: call from `spawn_blocking`.
    pub fn close(&self) {
        self.host.close();
    }
    pub fn cancel_all(&self) {
        self.host.cancel_all();
    }
    fn runner(&self, kind: AgentKind) -> Option<&Runner> {
        self.runners
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, r)| r)
    }
}

impl AgentRunner for Agents {
    fn check(&self, profile: &ProfileHandle) -> ProfileCheck {
        match self.runner(profile.kind) {
            Some(r) => r.check(profile),
            None => ProfileStatus::Unavailable.into(),
        }
    }
    fn run_prepared(
        &self,
        prepared: PreparedAgentRun,
        events: &mut dyn EventSink,
        cancel: &CancelToken,
    ) -> Result<AgentOutput, AgentError> {
        match self.runner(prepared.request().profile().kind) {
            Some(r) => r.run_prepared(prepared, events, cancel),
            None => Err(AgentErrorCode::Unavailable.into()),
        }
    }
    fn run(
        &self,
        request: AgentRequest,
        events: &mut dyn EventSink,
        cancel: &CancelToken,
    ) -> Result<AgentOutput, AgentError> {
        match self.runner(request.profile().kind) {
            Some(r) => r.run(request, events, cancel),
            None => Err(AgentErrorCode::Unavailable.into()),
        }
    }
}
impl PromptResolver for Agents {
    fn resolve(&self, selection: PromptSelection) -> Result<ResolvedPrompt, AgentError> {
        self.runner(selection.provider)
            .ok_or(AgentErrorCode::Unavailable)?
            .resolve(selection)
    }
}
