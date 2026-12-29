# Privacy Policy for `ahk`

## Overview and No Telemetry

`ahk` is a local AutoHotkey interpreter and desktop automation runtime developed by `danalec`.
`ahk` collects **no telemetry, analytics, usage metrics, crash reports, advertising identifiers, or personal data**, and sends **nothing** to the maintainer (`danalec`) or to any third party.

## Local Processing

Scripts run locally under the privileges of the user who invokes `ahk`. Depending on what a script contains or which CLI flags are used, `ahk` may read or process local data strictly on the user's machine:

- **Screen, window, and input inspection**: Commands and modes such as `PixelGetColor`, `ImageSearch`, `WinGet*`, `ControlGet*`, and `ahk --spy` read window metadata, control state, screen pixels, and pointer/keyboard state locally as directed by the user.
- **Files, clipboard, and Windows Registry**: Scripts may read or write local files, clipboard contents, or Windows Registry entries as instructed by the script itself.
- **Structured reports and standard streams**: Runner JSON reports, `--surface` output, and script `stdout`/`stderr` are written only locally (standard output/error or files explicitly targeted by the script).

`ahk` operates solely on user-supplied scripts, commands, and arguments.

## Optional Local and Network Transmission

All network and IPC interfaces in `ahk` are **opt-in and disabled by default**:

- **MCP over stdio (`ahk --mcp`)**: Communicates only over local `stdio` (`stdin`/`stdout`) with the local MCP client configured by the user.
- **MCP over TCP (`ahk --serve[=addr]`)**:
  - Disabled unless started explicitly with `--serve`.
  - Binds loopback (`127.0.0.1:7739`) by default and refuses non-loopback bind addresses unless `AHK_MCP_ALLOW_REMOTE=1` is explicitly set.
  - Refuses to start without a shared secret (`AHK_MCP_TOKEN` or `AHK_MCP_TOKEN_FILE`) verified via a constant-time first-line token handshake before any JSON-RPC traffic is processed.
  - When enabled, only script source, `A_Args`, and structured JSON execution results requested during that session are transmitted to the authenticated client configured by the user. Plain TCP does not provide built-in TLS; remote connections should be wrapped in SSH, WireGuard, or Tailscale.
- **DBGp debugging (`ahk --debug[=addr]`)**: Disabled by default; connects only to the user-specified DBGp host/port (`127.0.0.1:9000` by default) to exchange interactive debugging state (breakpoints, stack frames, expressions, and variable values).
- **Optional reference comparison (`v1` / `diff` MCP tools)**: Invoked only when explicitly requested via `AHK_V1` or `AHK_REFERENCE_MCP`; passes the user-supplied script text to the locally configured reference AutoHotkey binary or local companion MCP server.
- **Script-initiated network activity**: User scripts themselves may make outbound requests (for example via `Download`, `ComObject`, or `DllCall`) to endpoints written in those scripts. `ahk` never initiates unsolicited background network connections.

## Persistence and Retention

- **No persistent telemetry or user accounts**: `ahk` creates no user accounts, tracking profiles, analytics databases, or remote logs.
- **Ephemeral PID files**: Normal runs create temporary PID lock files (`run.pid` and `#SingleInstance` hash `.pid` files inside `<TEMP>/ahk/` or the OS runtime directory) solely to coordinate `--wait` and `#SingleInstance`; these are removed when the script exits normally.
- **In-memory MCP `ArtifactStore`**: Under `--mcp` or `--serve`, oversized tool outputs (above 16 KiB by default) are spilled into a bounded **in-memory** LRU cache (32 MiB default) and are discarded automatically upon eviction or when the server exits; nothing from `ArtifactStore` is written to disk.
- **Reference comparison temp files**: When `v1` or `diff` runs an external local `AutoHotkeyU64.exe` without `AHK_REFERENCE_MCP`, a temporary script copy is written to the OS temp directory for that invocation.
- **User-directed files**: Any other files stored on disk (such as compiled executables from `--compile`, files written by `FileAppend`, or configuration files created by a user's script) exist strictly at the direction of the user.

## Deletion and User Control

- Stopping `ahk`, `ahk --mcp`, `ahk --serve`, or `ahk --debug` immediately discards all in-memory runtime variables, trace buffers, and cached `ArtifactStore` entries.
- Users may delete any script files, compiled binaries, or residual temp files in `<TEMP>/ahk/` at any time.
- Users installed via Windows Package Manager can uninstall with `winget uninstall danalec.ahk` or simply delete the portable `ahk.exe` archive/executable.

## Data Sharing

`danalec` receives, collects, and shares **zero** user data. Information processed by `ahk` leaves the local machine only if the user explicitly configures a remote client (such as `AHK_MCP_ALLOW_REMOTE=1`, a remote `--debug` target, or an external AI/MCP client chosen by the user) or executes a script that sends data externally.

## Contact

Questions, privacy inquiries, or security reports can be submitted at https://github.com/danalec/ahk/issues or through https://github.com/danalec.
