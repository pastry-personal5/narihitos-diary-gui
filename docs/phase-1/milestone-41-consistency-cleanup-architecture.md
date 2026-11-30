# P1-M41: Consistency cleanup work plan

Status: Active

Approach, document ownership, rename rules, target boundaries and order of work for the [P1-M41 overview](milestone-41-consistency-cleanup-overview.md). App behavior does not change, apart from the text, accessible names and version check approved in A07.

## Approaches considered

1. **Terms first, then one area at a time (chosen, Q9).** Settle the docs and terms, then clean up Rust, the client and shared names in small steps. Each name changes once, and each step can be tested on its own. Docs and code disagree for a short time between stages.
2. **One feature at a time.** Change the docs, Rust and client for Activities, then for review, and so on. Each feature is consistent sooner, but shared files such as `bridge.ts` and `events.ts` change repeatedly, and early features may use terms that later change.
3. **One large rename and restructure.** This has the shortest mixed state, but moves hide behavior changes, failures are hard to trace, and it is hard to revert in part. Rejected.

## Rules

- Within a stage, move first, rename second and clean up third. Each step builds and passes its tests before the next starts. Make one local commit per stage, on an M41 branch, after the stage's tests pass (Q12).
- Keep the steps separate for review even though they share a commit. Review each move with `git diff --color-moved` (include new files) and save that diff as evidence. Stage the reviewed step, so `git diff` shows only the next one. Review the whole stage with `git diff --cached` before committing. If a problem appears later, use these saved diffs to find it, because the commit can only be reverted as a whole stage.
- Keep error handling, validation, limits, cancellation and the order of effects in any code that moves or merges. The same name does not mean the same behavior (F17).
- Update callers, tests, fixtures, scripts, permissions, assets and current docs in the same step as a rename. Leave no aliases, re-exports or compatibility wrappers for old names.
- Some names are written as text: the test filters in `bridge/tests.rs` and `coordination/tests.rs`, the paths in `frontend-boundaries.mjs` and the architecture tests, and the icon name in `scripts/draw-toolbar-icons.py`. Include these in every rename search. Fix the proxy test filter (B05) before renaming anything it depends on.
- Search for each old and new name before renaming, and review every replacement. Do not bulk-replace words such as `review`, `source`, `draft`, `entry` or `agent`: they have several valid meanings.
- Add no generic `utils` or `common` folder, and no interface just to hide an import. Prefer moving code to its owner or deleting it.
- Delete code only after checking its uses in code, tests, features (`scaffold-smoke`), scripts and dynamic lookups.
- If the code and a decision disagree, or a cleanup would change behavior, stop and ask.

## Document ownership

Each fact belongs in one document. Other documents link to it, or give only the short context a reader needs.

| Document                              | Owns                                                             | Does not own                    |
| ------------------------------------- | ---------------------------------------------------------------- | ------------------------------- |
| `product-behavior.md`                 | What the product does and does not do                            | Layout, controls, internals     |
| `ux-terms.md`                         | Visible terms, their meaning, casing and code names where needed | Behavior rules, sizes, history  |
| `ux-information-architecture.md`      | Where things are: windows, regions and how to reach them         | Interaction and visual details  |
| `ux-gui.md`                           | Interaction, states, focus, messages and visual rules            | Server contracts, module layout |
| `architecture.md` and `architecture/` | Internal contracts, limits and module ownership                  | Copies of UI rules              |
| `user-guide.md`, `README.md`          | Instructions for users, in the canonical terms                   | Internal or design rules        |
| `decisions.md`, changelog             | Dated decisions and what replaced them                           | The current specification       |

When they disagree, use the latest owner decision. If no decision covers the point, the code shows current behavior, but the code alone does not prove that behavior was intended. Ask when intent is unclear.

In `ux-terms.md`, keep a code-facing name only where a code concept represents the term. Controls that exist only as labels need a visible name, not an invented identifier. Where a concept and a Settings category share a name, describe both in one entry. Technical names such as the `agent` lane (shown as "AI"), transcript role `assistant`, `locale` and `profile` stay, and the terms list explains any that could be confused with a visible term.

## Rename tiers

