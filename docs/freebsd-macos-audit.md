# The audit of the FreeBSD and the macOS cells of the grid

> **Status: measured against the code and against the machines, on 2026-12-01.**
> This is what the two hosts do today, and what a run on them proved.
>
> **Nothing of a Mac was run.** The tree has no Mac to run on, and the
> modules of the macOS say so themselves (`macos/hotkeys.rs:33-39`). A
> compile proves that the code is well formed; it does not prove that the
> Accessibility of a Mac answers what the code asks of it.

---

## 1. The machines

| The machine | What it is |
|---|---|
| `192.168.0.106` | the FreeBSD of the Unraid (`virsh start FreeBSD`), FreeBSD 15.1-RELEASE-p5, `x86_64`, with the toolchain of Rust and the libraries of X11 (`libX11.so.6`, `libXext.so.6`, `libXtst.so.6`, `libXrandr.so.2`) and an `Xvfb` |
| `192.168.0.40` | the CachyOS of the Unraid, the box of the dono, with the toolchain of Rust and an `Xvfb` |

The measurements run through `scripts/probe-vm-run.py`: the probe is copied
to the machine that measures, the tree is compiled there with **its own**
toolchain (a binary of Windows does not run on a FreeBSD), the probe runs
and the answer comes back in `target/probe-vm/`.

---

## 2. The FreeBSD, measured

| The question | The answer |
|---|---|
| a native call with no library | `bare-getpid=2212` — the C library of the machine is in every process |
| a native call with the name `libc` | `libc-strlen=5` — the name of a library of Unix carries the version, and the machine knows it |
| a native call with the name `libc.so.7` | `libc.so.7-strlen=5` |
| a library that is not there | `missing-lib=ERROR: Failed to load DLL.` |
| the memory of the process at an address | `numget-address=287454020` |
| a write at an address | `numput-address=…`, and `numget-after-put=1432778632` |
| an address that is not there | `numget-bad-address=ERROR: …` — and the process is alive |
| a callback of eight arguments | `callback-eight=36` |
| the monitors | `monitors=1`, `monitor-1=0,0,1280,1024` |
| the monitor that is the primary | `primary=1` |
| a hotkey | `hotkey=the-hotkey-fired` — the grab on the root window took the key |
| the state of a key | `keystate-ctrl=1` |
| the capabilities of the windows | `capability-windowlist=1` |

What the FreeBSD carries today: the keyboard and the pointer are XTEST, the
native calls work, the hotkeys are the keys of the server of X11, the
monitors are the ones of the RandR extension, and the memory of the process
is `/proc/self/mem` when the procfs is mounted — the procfs is an optional
mount, and a machine without it answers why it cannot read.

### 2.1 The Windows, measured

The measurement of the Windows runs on the machine of the dono: the runner
of the tree is a binary of Windows, and the runner answers a box of a
message with OK without showing it, so no window of a measurement stays on
the desktop.

| The question | The answer |
|---|---|
| the eight names of `WinGetCapability` | `WindowList=1`, `AlwaysOnTopGet=1`, `AlwaysOnTopSet=1`, `WindowEnabledGet=1`, `ControlEnabledGet=1`, `WindowActivate=1`, `WindowMinimize=1`, `WindowClose=1` — and every one of them was `0` before the fix |
| the close of a window of another program | `winclose-of-a-foreign-window=OK`, and the window is gone (`notepad-still-there=0`) |
| the minimize and the restore | `winminimize=OK`, `minimized=1` (the bit `WS_MINIMIZE` is there), `winrestore=OK` |

---

## 3. Four defects that a run on a machine finds and a compile does not

**The mirror of `XKeyEvent` was a word short.** The header of Xlib has
`int x, y; int x_root, y_root; unsigned int state;` — the two fields of the
root are between the place of the pointer and the state of the modifiers.
The mirror of the tree did not have them, so it read the place of the
pointer as the state: the state of a key came as `640` and the keycode as
`514`, and no grab of a hotkey could ever match. The offsets are now 80 and
84, and the `assert!`s of the tree pin them.

**A call with no library fell on a FreeBSD and not on a Linux.** The
`RTLD_DEFAULT` of a Linux is the `NULL` -- the global scope of the process --
and the one of a Mac and of a FreeBSD is the `-2`. With the value of a Mac
on a Linux, the `dlsym` took a handle that is not a handle, and the tree
went down.

**The library of RandR of a FreeBSD has the API of the version 1.4 and not
the one of the version 1.5.** The one of a Linux has the two. The tree
asked for the six functions and refused the monitors; now it uses the API
of the version 1.5 when it is there, and the one of the version 1.4 when
it is not -- and the shape of the monitor is the same in the two.

