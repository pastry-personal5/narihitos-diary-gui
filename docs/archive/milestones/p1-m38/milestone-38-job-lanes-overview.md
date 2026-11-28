# P1-M38: Job lanes and Illustrated photo candidates overview

Status: Done

Replace "one AI run, refuse everything else" with separate job queues (lanes), and use them first for Illustrated photo candidates: render several images per photo slot in the background, keep them on disk, and let the user pick one per slot later. Builds on the [P1-M37 job registry](../../../phase-1/milestone-37-job-registry-overview.md).

## Entry conditions

P1-M37 and [P1-M39](../../../phase-1/milestone-39-job-additions-overview.md) are Done: every job has a kind and origin, progress/cancel dispatch by kind, and the job contract carries `kind`/`origin` to the client. Order: M37, M39, M38, all before P1-M32 closes (owner, 2026-11-16).

## Owner decisions (2026-11-16)

- **O1 - Lanes:** multiple, separate queues for all job kinds; Illustrated is the first and main user. A job waits its turn in its lane instead of being refused. This supersedes "does not silently enqueue" in [background AI job experience](../../../architecture/ai-job-experience.md#immediate-response-and-continued-work) and the [M34 rule](../p1-m34/milestone-34-illustrated-diary-architecture.md) that one creation holds one admission through its renders.
- **O2 - Approach:** lanes live in the shared coordinator (approach 1 in the [work plan](milestone-38-job-lanes-architecture.md#approaches)).
- **O3 - Candidates per photo slot:** the diary text is written once; each photo slot gets several rendered candidates; the user picks one image per slot later.
- **O4 - Re-roll:** the user can queue more renders for one slot with the same stored prompt; earlier candidates stay.
- **O5 - Restart:** renders still waiting in a lane are dropped when the app or server stops. Finished candidates are on disk and survive; the slot shows how many rendered and can be re-rolled.

## What the user sees (target)

```text
Illustrated · 2026-11-16 · candidates (Entry text written 14:02)
Slot 01  [img a] [img b ✓] [img c]            Re-roll
Slot 02  [img a] [img b] [rendering…] [queued] Re-roll
Slot 03  [img a ✓] [queued] [queued]           Re-roll
                                   Discard   Publish (needs a pick in every slot)

AI Activities (existing rows; lane grouping and positions are M40)
● Generation · 2026-11-15 · candidate 2 of 3 · 00:42   Cancel
◦ AI Chat · queued                                      Cancel
```

Layout is illustrative; the picker sits in the existing Illustrated tab. Render jobs do not appear in AI Activities; the picker is their record.

## Scope

In scope:

- Coordinator lanes: `agent` (chat, paragraph review, generation, Illustrated text) and `image` (Illustrated renders); exports per Q6. One running job per lane, first-in-first-out, the existing `queued` state now meaning "waiting in its lane", cancel while queued. A lease end (session close or expiry) drops queued jobs, as it already drops all transient jobs. The coordinator alone promotes a queued job to `running`. Imports stay outside lanes, unchanged.
- AI lane: Generate, Send and Review queue instead of the agent-slot `Busy`; the "An AI run is active…" refusal becomes a queued status. Other `Busy` uses (closing session, same-date Illustrated guard, review decision in flight, generation settle/discard) stay.
- Job DTO gains `lane`. `queue_position` moves to [P1-M40](../../../phase-1/milestone-40-job-gui-overview.md), which shows it.
- Illustrated split: creation = one text job (agent lane) that writes the text and slot prompts into a durable candidate set, then K render jobs per slot (image lane). Re-roll, pick, publish and discard routes and bridge commands.
- Durable candidate store under `.diary/`.
- Settings reload busy rule per Q9.
- Client: queued wording where the busy refusal was; per-slot picker in the Illustrated tab; guards narrowed to their lane.
- Contract docs updated: `ai-job-experience.md`, `api-and-processes.md`, `image-engines.md`, `product-behavior.md`, `user-guide.md`, `ux-terms.md`.

Out of scope: persisting queued jobs across restart (O5), prompt editing, whole-version alternatives, user-controlled priority or reordering (the fixed agent-lane priority in Q3 is in scope), more than one running job per lane, queue positions in the UI and render progress in the job DTO (M40), new dependencies.

## Open items

Recommended defaults are the agent's proposals, not owner decisions.

- **Q1 - Candidates per slot (K) (decided, owner 2026-11-16: 3, re-roll adds 3 more):** default 3, from new config `illustrated.candidates` (1–12); re-roll adds K more.
- **Q2 - Publish rule (decided, owner 2026-11-16: default):** default: Publish needs one pick in every slot; still-queued renders of the set are cancelled and unpicked candidates deleted after a successful publish.
- **Q3 - Lane membership, sizes and depth:** default membership: chat, paragraph review, generation and Illustrated text share one agent lane (one AI CLI run at a time, as today); renders use the image lane. One running job per lane; queue depth caps agent 8, image 64; per-slot cap 24 candidates. Queued jobs count toward their lane cap, not the 24 optional-job cap (`MAX_BUSINESS_JOBS − RESERVED_SAVE_SLOTS`). When a creation's renders do not fit the image lane, the set keeps its text and the short slots show "Image queue is full · Re-roll".
  - **Decided (owner 2026-11-16): best-effort, and avoid making the user wait.** Membership and one running job per lane as above. Depth caps stay as safety bounds, not user-facing waits. (a) Renders that do not fit the image lane are not dropped: the set records how many renders each slot still owes, and the server admits them automatically as the image lane drains, so there is no "Image queue is full" state. Renders are admitted round-robin across slots (slot 1 candidate 1, slot 2 candidate 1, …), so every slot gets a first candidate early; a re-roll appends its renders to the lane. (b) In the agent lane, an interactive chat turn or paragraph review goes ahead of queued generation and Illustrated text jobs (first-in-first-out within each class); a running job is never interrupted. The agent-lane cap of 8 still refuses with `Limit` beyond it.
- **Q4 - Second creation for the same date (decided, owner 2026-11-16: default):** default: refused while a candidate set is open ("Publish or discard the waiting candidates first"); Discard cancels its queued renders and deletes the set.
- **Q5 - Authentic changes after the text job (decided, owner 2026-11-16: default):** default: the set shows "Entry changed since this text was written"; Publish stays allowed (renders are expensive). Alternative: require a new creation, like Draft generation.
- **Q6 - Export lane (decided, owner 2026-11-16: default, no export lane; narrows O1):** queuing exports does not fit the current export flow:
  1. `start` returns the preview and its bearer token only in its own HTTP response (`Preview.token`), and the token expires after 60 seconds. A start deferred until promotion has nowhere to deliver it.
  2. A paused export keeps its ledger reservation on `export:<destination>` (`export/store.rs`). Releasing the lane at pause would make the next export to that destination fail with `ExportError::Busy`.
  3. `confirm` is a step of the same operation, not an admission, so there is nothing to put at the front of a lane. The coordinator has no paused state either: `exports::sync` maps `needs_confirmation` to `running`.
  4. The client runs one export flow at a time (`ExportController`: "An export is in progress.").

  Default: no export queue in M38. A second export is refused as today, and M40 groups export rows by kind. Alternative: queue exports. That needs asynchronous preview delivery, an Export dialog that tracks several flows and a pause that releases the lane. It would be a milestone of its own.

- **Q7 - Dialog name (decided, owner 2026-11-16):** renamed "Activities" in [P1-M40](../../../phase-1/milestone-40-job-gui-overview.md), which also owns the lane sections.
- **Q8 - Live evidence (decided, owner 2026-11-16: automate; a real run is not an exit gate):** an unattended live script covers K=2, two slots, one re-roll and publish against a real engine; the fake engine covers everything else. Running it is optional evidence, not a completion requirement.
- **Q9 - Settings reload while jobs wait (decided, owner 2026-11-16: default):** today reload is refused while any session job is not terminal, so a queue of renders would block it for the whole queue. Default: queued laned jobs no longer block reload; every other non-terminal job and unfinished exports still do. Queued jobs re-check their profile or engine at promotion and fail with `profile_unavailable` or `engine_unavailable`. Render jobs use their stored final prompt, so prompt-setting changes never alter queued work. Alternative: keep the rule; the user cancels or waits for queued renders before saving settings.

## Completion checklist

### Plan review

- [x] R01 - Owner decided (2026-11-16): Q1 K=3 (re-roll adds 3); Q2, Q4, Q5, Q6 and Q9 defaults; Q3 best-effort with automatic render top-up, round-robin slot order and interactive agent priority; Q8 automated live script, real run not an exit gate (Q7 decided earlier). Recorded in the changelog and decisions.
- [x] R02 - Plan review against code (2026-11-16): export lane gaps raised as Q6 (in-response preview token, paused exports keep their reservation, no paused job state, one client export flow); reload busy rule raised as Q9, including the `list(.., 200)` page that can miss active jobs; promotion made coordinator-only (routes call `transition(Running)` right after `admit` today); queued jobs taken out of the 24 optional-job count explicitly; lease end and session close cover every queued job, starter and never-started Illustrated reservation; generation reservation and pre-admission `active_agent` checks added to B01; `Busy` narrowed to the agent slot; render jobs kept out of the per-date `illustrated_jobs` reservation; publish reuses `Store::publish` staging; `queue_position` and render progress moved to M40; image lane overflow handled (Q1, Q3); D01 rescoped to what the client lacks; busy-copy sites listed in D03.

### Stage A - coordinator lanes

- [x] A01 - `Lane` and `JobKind::lane()`. `admit` still returns a `Queued` job and adds it to its lane; `Coordinator::start_next(lane)` is the only way to `Running` for laned kinds (`transition(.., Running)` on a laned job is `InvalidTransition`): it starts the lane head when the lane has no running job and returns it. The non-terminal count for the 24-job cap excludes queued laned jobs; lane depth (Q3) is `Error::Limit`. `agent_job`, `active_agent` and the agent `Busy` check go; `begin_close` returns every non-terminal laned job (imports and durable exports keep today's close behavior). A `has_active()` query replaces the reload's paged `list`. The lane head is the first interactive job (chat, paragraph review) if any, else the oldest (Q3b). A running job leaves its lane only on its terminal transition (the worker's acknowledgement), never on the cancel request, because the shared host still serializes runs. Fake-clock unit tests: FIFO order, interactive jobs ahead of queued generation/Illustrated text but never ahead of the running job, cancel while queued (never starts, frees its place at once), a cancel request on the running job does not start the next until its terminal transition, close cancels queued jobs of every lane, request-ID retry returns the same queued job, depth caps, cap excludes queued, `transition` to `Running` refused for laned kinds.
- [x] A02 - Job DTO carries `lane` for laned jobs (omitted otherwise); bridge `WireJob`/`Job` and the client job check validate it with a closed lane list; kind `illustrated_render` added to the server, bridge and client kind lists, and the M39 drift test (A03) covers lanes too.
- [x] A03 - In `diary-api`, admission routes register a starter and call `jobs::advance(lane)`; every worker completion acknowledges through `jobs::finish`, which releases its lane and calls `advance` after feature-specific result accounting. Queued cancellation removes its starter and advances an idle lane in the same jobs module. `advance` runs the starter of the job `start_next` returns, exactly once (unit test per path: admission into a free lane, success, failure, cancel, cancel-while-queued). `ServerState::lease_ended` drops all starters and the `illustrated_jobs` entries of jobs that never started (test: a queued Illustrated text job does not keep its date reserved after lease end).

### Stage B - AI lane and reload

- [x] B01 - Chat, paragraph review and generation queue instead of `Busy`: the pre-admission `active_agent` checks in `GenerationStore::admit` (`generation.rs`) and generation `preflight` (`generation/workflow.rs`) go. Every generation reserves its own upper bound (frozen input ×2 plus one `MAX_TEXT_BYTES` per requested candidate and one for the draft) instead of the whole remaining store, so a second generation can queue behind a running one without `DiscardRequired` (test; the bound is checked against `candidate_bytes`). At promotion a generation, Illustrated text job or paragraph review whose captured Authentic revision or paragraph changed, or whose date gained an active Draft review, fails with `input_changed` or `review_active` and makes no agent call (fake-adapter test asserts zero calls). New failure codes (`input_changed`, `review_active`, `engine_busy`) are added to every closed code list: `ErrorTag`, bridge `progress.rs`, client `ai-activities/progress.ts` and the message tables (grep evidence). Busy tests rewritten as queue tests: `chat/workflow.rs` second-agent-job test, plus the others found by `grep -rn "Error::Busy" src-tauri/crates` (listed in the record).
- [x] B02 - Settings reload follows Q9 through `has_active()`; test: a session with queued render jobs and no running job reloads (or, under the alternative, is refused).
- [x] B03 - Exports follow Q6. Default: no change to export admission or the refusal; `smoke/export.py` passes unchanged.

### Stage C - Illustrated candidates (server)

- [x] C01 - Candidate store: manifest + PNGs under `.diary/illustrated-candidates/`, private permissions, symlink refusal, atomic manifest replace, startup removal of orphans/partials and of sets marked `published`, size caps. Crash tests per write step.
- [x] C02 - Text job writes the set (text, slot prompts, Authentic revision, engine id and captured prompt settings) and admits K render jobs per slot in one call; the agent lane frees before rendering starts (test: a chat turn starts while renders run). Overflow per Q3 tested: renders beyond the image-lane cap are owed in the manifest and admitted automatically as the lane drains; admission order is round-robin across slots.
- [x] C03 - Render job copies one candidate out of `Rendered` (random recorded seed) into its slot; failures and cancels leave other candidates intact. Render jobs do not enter the per-date `illustrated_jobs` reservation, so deleting the published entry is not blocked by queued renders (test). Their per-set map has its own cancel path in `close_session`, the generic cancel dispatch in `jobs.rs` and `lease_ended` (test per path).
- [x] C04 - Routes and bridge commands: get set, candidate photo, re-roll slot, pick, publish (picked candidate paths passed to the existing `Store::publish`), discard. Q2, Q4, Q5 behavior tested; publish failure preserves the previous published pair.
- [x] C05 - Restart and lease end drop queued renders and keep finished candidates (server restart test; lease-end test).

### Stage D - client

- [x] D01 - The client already parses and stores `queued` jobs (`runtime.ts`, `store.ts`, `progress-messages.ts`). Add only what is missing: a queued Generate, Send or Review shows "Queued" with Cancel where the busy refusal was, and the status line counts it as waiting, not running (tests). Completion/terminal messages unchanged. Lane grouping and positions are M40.
- [x] D02 - Illustrated tab picker: per-slot thumbnails, pick, Re-roll, Publish, Discard, rendering/queued placeholders, keyboard-operable with accessible names.
- [x] D03 - Guards narrowed: Illustrated creation no longer blocked by unrelated jobs (`otherBusy` in `illustrated/controller.ts`); the busy refusal copy is replaced at `AIChat.tsx` (`otherRun`) and `generation/controller.ts` (`busy`, the AI Chat and per-date variants). `app-actions.ts` "An export is in progress." stays under the Q6 default. Grep evidence lists each site.

### Stage E - proof and docs

- [x] E01 - `python3 scripts/smoke/illustrated.py` extended with fake-engine candidates, re-roll, publish, discard and restart; `agent.py`, `review.py`, `export.py`, `illustrated-notion.py` pass.
- [x] E02 - Q8: an unattended live script (K=2, two slots, one re-roll, publish) exists and is documented; a real run is optional evidence, not an exit gate.
- [x] E03 - `scripts/gate.sh` passes all seven commands, and `cargo clippy` and `cargo test` pass with `--features scaffold-smoke`.
- [x] E04 - Contract docs listed in Scope updated; phase plan, roadmap, changelog and decisions updated.

## Completion record (2026-11-16)

All checklist items are complete. The [evidence record](milestone-38-job-lanes-evidence.md) records the seven-lane gate, scaffold-smoke lint/tests, five synthetic server smokes and the implementation departures. The real-engine lane is scripted but was not run, as permitted by Q8. M32 release acceptance and new packaged native GUI evidence remain separate.
