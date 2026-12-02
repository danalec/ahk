# The pendencies of the tree, mapped

> **Measured.** The state of the tree is release **0.7.2** on `master`,
> with the runner built by `cargo build --release -p ahk-cli`. The numbers
> come from the tree itself: `ahk --surface`, `scripts/dump-desktop-gaps.py`,
> `scripts/differential.py` (119 cases against the official v2.0.33) and
> the corpus of the reference scripts
> (`scripts/run-the-reference-scripts.py`, 51 scripts of
> [the `ahk-scripts-v2` of jNizM](https://github.com/jNizM/ahk-scripts-v2))
> run on Windows and on the CachyOS box.

This page is the **map** of everything that is open or closed: what is
missing, where it lives, how big it is, and what the next step is. It does
not explain each feature in full — the record of each area does that — it
points at them and states the measured status.

## The summary

| The bucket | What it is | The size | The state |
|---|---|---|---|
| **the dialects** | the names and behaviour of v1, v2, and KeySharp | 843 + 474 + 979 names, **0 refused, 0 pending** | **closed** — [the gaps report](ahk-gaps-report.md) |
| **the platforms** | the `Desktop` trait methods (`WindowsRead` + `WindowsChange` + 15 other capabilities) across backends | windows **0**, lab **0**, x11 **0** (0 gaps, 0 blanket refusals, 0 silent-only methods); native macOS + FreeBSD X11 carried | **closed** — [§2.2](#22-the-platforms) |
| **the product** | `--compile`, Window Spy (`--spy`), `--check` | `--compile`, `--spy`, `--check` done; interactive REPL out of scope | **closed** — [§2.3](#23-the-product) |
| **the divergences (v2.0.33)** | places where the tree differs from official v2.0.33 | **0 open**, 16 closed (including `NumPut` arbitrary memory writes and hex strings) | **closed** — [§2.4](#24-the-divergences-that-the-corpus-found) |
| **the threads of the v2** | cooperative interruption, priority, criticality, frame stack | P1–P5 all carried and measured | **closed** — [§2.6](#26-the-threads-of-the-v2) |
| **the divergences (v1)** | places where the tree differs from official v1.1.37.02 | **1 open, deliberate** (the quotes of a window title) | open (deliberate) — [§2.4](#24-the-divergences-that-the-corpus-found) |
| **the extensions** | what v2.1 (alpha), AHK_H, and KeySharp add beside the plain dialects | v2.1 carried on `master` (877 names, 0 pending); AHK_H phases H0–H8; 2 OS-level KeySharp process-exit queries | open — [§2.1](#21-the-extensions-of-the-dialects) |

The gates are green: `cargo check -p ahk --no-default-features`,
`cargo test --workspace`, `scripts/dump-desktop-gaps.py` (`the sum of the
gaps: 0`), `scripts/gen-surface-docs.py --check`,
`scripts/check-surface-docs.py`, and `scripts/take-the-today-out.py --check`.
The last one fails on a file that is not a file of this tree
(`docs/ahk-v2.1-dialect.md` names a phrase that the gate expects and that the
file does not carry); the files of this tree pass it.

## 1. How to read this page

Each pendency has a **where** (the file or document that owns it), a
**size** (what it would take), and a **state**. A pendency is **closed**
when the tree answers the way the official binary answers, measured against
the binary rather than against the tree itself.

## 2. The pendencies

### 2.1 The extensions of the dialects

The plain dialects (`v1`, `v2`, `ks`, `ks20`) are done. What remains open
are the separate dialect extensions:

| The pendency | Where | The size | The state |
|---|---|---|---|
| **AHK v2.1** (alpha.39): `Module`, `#Import`, implicit `AHK` module, `Struct` runtime, `Props`/`Enumerable: false`, `&MyMod.MyVar`, `Throw` function, v2.1 mode | [`docs/ahk-v2.1-dialect.md`](ahk-v2.1-dialect.md) | ~145 names and forms | **carried**: `--dialect=v2.1 --json` answers 877 names with 0 pending, and `docs/ahk-v2.1-gap-analysis.md` has no open, partial or blocked row |
| **AHK_H** (`--dialect=h1` / `h2`): gate, pure names, objects, `Struct`, `DynaCall`/`#DllImport`/`WinApi`, threads, archives/crypto, MemoryModule | [`docs/ahk-h-dialect.md`](ahk-h-dialect.md) | phases **H0–H8** | open (separate dialect work) |
| **KeySharp** OS-level gaps: exit code and exit time of an external process not owned by us | [`docs/ahk-ks-dialect.md`](ahk-ks-dialect.md) | 2 OS-level items (`SendMail` is now carried on both Linux and Windows) | open (kernel limitation for non-child processes) |

### 2.2 The platforms

The runtime speaks to a `Desktop` (the sum of the capability traits in
`crates/ahk/src/desktop/mod.rs`, 392 methods total, of which 391 have a body
that a backend can refuse). Measured by
`scripts/dump-desktop-gaps.py`:

| The backend | Gaps | Blanket refusals / silent-only | What it carries |
|---|---|---|---|
| **windows** | **0** of 392 | **0** | Full Win32 desktop including `drive_eject`/`lock`/`unlock`/`retract` (`DeviceIoControl`), `gui_status_text` (`SB_GETTEXTW`), `send_mail` (SMTP over `TcpStream`), guarded memory reads/writes, COM, v1/v2 GUI (including `Pic`/`DropDownList`/`Tab2`/`Tab3` aliases) and menus, and the low-level hooks (`WH_KEYBOARD_LL` and `WH_MOUSE_LL`) for `InputHook` (with capture) and native hotstrings |
| **lab** (Linux Wayland box) | **0** of 392 | **0** | Full Wayland/uinput/GTK/AT-SPI/D-Bus desktop: `ClipCursor` coordinate clamping, XFixes cursor shape (when `DISPLAY` is active), Hyprland/Sway/XWayland monitor work area and window IPC, script-window styles/alpha/region/title/geometry/messages (`A_ScriptHwnd`, `OnMessage`, `PostMessage`, `SendMessage`), D-Bus COM including `com_method_is_called`, automatic Wine fallback (`helper.exe`) for Windows DLLs, and the choice of an item of a list-shaped control of the GTK helper |
| **x11** (Linux & FreeBSD X11) | **0** of 392 | **0** | Full Xlib/EWMH/XFixes/SHAPE/RandR (1.4 & 1.5) backend including `XGrabKey` root-window hotkeys on FreeBSD, `script_window` (script X11 window ID) and `set_window_enabled` (ICCCM `WM_HINTS` `InputHint` + GTK sensitivity for the script's own window); the list-shaped control of the box is delegated to the box |
| **macos** (`crates/ahk-box/src/macos/`) | native | — | Native macOS desktop (CoreGraphics/Accessibility/Carbon/CoreAudio/AppleScript/Mach VM + PyObjC `ahk-gui-mac.py` GUI helper) for keyboard, pointer, screen/monitors (in points), windows/controls, dialogs (open/save/MsgBox/notify), Carbon hotkeys + `CGEventTap` hotstrings & `InputHook`, sound, `DllCall` (extension/framework resolution + `mach_vm` memory), and universal2/Intel/ARM release artifacts |

**Note on external Wayland windows:** Where a Wayland compositor genuinely
does not expose a protocol to mutate an external program's window (e.g.
changing another client's frame style or title when no compositor IPC
supports it), `LabDesktop` returns an honest runtime error explaining why
rather than faking `false`.

**One non-refusal Windows limitation:** Joystick axes via `winmm.dll`
(`joyGetPosEx`) work on supported drivers, while controllers that require
`dinput8.dll` return error 165 from `winmm` and answer empty text.

The full matrix across hosts lives in [`docs/desktop-backend.md`](desktop-backend.md)
and [`docs/platforms.md`](platforms.md).

### 2.3 The product

| # | The deliverable | Where | The state |
|---|---|---|---|
| 13 | **`ahk --compile script.ahk`** — standalone executable with embedded script and resolved includes | [`docs/ahk-x11-comparison.md`](ahk-x11-comparison.md) §5.5 | **closed** |
| 14 | **Window Spy (`ahk --spy`)** — TTY spy reporting pointer coordinates, window title/class, and held keys | the same §5.5 | **closed** |
| 15 | **Parse check (`ahk --check`)** — load/parse verification without execution (interactive `--repl` stays out of scope) | [`docs/repl-and-window-spy.md`](repl-and-window-spy.md) | **closed** |

### 2.4 The divergences that the corpus found

The 51 real-world v2 reference scripts (`jNizM/ahk-scripts-v2`), measured on
both hosts with `scripts/run-the-reference-scripts.py`:

| The host | `ok` | `blocked` | `refused` |
|---|---|---|---|
| **Windows** | 27 | 7 | 17 |
| **the CachyOS box** (Linux + automatic Wine fallback) | **32** | 0 | **19** |

On Windows, the 7 `blocked` scripts open a real interactive dialog (`MsgBox`)
after passing every call, so **34 of 51** get past all calls. On CachyOS,
adding the automatic Wine fallback (`helper.exe` with dynamic `VirtualAlloc`,
`buf*` bidirectional `Buffer` marshaling, retained self-referential buffer
pool, `#DllLoad`, `@read`/`@write`/`@lasterror`), `NumPut` hex-string
coercion, and `LabDesktop`/`Gui` v2 support raised the pass count from
**4 / 51** to **32 / 51** (including all 4/4 `Gui/` scripts).

The 19 remaining refusals on CachyOS are:
- 9 Wine 11.22 limitations (7 unimplemented Win32/NT functions or info classes, and 2 `NtQuerySystemInformation` calls where Wine returns `ReturnLength = 0`);
- 7 hardcoded Windows paths/PIDs or missing AD domain in the example scripts;
- 3 host-specific items (`DNSQuery` TXT `SERVFAIL`, Windows 10 build check, COM `WindowsInstaller.Installer`).

**All v2.0.33 defects found by the corpus are closed:**
- `SplitPath`, `WinGetPos`, `ControlGetPos`, and `Gui.GetPos`/`GetClientPos` accept omitted VarRef holes;
- `FileOpen(path, "r-d")` sharing flags, `GetKeyState("1JoyX")`, `WinMove(, , , 200)`;
- `NumGet`/`NumPut` support `UInt64`, `*`-suffixed types, null-page validation, hex numeric strings (`"0x3399FF"`), and arbitrary machine/guest memory reads and writes (`the_bytes_of_the_memory` / `the_memory_is_written`);
- `try` without `catch`, `FileCreateShortcut`/`FileGetShortcut` hotkey/icon/showcmd, `Gui`/`Gui.Control`/`Gui.List`/`Gui.ListView`/`Gui.StatusBar` v2 members and host-accurate refusal messages;
- `AHKv2_Finetune` load-time corpus: **1745 / 1745 (100%)** agreement with official v2.0.33 ([`docs/corpus/v2-corpus-gaps.md`](corpus/v2-corpus-gaps.md)).

**One deliberate v1 divergence remains open:** `WinGetTitle` treats a quoted
literal title the same way `WinExist` and v2 do (unquoted), whereas official
v1.1.37.02 keeps literal quotes as part of the title text. Variable titles
(`WinGetTitle, out, %title%`) are unaffected. The v1 menu divergence is closed
(all 23 probes of `scripts/v1-probes.sh` match v1.1.37.02; see
[`docs/v1-menu.md`](v1-menu.md)).

### 2.5 The destination: every dialect on Linux

All Linux platform families are closed at **0 gaps** across both `LabDesktop`
(Wayland/GTK/AT-SPI/D-Bus/Wine fallback) and `X11Desktop` (Xlib/EWMH/XFixes/SHAPE):
v1 and v2 GUI/controls/ListView/TreeView/StatusBar/menus, session windows and
controls, the choice of an item of a list-shaped control, D-Bus COM (including
`com_method_is_called`), keyboard state, pointer clamping and cursor shape,
monitor work area, window messages, and native/Windows DLL calls.
**One thing that the box cannot do, and it says why.** The `InputHook` of the
v2 **captures** the keys: the window that has the focus does not see them,
and the script does. The Windows backend takes the key away (the low-level
hook of the machine), and the box cannot: the `evdev` device is read by the
hook of the input and by the watcher of the hotkeys, and the grab of the
device would take the keys away from the watcher too. The box answers with the
reason, the reason is in the report of the run, and the grab of the device is
the opt-in of the environment variable `AHK_HOOK_GRAB`.

### 2.6 The threads of the v2

The cooperative thread model of v2.0.33 is closed (P1–P5): `Critical`,
`A_IsCritical`, `Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`,
and the per-thread frame stack (`thread_frames`). All 6 probes in
`scripts/thread-probes/` match official v2.0.33, and 15 unit tests live in
`crates/ahk/tests/threads.rs`.

## 3. What remains next

1. **AHK_H dialect (`h1` / `h2`)** (§2.1) — phases H0–H8, in a separate dialect branch/worktree.
2. **Live macOS hardware validation** — verifying Accessibility permissions, `CGEventTap` hotstrings/`InputHook`, and `ahk-gui-mac.py` on a physical macOS machine.
3. **Optional hardware/COM polish** — Windows `dinput8.dll` joystick support and optional Wine COM bridge for Windows-only ProgIDs on Linux.

## 4. The instruments

| The question | The instrument |
|---|---|
| what does the tree carry? | `ahk --surface`, `scripts/check-surface-docs.py`, `scripts/gen-surface-docs.py --check` |
| where does the tree differ from official? | `scripts/differential.py`, `scripts/pairs-check.py`, `scripts/v2-probes/probe.py`, `scripts/v1-probes.sh` |
| what does the tree answer on real user scripts? | `scripts/run-the-reference-scripts.py` (51 scripts of `ahk-scripts-v2`) |
| what does each desktop backend carry? | `scripts/dump-desktop-gaps.py` |
| what is the keyboard state on Linux? | `scripts/keyboard-probes/keyboard-probes.sh` |
| what does the `AHKv2_Finetune` corpus answer? | `scripts/corpus-check.py` (`docs/corpus/v2-corpus-gaps.md`) |
| does prose name a calendar day? | `scripts/take-the-today-out.py --check` |
