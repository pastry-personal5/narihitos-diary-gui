# P1-M39: Job contract additions overview

Status: Done

After the [P1-M37](../p1-m37/milestone-37-job-registry-overview.md) refactoring the server knows each job's kind and origin, but the client still guesses a job's kind from feature-specific progress fields. This milestone adds kind and origin to the job contract and lets the client use them. It runs after M37 and before [P1-M38 job lanes](../p1-m38/milestone-38-job-lanes-overview.md), which builds on the same contract.

## Entry conditions

P1-M37 is Done: `Job` has `kind` (`chat`, `paragraph_review`, `generation`, `illustrated`, `icloud_export`, `notion_export`, `import`, and `harness` for the `scaffold-smoke` native harness job) and `origin` inside the server. Neither is serialized yet; the bridge and client have no kind list.

## Owner decisions (2026-11-16)

- **O1 - Split:** M37 is refactoring only; every addition goes to M39, which runs before M38.
- **O2 - Export kinds:** `icloud_export` and `notion_export` are separate kinds.
- **O3 - Order:** M37, M39 and M38 run before P1-M64 closes.
- **O4 - Export progress (plan review):** export progress in the job DTO moves to [P1-M40](../../../phase-1/phase-1.md#p1-m40-job-gui), which will show it; M39 adds only `kind` and `origin`.

## Scope

In scope:

- Every `JobDto` gains `kind` and `origin`: `list_jobs`, `get_job`, cancel responses, admission responses (chat and paragraph review, generation start and read, Illustrated, import), and the SSE `job_changed`/`candidate_ready` payloads and snapshots. `JobDto` fields win over flattened progress fields with the same name.
- The Tauri bridge accepts and forwards the fields with one closed kind list (including `harness`) and bounds; unknown kinds and malformed origins are rejected. Every job object the webview receives carries `kind`, including the import acknowledgement.
- Client job parsers (`src/application/events.ts` and `importJobDto` in `src/adapters/navigation-validation.ts`, which parses `get_job`, `cancel_job` and the import acknowledgement) accept the fields with the same closed list and bounds.
- Client uses kind and origin instead of guessing where a check only tests them: the Illustrated `illustratedRunning` guard reads `job.kind`, and the per-date Illustrated guard reads `job.origin.date`. Checks that narrow `job.progress` to read its fields keep `progress.kind`.
- `api-and-processes.md` and `ai-job-experience.md` document the fields.

Out of scope: export progress in the job DTO (O4, M40); the paragraph-review progress message, which needs profile and stage that only `ParagraphReviewController` has; queues (M38); folding `ExportController`'s client-side step timer (its steps start before the job exists; M38 changes that); behavior changes to guards or messages other than the B02 Illustrated guards.

## Open items

- **Q1 - Show the information now? (decided, owner 2026-11-16):** no new UI in M39; the job GUI is [P1-M40](../../../phase-1/phase-1.md#p1-m40-job-gui).
- **Q2 - Export progress (decided, owner 2026-11-16):** defer to M40 (O4). Adding it to `progress` would break the bridge and client parsers, which accept only AI progress, and AI status lines would mislabel exports.

## Completion checklist

### Plan review

- [x] R01 - Owner decided Q1 (2026-11-16): no UI in M39; job GUI moves to P1-M40.
- [x] R02 - Plan review (2026-11-16): owner decided Q2 (export progress to M40); B02 rescoped to kind-only checks; the paragraph-review reporter item dropped (its message needs controller state the job has no progress for); key collision and origin bounds added to A01; drift test added (A03).
- [x] R03 - Plan review against code (2026-11-16): `importJobDto` added to B01 (it parses every `job_changed` refresh, so leaving it out would break B02); import acknowledgement switched to the bridge `Job` (A02); admission responses listed in scope; per-date Illustrated guard added to B02 as the only other behavior change; C01 now expects `kind` in job fixtures; the entry-condition claim about existing kind lists moved into A02 and B01; string mapping and size bound made concrete (A01); `scaffold-smoke` build added to C03.

### Stage A - contract

- [x] A01 - `JobDto::from` maps `kind` and `origin` next to `state` (`origin` is `{ "date" }`, `{ "chat_id" }`, `{ "operation_id" }` or omitted for `JobOrigin::None`); every surface in scope carries them. API tests cover each kind and assert top-level `kind` equals the mapped string even when progress is flattened; an event-size test bounds a `job_changed` envelope with a 64-character origin ID under `MAX_EVENT_BYTES`. Export jobs gain no progress (O4).
- [x] A02 - Tauri bridge `WireJob`/`Job` accept and serialize the fields: closed kind list including `harness`, `origin` with exactly one known key, IDs through `valid_id`, dates through `date_shape`. `ImportAck.job` becomes `Job` and `ImportJob` is removed. Tests cover each kind and reject unknown kinds and malformed origins.
- [x] A03 - `tests/architecture.test.js` checks that the kind strings in `JobDto::from` equal the bridge and client kind lists.

### Stage B - client

- [x] B01 - `SnapshotJob`, the `job_changed`/`candidate_ready` payload type and the `ImportJob` type gain `kind` (required) and `origin?`; `events.ts` and `importJobDto` validate them through one shared check with bounds tests.
- [x] B02 - `illustratedRunning` (`illustrated/contracts.ts`) reads `job.kind`, and the per-date guard in `illustrated/controller.ts` reads `job.origin?.date`. The only behavior change: a queued or running Illustrated job with no progress counts as running, can be cancelled and blocks its date; a test covers it. Checks that read progress fields keep `progress.kind` (`controllers.ts`, the Illustrated completion loop, `progress-messages.ts`, `store.ts`, components); grep evidence lists each remaining site. Evidence: the progress-less case is tested at `illustratedRunning`, because the store keeps only jobs with progress ([record](milestone-39-job-additions-architecture.md#implementation-record-2026-11-16)).
- [x] B03 - Dropped in plan review (R02): paragraph-review jobs carry no progress, so the store cannot replace `ParagraphReviewController` as the message source.
- [x] B04 - No UI change in M39 (Q1); confirm no component under `src/components` changes.

### Stage C - proof and docs

- [x] C01 - Fixtures that build job JSON or job objects gain `kind` (and `origin` where a test reads it), listed by file. Assertions change only in tests that assert exact job DTO shapes, each listed with the reason.
- [x] C02 - `python3 scripts/smoke/agent.py`, `export.py`, `review.py`, `illustrated.py`, `imports.py` pass (every job now reports `kind`; import covers the acknowledgement path). Evidence (2026-11-16): all five pass; `imports.py` and `illustrated.py` now assert `kind`.
- [x] C03 - `scripts/gate.sh` passes all seven commands, and `cargo clippy` and `cargo test` pass with `--features scaffold-smoke` (the gate does not build the `harness` kind). Evidence (2026-11-16): gate G01–G07 pass; `cargo clippy --workspace --all-targets --features scaffold-smoke -D warnings` clean; `cargo test --features scaffold-smoke` 99 passed; workspace `cargo test` 872 passed, 17 ignored (live).
- [x] C04 - Contract docs, phase plan, roadmap and changelog updated.
