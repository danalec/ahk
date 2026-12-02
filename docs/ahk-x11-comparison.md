# AHK_X11 × AHK — what the AHK_X11 already does, what our tree already does, and what is missing

> A document of comparison and of suggestions.
>
> - **AHK_X11** — <https://phil294.github.io/AHK_X11/> and
>   <https://github.com/phil294/AHK_X11>. A reimplementation of AutoHotkey for
>   Linux, written in Crystal, by Philip Waritschlager, **GPL-2.0**.
> - **AHK (this repository)** — AutoHotkey **v2.0.33** in Rust, in three
>   crates (`ahk`, `ahk-box`, `ahk-cli`), **Apache 2.0**.
>
> The sources of every claim are at the end of the document. What is
> **measured** on the box is marked as such; what is
> **read** from foreign code is marked as such; what is **inferred** is marked
> as an inference.
>
> **The state of the comparison.** The numbers of our side are measured on the
> release **0.7.1** of this tree (the commit `0d90c7d8`), with the runner
> built by `cargo build --release -p ahk-cli` and the instruments of §8 run
> against that binary. The AHK_X11 side is read from its own tree at the
> commit `e5c4f3b` of `master` — the commit that the upstream publishes, and
> the tree of the version 1.0.7 that the README declares.

---

## 0. How to read this document

The AHK_X11 and our tree are not the same thing, and the comparison only makes
sense after saying **what each one is**:

| | AHK_X11 | AHK (ours) |
|---|---|---|
| Goal | Bring AutoHotkey **v1.0.24** (2004) to Linux/X11 | Carry the **family** of the dialects of AutoHotkey — v1.1.37.02, v2.0.33, **v2.1**, **KeySharp**, AHK_H — on the **family** of the platforms: Windows, Linux/Wayland, Linux/X11, macOS, and the FreeBSD path |
| Dialect | **Legacy v1**: `x = 1`, `MsgBox, texto`, `%var%`, pseudo-arrays | **v2.0.33** by default (`x := 1`, `MsgBox texto`, classes, objects, methods, `&`), plus **v1.1.37.02** behind `--dialect=v1`, the **v2.1** mechanisms behind `--dialect=v2.1`, and the **KeySharp** extensions behind `--dialect=ks`. A script that names its dialect in `#Requires` is **detected**: the flag is not needed |
| Language | Crystal 1.5.1 (single binary) | Rust (3 crates, `no_std` core) |
| Surface | 226 v1 commands — 127 done (56%), 15 new, 11 removed, 70 to do | **843** entries of the v2.0.33 (v1: **474**, v2.1: **877**, KeySharp: **979**) — **every one of them answers with a value**: 0 refused, 0 pending |
| Windows | Full X11 (xdotool fork): activation, moving, resizing, minimizing, closing | **Complete on Windows** and on **macOS** (no method of the desktop is open on the Windows backend); on Wayland the compositor does not expose a list of windows, and the **AT-SPI** is the way in |
| Injection | XTEST (through `x_do`) | **uinput** (our own keyboard and pointer) + `grim` for the screen |
| GUI | GTK3 (windows, `MsgBox`, `InputBox`, `Menu`, `ToolTip`, `TrayTip`) | `Gui`/`Menu`/`Hotkey` **carried**: the Windows backend draws them, the Linux box draws them through the GTK helper of the window, and the macOS backend draws them with AppKit |
| Classes | None (v1 has none) | `Map`, `Array`, `Buffer`, `File`, `Func`, `Gui`, `Menu`, `Hotkey`, `Object` |
| Concurrency | Cooperative, interruptible threads (`src/run/thread.cr`) | The cooperative model of the v2 is **carried**: `Critical`, `A_IsCritical`, `Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`, and the stack of the frames of a thread |
| License | GPL-2.0 | Apache 2.0 |

**The conclusion in one line**: the AHK_X11 is *old in the dialect and complete
on the screen*; we are *new in the dialect and complete on the screen on every
platform we carry*. The division that used to be open — *the Wayland box* — is
**closed**: the three backends that the instrument counts — **Windows**, the
**Linux box of a Wayland session**, and the **X11 backend** — carry **all the
391** methods of the desktop that a backend can refuse, and there is no gap
left between them (§3.5).

### 0.1 The objectives, side by side

The AHK_X11 has **one** objective — bring the dialect of **v1.0.24** to
**X11** — and it reached it: the 127 commands that it declares done are done,
and the README says that it will never be a full compatibility.

Our tree has **three** objectives, and they are the three axes of this
comparison:

| The axis | AHK_X11 | AHK (ours) | The state |
|---|---|---|---|
| **The dialect** | one, frozen: **v1.0.24** | the family: **v1.1.37.02** (474 names), **v2.0.33** (843), **v2.1** (877), **KeySharp** (979), and **AHK_H** | the four that are measured answer with **0 refused**; the AHK_H is in the phases H0–H8 |
| **The platform** | one: **X11** — no Wayland, no macOS, no Windows | the family: **Windows**, **Linux/Wayland**, **Linux/X11**, **macOS**, and the **FreeBSD** path (the X11 backend; the keyboard and the pointer refuse there) | four backends in the tree; the three that the instrument counts leave **no method** open |
| **The product** | a binary, an AppImage, an AUR package, a graphical installer, a compiler, a Window Spy, a REPL | a runner with a **JSON report**, an **MCP** server, `--compile`, `--spy`, `--check`, and a core that compiles without `std` | closed: the flags run |

The objective of the AHK_X11 is **not** the objective of this tree, and that
is the whole of the comparison: it brought a **dead dialect** to **one
platform**, and it did it well. This tree carries **the living dialects** to
**every platform**, and the AHK_X11 is still the reference of **what a Linux
AHK has to do** — the X11 backend of the tree, the AT-SPI layer, the GTK
helper and the recipes of §5.4 all came from reading it.

---

## 1. The AHK_X11 on one page

### 1.1 Technical sheet

- **Repository**: <https://github.com/phil294/AHK_X11> — branch `master`,
  Crystal 1.5.1, `shard.yml` at version **1.0.7**. The documentation describes
  the dialect of AutoHotkey **v1.0.24**, which is what it implements.
- **The state of it**: the commit of `master` is `e5c4f3b`
  (*"document #XGrabRoot"*), and it is the commit that the upstream publishes:
  `git ls-remote origin HEAD` answers with the same
  hash. The project is **not dead** — it is **finished**: the last four
  commits are the version 1.0.7, a bump of a dependency, the exit of the REPL
  at the EOF, and a fix of an issue. The tree has **192** files of Crystal
  under `src/` and **14** example scripts under `docs/`.
- **Authorship**: Philip Waritschlager, GPL-2.0. The original AutoHotkey
  documentation is by Chris Mallett (AutoIt).
- **Dependencies** (all Crystal, no external runtime for the core): `x11`
  (fork `phil294/x11-cr`), `xtst` (the XTEST extension), `x_do` (fork of
  xdotool), `gtk3`, `atspi` (accessibility), `notify` (notifications),
  `tasker` (command line).
- **Packaging**: single binary; `ahk_x11.AppImage`; `shard` publishes the AUR
  package (`ahk_x11`, `ahk_x11-bin`, `ahk_x11-git`); graphical installer;
  `.desktop` files and `mime.xml` to associate `.ahk`; compiler to a standalone
  executable (`--compile`).
