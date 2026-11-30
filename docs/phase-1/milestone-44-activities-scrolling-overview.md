# P1-M44: Activities window scrolling

Status: Done

Give Happening now, Queued and Finished independent vertical scrolling in the Activities window. Open Finished at the newest visible completion. M44 follows the completed settings migration (M43) and precedes M64 release closure. See the [work plan](milestone-44-activities-scrolling-architecture.md).

## Scope

- Apply the layout to the native macOS Activities window and its inline fallback. Keep group headings and Dismiss all finished above their rows. Keep Close visible while scrolling.
- Order Finished oldest to newest by completion across job kinds. Use the existing groups, lane tags, row actions, visibility rules and [M48 window placement](milestone-48-gui-enhancements-overview.md#activities-verification).
- Limit the work to the job read contract and Activities presentation. M64 owns the release qualification.

## Approved behavior

The owner requested completion of the revised plan on 2026-11-30.

- While the reader is at the bottom of Finished, keep the newest completion in view as jobs finish. While they browse older rows, keep the visible row in place where possible. Returning to the bottom resumes following. Bringing an open window forward keeps its position. Reopening starts at the bottom.
- At short heights, let the Activities body scroll so the notices and all group controls remain reachable. Give each visible list space to use its row controls. Close stays in the fixed window header.
- Place older payloads with unknown completion order above ordered rows, in job ID order.
- Give visible keyboard focus priority over automatic following. When closing Task details, restore focus to its invoker if it is still usable. Otherwise focus the invoker's group scroll target when available, then Close.

## Completion checklist

- [x] A01. In both hosts, at normal and short heights, use enough rows to overflow all three groups. Scroll each list independently by trackpad or wheel and reach its first and last row. Verify empty and short groups, reach every heading, notice and Dismiss all finished, and confirm Close stays visible.
- [x] A02. Verify the latest visible terminal transition is last across lanes and unlaned jobs, even when completions share a clock reading or reads arrive out of order. Cover a paginated baseline, replay reconciliation and same-session reconnect, queued cancellation, duplicate transitions, missing and invalid metadata, and existing filters.
- [x] A03. Verify Finished starts at the bottom with present or delayed history and follows completions and resize at the bottom. While browsing, preserve the reader's place through out-of-order insertions, dismissals and refreshes where possible. Verify bottom resumption, raising, reopening and new-session reset. Check that automatic Finished scrolling leaves the sibling lists and outer body in place.
- [x] A04. Tab to row actions and use the keyboard to scroll each overflowing list. Confirm automatic following keeps focused controls visible and Task details restores visible focus with either a surviving or removed invoker.
- [x] A05. Record automated and actual layout evidence, plus a passing `scripts/gate.sh` run. Update the [README](../../README.md), [GUI design](../ux-gui.md), [user guide](../user-guide.md), [API contract](../architecture/api-and-processes.md), [Phase 1 status](phase-1.md#p1-m44-activities-window-scrolling) and [M64 release evidence ledger](milestone-64-release-evidence.md) with the delivered behavior and affected release checks.

## Code review checklist

- [x] Preserve small pending reader scrolls when Finished updates before delivery of the scroll event.
- [x] Resume following on the next update after a focused row action stops constraining the scroll position, unless the reader scrolled away.
- [x] Pass the repository gate.
- [x] Pass the packaged debug Activities smoke.

The Activities scroll suite passed all six tests, including the one-pixel pending scroll and follow resumption after focus leaves a row. The final check ran on unchanged code after these fixes. All seven gate lanes passed in `run.PBRgPK`, with 604 Vitest tests in 77 files and 918 Rust tests (17 ignored). The packaged debug smoke then passed on newly built app and server fixtures, in both hosts at default and compact sizes with no input errors. The retained result was `diary-activities-d49u9k98/result.json`, with the same measurements as the table below.

## Evidence 2026-11-30

Completion order is assigned under the coordinator lock at the first terminal transition. Coordinator and HTTP tests cover mixed lanes and unlaned jobs at one clock reading, queued cancellation, duplicate and rejected transitions, capacity bounds, result settlement, session reset, unchanged lifecycle payloads and the ID cursor. Bridge and TypeScript tests cover omitted or invalid metadata and a 200-record snapshot page split across bounded deliveries. Activities tests cover staged pages, same-session reconnect, reversed live reads, and existing visibility rules.

The scroll regressions cover delayed and empty history, anchoring after insertions and dismissals, resize, pending reader scroll, reopening, session reset, visible focus during follow, and Task details focus fallback when its invoker disappears.

Packaged WKWebView exercises live cancellations while browsing and following, raising the same window, following through native resize, and restoring focus from Task details. It sends AppKit wheel, ArrowDown and Tab events to the isolated app's own window and checks the resulting trusted DOM events. The inline Chrome probe also verified independent wheel scrolling at 480 × 320 and checked the one-row and empty states at 1200 × 900.

Before the code review fixes, the [opt-in packaged debug fixture](../smoke-tests.md#activities-layout-in-packaged-wkwebview) passed all four scenarios with no input errors on macOS 27.2.1 with a private workspace, settings directory and loopback server. The compact scenarios included a notice, and the inline scenario exercised the short and empty states. The retained result was `diary-activities-egti5k53/result.json`. Measurements are CSS pixels, with each scrollport and body shown as visible height / content height.

| Host           | Viewport   | Happening now | Queued    | Finished   | Body      |
| -------------- | ---------- | ------------- | --------- | ---------- | --------- |
| Native default | 1200 × 868 | 173 / 536     | 173 / 536 | 173 / 1467 | 791 / 791 |
| Native compact | 480 × 288  | 36 / 536      | 36 / 464  | 36 / 1538  | 203 / 398 |
| Inline default | 1200 × 768 | 123 / 536     | 123 / 464 | 123 / 1538 | 641 / 641 |
| Inline compact | 780 × 468  | 36 / 536      | 36 / 464  | 36 / 1538  | 341 / 398 |

Before the code review fixes, all seven `scripts/gate.sh` lanes passed in `run.1urv3P`, including 603 Vitest tests in 77 files. The fixture build, fixture-enabled Clippy, formatting and documentation checks also passed. The test runner used offline Cargo with localhost access for the Rust bridge fixtures.
