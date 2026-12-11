# AHK_X11 comparison: how to support AHK_X11 (§5)

> ← [AHK_X11 comparison overview](../ahk-x11-comparison.md) | Previous: [Area inventory (§2 & §3)](ahk-x11-inventory.md)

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
| 12 | **Threads: the cooperative model of the v2** | The v2.0.33 has the cooperative model too: `Critical`, `Thread "Priority"`, `Thread "Interrupt"`, `Thread "NoTimers"`, the priority of a timer, and the interruption of the current thread by a new one | ✅ done: the phases P1–P5, the map is in [`docs/pending.md`](../pending.md) §2.6 |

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
| The legacy syntax of the v1 | The dialect of the tree is v2.0.33, and that is the competitive advantage. **But the v1 is carried**: the gate `--dialect=v1` speaks **474** names of the v1.1.37.02 with 0 refused, and a script that names its dialect in `#Requires` is spoken in it. The decision lives in `docs/dialects/ahk-v1-dialect.md` |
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

---

← [AHK_X11 comparison overview](../ahk-x11-comparison.md) | Previous: [Area inventory (§2 & §3)](ahk-x11-inventory.md)