**`A_OSType` of a FreeBSD was `UNKNOWN`.** The tree knew only the Windows,
the Mac and the Linux. The answer of a machine is its name.

---

## 4. The measurement that was wrong

The first probe of the hotkeys said `SILENT`, and the tree was right: the
probe used a fat arrow (`(*) => fired := "fired"`), and a fat arrow **takes
the variables by value** -- the write of it does not reach the variable of
the script. The measurement had to be changed, not the tree.

That is the rule of the port: **a probe that answers what it does not
measure lies with the mouth of the tree**, and the first thing to confirm
is the probe.

---

## 5. The macOS, and what a Mac still needs

The macOS desktop is the CoreGraphics and the Accessibility of
ApplicationServices. What the code carries today:

| The area | What it is |
|---|---|
| the windows of the session | `CGWindowListCopyWindowInfo` lists them, and the pid of each is in the listing (`macos/windows.rs:128`) |
| the read of a window | the Accessibility reads the title of the window of the focus (`macos/windows.rs:457-515`), and the children of a window are the text and the controls of it (`macos/accessibility.rs`) |
| the write of a window of another program | `AXPosition` and `AXSize` write the place and the size, `AXTitle` writes the title, `AXRaise` brings the window to the front, and `AXPress` closes it and minimizes it (`macos/accessibility.rs`) |
| the memory of the process | `mach_vm_read_overwrite` and `mach_vm_write` on the task of the process (`native.rs`, the module of the memory) |
| the boxes | `osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification (`macos/dialogs.rs`) |
| the hotkeys, hotstrings and `InputHook` | `RegisterEventHotKey` of Carbon for standard key chords, plus CoreGraphics `CGEventTap` (`CGEventKeyboardGetUnicodeString`) for hotstrings (`:btw:`, `:C:BTW:`, `:?:btw:`, `::sig`, BackSpace undo, Unicode layouts), keyboard-hook keybindings (`*`, `~`, `$`, `Up`, `a & b`, `<^`/`>^`), and live `InputHook` keyboard/mouse events with per-key suppression (`macos/hotkeys.rs`) |
| the object model | the object of a Mac is an application and its member is asked with the AppleScript (`macos/applescript.rs`) |
| the messaging | the events of the window of the script are the file of the helper; a message to a window of another program refuses, and the reason says that a Mac has no queue of messages in a window |
| the GUI | the helper of a Mac, a program of PyObjC in the same JSON-lines of the helper of the box (`helper/ahk-gui-mac.py`), shipped in the release |

What a Mac still needs, and what the plan of the compatibility says of it:

| The area | The work |
|---|---|
| the always on top, the alpha and the shape of a window | the Accessibility has no attribute of that kind: the calls refuse with that reason |
| the save mode of a folder | the chooser of a folder refuses with the reason of the spelling of the volumes, which is the cause of the file picker, and that one works now |
| the icon of the options of the `MsgBox` | the `display dialog` of the system has no icon |
| the interface of the object of the AppleScript | the query of the interface keeps the interface of a D-Bus object and ignores it for an application |

**None of the macOS path was run.** There is no Mac on the lab: the two
darwin targets are type-checked and clippy-clean, the shape of the script
of the AppleScript and of the box of a message is unit-tested, and a Mac
would have to show the rest -- the Accessibility permission given to the
runner, the window found by its title, the place and the size written by
the application, the buttons pressed, the children read with their roles,
the path of the place named by the save panel, the name of the button of
the box, the Automation permission of the application asked by the object
model, and the helper drawing the window.

---

## 6. The grid, and what a change has to touch

The grid is a reading of two facts and a rule (`scripts/gen-capability-matrix.py`):
the names of the surface (`crates/ahk/reference/*.surface.tsv`), the facts
(`crates/ahk/reference/ahk_platforms.py`) and the areas
(`scripts/surface_areas.py`). A name inherits the weakest status of the
capabilities it needs.

**A change in the Rust moves nothing in the grid.** It moves something when
the status of the capability is edited in `ahk_platforms.py` and the pages
are written again:

```sh
python scripts/gen-capability-matrix.py            # writes the three pages
python scripts/gen-capability-matrix.py --check    # the drift gate
```

The other instrument is a measurement of the code:
`scripts/dump-desktop-gaps.py` parses the traits and the backends and says
what each backend does not carry. It has no `macos` row and no `freebsd`
row: a Mac lives inside the `lab` files behind a `cfg`, and a FreeBSD lives
inside the `x11` files.
