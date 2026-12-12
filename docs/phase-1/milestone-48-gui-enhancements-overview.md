# P1-M48: Owner-requested GUI enhancements

Status: Active

Track the owner's GUI requests. See the [work plan](milestone-48-gui-enhancements-architecture.md).

## Completion checklist

- [x] Activities window launch position. Open a new Activities window at the top-left of the usable area of the display showing the main window. After moving Activities, invoking it again should bring it forward at its current position. Closing and reopening should use the launch position again.
- [x] Verify the Activities launch position in the native macOS window and record a passing `scripts/gate.sh` run.
- [x] Keep Publish and Discard at the top of the Illustrated photo picker and place Re-roll above each slot's photos.
- [x] Double the candidate photo display from 180 × 120 to 360 × 240 pixels, scaling down to fit narrower panes. Verify that the last candidate in a row of at least three is reachable horizontally.
- [x] Verify that a long review scrolls to its last slot and storage summary while the top actions stay visible. Record a passing `scripts/gate.sh` run.
- [ ] Tabbed Editor tab titles. Keep the title and close button in the same tab box. Hide the close button until the pointer enters the box, and make it visible when it receives keyboard focus. Show short titles in full and use a middle ellipsis when a title exceeds the available width.
- [ ] Verify short and long titles, hover and keyboard focus, and stable title layout when the close button appears. Record a passing `scripts/gate.sh` run.

## Activities verification

The ordinary debug app built with `make bundle` was tested on macOS 27.2.1 against an isolated server. macOS Accessibility reported an Activities origin of `(0, 33)` on the primary display and `(-3840, 30)` on a secondary display, where macOS reserved a 30-point top inset. Opening and reopening Activities used the same origin on each display. With Activities moved on the primary display, Shift+Command+A brought the same window forward at its moved position.

All seven lanes of `scripts/gate.sh` passed on 2026-11-30 with loopback access for the Rust bridge tests.

## Illustrated photo review verification

An isolated macOS WKWebView fixture rendered the picker with long diary text and four slots of five candidates each. In both 480-pixel and 220-pixel editor panes, the final row scrolled through its fifth candidate and the review scrolled through the storage summary while the top actions stayed in view. The last loaded photo measured 360 × 240 pixels in the wider pane and scaled to fit the narrower one. The frontend test checks action order, scroll-region focus, pick and Re-roll behavior, and the Publish guard.

All seven lanes of `scripts/gate.sh` passed on 2026-12-09 with loopback access (`run.h8oYf7`), including 607 frontend tests.
