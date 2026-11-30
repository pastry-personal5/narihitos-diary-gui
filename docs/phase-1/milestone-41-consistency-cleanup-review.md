# P1-M41: Consistency cleanup owner review

Status: Done

What the owner approves before any code changes (A07): the terms, text changes, renames and version check. It also lists the saved names for P1-M43, which the owner can decide later. The terms are in [UX terms](../ux-terms.md), and the findings are in the [evidence](milestone-41-consistency-cleanup-evidence.md).

Updated docs already use the proposed terms. The text in section 1 (C06) and the version message in section 3 (D01) are now in the app. Nothing is pending.

## 1. Text changes

Only the text in these tables changes. The Draft and Entry names on Explorer tabs and editor buttons stay (Q1). Prompts sent to AI Agents do not change.

### The saved diary file is called Authentic (Q1)

| Where                                      | Current text                                                                  | New text                                                                                                                                            |
| ------------------------------------------ | ----------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| AI Chat context                            | Entry on \<date\>                                                             | Authentic on \<date\>                                                                                                                               |
| AI Chat, generation and Paragraph Review   | Entry changed while queued — start again.                                     | Authentic diary changed while queued — start again.                                                                                                 |
| Generation                                 | The Entry could not finish saving. Resolve its save status before generating. | The Authentic diary could not finish saving. Resolve its save status before generating.                                                             |
| Candidate tab and Candidate review         | Entry changed — regenerate to review                                          | Authentic diary changed — regenerate to review                                                                                                      |
| Candidate review                           | This entry is too large to review paragraph by paragraph.                     | This Authentic diary is too large for Candidate review.                                                                                             |
| Candidate review                           | Resolve the Entry save problem before reviewing.                              | Resolve the Authentic diary's save problem before Candidate review.                                                                                 |
| Candidate review                           | Review started. The candidate matches the saved entry.                        | Candidate review started. The candidate matches the saved Authentic diary.                                                                          |
| Paragraph Review                           | Focus a Draft in the Tabbed Editor.                                           | Focus an Authentic diary in the Tabbed Editor.                                                                                                      |
| Paragraph Review                           | Place the caret inside a non-empty Draft paragraph.                           | Place the caret inside a non-empty paragraph of the Authentic diary.                                                                                |
| Paragraph Review                           | The Draft changed during review. Review the paragraph again.                  | The Authentic diary changed during Paragraph Review. Review the paragraph again.                                                                    |
| Paragraph Review                           | The Draft changed. Review the paragraph again before accepting.               | The Authentic diary changed. Review the paragraph again before accepting.                                                                           |
| Paragraph Review and Activities            | Paragraph review could not finish. Your Draft is unchanged; try again.        | Paragraph Review could not finish. Your Authentic diary is unchanged; try again.                                                                    |
| Activities                                 | Paragraph review timed out. Your Draft is unchanged; try again.               | Paragraph Review timed out. Your Authentic diary is unchanged; try again.                                                                           |
| Activities                                 | Paragraph review cancelled. Your Draft is unchanged.                          | Paragraph Review cancelled. Your Authentic diary is unchanged.                                                                                      |
| Export                                     | There is no saved entry to export for this date.                              | Authentic: There is no saved Authentic diary to export for this date. Illustrated: There is no published Illustrated diary to upload for this date. |
| Export (Authentic only)                    | The entry changed. Save it and export again.                                  | The Authentic diary changed. Save it and export again.                                                                                              |
| Export                                     | The entry could not be saved, so it was not exported.                         | The Authentic diary could not be saved, so it was not exported.                                                                                     |
| Export                                     | Open the Authentic entry for this date first.                                 | Open the Authentic diary for this date first.                                                                                                       |
| Export dialogs (Authentic and Illustrated) | Entry date:                                                                   | Diary date:                                                                                                                                         |
| Export confirmation                        | …with your saved entry.                                                       | Authentic: …with your saved Authentic diary. Illustrated: …with your published Illustrated diary.                                                   |
| Unknown export outcome                     | …if it matches your saved entry…                                              | Authentic: …if it matches your saved Authentic diary… Illustrated: …if it matches your published Illustrated diary…                                 |
| Illustrated photo candidates               | Entry text written \<time\>.                                                  | Illustrated text written \<time\>.                                                                                                                  |
| Illustrated photo candidates               | Entry changed since this text was written.                                    | Authentic diary changed since this text was written.                                                                                                |

Some Export messages can be about either kind of diary, so their text will depend on which one is being exported. The "could not be saved" message only appears when saving the Authentic diary fails before an Authentic export, so it needs one version. An Illustrated upload does not save the Authentic diary.

