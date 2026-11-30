# P1-M41: Consistency cleanup evidence

Status: Done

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

## Stage D: names shared between processes (2026-11-30)

### Changes

- **D01:** the server's status now lists `candidate_review`; `api_version` and `api_minor` are unchanged. The app checks for it on each connection, before it opens the event stream, and again when the status is refreshed. Without it, Review candidate is off and shows the approved message. Starting a review checks before and after saving pending edits. If the app reconnects to a server without it, an open review closes without calling the missing routes. If a decision is still being sent, the review closes after that finishes.
- **Problems found in the first test run:** Vitest had nine failures. One was an app bug: ending a review that was already closing reported "busy" and could block navigation. It now waits for the close to finish. The other eight were test setup problems: one new file did not set its browser environment, and an existing stand-in did not have the new method, which caused seven failures. One run also reported an unhandled error in the connection tests; it did not appear again after the fixes.
- **D02:** the routes, Tauri commands and bridge methods have the approved names, as do the permissions, command lists, tests, smoke scripts and API docs. Access is unchanged. The first rename missed the full `/api/v1/reviews` paths, and the search for leftovers used the same pattern, so it missed them too. A plain-text search found them. Now only the old-route test and the M41 plans use the old path. `endReview` in `generation/navigation.ts` is a callback, not the bridge method, so it keeps its name.
- **D03:** compared with `3e3a28a`, there are no changes to `registry.json`, the eight SQL migrations, the prompts, the example config or `user_settings.rs`. All quoted text in non-test Rust files was compared too. The differences are the approved API names and capability, code and test text from the stage B `hex` change, and strings from the removed `ProtocolVersion` test. Five sample saved names, including `review_accept`, appear as often as before. Saved-data tests in the client pass. Stage D did not change the infrastructure crate; F05 runs its tests again.

### Version combinations

In stage D, no old build was run, so the tests stood in for one. F03 later tried the new app with a server built from `3e3a28a`.

| App | Server | Evidence                                                                                                                                                                                                                        |
| --- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| New | New    | Controller, bridge and API tests, and the Candidate review smoke                                                                                                                                                                |
| New | Old    | Tests without the capability cover the button and message, starting, reconnecting, an uncertain decision and a decision still being sent. No Candidate review route is called after the change.                                 |
| Old | New    | Both status checks accept names they do not know. Their rules have not changed since `3e3a28a`. The old route returns 404 `not_found` and starts no review. Before the rename, this test failed because the route returned 201. |
| Old | Old    | Not changed by M41, so not run                                                                                                                                                                                                  |

### Results

| Check                                           | Result                                                                              |
| ----------------------------------------------- | ----------------------------------------------------------------------------------- |
| `diary-api` tests                               | 118 passed, 0 ignored, 0 failed                                                     |
| `diary-client` tests                            | 101 passed, 0 ignored, 0 failed                                                     |
| Vitest                                          | 584 passed in 75 files: the 574 from stage C and 10 new tests                       |
| Clippy, default features                        | Passes                                                                              |
| Synthetic smokes: Candidate review and AI Agent | Both pass. Each script built its own server and fake AI command line before it ran. |

There are three new Rust tests: one for the status response, one for unknown capability names and one for the old route.

## Stage E: other docs (2026-11-30)

### Changes

- **E01:** `architecture.md` describes the current modules, including `composition.ts`, and names the tests that check its import rules. `product-behavior.md` was fixed in stage A. `docs/README.md` is a short index grouped by purpose. Before it was shortened, a check listed the archived docs that the phase plan does not lead to, directly or through other archived docs. There were 11: the index links to five, and to the README for the other six, which are old prompt templates.
- **Paths and names:** file paths written as code in the top-level docs (except `decisions.md`), architecture docs, `README.md`, `AGENTS.md` and prompt README were checked. The check found no incorrect source path. The Candidate review section in `editing-and-agents.md` still used two old module names, one old type name and one old method name from before stage B. They are fixed.
- **E02:** `git mv` moved 16 files to the archive: the M26, M27, M28, M37, M39 and M40 plans, and the two Notion plans and their specs. A script used the Markdown parser's link positions to update links to and from them, and found none that were already broken. In the moved files, only links and status lines changed: M26 and M27 now say `Done`, and the Notion plans and specs say `Archived`. The story doodle prompt now has a status, a summary and an index entry.
- **E03:** `scripts/docs-check.mjs` and `tests/docs.test.js` check local links, heading anchors and index entries with `@lezer/markdown`, which the project already used. The check covers Markdown and HTML links, and reports unquoted HTML links and undefined link labels. It ignores code, does not check links inside archived files, and does check links from current docs to them. File names must match in letter case, which macOS does not require. Links into a Git submodule are checked only when it is checked out. This was added after a check of the staged files, without submodules, reported ten working research links as broken. The indexing rule in `development-process.md` is updated.
- **F11:** the changelog now links to the M37 owner decisions.

