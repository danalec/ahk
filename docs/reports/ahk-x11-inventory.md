# AHK_X11 comparison: area-by-area inventory (§2 & §3)

> ← [AHK_X11 comparison overview](../ahk-x11-comparison.md) | Next: [Support suggestions (§5)](ahk-x11-suggestions.md)

## 2. The implementations of the AHK_X11, by area

This is the complete list of what the project does, read from the code and the
documentation. Each line says **the mechanism** (how it does it), because that
is what matters when one decides what to port.

### 2.1 The runtime

- Single Crystal binary; execution by script, by stdin, by REPL, or compiled
  to a standalone executable.
- Own parser (`src/build/parser.cr`) and *linker* (`src/build/linker.cr`) that
  embeds the script in a new executable.
- `src/run/runner.cr` (~15 KB) coordinates: **display**, **threads**, the
  **settings** of the runner (the "last found window", `detect_hidden_windows`,
  the pid of the sound).
- `src/run/display/` has **adapters** (`display-adapter.cr`) with an abstract
  interface of **6** methods: `initialize`, `run`, `grab_hotkey`,
  `ungrab_hotkey`, `block_input`, `unblock_input`. The implementations are
  `x11.cr` (18,1 KB) and `gtk.cr` (17,5 KB).
- `src/cmd/` has one command per file, **166** files, grouped by family
  (`control-flow` 37, `misc` 26, `window` 23, `file` 15, `string` 14, `gui` 10,
  `gtk` 8, `keyboard` 8, `math` 8, `mouse` 7, `control` 3, `ini` 3,
  `unix` 1, `x11` 1).

### 2.2 Hotkeys and hotstrings

- **Hotkeys** (`src/run/display/hotkey.cr`, 5 KB): `XGrabKey` straight on the X
  server, with the modifiers and the options of AHK v1 (`t` — transparent,
  `c` — *context-sensitive*, `p` — *physical*, `i` — *ignore all modifiers*,
  `w` — *wildcard*).
- **Key remapping** — `F1::LButton` works; a mouse button triggered by another
  button cannot be sent again (a limitation of X11, documented).
- **Hotstrings** (`src/run/display/hotstring.cr`, 2 KB): a word recognition
  engine, with expansions `::btw::By the way`, `:R:` (literal), `:C:` etc.
- **`BlockInput`** (`src/cmd/x11/block-input.cr`): blocks the input of the
  user.
- **`Pause`**, **`Suspend`**, **`Reload`**: the script can be paused,
  suspended or reloaded.
- **Captured keys**: `src/run/display/pressed-keys.cr`.

### 2.3 Sending keys

- **`Send`** (`src/cmd/x11/keyboard/send.cr`, 4,8 KB) and **`SendRaw`**: inject
  through **XTEST**, with the key parser of AHK (`{Ctrl}`, `{F1}`, `{Blind}`…).
- **`Send` is limited by the layout**: `§` does not come out; the note of the
  README is to use `SendRaw`.
- **`Input`** (`src/cmd/x11/keyboard/input.cr`, 3 KB): reads what the user
  types, with `EndKeys` and `MatchList`.
- **`KeyWait`**, **`GetKeyState`**, **`SetKeyDelay`**.

### 2.4 Mouse

- **`MouseMove`, `MouseClick`, `MouseClickDrag`, `MouseGetPos`,
  `SetMouseDelay`** (`src/cmd/x11/mouse/`), through XTEST.
- **`ControlClick`** (`src/cmd/x11/mouse/control-click.cr`): a click on a
  control, through position + AT-SPI.
- **`Click`** is a *new* command (v2-like) that the project adds.

### 2.5 Windows

This is the most complete subsystem of the AHK_X11, and it is worth reading
`src/cmd/x11/window/win-util.cr` (4,5 KB) with attention:

- **Window search** through `x_do` (fork of xdotool): by name (regex), by
  class (`ahk_class`), by `ahk_id`, by the current desktop, and only the
  visible ones when `DetectHiddenWindows` is off.
- **`WinText` / `ExcludeText`** are resolved through **AT-SPI**, not through
  X11.
- **Commands**: `WinActivate`, `WinActivateBottom` (to do), `WinClose`,
  `WinGet` (`id`, `pid`, `processname`, `controllist`, `count`, `list`),
  `WinGetPos`, `WinGetText`, `WinGetTitle`, `WinGetClass`, `WinHide`,
  `WinKill`, `WinMaximize`, `WinMinimize`, `WinMinimizeAll`/`Undo`,
  `WinMove`, `WinRestore`, `WinSet`, `WinSetTitle`, `WinShow`, `WinWait`,
  `WinWaitActive`, `WinWaitClose`, `WinWaitNotActive`.
