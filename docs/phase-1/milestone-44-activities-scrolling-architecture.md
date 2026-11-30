# P1-M44: Activities window scrolling work plan

Status: Planned

The [M44 checklist](milestone-44-activities-scrolling-overview.md#completion-checklist) covers independent list scrolling and the Finished list's position. These paths describe the M40 baseline. Recheck them against the code after M41 and M43.

## Layout

1. Use the shared markup in `AIActivitiesDialog.tsx` and `AIActivityDetails.tsx` for both hosts. In `src/styles.css`, bound the Activities body by the available window height and give each visible group's labelled list a vertical scroll area. Let short groups use their content height and share the remaining space among long groups. At very small heights, allow the body to scroll enough to reach every group and its controls.
2. Keep headings and their actions outside the list scroll areas. Preserve semantic lists and make the overflow regions keyboard-scrollable with visible focus. Verify that tabbing to row buttons and returning focus from Task details reveals the focused control.

## Completion order

1. `groups()` in `src/application/ai-activities/rows.ts` currently takes Finished in store iteration order. Snapshots are paginated by job ID, live updates can leave a row in its original map position, and job `sequence` is per job. None supplies completion order across jobs.
2. Proposed implementation: assign a session-scoped completion ordinal on the first terminal transition in the coordinator. Retain it on the job for list and get reads and carry it through the native bridge and `SnapshotJob` parser. Keep the event envelope and pagination cursor as they are. Read the new field as optional for older payloads and fixtures. Use a deterministic ID order for rows missing an ordinal and place them above rows with known order.
3. Sort visible Finished rows by ascending completion ordinal in `groups()`. Preserve the Happening now and Queued sort and the existing filtering of fixture jobs and finished photo renders. Verify the ordinal stays stable across duplicate reads and outcome retries and survives a paginated baseline or reconnect within the session.

## Finished scrolling and verification

1. Keep the Finished scroll state with its scroll element in `AIActivityDetails.tsx`. On initial display, including the first history load, position that element at its bottom after rows are laid out. Track whether it was at the bottom before an update and follow newly visible completions only while following is active. Reopening resets that state. Use a small tolerance for fractional scroll positions.
2. Adjust the Finished element's own scroll offset without changing focus or scrolling ancestor elements. Keep the bottom visible on resize while following. Preserve normal scrolling and clamp to the available range when rows disappear. Use an immediate position change so a series of completions can be shown without animation.
3. Extend the Activities tests with mixed-lane completions, snapshot recovery and simulated scroll geometry for initial load, following, browsing history and reopening. Verify actual overflow and focus behavior in the macOS window and the inline fallback at regular and short heights, with empty, short and overflowing groups. Record evidence in the overview and run the full gate after implementation.