| Tier | Names                                                                                                                                                                                                                                                    | Rule                                                                                                                                                                                       |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1    | Internal: modules, files, types, functions, variables, CSS classes, app-owned assets and test files                                                                                                                                                      | Rename freely (O3) when the new name is clearer or matches a settled term.                                                                                                                 |
| 2    | Between processes, not saved: HTTP routes and fields, Tauri commands and fields, event names, job kinds and lanes                                                                                                                                        | Rename to match settled terms or fix unclear names (O3); Q7 covers candidate review. Leave names that are already clear. Change both sides, permissions, tests, scripts and docs together. |
| 3    | Saved or used outside the app: action IDs, user settings and YAML keys, SQLite names and stored values, diary and metadata formats, Notion and iCloud data, prompt and style IDs, stored operation kinds (such as `review_accept`), error codes and logs | Do not change in M41. A06 lists the candidates, and the owner approves each one for M43. Formats set by other apps stay.                                                                   |

A name in more than one tier follows the strictest. For example, a Tier 2 field whose value is also stored is Tier 3. A04 checks where a value is stored before assigning its tier. The server and client are separate processes, so a Tier 2 rename can break an old client connected to a new server, or the reverse. Q7 requires a version check before any Tier 2 rename. A05 designs it, the owner approves it in A07, and D01 builds and tests it. Old builds cannot gain new messages, so A05 must say what each side of a mismatch can actually show. If the check would block anything beyond Candidate review, show the owner that effect in A07.

## Rename map