- **Execution modes**: `ahk_x11 script.ahk`, `ahk_x11 < script.ahk` (stdin),
  `--repl` (interactive console), `--compile`, `--windowspy`, shebang
  (`#!/caminho/ahk_x11`), and `DISPLAY=` to run *headless* (no GUI).
- **Hard requirement**: **X11**. Wayland is not supported (issue #2 of the
  project). Ubuntu 22.04+ and Wayland by default are the hard case.

### 1.2 Official numbers (the README of the project)

```
DONE      56% (127/226)
NEW       7%  (15/226)
REMOVED   5%  (11/226)
TO DO     31% (70/226)
```

The README also says: *"Currently about 80% of work of getting there is done"*,
with the declared goal of 80% of functional parity.

### 1.3 What it is, and what it is not

It is a **reimplementation of AHK v1.0.24**, complete enough to run real
scripts, but without the modern inventions of AHK:

- **No expressions** — only the legacy syntax (`x = %y%`, `MsgBox, texto`).
- **No classes nor objects** — `class MyClass {}` does not exist; only
  variables.
- **No real arrays** — pseudo-arrays with `StringSplit` + `StringTrimLeft`,
  exactly as the original documentation did.
- **No functions** — `Gosub` and labels; `#DefineCommand` is the improvised
  substitute.
- **`#NoEnv` is the default** — the environment is not injected into the
  variables.
- **All the arguments are evaluated at runtime**, even the static ones.

**The same v1, in our tree.** The tree carries the **v1 dialect** — **474**
names of the v1.1.37.02, 0 refused (§3.2) — so the list above is a list of the
limitations of the **dialect**, not of the tree. What the tree puts on top of
it, measured against the release 0.7.1:

| The limitation of the AHK_X11 | Our v1 dialect | Our v2 (the default) |
|---|---|---|
| **No expressions** | **the expressions work**: `x := 1 + 2` is an `Assign` of the value 3 | expressions are the language |
| **No classes nor objects** | the v1 has none by the spec, and the tree keeps the spec: `Gui`, `Menu` and `Hotkey` are commands, `Object` and `Func` are functions | classes, objects, methods, `Prototype`/`Base`, the `is` operator, the `Obj*` family |
| **No real arrays** | the `StringSplit` of the tree gives a **real** `Array` — the report of the run shows `colorarray` as an object of the class `array` with the three items — so the pseudo-variable `ColorArray2` is not needed | `Array` is a class of the first kind |
| **No functions** | the functions of the v1.1 are there: `WinExist` beside `IfWinExist`, `Object`, `Func` | functions everywhere |
| **`#NoEnv` is the default** | the same: `%A_AhkProbeEnv%` is the empty text | the environment is explicit; `EnvGet` is a command of the v1 and a function of the v2 |
| **the arguments are evaluated at runtime**, even the static ones | the commands of the legacy form take the text as it is, and the tree answers the same as the **official v1.1.37.02** on the three cases that were measured against it: the relative path of `FileAppend` (the same file, the same text), the absolute path (neither of them writes it), and the literal as the source of `StringSplit` (neither of them accepts it) | — |

That is, in itself, the **biggest lesson** the AHK_X11 has for us: it proves
that the hard part of an AHK for Linux is not the language, it is the
**screen**. And it proves the **cost** of being stuck to a dead dialect: half
of the effort spent on v1 compatibility is effort that v2 solves another way.

The tree answered that lesson in both halves: the screen is carried on every
platform (§3.5), and the dialect is the living one — the v2, the v2.1 and the
KeySharp, with the v1 beside them for the scripts that come from Windows
(§3.2).

---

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
  Measured on the binary of the v2.0.33 (`window.cpp:490-494`): *"User passed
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
  The language is **v2.0.33**, read from the binary: **843** entries of
  surface, in **795** distinct names (the *class* is part of the name —
  `Gui.Add` and `Hotkey.Add` are two), or **713** distinct plain names: the
  305 entries of a method are 189 names, each one in the table of its class.
  There are **22** class member tables, plus the operator table.
- **`ahk-box`** — the box: uinput keyboard, uinput pointer, `grim`, the IPC of
  the compositor, `dlopen`, the *raven*, files. It carries **four** backends:
  the desktop of
  the Linux box (`desktop.rs`, 8 651 lines), the **X11** backend (`x11.rs`,
  7 483 lines), the **Windows** backend (`windows/`, 4 158 lines and the rest
  of the directory) and the **macOS** backend (`macos/`, 10 files).
- **`ahk-cli`** — the runner: script on stdin, JSON report on stdout, pid file
  for the emergency stop.

The runtime is handed a `Desktop`, which is the sum of **sixteen** capability
traits: `Keyboard` (18 methods), `Pointer` (10), `Screen` (16), `Windows`
(193), `Processes` (18), `Files` (40), `Clipboard` (5), `Timers` (2),
`Hotkeys` (5), `Native` (7), `Com` (13), `Pictures` (2), `Network` (3),
`Sound` (11), `Machine` (44) and `Dialogs` (5) — **392** methods, of which
**391** have a body that a backend can refuse. There is no default
implementation: every implementor writes the sixteen.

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
on the release 0.7.1):

| The dialect | The flag | The entries | Answer with a value | Refused | Pending |
|---|---|---|---|---|---|
| **v2.0.33** | the default | **843** | 843 | 0 | 0 |
| **v1.1.37.02** | `--dialect=v1` | **474** | 474 | 0 | 0 |
| **v2.1** (alpha) | `--dialect=v2.1` | **877** | 877 | 0 | 0 |
| **KeySharp** | `--dialect=ks` | **979** | 979 | 0 | 0 |

A script that names its dialect in `#Requires` is **detected** by the runner,
so the flag is not needed for it: `#Requires AutoHotkey v2.1*` speaks v2.1 by
itself. The flag overrules the script, and nothing else.

The **843 names** of the surface are the ones of the v2.0.33, measured on the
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
**Measured on the tree** — the release 0.7.1 and the work of the hook of the
input and of the list-shaped control — with the runner built by
`cargo build --release -p ahk-cli`:

| The backend | The gaps | What they are |
|---|---|---|
| **windows** | **0** of 391 | the backend carries every method whose body in the trait refuses — including the hook of the input, `SetWindowsHookEx` with `WH_KEYBOARD_LL` and `WH_MOUSE_LL` (`crates/ahk-box/src/windows/inputhook.rs`) |
| **lab** (the Linux box of a Wayland session) | **0** of 391 | every method is carried, including the choice of an item of a list-shaped control, which goes through the GTK helper |
| **x11** | **0** of 391 | every method is carried, and the ones that are not about X11 are delegated to the box |
| **macos** | *not counted* | the instrument does not know this backend yet: it is `crates/ahk-box/src/macos/`, 10 files, and it carries the keyboard, the pointer, the screen, the windows, the dialogs, the hotkeys and the sound with CoreGraphics, AppKit and Foundation |

