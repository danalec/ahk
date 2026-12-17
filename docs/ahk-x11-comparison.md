# AHK_X11 × AHK — what the AHK_X11 already does, what our tree already does, and what is missing

> A document of comparison and of suggestions.
>
> - **AHK_X11** — <https://phil294.github.io/AHK_X11/> and
>   <https://github.com/phil294/AHK_X11>. A reimplementation of AutoHotkey for
>   Linux, written in Crystal, by Philip Waritschlager, **GPL-2.0**.
> - **AHK (this repository)** — AutoHotkey **v2.0.34** in Rust, in three
>   crates (`ahk`, `ahk-box`, `ahk-cli`), **Apache 2.0**.
>
> The sources of every claim are at the end of the document. What is
> **measured** on the box is marked as such; what is
> **read** from foreign code is marked as such; what is **inferred** is marked
> as an inference.
>
> **The state of the comparison.** The numbers of our side are measured on the
> release **0.7.2** of this tree, with the runner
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
| Goal | Bring AutoHotkey **v1.0.24** (2004) to Linux/X11 | Carry the **family** of the dialects of AutoHotkey — v1.1.37.02, v2.0.34, **v2.1**, **KeySharp**, AHK_H — on the **family** of the platforms: Windows, Linux/Wayland, Linux/X11, macOS, and the FreeBSD path |
| Dialect | **Legacy v1**: `x = 1`, `MsgBox, texto`, `%var%`, pseudo-arrays | **v2.0.34** by default (`x := 1`, `MsgBox texto`, classes, objects, methods, `&`), plus **v1.1.37.02** behind `--dialect=v1`, the **v2.1** mechanisms behind `--dialect=v2.1`, and the **KeySharp** extensions behind `--dialect=ks`. A script that names its dialect in `#Requires` is **detected**: the flag is not needed |
| Language | Crystal 1.5.1 (single binary) | Rust (3 crates, `no_std` core) |
| Surface | 226 v1 commands — 127 done (56%), 15 new, 11 removed, 70 to do | **843** entries of the v2.0.34 (v1: **474**, v2.1: **877**, KeySharp: **1019**) — **every one of them answers with a value**: 0 refused, 0 pending |
| Windows | Full X11 (xdotool fork): activation, moving, resizing, minimizing, closing | **Complete on Windows**, on **macOS**, and on the Linux and FreeBSD backends; on Wayland the listing comes from **IPC of the compositor** (`ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1`), and the **AT-SPI** supplies the controls |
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
| **The dialect** | one, frozen: **v1.0.24** | the family: **v1.1.37.02** (474 names), **v2.0.34** (843), **v2.1** (877), **KeySharp** (1019), and **AHK_H** | the four that are measured answer with **0 refused**; the AHK_H is in the phases H0–H8 |
| **The platform** | one: **X11** — no Wayland, no macOS, no Windows | the family: **Windows**, **Linux/Wayland**, **Linux/X11**, **macOS**, and the **FreeBSD** path (the X11 backend; the keyboard and the pointer are XTEST there) | four backends in the tree; the three that the instrument counts leave **no method** open |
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
it, measured against the release 0.7.2:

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

## 2–3. Area-by-area inventory

The detailed area-by-area breakdown of both AHK_X11 (§2) and this tree (§3) lives in [reports/ahk-x11-inventory.md](reports/ahk-x11-inventory.md).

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
| **Processes** | ✅ `Run`/`RunWait`/`RunAs`/`Shutdown` | ✅ the whole trait (19 methods) on the Linux box | ✅ carried |
| **`DllCall`** | ✅ the FFI of Crystal (v1) | ✅ **dlopen + trampoline, v2, and the raven** | ✅ far ahead |
| **Binary (`NumGet`/`NumPut`)** | ✅ | ✅ over the `Buffer` class | ✅ carried |
| **Clipboard** | ✅ GTK + exponential back-off | ✅ `wl-copy`/`wl-paste`, `xclip`/`xsel` | ✅ carried |
| **COM / OLE** | ❌ (a Windows thing) | ✅ **COM on Windows**, **D-Bus on Linux**, and the native shims (`Scripting.Dictionary`, `WScript.Shell`, `ADODB.Stream`, `WinHttp.WinHttpRequest`) | ✅ far ahead |
| **The hook of the input** | ✅ `BlockInput` | ✅ the `evdev` hook on Linux with selective per-key capture, the low-level hook of the machine on Windows (`WH_KEYBOARD_LL` and `WH_MOUSE_LL`) plus `SendPlay` (`WH_JOURNALPLAYBACK`) and `BlockInput`, and `CGEventTap` on macOS | ✅ carried |
| **Compiler for .exe** | ✅ | ✅ **`ahk --compile`** (the executable carries the script) | ✅ carried |
| **REPL / Window Spy / installer** | ✅ | ✅ **the Window Spy** (`ahk --spy`); the REPL is not carried (`--check` is) | the REPL is out of scope |

