# P1-M49: alt-ai connector cutover work plan

Status: Active

The CLI backend of `diary-infrastructure` moves to `alt_ai::Client`. The `AgentRunner` port and everything above it stay unchanged. The authoritative design is the alt-ai P1-M9 architecture plan, which is kept in the alt-ai repository at `docs/phase-1/milestone-09-gu-parity-cutover-architecture.md`.

## Affected modules

- `vendor/alt-ai-1.1.0`: the extracted archive, outside `src-tauri` so that Cargo does not make it a workspace member. `workspace.exclude` does not stop a path dependency inside the workspace directory from becoming a member.
- `diary-infrastructure/src/agent/host.rs`: owns the `alt_ai::Client`, the dedicated runtime thread, and the profile workspaces.
- `diary-infrastructure/src/agent/engine.rs`: builds the `alt_ai::Profile` and `Request`, and maps the bridge results to GU events, errors and diagnostics.
- `agent-connectors`: keeps `process`, `runtime` and `select_executable`, and loses the Codex, Claude, Qwen, protocol, output and connector modules (D4).

## Approach

- **Runtime:** one current-thread Tokio runtime is driven on a dedicated thread. Callers send jobs over a channel and wait with `recv_timeout`, so they never block on the runtime. The same code therefore works on plain threads and on `spawn_blocking` threads.
- **Cancellation:** the caller polls GU's cancel closure on the supervisor tick. When the closure first reports a cancel, it sets a flag that the task retains through admission, and the task calls `Operation::cancel` once it holds the operation.
- **Profiles:** a profile is built from one snapshot of the table. Codex uses its App Server route. Claude uses tools-off print mode, with the effort pinned by its asset. Qwen uses the `QwenHeadless` route, whose executable override selects the literal-input build.
- **Workspaces:** each workspace lives under `<runtime_root>/agent-workspaces/<hash>`, mode 0700. The hash covers the CLI, alias, home and executable, so a changed entry gets a fresh directory. `sweep_stale_runs` doesn't touch these directories.
- **Shutdown:** stop admitting work, signal in-flight runs, drop the client on the runtime thread, and join the thread.

## Verification

Offline tests drive the real client against fake CLIs. Env-gated live tests (`DIARY_{CODEX,CLAUDE}_LIVE`, with `DIARY_{CODEX,CLAUDE,QWEN}_LIVE_EXECUTABLE` to select a build) cover each action. The full `scripts/gate.sh` runs on the cutover revision.
