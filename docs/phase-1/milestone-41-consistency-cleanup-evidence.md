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

| Check                                                                                                                                                              | Result                                                                  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------- |
| Rust tests after B01 and B05, default and `scaffold-smoke`                                                                                                         | 894 passed, 17 ignored, 0 failed in each                                |
| Rust tests at the end of stage B, default and `scaffold-smoke`                                                                                                     | 894 passed, 17 ignored, 0 failed in each                                |
| Architecture, boundary and native-smoke checks in Vitest                                                                                                           | 16 passed                                                               |
| Python script tests                                                                                                                                                | 30 passed                                                               |
| Synthetic smokes: server, Authentic, Candidate review, imports, export, agent, image engines, Illustrated, Illustrated Notion (fake server) and Trash (both modes) | All passed. Each log shows success; the logs do not include exit codes. |

There are still 911 Rust tests. `hex::tests::stored_text_forms_are_fixed` was added, and `incompatible_peers_cannot_pass_handshake` was removed with `ProtocolVersion`. The job tests moved from `tests::` to `jobs::tests::`, the Candidate review tests moved with their modules, and `queued_generation_rejects_a_new_draft_review_without_another_agent_call` now says `candidate_review` instead of `draft_review`.