### Review names (Q3)

| Where                | Current text                                                    | New text                                                                  |
| -------------------- | --------------------------------------------------------------- | ------------------------------------------------------------------------- |
| Activities rows      | Paragraph review                                                | Paragraph Review                                                          |
| Progress messages    | · Review ·                                                      | · Paragraph Review ·                                                      |
| Paragraph Review     | Paragraph review is unavailable.                                | Paragraph Review is unavailable.                                          |
| AI Chat              | Finish the active Draft review before trying again.             | Finish the active Candidate review before trying again.                   |
| Generation           | A Draft review started while this request was queued.           | A Candidate review started while this request was queued.                 |
| Illustrated creation | Finish composition or review before creating Illustrated diary. | Finish composition or Candidate review before creating Illustrated diary. |
| Candidate review     | Finish the review of this date first.                           | Finish the Candidate review for this date first.                          |
| Candidate review     | Review is unavailable.                                          | Candidate review is unavailable.                                          |
| Candidate review     | Review started. \<n\> changes to review.                        | Candidate review started. \<n\> changes to review.                        |

The Illustrated creation message is shown for a review only while `buffer.reviewing` is true. Only Candidate review sets it (`resource-buffer.ts`).

These already match the terms or are clear where they appear, so they stay: "Review ready", "Review candidate", "End review", "Review controls", "All changes decided…", "Review ended…", and other messages about the active review that do not name the diary file or the feature. The three "Review started" and "unavailable" changes name the feature when it starts or cannot start.

### Accessible names (F6)

Screen readers use these names. Nothing visible changes.

| Where              | Current name                | New name             |
| ------------------ | --------------------------- | -------------------- |
| Settings           | Settings sections           | Settings sidebar     |
| Settings > Server  | Server connection status    | Connection status    |
| Settings > Sources | Server configuration folder | Server configuration |
| Trash Recovery     | Recovery status             | Current situation    |
| Trash Recovery     | Move to Trash activity      | Move to Trash        |

The packaged-app smoke test finds Settings > Server by the name "Server connection status" (`src-tauri/src/native_smoke/illustrated.js`). That script changes with the name, and the packaged smoke must run because the gate does not cover it.

### Tests and docs that quote this text

- Tests: `activities-all-kinds`, `paragraph-review-controller`, `review-controller`, `generation-ui`, `chat-ui`, `settings-ui`, `trash-ui` and the `server-connection` helper. C06 searches for every row again and reports each changed assertion.
- Docs: `ux-gui.md`, `product-behavior.md`, `user-guide.md`, `ai-job-experience.md` and the current M64 by-human guide. Dated decisions, changelog entries and evidence stay as written.

## 2. Renames

No internal name keeps its old name as an alias.

### Tier 1: internal names