- **`IfWinExist` / `IfWinNotExist` / `IfWinActive` / `IfWinNotActive`**.
- **The "last found window"** — the v1 keeps one window that a script found,
  and the v2 keeps it too: the call that names no window asks about it.
  Measured on the binary of the v2.0.34 (`window.cpp:490-494`): *"User passed
  no params, so use the window most recently found by WinExist()."*

### 2.6 Controls — the accessibility layer

The file `src/run/display/at-spi.cr` has **20 KB** and is the most substantial
one outside the X11 core. It implements:

- **`ControlGetText`**, **`ControlSetText`**, **`ControlGetPos`**
  (`src/cmd/x11/control/`), **`ControlSend` / `ControlSendRaw`**.
- Reading the text of a whole window, for the `WinGetText` and for the
  `WinText`.
- **`ControlClick`** (position + AT-SPI).

**This is the most valuable piece of the AHK_X11 for us** — see section 5.4.
The AT-SPI is a **D-Bus** protocol, not an X11 protocol: it works on Wayland.

### 2.7 Screen

- **`PixelGetColor`** (`src/cmd/misc/pixel-get-color.cr`) and
  **`PixelSearch`** (`src/cmd/misc/pixel-search.cr`): read the image of the
  screen through `XGetImage` and look for the color.
- **`CoordMode`**: `Screen` or `Relative` for mouse, pixel and tooltip.
- **`Screenshot`** does not exist (it is a v2 name — we have it, and it is the
  only invention of our dialect).

### 2.8 GUI and dialogs (GTK3)

- **`Gui`** complete (`src/cmd/gtk/gui/`, 7,8 KB in `gui-add.cr` alone):
  `Add` with ~30 control types (`Text`, `Edit`, `Button`, `ComboBox`,
  `ListView`, `TreeView`, `Tab`, `Picture`, `Progress`, `Slider`, `DateTime`,
  `MonthCal`, `GroupBox`, `Link`, `Hotkey`, `DDL`, `UpDown`…), `Show`, `Hide`,
  `Submit`, `Cancel`, `Destroy`, `Color`, `Option`, `Scroll`.
- **`GuiControl`**: `Add`, `Show`, `Hide`, `Enable`, `Disable`, `Focus`,
  `Choose`, `ChooseString`, `ChooseIndex`.
- **Dialogs**: **`MsgBox`** (with the buttons and the icons of AHK v1),
  **`InputBox`**, **`FileSelectFile`**, **`FileSelectFolder`**,
  **`IfMsgBox`**.
- **`Menu`** (`src/cmd/gtk/menu.cr`): **only the tray menu** — the command
  refuses any name that is not `TRAY`. Sub-commands: `Add` (which also creates
  the icon), `Icon`, `NoIcon`, `Tip`.
- **`ToolTip`** (`src/cmd/gtk/tooltip.cr`) and **`TrayTip`** (libnotify).

### 2.9 Files

- `FileAppend`, `FileCopy`, `FileCreateDir`, `FileDelete`, `FileGetSize`,
  `FileRead`, `FileReadLine`, `FileRecycle` (puts it in the trash),
  `FileRecycleEmpty`, `FileSetAttrib`, `FileSetTime`, `FileGetAttrib`.
- `IniRead`, `IniWrite`, `IniDelete`.
- `SplitPath`, `SetWorkingDir`, `DriveSpaceFree`.
- `Loop Files` (with `R` recursive), `Loop Read`, `Loop Parse`.

### 2.10 Sound

- **`SoundPlay`** (`src/cmd/misc/sound-play.cr`): a ladder of players, in order
  of preference — `ffplay` → `cvlc` → `paplay` → `mpg123` → `aplay`. Kills the
  previous one before playing.
- **`SoundGet` / `SoundSet`** (`src/cmd/misc/sound-get.cr`): the volume comes
  from `amixer` (ALSA), not from PulseAudio.
- **`SoundGetWaveVolume` / `SoundSetWaveVolume`**: to do.

### 2.11 Processes and environment

- **`Run` / `RunWait`** (`src/cmd/misc/run.cr`, 6,8 KB), **`RunAs`**,
  **`Shutdown`**, **`URLDownloadToFile`**, **`Edit`**.
- **`EnvGet`** (a *new* command in the AHK_X11), **`EnvSet`**, `EnvAdd`,
  `EnvSub`, `EnvMult`, `EnvDiv`.

### 2.12 `DllCall` — the bridge to the system libraries

