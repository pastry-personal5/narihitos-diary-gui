# P1-M40: Job GUI work plan

Status: Planned

Approach and sequencing for the [P1-M40 overview](milestone-40-job-gui-overview.md). The contract additions come first, then the client store, then the dialog. Feature flows (export, import, review, Illustrated) do not change.

## Server (`diary-api`)

- `jobs.rs` `job_value`: route `IcloudExport | NotionExport` to a new `exports::progress(s, session, &job)` and `ParagraphReview` to `chats::review_progress`. Import and harness jobs keep no progress.
- `exports::progress`: reads the export record for the job's operation origin and returns `{ "kind": "export", "job_id", "target", "date", "stage", "photos_uploaded", "paused" }`. It reuses the fields `exports::result` already serializes, but never its `kind`, `state`, revision or checkpoint, so flattening cannot overwrite `JobDto` keys.
- `chats::review_progress`: the paragraph-review twin of `chats::progress`. It reads the `Purpose::ParagraphReview` slot through the existing `conversation_progress`, with `"kind": "paragraph_review"`. It shares the same privacy rule: no transcript, document, prompt or output.
- Event sizes do not change: `job_changed` carries plain `JobDto`, without progress.

## Bridge (`src-tauri/src/bridge/progress.rs`)

`AiProgress` gains `Export(ExportProgress)` and `ParagraphReview(ChatProgress-shaped)` variants, both `deny_unknown_fields`. `TryFrom<WireJob>` checks that the progress variant matches `job.kind`, so a chat-shaped review progress on a chat job is rejected. Bounds: target `icloud` or `notion`, date shape, photos uploaded at most the export photo cap.

## Client

- `ai-activities/progress.ts`: `aiProgress` parses the two new shapes. `AiProgress` becomes a union with `ExportProgress` and `ReviewProgress`.
- Consumers that assume AI progress (`progress-messages.ts` `active()`, `store.ts` `completion`, `controllers.ts` discovery, `AIActivityStatus.tsx`, `App.tsx`) check `job.kind` first. Paragraph-review per-profile messages keep `ParagraphReviewController` as their source (unchanged); the new review progress feeds only the Activities row.
- `ai-activities/store.ts` and `runtime.ts`: keep every snapshot job, not only those with progress. Replace "known job lost its progress means unavailable" with a kind rule: only kinds that always have progress while live (chat, generation, Illustrated, export, paragraph review) can become unavailable. The existing `reserve` budget covers the larger set.
- Completion: `completion()` announces only Q2's kinds; other finished rows become unread silently.
- Dialog (`components/ai-activities/`): rename to Activities in `AIActivitiesDialog.tsx`, `App.tsx` toolbar label, title and help text. `AIActivityDetails.tsx` groups rows by `lane` (from M38), export kinds as Export (no export lane under M38 Q6 default), then Imports, then Finished; queued rows show their position. One row component per kind via a small label table, not a component per kind.
- Actions:
  - Cancel: `bridge.cancelJob` for every kind. For exports, check that `ExportController` picks up a cancel it did not start; if it does not, it subscribes to the export job's `job_changed` (B03).
  - Open origin: `origin.date` uses the navigation move-to-date action; `origin.chat_id` opens AI Chat; `origin.operation_id` opens the Export dialog for that operation.
  - View results: today's generation and chat behavior; Illustrated opens its tab for the date; export opens the Export dialog result.

## Sequencing

1. Server progress (A01) with the bridge variants (A02) in one commit: until A02 lands, the bridge rejects the new progress shapes.
2. Client parser and consumer guards (A03).
3. Store and runtime (B01), then dialog, actions and announcements (B02 to B06).
4. Smokes, full gate, docs.

## Risks

- **New progress breaks AI-only consumers.** Mitigation: A03 lands before any UI work, with tests that export and review jobs never reach AI labels.
- **Store budget.** More rows per session. Mitigation: render jobs stay hidden (Q3); the budget test covers a full mix.
- **Duplicate completion messages.** Exports, imports and review already announce. Mitigation: Q2 default plus a per-kind test.
- **Rename churn.** "AI Activities" appears in docs, tests and the user guide. Mitigation: one rename commit with grep evidence.
