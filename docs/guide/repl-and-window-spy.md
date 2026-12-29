# Window Spy (`ahk --spy`)

`ahk --spy` inspects live windows, controls, cursor coordinates, pixel colors, and accessibility trees across **Windows** and **Linux** (`tools/spy.ahk` and `crates/ahk-cli/src/spy.rs`).

## Modes & CLI flags

```sh
ahk --spy                       # Launch the interactive Window Spy GUI (default when a display is active)
ahk --spy --theme=dark          # Force dark or light theme (--theme=dark | --theme=light)
ahk --spy --events              # Enable live window/focus/UIA event log stream
ahk --spy --text                # Stream live terminal snapshots without opening a GUI window
ahk --spy --once                # Capture a single point-in-time snapshot and exit
ahk --spy --once --json         # Emit a structured JSON snapshot for scripts and AI agents
```

## Platform capabilities

- **Windows (Win32 + UI Automation):**
  - Window title, `ahk_class`, `ahk_exe`, `ahk_pid`, `ahk_id` (`HWND`), styles/ex-styles, client and screen bounds, and DPI.
  - Mouse screen/window/client coordinates and live RGB pixel swatch under the cursor.
  - Focused and hovered Win32 `ClassNN` controls plus deep **UI Automation (UIA)** element inspection (`ControlType`, `AutomationId`, `Name`, `Value`, bounding rectangle, and hierarchy).
- **Linux (X11, Wayland & AT-SPI2):**
  - X11 (`Xlib` / `EWMH` / `XQueryPointer`) and Wayland (`ext-foreign-toplevel-list-v1` / compositor helpers + GTK3 UI) window metadata.
  - **AT-SPI2** accessibility tree inspection (`Role`, `Name`, `States`, `Interfaces`, and component bounds) when `org.a11y.Bus` is active.

> **Syntax-only check (`--check`):** For fast validation without running a script or opening an interactive session, use `ahk --check script.ahk` (see [`../runner-and-report.md`](../runner-and-report.md)).
