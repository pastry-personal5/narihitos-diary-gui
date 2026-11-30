# Editing and agents

Status: Active

This defines client state ownership, Candidate review and runtime-selectable agent adapters. The [canonical UX](../ux-gui.md) governs visible behavior; the [API](api-and-processes.md) carries validated use cases.

Paragraph Review, for the paragraph at the caret, has its own [module boundary contract](paragraph-review.md). It is separate from the Candidate review flow described here.

## Editor and client state

React owns layout, focus and view subscriptions. Application controllers own active dates, retained Editor tabs, snippet inclusion, command availability and run/result state. A dedicated CodeMirror module owns one EditorState per resource ID, including undo/selection/scroll and extensions. Use one active EditorView and switch retained states; destroy the view/subscriptions on unmount. Keep streamed text and keystroke document storage outside global React state. Client application state machines depend on a typed bridge port; Vitest can use a fake without loading Tauri.

Draft and Entry both resolve `AuthenticId`/date to the same buffer, view state and ordered save queue. Source buffers have explicit Save and a base observation token. Candidate buffers are read-only, transient and never eligible for save/export as Authentic. A focused snippet opens its buffer independently of its checkbox; checking it changes only generation inclusion. Multiple Explorer paths to one resource activate its existing buffer/tab rather than create competing editors.

Authentic save states are `clean`, `dirty`, `saving`, `save_failed`, `external_conflict`; source states add unsupported/read-only capability. Date/tab/close transitions guard all buffers they would discard. Date change waits for pending Authentic saves and resolves dirty source buffers; switching ordinary editor tabs preserves states and does not discard pending edits. Explicit discard warns about loss and returns to the last observed saved body. A network timeout queries the original operation before retry; do not create duplicate saves.

One command registry routes toolbar, native menu, palette and keyboard shortcuts to the same state transition. Local Cmd+Shift+P opens the command palette; Cmd+S explicitly saves sources or flushes Authentic. Keyboard composition suppresses app shortcuts that would interrupt IME. Pane resize supports keyboard and pointer, visible focus and minimum editor/control sizes; restore focus to the invoking control when a dialog/palette closes. Native icon buttons always have canonical accessible names and text tooltips. Use native checkbox/group/disclosure semantics for the grouped snippet hierarchy rather than incomplete ARIA tree semantics.

## Paragraph alignment and review

Start review only after the Authentic queue is clean and the server has verified its current revision matches the chosen candidate's captured generation baseline. A changed baseline requires regeneration, not an implicit rebase. A review binds `{session, authentic_id/date, baseline_revision, baseline_body, candidate_id, candidate_body, rules_version:2}`. Represent an absent baseline as a virtual empty revision until the first accepted insertion; starting review writes no file. The chosen candidate has already passed output validation and belongs to that session/date. Pending suggestions live in memory; manual editing of this Authentic buffer pauses until review ends. Source editing remains independent.

Alignment rule 1 uses lossless Markdown source ranges, not rendered HTML or sentences. A prose paragraph is one review unit, including its hard/soft wrapped lines. A heading, list item with continuation/nested content, blockquote paragraph, fenced code block, or table is an indivisible structural unit; blank separators attach to the preceding unit, with initial whitespace retained as a prefix unit. Never split a fence/table into unrelated lines. Such structures are visibly labeled in the review so a paragraph decision cannot silently edit half a structure. If the tokenizer cannot preserve exact source spans, reject review as unsupported instead of falling back to whole-file replacement.

Compute a longest common subsequence of byte-exact unit text; choose earliest baseline index then earliest candidate index for ties. Unchanged units are anchors. Within each differing region pair baseline/candidate units by order: each pair is a single replacement decision, remaining baseline units are individual deletions and remaining candidate units are ordered insertions at that boundary. Stable hunk IDs include rules version, baseline/candidate digests and unit positions. Cap combined unit count at 4,000 and alignment work at 4 million comparisons; larger/ambiguous-to-tokenize documents return a visible review-limit error, never silently switch adoption mode.

Example: baseline `[A, B, C]`, candidate `[A, B2, X, C]` produces replacement `B→B2` and insertion `X` before C. Accepting X alone saves `[A, B, X, C]`; rejecting B2 leaves B. For deletion `[A, B, C]→[A, C]`, accepting the B deletion removes only B. Repeated paragraphs use the deterministic tie rule. Trailing/leading whitespace changes are explicit units/parts of replacements; reconstructing all accepted hunks must equal candidate bytes exactly.

