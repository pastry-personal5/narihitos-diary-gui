# P1-M38: Job lanes and Illustrated photo candidates work plan

Status: Archived

Approach, interfaces and sequencing for the [P1-M38 overview](milestone-38-job-lanes-overview.md). Values marked "(Qn)" follow the owner decisions recorded in the overview (R01, 2026-11-16). Q3 changed two plan points: renders that do not fit the image lane are owed in the manifest and topped up automatically in round-robin slot order (no "Image queue is full" state), and the agent lane starts interactive jobs (chat, paragraph review) before queued generation and Illustrated text jobs.

## Approaches

| Option                                        | Trade-off                                                                                                                                                                                     |
| --------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **1. Lanes in the coordinator (owner chose)** | Order, position and cancel-while-queued are pure coordinator state, testable with a fake clock; the UI's job store only gains a lane. Needs the M37 kind registry.                            |
| 2. A queue inside each feature                | Smaller first diff, but brings back per-feature side tables; every future kind repeats queue logic and the job list needs special cases again.                                                |
| 3. A semaphore per lane in `diary-api`        | Little code, but queue order and position live outside the coordinator, so "3rd in line" cannot be shown reliably, cancelling a waiter is awkward and ordering is not deterministic in tests. |

## Today (code, 2026-11-16)

- `Coordinator::admit` creates every job `Queued`; routes then call `transition(.., Running)` themselves (`illustrated.rs` create, chat and generation workflows; `exports::sync` goes `Queued → Running → target`). `Queued` is therefore already in the contract and the client, but only for a moment.
- The single AI run is `Session::agent_job` plus `JobKind::uses_agent_slot`. `active_agent` is also checked before admission by `GenerationStore::admit` and generation `preflight`, and `begin_close` returns only that one job.
- The 24-job cap is `MAX_BUSINESS_JOBS − RESERVED_SAVE_SLOTS` non-terminal jobs. Each admission retains its `reserved_bytes` plus about 2 KiB of metadata against `MAX_TRANSIENT_BYTES`.
- `expire` drops the session without transitions; `ServerState::lease_ended` then cancels side tables and keeps non-terminal `illustrated_jobs` entries until their worker acknowledges.
- `Registry::render` allows one render process at a time (`RENDERING` flag) and returns `EngineError::Busy` while the registry is checked or replaced.
- Settings reload is refused while any job in the first `list(.., 200)` page is not terminal.

## Coordinator lanes (`diary-application/src/lib.rs`)

```rust
pub enum Lane { Agent, Image }           // Export only if Q6 alternative
impl JobKind { pub fn lane(self) -> Option<Lane> } // exports, Import, Harness => None (Q6 default)
// Session: agent_job removed; lanes: BTreeMap<Lane, LaneState { running: Option<String>, queue: VecDeque<String> }>
impl Coordinator {
    pub fn start_next(&mut self, id: &str, now: u64, lane: Lane) -> Result<Option<Job>, Error>;
    pub fn has_active(&mut self, id: &str, now: u64) -> Result<bool, Error>; // non-terminal, except queued laned jobs (Q9)
}
```

- `admit` keeps its request-ID lookup first, so a retried request returns the same queued job. It then appends a laned job to its lane's queue in `Queued` state; lane depth over its cap (Q3) is `Error::Limit`. The non-terminal count for the 24-job cap skips queued laned jobs. The agent `Busy` check and `active_agent` go; `Busy` stays for a closing session.
- `start_next` moves the lane head to `Running` when the lane has no running job and returns it. It is the only path to `Running` for laned kinds; `transition(.., Running)` on one is `InvalidTransition`. Kinds without a lane keep today's `transition`.
- A queued terminal transition removes the waiter immediately. A running job retains its lane until worker acknowledgement through `release`, paired with terminal publication in `jobs::finish`. A cancelled queued job never starts.
- `queue_position` is not in M38 (M40). The lane state already holds the order it will need.
- `begin_close` marks the session closing and returns every non-terminal laned job; `close_session` cancels each through its kind (chat, generation, Illustrated text, render) and waits as today. Imports and durable exports keep today's close behavior, so they do not stall close. Nothing starts in a closing session (`start_next` returns `None`).
- Queued jobs reserve their bytes against `MAX_TRANSIENT_BYTES` at admission as today.

