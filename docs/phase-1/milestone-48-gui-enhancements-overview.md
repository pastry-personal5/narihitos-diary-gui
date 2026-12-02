# P1-M48: Owner-requested GUI enhancements

Status: Active

Track the owner's GUI requests. See the [work plan](milestone-48-gui-enhancements-architecture.md).

## Completion checklist

- [x] Activities window launch position. Open a new Activities window at the top-left of the usable area of the display showing the main window. After moving Activities, invoking it again should bring it forward at its current position. Closing and reopening should use the launch position again.
- [x] Verify the Activities launch position in the native macOS window and record a passing `scripts/gate.sh` run.
- [ ] Illustrated diary photo picker. Display candidate photos at 1.5× their current display size.
- [ ] Tabbed Editor tab titles. Keep the title and close button in the same tab box. Hide the close button until the pointer enters the box, and make it visible when it receives keyboard focus. Show short titles in full and use a middle ellipsis when a title exceeds the available width.
- [ ] Verify short and long titles, hover and keyboard focus, and stable title layout when the close button appears. Record a passing `scripts/gate.sh` run.

## Activities verification

The ordinary debug app built with `make bundle` was tested on macOS 27.2.1 against an isolated server. macOS Accessibility reported an Activities origin of `(0, 33)` on the primary display and `(-3840, 30)` on a secondary display, where macOS reserved a 30-point top inset. Opening and reopening Activities used the same origin on each display. With Activities moved on the primary display, Shift+Command+A brought the same window forward at its moved position.

All seven lanes of `scripts/gate.sh` passed on 2026-11-30 with loopback access for the Rust bridge tests.