`src/cmd/misc/dll-call.cr` (3,6 KB) uses the **FFI of Crystal**:
`Crystal::Loader` (which is `dlopen`/`dlsym`) and `Crystal::FFI::CallInterface`.
Types: `Int`, `Int64`, `Short`, `Char`, `Float`, `Double`, `Str`, `Ptr`, with
the `P`/`*` suffix for an address. The `Str` is read back as text.

Limitations declared in the code: the variables of the AHK_X11 are **text
only**, and every non-`Ptr` value is serialized and deserialized — "a lot of
conversion going on which isn't optimal but necessary due to ahkx11's
string-only vars".

### 2.13 Binary shadowing

Three commands that the AHK_X11 adds to manipulate memory:

- **`NumGet`** (`src/cmd/misc/num-get.cr`): reads a number from a buffer.
- **`NumPut`** (`src/cmd/misc/num-put.cr`): writes a number into a buffer.
- **`VarSetCapacity`** (`src/cmd/misc/var-set-capacity.cr`): sizes the buffer
  of a variable.
- The base is `src/util/ahk-bin-var.cr`, which maps between the text of the
  variable and the bytes.

### 2.14 Threads — the v1 model

`src/run/thread.cr` (9,2 KB) implements the **cooperative** threads of AHK v1:

- A new thread **interrupts** the current one; the interrupted ones stay
  asleep and are resumed in reverse order.
- Each thread has its own settings (ErrorLevel, SetKeyDelay).
- **Priorities** (`Thread`, `SetTimer` with a priority): a thread of lesser
  priority does not interrupt the current one.
- `OnExit` always runs, whatever the priority.

### 2.15 Packaging and tools

- **Compiler** (`src/build/`): script → standalone executable, with its own
  *parser* and *linker*; the generated binary has hotkeys and GUIs.
- **Window Spy** (`src/window-spy.ahk`): shows the window and the control
  under the mouse.
- **Graphical installer** (`src/installer.ahk`, 5,8 KB) +
  `ahk_x11-compiler.desktop`, `ahk_x11-windowspy.desktop`, `ahk_x11.desktop`,
  `ahk_x11-mime.xml`.
- **REPL**: after the auto-run, it accepts one-line commands; each line runs
  in its own thread.
- **`Echo`** (`src/cmd/unix/echo.cr`): prints on stdout — the "Unix mode".
- **`Eval`** (`src/cmd/misc/eval.cr`): evaluates code at runtime.

### 2.16 The commands that the AHK_X11 adds (15)

`Echo`, `Eval`, `#DefineCommand`, `DllCall`, `NumGet`, `NumPut`,
`VarSetCapacity`, `FileRead`, `RegExGetPos`, `RegExReplace`, `EnvGet`,
`Click`, `ahk_x11_print_vars`, `ahk_x11_track_performance_start`,
`ahk_x11_track_performance_stop`.

### 2.17 What the AHK_X11 removes (11)

`EnvUpdate`, `PostMessage`, `RegDelete`, `RegRead`, `RegWrite`, `SendMessage`,
`#InstallKeybdHook`, `#InstallMouseHook`, `#UseHook`, `Loop (registry)` —
*"those that simply make no sense in Linux"*.

`AutoTrim` was set aside for a reason that is worth copying: *"It's always Off.
It would not differentiate between %a_space% and %some_var%. It's possible but
needs significant work."*

### 2.18 What is left to do (70)

The families: `Drive*`, `FileCopyDir`/`FileMove`/`FileMoveDir`/`FileRemoveDir`,
`FileGetShortcut`/`FileCreateShortcut`/`FileGetVersion`/`FileInstall`,
`FileGetTime`/`FileGetAttrib`, `FormatTime`, `SetFormat`, `StringCaseSense`,
`Process`, `SysGet`, `Thread` (the command, not the model), `SetBatchLines`,
`OnExit`, `Progress`/`SplashImage`/`SplashTextOn`, `GuiControlGet`,
`GroupAdd`/`GroupActivate`/`GroupClose`/`GroupDeactivate`,
`StatusBarGetText`/`StatusBarWait`, `WinMenuSelectItem`,
`Control`/`ControlFocus`/`ControlGet`/`ControlGetFocus`/`ControlMove`,
`DetectHiddenText`, `SetTitleMatchMode`, `SetWinDelay`, `SetControlDelay`,
`SetDefaultMouseSpeed`, `SetNumScrollCapsLockState`/`SetStoreCapslockMode`,
`KeyHistory`, `ListHotkeys`/`ListLines`/`ListVars`, `SoundGetWaveVolume`/
`SoundSetWaveVolume`, `FormatTime`, and the directives `#CommentFlag`,
`#ErrorStdOut`, `#EscapeChar`, `#HotkeyInterval`, `#HotkeyModifierTimeout`,
`#MaxHotkeysPerInterval`, `#MaxMem`, `#MaxThreads`, `#MaxThreadsBuffer`,
`#MaxThreadsPerHotkey`, `#WinActivateForce`.