**The sum of the gaps of the three backends that the instrument counts is
0.** Every one of the 391 methods that a backend can refuse is carried by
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
  of v2.0.33 does not see them either, and the hook of the tree does not see
  them either. The hook also **captures** the keys, the way the documentation
  of the official says it does: the trait of the desktop carries the rules
  (`Keyboard::input_hook_capture`), the property `VisibleText` and the
  property `VisibleNonText` of the `InputHook` are the two of them, and a key
  that is a hotkey of the script is never taken away. The defaults are
  **measured**: the official of v2.0.33 and the tree answer the same — the
  keys that write text are taken away (`VisibleText` 0) and the keys that do
  not write it are seen (`VisibleNonText` 1) — and the record is in
  [`docs/corpus/hook-windows.tsv`](corpus/hook-windows.tsv).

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
instrument counts carry **all the 391** methods each.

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
refusal) or `blocked`. The third one is not a failure of the tree: the
`MsgBox` of the examples opens a real dialog on Windows, and the runtime
cannot interrupt a native call, so the process has to be killed. The script
got that far, so its calls did not refuse.

**The measurement.** The same corpus, the same instrument, the two hosts:

| The host | `ok` | `blocked` | `refused` | Past every call |
|---|---|---|---|---|
| **Windows** (the release 0.7.1) | **26** | **10** | **15** | 36 of 51 |
| **the CachyOS box** | **32** | **0** | **19** | 32 of 51 |

The record of the run of Windows — the verdict and the reason of each of the
51 scripts — is in [`docs/corpus/windows-corpus.tsv`](corpus/windows-corpus.tsv).

The `blocked` of the Windows host is **not** a failure: the `MsgBox` of the
examples opens a real dialog, the runtime cannot interrupt a native call, and
the process has to be killed. The script got that far, so **its calls did not
refuse**: 36 of the 51 scripts got past every call of them on Windows. How
many are blocked depends on the machine — the dialog waits for a click, and
the machine dismisses it at its own pace — and the sum of the two is the
number that matters.

**The box got better, and the reason is the platform bridge.** It answered
**4** of the 51 before the automatic **Wine fallback** (`helper.exe`, with the
dynamic `VirtualAlloc`, the bidirectional marshaling of the `Buffer`, the
`#DllLoad`, `@read`/`@write`/`@lasterror`) and the `NumPut` of a hex string:
the number went to **32**, and the four `Gui` of the corpus are among them.
The record of it is in [`docs/pending.md`](pending.md) §2.4.

**What the 19 refusals of the box are.** Every one of them is a *call of a
Windows API*, and the box answers them with the reason:

| The cause | How many | What it is |
|---|---|---|
| the limits of **Wine** | 9 | 7 Win32/NT functions or info classes that Wine does not implement, and 2 `NtQuerySystemInformation` calls where Wine answers `ReturnLength = 0` |
| the paths and the machine of the example | 7 | the hardcoded Windows paths and PIDs of the scripts, and the AD domain that is not there |
| the host itself | 3 | the `SERVFAIL` of the `DNSQuery` of a TXT record, the check of the build of Windows 10, and the COM of the `WindowsInstaller.Installer` |

Two of the refusals of the corpus are **not** about the platform at all, and
they are the same answer that the official gives: measured on the binary of
v2.0.33, the `for x in f()` of a function that returns nothing, and the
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

| The defect | The tree said | The official of v2.0.33 says |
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

| The difference | The tree | The official of v2.0.33 |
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
function." -- the source of v2.0.33, `script.h:144`), because the
callback must be able to take the two parameters of the event; the
`global a, b` — a list of names — is accepted by the official and
declares the two names, and so does the tree; and the hotkey that fires
between the statements of the script is what AHK does.

**The map of everything that is not done** — the dialects, the
extensions, the platforms, the product and the process — is
[`docs/pending.md`](pending.md).

The grammar of the mode of a `FileOpen` is the one of the source of v2.0.33
(`source/TextIO.cpp`, the function `BIF_FileOpen`), and the names of the
joysticks are the ones of the same release (`source/script2.cpp`, the function
`ConvertJoy`).

---

## 4. Comparison

### 4.1 Coverage by area

| Area | AHK_X11 | AHK (ours) | State on our side |
|---|---|---|---|
| **Hotkeys** | ✅ XGrabKey, v1 options, remapping, BlockInput | ✅ the watcher of the device (`crates/ahk-box/src/hotkeys.rs`) | ✅ carried |
| **Hotstrings** | ✅ word engine | ✅ the word engine of the tree, and the text that is eaten | ✅ carried |
| **Threads** | ✅ cooperative, interruption, priority | ✅ the cooperative model of the v2: `Critical`, `A_IsCritical`, `Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`, the frames of a thread | ✅ carried — the map is in [`docs/pending.md`](pending.md) §2.6 |
| **Sending keys** | ✅ XTEST, `Send`/`SendRaw` | ✅ **uinput** (better for Wayland), with the XKB layouts of `libxkbcommon` and the Unicode input (`Ctrl+Shift+U`) | ✅ ahead |
| **Mouse** | ✅ XTEST | ✅ absolute **uinput** | ✅ ahead |
| **Screen** | ✅ `XGetImage` | ✅ **`grim`** (Wayland), and the portal, `spectacle`, `gnome-screenshot` and `import` | ✅ ahead |
| **Windows** | ✅ complete (xdotool fork) | ✅ **complete on Windows** and on macOS; on Wayland the listing comes from the **IPC of the compositor** (Hyprland, Sway, KWin, Mutter, COSMIC) | ✅ carried |
| **Controls (AT-SPI)** | ✅ text, position, click | ✅ **AT-SPI on the Linux box** (`crates/ahk-box/src/atspi.rs`, 1 019 lines) | ✅ carried |
| **GUI / dialogs** | ✅ complete GTK3 | ✅ the GTK helper of the window, the Windows backend, and AppKit on macOS | ✅ carried |
| **Files** | ✅ 15 commands | ✅ **the whole trait** (40 methods) on the Linux box | ✅ carried |
| **INI** | ✅ | ✅ | ✅ carried |
| **Sound** | ✅ ffplay/vlc/paplay/amixer | ✅ the ladder of the AHK_X11, and the mixer | ✅ carried |
| **Environment** | ✅ `EnvGet`/`EnvSet` | ✅ | ✅ the same |
| **Processes** | ✅ `Run`/`RunWait`/`RunAs`/`Shutdown` | ✅ the whole trait (18 methods) on the Linux box | ✅ carried |
| **`DllCall`** | ✅ the FFI of Crystal (v1) | ✅ **dlopen + trampoline, v2, and the raven** | ✅ far ahead |
| **Binary (`NumGet`/`NumPut`)** | ✅ | ✅ over the `Buffer` class | ✅ carried |
| **Clipboard** | ✅ GTK + exponential back-off | ✅ `wl-copy`/`wl-paste`, `xclip`/`xsel` | ✅ carried |
| **COM / OLE** | ❌ (a Windows thing) | ✅ **COM on Windows**, **D-Bus on Linux**, and the native shims (`Scripting.Dictionary`, `WScript.Shell`, `ADODB.Stream`, `WinHttp.WinHttpRequest`) | ✅ far ahead |
| **The hook of the input** | ✅ `BlockInput` | ✅ the `evdev` hook on Linux, and the low-level hook of the machine on Windows (`WH_KEYBOARD_LL` and `WH_MOUSE_LL`), with the capture of the official | ✅ carried |
| **Compiler for .exe** | ✅ | ✅ **`ahk --compile`** (the executable carries the script) | ✅ carried |
| **REPL / Window Spy / installer** | ✅ | ✅ **the Window Spy** (`ahk --spy`); the REPL is not carried (`--check` is) | the REPL is out of scope |

