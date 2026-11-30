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
