# P1-M64: Personal release qualification

Status: Active

## alt-ai 2.0.0 upgrade

- [x] Verify the vendored files against the release archive and confirm Cargo
      pins 2.0.0 in the manifest and lockfile.
- [x] Verify the migrated provider options, model readiness checks and prompt
      pins with the repository gate.

All 162 vendored files match the release archive, whose SHA-256 matches the
[dependency decision](../decisions.md#decided). The Cargo manifest and lockfile
pin 2.0.0. All seven lanes of `RUST_TEST_THREADS=1 scripts/gate.sh` passed
with loopback access in `run.fUBTo5`, including 11 agent conformance tests,
14 agent diagnostics tests and 610 Vitest tests.

## Git submodule removal

- [x] Remove both reference checkouts and verify Git reports zero submodules.
- [x] Verify the documentation check and both producer codec modes work from
      the GUI checkout, and the Trash harness accepts a standalone producer
      checkout.
- [x] Pass `scripts/gate.sh`.

The Git index and local configuration contain no submodule entries. All six
documentation tests passed. The producer smoke passed with 12 schema 1
fixtures and with 15 fixtures in combined mode. The native Trash smoke passed
with the standalone mobile checkout, including its HTTP scenarios. All seven
gate checks passed in `run.B07XT2` on 2026-12-01.

## Repository file relocation follow-up

- [x] Verify both launchers work from `scripts/` and through the root `1` and
      `4` shortcuts.
- [x] Verify documentation links and packaged notice inclusion after moving the
      notice record into `docs/`.
- [x] Verify `make lint` and the full gate use `.eslint.config.js` successfully.

Synthetic launcher checks passed for all four entry points from outside the
repository. Documentation tests passed. A temporary debug bundle contained
byte-identical copies of the notice and license inventory. `make lint` passed,
and all seven gate checks passed on rerun after a Rust image lifecycle timeout.

## Commit message convention follow-up

- [x] Verify that the contribution guide prohibits milestone numbers in commit
      titles, including scopes, and in commit bodies.
- [x] Verify that the guide requires a body explaining why for every commit.
- [x] Pass `scripts/gate.sh`.

All seven gate checks passed with loopback access on 2026-12-01.

## Codex upgrade compatibility follow-up (2026-11-25)

Owner request replaces the exact-version allowlist with a minimum supported
Codex version and best-effort compatibility after upgrades.

- [x] Accept stable Codex CLI versions from 0.167.0 onward, including installed
      0.172.0; reject older, prerelease and malformed versions without running AI.
- [x] Cover minimum/newer versions through profile checks and real adapter runs
      with the fake CLI; retain unknown-event tolerance and strict completion,
      error and final-output validation.
- [x] Run installed Codex live generation, chat and cancellation with synthetic
      inputs; document results, limitations and the updated owner decision.
- [x] Pass `scripts/gate.sh` and update affected user/architecture documentation.

Evidence: all 20 `agent_codex` tests passed with `RUST_TEST_THREADS=1`,
including minimum/current/future check and execution, rejected versions, fixture
replay, unknown events, error mapping, invalid output and cancellation. The first
parallel run had two timing-sensitive preflight/cancellation failures; the
sequential rerun passed. Installed `codex-cli 0.172.0` passed all three existing
`codex_live` tests using profile `xpp8`: cancellation (1.40 s, run directory
removed), chat (3.56 s), schema-1 generation (5.04 s, one supported claim).
The sandbox-only live attempt failed; the rerun with network/profile access
passed using unchanged `gpt-5.6-luna` / `medium` pins and synthetic inputs.
The first full gate exposed diagnostics fixtures that treated Codex 9.0.0 as
unsupported; those fixtures now use below-minimum 0.166.0 so they continue
to verify blocked/status records under the new policy.
Final `RUST_TEST_THREADS=1 scripts/gate.sh` passed all seven lanes in
`run.tWJUvS`, including all 13 diagnostics tests with the corrected fixtures.
User guidance, architecture and owner decision/changelog are updated.
No private diary input, packaged GUI proof, future-version qualification or
M64 release closure is claimed.

## M43 settings review follow-up

Review the M43 startup-to-WebView path, the shared settings writer and recent Activities and connector changes. The settings fixes implement the existing backup, revision and recovery contract.

- [x] Independent settings writers cannot replace one another's staged files. A stale writer reports a conflict, and contention leaves the active write alone.
- [x] Migration backs up the exact bytes it parsed. An edit after staging and before replacement is preserved, including during Recover.
- [x] Recover reloads settings after an uncertain write or conflict, and ordinary settings saves can continue from the reloaded revision.
- [x] Focused regression tests and all seven gate lanes pass. Record any remaining verification gaps.

The focused runs passed 47 Rust settings tests and 72 Vitest tests covering
settings UI, bridge DTOs, shortcuts, app actions and documentation. All seven
gate lanes passed in `run.4p7QFL`, including 121 diary-client tests and 606 Vitest
tests. The
[release ledger](milestone-64-release-evidence.md#p1-m43-evidence-impact-2026-11-30)
tracks the packaged native refresh. Older-app behavior retains the original
M43 verification gap.

## Repository review follow-up (2026-11-16)

Owner-requested whole-repository review. Demonstrated defects only; no behavior,
acceptance or dependency change beyond each item.

- [x] Illustrated progress keeps the published `text` phase contract (`photo_index`
      and `photo_count` 0). The 2026-11-14 diagnostics change added a text-ready
      callback that published `text` with the planned count, which the WebView
      and native bridge validators reject; its smoke did not exercise them.
- [x] The Illustrated store ignores Finder `.DS_Store` and AppleDouble `._*`
      entries, so list, replace, delete and startup recovery no longer fail after
      the user opens an Illustrated folder in Finder.
- [x] `.gitignore` uses `config/*`, so the `!config/global_config_example.yaml`
      re-include works if an example is placed there (the tracked example is
      `docs/global_config_example.yaml`); private configuration stays ignored.
- [x] `make fmt`, `make fmt-check`, gate lane G01 and the contribution guide use
      `cargo fmt --all`, matching the architecture test that already checks every
      workspace member; plain `cargo fmt` skipped `diary-api`.
- [x] Focused regressions and the seven-lane repository gate pass.

Evidence: new regressions `text_ready_progress_keeps_the_text_phase_contract`
(diary-api) and `finder_metadata_does_not_block_list_replace_delete_or_recovery`
(diary-infrastructure) pass with the focused Illustrated suites (30 tests). The
first gate attempt failed only G06's workspace-wide `cargo fmt --all --check`,
which exposed the formatting-command gap; after the fix all seven lanes passed in
`run.lJ0J1z`. No live AI/GPU generation, packaged app or release qualification is
claimed.

## Illustrated generation diagnostics follow-up (2026-11-14)

- [x] Report a closed validation rule and optional one-based group index without logging generated content or parser exception text.
- [x] Correlate Illustrated admission, agent validation, photo progress and terminal outcome by request trace, session and job through the existing trace reader.
- [x] Cover validation reasons, strict log codec/redaction and job/trace selection in delegated regressions; pass the repository gate and update debugging guidance.

Evidence: delegated detailed validator and strict codec tests passed, including
rule/group attribution and untrusted-tag rejection. The real log-store/provider
test passed with seeded input/output/prompt redaction and job/trace selection.
Its previous bare `401` substring assertion was narrowed to the actual raw error
prefix, since timestamps, durations and opaque IDs may contain those digits.
The isolated synthetic Illustrated smoke passed success, malformed output and
render failure with complete correlated timelines and no duplicate admission;
evidence is in temporary directory `diary-illustrated-tz5n4ejx`. The first sandbox
loopback denial was superseded by the passing run with loopback access. All
seven repository gate lanes passed in `run.nxinmX`; focused log-store validation
also passed after the redaction-assertion correction. The ordinary debug server
was rebuilt by the synthetic smoke. No live AI/GPU generation, production server
restart or release qualification is claimed. Restart the running server before
reproducing to use the new diagnostics. The 2026-11-16
[review follow-up](#repository-review-follow-up-2026-11-16) corrects the `text`
progress shape this change introduced.

## Krea factory image size follow-up (2026-11-13)

Apply the owner's requested half-width, half-height factory default through the
repository wrapper, preserving the 3:4 portrait ratio and no-upscaler policy.

- [x] Set the Krea wrapper to 624 × 832 and verify the CLI dimensions in the existing GPU-free wrapper contract smoke; align the live harness expectations and metadata.
- [x] Update current user/architecture documentation and the owner decision; pass the delegated wrapper smoke and repository gate.

Evidence: delegated GPU-free wrapper smoke passed (one test), changed-Markdown
Prettier and whitespace checks passed, and all seven gate lanes passed in
`run.8kYwJ3` with localhost access after the initial sandbox denied bridge socket
binding. The live harness/example expectations and metadata use the new size and
were included in the passing gate. No live GPU render was run for this argument
change; historical render evidence retains its original dimensions.

## Illustrated GUI implementation review (2026-11-13)

Review the completed [M35 implementation](../archive/milestones/p1-m35/milestone-35-illustrated-diary-gui-overview.md)
as a release follow-up, preserving its approved behavior and dependencies.

- [x] Reflush Authentic saves when reconnect interrupted preparation before any creation request was sent; preserve request identity for uncertain admission.
- [x] Suspend photo loading and release viewer leases when an Illustrated refresh fails, while retaining the previous readable text.
- [x] Close immutable Illustrated tabs without waiting on transport and stop queued refreshes after tab close or connection replacement; cover these lifecycle races with regressions.
- [x] Pass focused regressions and all seven repository gate lanes through the delegated test runner; record evidence and limitations.

Evidence: the delegated runner first reproduced all four lifecycle regressions,
then passed 33 controller, viewer, UI and validation tests after the fixes.
Controller tests verify renewed save settling after interrupted preparation,
retained-photo suspension and recovery, immediate immutable-tab close and
rejection of queued reads after close/disconnect. Existing viewer tests verify
that suspension releases URLs and suppresses transport.

All seven `scripts/gate.sh` lanes passed (`run.cseF2t`, 512 frontend tests across
68 files) with localhost access and `RUST_TEST_THREADS=1`; the initial sandbox
run's only failure was G03 fixture socket binding. Documentation Prettier,
local Markdown link targets and whitespace checks passed. This
follow-up changes frontend lifecycle handling only; it does not rerun packaged
WKWebView or live AI/GPU qualification and does not close M64.

## Image engine server shutdown follow-up (2026-11-13)

Ensure server SIGTERM/SIGINT and transport-error exits cancel owned image renders
and readiness probes, wait for supervised process cleanup, and retain the
workspace lock until image staging cleanup finishes.

- [x] Share a registry shutdown signal with configured engines, including reloads; reject work after shutdown and cancel running renders/probes through TERM, grace, KILL and reap.
- [x] Run image shutdown on signal and transport-error exits and drain image work before releasing the workspace lock.
- [x] Verify render/probe shutdown, graceful termination, stubborn-child escalation, staging cleanup and unrelated-process survival using isolated regressions; update contracts and pass the repository gate.

Evidence: application/API shutdown regressions verify a running probe is drained,
new work stays rejected, jobs receive cancellation and worker acknowledgement
precedes resource release. `python3 -m unittest scripts/tests/test_image_shutdown.py`
passed four tests covering seven isolated real-server scenarios: SIGTERM/SIGINT
in actual render and probe modes, stubborn descendant escalation, reload signal
retention and cleanup of a completed first photo while the second render runs.
Every fixture server exited within three seconds; TERM markers, descendant exit,
empty staging, removed discovery, no partial publication and sentinel survival
were asserted. Test log: `/tmp/diary-image-shutdown-smoke.log`.

Final gate `run.XMghLq` passed G01–G07 with localhost/process access and
`RUST_TEST_THREADS=1`; all 508 frontend tests passed. The prior gate's only failure
was workspace-wide Rust formatting, corrected with `cargo fmt --all`. Final
changed-document Prettier and whitespace checks passed. Transport-error cleanup
was checked in the common exit path by source review; the signal scenarios use
synthetic programs, not real GPU inference. SIGKILL remains outside graceful
shutdown guarantees.

## Automatic image engine readiness follow-up (2026-11-13)

Automatically probe configured image engines on connection and when opening
Settings > AI Agents. Run sequential asynchronous checks through the existing
server blocking worker; keep successful checks quiet and report readiness or
transport failures in Global Messages without repeating an unchanged problem.

- [x] Automatically check all configured engines without blocking the interface or overlapping probes.
- [x] Report unavailable prerequisites and check failures in Global Messages; ignore stale replies after disconnect/disposal and deduplicate unchanged problems.
- [x] Cover automatic checks, multiple engines, failure/recovery, stale replies and Settings entry in regressions; update docs and pass the repository gate.

Evidence: the controller and Settings regressions cover automatic connection and
Settings-entry checks, sequential/coalesced probes, manual-check coordination,
prerequisite/discovery/busy/transport warnings, deduplication and recovery,
failed-engine preservation across other successes, and obsolete replies after
disconnect, disposal and reconnect. All 508 frontend tests pass. Gate
`run.pYuuWy` passed G01/G02/G04/G05/G06/G07; G03's sandbox socket failures were
resolved by a complete Rust rerun with localhost access and `--test-threads=1`
(`/tmp/diary-auto-image-checks-rust.log`, exit 0). Final TypeScript, changed-file
ESLint, Prettier and whitespace checks passed. No real image render or packaged
GUI run was needed for this client scheduling change; the existing server
blocking-worker probe route is reused.

## Illustrated prompt directives follow-up (2026-11-13)

The owner requires every configured image prompt directive in every scene prompt.
Update all four providers' Illustrated assets while preserving faithful diary text
and the application-owned trigger prefix.

- [x] Require every directive verbatim in every scene prompt across all four provider assets, with a final completeness check by the agent.
- [x] Update the current prompt contract and owner decision; review provider parity and pass the repository gate.

Evidence: all four provider instruction bodies match and explicitly require full,
verbatim inclusion plus a completeness check. Gate `run.c5mkZj` passed
G01/G02/G04/G05/G06/G07. G03 initially hit sandbox localhost restrictions;
with localhost access, a concurrent run hit `WorkspaceBusy` in an unrelated
Authentic storage test. The full Rust suite then passed with `--test-threads=1`
(`/tmp/diary-prompt-directives-cargo-test-serial.log`). Final changed-document
Prettier and whitespace checks passed. No live generation was run; prompt
compliance remains agent-instructed. Rebuild and restart the server to load the
embedded assets.

## Native scaffold smoke repair (2026-11-10)

- [x] Wait for automatic UI connection and an editable Authentic editor without relying on the Settings-only Connect button.
- [x] Fail before keyboard injection when native editor readiness is missing, with fixture diagnostics.
- [x] Pass delegated readiness regressions, `make smoke` and all seven repository gate lanes; record evidence and limitations.

Delegated evidence: all three embedded-fixture readiness regressions pass,
including delayed connection, a read-only editor and a readiness timeout.
`make smoke` passed with loopback/GUI access: the packaged editor observed 27
trusted native keystrokes and matched the synthetic sentinel; all required
IPC/session markers were present. All seven `scripts/gate.sh` lanes, all 13 Python
harness tests and `git diff --check` passed. Initial sandbox loopback/process
denials were resolved by rerunning with authorized access. These are debug
scaffold fixtures, not ordinary release artifacts or live-provider/IME qualification.

Successful fixture SHA-256:

- Server: `46037a53ad9a029d854cdf82229d07aa6d2bc3bd5090899e110400c86b617c7c`
- Packaged client: `2dbe41842ee5179e62b37c88c4d09cff0d4d19a9256b5fc8fb6d901db5bb6205`

## Current UX documentation review (2026-11-10)

Review the maintained UX contracts against current decisions, Settings, editor,
chat and message behavior. Consolidate repeated rules and keep historical delivery
and acceptance records in the Phase 1 changelog; release qualification stays active.

- [x] Correct UX terminology, containment and interactions against current source and approved contracts.
- [x] Consolidate duplicated rules and move historical context to the changelog without losing evidence links.
- [x] Reconcile affected current-document references and validation requirements.
- [x] Pass delegated documentation checks and record the repository gate outcome.

Review evidence: compared the maintained contracts with SettingsView, the
paragraph-review controller/module contract, chat-context composition, the Global
Messages store/view and CSS tokens. Current behavior lives in the three `ux-*`
documents; historical context and milestone evidence links are recorded in the
[Phase 1 changelog](changelog.md). The roadmap now links the active M64 plan.

Validation evidence (2026-11-10): the delegated runner passed Prettier and
local-link/heading-fragment checks across all 11 changed Markdown documents and
`git diff --check`. All seven repository gate lanes passed: G03 initially failed
in sandboxed localhost bridge tests, then passed in full with localhost socket
access; G04 was rerun after the final prose changes. This documentation review
does not qualify the personal release or close M64.

## README story doodle follow-up

- [x] Create and inspect a doodle explaining the three-step daily ritual.
- [x] Insert the project-local image in the README with descriptive alt text.
- [x] Pass delegated documentation and image-reference checks.

Visually inspected the built-in image generation result. Delegated validation
passed changed-Markdown Prettier, whitespace and image-reference checks; the
project-local image is a valid 1536×1024 PNG. Its final generation prompt is
preserved in [the asset note](../images/start-small-keep-your-story.prompt.md).

## README daily ritual concept follow-up

- [x] Reframe the README around a simple three-minute daily ritual, with accurate product claims.
- [x] Pass delegated documentation formatting and whitespace checks.

Delegated changed-document Prettier and `git diff --check` passed for the README
and this overview after the daily ritual revision.

## README product copy follow-up

- [x] Tighten the introduction and Background into concise product copy while preserving supported capabilities and user control.
- [x] Pass delegated documentation formatting and whitespace checks.

Delegated changed-document Prettier and `git diff --check` passed for the README
and this overview.

## README app icon follow-up

- [x] Display the existing app icon immediately after the root README tagline.
- [ ] Verify the image reference and pass the delegated repository gate.

Delegated inspection confirmed the centered image reference resolves to the
existing 512×512 PNG. The gate passed G01/G02/G05/G06/G07; G03 failed in client
bridge tests. G04 reported README emphasis formatting in concurrently edited
content. Final changed-document Prettier and whitespace checks passed. G03 was
blocked by sandbox loopback permission errors (`Operation not permitted`); the
full-gate item remains unchecked.

Qualify Diary v1.0.0 for personal use on the owner's Apple Silicon Mac, with independently shell-launched server and packaged client. This is the milestone-wide release checklist; the existing M64 feature checklists retain their implementation evidence. The [work plan](milestone-64-personal-release-architecture.md) defines sequencing, verification and evidence handling.

## Version and release-note follow-up (2026-11-10)

- [x] Verify the package, Cargo workspace and Tauri bundle versions are all `1.0.0`.
- [x] Publish a user-facing release note headed `Version v1.0.0` without claiming M64 release qualification. [Release note](../release-notes-v1.0.0.md).
- [x] Run `npm run check:versions`; it reports `Version v1.0.0`.
- [ ] Pass the repository gate. On 2026-11-10, G03 was blocked by sandbox loopback permissions in existing bridge tests and G04 reported pre-existing formatting in `tests/release-artifacts.test.js`; no task files caused either result.

## README and user-guide follow-up (2026-11-10)

Keep the repository landing page short and product-oriented, with the maintained
user-facing behavior guide under `docs/`.

- [x] Replace the implementation-heavy root README with a concise marketing overview, tagline, background and main features. Evidence: `README.md` review, 2026-11-10.
- [x] Make `docs/user-guide.md` the linked home for user-facing operational guidance, and retain its installation, launch, recovery and limitation information. Evidence: `docs/user-guide.md` review, 2026-11-10.
- [x] Verify the changed Markdown links and whitespace. Evidence: local-target existence check and `git diff --check`, 2026-11-10.
- [x] Capture a redacted/synthetic GUI example with a diary draft and completed AI Chat turn, then present it in the root README. Evidence: `docs/images/diary-draft-ai-chat.png` and `README.md`, 2026-11-10.

## Plan revision completion checklist (2026-11-09)

This checklist covers the requested documentation review only; release execution
below remains pending.

- [x] Separate mandatory automated/artifact acceptance from by-human observations throughout the active release plan and authority docs.
- [x] Document repeatable by-human procedures, expected outcomes and evidence limits without making their execution an exit gate.
- [x] Record the owner's completed Qwen Generate Draft, Review Paragraphs and AI Chat run without inventing artifact, version or quality evidence.
- [ ] Pass delegated documentation checks and the repository gate; record the results.

## M31 and latest-change review follow-up (2026-11-09)

Review the completed M31 buffer/source and workflow boundaries, text-only snippet
support, and the latest AI progress change. Fix demonstrated defects within M64's
existing regression and defect-triage scope; preserve concurrent working changes.

Findings reproduced by delegated pre-fix regressions:

- Generation read the configuration epoch after profile lookup, allowing a profile from the previous configuration to be captured with a newer epoch. Capture now samples the epoch before lookup.
- Chat preparation fallback ignored terminal activity observations and continued reporting a completed turn while its transcript read lagged. The matching job acknowledgement now stops that fallback; a fresh submission still reports preparation.
- Paragraph review deferred observing its context promise until after opening a conversation. A failed or cancelled context could produce an unhandled rejection and acquire an unnecessary conversation. Context is now awaited inside the cancellation race before opening.

- [x] Reject generation capture when configuration changes during profile lookup.
- [x] Stop Chat fallback heartbeats when the same job has an authoritative terminal observation.
- [x] Handle paragraph-review context failures and cancellation before opening a conversation.
- [x] Pass focused regressions and the full delegated gate; record evidence and limits.

Delegated evidence: the six new regression cases failed before implementation.
After fixes, all 32 tests in `agent-progress`, `activity-feedback`, `review-progress`
and `paragraph-review-adapter` pass, including a fresh Chat submission after a
terminal acknowledgement and late conversation-open cleanup. All 76
`diary-application` Rust tests pass, including the configuration/profile race.
Synthetic `scripts/smoke/agent.py` and `scripts/smoke/review.py` pass with temporary
loopback permission. Final `scripts/gate.sh` G01–G07 all pass after formatting;
`git diff --check` passes. Earlier sandbox/formatting failures were resolved.
This evidence supersedes the earlier failed gate result for this working tree;
it does not qualify a packaged release or add live-provider/native evidence.

## Scope

- Ordinary release binaries and `.app`, matching versions, embedded prompts/helper, notices, private configuration and separate shell launch.
- Complete editing, source, AI, review, export and recovery workflows, including the packaged/native obligations in [E1–E13](implementation-handoff.md#capability-evidence-register).
- Native keyboard, Korean IME, focus, resize, Retina symbols/bitmaps, settings persistence, reduced motion, reconnect/wake and measured AI responsiveness.
- Installation/run/recovery instructions and an honest record of remaining limitations.

This plan adds no product behavior, dependency or build tool. Public distribution, Intel, signing/notarization, App Store delivery, history, and Phase 2 multiple-prompt management/evaluation remain outside scope. Ayumi mutations and text-only snippet Trash remain disabled. Unresolved iCloud conflict versions remain a known gap, not a new implementation task.

## Existing M64 work and evidence limits

| Work                                                                    | Existing evidence                                                                                                                 | Optional by-human observations                                                                                                                         |
| ----------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [Draft candidate table](milestone-64-draft-candidate-table-overview.md) | Implementation, regression fixes and full gate passed                                                                             | Narrow Explorer visual inspection, bitmap controls, Info focus return and candidate tab reuse in the packaged app                                      |
| [Caret paragraph review](milestone-64-paragraph-review-overview.md)     | Application/adapter/editor boundaries, prompt/context follow-ups, independent profile selection, regressions and full gate passed | Native suggestion/Accept/Reject/undo/autosave and isolated user chat; synthetic live-model examples and explicit limits on writing-quality conclusions |
| [Settings and Status Line](milestone-64-status-line-overview.md)        | Ordering, saved toggles, eligibility, foreground colors, left alignment and full gate passed                                      | Packaged layout, persistence, disabled/ready transitions and operational status when readiness indicators are hidden                                   |

Previously passed gates establish the recorded revisions only. They do not qualify the final release artifact. The overall milestone remains Planned until release execution starts; no acceptance box below is satisfied by writing this plan.

## Acceptance policy (owner update, 2026-11-09)

By-human tests are documented in the [manual test guide](milestone-64-by-human-tests.md)
and **exempt from M64 and Phase 1 exit gates**. This supersedes earlier requirements
to obtain human-run packaged/native, phone/live-iCloud, visual/IME or live-model
proof before closure, including deferrals from earlier milestones. Unrun manual
cases remain unverified; exemption does not mean passed. Missing manual access or
evidence cannot keep an otherwise complete milestone open.

Required acceptance remains the automated regressions, ordinary release artifact
and process checks, feasible packaged automation, documentation and final gate
specified below. A06 may close with an evidenced feasibility disposition; missing
GUI tooling must not turn into a mandatory human test. Known failures still need
triage and fixes or an explicit scope decision; this exemption does not dismiss
observed defects. Service-write, dependency and user-data boundaries still apply.

## Completion checklist

Each required automated/artifact item needs a dated result, exact artifact/revision,
method, observations and evidence link. For mixed items, record the required result
separately from the linked non-gating H cases. A blocked required automated case
stays unchecked; exempt manual cases need no further waiver. Follow the
[execution order and evidence rules](milestone-64-personal-release-architecture.md#execution-order-and-evidence-rules).

- [ ] R01 — Inventory E1–E13, prior milestone deferrals, existing M64 checklists and unresolved findings; map each to current evidence or a release scenario, with no unexplained gaps.
- [ ] R02 — Build ordinary Apple Silicon release server/client and `.app`; verify package/Cargo/Tauri `1.0.0`, API/schema compatibility, notices, server-embedded generation/chat prompts and Apple helper, client-bundled paragraph-review prompts and absence of fixture/fault-injection features. Record hashes, OS/toolchain and build commands; helper fallback validation does not satisfy live Apple integration.
- [ ] R03 — Build an automated copied-install/process smoke using absolute paths and private synthetic configuration; prove launch without Vite or checkout/build-cache resources, discovery/authentication rejection, second-client/stale-discovery handling and owned-process cleanup. Exercise packaged launch/close where automation is feasible (A06); human folder-access/close observations are H01.
- [ ] R04 — Verify Create Empty, Draft/Entry shared Authentic editing, composition-aware autosave, date/tab/close guards, external changes, failed/uncertain save recovery and restart persistence through automated application/editor/integration tests. Assert acknowledged durable content and preserved unsaved buffers; native editing/IME observations are H02/H08.
- [ ] R05 — Verify import/date/selection/source navigation and guarded body-only saves for Narihito schema 1 recordings and schema 2 manual snippets through automated producer reopen/read-back tests. Preserve metadata/audio and truthful unsupported/conflict outcomes. Phone/live-iCloud and mounted-provider observations are H03.
- [ ] R06 — Reconfirm automated native/server Trash interruption/receipt/restart and producer catalog/reopen coverage on the final revision; cover preview/dialog/recovery controls in UI tests and feasible packaged automation. Use disposable fixtures. Human Trash observations (H04) are optional, consistent with M15 automated-only acceptance.
- [ ] R07 — Verify generation, AI Chat and candidate review with automated eligible-snapshot, unavailable-agent, provisional/validated, partial/cancelled, off-date, stale-baseline, serialized accept/reject, discard and restart-loss cases. Reuse approved real-profile evidence with an impact assessment; additional live/manual runs are H05/H06.
- [ ] R08 — Audit automated coverage across all three M64 feature plans: candidate tab retention, independent Paragraph Review profile, review without a generated candidate, stale acceptance refusal, undo/autosave, user-chat isolation and creation-time context. Feasible packaged automation is A06; remaining visual/live quality observations are H05–H07.
- [ ] R09 — Verify shortcut/palette, focus, composition guards, resize/layout constraints, symbol fallback, settings persistence and guarded config reload in existing automated suites and feasible packaged automation. Native Korean IME, Retina appearance and direct focus/layout observations are H07/H08.
- [ ] R10 — Verify slow/valid-stream/malformed-flood, save/control availability, bounded publications/payloads and reconnect/reload/restart/lease behavior with deterministic automated tests and ordinary-artifact synthetic process checks. Same-session baseline restoration is silent; a new completion after temporary disconnect announces once; no duplicate inference. Direct packaged timing/RSS and actual sleep observations are H09.
- [ ] R11 — Verify iCloud export saved-revision guards, external-edit confirmation, unavailable/download-needed/denied mapping, cancellation, uncertain/restart reconciliation and staging cleanup with automated adapter/temp-directory/fault tests. Record that these do not prove File Provider behavior or remote upload; live observations are H10.
- [ ] R12 — Verify Notion saved-revision/conflict/recovery and UI controls with synthetic service and application tests. Assess changes against prior authorized live round-trip evidence. Any additional human/live round trip is optional H11 and stays within the authorized throwaway root.
- [ ] R13 — Review privacy/redacted diagnostics, dependency notices and enabled capability limits; update the user guide/README with tested installation, independent launch, shutdown, configuration, recovery and known limitations. Reconcile stale documentation against current independent Paragraph Review profile behavior.
- [ ] R14 — Delegated final `scripts/gate.sh` (all seven lanes), version checks, production build and affected synthetic/native smokes pass for the final revision. Record artifact provenance and distinguish release-artifact results from debug/fault-injection results.
- [ ] R15 — Audit every required automated/artifact scenario and Phase 1 exit criterion, resolve failures or record explicit scope decisions, and give each non-gating H case an honest disposition. Complete required linked checklists and update phase/roadmap/handoff status together; archive plans only when acceptance evidence supports Done. Unrun exempt manual cases do not block closure.

## Automated test tasks

Owner follow-up (2026-11-09): automate release checks wherever practical. These
are implementation tasks within M64, not tests added or passed by this planning
update. Complete them before the final R14/R15 audit; link each result to its
release checklist item. Reuse existing coverage first and add tests for uncovered
failure modes rather than duplicating passing assertions. The [automation
matrix](milestone-64-personal-release-architecture.md#automated-test-matrix) defines
placement, assertions and evidence limits.

- [x] A01 — Add release-path artifact verification for versions, architecture, notices/resources, helper availability and fixture exclusion, with negative cases that prove missing/wrong/contaminated artifacts fail (R02/R14).
- [ ] A02 — Extend isolated process smokes to accept explicitly supplied ordinary release artifacts; automate independent launch, discovery/rejection, restart and cleanup, proving an unrelated process and the separately launched server survive client cleanup (R03/R14).
- [x] A03 — Audit and fill integration gaps across source/Authentic save, review and export recovery using existing producer, fault and fake-service harnesses; assert read-back, metadata/audio preservation, deduplication and no repeated side effects. Link existing coverage when no addition is needed (R04–R07/R11–R12).
- [x] A04 — Audit cross-feature UI/application regressions for candidate lifecycle, paragraph-review isolation/undo/stale guards and persisted independent profiles/Status Line settings; add only missing cases and link existing coverage (R08–R09).
- [ ] A05 — Audit and extend deterministic slow/flood/disconnect/reload/lease tests for continued saves/control, bounded publications/payloads, correct restored/new completion announcements and zero implicit inference. Exercise ordinary release process paths with an external synthetic CLI; feasible packaged automation is A06 and optional real-device measurements are H09 (R07/R10).
- [x] A06 — Automate feasible ordinary packaged GUI actions, screenshots and focus/geometry assertions with available macOS tooling; report unavailable GUI automation and link native/IME/provider observations to the exempt manual guide (R08–R10).
- [ ] A07 — Document and run separate offline, artifact and GUI automation commands with meaningful failure statuses, bounded deadlines, disposable data and exact artifact provenance; pass delegated checks and link remaining gaps to R01–R15 (R14/R15).

Automation task completion needs either passing implemented tests or an explicit
coverage/feasibility disposition with evidence. Existing equivalent tests can
satisfy A03–A05 after a relevant rerun. For A06, an unavailable GUI runner may
complete the feasibility assessment but cannot establish unobserved native
behavior. Record those observations as exempt H cases. No skipped required
automated/artifact case counts as passed.

## Preserved evidence decisions

The [decision register](../decisions.md) remains authoritative:

- Native VoiceOver proof is exempt; automated accessibility coverage remains required.
- Qwen automated compatibility coverage remains required. The owner reports the by-human Generate Draft, Review Paragraphs and AI Chat run completed; see the [scoped evidence note](milestone-64-by-human-tests.md#qwen-ai-agent-owner-reported-completion). Earlier GPU-throttling exemptions remain historical; no additional Qwen live run is an exit gate.
- M15 has automated-only acceptance. Phone/live-iCloud Trash behavior is an evidence limit, not a deferred manual release gate.
- M14 phone/live-iCloud and M26 live File Provider observations are now non-gating H03/H10 under the owner update above. Local directory smokes still do not establish those capabilities.
- The M11 packaged navigation waiver closes that milestone only. Qualify the current complete release workflow without reopening its historical acceptance.
- Notion test writes remain limited to the previously authorized dedicated throwaway root. This plan authorizes no private diary mutation, new destination, account spend or real-data deletion.

## Evidence record

Planning baseline: 2026-11-09. This revision runs no release workflow or live inference; the separately owner-reported Qwen manual completion is recorded in the manual guide. Add execution results here using the work plan's evidence format; retain previous feature evidence at its linked source.

## Plan review and corrections (2026-11-09)

Review against the actual build, asset adapters, smoke harnesses and existing
evidence contracts found and corrected these planning gaps:

- Added stage dependencies, prerequisite discovery, E1–E13 traceability and explicit pass/blocked/exempt rules, including evidence reuse and invalidation after changes.
- Corrected asset ownership: server-embedded helper and generation/chat prompts, frontend-bundled paragraph prompts. Added copied-install qualification to catch accidental checkout/build-cache dependencies.
- Made ordinary packaged slow/valid-stream testing executable through the existing external fake CLI, with separate malformed-output tests and measurement definitions.
- Removed implied duplicate-test obligations; coverage audits can reuse equivalent passing tests. Unavailable GUI automation does not pass the remaining native scenarios.
- Distinguished silent baseline history from newly observed completion after disconnect, helper fallback from live Apple success, and POSIX-denied access from actual TCC/provider evidence.

Release and automation execution remain pending. The subsequent owner update
above changes manual acceptance policy only; product behavior is unchanged.

Documentation evidence: the acceptance policy and R03–R12/R15 below separate
required and exempt coverage; [H01–H12](milestone-64-by-human-tests.md) contain
procedures/expected outcomes and the scoped Qwen record. The decision register,
phase, roadmap, handoff and linked feature plans carry the same override.

## Additional review corrections (2026-11-09)

- Split mixed R items into verifiable automated obligations and linked H observations, avoiding manual requirements hidden in release closure or feature checklists.
- Retain A06 feasibility closure and deterministic load coverage without promising inaccessible GUI/phone/provider automation or treating synthetic results as real-device measurements.
- Apply the manual exemption to Phase 1, the handoff and feature follow-ups; preserve defect triage and service/data authorization boundaries.
- Record the owner's Qwen completion separately from agent-executed or artifact-qualified evidence.

## Plan revision validation (2026-11-09)

Delegated `test_runner` validation passed changed-document Prettier, local-link
and new policy/Qwen-anchor checks, plus `git diff --check`. The full
`scripts/gate.sh` run passed G01/G02/G04/G05/G06/G07. G03 initially failed because
the sandbox denied loopback sockets; with loopback access the 94 client tests
passed. The workspace rerun still failed nine Apple Foundation Models tests with
unavailable/probe-timeout results. G03 remains failed; the validation checklist
item stays unchecked. No passing full gate or release acceptance is claimed.

This change updates plans and evidence policy only. No release artifacts,
by-human procedures or live workflow were executed by this documentation task;
the Qwen completion note is the owner's separately supplied report. Concurrent
implementation/test edits were preserved.

## Execution checklist (2026-11-10)

- [x] Implement explicit ordinary-artifact scans with negative regression cases.
- [x] Implement copied-install lifecycle checks with PID-bound readiness, bounded cleanup and harness regressions.
- [ ] Run offline coverage, production builds, artifact/process checks and assess GUI feasibility.
- [ ] Record coverage ledger, exact provenance, limitations and final delegated gate.

Execution ledger: [release evidence](milestone-64-release-evidence.md).

2026-11-10: A01/A04 and the harness implementation checklist are supported by
[delegated results](milestone-64-release-evidence.md#delegated-results-2026-11-10).
A02/R03 native cleanup and A06 packaged actions remain separate; The approved M24 findings are resolved in the post-hardening evidence below. M64 is Active, not release accepted.

## Approved review-defect resolution (2026-11-10)

Owner approved resolving the five historical M24 findings within M64.

- [x] Appended paragraphs own missing separators without a spurious replacement or merged text.
- [x] Reject checks disk state outside the global review mutex and revalidates admission.
- [x] Review startup preserves edits/composition that arrive during the server request.
- [x] Watcher reads from before a completed decision cannot invalidate its newer revision.
- [x] Lost-reply stale decisions clear obsolete controls and reload saved state safely.
- [x] Focused regressions, final gate, affected smokes and ordinary release artifacts pass after these runtime changes.

Final post-hardening gate and artifact results are in the [execution ledger](milestone-64-release-evidence.md#final-post-hardening-results-2026-11-10). Required copied-app lifecycle and ordinary-release streaming/save-control scenarios remain open; exempt human observations do not block closure.

## Implementation review and enhancement

- [x] Regress and fix cleanup when an owned process leader exits before its descendants.
- [x] Reject malformed or unrelated discovery records without crashing readiness.
- [x] Verify packaged license contents against the shipped notice inventory, including missing/changed-file negatives.
- [x] Handle a committed review decision whose updated editor presentation is refused, without retrying the mutation.
- [x] Recheck paragraph append subset/boundary behavior and fix demonstrated regressions.
- [x] Pass delegated focused checks, full gate and affected release checks; update evidence.

Implementation review validation: [focused, gate and rebuilt artifact results](milestone-64-release-evidence.md#implementation-review-follow-up). The full Rust workspace rerun passed after the initial transient synthetic Apple-helper failure. M64 release scenarios listed above remain open.

## Packaged GUI test attempt

- [x] Launch an isolated ordinary release fixture and record artifact identity.
- [x] Exercise observable native GUI controls, editing/settings/dialog focus and close where computer-use tooling permits.
- [x] Record passed/failed/unverified observations and verify owned-process cleanup separately from the independent server.

[Packaged GUI evidence](milestone-64-release-evidence.md#packaged-native-gui-run-2026-11-10) records the successful scoped run, clean client exit and durable synthetic text. AI Activities focus return remains inconclusive; copied installation and AI/provider/native IME scenarios are not claimed.

## Packaging and release Make targets

- [x] Add documented phony targets for the ordinary release app, standalone server and combined build using the existing release commands.
- [x] Verify target discovery, dry-run recipes and execution despite same-named files.
- [x] Pass the delegated full gate.

Review follow-up:

- [x] Audit build/packaging commands, smoke prerequisites, artifact exclusion and gate isolation; fix demonstrated defects with regression coverage.
- [x] Run delegated focused harness checks and the full gate; record remaining limitations.

Review findings and fixes: native smoke now builds the fixture server and selects
an isolated loopback port; custom target paths reach both smoke and debug
exclusion checks; release scans reject `DIARY_FAULT`; gate invocations own
separate log directories and preserve other runs' output. Regression tests cover
the Make recipes, target collisions, custom paths, exclusion CLI and concurrent
gate success/failure reporting.

Delegated review validation built the ordinary server and `.app` with
`CARGO_TARGET_DIR=/tmp/narihito-release-target make release`. Explicit release
artifact verification and both the standalone server smoke and copied-server
release smoke passed. The Apple helper was unavailable in this build; no live
Apple integration or native GUI qualification is claimed. Final focused JS tests
passed 13/13, the full Python harness suite passed 13/13 and the full gate passed
G01–G07. ESLint, changed-document Prettier and `git diff --check` passed. The
successful gate and Python runs required loopback/process access beyond the
restricted sandbox; the earlier sandbox-denied failures are superseded by these
results. Existing M64 native/copy-install qualification gaps remain separate.

## Illustrated upload EXIF regression follow-up (2026-11-13)

- [x] Confirm the reported start rejection from redacted logs and inspect photo metadata without exposing diary content.
- [x] Accept generated PNG EXIF metadata without weakening the orientation guard or changing local originals; add regression coverage.
- [x] Verify affected exports and real-photo preparation, then pass `scripts/gate.sh`; record evidence and deployment limits.

The redacted server record at `2026-11-13T22:00:02.505+09:00` reports
`export.route`, stage `start`, code `invalid_input` in
`runtime_root/<workspace-key>/logs/server/server-2026-11-13.log` (line 3070).
The client reported operation prefix `d02b95e0`; the server rejection record has
no operation ID. The three published photos for November 6 contain `eXIf`
chunks; the inspected first photo's top-level TIFF tag is an EXIF sub-IFD pointer,
not an orientation tag. The converter rejected every EXIF chunk before admission,
so ordinary generated metadata was incorrectly mapped to invalid input.

`export/jpeg.rs` now checks ImageIO's decoded orientation property: absent or
identity orientation is accepted, and non-default orientation remains rejected.
The fresh pixel-only JPEG encoder still excludes source metadata. Synthetic
fixtures cover generation comments, identity orientation and rotated orientation;
accepted outputs must equal the metadata-free reference JPEG and preserve inputs.

Delegated verification passed: the JPEG tests (including a temporary read-only
check converting all three affected photos to height 480 with originals unchanged),
10 Illustrated export tests, formatting and all seven `scripts/gate.sh` lanes.
The temporary private-photo harness was removed. The initial sandbox-limited Rust
test failure was superseded by the passing gate with loopback access.
The ordinary debug `diary-server` build passed. Restart the running server to load
the correction, then retry upload; no production Notion upload or server restart
was performed during verification.