The table is measured with `scripts/dump-desktop-gaps.py`: the number of the
gaps of each backend is in §3.5.

### 4.2 The names that changed from v1 to v2

**A script of the AHK_X11 runs in our tree.** The tree carries the **v1
dialect** — **474** names of the v1.1.37.02, 0 refused — and the script names
its dialect in `#Requires`, or the runner is told with `--dialect=v1`. The
proof, on the release 0.7.1, with the legacy syntax of the AHK_X11:

```ahk
#Requires AutoHotkey v1.1.37.02
Colors = alpha,beta,gamma
StringSplit, ColorArray, Colors, `,
```

```
{"ok":true,"steps":[{"line":1,"op":"requires","detail":"this runtime is the v1 dialect, and it meets AutoHotkey v1.1.37.02","ok":true},{"line":2,"op":"LegacyAssign","detail":"Colors = alpha,beta,gamma","ok":true},{"line":3,"op":"stringsplit","detail":"array","ok":true}]}
```

The same script under the v2 is refused, and it says why: *"This script
requires AutoHotkey v1.1.37.02."*

**One difference of the arrays.** The AHK_X11 has no array, and its recipe is
the pseudo-array of the v1.0.24: `StringSplit` + `StringTrimLeft` over
`ColorArray%a_index%`. Our v1 dialect gives a **real** `Array` — the report
of the run above shows `colorarray` as an object of the class `array` with the
three items — so the pseudo-variable `ColorArray2` is not needed, and the
script that uses it has to be changed to the real one.

What follows is the table of the names that change **when the script moves to
the v2**, and the v2 is the default of the tree:

| v1 (AHK_X11) | v2 (ours, the default) | Note |
|---|---|---|
| `MsgBox, texto` | `MsgBox texto` | the comma is no longer a separator |
| `PixelGet` | `PixelGetColor` | |
| `Upper` / `Lower` | `StrUpper` / `StrLower` | |
| `StringLen` | `StrLen` | |
| `StringMid` / `StringLeft` / `StringRight` | `SubStr` | three in one |
| `StringTrimLeft` / `StringTrimRight` | `LTrim` / `RTrim` | |
| `StringSplit` | `StrSplit` | |
| `StringReplace` | `StrReplace` | different signature (v2 has the *case sense* and writes the number of replacements) |
| `StringGetPos` | `InStr` | |
| `IfWinExist` | `WinExist` | |
| `IfWinActive` | `WinActive` | |
| `MouseClick` | `Click` | |
| `FileSelectFile` | `FileSelect` | |
| `FileSelectFolder` | `DirSelect` | |
| `VarSetCapacity` | `VarSetStrCapacity` | only the text one |
| `IfMsgBox` | — | does not exist in v2 |
| `Transform` | — | does not exist in v2 |
| `RegExGetPos` | — | does not exist in v2 |
| `EnvGet` | `EnvGet` | in v1 it was needed; in v2 as well |
| `Hotstring` | `Hotstring` | a command, not a directive |
| `Gui, Add` | `Gui.Add` | a class, not a command |
| `Menu` | `Menu` | a class, not a command |

### 4.3 What the AHK_X11 does that we refuse — and why

Two refusals of ours that **must not** be reverted:

1. **Injection through XTEST.** The AHK_X11 injects through XTEST because it
   lives in X11. We use uinput, which is what works on Wayland — and what the
   box measured.
2. **`DllCall` in the v1 style.** The AHK_X11 serializes everything as text
   because its variables are text. Our `DllCall` has types, conventions, and
   writes back — it is the v2 version.

And the ones that **were** a refusal and are not any more:

3. **The list of the windows on a Wayland session.** The compositor does not
   expose it the way the X server exposes it, and the AHK_X11 manages because
   X11 does. The tree has the answer in two pieces: the **IPC of the
   compositor** (`crates/ahk-box/src/wayland/compositor.rs`) gives the listing,
   the activation, the move, the always-on-top and the minimize, and the
   **AT-SPI** (`crates/ahk-box/src/atspi.rs`) gives the controls of the window
   and the text of it.
4. **The clipboard.** It refused for want of the trait, not because of a real
   limitation of the platform. `wl-paste`/`wl-copy` solve it on Wayland,
   `xclip`/`xsel` on X11, and the trait is there now.
5. **The registry.** The AHK_X11 removes `RegRead`, `RegWrite` and `RegDelete`
   because they are Windows. The tree carries them on Linux through the **Wine
   registry bridge** (`crates/ahk-box/src/registry.rs`): `user.reg`,
   `system.reg` and `userdef.reg` of the prefix.

### 4.4 What we do that the AHK_X11 does not

- **The family of the dialects**, not one frozen dialect: **v1.1.37.02**
  (474 names), **v2.0.33** (843), **v2.1** (877) and **KeySharp** (979) — and
  **AHK_H** in the phases H0–H8. KeySharp alone adds **130** names that v2 does
  not have, and v2.1 adds **28** (`Module`, `Struct`, `Throw`, `Props`,
  `PropRef`, the typed integers and floats).
- **The full dialect of v2.0.33**: expressions, classes, objects, methods,
  reference by `&`, `Prototype`/`Base`, the `is` operator, the `Obj*` family.
- **The classes of the tree**: **24** modules under `crates/ahk/src/classes/`,
  covering the **62** classes of the surface of v2 and their **22** member
  tables: `Map`, `Array`, `Buffer`, `File`, `Func`, `Gui` (and its nested
  classes), `Menu`, `Hotkey`, `InputHook`, `Object`, `Error`, `Enumerator`,
  `ComValue`, `ClipboardAll`, `Thread`, `Timer`, `Module`, `VarRef`, `PropRef`,
  `RegexMatchInfo`, `KeyInfo`.
- **Precedence and semantics measured against the binary** (`-2 ** 2` is -4;
  `"a" 1 + 2` is `"a3"`).
- **`no_std` core**: the language compiles for a target without a standard
  library.
- **The JSON report**: every step, every note, the line of the error, the
  limits.
- **Guard rails** instead of threads: a script that gets lost is stopped with
  the line of the error.
- **The `DllCall`** that talks to `.so` **and** to Windows DLLs, on Linux,
  through a PE of its own.
- **COM on Windows, D-Bus on Linux**, and the native shims that make
  `Scripting.Dictionary`, `WScript.Shell` and `ADODB.Stream` work without a
  Windows underneath.
- **The product**: `--compile` (an executable that carries the script),
  `--spy` (the Window Spy), `--check` (the load without the run) and the
  **MCP server** (`ahk --mcp`) that answers the same questions to an agent.

### 4.5 The lessons of method

1. **The screen is the work; the language is what is already done.** The
   AHK_X11 spent years on X11/GTK/AT-SPI and is still a v1. We have the right
   language, and the capabilities are missing. *Both halves of that sentence
   are now true of us: the capabilities are not missing any more.*
2. **Refusing with the reason is a product decision, not an engineering one.**
   The AHK_X11 refuses what it does not do (`EnvUpdate`, `RegRead`) by removing
   the command. We answer with the reason — more honest, and it is the rule of
   the project (*"A question that cannot be answered fails, with the
   reason. It does not answer false."*).
3. **Accessibility is the way to the controls on Wayland.** The AT-SPI is
   D-Bus, not X11. The AHK_X11 has that piece done and measured, and it is
   what the tree reads on the box. *The listing of the windows, though, comes from
   the compositor itself — the AT-SPI alone does not give it.*
4. **Hotkeys without a window server are half the value.** The AHK_X11 has
   both; we have the input and the hook — the `evdev` device of the keyboard on
   Linux, `SetWindowsHookEx`-free on Windows, where the one method of the
   hook is still open (§3.5).

---

## 5. Suggestions: how to support the AHK_X11

### 5.0 The rule: the **capabilities** are ported, not the mechanism

The mechanism of the AHK_X11 (XTEST, XGrabKey, `XGetImage`, GTK3, the
`dlopen` of Crystal) is the mechanism of **X11**, and our target is
**Wayland**. Porting the mechanism would be a step backwards.

What is ported is the **contract**:

- What each command does, with which arguments, and which error it gives.
- The **options** that the command accepts (`CoordMode`, `SendMode`,
  `SetKeyDelay`, `DetectHiddenWindows`, the hotkey options `t/c/p/i/w`).
- The **recipes** that the users write (§5.4).

And the **seam** where the capability sits already exists: the traits of
`Desktop` are the thread. `Hotkeys`, `Clipboard` and `Windows` already have the
right method and the right signature — the body is there.

### 5.1 Wave 1 — what gives results already, with little risk

| # | Suggestion | Where | Effort | Impact | State |
|---|---|---|---|---|---|
| 1 | **Real clipboard** — `wl-paste`/`wl-copy` (Wayland), `xclip`/`xsel` (X11) | `crates/ahk-box/src/desktop.rs`, `impl Clipboard` | **S** | `Clipboard`, `ClipWait` (with a timeout), and the "copy, transform, paste" recipe | ✅ done |
| 2 | **Sound** — `amixer` for the volume, `ffplay`/`paplay`/`aplay` to play, exactly the ladder of the AHK_X11 | new trait `Sound` in `ahk::desktop`, `impl Sound for LabDesktop` | **S** | `SoundGet`, `SoundSet`, `SoundPlay`, `SoundBeep` come out of the refusal | ✅ done |
| 3 | **`NumGet` / `NumPut`** — over the `Buffer` class, which already exists and works | `builtins.rs`, `classes/buffer.rs` | **S** | Two names that v2 has, and that the `Buffer` already supports, come out of the refusal | ✅ done |
| 4 | **Finish the `Files`** — the whole trait of 40 methods | `crates/ahk-box/src/files.rs` + `crates/ahk/src/files.rs` | **M** | `FileCopy`, `FileMove`, `FileGetAttrib`, `FileSetAttrib`, `FileGetTime`, `FileSetTime`, `IniRead`, `IniWrite`, `IniDelete` come out of the refusal | ✅ done |
| 5 | **`FormatTime` / `DateAdd` / `DateDiff`** — `system_wall_clock()` stopped returning `None` | `crates/ahk/src/date.rs` | **M** | The real date, and `A_Year`, `A_Month`, `A_Day`, `A_Hour`, `A_Min`, `A_Sec`, `A_MSec`, `A_Now`, `A_NowUTC` | ✅ done |
| 6 | **`ahk --surface`** — a command that prints the table of the names with the state of each one (real / refusal / reason) | `crates/ahk-cli/src/main.rs` | **S** | It makes the debt visible; the measurement is **843/0** and it is in one line of code | ✅ done |

Item 6 is the cheapest of all and the most useful: it turns "what is missing"
from an opinion into a number. And the number it prints is only the number of
the *names*: the number of the *capabilities* is the one of
`scripts/dump-desktop-gaps.py`, and that one is in §3.5.

**The state of this wave.** The six items are done: the clipboard
(1), the sound (2), the `NumGet` and the `NumPut` (3), the `Files` (4) and the
`FormatTime` with the `DateAdd` and the `DateDiff` (5) came out of the refusal
in the block of section 25 of the notes, and the `ahk --surface` (6) now
prints the state of each of the v2 names.

### 5.2 Wave 2 — hotkeys, threads, hotstrings

This is the wave that **changes the product**: without hotkeys, an AHK is a
command line program that fiddles with the mouse.

**The seam already exists.** `ahk::desktop::Hotkeys` already has
`register_hotkey`, `unregister_hotkey`, `hotkeys` and `fired_hotkey`, and the
documentation of the trait says what the runtime expects:

> *"the desktop watches the keyboard and says which of the hotkeys it
> registered was pressed; the runtime owns the function that the hotkey runs,
> and asks this between the statements of the script."*

The hook is drawn, and **the body is there now**: the dispatcher of
`crates/ahk/src/hotkeys.rs` runs the function of the hotkey that the desktop
saw, and the watcher of `crates/ahk-box/src/hotkeys.rs` watches the device.

| # | Suggestion | Detail | State |
|---|---|---|---|
| 7 | **Hotkey backend for X11** | `XRecord` (or `XGrabKey` as the AHK_X11) + `XTest`. It serves plain X11, and it is what allows testing without Wayland | ✅ done |
| 8 | **Hotkey backend for Wayland** | There is no global grab in Wayland. The way is **uinput** + an `evdev` watcher (what `ydotool`/`wtype` do), or a portal. The cost is the same that we already paid for the keyboard: it is a device | ✅ done |
| 9 | **Hotstrings** | `Hotstring` is a v2 command and it depends on the hotkeys: it is a hook that rewrites the text when the word matches | ✅ done |
| 10 | **Hotkey options** | `t` (transparent), `c` (context-sensitive), `p` (physical), `i` (ignore modifiers), `w` (wildcard), `x` (custom), `h` (hook) | ✅ done |
| 11 | **`Hotkey` as a class** | The v2 `Hotkey` class has 35 methods (`Start`, `Stop`, `Wait`, `KeyOpt`, `OnKeyDown`, …) | ✅ done |
| 12 | **Threads: the cooperative model of the v2** | The v2.0.33 has the cooperative model too: `Critical`, `Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`, the priority of a timer, and the interruption of the current thread by a new one | ✅ done: the phases P1–P5, the map is in [`docs/pending.md`](pending.md) §2.6 |

About item 12, the measurement says that the v2 has the cooperative model as
well: its `Critical` stops the timers of the thread, the priority of a timer
has to be at least the priority of the thread that wants to interrupt it,
and the events that arrive while a thread is uninterruptible are buffered and
launched after it ends. The tree carries **all of it** now: the `Critical` of
the v2 (the function, not only the command of the v1), `A_IsCritical`,
`Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`, and the stack
of the frames of a thread. The evidence is the **six probes** of
`scripts/thread-probes/` (against the official v2.0.33) and the **20** unit
tests of `crates/ahk/tests/threads.rs`.

The event loop that the note below imagined is the one that the dispatcher of
the hotkeys is: between the statements, the runtime asks the desktop for a
fired hotkey, an expired timer, or an event, and the script keeps being a
script — the difference is that the runtime can *interrupt* the current
statement to dispatch the event. The JSON report keeps every step readable by
machine.

### 5.3 Wave 3 — windows, controls and GUI

**The refusal of windows is not the state of the box any more.** The Wayland
compositor of the box does not expose a list of windows to D-Bus, and the
Xwayland of gamescope reports an empty list of clients — so the way in is the
**IPC of the compositor itself**, and the tree speaks it.

What the AHK_X11 teaches is that there are **three ways**, and the tree took
all of them:

| Way | Mechanism | Works on Wayland? | Effort |
|---|---|---|---|
| **A. X11 backend** | `xprop` + `xdotool`/`x_do` | No (but it works on X11) | **S** — the box already speaks `xprop` |
| **B. Portal / compositor** | `xdg-desktop-portal`, the D-Bus of COSMIC | Yes, if the compositor exposes it | **M** — depends on the compositor |
| **C. AT-SPI** | D-Bus, the accessibility protocol | **Yes** | **M** — the AHK_X11 has 20 KB of reference |

**Way C is the most interesting.** The AT-SPI is the layer that the AHK_X11
uses for `ControlGetText`, `ControlSetText`, `ControlGetPos`, `ControlClick`
and for the `WinText` of `WinGetText`. And it is a **D-Bus** protocol, which
is exactly what Wayland preserves. With it, a Wayland session gains:

- `ControlGetText` / `ControlSetText` — read and write the text of a field.
- `ControlGetPos` — the geometry of a control.
- `ControlClick` — click a control by name, without coordinates.
- `ControlGetItems` / `ControlChooseIndex` / `ControlChooseString` /
  `ControlGetChoice` — the items of a list-shaped control.
- `WinGetText` — the text of a window.

**The state of this wave.** The three ways are carried, and the tree took a
fourth one that the AHK_X11 could not take: the **IPC of the compositor**.

| Way | Where | State |
|---|---|---|
| **A. X11 backend** | `crates/ahk-box/src/x11.rs` (7 483 lines) | ✅ done: the list of the windows, the activation, the move, the resize, the minimize |
| **B. Portal / compositor** | `crates/ahk-box/src/wayland/compositor.rs` | ✅ done: the listing, the activation, the move, the resize, the always-on-top, the minimize and the close, over **Hyprland** (`hyprctl`), **Sway** (`swaymsg`), **KWin** and **Mutter** (D-Bus), **COSMIC** and the XWayland (`wmctrl`) |
| **C. AT-SPI** | `crates/ahk-box/src/atspi.rs` (1 019 lines) | ✅ done: the text of a control, the text that is written in it, the click, the focus, the items of a list |

The rule of the project is kept: "a new capability goes in its own trait, and
the `Desktop` grows by naming it". The accessibility is not a trait of its
own: it is the part of the trait `Windows` that the AT-SPI answers, and the
choice of an item of a list-shaped control — the `gui_control_select` — is
the part of it that the GTK helper answers, over a combo box, a list box, a
drop-down list and a tab control.

**GUI (GTK).** The AHK_X11 does `Gui`, `GuiControl`, `MsgBox`, `InputBox`,
`FileSelect`, `DirSelect`, `Menu`, `ToolTip` and `TrayTip` with GTK3. For us:

- the GTK helper of the window draws the GUI of the Linux box, and the
  Windows backend draws it with the real APIs;
- the `MsgBox` writes in the `output` of the JSON report — **that must
  not change**: the runner has to keep being able to run *headless* and to be
  interrogable;
- the v2 `Gui` class has 59 names in the surface, and `Gui.Control` 29 more —
  they are carried, and the tables of their members are the ones of the
  binary of the v2.0.33.

### 5.4 Wave 4 — the recipes, which are the product

The AHK_X11 brings **14 example scripts** in `docs/`:
`ContextSensitiveHelp`, `EasyWindowDrag`, `FavoriteFolders`, `JoystickMouse`,
`JoystickTest`, `KeyboardOnScreen`, `MinimizeToTrayMenu`, `MsgBoxButtonNames`,
`Numpad000`, `NumpadMouse`, `Seek`, `TooltipMouseMenu`, `VolumeOSD`,
`WindowShading`.

They are **v1** scripts, and our tree is **v2**: they do not run. But they are
the best corpus of requirements that exists, because each one exercises a real
combination:

| Script | What it requires |
|---|---|
| `VolumeOSD` | sound + `Progress` + `SetTimer` + `SoundGet`/`SoundSet` |
| `Seek` | `Gui` + `File` + `Loop Files` + `StringSplit` + `Run` |
| `KeyboardOnScreen` | hotkeys + drawing of keys + `Input` |
| `NumpadMouse` | hotkeys + mouse + `KeyWait` |
| `JoystickMouse` | reading of a device + mouse |
| `MinimizeToTrayMenu` | `Menu` + `TrayTip` + events |
| `WindowShading` | `WinGet`/`WinMove`/`WinWait` + state |
| `EasyWindowDrag` | mouse + windows in a row |
| `ContextSensitiveHelp` | `WinGetText` + `MouseGetPos` + `ToolTip` |
| `FavoriteFolders` | `IniRead`/`IniWrite` + `Run` + folders |

**Suggestion:** port each one to v2 and use them as **conformance cases** on
our side — in `crates/ahk/tests/language.rs` (what is language) and in the
verification scripts on the box (what is screen). The working notes of the tree
already say where each case should live; these are **end to end** cases, and
therefore they belong to the box, not to the crate of the language.

This also solves the problem of the "I do not know what is missing": each
script is a list of names that the tree still refuses.

**The state of this wave.** It is **closed**: the corpus of the recipes is in
`crates/ahk/tests/recipes/`, with the test of it in `crates/ahk/tests/recipes.rs`,
and the **fourteen** scripts are there.

The scripts are **written from scratch** — the license of the AHK_X11 is
GPL-2.0 and the license of this tree is Apache 2.0, and the source of the
AHK_X11 cannot be copied here. What is written is the *behaviour* that the
scripts of the AHK_X11 describe, in v2.

| The recipe | The combination | The test |
|---|---|---|
| `numpad_mouse.ahk` | a hotkey, the mouse, and the wait of the machine | ✅ the hotkey moves the pointer while the script waits |
| `numpad_text.ahk` | a hotkey, the keyboard, and the wait of a key | ✅ the hotkey writes the text |
| `context_help.ahk` | the text of a window, the place of the pointer, a tip | the load; the run is the run of the box |
| `favorite_folders.ahk` | the INI, the folders, and the run of a program | ✅ the folder is written, read back and opened |
| `seek.ahk` | the loop of the files, the split of the text, and the run | the load; the run is the run of the box |
| `volume_osd.ahk` | the sound, the progress, and the timer | ✅ the volume is read and written back |
| `easy_window_drag.ahk` | the pointer, the window, the move, and the timer of the drag | ✅ the drag is watched: the middle button and the left one |
| `joystick_mouse.ahk` | the state of a device, the pointer, and the timer | the load; the state of a joystick is the empty text |
| `joystick_test.ahk` | the state of a device, the tip, and the loop | ✅ the joystick that is not attached is said |
| `keyboard_on_screen.ahk` | the window of the script, the buttons, and the hotkeys | ✅ the keyboard has a button for every key |
| `minimize_to_tray.ahk` | the window that is hidden, the menu, and the state | ✅ the menu of the hidden windows is made |
| `msgbox_button_names.ahk` | the dialog, the controls of it, and the timer | the load; the run is the run of the box |
| `tooltip_mouse_menu.ahk` | the state of the button, the pointer, the tip, and the menu | ✅ the menu of the pointer has the items of it |
| `window_shading.ahk` | the place of a window, the move of it, and the state | ✅ the window is rolled up to the title bar and put back |

**The two joystick recipes.** They are carried as far as the dialect goes, and
the dialect goes further than the tree used to: the names of the joysticks
(`Joy1`, `JoyX`, `1JoyX`…) are names of **v2** as well, and the `GetKeyState`
of a joystick answers the state of it. Measured on the binary of v2.0.33: the
`GetKeyState("1JoyX")` of a machine with no joystick answers the empty text,
and the `GetKeyState("Zzz")` is refused with "Parameter #1 of GetKeyState is
invalid.". The tree reads the names of the joysticks and refuses the ones that
are not the name of a joystick; the state of a joystick that the machine does
not have is the empty text, which is what the official answers. A machine with
a joystick attached is a gap that the tree has **not** closed: the tree does
not read the joysticks of the machine.

**The tree's window model.** The `WinMove`, the `WinHide` and the `WinShow` of
the tree act on the window of the script: a Wayland compositor places the
windows itself, and the tree moves the one that the script made. The recipes
that roll up the window that has the focus, and the ones that drag it, are
therefore written against the dialect and not against the box: the run of them
is the run of the box.

**The run of the fourteen on the box.** The Linux build of the tree is the one
of the CachyOS box, and the fourteen recipes are run there with the runner of
the box: **eleven of them run to the end**, and the three that do not are the
ones that the machine of the box cannot answer:

| The recipe | What the box says |
|---|---|
| `context_help.ahk` | "Target window not found." — the box has no window with the focus |
| `seek.ahk` | "This global variable has not been assigned a value." — the folder of the recipe has no `.txt` file, so the loop never wrote the variable, and the `if` that follows the loop asks for it. **The official of v2.0.33 fails the same way** (it shows a dialog for it) |
| `window_shading.ahk` | the script waits for the hotkey that rolls the window up, and the box ends the run |

**The fourteen are valid v2.** The tree is not the judge of itself, and the
official of v2.0.33 is asked the same question with the instrument
`scripts/check-the-recipes-against-the-official.py`: **the fourteen load on
the official**, the fourteen load on the tree, and the fourteen load on the
box.

### 5.5 Wave 5 — the packaging

| # | Suggestion | Note | State |
|---|---|---|---|
| 13 | **`ahk --compile script.ahk`** | Embed the script in the binary of the runner and write an executable. It is what the AHK_X11 promises ("stand-alone binaries with no dependencies") and what an end user wants to carry. Low cost: it is an `include_bytes!` with a small executor | **done**: the executable is the runner with the script at the end of it (the marker, the name of the script and the script), and the includes are resolved before it is written, so the executable needs no other file |
| 14 | **Window Spy** | The AHK_X11 has its own, in AHK. We have the pieces (pixel reading, position of the pointer) and the `Hotkey` class. A simple TTY that prints the window under the mouse and the pressed keys | **done**: `ahk --spy` prints the place of the pointer, the title and the class of the window that is there, and the keys that are down |
| 15 | **REPL** | The AHK_X11 has `--repl`. It is useful for who is not developing the runtime. Cheaper alternative: a `--check` that does the *parse* and says what fails, without executing | **open** — the cheaper alternative is **done**: the `--check` of the runner parses the script and never runs it |
| 16 | **The MCP server** | The AHK_X11 has nothing of it. An agent asks the tree the same questions that a shell asks: the load of a script, the run of a script, the table of the surface, the diff against the official | **done**: `ahk --mcp` serves the tools `check`, `run`, `surface`, `v1` and `diff` on the standard input |

The three flags were **exercised**, not read: `ahk --check script.ahk` answers
`{"ok":true,"error_line":0,"column":0,"steps":[],"output":[],"console":"","notes":[]}`
and never runs the script; `ahk --compile script.ahk` writes an executable of
**7 335 535** bytes that carries the script and answers the same JSON report
when it runs; and `ahk --spy` prints the window under the pointer until it is
stopped.

The `check` of the script is already there, in the MCP server of the runner
(`ahk --mcp`, the tool `check`): it parses the script and answers with the
line, the column and the message, and it never runs the script. What is
missing is the **flag** that says it from the command line, so that a shell
and a CI can ask the question without the MCP. **The flag is there**:
`ahk --check script.ahk` answers the load of the script and does not run it.

### 5.6 What is **not** ported

| Not ported | Why |
|---|---|
| The legacy syntax of the v1 | The dialect of the tree is v2.0.33, and that is the competitive advantage. **But the v1 is carried**: the gate `--dialect=v1` speaks **474** names of the v1.1.37.02 with 0 refused, and a script that names its dialect in `#Requires` is spoken in it. The decision lives in `docs/ahk-v1-dialect.md` |
| The "output var" convention (`StringLen, out, in`) | In v2 the answer is the return value; the reference by `&` solves the case where it is needed to write |
| `#NoEnv` as the default | In v2 the environment is explicit; `EnvGet` is there |
| The Crystal compiler and the *linker* | Item 13 covers the essential with much less |
| `x_do` (fork of xdotool) as a dependency | The X11 backend of the tree is native: Xlib, EWMH, XFixes and SHAPE, over the `x11` crate of Rust |
| `AutoTrim` | The AHK_X11 set it aside for the same reason: it is ambiguous |
| `PostMessage`/`SendMessage` | They are Windows APIs, and the tree answers them **for the window of the script** (`A_ScriptHwnd`, `OnMessage`, `PostMessage`, `SendMessage`) — not for the window of another program |
| `Reg*` | They are Windows APIs, and the tree carries them on Linux through the **Wine registry bridge** (`crates/ahk-box/src/registry.rs`): `RegRead`, `RegWrite`, `RegDelete` and `Loop Reg` |