### Proof

Before the fixes, the check of the real docs failed with three reports: the F11 anchor, the missing index entry for the story doodle prompt, and the HTML image in `README.md`. The first two were real problems. The check now follows HTML links, so the image passes. A separate test has a broken link, two broken anchors in the same file, a broken anchor into the archive and a missing index entry, and expects each to be reported. All six docs tests pass, as do the architecture and boundary tests (25 in total).

### Not changed

Some API and design names in the architecture docs do not match the code, such as `generate_candidates` (the command is `start_generation`), `get_transient_result`, `agent_delta` and `AuthenticId`. The 19 that were checked were not in the code at `3e3a28a` either, so M41 did not cause this. E01 covers module tables and paths, not these contracts. Updating them means deciding, for each one, whether the design or the code is right. This is for the owner to decide (F06).

## Stage F: proof (2026-11-30)

Run on the code at `8328c15`. Uncommitted doc changes for later milestones (M44 and M48) were present. They are not part of M41.

### Tests compared with A01 (F01)

The comparison used each Rust test's binary and name, and each Vitest test's file and full name, counting repeats.

| Tests  | Before         | Now            | Difference                                                                                                    |
| ------ | -------------- | -------------- | ------------------------------------------------------------------------------------------------------------- |
| Rust   | 911            | 914            | 4 added; 1 removed with the unused `ProtocolVersion`. The list is the same with `scaffold-smoke`.             |
| Vitest | 559 (73 files) | 590 (76 files) | 32 added: 10 version-check, 10 parser, 6 boundary and 6 docs tests. 1 removed with the unused scratch editor. |

Every other name missing from the new lists is a rename: modules, test files, Candidate review and Paragraph Review group names, and milestone labels removed from names. No skipped tests or lint suppressions were added. Changed expectations use the approved text and names, and the exact boundary errors (see stage C).

### Results (F02 and F05)

| Check                                           | Result                                                                                                                                                                                                                                                               |
| ----------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `scripts/gate.sh`                               | G01 to G07 pass; each exit code is 0                                                                                                                                                                                                                                 |
| Rust tests, default (gate) and `scaffold-smoke` | 897 passed, 17 ignored, 0 failed in each. The totals come from the logs, because the test runner's report gave the wrong ignored count.                                                                                                                              |
| `scaffold-smoke` Clippy                         | Passes                                                                                                                                                                                                                                                               |
| Vitest                                          | 590 passed in 76 files, with no unhandled errors                                                                                                                                                                                                                     |
| Python script tests                             | 30 passed                                                                                                                                                                                                                                                            |
| Synthetic smokes (11 runs)                      | Server, Authentic, Candidate review, imports, export, AI Agent, image engines, Illustrated, Illustrated Notion (fake server), and Trash (both modes). Each log shows success, and the test runner reported exit code 0 for each; the logs do not include exit codes. |

Not run: live-provider and live-Notion scripts, which need separate approval; Qwen live tests, which are exempt; and producer smokes, which are not in the M41 plan. The packaged-app checks are part of F03.

### Final review (F04)

This was the author's own review, with no separate reviewer. It used the reviews of each stage, a full read of the stage D changes outside the tests, and searches of the whole change since `3e3a28a`.

- **Behavior:** the planned change is the version check. Stage B also made the proxy test stricter, which does not affect the app. Dependencies are unchanged; the one `Cargo.toml` change is a comment.
- **Saved names:** unchanged (D03).
- **Old names:** a search for the main old names in the code and current docs found none. The old API route is used only in the test that checks it is gone.

