# P1-M41: Consistency cleanup overview

Status: Planned

Make the UX docs, the canonical terms and the code agree, then clean up the code and its module boundaries. The docs and terms come first, because the code renames use them as their target. Details are in the [work plan](milestone-41-consistency-cleanup-architecture.md).

## Entry conditions

P1-M40 is Done and no feature work is in flight, so moves and renames cannot conflict with other changes. The owner answered Q1 to Q12 on 2026-11-30. M42 does not start until M41 is Done (Q6).

## Owner decisions (2026-11-30)

- **O1 - Scope:** document cleanup, code cleanup and refactoring. Review and revise the UX design docs and canonical UX terms, then make the code and docs consistent with them.
- **O2 - Quality:** clean code and clean module boundaries.
- **O3 - Names:** APIs, functions, modules and variables may be renamed freely. This supersedes the 2026-11-29 choice to keep the "AI Activities" code identifiers and file names. Q2 extends this to saved names, which M41 only lists; approved migrations are P1-M43.
- **O4 - Planning only:** this request covers the plan. Implementation needs a separate go-ahead.

## Findings (2026-11-30)

Checked against `3e3a28a`. Stage A completes the inventory. These are the known starting points, not the full list.

### UX docs and terms

| ID  | Finding                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| F1  | Activities is a "modal dialog" in `ux-terms.md` and a "dialog" in `ux-information-architecture.md`, but a modeless native window with an inline fallback in `ux-gui.md` and the code. `ux-gui.md` itself also still says "dialog" in places.                                                                                                                                                                                                                                                            |
| F2  | `ux-gui.md` says another AI request "explains the occupied run instead of silently queueing". `editing-and-agents.md` says a concurrent request gets `busy`. Both predate the M38 lanes, where requests queue. "The single active agent run" needs the same check.                                                                                                                                                                                                                                      |
| F3  | **Paragraph Review** (caret workflow) and **Paragraph review** (candidate workflow) differ only by a capital letter and share the code name `paragraphReview`. In code, the candidate workflow is the generic `review/` and `ReviewController`, yet `components/paragraph-review/` holds both. `ux-gui.md`, the status line and messages also use "Review" for either one.                                                                                                                              |
| F4  | `ux-terms.md` defines Draft and Entry as navigation terms for one Authentic file. Messages use both as names for that file: "Your Draft is unchanged", "Focus a Draft in the Tabbed Editor", "Entry changed while queued", and the chat label "Entry on \<date\>".                                                                                                                                                                                                                                      |
| F5  | `ux-terms.md` has 65 code-facing names. A case-insensitive search for camel, Pascal, snake and kebab forms, including longer names that contain them, finds no match for 33 in `src` and `src-tauri/src` (for example `profileSelector`, `resultsBadge` and `sourcesSettings`). The search is approximate: a match does not prove the name is used for that component. `writingLanguage` and `keyboardShortcuts` are each listed twice, and `statusLine` names both the footer and a Settings category. |
| F6  | Some accessible names differ from the terms: "Settings sections" (Settings sidebar), "Recovery status" (Current situation) and "Server configuration folder" (Server configuration). `ux-terms.md` also lists a Server configuration status/reload card under Server, but that card's heading is "Server".                                                                                                                                                                                              |
| F7  | UX rules are repeated in `ux-terms.md`, `ux-gui.md`, `ux-information-architecture.md`, `product-behavior.md` and the architecture docs, which is how F1 and F2 drifted. Terms also hold behavior, such as the queue and pick rules for Illustrated photo candidates.                                                                                                                                                                                                                                    |

### Other docs

| ID  | Finding                                                                                                                                                                                                                                                                                           |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| F8  | `architecture.md` still calls its module table "proposed" and "a scaffold contract", and `product-behavior.md` ends by calling its contents planned behaviors rather than a built app.                                                                                                            |
| F9  | `docs/README.md` mixes a milestone log with the index, in no clear order, and lists M40 as Planned although it is Done.                                                                                                                                                                           |
| F10 | M26, M27, M28, M37, M39 and M40 plans are finished but not archived. M26 and M27 use "Delivered", and the two Notion specs under `docs/superpowers/` say "Draft for owner review" although their plans say Implemented. `start-small-keep-your-story.prompt.md` has no status and no index entry. |
| F11 | The changelog's link to M37 `#open-items` is broken: the overview has no such heading. A one-off script found this, but there is no repeatable check for links or index entries.                                                                                                                  |