### 5.7 The note about the license — **important**

The AHK_X11 is **GPL-2.0**. This project is **Apache 2.0**.

- You **can** read its code, study it, and implement the *ideas*, the *recipes*
  and the *behaviour* independently.
- You **cannot** copy its source code into this repository: GPL-2.0 is copyleft
  and Apache 2.0 is compatible with GPL-3.0, but not with GPL-2.0. A copy of
  GPL-2.0 code in this tree would contaminate the license of the whole
  project.

This is not a detail: `win-util.cr`, `at-spi.cr`, `send.cr` and `gui-add.cr`
are ~50 KB of code that **can be read and rewritten**, but not copied. Every
suggestion above was written to be implemented **from scratch**, from the
*description of the behaviour* and from our own design.

---

## 6. A plan by phases

| Phase | Content | Verifiable result | State |
|---|---|---|---|
| **F0 — measure** | `ahk --surface`; the table of the names with the state | 843/0; the number becomes visible in every commit | ✅ done |
| **F1 — what is cheap** | Clipboard, Sound, `NumGet`/`NumPut`, the whole `Files`, `FormatTime`/`Date*` | ~25 names come out of the refusal; the `Clipboard` and the `Sound` get traits of their own | ✅ done |
| **F2 — the hooks** | Hotkey backend (X11 and Wayland), `Hotstring`, the real `Hotkey` class | `Hotkey`, `Hotstring`, `HotIf*` come out of the refusal; a script starts reacting to keys | ✅ done |
| **F3 — the screen** | X11 backend of windows, the accessibility by AT-SPI, the IPC of the compositor | `WinExist`/`WinActive`/`WinGetText`/`Control*` get a real answer | ✅ done on Windows, on X11 and on the Wayland box |
| **F4 — the windows** | `Gui`/`Menu`/`ToolTip`/`TrayTip`, with the GUI opt-in | the `Gui` class stops refusing | ✅ done |
| **F5 — the body** | Event loop, cooperative interruption, `OnExit`, `OnMessage` | the JSON report gains the task; the timers become real | ✅ done: the dispatcher of the hotkeys is the event loop |
| **F6 — the recipes** | Port the 14 example scripts to v2 and use them as cases | the parity becomes demonstrated, not asserted | ✅ done: the fourteen recipes are in `crates/ahk/tests/recipes/`, with their cases |
| **F7 — the package** | `--compile`, Window Spy, `--check` | the deliverable is a file | ✅ done: `--compile` writes the executable, `--spy` is the window spy, and `--check` is the load |
| **F8 — the threads** | The cooperative model of the v2: `Critical`, `Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`, the frames | the six probes against the official v2.0.33 answer the same | ✅ done: the phases P1–P5 (`docs/pending.md` §2.6) |
| **F9 — the dialects** | The v2.1 (alpha), the KeySharp, the AHK_H | the surface of each dialect answers with a value | ✅ v2.1 (877) and KeySharp (979); the AHK_H is in the phases H0–H8 |
| **F10 — the platforms** | The macOS backend, the FreeBSD path, the Wayland compositors, the Wine bridge | the same runner on another platform | ✅ macOS (native backend); the FreeBSD path builds; the Wayland box answers 32 of 51 |