Every unit decision is `pending`, `accepted` or `rejected`. Recompose from the immutable baseline plus accepted hunks in original order, not by applying shifting character offsets to the current editor. Accept one hunk at a time through the server, with current review revision, durable operation ID and expected prior accepted-set digest. The server recomposes the same result and publishes via normal Authentic save. Its durable result records the hunk, resulting revision and before/after accepted-set digests in the same transaction as the save receipt; only then update memory and acknowledge acceptance. A lost reply is resolved by `get_operation`/the original operation ID before checking a missing review or stale revision. Within a live review, replaying that committed result repairs memory only when the current set matches its before-digest; it never regresses later accepted decisions or publishes again. After restart, the saved body/result is recoverable while the transient review remains gone.

Serialize accepts, rejects and end-review against the same review/resource coordinator. End-review, regeneration and date/close transitions wait for admitted accepts to settle or become explicitly uncertain; discarding a pending suggestion cannot retract an already admitted write. A failed accept retains the saved accepted set and offers retry/discard of the pending action. An uncertain accept requires operation reconciliation before another decision or manual save. Rejection writes no file. Hunk states cannot be toggled after commitment; subsequent manual correction uses normal editing after ending review.

The baseline stays fixed while expected saved revision advances for the review's own accepted writes. Any unrelated local/server/external revision change invalidates remaining suggestions; accepted text stays saved. Do not silently rebase. Ending review discards pending hunks and resumes editing. Leaving a date ends its active review after admitted accepts settle and discards pending hunk decisions; background generation and completed candidate results remain session-owned and attached to their original date. Returning may reopen those candidates, but stale baselines remain ineligible for review. Client close cancels agent runs and discards all transient reviews/candidates after the save/cancel guards. Server restart loses review/candidates; the last acknowledged accepted paragraphs survive. Regeneration ends the old review after admitted accepts settle and creates new candidates against a newly captured saved baseline.

## Agent port and profiles

The application owns `PromptResolver::resolve(PromptSelection) -> ResolvedPrompt`, `ResolvedPrompt::prepare(AgentRequest) -> PreparedAgentRun` and `AgentRunner`: `check(profile) -> ProfileCheck`, `run_prepared(PreparedAgentRun, event_sink, cancellation) -> AgentOutput`. Its standalone `run(AgentRequest, ...)` helper resolves/prepares at invocation and calls the same execution engine; admitted chat/generation work uses its captured definition. `AgentRequest` includes mode, immutable context, schema version, limits and selected profile handle; no frontend command strings. Codex, Claude Code, Qwen Code and Apple Foundation Models implement this same port. CLI adapters use one-shot processes for chat turns and each candidate; Apple uses a fresh native model session per run. Persistent model sessions across turns and direct cloud-provider APIs are outside this design. Selecting another alias starts a new chat session or generation; never silently switch profile/model after a failure.

Profile states distinguish `missing`, `unsupported_version`, `unavailable`, `available_auth_unknown`, `unauthenticated`, `ready`, `busy`, `failed`. Read version/status only through verified non-inference checks, bounded to 5 seconds. Never read/copy login files or use a model turn as an auth probe. A missing optional CLI or unavailable system model disables only that profile. Codex accepts stable `codex-cli` versions **0.167.0 and newer**, with no upper bound (owner update, 2026-11-25). Version components must be three canonical unsigned integers; prerelease and malformed versions are rejected. This is best-effort upgrade compatibility: newer versions use the existing isolated `exec --json` invocation, tolerate unknown event kinds and additional fields, and still require successful exit, valid JSON records, `turn.completed`, no `turn.failed` and a validator-approved last-message file. Missing flags, protocol changes and rejected model pins surface as run failures; a ready profile check verifies version/sign-in, not inference compatibility. Other CLI adapters retain their version-family policies. Protocol fixtures from [agent research](../research/agent-assisted-diary-composition.md) record the original inspected versions; newer releases are not automatically qualified.

| Adapter     | One-shot protocol family to validate                  | `profile_home` environment variable | Default binary on `PATH` |
| ----------- | ----------------------------------------------------- | ----------------------------------- | ------------------------ |
| Codex       | `exec`, stdin prompt, NDJSON and output-schema file   | `CODEX_HOME`                        | `codex`                  |
| Claude Code | print mode, stdin prompt, stream JSON and JSON Schema | `CLAUDE_CONFIG_DIR`                 | `claude`                 |
| Qwen Code   | headless stdin, stream JSON and JSON Schema           | `QWEN_HOME`                         | `qwen`                   |