### Code and boundaries

| ID  | Finding                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| F12 | Activities code still uses the old name (`ai-activities/`, `AIActivitiesStore`, `.ai-activities-*`), next to newer `ActivitiesWindow` and `ActivityRow`. `AIActivityDetails` would become `ActivityDetails`, one letter from the existing `ActivityDetail` type, so it needs a different name.                                                                                                                                                                                       |
| F13 | There are no import cycles between client files once type-only imports are excluded. Including them, six files form one cycle: `bridge.ts`, `events.ts`, `ai-activities/progress.ts` and the generation, illustrated and review `contracts.ts`. Between folders, most of `src/application` depends on itself in loops. For example, `ai-activities` imports the chat, generation, export and paragraph-review controllers, while `ai-chat` and `illustrated` import `ai-activities`. |
| F14 | Some shared code sits in feature folders. `SessionBudget` is in `navigation/` but is used across the application, adapters, editor and components. `ai-activities/progress.ts` mixes progress types with response parsing that adapters and `events.ts` use. `events.ts` also parses responses.                                                                                                                                                                                      |
| F15 | `components/useAppControllers.ts` imports the `ChatParagraphReviewer` adapter. It is the only component file that imports an adapter. `main.tsx`, the composition root, already supplies the Tauri adapter. Three editor files (`illustrated-viewer.ts`, `resource-buffer.ts` and `resource-buffers.ts`) also import the `illustrated-photos` adapter.                                                                                                                               |
| F16 | Nothing tests the client boundaries. `tests/architecture.test.js` covers Cargo dependencies, Tauri command permissions and matching job kinds and lanes.                                                                                                                                                                                                                                                                                                                             |
| F17 | Seven client parser files repeat small checks (`record`/`obj`, `text`/`str`, `uuid`, `integer`, `choice`). **Many share a name but not a rule:** length is counted in UTF-16 units or UTF-8 bytes, control characters are rejected or allowed, and UUIDs do or do not allow uppercase. Error messages differ too.                                                                                                                                                                    |
| F18 | In Rust, `diary-application/src/lib.rs` (873 lines) holds the job types, lanes, event replay, `Coordinator`, reload types and startup types. `authentic_fs` is also used by Illustrated storage and source writes. `hex` has three identical copies in `diary-infrastructure`.                                                                                                                                                                                                       |
| F19 | Lint suppressions are few and explained, or limited to test code and examples. `diary-api` keeps one `result_large_err` allow, which M28 reviewed and kept. This is not a problem to fix.                                                                                                                                                                                                                                                                                            |

## Scope

In scope:

- UX docs: one owner per fact, F1 to F7 fixed, and each behavior statement checked against the code and decisions. If the code and a decision disagree, stop and ask.
- Terms: one meaning per term and one code name per represented concept.
- Other current docs: F8 to F11, with a repeatable check for links and index entries.
- Names: code, tests, CSS, assets, scripts and docs follow the settled terms, within the [rename tiers](milestone-41-consistency-cleanup-architecture.md#rename-tiers).
- Boundaries: F13 to F16 and F18, with client boundary rules enforced by tests.
- Clean code: merge helpers that behave the same; remove code proven unused; correct stale comments. Split a file only when it has more than one responsibility, not because of its length.

Out of scope: new features; visual or layout changes; visible text changes other than those for Q1 and Q3, the Q7 version message and the accessible-name fixes in F6, each approved in A07; behavior changes other than the Q7 version check; changes to validation rules, limits, error handling, prompts, concurrency or save behavior; new dependencies or build tools; changes to any saved name or format (M43); rewriting `docs/archive/` or dated decision, changelog and evidence text (only their links are updated); closing M64. A bug found on the way is reported and handled separately.

## Interview decisions (2026-11-30)

There are no open questions. Implementation still needs the owner's go-ahead (R02).

- **Q1 - What messages call the diary file:** **Authentic**. Draft and Entry stay as tab and view names. For example, "Your Draft is unchanged" becomes "Your Authentic diary is unchanged", and the chat context "Entry on \<date\>" becomes "Authentic on \<date\>". This replaces the wording quoted in M40 Q8, but not which feature shows it.
- **Q2 - Saved names:** all saved names may change (departs from the default, which was to keep them). This covers action IDs, settings keys, YAML keys, database names and the app's own diary file names and formats. The owner approves each name from a list. Names defined by other apps, such as the Narihito source format, stay. M41 changes no saved names.
- **Q3 - Review names:** the caret workflow stays **Paragraph Review**. The candidate workflow becomes **Candidate review** (`candidateReview`). Messages that mean the candidate workflow change to match.
- **Q4 - Status line:** the "Review ready" label stays and is defined as Paragraph Review readiness. Its saved key, `review_ready`, is covered by Q2.
- **Q5 - Finished plans:** archive the M26, M27, M28, M37, M39 and M40 plans, and the two implemented Notion plans and their specs. The M2 decision records and all M64 docs stay.
- **Q6 - Order:** M41, M42, the approved saved-name migrations (Q8), then closing M64. M41 and M42 do not run at the same time. Refresh the affected M64 evidence once, after these milestones.
- **Q7 - Candidate review API names:** rename them, and check for mismatched versions. For example, `start_review` becomes `start_candidate_review`, and `/api/v1/reviews` becomes `/api/v1/candidate-reviews`. If the app and server versions do not match, the app explains this instead of failing unclearly. Design the check and its message in A05, and test them before the renames.
- **Q8 - When to migrate saved names:** in a new milestone, [P1-M43](phase-1.md#p1-m43-saved-name-migration), after M42 and before M64 closes. Each approved name needs a tested migration.
- **Q9 - Work order:** terms first, then one area at a time.
- **Q10 - Depth:** fix clear problems. Do the planned boundary fixes and review every module. Split code with mixed responsibilities, merge identical helpers and remove unused code. Large files with one clear job stay whole.
- **Q11 - Owner reviews:** after stage A, the owner approves the revised terms, the full rename list, the exact text changes and the version-check design before any code changes. At the end, the owner checks the results and the built app. Also stop if a fix would change behavior or the code conflicts with a decision.
- **Q12 - Commits:** once implementation is approved, make one local commit per stage on an M41 branch, after that stage's tests pass. Merging and pushing each need separate approval. This does not cover committing the current plan files, which share docs with M42 changes.

## Completion checklist

### Plan review

- [x] R01 - Owner interview (2026-11-30): Q1 to Q12 are recorded here, in the [changelog](changelog.md) and in [decisions](../decisions.md). The [phase plan](phase-1.md) and [roadmap](../roadmap.md) include P1-M43 and the new order.
- [ ] R02 - The owner approves implementation. Before stage B, the findings are rechecked against the starting commit.

### Stage A - inventory, UX docs and terms (no app code changes)

- [ ] A01 - Record the starting commit, the full gate result, and the names and counts of Rust tests (default and `scaffold-smoke`) and Vitest tests.
- [ ] A02 - Review every section of the three UX docs, `product-behavior.md`, `user-guide.md`, `README.md` and the UX statements in `docs/architecture/`. Record each conflict with its source, the code or decision that settles it, and the fix. Ask the owner about any the code and decisions do not settle.
- [ ] A03 - Revise `ux-terms.md` first, then the docs from A02. F1 to F7 are fixed except for the code and UI changes listed in A04. Every term has one meaning, and each fact has one owner, linked from elsewhere.
- [ ] A04 - Finish the [rename map](milestone-41-consistency-cleanup-architecture.md#rename-map) from the settled terms: old name, new name, tier and every place it is used. Include the F6 accessible names and all approved visible text changes. Search results show no new name is already used for something else.
- [ ] A05 - Design the Q7 version check: how the app detects a mismatch, including any `api_version` or `api_minor` change, which combinations it covers, and the exact message. Say what each covered combination of old and new versions does, and note what an already built app cannot show.
- [ ] A06 - List every saved name that M43 could change: its current and proposed name, where it is saved, why to change it, the risk, and the cost to migrate and undo. Include names worth keeping. Mark names set by other apps as fixed. The owner approves names one by one for M43; names not yet decided do not block M41.
- [ ] A07 - Owner review (Q11): the owner approves the revised terms, the full rename list, the exact text changes and the version-check design. Stage B does not start before this.

### Stage B - Rust

- [ ] B01 - Split `diary-application/src/lib.rs` by responsibility, as in the work plan. Review the moves on their own before other changes (see the work plan rules).
- [ ] B02 - Rename `authentic_fs` for its shared role, and apply the Rust Tier 1 names from A04.
- [ ] B03 - Merge the three `hex` copies and any other helpers shown to behave the same. Record the ones kept separate and why.
- [ ] B04 - Review each Rust crate and the Tauri client for unused code, unclear ownership and stale comments. Fix each finding or record why it stays. Cargo dependency directions are unchanged.

### Stage C - TypeScript client

- [ ] C01 - Move shared types, the session budget and response parsing to the places named in the work plan. No file cycles remain, including type-only imports.
- [ ] C02 - Build `ChatParagraphReviewer` in the composition root. Editor code uses Illustrated photos without importing an adapter. No component or editor file imports an adapter.
- [ ] C03 - Remove the feature-folder loops listed in the work plan. Boundary tests in `tests/architecture.test.js` pass, and each rule is shown to fail on a deliberate violation.
- [ ] C04 - Share only parser checks with the same rules. Before each merge, tests pin the accepted and rejected values at the edges (length, Unicode, control characters, letter case and number range) and the error message. They pass unchanged afterward.
- [ ] C05 - Apply the client names from A04 to files, types, CSS, assets and tests. Searches for the old names find only the exceptions in the rename map.
- [ ] C06 - Apply only the approved text changes and the F6 accessible names. Update the affected tests, and list every changed string in the evidence.
- [ ] C07 - Review each client folder for unused code, mixed responsibilities and stale comments. Fix each finding or record why it stays.

### Stage D - names shared between processes

- [ ] D01 - Build and test the version check approved in A07 before any Tier 2 rename. Test matching versions and each mismatch listed in A05, including the message.
- [ ] D02 - Apply the Tier 2 renames from A04, including Q7. Each rename updates the server, bridge, client, permissions, tests, smoke scripts and docs together.
- [ ] D03 - M41 changes no saved names. The diff shows no changes to action IDs, settings keys, YAML keys, database names or saved formats, and the existing tests for saved data pass.

### Stage E - other docs

- [ ] E01 - Fix F8 and F9. Module tables and cited paths match the code, and `docs/README.md` is a grouped index of current docs.
- [ ] E02 - Fix F10 as decided in Q5. Use `git mv` and update incoming and outgoing links. Dated text is otherwise unchanged.
- [ ] E03 - Add a Vitest check for local links, heading anchors and index entries in current docs, using existing dependencies. It ignores placeholders and links inside code. Fix F11, and show that a broken link, a broken anchor and a missing index entry each make it fail.

### Stage F - proof and close

- [ ] F01 - Test names and counts match A01, except for listed renames, approved text changes and new tests. No test is dropped and no assertion is weakened.
- [ ] F02 - `scaffold-smoke` clippy and tests pass, as do the synthetic smokes for the affected areas, which the work plan lists. Anything not run is recorded as not run.
- [ ] F03 - Check the built app: both review workflows, Activities (open, close, focus), the Explorer tabs, Settings and Trash Recovery, with keyboard and accessible names. Record what was observed and any gaps.
- [ ] F04 - Review the final diff for behavior changes, changes to saved names and leftover old names.
- [ ] F05 - `scripts/gate.sh` passes all seven lanes. The M64 ledger lists the evidence M41 affects as outstanding, to be refreshed once after M42 and M43 (Q6).
- [ ] F06 - Owner review (Q11): the owner checks the results, the list of text changes and the built app.
- [ ] F07 - Update this checklist with evidence, and update the M41 status in the phase plan, roadmap, changelog and docs index.