The phases F0 and F1 are the ones that give the most per hour. F2 is the one
that changes what the project **is**. F4 is the biggest and the most
dependent on the environment. F9 and F10 are the ones that are open: the
AHK_H dialect, and the platform polish that the tree lists in
[`docs/pending.md`](pending.md) §3.

---

## 7. How to measure the parity

The tree already has the machinery: `crates/ahk/tests/surface.rs` reads the
table of the surface and asks the tree, name by name, if it carries it. The
rule is that the answer may be a value **or the reason**, and a name that the
tree does not carry has to be in the table of pendents.

**The command already exists.** `ahk --surface` prints the state of each v2
name, without a script, and a summary at the end:

```
name                 kind      state
Abs                  function  value
WinMove              command   value
Hotkey               command   value
...
the surface of v2 has 843 entries: 843 answer with a value, 0 are refused, 0 are pending.
```

With that, "what is missing" stops being an opinion and becomes a number that
**cannot get worse without being seen**. The JSON for the CI is there too:
`--surface --json` is the same information in another format, and the command
is the entry point.

A second number deserves attention: **how many names of the surface of v2 are
really implemented** — 843 of 843 entries. The goal is not 843: v2 has
names that are Windows and that will not happen here. The honest goal is:
*no name that the AHK_X11 does on Linux should be in the refusal for lack of
implementation*. The AHK_X11 does ~127 v1 commands in a comparable
environment; many of them have a direct equivalent in v2. That is the parity
rule we propose.

