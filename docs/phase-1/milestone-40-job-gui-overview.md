# P1-M40: Job GUI overview

Status: Planned

Show every background job to the user in one place. Today AI Activities lists only chat, generation and Illustrated jobs; exports report through the Export dialog, paragraph review through its own controls and imports through the import UI. This milestone turns AI Activities into **Activities**: one list of all job kinds, grouped by lane (exports by kind), with state, progress, Cancel, Open origin and View results. It builds on the job contract from [P1-M39](milestone-39-job-additions-overview.md) and the lanes from [P1-M38](../archive/milestones/p1-m38/milestone-38-job-lanes-overview.md).

## Entry conditions

P1-M39 and P1-M38 are Done: every job carries `kind` and `origin`, and laned jobs carry `lane`. Queue positions and render progress were left to M40 ([M38 R02](../archive/milestones/p1-m38/milestone-38-job-lanes-overview.md#plan-review)). There is no export lane ([M38 Q6](../archive/milestones/p1-m38/milestone-38-job-lanes-overview.md#open-items)): a second export is still refused.

## Owner decisions (2026-11-16)

- **O1 - Surface:** extend the existing AI Activities toolbar button and dialog and rename it **Activities**. No new pane. This settles [M38 Q7](../archive/milestones/p1-m38/milestone-38-job-lanes-overview.md#open-items).
- **O2 - Actions:** each row offers Cancel (running or queued), Open origin (its date, chat or Export dialog) and View results where a result exists.
- **O3 - History:** finished jobs stay for the session until dismissed, as AI results do today. No new storage.
- **O4 - Lanes:** M40 runs after M38 and owns the lane UI: grouping by lane and queue positions. M38 keeps only the minimal queued text it needs for its own flows.
- **O5 - Imports:** imports appear as rows (date and state); their detailed progress stays in the import UI.
- **O6 - Progress:** export progress (deferred from [M39 O4](milestone-39-job-additions-overview.md#owner-decisions-2026-11-16)) and paragraph-review progress join the job contract, so rows read one source and stay correct after reconnect.

## What the user sees (target)

```text
Activities
AI lane       ● Generation · 2026-11-15 · candidate 2 of 3 · 00:42    Cancel
              ◦ Queued 1st · AI Chat turn                              Cancel
Image lane    ● Illustrated photo · 2026-11-16 · slot 02             Cancel
              ◦ 4 photos queued for 2026-11-16                          Open
Exports       ● Notion export · 2026-11-15 · 3 photos uploaded         Cancel
              ‖ iCloud export · 2026-11-14 · waiting for confirmation  Open
Imports       ● Import · 2026-11-14 · running                          Open
Finished      ✓ Paragraph review · 2026-11-14 · succeeded              Dismiss
              ? Notion export · 2026-11-13 · result unknown            Open  Dismiss
              ✗ iCloud export · 2026-11-13 · failed                    Open  Dismiss
```

Layout is illustrative. Row text per kind is Q1; the collapsed render row is Q7; review rows have no Open and no View results (Q5, Q9). "Illustrated photo" is a render job (image lane); "Illustrated" is the agent-lane text job.

## Scope

In scope:

- Server: export progress (target, date, stage, photos uploaded, paused, uncertain) and paragraph-review progress (phase, profile, origin date, elapsed) in the job value, next to the existing chat, generation and Illustrated progress. Illustrated render jobs gain progress (date, set, slot; `RenderTask` has no candidate index). Queued laned jobs gain `queue_position` in promotion order on list and get reads only; clients refresh it through the existing 1-second poll of active jobs.
- Bridge and client parsers accept the new progress shapes; every existing consumer that assumes AI progress filters by `job.kind` first.
- Activities store keeps every user-visible job kind, not only jobs with progress, within the existing session budget. Harness jobs stay hidden.
- Activities dialog: rename, rows for all kinds grouped by lane with queue position, Cancel, Open origin, View results, Dismiss; the toolbar status line counts all active jobs. The `ai.activity.open` command (today a stub) opens it.
- Activities is the one place that announces job outcomes for every kind, and also announces a job that needs the user (an export waiting for confirmation). Its announcements still post to Global Messages, as AI results do today; what is removed are the export, import and paragraph-review controllers' own job messages. Click-time refusals stay (Q2), and so do the review messages that come from editor checks after the job (Q8).
- Docs: `README.md`, `ux-terms.md`, `ux-gui.md`, `ux-information-architecture.md`, `user-guide.md`, `product-behavior.md`, `keyboard-shortcuts.md`, `ai-job-experience.md`, `editing-and-agents.md`, `api-and-processes.md`.

Out of scope: a separate pane or window; durable job history; reordering or prioritizing queued jobs; an export lane; import progress in the job value; changes to export, import or review flows themselves (beyond the Notion progress notification in A01 and moving their job messages to Activities); renaming the `ai.activity.open` action ID; new dependencies.

## Owner decisions (2026-11-29)

All open items are decided. Q4 settles the order: M40 runs before P1-M32 closes. Q8 to Q14 were added by R04.

- **Q1 - Row text per kind (decided: default):** kind label, origin date, then the most useful progress fact: generation "candidate k of n", chat "turn", paragraph review "reviewing" stage, Illustrated phase, Illustrated photo "slot s", Notion export "n photos uploaded", any export "waiting for confirmation" when paused, iCloud export stage only, import state only; elapsed time for running AI jobs as today.
- **Q2 - Announcements (decided: Activities announces every kind; departs from the default):** Activities announces the outcome of every job kind, including exports, imports and paragraph review, and also announces "waiting for confirmation" for an export that needs the user. All export, import and paragraph-review job messages are removed from Global Messages: lifecycle, step and outcome messages (`ExportController` notify, `NavigationModel` import ready, failed and cancelled, `ParagraphReviewController` notify). Click-time refusals and request errors raised before a job exists (for example "An export is in progress.") stay where they are, because they are not job messages. Announcement text keeps the useful part of each removed message, such as the failure reason and next step.
- **Q3 - Finished rows (decided: default):** every finished row can be dismissed; Discard (removing temporary results) stays generation-only. Finished render jobs from M38 stay hidden (the candidate set is their record); running and queued renders are shown.
- **Q4 - Timing (decided):** M40 runs after M38 and before P1-M32 closes.
- **Q5 - Paragraph review Open origin (decided: no Open; departs from the default):** review jobs are admitted with `origin: {chat_id: "paragraph-…"}`. Review rows offer Cancel, View results and Dismiss only, with no Open origin; AI Chat never opens a review conversation. This narrows O2 for review rows.
- **Q6 - Uncertain exports (decided: default):** the server maps export `uncertain` to job `failed`, but an uncertain export needs Clear or Abandon. The row says "result unknown" and offers Open (the Export dialog for that operation) and Dismiss.
- **Q7 - Many queued renders (decided: default):** the running render has its own row with Cancel; the set's queued renders collapse into one "n photos queued for <date>" row whose Open goes to the Illustrated tab, where the picker and Discard manage the set. That row has no Cancel, which narrows O2 for it. Cancelling the running render starts the next queued one; its info text says so, and Discard on the Illustrated tab stops the whole set.
- **Q8 - Review editor results (decided: controller keeps them; narrows Q2):** the review job only reports succeeded. "AI suggested no changes", "The Draft changed during review", "Paragraph suggestion ready…" and "Entry changed while queued" come from editor checks that run after or around the job, so `ParagraphReviewController` keeps them, like click-time refusals. Activities announces review failure and cancel only, so success is not announced twice. The controller's generic failure message ("Paragraph review could not finish…") moves to Activities.
- **Q9 - Review View results (decided: none; narrows O2):** the suggestion exists only inline and is gone after Accept or Reject. Review rows offer Cancel while live and Dismiss when finished.
- **Q10 - Queued render count (decided: admitted jobs):** the collapsed row counts queued render jobs that Activities knows about (at most the image lane depth, 64), worded "n photos queued for <date>". It does not read the candidate set; the Illustrated tab shows the full total, including renders not yet admitted.
- **Q11 - Shortcut (decided: add a default):** `ai.activity.open` gets the default Shift+Command+A (agent choice of chord; free in the registry and not reserved). Users can reassign it in settings as before.
- **Q12 - Dismiss all (decided: add; extends Q3):** the Finished group header has Dismiss all finished. It removes rows only, never results; Discard stays generation-only.
- **Q13 - Unread (decided: failures only for non-AI kinds):** AI results stay unread until seen, as today. For other kinds, only rows that need attention are unread: failed, result-unknown and paused exports, and failed imports. Successful or cancelled exports, imports and renders are not.
- **Q14 - Paused export (decided: announce only):** Activities announces a paused export and its row offers Open; nothing opens on its own.

## Completion checklist

### Plan review

- [x] R01 - Owner interview (2026-11-16): O1 to O6 recorded here and in decisions.
- [x] R02 - Plan review against code (2026-11-29). Findings fixed in this plan: `job_value` runs under the coordinator lock, so `queue_position` comes from the coordinator and export progress from a cache filled by `exports::sync`, not a database read (A01). Queue order is promotion order (interactive first), not FIFO. Export notifications fire only at start, confirm, cancel and end, so live Notion photo counts need a notification per uploaded photo, and the `sync` dedupe key must include progress. `conversation_progress` hard-codes `kind: "chat"`. The `completion()` announcement dereferences `progress!` and labels unknown kinds "Generation". `ai.activity.open` is a stub. The mock-up showed an export lane, which M38 Q6 ruled out. The doc list was missing rename sites. New open items Q5 to Q7 raised.
- [x] R03 - Owner interview (2026-11-29): Q1, Q3, Q6, Q7 defaults; Q2 Activities announces every kind and the feature job messages are removed; Q4 before M32; Q5 no Open for review rows. Recorded in the changelog and decisions.
- [x] R04 - Second plan review against code and owner interviews (2026-11-29). Findings fixed in this plan: `AIActivitiesStore.observe` drops any read whose progress lacks a matching `instance_id` and `session_id`, so every new progress shape carries both and import (no progress) relies on the runtime epoch (A01, B01). The store keeps one `announcement` string, so two completions in one snapshot announce only the last; it also posts every announcement as info, while export failures are errors today (B05). `ExportDialog` has its own status region (B05). `AIActivityFeedback.tsx` reads AI fields from any non-Illustrated progress (A03). The image lane holds up to 64 queued renders, so the 1-second tick would issue 64 reads a second; render admission and start already publish `job_changed`, so the tick skips queued renders (B01). Promotion order is interactive jobs in admission order, then the rest. Cancelling a queued render lowers `pending` and the auto top-up only draws on `owed`, so it is never re-admitted; B03's test now covers what the UI offers. The `export_jobs` struct change touches the notifier and an export test; the Notion per-photo notify needs a callback passed into the adapter. Review results the editor decides cannot come from Activities: owner decisions Q8 to Q10. Follow-up interview: Q11 to Q14 (shortcut, Dismiss all, unread, paused export).

### Stage A - contract

- [ ] A01 - Server progress:
  - Queued laned jobs carry `queue_position` (1-based) on list and get, computed by one coordinator method that shares `start_next`'s selection rule (interactive jobs in admission order, then the rest in admission order). Test: a later interactive job takes position 1 and pushes earlier waiters back, behind any earlier interactive job. `JobDto` and `job_changed` do not change (event-size test unchanged).
  - Every new progress shape carries `instance_id` and `session_id`, as chat and generation progress do, because the client store's scope check needs them (test).
  - Export jobs carry `progress` (`kind: "export"`, target, date, stage, photos uploaded, paused, uncertain) read from the `export_jobs` cache that `exports::sync` fills from its `ExportResult`. No database read runs under the coordinator lock. Test: listing jobs while an export runs does not block.
  - The Notion upload step notifies after each uploaded photo (at most the photo cap per export) through a callback passed into the adapter, as `cancelled` is, and the `sync` dedupe key includes progress. Test: photo counts advance during a run.
  - Paragraph-review jobs carry `progress` (`kind: "paragraph_review"`) from the review conversation slot.
  - Render jobs carry `progress` (`kind: "illustrated_render"`, date, set, slot).
  - No progress includes transcript, prompt, document or image text (test). `JobDto` keys still win over flattened keys (test).
- [ ] A02 - Bridge `AiProgress` gains the export, paragraph-review and render variants with bounds checks, and `queue_position` (1 to the job's lane depth: 8 agent, 64 image); the progress variant must match `job.kind`. Tests cover each and reject malformed ones and mismatched kinds.
- [ ] A03 - Client `aiProgress` accepts the new shapes; `progress-messages.ts`, `store.ts`, `runtime.ts`, `controllers.ts`, `AIActivityStatus.tsx`, `AIActivityFeedback.tsx` and `App.tsx` filter by `job.kind` before reading AI fields, and chat discovery adopts only `kind: "chat"`. Tests: export, render and paragraph-review jobs do not appear in per-profile progress messages, are never labelled "generation" and are never adopted by AI Chat.

### Stage B - store and dialog

- [ ] B01 - Activities store and runtime keep jobs of every kind except harness; a job without progress is no longer removed or treated as unavailable when its kind never has progress (import). Only kinds that always have progress while live can become unavailable. A job without progress skips the progress scope check; the runtime epoch already discards reads that cross a session change (test). Finished render jobs are dropped (Q3). The 1-second tick does not read queued renders: their admission and start publish `job_changed`, and Q7 shows no per-render position (test). A position-only change at an equal `sequence` is accepted (test). Budget tests cover a full mix of kinds, including a full image lane (64 queued renders and 1 running).
- [ ] B02 - Dialog renamed Activities (toolbar label, title, accessible names, the `ai.activity.open` label and info; text rename done ahead on 2026-11-29 at the owner's request, see the changelog); the `ai.activity.open` command opens the dialog, keeping its ID so saved shortcuts still work, with the Q11 default Shift+Command+A in `registry.json` and `keyboard-shortcuts.md` (registry default test; native key check added to the open WKWebView list). Rows grouped by lane, then Exports, Imports and Finished, with queue position, Q1 row text and the Q7 render rows. Component tests per kind; grep evidence that no "AI Activities" text remains outside archive and changelog.
- [ ] B03 - Cancel on every running or queued row uses the job cancel route; export rows cancel through the same route (lease rules unchanged), and the Export dialog shows the cancellation even when it did not start it. Cancelling the running render starts the next queued render and does not re-admit the cancelled one (test). Tests per kind, including a queued agent job.
- [ ] B04 - Open origin: date origins move the working date; chat origins open AI Chat for `kind: "chat"` only; review rows have none (Q5); operation origins open the Export dialog for that operation, including paused and uncertain ones (Q6). View results keeps today's behavior for generation and chat and opens the Illustrated tab or the Export dialog result; review rows have none (Q9). Tests.
- [ ] B05 - Announcements follow Q2 and Q8: Activities announces every kind's outcome (review: failure and cancel only) and a paused export, exactly once (test per kind), even when two jobs finish in one snapshot (test: the store queues announcements instead of keeping one string). Each announcement has a severity from the per-kind table: failures and unknown results are errors, as export failures are today (test). An outcome for the operation that the open Export dialog shows is spoken by the dialog's own status region, not announced again. The removed export, import and paragraph-review job messages are gone (tests updated, grep evidence per call site); click-time refusals and the Q8 review editor messages still appear (test). Announcement text no longer assumes progress or a kind. Dismiss follows Q3; Dismiss all finished follows Q12 (test). Unread follows Q13 (test per kind). A paused export only announces (Q14).
- [ ] B06 - Keyboard and screen reader: rows are a labelled list, actions have accessible names that include kind and date, state changes use the existing live region.

### Stage C - proof and docs

- [ ] C01 - `python3 scripts/smoke/agent.py`, `export.py`, `review.py`, `illustrated.py` pass; the native harness smoke shows the Activities dialog.
- [ ] C02 - `scripts/gate.sh` passes all seven commands.
- [ ] C03 - Docs listed in Scope, phase plan, roadmap and changelog updated.