The [M64 ledger](milestone-64-release-evidence.md#p1-m41-evidence-impact-2026-11-30) lists the evidence to refresh once, after the milestones scheduled before M64 closes (see the [phase plan](phase-1.md)).

### Built app (F03)

The owner approved the packaged smoke, and asked the agent to check the running app. Both used only made-up data.

- **Builds and CSS:** the debug app and server build with and without `scaffold-smoke`. After applying the three planned class prefix changes to the `3e3a28a` stylesheet, it matches the current one exactly, ignoring comments and spacing. None of the 13 new class names appeared in the old client code.
- **Packaged smoke (`make smoke`):** passes with exit code 0. It covers app and server communication, sessions, real typing in the editor, and closing the window. Nothing was left running.

For the remaining checks, the ordinary debug app ran with the fake AI Agent, a temporary workspace and a temporary home folder. The app's settings were saved there, and the owner's real settings file had the same hash before and after. Controls were read and pressed through macOS Accessibility, and key presses were sent only to the app.

| Area                  | What was seen                                                                                                                                                                                                                                                                                                                                                                                                |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Activities            | The toolbar button and Shift+Command+A open it in its own window, with focus on Close Activities. Escape and the Close button close it. After Tab moved focus to a toolbar button, opening it with the shortcut and pressing Escape returned focus to that button.                                                                                                                                           |
| Explorer and Settings | All five Explorer tabs open. Every Settings section was opened, though Status only after a partial name match. Go back closes Settings. The AI Agent check reports ready.                                                                                                                                                                                                                                    |
| Accessible names (F6) | All five new names are present: Settings sidebar, Connection status, Server configuration, Current situation and Move to Trash.                                                                                                                                                                                                                                                                              |
| Trash Recovery        | Opens with focus on Close Trash Recovery. Escape returns focus to its toolbar button. The list was empty, and no recovery was run in the app.                                                                                                                                                                                                                                                                |
| Candidate review      | Starting it pauses editing and saves nothing. Accept saved exactly the suggested text as revision 1. End review resumes editing. In a screenshot of a second review, the margin marker, removed and added text, and button styles display correctly.                                                                                                                                                         |
| Paragraph Review      | With the caret in a paragraph, it shows its own suggestion with Accept and Reject. Accept was saved as revision 2. The chat label says "Authentic on 2026-11-30".                                                                                                                                                                                                                                            |
| New app, old server   | The server was built from `3e3a28a`. With a review open, the test server was stopped and the old one was started on the same workspace. The app reconnected, closed the review, showed the approved message and reloaded the saved text. The saved file did not change. New candidates were generated. Review candidate was off and gave the approved message as its help text, and pressing it did nothing. |
| Closing               | Closing the window quit the app and left the server running, as designed. The test server was then stopped.                                                                                                                                                                                                                                                                                                  |

**Gaps:**

- The tooltip on the turned-off Review candidate button was not seen by pointing at it, and WebKit may not show tooltips on disabled buttons. The owner asked for the reason to be visible as well (see below). That text has not been checked in the running app.
- Reject, Dismiss in Activities, moving a file to Trash and VoiceOver speech were not checked in the running app.
- The inline Activities panel appears only if its window cannot open. Only automated tests cover it.
- An old app with the new server was not run. The tests in stage D cover it.
- The Paragraph Review toolbar icon looks very small. M41 did not change the image, so it was left alone.
- After Paragraph Review changed the saved text, Review candidate stayed on for an earlier candidate. That button was not pressed. The server's `stale_baseline` check should refuse such a review, and automated tests cover that check.

### Visible reason (after F06, 2026-11-30)

After the F03 checks, the owner asked for the version message to be visible. The approved message now appears beside Review candidate when the server does not support Candidate review, and it is linked to the button for screen readers. It is hidden while Review controls shows the same message. The tooltip is unchanged, and there is no CSS change.

The test for this first failed because the text was not on screen, and passes now. The full gate was run again after the change: G01 to G07 pass, with 590 Vitest tests in 76 files, and 897 Rust tests passed and 17 ignored. The existing test was extended, so the totals are unchanged. `scaffold-smoke`, the synthetic smokes and the packaged smoke were not run again, because only the Candidate tab's display and its test changed.
