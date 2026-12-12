# P1-M50: GUI Polish work plan

Status: Active

The work covers Explorer width, tab layout, the Calendar weekday row, diary trees, and the Paragraph Review toolbar icon.

## Explorer width

- Initialize the Explorer width in `MainContent` to 440 px. Its grid template and `PaneSeparator` both use the same width state.
- Keep the Explorer resize limits, the AI Chat width and the Tabbed Editor’s 220 px minimum. The 1,200 px default window accommodates all initial tracks, and narrower windows use Main Content’s existing horizontal scrolling.
- Verify the initial Explorer value and grid track in the existing Standard Layout test alongside the separator and editor assertions.

## Explorer tab icons

- Update the `.explorer-tabs` layout used by `Explorer.tsx` so the icons stay on one horizontal row. Preserve their existing order, accessible names, and selection behavior.
- Verify icon layout and reachability at 440 px and 160 px, and check mouse and keyboard activation.

## Explorer Calendar weekday row

- In `Explorer.tsx` and the Calendar styles, use the same seven columns for weekday headers and date cells. Follow the existing weekday order and place each date using the weekday supplied by the calendar model, leaving the leading cells empty when the month starts after the first column.
- Verify a month that starts in the first column and one that starts midweek. Check alignment at 440 px and 160 px and exercise date selection and arrow-key navigation across a week boundary.

## Entry and Illustrated diary trees

- In `src/components/explorer/Explorer.tsx`, group each tab’s catalog by the year and month of each civil date and share the tree rendering. Identify each day by its complete date. In Entry, keep saved-date selection, problem labels, retry, and Load more, grouping later pages into the existing branches. In Illustrated, preserve access to published diaries and open candidate sets, along with catalog loading, error, refresh, and empty states.
- Use indented rows with small text and disclosure chevrons for year and month nodes. Expose the expanded state to assistive technology and give the controls a visible keyboard focus indicator.
- Use the two-digit month from the civil date as the month label in both trees.
- On each tab’s first visit after launch, use the same local date source as Explorer’s Today action. Open the matching year and month once the tab’s catalog is available, and bring the month into view. If the loaded Entry pages end before that month, continue paging until the catalog reaches it, runs out of dates, or reports an error. Track expansion independently for each tab and keep the user’s choices when switching tabs or refreshing the catalog.
- Test both tabs across multiple years and months, day activation, initial reveal after loading, and returning to a tab after a manual collapse. Check that Entry pagination extends the tree without duplicating dates. Cover both a missing current-month branch and an empty catalog.

## Paragraph Review toolbar icon

- Replace `src/assets/toolbar/paragraph-review.png` with an app-owned PNG mask. Match the stroke weight and spacing of the neighboring toolbar icons.
- Preview the new icon at 24 px inside its existing 40 px button in light and dark appearance. Check that the text lines and magnifier read clearly at toolbar size.