The table is measured with `scripts/dump-desktop-gaps.py`: the number of the
gaps of each backend is in §3.5.

### 4.2 The names that changed from v1 to v2

**A script of the AHK_X11 runs in our tree.** The tree carries the **v1
dialect** — **474** names of the v1.1.37.02, 0 refused — and the script names
its dialect in `#Requires`, or the runner is told with `--dialect=v1`. The
proof, on the release 0.7.2, with the legacy syntax of the AHK_X11:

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
  (474 names), **v2.0.34** (843), **v2.1** (877) and **KeySharp** (1019) — and
  **AHK_H** in the phases H0–H8. KeySharp alone adds **170** names that v2 does
  not have, and v2.1 adds **28** (`Module`, `Struct`, `Throw`, `Props`,
  `PropRef`, the typed integers and floats).
- **The full dialect of v2.0.34**: expressions, classes, objects, methods,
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
   Linux with selective per-key capture, the low-level `SetWindowsHookExW`
   hooks on Windows (`WH_KEYBOARD_LL`/`WH_MOUSE_LL`), Carbon + `CGEventTap` on
   macOS, and `XGrabKey`/XInput2/`XGrabKeyboard` on FreeBSD — and no method of
   the hook is open (§3.5).

---

## 5. Suggestions: how to support the AHK_X11

Detailed implementation suggestions live in [reports/ahk-x11-suggestions.md](reports/ahk-x11-suggestions.md).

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
| **F8 — the threads** | The cooperative model of the v2: `Critical`, `Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`, the frames | the six probes against the official v2.0.34 answer the same | ✅ done: the phases P1–P5 (`docs/pending.md` §2.6) |
| **F9 — the dialects** | The v2.1 (alpha), the KeySharp, the AHK_H | the surface of each dialect answers with a value | ✅ v2.1 (877) and KeySharp (1019); the AHK_H is in the phases H0–H8 |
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
really implemented** — 843 of 843 entries, 713 distinct names. The goal is
not a number in the abstract: all 713 names are Full on every host. The
honest goal is:
*no name that the AHK_X11 does on Linux should be in the refusal for lack of
implementation*. The AHK_X11 does ~127 v1 commands in a comparable
environment; many of them have a direct equivalent in v2. That is the parity
rule we propose.

**The same measurement for the other dialects.** The rule applies to all of
them, and the answer is the same:

| The dialect | The entries | Answer with a value | Refused | Pending |
|---|---|---|---|---|
| v2.0.34 | 843 | 843 | 0 | 0 |
| v1.1.37.02 | 474 | 474 | 0 | 0 |
| v2.1 | 877 | 877 | 0 | 0 |
| KeySharp | 1019 | 1019 | 0 | 0 |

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
  `crates/ahk/reference/ahk-{v2.0.34,v1.1.37.02,v2.1,ks}.surface.tsv`,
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
  `ahk --surface` and `ahk --mcp`, run against the release 0.7.2.
- **Measurements of the box** — on the Linux box (Wayland, COSMIC).
  The full record is in the working notes of the tree.
- **Counts of this comparison** — 843 entries of surface (795 distinct names,
  the class being part of the name; 713 distinct plain names): 242 commands,
  103 functions, 131 variables, 305 methods and 62
  classes, over 22 class member tables. Of the 843 entries, 843 answer with a
  value and none is refused for lack of implementation — the `ahk --surface` is
  what counts. The capabilities are the other number: the 496 methods of the
  traits of the desktop, of which 494 have a default body and 391 refuse by
  default; the Windows backend leaves none open, the Linux box of a Wayland session
  leaves none, and the X11 backend leaves none.
