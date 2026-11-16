# P1-M39: Job contract additions work plan

Status: Planned

Approach and sequencing for the [P1-M39 overview](milestone-39-job-additions-overview.md). Additive contract change; existing behavior, guards and messages stay the same except the two Illustrated guards in B02.

## Server (`diary-api/src/jobs.rs`)

- `JobDto` gains `kind` and `origin`:

  ```json
  {
    "id": "…",
    "sequence": 3,
    "state": "running",
    "kind": "notion_export",
    "origin": { "operation_id": "…" }
  }
  ```

  `JobKind` and `JobOrigin` stay server-internal (M37): `JobDto::from` maps them next to the `state` match, and `JobOrigin::None` omits `origin`. `origin` is `{ "date": "YYYY-MM-DD" }`, `{ "chat_id": … }` or `{ "operation_id": … }`. Chat origins are server conversation IDs (a UUID, or `paragraph-<uuid>` for paragraph review, 46 characters), and an export's operation ID is also its job ID, so both pass the bridge's `valid_id`.

- Every route that returns a job uses `JobDto::from`, so all surfaces gain the fields at once: `list_jobs` and `get_job` through `job_value`, which also flattens AI progress into the top level; cancel responses; admission responses in `chats.rs`, `generations.rs` (start and read), `illustrated.rs` and `imports.rs`; and the SSE payload in `jobs.rs`. Each event-size check builds its envelope from `JobDto::from`, so it grows with the DTO and needs no change. The size test uses a 64-character origin ID, the `valid_id` limit.
- Today chat, generation and Illustrated progress carry a `kind` that `job_value` copies to the top level. Insert the progress keys first and the `JobDto` keys after, so `kind`, `state`, `id` and `sequence` always come from the job.
- Export progress stays out (O4, M40). `job_value` keeps returning no progress for export, import, paragraph-review and harness jobs.

## Bridge (`src-tauri/src/bridge/`)

- Add `kind` and `origin` to `progress::WireJob` and `types::Job`; `Job` serializes both to the webview (snapshots, `job_changed`, `candidate_ready`, `get_job`, cancel, chat and generation admission).
- Use serde for the shape: `kind` is a `snake_case` enum including `harness`; `origin` is an externally tagged `snake_case` enum (`Date`, `ChatId`, `OperationId`), which already rejects unknown and multiple keys. `TryFrom<WireJob>` adds the value checks: IDs through `valid_id`, dates through `validate::date_shape`. Unknown kinds fail validation (no silent pass-through), matching how unknown states are handled today. `AiProgress` stays unchanged.
- Import acknowledgement: `ImportAck.job` becomes `Job` and `ImportJob` is removed. Otherwise the bridge drops `kind` from the acknowledgement and the client's shared `importJobDto` rejects it.

## Client

- Types: `SnapshotJob`, the `job_changed`/`candidate_ready` payload in `src/application/events.ts`, and `ImportJob` gain `kind: JobKind` (one exported closed list including `harness`) and `origin?`.
- Parsers: the snapshot and event parsers in `events.ts`, and `importJobDto` in `src/adapters/navigation-validation.ts`, call one shared kind and origin check. `importJobDto` matters most: `runtime.ts` refreshes each `job_changed` through `getJob`, so a job in the store comes from it.
- Illustrated guards (the only behavior change): `illustratedRunning` (`illustrated/contracts.ts`) tests `job.kind === "illustrated"`, and the per-date guard in `illustrated/controller.ts` (the "Wait for this day's Illustrated creation" check) compares `job.origin?.date`. A queued or running Illustrated job with no progress now counts as running, can be cancelled and blocks its date; add a test for it. Do not narrow the Illustrated "any queued or running job" guard (`otherBusy` check); M38 changes it.
- Keep `progress.kind` where the check narrows `job.progress` to read its fields: `controllers.ts` (generation and chat discovery), the completion loop in `illustrated/controller.ts` (reads `origin_date` for its message; switching it would report jobs whose progress is gone, a behavior change for M40), `progress-messages.ts`, `store.ts`, `App.tsx`, `AIActivityStatus.tsx`. `job.kind` does not narrow `job.progress` in TypeScript.
- Paragraph review: no change. Its job has no progress, so the reporter keeps reading `ParagraphReviewController`.

## Sequencing

1. Server DTO (A01); `cargo test -p diary-api`.
2. Bridge (A02); `WireJob` ignores unknown fields, so A01 can land first. Required `kind` makes Rust fixtures that build job JSON (`events.rs`, `bridge/tests.rs`, `bridge/progress.rs`, `bridge/chat.rs`, `bridge/generation/tests.rs`) gain it (C01); app crate tests, also with `--features scaffold-smoke`.
3. Drift test (A03), client types, parsers and guards (B01–B02); TypeScript fixtures that build jobs gain `kind` (C01); `npx vitest run` and `tsc`.
4. Q1 (B04), smokes, full gate, docs.

## Risks

- The bridge rejects a kind the server sends if they drift. Mitigation: one list per side; A03 compares them in `tests/architecture.test.js`.
- A job parser left out of B01 drops `kind`, and B02 then treats a running Illustrated job as idle. Mitigation: one shared client check; grep evidence that every job parser calls it.
- Event size grows slightly. Mitigation: origins are bounded IDs or dates; the A01 size test uses the 64-character limit.