---

## 3. Our tree, by the same list

### 3.1 The architecture

```
ahk-cli  (runner)  →  ahk-box (the primitives of the platform)  →  ahk (language)
```

- **`ahk`** — lexer, AST, parser, runtime. **It does no I/O.** It compiles
  without `std`
  (`cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf`).
  The language is **v2.0.34**, read from the binary: **843** entries of
  surface, in **795** distinct names (the *class* is part of the name —
  `Gui.Add` and `Hotkey.Add` are two), or **713** distinct plain names: the
  305 entries of a method are 189 names, each one in the table of its class.
  There are **22** class member tables, plus the operator table.
- **`ahk-box`** — the box: uinput keyboard, uinput pointer, `grim`, the IPC of
  the compositor, `dlopen`, the *raven*, files. It carries **four** backends:
  the desktop of
  the Linux box (`desktop.rs`, 8 651 lines), the **X11** backend (`x11.rs`,
  7 483 lines), the **Windows** backend (`windows/`, 4 158 lines and the rest
  of the directory) and the **macOS** backend (`macos/`, 12 files).
- **`ahk-cli`** — the runner: script on stdin, JSON report on stdout, pid file
  for the emergency stop.

The runtime is handed a `Desktop`, which is the sum of **seventeen** capability
traits: `Keyboard` (21 methods), `Pointer` (10), `Screen` (16), `WindowsRead`
(87), `WindowsChange` (110), `Processes` (24), `Files` (40), `Clipboard` (5),
`Timers` (2), `Hotkeys` (6), `Native` (7), `Com` (13), `Pictures` (2),
`Network` (3), `Sound` (11), `Machine` (45) and `Dialogs` (5) — **408** methods.
Of them, **402** have a default body and the other **six** are the ones every
backend has to write (`type_text`, `press_key`, `click`, `capture`, `pixel` and
`run`). Of the 402, **349** refuse by default -- those are the methods that a
backend can refuse, and a backend that writes one carries it.

The numbers are counted on `crates/ahk/src/desktop/mod.rs`: every `fn` of the
seventeen traits, a default body when the signature is followed by `{`, and a
refusal when the first line of the body is `Err(`. The page carried 397 / 391 /
346 before: the count of the refusals was the one of the tree, and the count of
the methods was eight short in four traits -- `Keyboard` 21 of 22,
`WindowsChange` 106 of 110, `Processes` 19 of 21 and `Hotkeys` 5 of 6.

### 3.2 What answers with a value, and what answers with the reason

**Measured on the tree** (`ahk --surface`):

| State | How many | What it is |
|---|---|---|
| A serious handler | **843** | The name answers with a value |
| `not_carried` | **0** | No name of the surface is refused for lack of implementation |

The table of built-ins (`crates/ahk/src/builtins.rs`) has **347 entries**, and
the handler `not_carried` is kept for the next name that will need one: the
last name that used it was the `ObjBindMethod`, and it is carried now.

**The four dialects, measured** (`ahk --surface --json`, one run per dialect,
on the release 0.7.2):

| The dialect | The flag | The entries | Answer with a value | Refused | Pending |
|---|---|---|---|---|---|
| **v2.0.34** | the default | **843** | 843 | 0 | 0 |
| **v1.1.37.02** | `--dialect=v1` | **474** | 474 | 0 | 0 |
| **v2.1** (alpha) | `--dialect=v2.1` | **877** | 877 | 0 | 0 |
| **KeySharp** | `--dialect=ks` | **1019** | 1019 | 0 | 0 |

A script that names its dialect in `#Requires` is **detected** by the runner,
so the flag is not needed for it: `#Requires AutoHotkey v2.1*` speaks v2.1 by
itself. The flag overrules the script, and nothing else.

The **843 names** of the surface are the ones of the v2.0.34, measured on the
binary of the release (`scripts/measure-surface-2.0.32.py`, against the
binary whose digest the page of the release publishes). The **131 variables**
of the v2 are all carried: the ones that the runtime knows
(`A_AhkVersion`, `A_Index`, `A_ScreenWidth`, `A_ScreenHeight`, `A_TickCount`,
`A_PtrSize`, `A_Space`, `A_Tab`, `A_EndChar`, `A_ThisFunc`, …) and the ones
the machine answers.

**The number of the names is not the number of the capabilities.** The
surface counts the *names*: a name answers, and the call of it may answer
with the reason of a capability that the desktop does not have. That is what
the table of §4.1 measures, and what the instrument
`scripts/dump-desktop-gaps.py` counts.

