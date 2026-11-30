# P1-M44: Activities window scrolling

Status: Planned

Give Happening now, Queued and Finished independent vertical scrolling in the Activities window. Open Finished at the newest completion and keep it in view as jobs finish while the reader is at the bottom. See the [work plan](milestone-44-activities-scrolling-architecture.md).

## Scope

- Apply the layout to the macOS Activities window and its inline fallback. Keep list headings and the Finished header action above their rows.
- Keep existing job groups, lane tags, row actions and visibility rules. Order Finished from oldest to newest by completion across job kinds. Happening now is the current name for Doing Now.
- Proposed interaction for live updates: if the reader scrolls up to review older rows, preserve their position through new completions. Resume following when they return to the bottom. Reopening Activities starts at the latest completion again.

## Completion checklist

- [ ] A01. With enough rows to overflow all three groups, scroll each list independently by trackpad or mouse wheel and reach its first and last rows. Group headings, Dismiss all finished and the window Close control stay reachable at supported window sizes. Verify in the macOS window and inline fallback. Tab navigation reveals focused row actions and closing Task details restores focus to its invoker.
- [ ] A02. Verify with jobs that start and finish in different orders and with an unsorted, paginated snapshot. Finished ends with the latest visible terminal transition across lanes, including success, failure and cancellation. Equal-time completions have a consistent order, and reconnect preserves that order.
- [ ] A03. Verify Finished starts at the bottom with present or delayed history and follows new completions when already at the bottom. While browsing older rows, verify that completions, progress refreshes and dismissals leave the reader's position stable where possible. Returning to the bottom resumes following, and reopening starts at the bottom. The other lists retain their own positions during a Finished follow.
- [ ] A04. Record automated regression results and macOS and inline layout verification. Update the [GUI design](../ux-gui.md), [user guide](../user-guide.md), and Phase 1 status with the delivered behavior. Record a passing `scripts/gate.sh` run before marking M44 Done.
