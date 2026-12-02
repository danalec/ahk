# The platforms

What runs where, what each platform gives and what it refuses, and the
floor of each. The measurements of this page were taken on the Windows
host of the tree and on the XP guest of the lab, and they are the ones
the claims below rest on.

The other document of the pair is
[`desktop-backend.md`](desktop-backend.md): it says what each capability
*answers*, this one says where the tree *runs* and what the floor of a
build is.

- [The three crates](#the-three-crates)
- [The map](#the-map)
- [The language crate is portable](#the-language-crate-is-portable)
- [Linux](#linux)
  - [Wayland](#wayland)
  - [X11](#x11)
  - [What Linux asks of the machine](#what-linux-asks-of-the-machine)
- [FreeBSD](#freebsd)
- [macOS](#macos)
- [Windows](#windows)
  - [What Windows answers](#what-windows-answers)
  - [The floor of the toolchain](#the-floor-of-the-toolchain)
  - [Windows XP](#windows-xp)
- [The targets](#the-targets)
- [The gate](#the-gate)

---

## The three crates

| Crate | `std` | What it is | Where it runs |
|---|---|---|---|
| `ahk` | optional -- it is `no_std` without the default feature | the language: lexer, AST, parser, runtime, the built-in table, the class library | anywhere Rust builds: a microcontroller, a WASM host, a 32-bit Windows, a Linux box, a FreeBSD box |
| `ahk-box` | required | the desktop backend: the uinput keyboard, the absolute pointer, `grim` captures, the Wayland toplevel enumeration, an X11 path, the Windows desktop of `user32`/`gdi32`/`advapi32`, the files, the native calls | Linux; FreeBSD for the X11 path; Windows for the `windows` module; on every other host it compiles and refuses, with the reason |
| `ahk-cli` | required | the runner: a script on stdin, a report on stdout | wherever `std` runs |

The dependency runs one way: `ahk-cli` -> `ahk-box` -> `ahk`. The
language crate knows nothing about the box: it is handed a `Desktop`
implementation, which is why the language can be tested against a fake
that records the calls.

---

## The map

The twenty-one capabilities of a desktop, and what each platform answers.
The cell says *how*, and the long form of the refusals is in
[`desktop-backend.md`](desktop-backend.md).

| Capability | Linux + Wayland | Linux + X11 | FreeBSD | macOS | Windows |
|---|---|---|---|---|---|
| Keyboard | uinput device with universal XKB layouts (`libxkbcommon.so.0` + built-in fallback) and ISO 14755 Unicode fallback | XTEST through Xlib + universal XKB layouts | XTEST through Xlib | CoreGraphics events of the machine (`CGEventPost`), with the Accessibility permission | `SendInput` of user32 |
| Pointer | an absolute uinput device | XTEST, honours the focus | XTEST, honours the focus | CoreGraphics events of the machine (`CGEventPost`), with the Accessibility permission | `SendInput` of user32 |
| Screen | `grim`, `spectacle`, `gnome-screenshot`, `xdg-desktop-portal`, or `import` (with in-process PNG crop) | `XGetImage` through Xlib, and the monitors from the RandR extension | `XGetImage` through Xlib, and the monitors from the RandR extension | `screencapture`; the size and the monitors from CoreGraphics | `BitBlt` and `GetDIBits` |
| The reading of a window | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` + compositor IPC (Hyprland, Sway, KWin, GNOME, XWayland) + AT-SPI2 controls | the Xlib toplevel list + ICCCM `WM_HINTS` + AT-SPI2 controls | the Xlib toplevel list | `CGWindowListCopyWindowInfo` for the listing and the pid, and the children of the Accessibility (`AXChildren`) for the text and the controls | `EnumWindows` and the criteria of user32 |
| The window of the script | the GTK helper of the window + StatusNotifierItem tray helper | the GTK helper of the window + StatusNotifierItem tray helper | the GTK helper of the window (`python3` and the PyGObject of the box) | the helper of a Mac (`python3` and the PyObjC of the box): the window, the common controls, the lists of choices, the popup menu and the events file; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse | the windows of user32 |
| The change of a window of another program | a compositor that publishes no protocol for the window of another program answers the reason instead of the change | the Xlib toplevel list + the EWMH | the Xlib toplevel list + the EWMH | the Accessibility (`AXPosition`, `AXSize`, `AXTitle`, `AXRaise`, `AXPress` on the close and on the zoom button); the always on top, the alpha and the shape of it refuse | `EnumWindows` and the criteria of user32 |
| Clipboard | `wl-paste` / `wl-copy` | `xclip` or `xsel` | `xclip` or `xsel` | `pbpaste` / `pbcopy` | the clipboard of user32 |
| Sound | `pactl` / `paplay` | `pactl` / `paplay` | `pactl` / `paplay`; there is no `pactl` on a FreeBSD, and the mixer of the box is that program | CoreAudio for the devices and the volume, the AppleScript for the mixer, `afplay` for the play | the endpoint volume of WASAPI (Vista); `PlaySoundW` for the play; on XP the mixer of winmm answers |
| Dialogs | `zenity` | `zenity` | `zenity`; there is no `zenity` on a FreeBSD, and the box has no other dialog | `osascript`: the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses | the `IFileDialog` of the shell (Vista); on XP the common dialogs of comdlg32 answer |
| Hotkeys | live `/dev/input/eventN` (`evdev`) keyboard + mouse `InputHook`, hotstrings, and opt-in `EVIOCGRAB` | X11 keys + `/dev/input/eventN` `InputHook` | the keys of the X server: the key is grabbed on the root window | `RegisterEventHotKey` of Carbon for key chords; CoreGraphics `CGEventTap` (`CGEventKeyboardGetUnicodeString`) for hotstrings and live `InputHook` | `RegisterHotKey`, and the low-level hook (`SetWindowsHookExW` with `WH_KEYBOARD_LL` and `WH_MOUSE_LL`) for `InputHook` and hotstrings |
| Processes | `sh -c` + `pidfd_open` `ProcessWaitClose` + `#SingleInstance` | `sh -c` + `pidfd_open` `ProcessWaitClose` + `#SingleInstance` | `sh -c` | `sh -c` | the processes of kernel32 |
| Files | the filesystem + `.desktop` `X-AHK-*` shortcut metadata | the filesystem + `.desktop` `X-AHK-*` shortcut metadata | the filesystem | the filesystem -- works | the filesystem -- works |
| Network | `curl` | `curl` | `curl` | `curl` | `curl` -- works (Windows 10 1803 and later) |
| Native calls (`DllCall`) | `dlopen` / `dlsym` (`x86_64` + `aarch64`), `SIGSEGV`/`SIGBUS` guard, `errno` <-> `A_LastError` | `dlopen` / `dlsym` (`x86_64` + `aarch64`), `SIGSEGV`/`SIGBUS` guard, `errno` <-> `A_LastError` | `dlopen` / `dlsym` (`x86_64`), the name of a library resolved by its extension and its `lib` prefix | `dlopen` / `dlsym` -- works | `LoadLibraryW` / `GetProcAddress` -- works |
| Machine | the Linux machine | the Linux machine | the environment | the Unix machine | the environment (`USERNAME`, `COMPUTERNAME`) |
| Pictures | `png` + universal Linux capture | `png` + `XGetImage` | `png` | `png` | `png` for a file, the capture for the screen |
| Timers | modelled, not real | modelled | modelled | modelled | modelled |
| GUI and menus | the GTK helper of the window + StatusNotifierItem tray helper | the GTK helper of the window + StatusNotifierItem tray helper | the GTK helper of the window (`python3` and the PyGObject of the box) | the helper of a Mac (`python3` and the PyObjC of the box) | the windows and menus of user32 |
| Object model | native Linux COM shims (`Scripting.Dictionary`, `WScript.Shell`, `FileSystemObject`, `WinHttp`/`MSXML2`, `ADODB.Stream`) + D-Bus (`busctl`) | native Linux COM shims + D-Bus (`busctl`) | native Linux COM shims + D-Bus (`busctl`) | the AppleScript of the application (`NSAppleScript`): the object is an application and its member is asked of it | COM (`ComObject`) |
| Messaging / events | the events of the helper | X11 ClientMessage (`XSendEvent`) + the event queue | the X11 way, if Xlib is there | the events of the helper; a message to a window of another program refuses, because a Mac has no queue of messages in a window | `SendMessage` / `PostMessage` / `OnMessage` |
| Memory of the process | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, when the procfs of the machine is mounted | `mach_vm_read_overwrite` and `mach_vm_write` on the task of the process; the memory of another process needs the right of the debugger | `ReadProcessMemory` |

The refusals are the point of the design: a question the machine cannot
answer fails with the reason, and it never answers `false` and never
answers zero. So a script on a host that cannot do the thing says so,
and a client reads the reason out of `error` of the report.

The map answers how a capability is done. The question a script asks is
per name, and the answer is the grid of
[`capabilities.md`](capabilities.md): the same capability on each host,
and every name of the v2 with the capability it needs and the status it
inherits -- `capabilities-v1.md` is the same grid for the v1. The
generator is `scripts/gen-capability-matrix.py`, and a name whose status
no document measures is `Unknown` there rather than a guess.

Two lines of the table are worth reading twice, because they are gaps
and not refusals by design:

- **The registry is the registry of the machine on Windows** -- the
  hives of `advapi32` (`crates/ahk-box/src/windows/machine.rs`). On Linux,
  when `WINEPREFIX` is present (or `~/.wine`), `RegRead`/`RegWrite`/`RegDelete`/
  `Loop Reg` bridge directly to Wine's `user.reg`, `system.reg`, and
  `userdef.reg`; otherwise (and on macOS/FreeBSD) they use a file store under
  `$XDG_CONFIG_HOME` (`crates/ahk-box/src/registry.rs`) or
  `~/Library/Application Support`.
- **The GUI of the tree is a program of its own** -- the helper of
  `python3` with a toolkit (`crates/ahk-box/src/gui.rs:83`). A Mac has
  no GTK, and the helper of the Mac is a program of PyObjC
  (`crates/ahk-box/helper/ahk-gui-mac.py`): it draws the window, the
  common controls, the lists of choices, the popup menu and the file of
  the events, and it refuses the tables, the trees, the bar of the menu
  of the window, the tooltip and the second value, and it says why.

---

## The language crate is portable

The language crate does no I/O of its own, and it needs no operating
system at all. Turn the `std` feature off and the crate is
`#![no_std]` (`crates/ahk/src/lib.rs:1`): the whole of its `std` surface
is a handful of lines, each behind `#[cfg(feature = "std")]` -- the clock
(`SystemTime::now`, `thread::sleep`), the timezone (`env::var("TZ")` and
the TZif file), and the `std::error::Error` impls. The rest is `core`
and `alloc`.

The clock is the one thing the host has to supply: the `Clock` trait
(`crates/ahk/src/runtime.rs:1113-1129`) is where the time and the pause
come from, and `Runtime::with_clock` is the entry point of a host with
no `std`.

The targets that build, measured:

```sh
cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf
cargo build -p ahk --no-default-features --target x86_64-unknown-none
cargo build -p ahk --no-default-features --target i686-pc-windows-gnu
cargo build -p ahk --no-default-features --target i686-pc-windows-msvc
```

The last two are the interesting ones: a 32-bit Windows, where the
operating system of the machine may be much older than the Windows 10
the toolchain asks for -- see [Windows XP](#windows-xp).

---

## Linux

Linux is the platform the tree was written for. The backend drives the
machine with devices of its own and with the tools of the session, and
both paths are measured in `docs/desktop-backend.md`.

### Wayland

The default path (`LabDesktop`).

- The keyboard and the pointer are **uinput devices of its own**: the
  crate opens `/dev/uinput`, which is group-writable by `input`
  (`crates/ahk-box/src/keyboard.rs:24,125,311`,
  `crates/ahk-box/src/pointer.rs:17,188,539`). The user has to be in
  the `input` group, and the answer without it says so.
- The screen is read with `grim`, and the size of the screen is read
  from a capture (`crates/ahk-box/src/desktop.rs:402-424`).
- The windows of the session are asked of the compositor, with the
  protocols `ext_foreign_toplevel_list_v1` and
  `zcosmic_toplevel_info_v1` (`crates/ahk-box/src/wayland/linux.rs:27-34`).
  A compositor that publishes neither is answered with the reason.
- The clipboard is `wl-paste` and `wl-copy`
  (`crates/ahk-box/src/desktop.rs:758-780`).

### X11

The second path, additive: nothing in `desktop.rs` changes when it is
chosen. The caller selects it with `AHK_DESKTOP=x11` and asks
`ahk_box::x11_available()` first
(`crates/ahk-box/src/lib.rs:64-73`, `crates/ahk-cli/src/main.rs:144-152`).

- No X11 library is linked at build time: `libX11.so.6` and
  `libXtst.so.6` are `dlopen`ed at runtime and the symbols are looked
  up by name (`crates/ahk-box/src/x11.rs:16,48-53`). A machine without
  them is answered with the reason, and the runner falls back to the
  uinput path.
- The keyboard and the pointer go through XTEST; the screen is read
  with `XGetImage`; the clipboard is `xclip` or `xsel`
  (`x11.rs:2229`).

### What Linux asks of the machine

The backend shells out to the tools of the session rather than linking
them. The list, with where each is called:

| Tool | For |
|---|---|
| `grim` | the capture of the screen |
| `wl-paste`, `wl-copy` | the clipboard of a Wayland session |
| `xclip`, `xsel` | the clipboard of an X11 session |
| `pactl`, `paplay` | the volume, the mute, the sound |
| `zenity` | the input box, the file and folder pickers |
| `notify-send` | the notification of the tray |
| `df`, `lsblk`, `udisksctl`, `eject`, `e2label`, `mlabel`, `ntfslabel` | the drives, their labels, their ejection |
| `busctl` | the accessibility bus (AT-SPI) |
| `python3` | the GUI helper, with a GTK toolkit |
| `curl` | the download of a file |
| `sh` | every command that is a shell line |

The GUI of the tree is a Python program with a toolkit
(`crates/ahk-box/src/gui.rs:83`): a window of the tree is a window of
`python3`, and a host without Python has no window.

### The state of the keyboard

The state of the keyboard is the state of the machine, and not the state of
a backend. The `GetKeyState` of the v2 answers whether a key is down right
now, and the answer of the official counts the key that the script injected:
measured on the binary of the v2.0.33, `Send "{F13 down}"` and then
`GetKeyState("F13")` answers 1, and the mode "P" answers 1 as well. The tree
answers the same in the two backends of Linux, and each of them reads the
half of the state that it is the one to read:

| The half of the state | The lab (the box of a Wayland session) | The X11 |
|---|---|---|
| the key that a person pressed | the device of the kernel, through the watcher of the box | the same: the compositor of a Wayland session keeps the physical keyboard, and the X server does not see it |
| the key that the script holds down | the keys that the device of the tree holds: the device is a device of its own, and the watcher reads another one | the keys that the tree holds: XTEST does not touch the state of the server |
| the key that the script released when it ended | the device of the tree releases it | the tree sends the key up before the connection goes away |

**The keymap of the X server is not the truth about the keyboard.** The
`XQueryKeymap` answers the bitmap of the keycodes that the server says are
down, and the keymap does not move when XTEST presses a key: measured on
the box with `scripts/probe-x-xtest.py`, the bitmap that the server answers
is the same before, during and after the press of F1. The keys that the
server holds are the ones that it received as real events, and those are
not always the keys that are down: the box carries one key that the
compositor forwarded to an X client and never let go of, and the keyboard of
the kernel says that the key is up. The tree reads the keyboard of the
kernel first, and falls back to the keymap of the server only when the
keyboard cannot be read.

**The X11 backend knows every key that AutoHotkey names.** The keysym of
X11 is the table of the runtime and the spelling of X11, and a key that the
keyboard of the server does not have is refused with the reason of the
machine: `Send "{F13 down}"` is refused with "the X server has no keycode
for the keysym "F13" (it is not on this keyboard)", and not with the
refusal of the tree.

**The key that the script holds is released when the script ends.** The
official does it, and the tree does the same in the two backends of Linux:
measured on the binary of the v2.0.33, the script that sends `{F13 down}`
and ends leaves the key up -- the next script asks `GetKeyState("F13")` and
the answer is 0. The harness `scripts/keyboard-probes/keyboard-probes.sh`
runs the three probes of the state under the two backends of the box and
puts the answers side by side:

```
=== x11 ===
  state : before=0|held=1|after=0|
  hold  : held=1|
  check : after=0|
=== lab ===
  state : before=0|held=1|after=0|
  hold  : held=1|
  check : after=0|
```

### The paths of a Unix machine

The paths of a Unix machine are cut at the slash. The `SplitPath` of the v2
and the `A_ScriptDir` follow the separator of the machine that runs the
tree: the official only runs on Windows, where the separator of a file is
the backslash -- measured on the binary of the v2.0.33, the `SplitPath
"C:/tmp/a.txt"` puts the whole tail in the name -- and the paths of a Unix
machine are cut at the slash. A drive is a thing of Windows, and the paths
of a Unix machine have none. The names of the script follow: the
`A_ScriptName` of a script of a Unix machine is the name of the file, and
not the whole path.

### The region of a window

The region of a window, on the X11, comes from the SHAPE extension of the
server: the window receives the region, and the region is read back from
the server before the change is declared. Measured on the box with a
process of its own, which is the only proof independent of the tree: the
`WinSet, Region, 10-20 w100 h60` of a window of the tree leaves the shape
"10,20 95x14" (cut by the window of 105x34), and the `WinSet, Region, , <the
window>` takes the region away.

---

## FreeBSD

FreeBSD is the other host the crate names, and it is the X11 backend and
nothing else: it has no `/dev/uinput`, and the desktop of the lab box
cannot exist on it — but the desktop of a FreeBSD is not the lab box. It
is the X11 one (`crates/ahk-box/src/lib.rs:82`), and the keyboard and the
pointer of that one are XTEST, the same calls of Xlib that a Linux with
an X server uses. `desktop_kind` answers `x11` by default on this machine
(`crates/ahk-box/src/freebsd/mod.rs`), and the runner falls back to the
lab box only when the symbols of Xlib do not resolve.

`DllCall` works: the loader of the crate has a branch for a FreeBSD
(`crates/ahk-box/src/native.rs`), the trampoline is the System V one —
the same ABI a Linux has — and `dlopen` and `dlsym` live in the libc of
the machine, so no `libdl` is needed. A call that names no library finds
its function in every image the process has loaded, the same way a Mac
does it, and a call that names one resolves it by its extension and by
its `lib` prefix.

The memory of the process is `/proc/self/mem`, and the procfs of a
FreeBSD is an optional mount: without it, the read says why it cannot
read.

The hotkeys of a FreeBSD are the keys of the X server: the tree grabs
the key on the root window with `XGrabKey`, and the event of the grab is
the answer of the hotkey. What X11 cannot carry is refused with the name
of the cause -- a hotstring (a text, and the X11 grabs keys), a wildcard
(`*a`, and the X11 grabs one combination of modifiers), a combination of
two keys (`a & b`), and a modifier held on its own.

The monitors of a FreeBSD are the ones of the RandR extension of the
server: the library of the X11 of a FreeBSD has the API of the version 1.4
of the extension, and the tree reads the monitors with it.

The tree builds for it (`x86_64-unknown-freebsd` is one of the targets
of the lab box); the release workflow builds no asset for it.

The desktop of a FreeBSD is **separate** from the one of a Mac, and the
two share only a few primitives of the data layer: the table of processes
out of `ps`, the layout of a BSD `sockaddr` and the number of
`O_NONBLOCK`. The whole of the sharing is `crates/ahk-box/src/bsd.rs`,
and each of the two machines names what it takes from it -- the FreeBSD
in `crates/ahk-box/src/freebsd/`, the Mac in `crates/ahk-box/src/macos/`.
The two can be un-united by deleting that one file and giving each
machine its own copy; the desktop of neither one depends on the sharing.

---

## macOS

macOS is a host the tree compiles for, the release workflow builds
assets for, and a host where the desktop is half carried:

- the files, the network (`curl`) and the machine (`getuid`,
  `gethostname` -- the Unix branch of `crates/ahk-box/src/sys.rs:46-157`)
  work, and so do the folders of the machine (`~/Library/Application
  Support`, `/Applications`, the agents of the user -- the table of
  `crates/ahk-box/src/machine.rs:286-325`);
- the **clipboard** is `pbpaste` and `pbcopy`, the **screen** is
  `screencapture`, the **dialogs** are the scripts of the system
  (`osascript`: the box of a text, the pickers of the open mode, the
  pickers of the save mode of a file and the notification), the **play of
  a sound** is `afplay`, and the **opening of a file** is `open`
  (`crates/ahk-box/src/macos/dialogs.rs` and the branches of
  `crates/ahk-box/src/desktop.rs`);
- the **native calls** work: the loader is the `dlopen` of the machine
  (`crates/ahk-box/src/native.rs:674-742`) and the trampoline is written
  by hand for the two ABIs of the Mac -- the x86-64 of the System V and
  the AArch64 of Apple (`native.rs:276` and `native.rs:408`). The ARM of
  a Mac is the only machine of the tree on which the AArch64 trampoline
  runs; the gate builds the binary on the runner of the Intel, and the
  native run of it is left to a machine of the arm;
- the **keyboard and the pointer** are the events of CoreGraphics, made by
  the tree and posted at the stream of the machine
  (`crates/ahk-box/src/macos/desktop.rs`, over the declarations of
  `macos/ffi.rs` and the table of virtual keys of `macos/keys.rs`). A
  process without the Accessibility permission refuses with that reason,
  and the keys and buttons it held are released when the run ends. The
  size of the screen and the monitors come from CoreGraphics, and the
  capture is the `screencapture` of the system;
- the windows of the session come from `CGWindowListCopyWindowInfo`,
  and the focus from the Accessibility (`macos/windows.rs`); **hotkeys**
  are the `RegisterEventHotKey` of Carbon on a thread of their own,
  **hotstrings** (`:btw:`, `:C:BTW:`, `:?:btw:`, `::sig`, BackSpace undo,
  Unicode layouts) and live **`InputHook`** (keyboard + mouse events and
  `VisibleText`/`VisibleNonText`/`KeyOpt("S")` suppression) run on
  CoreGraphics `CGEventTap` threads reading `CGEventKeyboardGetUnicodeString`
  while skipping synthetic `CGEventPost` events (`macos/hotkeys.rs`); the
  sound is CoreAudio for the names and the
  volume, the AppleScript for the mixer and `afplay` for the play
  (`macos/sound.rs`). A process that the person did not allow to post
  events or read the screen refuses with the name of the permission,
  and the keys, buttons and hotkeys it held are released when the run
  ends;
- the **Accessibility carries the windows of another program**
  (`macos/accessibility.rs`): the children of a window are the text and
  the controls of it, the writing of the place and of the size is
  `AXPosition` and `AXSize`, the title is `AXTitle`, the bringing to
  the front is `AXRaise`, and the closing and the minimizing are the
  pressing of the button of the close and of the button of the zoom.
  The always on top, the alpha and the shape of a window refuse, because
  the Accessibility has no attribute of that kind, and they say so;
- the **object model of a Mac is the AppleScript of an application**
  (`macos/applescript.rs`): the object is an application, the member is
  rendered as `tell application "X" to ...` and run with `NSAppleScript`.
  The interface of the object is not carried;
- the **memory of the process** is read and written with the calls of
  the Mach (`mach_vm_read_overwrite` and `mach_vm_write` on the task of
  the process); the memory of another process needs the right of the
  debugger;
- the **GUI of the script and its menus** are the helper of a Mac, a
  program of PyObjC that speaks the protocol of the helper of the box
  (`crates/ahk-box/helper/ahk-gui-mac.py`). It draws the window, the
  common controls, the lists of choices, the popup menu and the file of
  the events; the tables, the trees, the bar of the menu of the window,
  the tooltip and the second value refuse, and they say why;
- what still refuses is the **messaging**: the tree posts no message to
  a window of a Mac.

None of the macOS path was run: there is no Mac on the lab. The two
darwin targets are type-checked and clippy-clean, the shape of the
script of the AppleScript and of the box of a message is unit-tested, and
a Mac would have to show the rest.

Like the FreeBSD of the previous section, a Mac takes its data-layer
primitives from `crates/ahk-box/src/bsd.rs` -- the table of processes out
of `ps`, the BSD layout of a `sockaddr`, the number of `O_NONBLOCK` -- and
names them from its own module. The two desktops share nothing else, and
the macOS half of the sharing is one file that can be removed without
touching the FreeBSD half.

The floor of the machine is named by the build
(`MACOSX_DEPLOYMENT_TARGET`): the Intel of the binary goes back to the
Catalina (10.13) and the ARM of a Mac starts at Big Sur (11.0). The
floor is **measured** on the binary itself, the way the floor of the
Windows XP is measured on the import table of the PE: the load commands
of the Mach-O say which version of the system the binary asks for, and
the libraries it links say which machine it needs
(`scripts/macos/floor.sh`, and the gate of the tree).

The assets of the release workflow are `x86_64-macos` (built on
`macos-15-intel`), `aarch64-macos` (built on the runner of the Intel by
cross-compilation) and `universal2-macos` (the two of them in one file,
made with the `lipo` of the SDK). The runner of the arm is scarce and its
queue cancels the job, so the release does not ask for it: the two
architectures are built on the runner of the Intel, and the queue cannot
take the archive away.

**The binary of the release is not signed.** It is signed *ad-hoc* by the
toolchain, which is what the ARM of a Mac asks for, and it is not
notarized: a person who downloads it has to remove the quarantine of it
before it runs.

```sh
xattr -dr com.apple.quarantine ahk
```

The signing with the identity of a developer and the notarization are
the work of a separate task, and they need the certificate of the
Apple Developer Program.

---

## Windows

Windows is a host the tree compiles for, the release workflow builds an
asset for, and has a backend for: `ahk-box::windows`, the
`WindowsDesktop` (`crates/ahk-box/src/windows/`), behind
`#[cfg(windows)]`. The runner picks it by the target alone, with no
switch (`crates/ahk-cli/src/main.rs:220-223`). The design of it is in
[`windows-backend.md`](windows-backend.md); the behaviour is measured
against AutoHotkey v2.0.33.

### What Windows answers

- The **keyboard and the pointer** are `SendInput` of user32.
- The **screen** is `BitBlt` and `GetDIBits`; the **pictures** are the
  `png` of the tree over that capture.
- The **windows of the session** are `EnumWindows` and the criteria of
  user32, with the controls, the styles and the toplevel enumeration.
- The **clipboard** is the clipboard of user32.
- The **hotkeys, hotstrings and `InputHook`**: key combinations use
  `RegisterHotKey` on a thread of their own with a window of the machine
  (whose wait is kernel32 `CreateEventW`, not `Condvar`, for XP
  compatibility); hotstrings (`:btw:`, `:C:BTW:`, `:?:btw:`, `::btw`) and
  `InputHook` (keyboard/mouse events plus `VisibleText`/`VisibleNonText`/
  `KeyOpt` capture) run on the low-level hooks (`SetWindowsHookExW` with
  `WH_KEYBOARD_LL` and `WH_MOUSE_LL`).
- The **sound**: the volume and the mute are the endpoint volume of
  WASAPI (`MMDeviceEnumerator` + `IAudioEndpointVolume`, Vista); the
  play is `PlaySoundW` of winmm, which is of Windows 2000. On XP the
  class of Vista is not there (measured on the XP guest of the lab),
  and the mixer API of winmm
  answers in its place -- the way of the v1 (`windows/mixer.rs`).
- The **dialogs**: the pickers are the `IFileDialog` of the shell
  (Vista). On XP the class is not there (measured on the XP guest of
  the lab), and the common
  dialogs of comdlg32 answer in their place (`GetOpenFileNameW`,
  `GetSaveFileNameW`, and `SHBrowseForFolderW` for the folders --
  `windows/picker.rs`).
- The **processes** are the processes of kernel32; the **registry**
  is the registry of `advapi32`; the **trash** is `SHFileOperationW`.
- The **files** work, and the creation time of a file can be set
  (`crates/ahk-box/src/files.rs:881-885`).
- The **native calls** work: `LoadLibraryW` / `GetProcAddress`, and the
  trampoline for `x86_64` (`crates/ahk-box/src/native.rs:315-384`).
- The **network** works, through `curl` -- which is `curl.exe` on
  Windows 10 1803 and later, and nothing before it.
- The **machine** is read from the environment (`USERNAME`,
  `COMPUTERNAME`).
- The **GUI** is the common controls v6 of `comctl32`
  (`InitCommonControlsEx`), loaded at runtime.

The calls newer than XP are asked by name at runtime
(`windows/sys.rs:the_symbol_of`), with the fallback of the older API
or the refusal with the reason -- the rule of
[`windows-legacy.md`](windows-legacy.md). That is what lets one body of
code serve the modern Windows and the XP floor.

### The floor of the toolchain

`ahk-box` and `ahk-cli` use the standard library, so their floor is the
floor of the toolchain, not of this tree -- unless the toolchain is
emended, which is what the XP build does.

**Windows 10 is the minimum of the shipped `std`.** Rust 1.78 raised
the requirement of the tier-1 Windows targets to Windows 10:

> Rust 1.78 has increased its minimum requirement to Windows 10 for the
> following targets: `x86_64-pc-windows-msvc`, `i686-pc-windows-msvc`,
> `x86_64-pc-windows-gnu`, `i686-pc-windows-gnu`,
> `x86_64-pc-windows-gnullvm`, `i686-pc-windows-gnullvm`.

-- the compatibility notes of [Rust 1.78.0](https://blog.rust-lang.org/2024/05/02/Rust-1.78.0/).
Before that the floor was Windows 7. The reason was the target tier
policy, not an API of `std`: the old targets could no longer be tested
in CI and were not supported by their vendor
([the announcement](https://blog.rust-lang.org/2024/02/26/Windows-7/)).

The Windows asset of the release workflow is `x86_64-pc-windows-msvc`,
built with the stable toolchain, so that runner runs on Windows 10 and
later. Its floor is in fact Windows 10 version 1703: the newest call
the backend imports by name is `SetProcessDpiAwarenessContext`
(`windows/screen.rs`).

**The tier-3 `win7` targets are the way below that floor.**
`x86_64-win7-windows-msvc`, `i686-win7-windows-msvc`,
`x86_64-win7-windows-gnu` and `i686-win7-windows-gnu` exist since Rust
1.76. They are tier 3, so the standard library is not shipped for them:
it is built with `-Z build-std` on a nightly toolchain. The `std` of
those targets carries the Windows 7 baseline, which is still Vista+
APIs -- fine for Windows 7, not for XP. The tree uses the GNU flavour
of them, with the `std` emended for the era of XP
([Windows XP](#windows-xp) below). A Windows 7 machine is above that
floor by construction; it is not measured, because the lab has no
Windows 7 machine.

### Windows XP

The short answer: **the runner of this tree runs on Windows XP SP3, in
both dialects.** The way is the tier-3 target
`i686-win7-windows-gnu` with a **patched standard library**
(`scripts/xp/patch_std.py` emends the `std` for the era of XP), built
with `-Z build-std=std,core,alloc,panic_abort` on a nightly. The
binary of 2,68 MB runs the v1 and the v2 on the XP guest of the lab,
and the report comes back through the floppy
(`scripts/xp/README.md`, "O ahk.exe no XP, nos dois dialectos").

The floor is measured, not quoted: the probe of `scripts/xp/floor`
asked the XP machine for every symbol the binaries import -- **352
asked, 352 present, none missing** (`scripts/xp/floor-xp-sp3.txt`).
The gate (`scripts/xp/gate.py`) reads that measurement and fails on a
symbol the machine does not have, and on a symbol nobody asked about.

What is proven, and what is not:

| The machine | The state |
|---|---|
| Windows XP SP3, 32 bits | **measured**: the `hello`, the `ahk.exe` in v1 and in v2 run on the guest of the lab (5.1 build 2600) |
| Windows XP x64 / Server 2003 x64 | **measured**: the binary of `x86_64-win7-windows-gnu` runs the v1 and the v2 on the XP x64 SP2 guest of the lab (5.2 build 3790); the floor of the x64 is 359 symbols asked, 359 present, none missing (`scripts/xp/floor-xp-x64.txt`) |
| Vista, 7, 8, 8.1 | **not measured**: no machine of the lab. By construction the import table is XP-clean and the newer calls resolve at runtime, so the floor is below them -- but the floor of this tree is a measurement, not a quotation |
| Windows 10 / 11 | **measured on the host** (build 26300): the same binaries run the v1 and the v2, and the report is the same |

The two COM classes of Vista are measured too: `CLSID_FileOpenDialog`
(the picker) and `CLSID_MMDeviceEnumerator` (the volume of WASAPI) are
**not registered** on XP -- the answer is `0x80040154`. The script is not
refused there: the common dialogs of comdlg32 and the mixer of winmm
answer in their place, the way of the v1. `CLSID_ShellLink` is registered.
The play of the sound (`PlaySoundW`) is of Windows 2000 and stays.

The measurements and the rule of the three floors are in
[windows-legacy.md](windows-legacy.md); the tools of the lab are in
[`scripts/xp/README.md`](../scripts/xp/README.md).

#### Why the `std` is patched

The loader of Windows resolves the imports of a PE before the first
instruction of the program runs. A symbol that XP's `kernel32.dll` does
not have is not a runtime error: it is a refusal to start. The import
table of the modern MSVC build carries:

| Import | Where it comes from | First Windows |
|---|---|---|
| `api-ms-win-core-synch-l1-2-0.dll` (`WaitOnAddress`, `WakeByAddressSingle`, `WakeByAddressAll`) | `std`, the thread parking | Windows 8 (Windows 7 with the platform update) |
| `GetSystemTimePreciseAsFileTime` | `std`, the clock | Windows 8 |
| `IsThreadAFiber` | `std` | Windows 8 |
| `SetThreadStackGuarantee` | `std`, the stack overflow guard | Vista SP2 |
| `GetFileInformationByHandleEx` | `std`, the file metadata | Vista |
| `GetFinalPathNameByHandleW` | `std`, `fs::canonicalize` | Vista |
| `CompareStringOrdinal` | `std` | Vista |
| `SwitchToThread`, `CancelIo` | `std` | Vista |
| `CreateWaitableTimerExW`, `WaitForSingleObjectEx` | `std` | Windows 7 |
| `api-ms-win-crt-*.dll` and `VCRUNTIME140.dll` | the Universal CRT | Windows 8 api sets; the UCRT does not exist on XP at all |

XP has none of the api sets, no Universal CRT, no SRWLOCK and no FLS.
A binary that imports them stops at the loader, before `main`, with
*"the procedure entry point ... could not be located"*.

Pinning an older toolchain does not fix it. Rust 1.77 -- the last
version before the 1.78 floor -- still imports `AcquireSRWLockExclusive`,
`TryAcquireSRWLockExclusive`, `ReleaseSRWLockExclusive`,
`InitializeSListHead`, `SetThreadStackGuarantee` and, with a static
CRT, `InitializeCriticalSectionEx` and the `Fls*` family: all of them
are Vista+ APIs, and all of them are static imports. Rust deleted the
delayed binding that made XP possible in **1.51.0**
([PR #81250](https://github.com/rust-lang/rust/pull/81250): *"The
minimum supported Windows version is now Windows 7. Windows XP and
Windows Vista are no longer supported"*), and the XP tier-3 target
became `no_std`-only in 1.61.0
([PR #94499](https://github.com/rust-lang/rust/pull/94499)). An
XP-capable `std` existed from 1.2 to 1.50, and it never came back --
so the tree emends the `std` it has instead of pinning an old one.

#### A binary without `std` can run on XP

The toolchain itself is not the obstacle: a `no_std` Rust program -- a
global allocator over `HeapAlloc`, a `#[panic_handler]`, and three
calls to `kernel32` -- built for `i686-pc-windows-gnu` with the MinGW
of the `msvcrt` flavour, imports:

```
KERNEL32.dll:  DeleteCriticalSection, EnterCriticalSection, GetLastError,
                GetProcessHeap, GetStdHandle, GetTickCount, HeapAlloc,
                HeapFree, InitializeCriticalSection, LeaveCriticalSection,
                SetUnhandledExceptionFilter, Sleep, TlsGetValue,
                VirtualProtect, VirtualQuery, WriteFile
msvcrt.dll:    malloc, free, memcpy, memset, exit, _initterm, ...
```

Every one of those is on Windows XP SP3. There is no `api-ms-win-*`
import, no Universal CRT, no Vista+ symbol; the PE subsystem version
is 4.0, which the loader of XP accepts. The probes of the lab
(`scripts/xp/probe`, `scripts/xp/floor`) are binaries of this kind,
and they run on the guest. The decision record of the Rust compiler
team when it dropped XP said it in as many words
([compiler-team#378](https://github.com/rust-lang/compiler-team/issues/378)):
*"Removing official XP support would not stop anyone from compiling to XP
(minus the std) so long as LLVM and their linker still support XP
targets."*

The MinGW matters here: Rust's `*-windows-gnu` target links `msvcrt`,
the CRT that Windows itself has shipped since NT, and `msvcrt.dll` is on
XP. The other CRT -- the Universal one -- would break the binary with
its `api-ms-win-crt-*` imports. The toolchain of the XP build therefore
has to be the `msvcrt` flavour of MinGW, not the `ucrt` flavour
(llvm-mingw defaults to it).

Two smaller floors of the same kind: the `i686` target enables SSE2 by
default, and the minimum CPU of Windows XP is a Pentium 233, which has
no SSE2 -- `-C target-feature=-sse2` buys the older machines, and any
real XP machine of the last twenty years is a Pentium III or later. And
a 32-bit XP is the target that matters: the 64-bit XP is a rarity, and
the `x86_64` Windows targets are the ones that carry the tier-1
instruction set of Rust 1.78.

#### How the XP build is made

The pieces:

1. **The Windows backend** (`ahk-box::windows`), measured against
   v2.0.33 -- the same body the XP floor uses.
2. **The calls newer than XP** (seven of them: `SHGetKnownFolderPath`,
   `SHCreateItemFromParsingName`, `GetDpiForMonitor`, `GetDpiForSystem`,
   `SetProcessDpiAwarenessContext`, `GetUserDefaultLocaleName`,
   `QueryFullProcessImageNameW`) are questions to the name of the
   function at runtime (`the_symbol_of`), or calls of the era of XP.
   The wait of the hotkeys is the `CreateEventW` of kernel32, not the
   `Condvar` of the `std`, which is of Vista.
3. **The `std` is emended, not dropped**: `scripts/xp/patch_std.py`
   rewrites the Vista+ calls of the `std` (the FLS family, the SRW
   locks and the mutex, the `Condvar`, `GetFileInformationByHandleEx`,
   the trio of `ProcThreadAttributeList`, `CreateSymbolicLinkW`, ...)
   over the APIs of Windows 2000. The `-Z build-std` recompiles it;
   the build folder of the target has to be erased for the emend to
   enter the binary, because the fingerprint of the cargo does not
   change when the `std` changes.
4. **The fallbacks of the era of XP**: the picker of Vista
   (`IFileDialog`) and the volume of WASAPI (`MMDeviceEnumerator`)
   are not registered on XP, so the common dialogs of comdlg32
   (`windows/picker.rs`) and the mixer API of winmm (`windows/mixer.rs`)
   answer in their place -- the way of the v1.
5. **The gate and the floor**: `scripts/xp/gate.py` over the measured
   `scripts/xp/floor-xp-sp3.txt` and `scripts/xp/floor-xp-x64.txt`,
   and the probe that asks the two machines.

The build of the laboratory and of the release is one script, which
pins the nightly, emends the `std`, builds and gates:

```sh
# the thirty-two bits
powershell -NoProfile -ExecutionPolicy Bypass scripts/xp/release.ps1
# the sixty-four bits
powershell -NoProfile -ExecutionPolicy Bypass scripts/xp/release.ps1 \
  -Target x86_64-win7-windows-gnu
```

The script downloads the MinGW of the `msvcrt` flavour when the machine
has none (the winlibs of thirty-two bits, the `w64devkit` of sixty-four
with the empty stub of `libgcc_eh`), and `-Mingw` names a toolchain that
is already there. The nightly is pinned (`nightly-2026-11-13`): the
emends anchor to the text of the `std`, and a floating nightly breaks
them.

#### What the XP runner of this tree does not give

- **The proof of the middle Windows.** Vista, 7, 8 and 8.1 are above
  the XP floor by construction -- the import table is XP-clean and the
  newer calls resolve at runtime -- but the lab has no machine of them,
  and the floor of this tree is a measurement, not a quotation.
- **The CPU below the Pentium III.** The build keeps SSE2 (the default
  of the `i686` target), so a machine whose CPU has no SSE2 -- the
  Pentium 233 that is the minimum of XP -- does not run it. Any real XP
  machine of the last twenty years is a Pentium III or later.

The picker and the volume, which the first version of this page listed
as refusals of XP, are carried now: the common dialogs of comdlg32 and
the mixer API of winmm answer on the XP machines, measured in both
dialects. The release workflow builds the XP binary as an asset
(`i686-windows-xp`, `x86_64-windows-xp`), and the CI gates it
([windows-legacy.md](windows-legacy.md), "The release").

If the goal is only "a machine that still runs Windows XP must run AHK
scripts", the cheaper answer is still the interpreter that already
ships: the AutoHotkey v1.1.37.02 binary, whose import table is XP-clean
as well. The case for this tree on XP is the case for the tree: one
interpreter, two dialects, the surface documented in thirteen languages,
and a backend that is a real desktop.

---

## The targets

| Target | `ahk` (no_std) | `ahk-box` + `ahk-cli` | In the release workflow |
|---|---|---|---|
| `x86_64-unknown-linux-gnu` | yes | yes | yes, glibc 2.31 and later |
| `aarch64-unknown-linux-gnu` | yes | yes | yes, glibc 2.31 and later |
| `x86_64-pc-windows-msvc` | yes | yes | yes, Windows 10 and later |
| `i686-pc-windows-msvc` | yes | builds, needs a Windows SDK | no |
| `i686-pc-windows-gnu` | yes | builds, needs the MinGW | no |
| `i686-win7-windows-gnu` | yes | builds: nightly, `-Z build-std`, the `std` patched for XP; the gate passes | yes -- `i686-windows-xp` |
| `x86_64-win7-windows-gnu` | yes | builds: the same, with the stub of `libgcc_eh`; the gate passes | yes -- `x86_64-windows-xp` |
| `x86_64-apple-darwin` | yes | yes | yes -- `x86_64-macos`, floor 10.13 |
| `aarch64-apple-darwin` | yes | yes | yes -- `aarch64-macos`, floor 11.0; cross-compiled on the runner of the Intel |
| `x86_64-unknown-freebsd` | yes | yes | no |
| `thumbv7em-none-eabihf` | yes | no | no |
| `x86_64-unknown-none` | yes | no | no |

The Linux assets are built inside `rust:1.98-slim-bullseye` and not on
the runner of the workflow, because glibc 2.31 is the floor the release
notes promise and the image of the runner (Ubuntu 24.04, glibc 2.39)
would make a binary that does not run on the older systems
(`.github/workflows/release.yml:44-61`).

The assets of a Mac are built with the floor of the machine named by the
`MACOSX_DEPLOYMENT_TARGET` of the build, and the floor is measured on
the binary before the archive is made
(`scripts/macos/floor.sh`): the load commands of the Mach-O say which
version of the system the binary asks for, and the libraries it links say
which machine it needs -- a binary that links a library of a package
manager is a binary that runs on one machine and on no other.

---

## The gate

The gate of the tree builds on Ubuntu 24.04, on Windows 2022 and on macOS
15 of the Intel, and builds the language crate for the two bare-metal
targets beside them (`thumbv7em-none-eabihf` and `x86_64-unknown-none`).
It runs `clippy`, the suite, the parity of the surface of the three
dialects, and the checks of the documents (`.github/workflows/ci.yml`).

The target of the ARM of a Mac is cross-built and clippy-checked on the
runner of the Intel, the way the release builds the asset. The gate does
not ask for the runner of the arm: it is scarce, its queue cancels the
job, and a queue that cancels a job must not close the gate of the tree.
The run of the AArch64 trampoline on a real Mac is therefore not part of
the gate; the build still reads the code of the `target_arch = "aarch64"`.

The gate of the XP floor is the other one: `scripts/xp/gate.py` reads
the import table of a PE and fails when the binary asks for a symbol
the XP machine does not have -- or for a symbol nobody asked the
machine about. The authority is the measurement
(`scripts/xp/floor-xp-sp3.txt` and `scripts/xp/floor-xp-x64.txt`), not
a list of quotations: a floor that was not measured is a floor that is
guessed. The CI runs it over the two XP builds (the `windows-xp` job
of `.github/workflows/ci.yml`), through `scripts/xp/release.ps1`.

The gate of the floor of a Mac is `scripts/macos/floor.sh`, and the gate
runs it on the runner of the Intel, over the binary of the Intel and the
cross-built binary of the ARM.

The release workflow builds eight assets: `x86_64-windows`,
`x86_64-linux-gnu`, `aarch64-linux-gnu`, `x86_64-macos`,
`aarch64-macos`, `universal2-macos` (the two of the Mac in one file),
and the two of the XP floor, `i686-windows-xp` and
`x86_64-windows-xp`. The project is not released yet; the workflow
builds the assets and a tag publishes them.
