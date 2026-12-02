# P1-M48: GUI enhancements work plan

Status: Active

Implementation details for the tasks in the [milestone overview](milestone-48-gui-enhancements-overview.md).

## Activities window launch position

Set the launch origin in the Tauri popup builder using the main window's current monitor work area. Convert the monitor's physical coordinates to logical points before building the popup. The webview retains the `window.open` gesture and requested size. The existing focus path continues to handle an already open Activities window.

## Tabbed Editor tab titles

In `src/components/tabbed-editor/TabbedEditor.tsx` and `src/styles.css`, use the existing wrapper around the title and close buttons as the hover target. Reserve space for the close button so it can appear on hover or keyboard focus without moving or resizing the title. When the full title exceeds its available width, show its beginning and end separated by an ellipsis. Keep the full title in the accessible names and verify that selecting and closing tabs still work.
