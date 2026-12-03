# P1-M49: alt-ai connector cutover

Status: Active

Replace the Codex, Claude Code and Qwen Code provider modules in `agent-connectors` with the qualified private `alt-ai` 1.1.0 package in one change. The prompt assets, validators, job layer, UI and Apple Foundation Models backend stay as they are. See the [work plan](milestone-49-alt-ai-cutover-architecture.md).

The governing plan is alt-ai P1-M9, kept in the alt-ai repository at `docs/phase-1/milestone-09-gu-parity-cutover-overview.md`, with its architecture plan beside it. Its decisions D1 to D6 bind this milestone. They cover Claude and Qwen schema routes, Claude effort, the Qwen tool posture, keeping the shared supervisor (D4), vendoring the archive (D5), and the live budget with the Qwen GPU exemption (D6).

## Scope

- In: Chat, Generate candidate and Illustrated on the Codex, Claude Code and Qwen Code profiles, plus profile checks, cancellation, shutdown and run diagnostics.
- In: a vendored, digest-checked `alt-ai` 1.1.0 archive outside the Cargo workspace, and the `alt-ai`, Tokio `rt`, `jsonschema` and `tracing` dependencies that the owner approved (D5).
- Out: Apple Foundation Models, `image.rs`, and the shared supervisor in `agent_connectors::{process, runtime, select_executable}` (D4).

## Completion checklist

- [ ] At base `dba0038`, the baseline matches the alt-ai plan: one user prompt on stdin, no system messages, and the asset model and effort pins. No dispatched asset uses `model: default`.
- [ ] The vendored archive matches SHA-256 `287afbe1182658a64c02c6a9a2ed54f15cfc5806db19226496d7519dd67a4553`. It is excluded from the workspace, Prettier and ESLint, and the gate does not build it as a member.
- [ ] One long-lived runtime owned by `Host` runs the bridge. Tests call it from a plain thread and from inside `spawn_blocking`, and a cancel token that becomes set reaches `Operation::cancel`.
- [ ] Each profile has a stable private workspace outside `agent-runs`. Tests cover worker reuse across consecutive Codex runs and workspace selection after a profile reload.
- [ ] Offline tests cover the mappings for profile checks, events, outputs, errors and diagnostics. Detail fields that have no `alt-ai` source are absent.
- [ ] Host shutdown drops the client. A test shows that no connector process outlives it.
- [ ] The provider modules, wire tests and fixtures are removed or replaced. `scripts/check-versions.mjs`, `tests/architecture.test.js`, `.prettierignore` and the third-party notices are updated.
- [ ] Codex and Claude Chat, Generate candidate and Illustrated pass live through the new adapter, and the request count is recorded. Qwen is "exempt: GPU throttling" with offline coverage.
- [ ] `scripts/gate.sh` passes on the cutover revision. In an isolated checkout, reverting the cutover restores the parent tree, and that tree builds.
- [ ] The docs are updated, and the evidence is reported back to alt-ai P1-M9.
