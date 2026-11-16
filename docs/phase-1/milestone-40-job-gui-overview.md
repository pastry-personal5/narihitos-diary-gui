# P1-M40: Job GUI overview

Status: Planned

Show every background job to the user in one place. Today AI Activities lists only chat, generation and Illustrated jobs; exports report through the Export dialog, paragraph review through its own controls and imports through the import UI. This milestone turns AI Activities into **Activities**: one list of all job kinds, grouped by lane, with state, progress, Cancel, Open origin and View results. It builds on the job contract from [P1-M39](milestone-39-job-additions-overview.md) and the lanes from [P1-M38](milestone-38-job-lanes-overview.md).

## Entry conditions

P1-M39 and P1-M38 are Done: every job carries `kind` and `origin`, and laned jobs carry `lane`. Queue positions and render progress were left to M40 ([M38 R02](milestone-38-job-lanes-overview.md#plan-review)).

## Owner decisions (2026-11-16)

- **O1 - Surface:** extend the existing AI Activities toolbar button and dialog and rename it **Activities**. No new pane. This settles [M38 Q7](milestone-38-job-lanes-overview.md#open-items).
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
Image lane    ● Illustrated · 2026-11-16 · slot 02 · candidate 3       Cancel
Export lane   ● Notion export · 2026-11-15 · 3 photos uploaded         Cancel
Imports       ● Import · 2026-11-14 · running                          Open
Finished      ✓ Paragraph review · 2026-11-14 · succeeded              View results  Dismiss
              ✗ iCloud export · 2026-11-13 · failed                    Open  Dismiss
```

Layout is illustrative. Row text per kind is Q1.

## Scope

In scope:

- Server: export progress (stage, photos uploaded, target, date, paused) and paragraph-review progress (phase, profile, origin date, elapsed) in the job DTO, next to the existing chat, generation and Illustrated progress. Queued jobs gain `queue_position`, computed on read; M40 decides how clients refresh it after a job ahead starts, since only the started job publishes an event. Illustrated render jobs gain progress (set, slot, candidate) if Q1 row text needs it.
- Bridge and client parsers accept the two new progress shapes; every existing `progress.kind` consumer that assumes AI progress filters by `job.kind` first.
- Activities store keeps every job kind, not only jobs with progress, within the existing session budget.
- Activities dialog: rename, rows for all kinds grouped by lane with queue position, Cancel, Open origin, View results, Dismiss; the toolbar status line counts all active jobs.
- Completion announcements stay with their current owners; Activities adds no second announcement for kinds that already report (Q2).
- Docs: `ux-terms.md`, `user-guide.md`, `product-behavior.md`, `ai-job-experience.md`, `api-and-processes.md`.

Out of scope: a separate pane or window; durable job history; reordering or prioritizing queued jobs; import progress in the job DTO; changes to export, import or review flows themselves; new dependencies.

## Open items

Recommended defaults are the agent's proposals, not owner decisions.

- **Q1 - Row text per kind:** default: kind label, origin date, then the most useful progress fact: generation "candidate k of n", chat "turn", paragraph review "reviewing" stage, Illustrated phase and photo or slot, export "n photos uploaded" or "waiting for confirmation", import state only; elapsed time for running AI jobs as today.
- **Q2 - Completion announcements:** default: Activities keeps announcing only chat, generation and Illustrated completions (as today); exports, imports and paragraph review keep their own Global Messages, and their rows only become unread. Alternative: Activities announces every kind and the feature messages are removed.
- **Q3 - Finished rows:** default: every finished row can be dismissed; Discard (removing temporary results) stays generation-only. Finished render jobs from M38 stay hidden (the candidate set is their record).
- **Q4 - Timing:** default: M40 follows M38 and also runs before P1-M32 closes, like M37 to M38.

## Completion checklist

### Plan review

- [x] R01 - Owner interview (2026-11-16): O1 to O6 recorded here and in decisions.
- [ ] R02 - Owner confirms Q1 to Q4 or accepts the defaults; decisions recorded in the changelog and decisions.

### Stage A - contract

- [ ] A01 - Queued jobs carry `queue_position` (1-based, from the coordinator lane order), with a refresh rule and test. Export jobs carry `progress` (`kind: "export"`, stage, photos uploaded, target, date, paused) from `exports.rs` state; paragraph-review jobs carry `progress` (`kind: "paragraph_review"`) from the paragraph-review conversation slot. Neither includes transcript, prompt or document text (test). `JobDto` keys still win over flattened keys (test).
- [ ] A02 - Bridge `AiProgress` gains the two variants with bounds checks; tests cover each and reject malformed ones.
- [ ] A03 - Client `aiProgress` accepts the two shapes; `progress-messages.ts`, `store.ts`, `controllers.ts`, `AIActivityStatus.tsx` and `App.tsx` filter by `job.kind` before reading AI fields. Tests: an export or paragraph-review job does not appear in per-profile progress messages and is never labelled "generation".

### Stage B - store and dialog

- [ ] B01 - Activities store and runtime keep jobs of every kind; a job without progress is no longer treated as unavailable when its kind never has progress (import, harness). Budget tests cover a full mix of kinds.
- [ ] B02 - Dialog renamed Activities (toolbar label, title, accessible names); rows grouped by lane with queue position; imports and finished jobs in their own groups; Q1 row text. Component tests per kind.
- [ ] B03 - Cancel on every running or queued row uses the job cancel route; export rows cancel through the same route (lease rules unchanged), and the Export dialog shows the cancellation. Tests per kind, including a queued job.
- [ ] B04 - Open origin moves the working date to the job's date, opens AI Chat for its chat or opens the Export dialog for its operation; View results keeps today's behavior for generation and chat and opens the Illustrated tab or Export dialog result. Tests.
- [ ] B05 - Completion announcements follow Q2 with no duplicates (test per kind); Dismiss follows Q3.
- [ ] B06 - Keyboard and screen reader: rows are a labelled list, actions have accessible names that include kind and date, state changes use the existing live region.

### Stage C - proof and docs

- [ ] C01 - `python3 scripts/smoke/agent.py`, `export.py`, `review.py`, `illustrated.py` pass; the native harness smoke shows the Activities dialog.
- [ ] C02 - `scripts/gate.sh` passes all seven commands.
- [ ] C03 - Contract docs listed in Scope, phase plan, roadmap and changelog updated.