**The same measurement for the other dialects.** The rule applies to all of
them, and the answer is the same:

| The dialect | The entries | Answer with a value | Refused | Pending |
|---|---|---|---|---|
| v2.0.33 | 843 | 843 | 0 | 0 |
| v1.1.37.02 | 474 | 474 | 0 | 0 |
| v2.1 | 877 | 877 | 0 | 0 |
| KeySharp | 979 | 979 | 0 | 0 |

And the third number is the one of the **capabilities**: the names are
carried, but the call of a name may answer with the reason of a capability
that the desktop does not have. The instrument
`scripts/dump-desktop-gaps.py` counts the methods of the traits of the
desktop that each backend does not implement, and the numbers are in §3.5:

| The backend | The gaps of the 391 methods that a backend can refuse |
|---|---|
| windows | 0 |
| lab (the Linux box of a Wayland session) | 0 |
| x11 | 0 |

---

## 8. The sources

- **AHK_X11** — documentation: <https://phil294.github.io/AHK_X11/>;
  code: <https://github.com/phil294/AHK_X11> (branch `master`,
  `shard.yml` version 1.0.7, commit `e5c4f3b`). Read: `README.md`,
  `docs/list of commands.txt`, `src/ahk_x11.cr`,
  `src/run/display/{x11,gtk,at-spi,hotkey,hotstring,display-adapter}.cr`,
  `src/run/thread.cr`, `src/build/{parser,linker}.cr`,
  `src/cmd/**`, `src/util/ahk-bin-var.cr`.