**Starting jobs (`diary-api`).** Each laned admission registers a start closure in `ServerState::starters: Mutex<BTreeMap<job_id, Box<dyn FnOnce() + Send>>>` and then calls `jobs::advance(lane)`. Every worker completion acknowledges through `jobs::finish(…)`, which releases the lane and calls `advance` after feature-specific result accounting. Queued cancellation removes its starter and advances an idle lane in the same jobs module. `advance` asks `start_next` for the job to start and runs its closure, which spawns the same blocking worker the route spawns today. These are the only places starters run. Workers capture their inputs at admission (source, context and baseline for generation, the chat turn, the render slot), so a start never re-reads UI state. `lease_ended` and session close drop every starter, so a queued job of an ended lease never starts. Lock order: coordinator, then `starters`; closures run after both are released.

## AI lane

- Chat turns, paragraph review and generation call `admit`; a queued result returns `202` with the job, as admission does today. Their workers move into starter closures unchanged.
- Remove the pre-admission `active_agent` checks in `GenerationStore::admit` and generation `preflight`. Other `Busy` uses stay: closing session, same-date Illustrated guard, review decision in flight, generation `settle`/`discard`.
- **Generation reservation.** Today admission reserves the whole remaining generation store (`MAX_STORE_BYTES − used`), so a second generation behind a running one would always fail `DiscardRequired`. Every generation, running or queued, reserves its own upper bound instead: frozen input ×2 plus one `MAX_TEXT_BYTES` per requested candidate (1–5) and one for the draft, checked against `candidate_bytes`. No reservation grows after admission, so no new coordinator API is needed; when the bound does not fit, admission returns `DiscardRequired` as today. `MAX_JOBS` still bounds retained generations.
- The client's "An AI run is active…" copy (`AIChat.tsx`, `generation/controller.ts`) becomes "Queued" with Cancel.
- **Stale-input check at start.** Inputs stay captured at admission (the GUI's flush-before-admission and no-wait Authentic capture depend on it). When a queued generation, Illustrated text job or paragraph review starts, compare its captured Authentic revision (or paragraph snapshot) with the current one, and for generation re-run the active Draft review check. On a change it fails with `input_changed` (or `review_active`) without calling the agent; the client shows "Entry changed while queued — start again". Chat turns have no baseline and skip the check.
- Profile and engine availability are re-checked at start (Q9): `profile_unavailable` / `engine_unavailable`.
- A chat conversation still allows one unsettled turn; sending another turn in the same chat while one is queued keeps the existing per-chat rule.
- `ai-job-experience.md` state table gains a `Queued` meaning "waiting for its lane" (Cancel, no elapsed time until running; elapsed starts when it runs).

## Settings reload (Q9)

`reload_settings` uses `has_active()` instead of scanning the first 200 listed jobs, which can miss active jobs once retained terminal jobs pass 200. Under the default, queued laned jobs do not block reload; every other non-terminal job still does (unlaned jobs pass through `Queued` briefly), and unfinished exports still do through the ledger.

## Exports (Q6)

Default: no export lane; M40 groups export rows by kind. Admission, `exports::sync`, the infrastructure reservation and the client refusal are unchanged. The reasons are in the overview's Q6. `ExportController`'s client-side step timer stays (M39 out-of-scope note) because exports are still admitted after `start`.

If the owner picks the alternative, plan it as its own milestone: asynchronous preview delivery for a deferred `start`, a paused job state that frees the lane only after the ledger reservation is released, and an Export dialog for several flows.

## Illustrated candidates

**Kinds.** `illustrated` (text job, agent lane) and new `illustrated_render` (image lane). Origin for both is the date. Render jobs carry no progress in M38. The picker reads the set view; render progress for Activities rows is M40.

**Text job.** Captures the Authentic revision, engine id and prompt settings, runs the existing agent mode (text blocks plus `{alt, prompt}` slots, theme grouping and `max_photos` cap unchanged), composes each slot's final prompt (trigger + directives, as today), writes the candidate set manifest, then schedules K (Q1) render jobs per slot. Admission rotates across slots; overflow remains owed in the manifest and is topped up automatically as the lane drains (Q3). The text job ends before any render starts, freeing the agent lane. This splits `illustrated::Creation::execute_traced` at its existing "validate before expensive renders" point.

**Render job.** Renders one image through the P1-M33 registry with a new random seed, copies it from the `Rendered` staging directory (dropped after) to `NN-<candidate-id>.png` exclusively, syncs it, then appends the candidate to the manifest. If the engine id is no longer configured, the job fails with `engine_unavailable`; an engine `Busy` (a concurrent engine check) fails with `engine_busy`. Either way other candidates are unaffected and the slot can be re-rolled. Renders use the stored final prompt, so prompt-setting reloads do not change queued work. Render jobs live in their own map keyed by set, not in `illustrated_jobs`, so they never hold the per-date reservation that create and delete check. That map needs its own cancel in `close_session`, the generic cancel dispatch in `jobs.rs` and `lease_ended`.

**Store** (`diary-infrastructure`, beside the Illustrated adapter):

```text
.diary/illustrated-candidates/<date>/<set-id>/manifest.json
.diary/illustrated-candidates/<date>/<set-id>/01-<candidate-id>.png
```

Manifest (schema 1): date, set id, created at, Authentic revision, engine id, rewritten text with slot placeholders, `published` flag, slots `[{alt, prompt, candidates: [{id, seed}], pick?}]`. Reuse the Authentic/Illustrated adapter's workspace lock, private permissions, symlink refusal and parent sync. Manifest updates are write-temp-then-rename under the Illustrated store mutex. Startup removes PNGs not in a manifest, temp files, set directories without a manifest and sets marked `published`. One open set per date (Q4). Per-slot candidate cap (Q3). Nothing goes into SQLite, matching M34. A manifest file instead of SQLite rows is the agent's call: the set lives and dies with its PNG directory.

**Routes** (session-authenticated; bridge commands mirror them):

| Route                                                          | Action                                                                                                                                                                                                                                                     |
| -------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `POST /api/v1/illustrated/{date}` (existing)                   | Admits the text job; refused while a set is open (Q4)                                                                                                                                                                                                      |
| `GET /api/v1/illustrated/{date}/candidates`                    | Set manifest view: slots, candidate ids, picks, stale flag (Q5), queued/running render job ids, set size                                                                                                                                                   |
| `GET /api/v1/illustrated/{date}/candidates/{slot}/{candidate}` | PNG bytes, same 32 MiB bound and object-URL handling as published photos                                                                                                                                                                                   |
| `POST /api/v1/illustrated/{date}/candidates/{slot}/reroll`     | Admits K more render jobs for that slot (request ID for idempotency)                                                                                                                                                                                       |
| `PUT /api/v1/illustrated/{date}/candidates/{slot}/pick`        | Records the pick in the manifest                                                                                                                                                                                                                           |
| `POST /api/v1/illustrated/{date}/candidates/publish`           | Requires a pick per slot (Q2); builds the `Entry` from the manifest and passes the picked PNG paths to the existing `Store::publish`, which stages them under `illustrated-pending/`; marks the set `published`, cancels its queued renders and deletes it |
| `DELETE /api/v1/illustrated/{date}/candidates`                 | Discard: cancels queued/running renders of the set, then deletes it                                                                                                                                                                                        |

Publish keeps M34's all-or-nothing pair publication, silent replacement and journal recovery. A crash after publish but before set deletion leaves a set marked `published`, which startup deletes.

**Same-date interactions.** Deleting the published Illustrated entry does not touch an open set. Publishing while renders are queued is allowed once every slot has a pick. A running render finishing after publish/discard finds its set gone and discards its PNG.

## Client

- `events.ts`/`validation.ts` and `importJobDto`: `lane` (closed list, optional) through the M39 shared job check; kind `illustrated_render`.
- AI Activities: the store and runtime already keep `queued` jobs. Render jobs carry no progress, so the store does not list them. Queued rows show "Queued" and Cancel, no elapsed time; the progress reporter skips queued jobs (no two-second messages until running). Lane grouping and positions are M40.
- Illustrated: a candidate controller (session-owned, no React) loads the manifest view, refetches on `job_changed` for the set's render jobs, and owns pick/re-roll/publish/discard. The Illustrated tab renders a per-slot row of thumbnails via the existing authenticated photo bridge and temporary object URLs, bounded to visible slots.
- Guards: Illustrated creation no longer waits for unrelated jobs (`otherBusy`); generation/chat busy reasons replaced by queued wording. The export refusal stays (Q6).

## Sequencing

1. Stage A: coordinator lanes, then DTO/bridge fields, then the `diary-api` starter helpers. `cargo test -p diary-application`.
2. Stage B: AI lane (busy removal, generation reservation, start-time checks), reload rule, exports per Q6.
3. Stage C: store, text job, render job, routes, restart and lease-end behavior; extend `smoke/illustrated.py` with the fake engine.
4. Stage D: client queued wording, picker, guards.
5. Stage E: smokes, live run (Q8), gate, docs.

## Risks

- **Starter leaks or double starts.** Mitigation: `advance` is the only place starters run, `finish` the only terminal path for laned jobs, unit tests per path, and a debug assertion that every started laned job had a starter.
- **A lane stalls** if a terminal transition bypasses `finish`. Mitigation: `transition`/`fail`/`cancel` callers for laned kinds are listed by grep in the A03 record; a test cancels a running job through the generic cancel route and asserts the next job starts.
- **Finished render jobs pile up** in `session.jobs` and replay. Each keeps its reservation plus about 2 KiB of metadata until the lease ends; at K=3 and four slots a set with five re-rolls is under 100 jobs. Mitigation: settle render results to zero bytes; the client never lists render jobs; no pruning (it would break request-ID retries).
- **Engine checks during a render queue** return `EngineError::Busy` while a render runs, and a check started first makes the next render fail `engine_busy`. Mitigation: the slot keeps its candidates and can be re-rolled; `image-engines.md` notes that Check waits for the image lane.
- **Disk growth** from K × slots × re-rolls (2–4 MB per PNG). Mitigation: per-slot cap, one open set per date, deletion on publish/discard, startup orphan sweep. Report set size in the manifest view.
- **Lock order** between coordinator, starters, Illustrated store and candidate manifest. Mitigation: the coordinator lock is never held while touching the filesystem or running a starter; manifest writes take only the store mutex.
- **UI copy changes** in decided behavior (busy refusal). Mitigation: O1 records the owner decision; docs updated in E04.

## Implementation record (2026-11-16)

- Coordinator lanes own admission order and promotion. The API stores one starter per queued job; `jobs::finish` releases execution only after the worker's acknowledgement. A separate coordinator `release` records that acknowledgement even if a cancellation already marked the job terminal. Queued cancellation removes its starter and advances an idle lane. Imports and exports retain their existing immediate execution.
- Generation reserves its own bounded input/output capacity, checks each candidate's accounted size, and revalidates the saved baseline and active Draft review at promotion. Paragraph turns carry an optional `baseline_date`; the client also checks its local snapshot while polling. Same-conversation unsettled-turn refusal stays.
- The durable candidate manifest embeds the validated canonical Illustrated entry and stores picks, seeds, round-robin cursor, owed/pending counts and idempotent re-roll identities. The implementation uses one directory per date, `.diary/illustrated-candidates/<date>/`, with the set UUID checked on every mutation and photo read. This avoids an unnecessary nested directory while preserving one-set-per-date isolation. A generation tag prevents old-lease completions from decrementing a new lease's pending count. Restart/lease end clear waiting work; restart also removes partial/orphan files and recognizes publication completed before the manifest receipt.
- Text captures saved source bytes, revision and engine prompt settings at admission; promotion compares the current revision without replacing the captured bytes. Images have independent jobs and cancellation tokens outside the per-date text reservation. The registry separates its operation lock from configuration lookup, so prompt capture stays available during a render while probe/replacement still refuses a concurrent operation.
- Candidate routes do disk work on blocking workers. The bridge exposes separate read/photo commands and one typed mutation command with a closed action enum. The existing Illustrated tab owns keyboard-operable picks, Re-roll, Publish and Discard. Its session controller polls only while viewed, bounds retained metadata through the shared budget, ignores stale responses and disables mutations when disconnected. Thumbnail object URLs are released outside the viewport and on unmount.
- AI Activities retains its name and hides progress-less render jobs; the picker is their record. Queued Chat/Generate/Review stays cancellable, carries no elapsed running message, and contributes to waiting status. Lane sections and queue positions remain M40.
- The existing live `scripts/smoke/illustrated.py --live` lane now covers K=2, two slots, one re-roll and Publish. It remains optional; no real inference is claimed here. The packaged Illustrated fixture selects and publishes through the picker before asserting published-view behavior.

Validation and acceptance evidence are recorded in the completed overview and its evidence record.
