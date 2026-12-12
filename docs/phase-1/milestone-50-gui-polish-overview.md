# P1-M50: GUI Polish

Status: Active

This milestone tracks owner-requested refinements to the Diary GUI, including Explorer layout, the Calendar, diary trees, and the Paragraph Review toolbar icon.

## Explorer width

The Explorer opens at 440 px, up from 220 px. Its pane separator still supports pointer and keyboard resizing from 160 to 480 px.

### Completion checklist

- [x] The Standard Layout starts with a 440 px Explorer track and reports that width on its separator.
- [x] Existing separator behavior and the editor column’s minimum width pass the layout regression tests.
- [x] The full `scripts/gate.sh` gate passes.

`npx vitest run tests/navigation-layout.test.tsx` passed all five tests. All seven gate lanes passed with local loopback access for the Rust tests.

## Explorer tab icons

Display the Explorer tab icons in a single horizontal row.

### Completion checklist

- [x] All Explorer tab icons stay on one row and remain reachable at the default and minimum pane widths.
- [x] Each icon still opens its corresponding Explorer tab with mouse and keyboard controls.

See the [work plan](milestone-50-gui-polish-architecture.md#explorer-tab-icons).

## Explorer Calendar weekday row

Show a row of weekday labels above the dates in Explorer’s Calendar. Align each date number under its weekday.

### Completion checklist

- [x] The Calendar shows seven weekday labels in one row, with every date in the matching column, including the first date of a month that starts midweek.
- [x] Weekday labels and date columns stay aligned at the default and minimum Explorer widths, and mouse and keyboard date navigation still work.

See the [work plan](milestone-50-gui-polish-architecture.md#explorer-calendar-weekday-row).

## Entry and Illustrated diary trees

The Entry and Illustrated tabs in Explorer each group their diaries into a collapsible year → month → day tree with small, readable labels and compact rows inspired by VS Code’s Explorer. On each tab’s first display after launch, reveal the current local month by expanding its year and month when that branch exists.

Display months as two-digit numbers from `01` to `12` in both trees.

### Completion checklist

- [x] Each tab lists its dates once under the correct year and month. Activating a day in Entry selects its saved date, and activating a day in Illustrated opens its Illustrated diary.
- [x] Year and month branches expand and collapse with pointer and keyboard controls. A visual check confirms that compact rows, small labels, and indentation make the hierarchy easy to scan.
- [x] Each tab’s first display after launch reveals the current local month, including when the catalog arrives after the view opens or the Entry month is on a later page. Switching between tabs preserves each tab’s expansion choices.
- [x] Both trees expose numeric month labels, and the navigation tests verify the labels and day selection. All eight tests in `tests/navigation-layout.test.tsx` passed.

See the [work plan](milestone-50-gui-polish-architecture.md#entry-and-illustrated-diary-trees).

## Paragraph Review toolbar icon

Replace the Paragraph Review button icon with a simple, modern symbol for reviewing text. Use a few lines of text and a magnifying glass as the starting design.

### Completion checklist

- [x] The icon is legible at 24 px in the light and dark toolbar and is distinct from its neighboring actions.
- [x] The button retains its accessible name, tooltip, and existing review action.

See the [work plan](milestone-50-gui-polish-architecture.md#paragraph-review-toolbar-icon).

## Verification

All seven `scripts/gate.sh` lanes passed on 2026-12-12. The app integration tests cover Calendar column placement, keyboard movement and date selection, and the Entry and Illustrated trees with delayed and paged catalogs. The symbol and Paragraph Review tests cover the custom mask, accessible label, tooltip, and review action.

The production frontend build passed. Chromium fixtures measured the single Explorer tab row and Calendar column alignment at 160 px and 440 px and previewed the compact tree rows and the Paragraph Review mask in light and dark palettes. Tab and branch controls use native buttons for keyboard activation.