### 3.3 What the box does on Linux, measured

| Primitive | Mechanism | Measurement |
|---|---|---|
| Text and keys | our own **uinput** keyboard, with the XKB layout of `libxkbcommon` | `Send "Teste-Ahk 42!"` writes the whole string, capitals and punctuation included |
| Modifiers | they go down before the key, and up after | `ctrl+a` selects the text of a GTK field and the backspace deletes it |
| Characters outside the layout | Unicode input (`Ctrl+Shift+U` and the hex) | a character that the layout does not have is typed all the same |
| Pointer | absolute **uinput**, `INPUT_PROP_DIRECT` | a click at `(830, 316)` goes through the pointer |
| Screen | `grim` (and the portal, `spectacle`, `gnome-screenshot`, `import`) | `PixelGet 100, 100` → `#12101b` |
| Windows | the **IPC of the compositor** (`hyprctl`, `swaymsg`, the D-Bus of KWin and of Mutter, COSMIC, `wmctrl` for the XWayland) | `WinExist`/`WinActive` answer with the window, and the controls of it come from the **AT-SPI** |
| Native calls | `dlopen`/`dlsym` + trampoline in `asm!` | 13 green cases on Windows, 14 green on the box |
| Windows DLLs | **raven** (an 18 KB PE, freestanding), and the **automatic Wine fallback** | the box gets to call Windows DLLs, through the PE of the tree or through `helper.exe` |
| COM | **D-Bus** on Linux, and the native shims (`Scripting.Dictionary`, `WScript.Shell`, `ADODB.Stream`) | a COM object of a Linux session is answered by the bus |
| The registry | the **Wine registry bridge** (`user.reg`, `system.reg`, `userdef.reg`) | `RegRead`, `RegWrite`, `RegDelete` and `Loop Reg` work on the box |
| The hook of the input | the **`evdev`** device of the keyboard (`/dev/input/event*`), with the `EVIOCGRAB` | the hotkeys, the hotstrings and the `InputHook` of the v2 |
| Files | `std::fs` | `FileAppend("hello", "ahk_probe.txt")` writes in the working directory |

Safety limits: `MAX_STEPS` **10 000 000**, `MAX_DEPTH` **1 000**,
`MAX_STACK` **8 MB**, `Sleep` ≤ **60 000** ms. The budget of the runner: **60 s**
for a script that comes on the standard input, and **none** for a script of a
file — the way the official AutoHotkey runs it; `--timeout=N` names another
one, and `--timeout=0` says that the script is a daemon. The JSON report:
`ok`, `steps`, `slow`, `output`, `console`, `warnings`, `notes`, `error`,
`error_line`, `exit_code`, `elapsed_ms`, `variables`.

### 3.4 What is still a sketch

**Nothing.** Every sketch of the first measurement is the real thing, and the
table of §3.5 is the measurement of them:

| File | State |
|---|---|
| `crates/ahk/src/hotkeys.rs` | the dispatcher is real: `run_fired` runs the function of the hotkey that the desktop saw, between the statements of the script |
| `crates/ahk-box/src/hotkeys.rs` | the watcher of the Linux box: the evdev device of the keyboard, the hotkeys, the hotstrings and the text that is eaten |
| `crates/ahk/src/files.rs` | the whole family of the files, of the folders and of the INI |
| `crates/ahk-box/src/files.rs` | the whole family, over the disk of the machine |
| `crates/ahk/src/date.rs` | `DateTime` and `WallClock`, and the clock of the machine |
| `crates/ahk/src/settings.rs` | the settings of the run |

And the classes: `Map`, `Array`, `Buffer` and `File` **work**; `Gui`, `Menu`
and `Hotkey` are carried too — the Windows backend draws them, the Linux box
draws them through the GTK helper of the window, and the macOS backend draws
them with AppKit.

### 3.5 The backends, and the gaps of each

The runtime is handed a `Desktop`, and the `Desktop` is the sum of the
capability traits: a method whose body in the trait refuses is a capability
that a backend has to carry, and a backend that does not implement it
inherits the refusal.

The instrument `scripts/dump-desktop-gaps.py` counts them, method by method.
**Measured on the tree** — the release 0.7.2 and the work of the hook of the
input and of the list-shaped control — with the runner built by
`cargo build --release -p ahk-cli`:

| The backend | The gaps | What they are |
|---|---|---|
| **windows** | **0** of 349 | the backend carries every method whose body in the trait refuses — including the hook of the input, `SetWindowsHookEx` with `WH_KEYBOARD_LL` and `WH_MOUSE_LL` (`crates/ahk-box/src/windows/inputhook.rs`) |
| **lab** (the Linux box of a Wayland session) | **0** of 349 | every method is carried, including the choice of an item of a list-shaped control, which goes through the GTK helper |
| **x11** | **0** of 349 | every method is carried, and the ones that are not about X11 are delegated to the box |
| **macos** | *not counted* | the instrument does not know this backend yet: it is `crates/ahk-box/src/macos/`, 12 files, and it carries the keyboard, the pointer, the screen, the windows, the dialogs, the hotkeys with their hotstrings and their `InputHook`, the sound, the object model of the session and the memory of the process with CoreGraphics, the Accessibility, Carbon, the AppleScript, the Mach and a helper of PyObjC |

**The sum of the gaps of the three backends that the instrument counts is
0.** Every one of the 349 methods that a backend can refuse is carried by
each of them.

**The two that were open, and how they closed.**

- **`gui_control_select`** — the choice of an item of a list-shaped control.
  The GTK helper had the pieces (`combo-items`, `combo-choice` and
  `combo-select`) but not the family that the trait asks for: the helper
  grew the three operations of it (`control-items`, `control-choice` and
  `control-select`), and they answer for a combo box, a list box, a drop-down
  list **and** a tab control — the items of a tab are the labels of its
  pages, and the chosen one is the page that is shown. The box and the X11
  backend carry it, and the X11 backend delegates it to the box the way it
  delegates the rest.
- **`input_hook_install`** — the hook of the input on Windows. The way of it
  is the low-level hook of the machine (`SetWindowsHookExW` with
  `WH_KEYBOARD_LL` and `WH_MOUSE_LL`), and the hook belongs to the thread
  that pumps the messages of the machine: so the install and the give-back
  are messages of the window of the hotkeys, and the procedure of that
  window does them. The names of the keys are the names of the v2, and the
  keys that a program injects are not the keys of the person: the official
  of v2.0.34 does not see them either, and the hook of the tree does not see
  them either. The hook also **captures** the keys, the way the documentation
  of the official says it does: the trait of the desktop carries the rules
  (`Keyboard::input_hook_capture`), the property `VisibleText` and the
  property `VisibleNonText` of the `InputHook` are the two of them, and a key
  that is a hotkey of the script is never taken away. The defaults are
  **measured**: the official of v2.0.34 and the tree answer the same — the
  keys that write text are taken away (`VisibleText` 0) and the keys that do
  not write it are seen (`VisibleNonText` 1) — and the record is in
  [`docs/corpus/hook-windows.tsv`](../corpus/hook-windows.tsv).

**The work that the Wayland session cost.** The Linux box of a Wayland session
carried 23 methods open while the compositor was the wall: 20 of the trait
`Windows` (the styles, the transparency, the messages of the machine and the
placement of a window of another program), and 3 more (the shape of the
cursor, the confinement of the pointer and the work area of a monitor). All of
them are carried now: the
listing of the windows comes from the **protocol of the compositor**
(`hyprctl`, `swaymsg`, the D-Bus of KWin and of Mutter, COSMIC, and
`wmctrl` for the XWayland), the work area of a monitor comes from the same
IPC, the shape of the cursor comes from XFixes, and the confinement of the
pointer is clamped by the runtime itself. The three backends that the
instrument counts carry **all the 349** methods each.

**The number of the windows was the size of the job on a Wayland session**,
and the job is done: the listing comes from the protocol of the compositor,
the controls of a window come from the accessibility bus, and the two are
joined by the `AT-SPI` that the AHK_X11 was the first to use — see §5.3.

### 3.6 The corpus of the reference scripts, run on both hosts

