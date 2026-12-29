# The AutoIt v3 dialect (`--dialect=au3`)

This binary speaks AutoIt **v3.3.18.0** alongside the AutoHotkey dialects (`v1`, `h1`, `v2`, `v2.1`, `h2`, `ks`, `ks20`). Select it with `--dialect=au3` (or the alias `--dialect=autoit`), or pass a `.au3` file directly to auto-select it.

Every rule and surface entry is measured against official AutoIt `3.3.18.0` (`AutoIt3_x64.exe`, `Au3Check.exe`, `Au3Check.dat`, and `AutoItX3_DLL.h`) and implemented clean-room under `AGPL-3.0-only` (with commercial licensing available) with zero cross-dialect coupling to AutoHotkey v1 or v2.

## Selecting the dialect

| Command | Behavior |
|---|---|
| `ahk script.au3` | Auto-selects `au3` from the `.au3` extension |
| `ahk --dialect=au3 script.txt` | Forces AutoIt v3.3.18.0 mode |
| `ahk --dialect=autoit` | Alias for `--dialect=au3` |
| `ahk --surface --dialect=au3 --json` | Emits the full 555-row AutoIt v3.3.18.0 surface report |
| `ahk --mcp` (`symbols` tool with `dialect: "au3"`) | Lists `Func ... EndFunc` symbols from the AutoIt AST |
| `ahk --compile --dialect=au3 app.au3` | Packages a standalone binary preserving the `au3` dialect |

## Surface coverage (555 measured entries)

The measured AutoIt v3.3.18.0 inventory comprises **555** surface entries:

- **405** built-in functions (`Abs` through `WinWaitNotActive`)
- **102** `@macros` (`@CR`, `@LF`, `@CRLF`, `@TAB`, `@error`, `@extended`, `@NumParams`, `@ScriptDir`, `@TempDir`, `@OSVersion`, `@GUI_CtrlId`, `@TRAY_ID`, etc.)
- **2** special variables (`$CmdLine`, `$CmdLineRaw`)
- **15** preprocessor directives (`#include`, `#include-once`, `#cs`/`#comments-start`, `#ce`/`#comments-end`, `#NoTrayIcon`, `#RequireAdmin`, `#OnAutoItStartRegister`, `#pragma`, `#Region`/`#EndRegion`, `#forcedef`, `#forceref`, `#ignorefunc`)
- **31** `Opt` / `AutoItSetOption` options

All 555 entries are implemented in `crates/ahk/src/au3/` with `#![no_std]` core support and cross-platform desktop/I/O traits via `ahk-box` (Windows, Linux, macOS, FreeBSD, and **Haiku/Renku**).

## Language highlights & measured semantics

- **Variables & Scope**: `$var` sigils (case-insensitive), `Local`, `Global`, `Dim`, `Static`, `Const`, `Enum [Step +|-|*N]` (implicitly `Const`), `ReDim`, `ByRef` (including array/map element write-back), `Default`, `Null`.
- **Types (`VarGetType`)**: `Int32`, `Int64`, `Double`, `String`, `Binary`, `Bool`, `Keyword`, `Ptr` (`Ptr()` and `HWnd()`), `Array` (multi-dimensional, `UBound`), `Map` (`$m[]`, `$m.key`, `MapAppend`/`MapExists`/`MapKeys`/`MapRemove`), `Function`, `UserFunction`, `DLLStruct`, `Object`.
- **Operators & Precedence**:
  - `^` is left-associative (`2 ^ 3 ^ 2 == 64`).
  - Unary `Not`, `-`, `+` bind tighter than `^` (`-2 ^ 2 == 4`, `Not 2 ^ 3 == 0`).
  - `And` and `Or` share equal precedence left-to-right (`True Or False And False == False`).
  - `+` binds tighter than `&` (`1 + 2 & 3 == "33"`).
  - `=` is case-insensitive string equality; `==` is case-sensitive string equality (`0 = ""` is `True`, `0 == ""` is `False`).
  - Any non-empty string (including `"0"`) is truthy (`Not "0"` is `False`).
- **Control Flow**: single-line and block `If ... ElseIf ... Else ... EndIf`, `Select ... EndSelect`, `Switch ... Case a To b ... EndSwitch`, `ContinueCase`, `For ... To ... Step ... Next`, `For $v In $iter ... Next`, `While ... WEnd`, `Do ... Until`, `ExitLoop [n]`, `ContinueLoop [n]`, `With ... EndWith`, `Func ... EndFunc`, `Return`, `Exit`.
- **`#include` resolution**: Set `AHK_AU3_INCLUDE_DIR` (or `AUTOIT_INCLUDE_DIR`) to point `#include <...>` at an AutoIt `Include/` library directory (such as `String.au3`, `Array.au3`, `Math.au3`, `Color.au3`, `Date.au3`). Official AutoIt include files are never bundled in this repository.
- **Dual-mode GUI & Tray**: Supports both Message-Loop (`GUIGetMsg`, `TrayGetMsg`) and OnEvent (`Opt("GUIOnEventMode", 1)`, `Opt("TrayOnEventMode", 1)`) modes, plus headless execution under `--headless-gui`.
- **FFI, COM, and Network**: `DllStructCreate` (`align N`, nested `struct;...;endstruct`, `char[N]`, `wchar[N]`), `DllOpen`/`DllCall`/`DllCallAddress`/`DllCallbackRegister`, `ObjCreate`/`ObjGet`/`ObjEvent`, and `TCP*`/`UDP*`/`Inet*`/`Ping`.

## AutoItX C ABI (`crates/autoitx-dll`)

The companion `autoitx-dll` crate exports the clean-room `AU3_*` C ABI (`117` `extern "system"` functions matching `AutoItX3_DLL.h`, UTF-16 `LPWSTR`/`nBufSize` truncation, `RECT`/`POINT`, `AU3_INTDEFAULT = -2147483647`, and `AU3_error()`).

## Dialect isolation

`crates/ahk/src/au3/` is completely isolated from the AutoHotkey v1 and v2 implementations (`crates/ahk/src/builtins/`, `v1/`, `classes/`, `variables.rs`, `h/`, `extensions.rs`). The boundary ratchet in `scripts/check-dialect-boundaries.py` enforces zero cross-dialect imports in both directions (`au3->ahk=0/0`, `ahk->au3=0/0`).
