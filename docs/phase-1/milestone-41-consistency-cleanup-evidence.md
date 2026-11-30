# P1-M41: Consistency cleanup evidence

Status: Active

Evidence for the [P1-M41 checklist](milestone-41-consistency-cleanup-overview.md#completion-checklist). It records what was run and checked; the checklist shows which items are done.

## Start (R02, 2026-11-30)

The owner approved implementation with the goal "Complete M41". This did not replace the owner reviews (A07 and F06) or approve merging or pushing. Work is on the `m41-consistency-cleanup` branch, from `18b1572`, which adds only docs to `3e3a28a`. There were no code changes. The P1-M42 plan was uncommitted, and its implementation had not started.

## Baseline (A01, 2026-11-30)

Measured at `18b1572`, with no code changes. The uncommitted M42 docs were present.

| Check                        | Result                                                                                                                           |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `scripts/gate.sh`            | G01 to G07 pass; each exit code is 0                                                                                             |
| Rust tests, default features | 911 tests in 29 groups, including doc tests: 894 passed, 17 ignored, 0 failed                                                    |
| Rust tests, `scaffold-smoke` | Same 911 tests: 894 passed, 17 ignored, 0 failed. Clippy passes; it checked `diary-client`, `diary-api` and `diary-server` again |
| Vitest                       | 559 passed in 73 files, 0 failed, 0 pending                                                                                      |

The `scaffold-smoke` commands, run from `src-tauri`, were `cargo clippy --features scaffold-smoke --all-targets -- -D warnings` and `cargo test --features scaffold-smoke`.

Two points matter when comparing with later runs:

- **Rust:** the `scaffold-smoke` log adds up to 912 results in 30 groups. `hostile_proxy_environment_cannot_redirect_loopback_handshake` runs `real_handshake_is_authenticated_and_bound_to_discovery` again in a child process, and its result (1 passed, 99 filtered out) is in the same log. It is not an extra test or a retry. Compare test names for each binary, because some names appear in more than one binary.
- **Vitest:** use the 559 results from the JSON reporter, not `npx vitest list`. The list has 522 lines because it shows each parameterized test once, as a template. The run has 49 expanded names for 12 templates, a difference of 37. Some full names repeat, so compare names and how often each appears in each file.

The test lists, logs and JSON file are in the session's scratchpad and are not committed.

## Corrections to the plan (2026-11-30)

- **Boundary tests (F16):** the plan said nothing tests the client boundaries. That was wrong: `scripts/frontend-boundaries.mjs` and `tests/frontend-boundaries.test.js` do. F16, C03 and the work plan are corrected.
- **Silent test filter:** the proxy test above names the handshake test as text (`bridge::tests::real_handshake_is_authenticated_and_bound_to_discovery`). If that path changes, the filter matches no tests, the child process still succeeds, and the proxy test checks nothing. B05 fixes this. A similar filter in `coordination/tests.rs` is not silent: its parent test times out and fails.
- **Boundary rules tied to paths:** `frontend-boundaries.mjs` also names files and folders as text. A rule whose path no longer exists stops checking anything, so C03 checks that those paths exist.
- **Saved name:** `review_accept` (`KIND_REVIEW`) is stored in SQLite as an operation kind and used in recovery. M41 may rename the Rust constant, but not its value.

## Document audit (A02, 2026-11-30)

The UX docs and `user-guide.md`, `product-behavior.md`, `README.md`, `ai-job-experience.md`, `editing-and-agents.md`, `paragraph-review.md`, `keyboard-shortcuts.md` and `user-settings.md` were read. The other architecture docs were searched for UX terms and the matches checked; they were not read in full. Stage E checks their paths and module details.

| Conflict                                                                                  | Settled by                                                  | Fix                                                                                                |
| ----------------------------------------------------------------------------------------- | ----------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| Activities was called a modal or a dialog                                                 | M40 B08 and B09; `ActivitiesWindow.tsx`                     | It is a window, with a panel as fallback. Task details is still modal.                             |
| Docs said another AI request is refused as busy                                           | M38; `Coordinator::admit` and `start_next`                  | Requests queue. AI Chat and Paragraph Review go first, and a full queue refuses new work.          |
| Candidate review was called Paragraph review, "outgoing paragraph review" or Draft review | Q3; only Candidate review pauses editing                    | Named Candidate review                                                                             |
| Draft and Entry were used for the saved file                                              | Q1                                                          | Authentic diary. The tab and editor view names stay.                                               |
| The user guide said to save snippets from a "Source tab"                                  | There is no such Explorer tab; snippets open in Editor tabs | Editor tab                                                                                         |
| `product-behavior.md` called its contents planned                                         | The features are implemented                                | Links to the phase plan for status (part of F8)                                                    |
| `keyboard-shortcuts.md` listed 12 of the 16 actions                                       | `registry.json`                                             | All 16 listed; checked against the registry                                                        |
| The `user_settings.json` example had three of the five sections                           | `SECTIONS` in `user_settings.rs`                            | All five shown                                                                                     |
| `ux-terms.md` had code names for labels with no code, repeated entries and behavior rules | Code search (F5); the document ownership rules (F7)         | Code names only for concepts in the code. Behavior stays in the UX, product and architecture docs. |

- **Dated text is unchanged.** Status notes such as "P1-M21 status" in the architecture docs still describe how things worked when written.
- **Removed from the terms:** the implementation map. E01 adds the current folder list to `architecture.md`.
- **Links:** headings that other docs link to were kept, including "Candidate style terms" and "Paragraph alignment and review". A one-off check of links from current docs, plus section links from the archive to the UX and architecture docs, found only F11 and three placeholder links, which are not errors. E03 adds a permanent check.

## Names that need care (A04 to A06, 2026-11-30)

- A search of the app's syntax tree found text that a line search missed, including text in the Export dialogs and Illustrated photo candidates. The Export dialogs also handle Illustrated diaries, so some of their text depends on what is being exported.
- The packaged-app smoke test uses the accessible name "Server connection status", so both must change together. The gate does not run that test.
- `review_active` is also written to logs, so it stays.
- Nothing in the app uses `ProtocolVersion` in `diary-domain`; only its own test does. B04 decides whether to remove it.

## Stage B: Rust (2026-11-30)

### Changes

- **B01:** `diary-application/src/lib.rs` now only lists modules. Job coordination, its limits and its `Error` type moved to `jobs.rs`, and reload and startup types moved to `config.rs`. A comparison of every non-blank line found no lost code; only one doc comment link changed. Event replay stays with `Coordinator`, because moving it would expose private session data.
- **B02:** `authentic_fs` became `durable_fs`, and the approved Candidate review names were applied. The rename script changed only whole names, not quoted text. A before-and-after comparison of all quoted text in the Rust code found no changes, so saved values and routes stayed the same. Reading the diff found one comment where the script had confused the two reviews; it and the other affected comments were fixed. `review_progress` in `chats.rs` belongs to Paragraph Review, so it is now `paragraph_review_progress`. Tauri commands and routes wait for stage D.
- **B03:** in `diary-infrastructure`, a private `hex` module replaces the three `hex` functions, the inline copies in non-test code, two identical SHA-256 functions and three identical format checks. A new test fixes their output, because these values are saved.
- **B04:** the review searched every Rust crate for public items with no other use in non-test code, and for stale comments. It also looked at how eight of the largest files are organized; it did not read every line.
  - Removed `ProtocolVersion` and its only test, because nothing else used it.
  - Moved the event stream from `diary-api/src/jobs.rs` to `events.rs`.
  - The server's status and session responses now use the `jobs` constants. All eight values are unchanged.
  - Removed milestone numbers and decision labels from Rust and script comments. One comment wrongly said that only chat could start an AI run; it is corrected.
- **B05:** the proxy test now requires its child process to run exactly one test. With a filter that matches nothing, it fails with "running 0 tests"; with the correct filter, it passes. The test file was restored with the same SHA-256.

### Kept as they are

- **Other hex checks:** some also accept uppercase, so merging them would change what the app accepts.
- **Other hex code:** `diary-api` and the Tauri client cannot depend on `diary-infrastructure`. Two tests keep their own copies so that they can catch mistakes in the shared code.
- **Test-only helpers:** for example, `recover_trash` calls `recover_trash_with_proof`, which the Trash service uses for recovery. The fake Notion server and the functions that cause test failures also stay.
- **Large files with one job:** these include the Trash service, source writes, image engine, configuration and server startup. The fixture READMEs also keep their milestone numbers, because they record how the test data was captured.

### Results

Clippy passes with `-D warnings`, with and without `scaffold-smoke`.

| Check                                                                                                                                                              | Result                                                                                                                         |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------ |
| Rust tests after B01 and B05, default and `scaffold-smoke`                                                                                                         | 894 passed, 17 ignored, 0 failed in each                                                                                       |
| Rust tests at the end of stage B, default and `scaffold-smoke`                                                                                                     | 894 passed, 17 ignored, 0 failed in each                                                                                       |
| Architecture, boundary and native-smoke checks in Vitest                                                                                                           | 16 passed                                                                                                                      |
| Python script tests                                                                                                                                                | 30 passed                                                                                                                      |
| Synthetic smokes: server, Authentic, Candidate review, imports, export, agent, image engines, Illustrated, Illustrated Notion (fake server) and Trash (both modes) | All passed. The test runner reported exit code 0 for all 15 stage B runs; the logs show success but do not include exit codes. |

There are still 911 Rust tests. `hex::tests::stored_text_forms_are_fixed` was added, and `incompatible_peers_cannot_pass_handshake` was removed with `ProtocolVersion`. The job tests moved from `tests::` to `jobs::tests::`, the Candidate review tests moved with their modules, and `queued_generation_rejects_a_new_draft_review_without_another_agent_call` now says `candidate_review` instead of `draft_review`.

## Stage C: TypeScript client (2026-11-30)

### Changes

- **C01:** `jobs.ts`, `session-budget.ts`, `source-time.ts` and `illustrated-entry.ts` now hold the shared code. Types in `bridge.ts` for Authentic, agent profiles and AI Chat moved to those features. Parsing moved from the application to `src/adapters`; no application code called it. Comparing every top-level code block before and after (600 and 601) found nothing lost. The extra one is a small new type, and the other differences are planned type changes and opening comments for new files.
- **C02:** `composition.ts` supplies the Paragraph Review and photo adapters. The editor uses a `PhotoLoader` type, and the photo adapter's limits and cleanup are unchanged. Tests that render `App` use the same setup as the app.
- **C03:** there are no import loops between files or feature folders, including type-only imports. The boundary checker also covers layers, unresolved imports, the exact feature imports allowed and rules that name missing paths. Each new rule has a test that breaks it on purpose. Several older tests accepted any error, so a newer rule could hide a broken one; they now expect their own rule's error.
- **C04:** `response-checks.ts` holds the two checks whose rules were identical: "is this an object?" (seven copies) and the list limit (three copies). Each parser keeps its own error message. The same 10 tests, confirmed by their hash (`93802965…`), passed before and after the change. Text, ID, date and number checks have different rules, so they stay separate. `bool` and `choice` had only two copies each.
- **C05:** TypeScript's rename tool made 27 renames, and 25 files moved. The CSS classes, toolbar icon and its drawing script, and the boundary rules were updated too. The shared `review` controller is now `candidateReview`. No old names from the rename map remain in the code.
- **C06:** every approved row matched the current text the expected number of times before it changed. No other visible text was changed on purpose. The packaged-app smoke script uses the new "Connection status" name.
- **C07:** the review searched every client folder for unused exports, milestone references and stale comments. It did not read every line. Removed as unused: `authentic-editor.ts`, `scratch-editor.ts` and `EXPORT_MESSAGE`. Comments that named milestones or decision labels were rewritten. Exports used only as types for public functions, or only within their own file, stay.

### Differences from the approved rename list

- `tests/review-editor.test.ts` keeps its name, because it tests both review features.
- `tests/review-progress.test.ts` tests Paragraph Review, so it is now `paragraph-review-progress.test.ts`.
- `saveQueue.test.ts` is now `save-queue.test.ts`, to match the file it tests.

### Tests

- **Tests that would have checked nothing:** two tests confirm there is no "Open Paragraph review" button. After the text change they would always have passed, so they now look for "Paragraph Review". A search of similar tests found no others affected by the text changes.
- **Types in tests:** `tsconfig.json` covers only `src`, so a separate check included the tests. It found one test still using the old `review` controller name, which is fixed. There were 68 type errors before stage C, and there are 68 now; they were there already and were not changed.
- **Removed tests:** the `scratch-editor.ts` test ("dedicated editor disposes its DOM without writing files") was removed with that unused file. With the `ProtocolVersion` test from stage B, two tests have been removed, both for unused code.
- **Added tests:** six boundary tests and ten parser tests. Changed expectations use the approved text, the new names and the exact boundary errors.
- **Not checked yet:** the new text, accessible names and styles in the built app (F03).

### Results

| Check                                | Result                                                              |
| ------------------------------------ | ------------------------------------------------------------------- |
| `scripts/gate.sh`                    | G01 to G07 pass; each exit code is 0                                |
| Vitest                               | 574 passed in 74 files: 559 at the baseline, 16 added and 1 removed |
| Rust tests (gate)                    | 894 passed, 17 ignored, 0 failed                                    |
| `scaffold-smoke` Clippy              | Passes                                                              |
| Production frontend build            | Passes, with one warning about file size                            |
| TypeScript check including the tests | The same 68 errors as before stage C                                |

The first full run after the text changes had one failure: a test expected part of the old text ("Draft changed"). The test was updated; the app already showed the approved text. After the final gate, one code comment was corrected. Formatting, ESLint and TypeScript were then checked again.