- **AHK (this repository)** -- the working notes of the tree,
  `crates/ahk/src/{builtins,desktop,lib}.rs`,
  `crates/ahk/src/classes/*.rs`, `crates/ahk/src/{hotkeys,files,date,settings}.rs`,
  `crates/ahk/src/variables.rs`,
  `crates/ahk/reference/ahk-{v2.0.33,v1.1.37.02,v2.1,ks}.surface.tsv`,
  `crates/ahk-box/src/{desktop,keyboard,pointer,native,raven}.rs`,
  `crates/ahk-box/src/{atspi,x11,hotkeys,files,registry,com_shims}.rs`,
  `crates/ahk-box/src/wayland/compositor.rs`, `crates/ahk-box/src/macos/*.rs`,
  `crates/ahk-cli/src/main.rs`.
- **The instruments of the measurement** —
  `scripts/dump-desktop-gaps.py` (the capabilities that each backend does not
  have), `scripts/dump-desktop-traits.py` (the traits themselves),
  `scripts/differential.py` (the tree against the binary of the release),
  `scripts/measure-surface-2.0.32.py` (the surface of the release),
  `scripts/run-the-reference-scripts.py` (the corpus of the reference scripts,
  on the two hosts), `scripts/ask-the-official.py` (the MCP of the official: the
  load and the run of a script), `scripts/thread-probes/` (the six probes of
  the cooperative model), `scripts/check-the-recipes-against-the-official.py`.
- **The product, exercised** — `ahk --check`, `ahk --compile`, `ahk --spy`,
  `ahk --surface` and `ahk --mcp`, run against the release 0.7.1.
- **Measurements of the box** — on the Linux box (Wayland, COSMIC).
  The full record is in the working notes of the tree.
- **Counts of this comparison** — 843 entries of surface (795 distinct names,
  the class being part of the name; 713 distinct plain names): 242 commands,
  103 functions, 131 variables, 305 methods and 62
  classes, over 22 class member tables. Of the 843 entries, 843 answer with a
  value and none is refused for lack of implementation — the `ahk --surface` is
  what counts. The capabilities are the other number: the 392 methods of the
  traits of the desktop, of which 391 have a body that a backend can refuse;
  the Windows backend leaves none open, the Linux box of a Wayland session
  leaves none, and the X11 backend leaves none.
