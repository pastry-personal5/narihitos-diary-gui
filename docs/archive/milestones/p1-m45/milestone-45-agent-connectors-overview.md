# P1-M45: CLI agent connector extraction

Status: Done

Extract Qwen Code, Codex and Claude Code into one independently buildable Rust library. Another Rust project can use it to check and run those providers with its own prompts. Apple Foundation Models stays in Diary until a separate library extraction. See the [work plan](milestone-45-agent-connectors-architecture.md).

## Scope

- Extract CLI discovery, version and applicable login probes, fixed invocations, protocol parsing and bounded output collection. Keep provider logic in private modules with one shared process supervisor.
- Keep Diary config and aliases, prompt assets, job orchestration, domain validation and diagnostic mapping in Diary. The Apple and image adapters continue to use the same supervisor. The Apple adapter, Swift helper, build integration and native protocol stay in Diary for M45.
- Preserve configuration and API contracts, subprocess isolation, supported versions, auth, streamed output, cancellation, timeouts and diagnostic privacy.

## Delivery

Create an in-tree Cargo library with a self-contained manifest, license and CLI fixtures that can build from a copy outside the Diary workspace. The implementation uses the existing macOS target, dependency versions and build tools. A separate repository, publication, CLI upgrades and saved-data changes are outside the milestone. The owner requested completion while M64 is active. M45 refreshes the affected M64 server evidence.

## Completion checklist

- [x] Record current check and run behavior for all three providers using synthetic suites and protocol fixtures. Pin any uncovered regression at the extraction seam.
- [x] Verify that the package's normal, build and dev dependency graph contains no Diary or Tauri crates. Validate packaged files outside the workspace and run a separate Rust consumer against all three fake CLIs.
- [x] Verify check versus run preflight, refusal ordering, fixed arguments and environment, caller-supplied schemas, stream and terminal semantics, output bounds, cancellation and descendant cleanup.
- [x] Run the Diary integration suites and synthetic server smokes for profiles, chat, generation, Candidate review, Paragraph Review and Illustrated text. Verify lease cancellation, subsequent lease admission, shutdown and redacted diagnostic mapping.
- [x] Verify the shared supervisor through the existing image and Apple adapters. Run Apple helper and guided-output regressions in Diary. Verify Apple availability through the ordinary server's profile route.
- [x] Verify workspace membership and dependency direction, run all seven lanes of `scripts/gate.sh`, and record results. Update maintained architecture and contributor guidance with the final boundary and standalone verification commands. Refresh affected M64 artifact evidence if M45 lands before M64 closes.

## Verification record

### Code review follow-up

- [x] Verify that the shared supervisor stops record delivery at the byte budget and after cancellation.
- [x] Verify that Codex rejects non-regular result files and rejects login status when a probe leaves an escaped descendant.
- [x] Re-run the packaged connector tests, full workspace gate and affected M64 artifact checks.

The 33-file package passed build, formatting, Clippy and all 34 tests outside the
Diary workspace. The resolved normal, build and dev dependency graph contained no
Diary or Tauri packages. A separate Cargo consumer passed all five public API
tests against the unpacked crate. The new regressions cover byte-budget overflow,
cancellation from a record callback, a Codex result FIFO after a successful exit,
and a Codex login probe that reports unauthenticated while leaving a descendant.

The full workspace gate passed all seven lanes in `run.YcRrgN` with host
loopback and file coordination available. It passed 930 Rust tests and 604
frontend tests. All 30 offline Python harness tests passed, including image
shutdown. The synthetic Candidate Review and Illustrated smokes passed. The
ordinary release server passed the artifact scan, copied-server HTTP lifecycle
and synthetic agent smoke. See the [M64 review refresh](../../../phase-1/milestone-64-release-evidence.md#m45-code-review-refresh).

### Initial extraction

The pre-extraction agent and profile suites passed 125 synthetic tests on macOS 27.2.1 arm64 with Rust 1.98.0. They covered version versus login probes, refusal order, argv/allowlisted environment, schema transport, streaming and terminal validation, run limits, lifecycle and diagnostic redaction. The broader sandboxed infrastructure baseline hit macOS file-coordination and watcher failures. The host execution environment passed the full gate.

- The package archive contained 33 files, including its Apache-2.0 license, captured protocol fixtures and runnable fake CLI. The unpacked copy built, formatted, passed Clippy and passed all 30 tests outside the repository. Its resolved graph across normal, build and dev kinds contained no Diary or Tauri packages. A separate Cargo consumer passed all three public-API tests against that copy. It checked all three providers and ran text and caller-schema requests through each stand-in. A separate limit test verified that final bytes are bounded even when the protocol process exits successfully.
- The Diary adapter and profile suites passed. Added regressions stop an in-flight login probe on lease end, admit a later check, and prevent a version probe and inference when shutdown occurs at the starting event. The standalone supervisor tests cover cancellation, timeouts, output bounds, process-group cleanup and escaped descendants. The workspace lockfile adds only the in-tree crate and its edges. Its normal dependencies are the existing `libc` and `serde_json` pins. `tempfile` is test-only.
- The ordinary copied arm64 server reported Apple Foundation Models `ready`. Synthetic process tests covered helper integrity, guided output and replacement events. The copied release server passed profile, chat, Paragraph Review, generation, fixture exclusion and HTTP lease lifecycle checks, including closure with an active child and a successful turn under a new lease. See the [M64 artifact record](../../../phase-1/milestone-64-release-evidence.md#cli-connector-refresh-2026-12-01).
- `candidate-review.py` passed durable acceptance and restart recovery with the fault-injection server. `illustrated.py` passed with the ordinary debug server, a fake CLI and a fake image engine. The Python image shutdown suite passed all four checks. The final workspace gate passed all seven lanes in `run.iwKJWS`, including 926 passing Rust tests and 604 passing frontend tests. Live inference was outside this refresh.