The [rename map](milestone-41-consistency-cleanup-architecture.md#rename-map) lists the Activities names, shared files and `durable_fs`. Tracing the two review workflows settled the remaining names:

| Current                                                                                                                    | New                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `src/application/review/`                                                                                                  | `src/application/candidate-review/`                                                      |
| `components/paragraph-review/ReviewControls.tsx`, `useReview.ts`                                                           | `components/candidate-review/ReviewControls.tsx`, `useCandidateReview.ts`                |
| `src/editor/review-extension.ts` and its `reviewExtension` and `.cm-review-*` names                                        | `candidate-review-extension.ts`, `candidateReviewExtension` and `.cm-candidate-review-*` |
| `src/adapters/review-validation.ts`                                                                                        | `candidate-review-validation.ts`                                                         |
| TypeScript `Review*` types and functions for Candidate review, such as `ReviewController`, `ReviewView` and `ReviewBridge` | `CandidateReview*`, such as `CandidateReviewController` and `CandidateReviewView`        |
| `review` in `diary-domain`, `diary-application` and the Tauri bridge, and `reviews` in `diary-api`                         | `candidate_review`, or `candidate_reviews` in `diary-api`                                |
| Rust `Review*` types and functions for Candidate review, such as `Reviews`, `ReviewError` and `save_review`                | `CandidateReview*`, such as `CandidateReviews`, and `save_candidate_review`              |
| `KIND_REVIEW`                                                                                                              | `KIND_CANDIDATE_REVIEW`. Its saved value stays `review_accept`.                          |
| `scripts/smoke/review.py`                                                                                                  | `scripts/smoke/candidate-review.py`                                                      |
| Candidate review tests and helpers, such as `review-controller.test.ts` and `review-fake.ts`                               | The same names starting with `candidate-review`                                          |

These stay:

- **Paragraph Review code:** `src/editor/paragraph-review.ts`, `paragraph-suggestion.ts`, and everything named `ParagraphReview*` or `paragraph_review`. It is already named correctly. `ReviewProgress` in the Activities progress types is about Paragraph Review, so it becomes `ParagraphReviewJobProgress`. The shorter `ParagraphReviewProgress` is already used.
- **`ReviewControls`:** this matches the term Review controls.
- **Unrelated uses of "review" or "preview":** for example, export and Trash previews. Bulk replacement is not allowed.

A search found no existing `CandidateReview*` names in the client. Before each rename, the same check covers every language and file name involved.

### Tier 2: names between the app and server

| Current                                       | New                                                                         |
| --------------------------------------------- | --------------------------------------------------------------------------- |
| `/api/v1/reviews`, `/{id}`, `/{id}/decisions` | `/api/v1/candidate-reviews`, with the same parts after it                   |
| `start_review`, `decide_review`, `end_review` | `start_candidate_review`, `decide_candidate_review`, `end_candidate_review` |
| `startReview`, `decideReview`, `endReview`    | `startCandidateReview`, `decideCandidateReview`, `endCandidateReview`       |

Each command's entries in `build.rs`, `capabilities/main.json`, the command list and the architecture test change with it. The commands get no new access.

These stay:

- **Data fields:** `review_id` and the other Candidate review fields are clear within a Candidate review request.
- **Error codes:** `review_active` is also written to logs, so it is a saved name. The other `review_*` codes are part of the same set, so they stay too.
- **Everything else:** other routes, commands, job kinds and lanes are already clear.

## 3. Version check (Q7)

### Today

The server reports `api_version` 1, `api_minor` 0 and a list of capabilities. The app refuses to connect if `api_version` is not 1 or a basic capability is missing. It shows the same message for that as for most connection errors: "Server unavailable. Retrying automatically; check the separate server process and discovery path." If the version in the discovery file does not match, the app stops even earlier, with the same message.

### Recommended: check only Candidate review

1. The new server adds `candidate_review` to its capabilities. `api_version` and `api_minor` do not change.
2. If the server does not list it, the new app turns off only **Review candidate** and shows why. This is how Generate already checks for `generation`. The app also checks again when Candidate review starts, so it never calls a route the server does not have.
3. The message is:

   > Candidate review needs matching versions of the Diary app and server. Update both, then restart them.

| App | Server | What happens                                                                                                                                                                                                                                                                                                                                                         |
| --- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| New | New    | Everything works.                                                                                                                                                                                                                                                                                                                                                    |
| New | Old    | The app connects, and everything except Candidate review works as before. Review candidate is off and shows the message.                                                                                                                                                                                                                                             |
| Old | New    | The app connects, and everything except Candidate review works as before. Starting Candidate review fails with the old app's general error, because the server no longer has that route and answers `not_found`. It starts no review and saves no Candidate review changes. As before, the app may first save pending edits. An old app cannot show the new message. |
| Old | Old    | Nothing changes.                                                                                                                                                                                                                                                                                                                                                     |

These four combinations cover this rename only. "Old" means a build from before M41 with `api_version` 1. D01 tests them by including or leaving out `candidate_review` and by calling the old route on the new server. It does not need an old build. An actual old build can also be tried if one is available.

### Not recommended: raise `api_version` to 2

This would block the whole connection whenever the versions differ, not just Candidate review. An old app would show the misleading "Server unavailable" message. The new app would need extra code to tell a version mismatch from a damaged discovery file. It would protect more than this rename needs.

## 4. Saved names (A06, for P1-M43)

M41 changes none of these names. The owner approved planning the two marked "Change" for P1-M43 (2026-11-30). All the others stay.

**Cost:** Low means one small file and a backup. Medium means a tested database update. High means many diary files, saved exports or recovery records.

| Saved name                                                                                            | Where                                | Possible new name                                                              | Risk and cost, including undo                                                                                                                                                                                                      | Suggest       |
| ----------------------------------------------------------------------------------------------------- | ------------------------------------ | ------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------- |
| `ai.activity.open`                                                                                    | Shortcuts in `user_settings.json`    | `activities.open`                                                              | Custom shortcuts could be lost, and an older app would not know the new name. Low: back up the file first, and restore it to undo.                                                                                                 | Change        |
| `status_line.review_ready`                                                                            | `user_settings.json`                 | `paragraph_review_ready`                                                       | An older app would reject the section and show all labels. Low: back up the file first, and restore it to undo.                                                                                                                    | Change        |
| `ai.run.cancel`, `ai.results.open`, `ai.results.discard` and the other action IDs                     | Shortcuts in `user_settings.json`    | None                                                                           | Same risk as above, for names that are already clear                                                                                                                                                                               | Keep          |
| `keybindings`, `writing.locale`, `generation.count`, `agent_progress` and the other settings          | `user_settings.json`                 | None                                                                           | Same risk as above, for names that are already clear                                                                                                                                                                               | Keep          |
| `review_accept`                                                                                       | `operations.kind` in SQLite          | `candidate_review_accept`                                                      | Used to recover interrupted saves. A mistake could leave a saved change unconfirmed. Medium to high: test every interrupted state. To undo after new work, reverse the update; restoring an old database would lose newer records. | Keep          |
| `authentic_save`, `authentic_create`, `source_save`, `source_trash`, `export`                         | `operations.kind` in SQLite          | None                                                                           | Same recovery risk, for names that are already clear                                                                                                                                                                               | Keep          |
| SQLite tables and columns, such as `catalog_authentic`                                                | `state.sqlite3`                      | None                                                                           | Needs a new migration. Migrations 0001 to 0008 must never be edited. Medium to high.                                                                                                                                               | Keep          |
| Stored result formats, input hashes and version numbers                                               | `state.sqlite3`                      | None                                                                           | Changing them breaks duplicate checks and recovery. High.                                                                                                                                                                          | Keep          |
| `kind: authentic`, `kind: illustrated`, `source_authentic_id` and the other header fields             | Diary Markdown files                 | None                                                                           | Every diary file and its checksum would change, which could affect exports. High.                                                                                                                                                  | Keep          |
| Diary folders, file names and photo names                                                             | `entries_root` and iCloud exports    | None                                                                           | Links, exports and recovery use these paths. High.                                                                                                                                                                                 | Keep          |
| `.diary/` and its files, such as `state.sqlite3`, `workspace.json`, `intent.json` and `manifest.json` | `entries_root`                       | None                                                                           | Used to find, lock and recover the diary. High.                                                                                                                                                                                    | Keep          |
| `entries_root`, `icloud_entries_root`, `notion.pages[].type` and the other YAML keys                  | The owner's private config           | `authentic_root` was considered, but the folder also holds Illustrated diaries | The app does not write this file, so the owner would have to edit it. An old key would stop the server from starting. Low to medium.                                                                                               | Keep          |
| `discovery.json` and its fields                                                                       | Runtime folder; recreated each start | None                                                                           | An app and server that expect different names could not connect. Not diary data.                                                                                                                                                   | Keep          |
| Prompt and style IDs, such as `review-paragraph` and `reflective`                                     | Prompt assets and their revisions    | None                                                                           | They identify which prompt was used. Names are already clear.                                                                                                                                                                      | Keep          |
| Log codes, such as `review_active` and `authentic_entry`                                              | Logs, kept for 72 hours              | None                                                                           | A trace across the change would mix old and new names. Low.                                                                                                                                                                        | Keep          |
| `sessionStorage` key for the open AI Chat                                                             | The app's current session            | None                                                                           | Lost when the session ends; not diary data                                                                                                                                                                                         | Keep          |
| Notion content, and the Narihito and Ayumi source formats                                             | Outside the app                      | Not available                                                                  | Formats set by other apps cannot change. The Notion page titles and layout are exported content, so changing them could break matching with existing pages.                                                                        | Fixed or keep |

Changing only these two will remove the two misleading names that users may have in their settings. It would not touch the diary files or database. Any approved change gets its own P1-M43 plan. That plan covers a backup, an interrupted update, undo, older app versions, and custom shortcuts that use either the old or new name.

## Owner approval (A07)

Approved by the owner on 2026-11-30:

- **Terms and text:** the [UX terms](../ux-terms.md) and section 1, as written.
- **Renames:** section 2 and the rename map, as written.
- **Version check:** the recommended check that affects only Candidate review, and its message (section 3).
- **Saved names:** P1-M43 will plan changes to `ai.activity.open` (to `activities.open`) and `status_line.review_ready` (to `status_line.paragraph_review_ready`). All other saved names stay. The P1-M43 plan needs its own approval before any data changes.

## Owner review (F06)

On 2026-11-30, the owner:

- **Approved M41** and accepted the gaps listed in the [evidence](milestone-41-consistency-cleanup-evidence.md#built-app-f03).
- **Asked for the version message to be visible** beside Review candidate when it is off, because its tooltip may not appear. This goes beyond A07. The owner approved the result the same day, without a check in the running app.
- **Asked for a separate plan** to check the API and design names in the architecture docs against the code and the owner's decisions. It starts after M41 and needs its own approval.
