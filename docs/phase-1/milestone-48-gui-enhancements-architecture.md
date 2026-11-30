# P1-M48: GUI enhancements work plan

Status: Active

Implementation details for the tasks in the [milestone overview](milestone-48-gui-enhancements-overview.md).

## Activities window launch position

Set the launch origin in the Tauri popup builder using the main window's current monitor work area. Convert the monitor's physical coordinates to logical points before building the popup. The webview retains the `window.open` gesture and requested size. The existing focus path continues to handle an already open Activities window.
