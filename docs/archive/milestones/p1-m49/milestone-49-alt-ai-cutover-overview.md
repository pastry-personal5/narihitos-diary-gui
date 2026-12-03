# P1-M49: alt-ai connector cutover

Status: Done

Replace the Codex, Claude Code and Qwen Code provider modules in `agent-connectors` with the qualified private `alt-ai` 1.1.0 package in one change. The prompt assets, validators, job layer, UI and Apple Foundation Models backend stay as they are. See the [work plan](milestone-49-alt-ai-cutover-architecture.md).

The governing plan is alt-ai P1-M9, kept in the alt-ai repository at `docs/phase-1/milestone-09-gu-parity-cutover-overview.md`, with its architecture plan beside it. Its decisions D1 to D6 bind this milestone. They cover Claude and Qwen schema routes, Claude effort, the Qwen tool posture, keeping the shared supervisor (D4), vendoring the archive (D5), and the live budget with the Qwen GPU exemption (D6).

## Scope

- In: Chat, Generate candidate and Illustrated on the Codex, Claude Code and Qwen Code profiles, plus profile checks, cancellation, shutdown and run diagnostics.
- In: a vendored, digest-checked `alt-ai` 1.1.0 archive outside the Cargo workspace directory, and the `alt-ai`, Tokio `rt`, `jsonschema` and `tracing` dependencies that the owner approved (D5).
- Out: Apple Foundation Models, `image.rs`, and the shared supervisor in `agent_connectors::{process, runtime, select_executable}` (D4).

## Completion checklist

- [x] At base `dba0038`, the baseline matches the alt-ai plan: one user prompt on stdin, no system messages, and the asset model and effort pins. No dispatched asset uses `model: default`.
- [x] The vendored archive matches SHA-256 `287afbe1182658a64c02c6a9a2ed54f15cfc5806db19226496d7519dd67a4553`. It lives outside the Cargo workspace directory, is ignored by Prettier and ESLint, and the gate does not build it as a member.
- [x] One long-lived runtime owned by `Host` runs the bridge. Tests call it from a plain thread and from inside `spawn_blocking`, and a cancel token that becomes set reaches `Operation::cancel`.
- [x] Each profile has a stable private workspace outside `agent-runs`. Tests cover worker reuse across consecutive Codex runs and workspace selection after a profile reload.
- [x] Offline tests cover the mappings for profile checks, events, outputs, errors and diagnostics. Detail fields that have no `alt-ai` source are absent.
- [x] Host shutdown drops the client. A test shows that no connector process outlives it.
- [x] The provider modules, wire tests and fixtures are removed or replaced. `tests/architecture.test.js`, `.prettierignore`, `.eslint.config.js` and the third-party notices are updated. `scripts/check-versions.mjs` needed no change: it reads only the `agent-connectors` package version, which stays.
- [x] Codex and Claude Chat, Generate candidate and Illustrated pass live through the new adapter, and the request count is recorded. Qwen is "exempt: GPU throttling" with offline coverage.
- [x] `scripts/gate.sh` passes on the cutover revision. In an isolated checkout, reverting the cutover restores the parent tree, and that tree builds.
- [x] The docs are updated, and the evidence is reported back to alt-ai P1-M9.
- [x] The owner accepts the [dispositions](#dispositions-for-owner-review) and approves landing the branch on `main`. Accepted on 2026-12-03; see the [owner decision](#owner-decision-2026-12-03).

## Evidence (2026-12-03)

- **Revisions:** base `dba0038`, milestone plan `39112a7`, cutover `1231219` on branch `p1-m49-alt-ai-cutover`.
- **Baseline:** `engine.rs` wrote the rendered task to stdin through `Connector::run`, with no system role. The Codex, Claude and Qwen assets pin `gpt-5.6-luna`/`medium`, `claude-sonnet-4-6`/`low` and `qwen3.6:35b-a3b`/`not-applicable`. The `review-paragraph` assets use `model: default`, but `PromptAction` has no review action, so they are never dispatched.
- **Archive:** `vendor/alt-ai-1.1.0` was extracted from the archive whose SHA-256 is `287afbe1…4a6d553`. `cargo metadata` lists GU's 8 packages only. GU's lockfile keeps its existing patch versions of 15 shared crates, and 29 new packages have collected notices.
- **Offline:** `diary-infrastructure` and `agent-connectors` passed 442 tests, with 20 ignored. The `agent_bridge` tests cover plain and `spawn_blocking` callers, a cancel that reaches the Codex turn, one App Server for three runs, the entry and workspace after a reload, and no worker left after `Agents::close`. The `cli` unit tests cover each row of the mapping table.
- **Gate:** all seven lanes of `scripts/gate.sh` passed on the cutover tree. `cargo test` ran 863 tests with 20 ignored, and vitest ran 607 tests.
- **Revert:** in a separate worktree, reverting `1231219` gave a tree identical to `39112a7`, and `cargo build --workspace --all-targets` passed on it.
- **Live:** Codex ran on `~/.codex-pp8` with App Server 0.172.0 and `gpt-5.6-luna`. Claude ran on the default `~/.claude` login with the `2.1.334` binary and `claude-sonnet-4-6` at low effort. Each provider passed the check, Generate candidate, Chat, Illustrated and cancel. The Claude Chat prompt contained an email address and an `@` reference, and the 2.1.334 literal-input route accepted it. The test does not prove the text reached the model unchanged; that rests on the alt-ai loopback evidence. The first cancel test fired at admission and returned within 3 ms, before any prompt was sent. The test now cancels at the first output. On rerun, Codex and Claude each cancelled a live turn after about 1.8 s, left no run directory or process behind, and returned `cancelled`. That makes four requests per provider: three completed and one cancelled mid-turn.
- **Qwen:** exempt because of GPU throttling. The offline conformance, diagnostics, profile and log tests cover the literal-input headless route, its build check, its schema and text results, timeouts and cancellation.

## Owner decision (2026-12-03)

The owner accepted every disposition below, including the CLI requirements that replace the 2026-11-25 Codex policy and the lost status distinctions. The pinned builds were copied to `~/.local/opt/alt-ai/`, outside Claude's updater and Cargo's `target/`. With the owner's approval, the owner's config was backed up and its `c-original` and `qwen-original` profiles gained `executable` entries for those copies. The branch was merged into `main` locally.

## Dispositions for owner review

- Codex now needs App Server 0.172.0 or newer, and Generate candidate and Illustrated are qualified only on 0.172.0. This replaces the 2026-11-25 policy of 0.167.0 or newer with no upper bound. An older App Server fails the check without reporting its version, so the profile shows `failed` instead of `unsupported_version`.
- Claude Generate candidate, Illustrated and prompts containing `@` need Claude Code 2.1.334, selected through the profile's `executable`.
- Qwen needs the `0.28.4-alt-ai-literal.1` build, selected through the profile's `executable`. A stock CLI reports `unsupported_version`.
- The `context` error code is no longer produced for CLI profiles, because `alt-ai` has no context-window outcome. Headless Qwen also has no authentication or rate-limit outcome, so those failures map to `failed`.
- CLI run records leave the exit number, exit tag and escaped count absent. A cleanup failure maps to `escaped_descendants`. `version_unreadable` is no longer produced for CLI profiles.
- An unauthenticated Claude or Codex profile surfaces as `unavailable` when a run is attempted. Tool events are not forwarded.