The [owner review](milestone-41-consistency-cleanup-review.md#2-renames) completes this list with the remaining Candidate review and API names. Both need owner approval (A07) before any code is renamed.

| Current                                                                                                                          | Proposed                                                                                 | Tier | Reason                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- | ---- | ------------------------------------------------------------------------------------------- |
| `src/application/ai-activities/`                                                                                                 | `src/application/activities/`                                                            | 1    | Holds every job kind, not only AI                                                           |
| `src/components/ai-activities/`                                                                                                  | `src/components/activities/`                                                             | 1    | Same                                                                                        |
| `AIActivitiesStore`, `AIActivitiesState`                                                                                         | `ActivitiesStore`, `ActivitiesState`                                                     | 1    | Same                                                                                        |
| `AIActivitiesRuntime`, `AIActivityRecord`                                                                                        | `ActivitiesRuntime`, `ActivityRecord`                                                    | 1    | Same                                                                                        |
| `AIActivitiesDialog`                                                                                                             | `ActivitiesPanel`                                                                        | 1    | Content of the native window or the inline fallback; not a modal dialog                     |
| `AIActivityDetails`                                                                                                              | `ActivityList`                                                                           | 1    | Shows the job rows; avoids confusion with the `ActivityDetail` type                         |
| `AIActivityFeedback`                                                                                                             | `ActivityFeedback`                                                                       | 1    | Not limited to AI                                                                           |
| `AIActivityStatus`                                                                                                               | `StatusLineActivity`                                                                     | 1    | Activity part of the Status line; its CSS is already `status-line-activity`                 |
| `.ai-activities-*`, `.ai-activity-*`, `ai-activities.png`                                                                        | `.activities-*`, `.activity-*`, `activities.png`                                         | 1    | Match the new names; A04 checks for clashing CSS selectors first                            |
| Term code name `aiActivity`                                                                                                      | `activities`                                                                             | 1    | Only in the docs; it is not the action ID                                                   |
| `src/application/review/`                                                                                                        | `src/application/candidate-review/`                                                      | 1    | Candidate workflow (Q3)                                                                     |
| `ReviewController`, `ReviewState`, `useReview`                                                                                   | `CandidateReviewController` and matching names                                           | 1    | Same; A04 decides on the other review types one by one                                      |
| `components/paragraph-review/ReviewControls`, `useReview`                                                                        | `components/candidate-review/`                                                           | 1    | Only `ParagraphReviewButton` belongs to the caret workflow                                  |
| `src/editor/review-extension.ts`                                                                                                 | `candidate-review-extension.ts`                                                          | 1    | Only Candidate review uses it. `paragraph-review.ts` belongs to Paragraph Review and stays. |
| `saveQueue.ts`, `sourceAdvice.ts`                                                                                                | `save-queue.ts`, `source-advice.ts`                                                      | 1    | Other application files use kebab-case                                                      |
| `navigation/budget.ts`                                                                                                           | `application/session-budget.ts`                                                          | 1    | Used across the client                                                                      |
| `diary-infrastructure::authentic_fs`                                                                                             | `durable_fs`                                                                             | 1    | Durable file operations shared by Authentic, Illustrated and source writes                  |
| `ParagraphReviewController`, server `ParagraphReview` kind                                                                       | Keep                                                                                     | -    | Already correct for the caret workflow                                                      |
| Candidate-review modules in `diary-domain`, `diary-application`, `diary-api` and the Tauri bridge, and `scripts/smoke/review.py` | `candidate_review` modules and `candidate-review.py` (A04 checks each item and its uses) | 1    | Same workflow as the client (Q3)                                                            |
| `/api/v1/reviews`, `start_review`, `decide_review`, `end_review` and matching bridge methods                                     | `/api/v1/candidate-reviews`, `start_candidate_review` and matching names (Q7)            | 2    | Used for candidate review; the caret workflow uses chat                                     |
| `locale`, `profile`, `source` and the `agent` lane                                                                               | Keep                                                                                     | -    | Technical terms with a distinct meaning; A04 checks for uses that don't match it            |
| `ai.activity.open`, `review_ready`, `writing_locale`                                                                             | Keep                                                                                     | 3    | Unchanged in M41; listed in A06 for M43 (Q2)                                                |

Visible text changes are listed separately in A04: current text, new text, where it appears, the tests and docs it affects, and the decision that allows it.

## Target Rust boundaries

The crates and their dependency directions stay as they are. Crate and module names change only through the rename map.

- `diary-application/src/lib.rs` becomes the module list plus crate-wide items with no clearer owner:
  - `jobs`: `JobState`, `JobKind`, `Lane`, `JobOrigin`, `Job`, `Admission`, `Limits` and `Coordinator`.
  - `jobs/events`: `EventKind`, `Event`, `Replay` and replay storage, if they separate cleanly from `Coordinator`. If splitting them would expose private coordinator state, keep them in `jobs`.
  - `config` or `status`, whichever A04 shows fits best: the reload and startup availability types, if each group has one clear owner.
  - Crate-wide `Error` and limits stay at the root unless only one module uses them. Callers use the new paths, with no re-exports of the old ones.
- `diary-infrastructure`: rename `authentic_fs` to `durable_fs`. Keep its symlink checks, permissions, atomic replacement and `F_FULLFSYNC` calls exactly as they are. Put one `hex` function in a small, clearly named private module.
- `diary-api`: routes parse requests and map responses. `illustrated.rs`, `jobs.rs` and `exports.rs` are candidates for review. Move use-case rules to `diary-application` only when that needs no transport types. Otherwise split route and worker code inside the crate, or record why it stays together.
- Tauri client: commands stay thin, bridge modules validate data, and the server owns domain work. Keep the exact list of commands and permissions unless an approved Tier 2 rename changes it.

Other large files, such as the trash service, image engines, the Notion adapter and source writes, are reviewed for responsibility. Their size alone is not a reason to split them. Candidate, snapshot and recovery code keeps its transaction and lock boundaries.

## Target client boundaries

```text
main.tsx (composition) -> components, adapters, editor, application
components             -> application, editor; never adapters
adapters, editor       -> application
application            -> application only
```

`useAppControllers.ts` also imports the editor and creates `CodeMirrorBuffers`. That is allowed above. Move it to composition only if it makes ownership simpler, without changing when controllers are created or cleaned up, including under React StrictMode.

Three editor files import `adapters/illustrated-photos.ts`, which the diagram does not allow. In C02, trace what they use. Define a small photo-loading interface in `application/illustrated/` and supply the adapter from composition, or move the module to its real owner if it does no adapter work. Either way, keep the budget accounting, loading on demand, retry and release of photo URLs.

Changes inside `src/application`:

- **Contracts:** move shared DTO types out of `bridge.ts` to the feature that owns them, or to a small module for one concept, such as jobs. `bridge.ts` then combines the feature interfaces, and contract files no longer import it. This breaks the type cycle in F13.
- **Jobs:** one jobs contract module owns job identity, kinds, lanes, snapshots and progress types. It does not depend on Activities, and it imports no controllers. Update the kind and lane tests in `tests/architecture.test.js` to the new path, and keep their checks.
- **Parsing:** move the parsing in `events.ts` and `progress.ts` to `src/adapters`. First trace every caller. If application code parses a raw value, parse it at the adapter instead, keeping the same error path. Job progress must still be checked against its job kind and ID. Application code then receives typed values.
- **Activities:** Activities may read other features through small, read-only types owned by those features or the jobs module. Features must not import Activities. Trace `PreviewBuffer` (used by chat) and the Activities store (used by Illustrated) before choosing an owner. Move the shared code, or have `controllers.ts` connect the features.
- **Shared session code:** move `SessionBudget` and `payloadBytes` to `session-budget.ts`. The app still creates one budget per controller graph.
- **Navigation, editor and Authentic:** put shared resource and buffer types below the controllers that use them. Navigation may coordinate features, but their shared contracts must not import navigation controllers. Keep save-queue ownership and transition checks.
- **Wiring:** `controllers.ts` is the one application file that may import every controller. Features use narrow types or callbacks where they need each other, and only where a real dependency exists.

Feature folders should form no loops, counting type-only imports. Root files in `src/application` are checked one by one, not as a single folder, so shared contracts and `controllers.ts` don't create a false loop. C03 records the final allowed folder imports. If removing a loop would need a pass-through layer or change behavior, stop and bring the case to the owner.

`src/components` needs the same check. Its root holds both `App.tsx` and shared components such as `ModalDialog`, so checking it as one folder reports a false loop. Check those files one by one, and don't move shared components only to satisfy the check.

### Boundary tests

Extend the existing checker, `scripts/frontend-boundaries.mjs`, and its tests in `tests/frontend-boundaries.test.js`. Keep all its current rules. It already uses the TypeScript parser and covers static imports, exports, `import type`, `import("...")` and `require`. Do not add a second checker: `tests/architecture.test.js` keeps its Rust, permission, job kind and lane checks. The new rules check that:

1. Imports between top-level folders follow the diagram, with `main.tsx` as the composition root.
2. No files in `src` form a cycle, including through type-only imports.
3. Feature folders follow the recorded allowed imports, with no loops.

Each rule gets a small failing example. If a relative import cannot be resolved, the test fails instead of falling back to a guessed path. A rule that names a file or folder also fails if that path does not exist, so a rename cannot silently turn the rule off. No dependency or ESLint plugin is needed.

### Shared parser checks

Start with the simplest checks, such as plain objects, booleans and fixed choices, and only where the rules match exactly. Each caller keeps its own error message. Text, UUID, ID, date, digest and number checks stay separate unless the C04 tests show they accept and reject the same values. Don't add an option-heavy validator to force a merge, and don't make any check looser or stricter. If sharing would add more code than it removes, leave the checks separate.

## Document cleanup

- Rewrite `docs/README.md` as a short index grouped by product and UX, architecture, process, the current milestone and release docs, research and records. Finished milestones are reached through the phase plan. Update the indexing rule in `development-process.md` if needed, so archived files don't each need an index entry.
- Use the statuses allowed in `development-process.md`. Changing the allowed statuses needs owner approval.
- For each archived plan, fix links in both directions, including relative links in the moved file and links from existing archive files. Don't change the dated text.
- For the broken M37 link, link to the section that now holds those decisions. Don't restore an empty "Open items" heading.
- The new check covers current Markdown files. Archived text is not maintained, but links from current docs to archived files must still work. It must handle Markdown destinations in angle brackets, balanced parentheses, duplicate headings and placeholder paths in code. The one-off script wrongly flagged some of these. Reuse an installed Markdown parser only if it is a direct dependency. Otherwise support just the link forms these docs use, and fail on any other form.

## Sequencing

1. **Stage A:** record the baseline, audit the docs, revise the terms and UX docs, then finish the rename map, version-check design and saved-name list. Stop for the owner review (A07), then commit the stage. Until C06, approved wording that the app does not show yet is marked as pending in the A04 list. M41 does not close with any item still pending.
2. **Stage B:** split the Rust job code, rename `durable_fs`, merge identical helpers, then review each crate. Run `cargo test -p <crate>` for each changed crate and the crates that depend on it. Run the `scaffold-smoke` checks after any change that touches that code.
3. **Stage C:** move contracts and jobs, then parsing, the session budget and composition. Break the folder loops, and add each boundary rule as its violations are removed. After that, merge parser checks, apply names, then text changes. After each step, run the affected Vitest files and `npx tsc --noEmit`.
4. **Stage D:** build and test the version check, then apply the approved Tier 2 renames one at a time. Run the server, bridge and client tests and the matching smoke for each. All of this is one stage commit.
5. **Stage E:** update current architecture paths, archive plans and add the docs check. This comes after the code moves, so paths are updated once.
6. **Stage F:** compare the tests, run the smokes and built-app checks, review the diff, and run the full gate once. Stop for the final owner review, then update the records.

Run all tests through the `test-runner` agent. Once the owner approves implementation (R02), each stage's local commit needs no further approval, except that stages A and F wait for their owner reviews. Merging and pushing each need separate approval (Q12). Before creating the M41 branch, ask the owner how to commit the current plan files, because their shared docs also contain M42 changes.

## Verification

- **Test comparison:** save the Rust and Vitest test lists before and after. Account for every changed path, renamed test and new test. Matching counts alone do not show that the same tests still run.
- **Rust features:** the gate does not build `scaffold-smoke`, so run its clippy and tests separately.
- **Synthetic smokes:** run `agent.py`, `authentic.py`, `export.py`, `illustrated.py`, `illustrated-notion.py`, `image-engines.py`, `imports.py`, `review.py` and `trash.py` where their areas change. Moving the job code affects shared behavior, so after stage B run the ones that use jobs. Check each script's setup first. Don't run live-provider or live-Notion scripts as part of M41 without separate approval. Qwen live tests stay exempt.
- **Built app:** use synthetic data only. Tests with stand-ins do not prove native window, focus or CSS behavior.
- **M64:** list the evidence affected by M41, including release builds and packaged checks. Refresh it once, after M42 and M43 (Q6). Don't reuse results from older builds as proof for the new one.

## Risks

| Risk                                                                             | How the plan handles it                                                                                                |
| -------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| A rename loses saved shortcuts or settings, or makes existing data unreadable    | M41 changes no saved names (D03). M43 needs approval for each name and a tested migration.                             |
| Merging similar parser checks changes what the app accepts from the server       | C04 tests the edge cases first. Only checks with the same rules are merged.                                            |
| Moving job code changes locking, queue order, cancellation or event replay       | Separate review of the move before other changes, existing tests before and after, and no change to who owns the locks |
| Moving file code weakens durable saves or symlink protection                     | Rename only, with no logic changes; run the Authentic, Illustrated and source-write tests                              |
| Moving wiring code creates controllers twice or cleans them up at the wrong time | Existing lifecycle and StrictMode tests; add a focused test if none covers the moved code                              |
| Boundary work adds layers without making ownership clearer                       | Move or delete code before adding an interface. Stop if only a pass-through layer would fix a loop.                    |
| A test or boundary rule finds nothing after a rename and still passes            | B05 checks that the child process runs exactly one test, and C03 checks that every path named by a rule exists         |
| Mismatched app and server versions fail, or the check blocks more than intended  | A05 describes each case and D01 tests it before any rename. The owner approves the effect first.                       |
| Docs describe wording the app does not show yet                                  | The A04 list tracks pending wording. C06 applies it before M41 closes.                                                 |
| A large cleanup delays the release or keeps growing                              | Two owner reviews (Q11), limited depth (Q10), and bugs, saved names and visual changes handled separately              |
| One commit per stage makes a regression harder to find or undo                   | Tests and review after each step, with each move diff saved as evidence                                                |