The surface says what the tree *carries*. It does not say what the tree
*answers*. The corpus that answers that question is the collection of the
scripts of a real user: **51 scripts in v2**, of
[the `ahk-scripts-v2` of jNizM](https://github.com/jNizM/ahk-scripts-v2),
that call the built-ins of the dialect the way a program does.

The instrument is `scripts/run-the-reference-scripts.py`: it runs each script
and answers with the verdict of it — `ok`, `refused` (with the message of the
refusal) or `blocked`. The third one is not a failure of the tree: the script
is inside a native call that waits for the machine, and the process has to be
killed. The script got that far, so its calls did not refuse.

The instrument asks the runner to answer the dialogs by itself (`--auto-ok`):
the `MsgBox` of the examples answers "OK" and the text of it goes to the
report, so **no `MsgBox` dialog of the corpus waits for a click**. The
official has no such flag, and a script of the corpus that shows a box waits
there for a person.

**The measurement.** The same corpus, the same instrument, the two hosts:

| The host | `ok` | `blocked` | `refused` | Past every call |
|---|---|---|---|---|
| **Windows** (the tree at 0.7.2, built here, the adapted corpus) | **51** | **0** | **0** | 51 of 51 |
| **the CachyOS box** | **32** | **0** | **19** | 32 of 51 |

The row of the box is the measurement of an earlier round, on the box and not
here: that run needs the Wine fallback and the desktop of the box, and the
tree has carried the native-call work of the macOS and of the FreeBSD since.
The row of Windows is the run of this round.

**The row of the box also predates the fix of the place of a value**: the
native call gave the callee a place of four bytes where the callee writes
eight, and the fix is in the `ahk-box` that the box runs as well, so the
nineteen refusals of that row may have moved.

The record of the run of Windows — the verdict and the reason of each of the
51 scripts — is in [`docs/corpus/windows-corpus.tsv`](../corpus/windows-corpus.tsv).

**The binary of that row is the tree built here, and not the published
asset.** The two are the same recipe with one flag apart: a build of the
tree asks for 23 DLLs, `vcruntime140.dll` and the seven `api-ms-win-crt-*`
of the Universal CRT among them, and the asset of v0.7.2 asks for 16, and
for neither, because the release links the C runtime into itself
(`-C target-feature=+crt-static`, `.github/workflows/release.yml`). The two
tables are otherwise the same but for five symbols of `kernel32.dll`
(`TlsAlloc`, `TlsFree`, `TlsGetValue`, `TlsSetValue`,
`InitializeCriticalSectionAndSpinCount`), and what they differ in is not
the tree: a clean checkout of the tag v0.7.2 and a clean checkout of the
master give the same table here, symbol for symbol, and the compiler moves
it by one. Both ask for the same two entries of Windows 8, so neither
starts on the Windows 7 of the lab;
[`scripts/xp/ahk_imports.py`](../../scripts/xp/ahk_imports.py) is the
instrument that reads the two tables.

**The nine refusals of the earlier round are closed: the 51 scripts of the
copy of the laboratory run to the end.** One of them was a gap of the tree
and the other eight were the script pointing at a machine that is not this
one; the list of what closed each one, with the measurements, is in
[pending.md](../pending.md) §3.6. The gap of the tree was the `ControlID` of
the `Control*` family: the v2 names a control by the handle of it, and the
tree resolved the number as the place of the control inside the window --
measured on the binary of v2.0.34, the `ControlGetPos(, , &w, &h, ctrl.Hwnd)`
answers `w=100 h=30` and the tree refused with "there is no control with the
number".

**All nine are the script pointing at the machine of whoever wrote it.**
Six need the domain `dc.contoso.com`; three name the machine -- the fixed
path of the official, the map of the adapter types and the handle table.

**The Windows 7 guest of the lab cannot host the shipped runner.** The
import table of `x86_64-pc-windows-msvc` 0.7.2 is 23 static imports and no
delay-loaded one, among them `bcryptprimitives.dll!ProcessPrng` and the
three `WaitOnAddress` symbols of `api-ms-win-core-synch-l1-2-0.dll`, and
the disk of the guest was read for both: the DLL is there (298 104 bytes,
2010) and exports six functions, none of them `ProcessPrng`; the api set is
there as `-l1-1-0` only. The loader resolves a static import before the
first instruction, so the binary is refused on the machine as the media of
the lab installs it. Measuring the corpus there needs a build of the
tier-3 `x86_64-win7-windows-msvc`, which `rustup target list` does not
carry ([platforms.md](../platforms.md), [windows-legacy.md](../windows-legacy.md)).
That is a fact about the runner, and it no longer holds the corpus back:
the six `NetworkManagement` scripts ask the server of this machine now, and
the 51 run here.

The `blocked` of a host that has no `--auto-ok` is **not** a failure: the
`MsgBox` of the examples opens a real dialog, the runtime cannot interrupt a
native call, and the process has to be killed. The script got that far, so
**its calls did not refuse**. How many are blocked depends on the machine —
the dialog waits for a click, and the machine dismisses it at its own pace —
and the sum of the two is the number that matters. The official is that host:
it has no `--auto-ok`, and it is the one that waits.

**The box got better, and the reason is the platform bridge.** It answered
**4** of the 51 before the automatic **Wine fallback** (`helper.exe`, with the
dynamic `VirtualAlloc`, the bidirectional marshaling of the `Buffer`, the
`#DllLoad`, `@read`/`@write`/`@lasterror`) and the `NumPut` of a hex string:
the number went to **32**, and the four `Gui` of the corpus are among them.
The record of it is in [`docs/pending.md`](../pending.md) §3.6.

**What the 19 refusals of the box are.** Every one of them is a *call of a
Windows API*, and the box answers them with the reason:

| The cause | How many | What it is |
|---|---|---|
| the limits of **Wine** | 9 | 7 Win32/NT functions or info classes that Wine does not implement, and 2 `NtQuerySystemInformation` calls where Wine answers `ReturnLength = 0` |
| the paths and the machine of the example | 7 | the hardcoded Windows paths and PIDs of the scripts, and the AD domain that is not there |
| the host itself | 3 | the `SERVFAIL` of the `DNSQuery` of a TXT record, the check of the build of Windows 10, and the COM of the `WindowsInstaller.Installer` |

Two of the refusals of the corpus are **not** about the platform at all, and
they are the same answer that the official gives: measured on the binary of
v2.0.34, the `for x in f()` of a function that returns nothing, and the
`for x in false`, are both refused with "Value not enumerable." The scripts
of the corpus fall into it because the file that they read
(`C:\Windows\Logs\CBS\CBS.log`) is not there, and because the group that they
ask for is not in the database of the session.

**So: the tree answers on Linux everything it answers on Windows, except the
calls of a Windows API.** That is the honest shape of a Linux build of a
Windows dialect: the difference is the platform, and the tree says so.

**What the corpus found in the tree.** The corpus is a test of the *tree*, and
it found defects that are **not** about the platform — they are the same on the
two hosts, and **all of them are closed**:

| The defect | The tree said | The official of v2.0.34 says |
|---|---|---|
| `SplitPath "C:\tmp\a.txt",,, &e` — a hole in the output parameters | "Parameter #2 of SplitPath requires a variable reference, but received a ." | writes "txt" into the `e` |
| `WinGetPos(, , , &h)` — a hole in the output parameters | "Parameter #1 of WinGetPos requires a VarRef, but received a ." | writes the height into the `h` |
| `FileOpen(path, "r-d")` — the group of the sharing | "Invalid parameter(s)." | opens the file, and the file does not share the delete |
| `GetKeyState("1JoyX")` — the name of a joystick | "Parameter #1 of GetKeyState is invalid." | the empty text, and the joystick is not there |
| `WinMove(, , , 200)` — a parameter that is left out | moved the window to the corner of the screen | keeps the place of the window |

The holes of the output parameters are closed in the four that the corpus
found — `SplitPath`, `WinGetPos`, `ControlGetPos` and `Gui.GetPos` /
`GetClientPos` — and so is the `try` without a `catch`, the shortcut of
`FileCreateShortcut` / `FileGetShortcut`, and the members of `Gui`,
`Gui.Control`, `Gui.List`, `Gui.ListView` and `Gui.StatusBar`.

And the four about the numbers of a buffer and about the memory of the
process, which were open and are closed too:

| The difference | The tree | The official of v2.0.34 |
|---|---|---|
| `NumGet(address, 0, "UInt")` — the address is one that a native call gave | reads the number that is there (`the_bytes_of_the_memory`) | reads the number that is there |
| the type `"UInt64"` | one of the types of a number | one of the types of a number |
| the type `"UInt*"`, `"Ptr*"`, … | one of the types of a number, and the number that is read is the one of the type without the mark | one of the types of a number, and the number that is read is the one of the type without the mark |
| a type that is not one of them | "Invalid parameter(s)." | "Invalid parameter(s)." |

**The two that the corpus left open: one of them is closed, and the other one
is closed now as well.** The property `Name` of a `Gui.Control` is the first:
the name of a control lives in the table of the object, it is the empty text
when the control is made, and the write of it renames the control there,
which is what the official does. The second was the `gui_control_select` — the
choice of an item of a list-shaped control — and the GTK helper grew the
three operations of the family, so the box and the X11 backend carry it
(§3.5). Everywhere else, the reason of a method that the desktop does not
carry is the reason of the **desktop**, and the tree says it as it is.

Three that the corpus did not find are **not** divergences at all, and they
were measured: the `OnExit` of a callback that takes no parameter is
refused by the official too, with the same words ("Invalid callback
function." -- the source of v2.0.34, `script.h:144`), because the
callback must be able to take the two parameters of the event; the
`global a, b` — a list of names — is accepted by the official and
declares the two names, and so does the tree; and the hotkey that fires
between the statements of the script is what AHK does.

**The map of everything that is not done** — the dialects, the
extensions, the platforms, the product and the process — is
[`docs/pending.md`](../pending.md).

The grammar of the mode of a `FileOpen` is the one of the source of v2.0.34
(`source/TextIO.cpp`, the function `BIF_FileOpen`), and the names of the
joysticks are the ones of the same release (`source/script2.cpp`, the function
`ConvertJoy`).

---

---

← [AHK_X11 comparison overview](../ahk-x11-comparison.md) | Next: [Support suggestions (§5)](ahk-x11-suggestions.md)