CLI profiles configure the selected home with `agents.profiles[].profile_home`. An optional `executable` overrides the default binary lookup in the server's launch `PATH`; resolve the chosen executable to an absolute path before checks or runs, following the [configuration contract](configuration-and-exports.md#configuration-schema-and-validation). An omitted override is valid; an unavailable executable or profile home disables only that profile. Apple profiles use neither CLI setting.

Concrete flags belong to versioned adapter fixtures; the research records inspected versions and limitations. Do not generate a command line by concatenating user text. Provide schema via a private run file only when the protocol requires it; prompt text goes on stdin. No runtime dependency on a particular installed agent.

## Apple Foundation Models adapter

`apple-foundation-models` selects Apple's on-device system language model through a server-owned native adapter. Apple's [Foundation Models guide](https://developer.apple.com/documentation/foundationmodels/generating-content-and-performing-tasks-with-foundation-models) describes `SystemLanguageModel.default`, `LanguageModelSession` and the required availability check. The adapter checks the supported OS/framework and model availability without inference, then rechecks before each run. Redacted unavailable reasons distinguish unsupported OS, ineligible device, Apple Intelligence disabled, model not ready and unknown unavailability. Availability does not require a CLI login, profile directory, executable, API key or cloud account probe.

Internal design: keep the Swift framework boundary in infrastructure behind `AgentRunner`; the application and WebView receive only the existing typed requests/events/results. The concrete native binding or helper, SDK/toolchain and build integration require the normal approval before adoption. This design does not establish packaged Rust/Swift interoperability. No arbitrary native calls, tools or filesystem operations are exposed to the model. Inference uses the selected on-device model; there is no automatic cloud or CLI fallback.

Each admitted chat turn or candidate creates a fresh session with asset-loaded instructions and the immutable context. Chat still resends its memory-only transcript. Generation maps guided output to the same closed generation schema and applies the common validation/review rules; do not use the supplied template fields as an alternate output contract. Apple does not receive model or reasoning-effort overrides. The OS can update the system model, so acceptance records OS/SDK and available model metadata rather than claiming a pinned model version.

Map context exhaustion, unavailable assets, unsupported language, refusal/guardrails, rate limiting and decoding failure to redacted typed outcomes. Apple's [error reference](https://developer.apple.com/documentation/foundationmodels/languagemodelsession/generationerror) varies by SDK; validate the actual error API for the approved build. Context failure offers reduced selection or a new chat; never silently truncate, summarize or retry through another provider. The common byte bounds are upper bounds, not a promise that the native model accepts that much input.

## Client feature and lifecycle ownership

The composition root [App](../../src/components/App.tsx) uses one application
[controller graph](../../src/application/controllers.ts) per bridge. The graph
constructs NavigationModel, GlobalMessagesStore, SourceTrashController /
TrashCoordinator, AIChatController, GenerationController,
CandidateReviewController, ExportController and ActivitiesRuntime. Graph-specific leases defer final
teardown through React StrictMode rehearsal; replacement of a bridge disposes
the old graph independently. Hooks subscribe and translate input rather than
constructing another business-state lifecycle.

StandardLayout, MainToolbarStrip and MainContent own window structure and pane
widths. TabbedEditor composes open Editor tabs, the retained CodeMirror host,
CandidateEditor, ReviewControls and Global Messages; hiding Settings or opening
Activities does not replace controllers. Navigation owns calendar/import
selection and retained resources, receives a message sink, and publishes source
move reconciliation. SourceTrashController coordinates deletion guards and
recovery separately from navigation. GlobalMessagesStore owns only bounded
notices. ActivitiesRuntime observes jobs of every kind independently of mounted
feature panes, and its store is the one announcer of job outcomes (exports,
imports and paragraph-review failure included); feature controllers keep only
click-time refusals and editor results. Settings and AI Agents consume application interfaces; shared
profile wording lives in application, outside the polling hook.

The outer [controller hook](../../src/components/useAppControllers.ts) creates
one shared SessionBudget and a [CodeMirror buffer collection](../../src/editor/resource-buffers.ts),
then injects them into the application graph. The
[composition root](../../src/composition.ts) supplies the adapters, such as the
photo loader and the Paragraph Review AI, so components and editor code never
import an adapter. Application code depends on
[buffer ports](../../src/application/editor/buffers.ts), never CodeMirror or a
DOM host. The collection selects the active retained buffer and owns attachment;
resource identity and transition ordering stay in ResourceCoordinator. Closing
or replacing a host does not replace save sessions or retained editor state.

[SourceMutations](../../src/application/navigation/source-mutations.ts) owns
source save/retry and Trash preparation/reservation policy, operating on each
resource's single save state. It does not own a second resource map or transition
queue. ResourceCoordinator applies identity changes when a moved source must
become a detached copy. TrashCoordinator retains durable operation discovery
and reconciliation; reservations remain separate from source observations.

[Application action policy](../../src/application/actions/app-actions.ts)
supplies the common availability decisions and commands used by toolbar,
palette and keyboard shortcuts. Commands re-evaluate eligibility and current
selection at invocation. React binds subscriptions, modal/focus effects and
shortcut listeners; it does not derive policy from nested save queues.
Profile status consumers use the application ProfileStatusModel contract, and
shared subscription plumbing avoids importing another feature's presentation
hook. Frontend architecture tests enforce these dependency directions.

## Prompt assets

All app-authored instructions come from `assets/prompts/<agent-type>/`; the [asset contract and inventory](../../assets/prompts/README.md) define metadata, substitution and current gaps. Inspect and reuse existing files before writing new prompts. Load and validate them in infrastructure, including session, task, style and any approved repair instructions; no prompt prose or fallback prompt belongs in source code. Missing/invalid assets disable the affected action visibly. A template's presence does not establish schema compatibility, approve additional workflows or authorize hidden extra calls.

P1-M30 implementation: [application prompt contracts](../../src-tauri/crates/diary-application/src/agent/prompt.rs)
separate app-authored logical PromptId, exact-content PromptRevision,
PromptAction, provider/default PromptSelection and AgentExecutionSettings.
Infrastructure [prompt modules](../../src-tauri/crates/diary-infrastructure/src/agent/prompts/mod.rs)
own the embedded catalog, strict parser, single-pass renderer and SHA-256
revision computation. The digest length-prefixes exact task and paired session
asset bytes, including metadata. A ResolvedPrompt retains an immutable renderer
and defaults; preparation needs no catalog or GUI bootstrap. PreparedAgentRun
captures provenance, profile, locale, action through its immutable request,
schema-1 input/output versions, bounded rendered parts and effective settings.
No template or rendered-content type implements Debug/serialization; request
packet Debug implementations redact bodies. Diagnostics retain closed fields
and do not log prompts or arbitrary identity strings.

Chat resolves/prepares before admitting each new turn and keeps provenance with
that turn. Generation resolves once during source capture, accounts for retained
definition bytes in its reservation and renders every sequential style from the
same definition. Candidate provenance belongs to its parent generation context.
Provider protocols receive only prepared task/session parts and settings; Apple
cannot fetch another session asset during execution. Missing/invalid required
parts fail before inference without fallback. The existing runner/supervisor,
version probes, cancellation epoch and output validators remain the single
execution path. No command, HTTP/SSE JSON, permission, producer or durable format
changed. Revision history, prompt management/selection UI and evaluation policy,
datasets, scoring and persistence remain Phase 2 / Diary v2.0.0 work. Synthetic
byte-equivalence and capture tests do not prove output quality or satisfy M64's
native/live release obligations.

## CLI connector boundary

The [agent-connectors crate](../../src-tauri/crates/agent-connectors/README.md)
owns CLI resolution, isolated invocations, provider preflight, protocol parsing
and bounded collection for Codex, Claude Code and Qwen Code. Its synchronous
API accepts the caller's prepared text, model settings and optional JSON Schema.
It returns final bytes, any structured-output indication and content-free
process metadata. The ordered event callback carries lifecycle changes and
provisional text during a call. A caller supplies its stop signal and waits for
process and scratch cleanup before using the terminal outcome.

[Diary infrastructure](../../src-tauri/crates/diary-infrastructure/src/agent/engine.rs)
resolves aliases and assets, maps events and diagnostic codes, validates output
against the relevant Diary domain contract and shares one stop registration
across each check or run. The application owns job admission and the cancellation
guard. Configuration preflight uses the same executable resolver as execution.
Codex and Claude check local version and login on status checks. Runs probe
version without a login check. Qwen readiness attests to version and local
configuration, and inference checks the model and version reported at startup.

The Apple Foundation Models adapter and Swift helper live in Diary. Apple and
image commands share the connector's [process supervisor](../../src-tauri/crates/agent-connectors/src/process.rs)
with their own limits. Diary's workspace lock coordinates startup cleanup for
CLI and Apple scratch directories. Each call owns its own private run directory.

The following milestone-specific paragraphs record earlier delivery states:

P1-M16 status: the loader, `generate-candidate`/`chat` assets for Codex and Apple, the port types, packet bounds, the generation validator and the per-action capability model exist as libraries only (no adapter, route or UI). Claude assets and adapter followed in P1-M18; Qwen assets, adapter and live proof remain pending.

P1-M20 status: all four agents run through one lifecycle engine (`agent/engine.rs`: gate, lookup, assets, packet, executable and home resolution, run directory, phase events, preflight, supervised spawn, stop/escape/exit mapping, validation, `Run` finish, active counter and run log). A `Protocol` supplies only env, version/availability and login probes, argv and stream parsing; one `Agents` registry is the `AgentRunner` the rest of the code holds, and per-kind facts live in one `KindSpec` table. `check` returns a status plus a closed `Reason` (profile, version, gate, asset and Apple groups reach the API; run reasons are log-only). The Apple adapter calls the system model through the embedded `apple-fm` Swift helper under the shared `Host`: `build.rs` compiles it with `swiftc` (a missing toolchain or SDK builds without it and the profile reports `helper_missing`), it is extracted to `<runtime_root>/native/` (a directory owned by the server user and tightened to 0700, otherwise `helper_untrusted`) and re-hashed before every launch (`helper_untrusted` on mismatch; a deleted file is extracted again), `check` runs its `availability` command (no session, no inference) and availability is rechecked before every run. A run uses a fresh `LanguageModelSession` on `SystemLanguageModel.default` only, with instructions and prompt on stdin, no tools, no model or effort override, guided output matching schema 1 for generation, and a plain-text stream for chat (a revised snapshot is sent as one `Replace` event instead of a delta); `locale` is checked with `supportsLocale` before inference. Native errors come back as closed codes (context, unsupported language, guardrail, rate limit, decoding failure, assets unavailable or lost, concurrent request, unrecognized) and map to the existing error allowlist. Evidence limits: proven on macOS 26.7.1 with SDK 27.2 on this Mac only; the OS 27 `LanguageModelError` family is mapped from the SDK interface but not exercised, and disabled and ineligible availability, guardrail and rate-limit cases are covered by a stand-in helper, not by recordings; no run-starting route, command or UI exists and `agents_available` stays `false`.

P1-M21 status: AI Chat is the first run-starting surface. `diary-application::run::execute` pumps adapter events into a bounded snapshot; `Coordinator::admit` is the single busy gate after the idempotent lookup for agent job kinds (P1-M37 replaced `admit_agent`); `chat::Chat` holds the transcript for the lease and appends a turn only on success. The UI sends the active editor snapshot (with its unsaved flag and a visible context chip) each message; Generate is not enabled (P1-M22).

P1-M18 status: `agent::host` now holds the process plumbing shared by both adapters (run directory, allowlisted environment, stop flags, busy counter, probes, `GENERATION_SCHEMA`, `classify`). `agent::claude` adapts the Claude Code `2.1.x` family (`--version` and `auth status` checks with no model turn; fixed `-p --output-format stream-json` argv with tools, MCP, slash commands, settings sources and session persistence disabled; prompt on stdin; the `result` event is required and a generation must also carry `structured_output`; chat streams text deltas). The login is keyed to an unset `CLAUDE_CONFIG_DIR`, so the variable is omitted when `profile_home` is `$HOME/.claude`; the child also receives `USER` (the keychain lookup needs it) and `DISABLE_AUTOUPDATER=1`, and runs in its private run directory. Claude profiles report real status and capability through the existing routes; nothing starts a run. Evidence limits: fixtures and the live run cover claude 2.1.319 on the owner's account only; usage-limit and context patterns are synthetic; `auth status` writes a `backups` directory in the config directory; isolation flags are hygiene, not confinement.

P1-M19 status: `agent::qwen` adapts the Qwen Code `0.26.x` family. `check` runs `--version` only: Qwen Code has no auth probe (`qwen auth` is removed), so `ready` means installed, supported and `profile_home` present, not that the model endpoint is reachable; endpoint and credential failures surface at run time as `unavailable`. Runs use a fixed argv (`--safe-mode`, stream-json, `--max-tool-calls 0`, run budgets, recording off, `--json-schema` for generation, `--include-partial-messages` for chat) with the prompt on stdin and the private run directory as cwd; `--bare` drops the endpoint and `--approval-mode plan` aborts runs, so neither is used. The child gets the allowlist plus `QWEN_HOME=<profile_home>` and `QWEN_TELEMETRY_ENABLED=0`. The CLI silently falls back to the profile's configured model for an unknown `--model`, so a run is accepted only if `system.init` reports the asset model and a `0.26.x` version. The generation asset tells the model to deliver its object by calling the CLI's `structured_output` tool (the CLI rejects plain-text answers). The asset pins the model only; reasoning effort is a settings key the app never writes. Evidence limits: fixtures and the live run cover qwen 0.26.4 against one local endpoint; endpoint-down, rate-limit and context patterns are synthetic; runs write usage records into the profile home.

P1-M17 status: `diary-infrastructure::agent::process` supervises one-shot CLI runs (fixed argv, no shell, new process group, allowlisted environment, private `0700` run directory under `runtime_root/agent-runs`, concurrent bounded draining, 120 s/600 s deadlines, TERM then KILL after 2 s, `waitid(WNOWAIT)` so the group is signalled before the leader is reaped, escaped-descendant detection by process-table ancestry with identity-checked kills). `agent::codex` adapts `codex-cli 0.167.0` only (`--version` and `login status` checks, fixed `exec` argv, schema file, stdin prompt, NDJSON events, validator-approved output). `GET /profiles` and `POST /profiles/{alias}/check` expose read-only status; no route, command or UI starts a run and `agents_available` stays `false`. Evidence limits: live proof is one installed version and the owner's account; usage-limit and context-window patterns are synthetic; escape detection is best effort (a process that detaches between scans is missed); the server's own SIGKILL leaves cleanup unclaimed. See the [P1-M17 evidence record](../archive/milestones/p1-m17/milestone-17-cli-supervision-codex-adapter-overview.md#evidence-record).

P1-M22 implementation status: `generation::capture` reads eligible import observations afresh and freezes date/profile/locale/count/body-only packet fields and absent/saved baseline. `generation::execute` holds one job across sequential styles, preserves ready results on later failure/cancellation and suppresses late output. The session store caps retained generations at five jobs/8 MiB, reserves output space before inference and requires explicit terminal discard. Generation routes, typed bridge commands and a minimal Generate GUI exist. The client resolves dirty selected sources with Save/Exclude/Cancel and flushes Authentic before admission; candidate cards remain read-only and never insert output into an editor. Workflow evidence and its limits are recorded separately. See the [M22 record](../archive/milestones/p1-m22/milestone-22-candidate-generation-overview.md#evidence-record).

P1-M24 implementation status: paragraph review is delivered. `diary-domain::candidate_review` tokenizes with `pulldown-cmark` (tables on, nothing else), verifies that units tile the text byte-exactly (`unsupported` otherwise) and aligns by LCS under the 4,000-unit/4 M-comparison caps; a blockquote is one unit and link reference definitions ride with the preceding unit. `diary-application::candidate_review::CandidateReviews` holds transient session-owned reviews; an accept is one `review_accept` operation saved through `AuthenticStore::save_candidate_review`, whose ledger result `seq:sha hunk,before,after` commits in the same transaction as the save and doubles as the receipt. A decision looks up its operation ID before the review, so a lost reply or a restart returns the receipt (`view: null` once the review is gone). Per-review `busy`/`uncertain` flags serialize decisions and end-review; the date's ledger reservation and the store write lock serialize against autosave. Invalidation is lazy on the server (the next decision answers `review_invalidated`) and eager on the client, which re-reads the revision on `authentic_changed`; no `review_invalidated` stream event exists because a review is not a job. The server returns the saved body plus pending hunks located by UTF-16 offsets, and the editor draws them in a unified-merge style (red struck removals, green additions, gutter bar, Accept/Reject buttons) while the buffer is read-only. Evidence limits: no packaged native keyboard, reduced-motion or responsiveness proof (P1-M64); closing the window with an accept in flight relies on the lease-end path; a trailing separator difference on the last paragraph shows as a replacement.

## Context, output and limits

Generation requires at least one selected eligible snippet; otherwise Generate is disabled with a visible explanation. The server independently rejects an empty selection before inference. Capture selected observations after checking their bytes remain current; dirty source buffers must first be saved or explicitly excluded. Timestamp conflicts/unknown dates are ineligible. Order resolved instants/path keys deterministically. Each packet item contains an opaque `snippet-1` label, its resolved UTC instant, captured-zone civil date/offset and body text; omit filesystem paths, raw front matter, location and audio. These validated date fields supply the adjacent-day labels that the prompt needs. Bind generation to the selected DiaryDate, captured import context and saved baseline revision/digest. Warn when the packet contains adjacent dates so instructions use their labels rather than inventing a timeline. Dirty Authentic content must be flushed before binding the generation baseline.

Writing language is a [persistent user setting](user-settings.md), initially the Mac's preferred language, selected in Settings and reused across client sessions. The bridge includes its validated BCP-47 locale in each new chat/generation request; the server validates it and substitutes `{{locale}}` from that immutable run snapshot. A later preference change affects new runs, never an in-flight prompt. Do not infer writing language from timezone or source text.

Changing the selected date does not cancel generation. The background job keeps its captured date, import observations, locale, profile and Authentic baseline; changing checkboxes, re-importing or editing another date never retargets it. Progress and completion identify the original date, and completion does not switch the active editor or insert text automatically. Keep candidates available for that date during the session. The shared agent lane runs one job at a time across all dates, and other AI jobs [wait in it](ai-job-experience.md#immediate-response-and-continued-work). Close, lease expiry and server shutdown retain their cancellation rules. **Create Empty** is independent manual creation and remains available without source selection or an agent, subject to the normal absence/save guards.

The [background AI experience](ai-job-experience.md) defines immediate submission feedback, truthful stages/elapsed time, provisional previews, completed-candidate counts, in-app completion attention and accessible cancellation. Generation does not pause manual editing. If that date's saved Authentic changes, candidates remain readable but require regeneration before review; the owner selected this instead of reviewing against a new baseline. A job store independent of editor mounts preserves off-date progress without unbounded React updates.

One selected profile generates candidates sequentially, default 3, adjustable integer 1–5. Use deterministic style hints in order: standard, concise, reflective, chronological, thematic, preserving facts/uncertainty for every style. Style identifiers are data; their instruction wording lives in prompt assets. One model call per candidate; no hidden extra summarization or automatic retry/fallback. A failed candidate does not remove completed candidates; proceed with the remaining admitted count unless cancelled. One agent job runs at a time per client, including native sessions. Other requests wait in the [agent lane](ai-job-experience.md#immediate-response-and-continued-work), which refuses new work when full. A conversation still accepts only one unfinished turn at a time.

Generation JSON schema 1 is a closed object with `draft_markdown` (string), `claim_support` (array of `{claim:string, snippet_ids:string[]}`), and `warnings` (string array). Require known nonempty snippet IDs for every support entry, at most 2,000 support entries with 2 KiB claims/at most the selected snippet count per ID list, and at most 100 warnings of 2 KiB each. Bound the complete encoded result to 8 MiB in addition to the 1 MiB UTF-8 draft limit. Require no front matter in the draft, a valid final result, successful process exit for CLI runs or successful native completion, and no terminal adapter error. Reject malformed/extra-schema/oversized outputs without extracting a fenced free-text fallback. Support annotations are an audit aid, not factual proof. A candidate is reviewable only after final validation; partial streaming text is labeled provisional.

Chat snapshots the active editor body including its current unsaved edits, labels resource type/date and unsaved state, and resends the transient transcript on each run. No active document means no document context. Do not include front matter, unrelated tabs or selected snippets unless they are the active context. Profile remains fixed for that chat session. App transcripts are memory-only and erased on explicit close/lease expiry/server exit; CLI/provider records are separate.

Engineering bounds: 256 KiB complete encoded input packet, 64 KiB per user message, 100 transcript messages/128 KiB transcript, 1 MiB final draft, 10 MiB total stdout+stderr, 1 MiB per protocol record, 120-second inactivity and 10-minute wall deadline per run. Exceeding a bound fails visibly with `context`/`invalid_output`/`timeout`; never silently truncate diary/chat input or delete old turns. Offer a new chat or reduced selection. Usage is reported only when the adapter supplies it; these limits do not promise a universal money/token budget.

## Trust and process lifecycle

The following environment, pipe and process-group rules apply to CLI processes and any approved native helper. For an in-process native session, propagate cancellation to its task and wait for a terminal outcome before admitting another run; enforce the same inactivity/wall deadlines and cancellation epoch. Lease expiry, close and server shutdown cancel native work too. Reject late results after committed cancellation and release the transient session. A helper must also satisfy the process supervision rules below. Native cancellation and cleanup require actual evidence before enabling the profile.

The owner trusts the installed CLI's normal access, account and configuration, including its tools/hooks/MCP. No confinement or retention guarantee is implied by empty cwd, data delimiters or filtering. Use an owner-private fresh working directory outside sources/workspace/config, minimize app-provided context and never inherit the server's complete environment. Allow system essentials (`HOME`, controlled `PATH`, locale, required OS temp/runtime values), the selected CLI home variable and validated profile-specific nonsecret settings only. Notion/API credentials are never environment variables passed to agents. The literal credential remains readable by a trusted same-user CLI through its normal filesystem access; this policy cannot prevent that.

Use the absolute executable resolved from the optional override or type-specific `PATH` default, fixed argv arrays and a new process group, no shell. Concurrently drain stdout/stderr, validate streaming records and bound retained diagnostics; logs contain only job IDs, counts/status/durations. Do not log prompts/responses/paths/raw stderr. Best-effort app-created temp cleanup is separate from CLI/provider retention; normal CLI configuration is not claimed suppressed. App files contain no persistent transcript.

Cancel, timeout, lease expiry or server shutdown marks the run stopping, closes stdin, sends TERM to the process group, waits 2 seconds then KILL, reaps and drains pipes for at most 1 additional second. Ignore late deltas/results after the cancellation epoch; success must not race a committed cancel. Do not schedule another run until supervision reaches a terminal state. Descendants escaping the group require verified native supervision or a profile-specific unsupported outcome; killing only the direct child is insufficient. On unclean server death mark old durable job handles interrupted; do not signal a recycled PID during recovery. No promise of cleanup after SIGKILL without native evidence.

## Required evidence

Vitest must exercise shared Draft/Entry state, independent focus/checks, IME-aware flush, old acknowledgements, close failures and stale events. Domain fixtures must exercise alignment insert/delete/repeated paragraphs, structures, exact byte reconstruction, serial accepts/rejects, restart and external invalidation. Fake CLIs must cover split records, malformed final output, auth errors, flooding stderr, escaped descendants, hangs and cancellation. Real CLI compatibility/schema/auth behavior and synthetic macOS process-tree cleanup remain required before enabling each CLI profile. Trusted access removes a confinement prerequisite; it does not establish successful execution or vendor policy permission.

Native adapter fixtures must cover every unavailable reason, availability loss mid-run, bounded fresh-session chat/generation, guided-schema rejection, context/language/refusal errors, cancellation/deadlines and late-result suppression. A synthetic live run on the owner's Mac with the actual packaged server/native bridge must establish availability, schema mapping and cancellation before enabling Apple Foundation Models. Asset checks must cover front matter, missing/malformed files, single-pass substitution (including diary text containing placeholders), release packaging and prompt/output-schema compatibility for every enabled action. Supplied templates alone satisfy none of these runtime checks.

Review rules version 2 anchors a matching final baseline paragraph when only the
candidate's separator differs before appended paragraphs. Each accepted append
retains the required boundary, including when earlier appended paragraphs are
rejected. Initial presentation refuses changed or composing Authentic buffers.
Watcher reads recheck after newer decisions; obsolete transient decision replies
end the review and reload saved state instead of retaining stale buttons.

## Illustrated creation agent

The `illustrated` prompt action has provider-specific bundled assets and a structured packet containing exactly one saved Authentic body, date, selected engine trigger/directives and photo cap. The response lists theme labels plus grouped theme indices, rewritten text, alt text and scene prompts. Strict validation requires complete nonduplicate theme coverage, bounded counts/text/prompts and no agent-authored image links or HTML. The application prefixes the configured trigger, assembles paths/header and renders sequentially. The parent job reports only text/photo steps and uses the same cancellation token for agent and image children. Source text and resulting prompts are never progress payloads. See the [creation contract](../archive/milestones/p1-m34/milestone-34-illustrated-diary-architecture.md).

Before starting any render, creation validates the complete assembled Markdown, including photo slots and final prompt metadata. A malformed block that consumes a photo slot or a body exceeding its limit fails without calling the image engine. Closing the session signals cancellation before waiting for acknowledgement; lease expiry retains active date reservations until workers finish, including a publication already past its commit boundary. Explicit cancellation advances the job sequence and publishes a change so subscribers can fetch the stopping state.
