# The desktop backend

| [English](desktop-backend.md) | [Español](es/desktop-backend.md) | [Português (Brasil)](pt-BR/desktop-backend.md) | [Français](fr/desktop-backend.md) | [Italiano](it/desktop-backend.md) | [Polski](pl/desktop-backend.md) | [Türkçe](tr/desktop-backend.md) | [Deutsch](de/desktop-backend.md) | [Русский](ru/desktop-backend.md) | [日本語](ja/desktop-backend.md) | [中文（简体）](zh/desktop-backend.md) | [繁體中文](zh-Hant/desktop-backend.md) | [한국어](ko/desktop-backend.md) |

Language: English


The language does no I/O of its own. Everything a script does to the
machine -- type a key, move the pointer, read a pixel, look at a window,
read the clipboard, call a library -- goes through one trait, and the
crate that implements it is `ahk-box`. That implementation is what this
document is about.

The short version, and the one to read first: **the backend is a Linux
desktop.** Its keyboard is a uinput device, its pointer is a uinput
device, its screen is read with `grim`, its dialogs are `zenity`, its
sound is `pactl`. On a host that is not Linux the crate still compiles and
every one of those actions answers a reason -- `NotLinux` when the
primitive is a kernel device, or the failure of the program the primitive
shells out to (`grim failed: sh: line 0: grim: not found`) when it is
not. It does not answer a wrong value and it does not answer `false`.
That refusal is honest and it is worth knowing, but it is the answer of
the box and not of a script on another host: Windows, macOS and FreeBSD
have native backends that answer their own machines ([platforms.md](../platforms.md)).

The files, the network (`curl`) and the native calls (the library of the
host itself) are the program's and not the desktop's; on the other hosts
the native backends answer the rest too.

The box also carries the **GUI and the menus** (through
the GTK helper of the window), the **object model of the session** (D-Bus,
whose object is a `DBusObject`, and the guest of the box for the `ProgID`s
that only exist on Windows), the **messaging and events of X11**, and the
**reading of the memory of the process** (`/proc/self/mem`). These are
described at the end of this document.

## Deep-dive chapters

- [Capabilities, input, windows, hotkeys and GUI](../backend/capabilities.md) — keyboard, pointer, screen, windows, clipboard, sound, dialogs, files, network, device processes, hotkeys, X11 messaging/events, and GTK GUI/menus
- [Native calls, variables, COM/D-Bus, Wayland/XKB and memory](../backend/native-and-ipc.md) — `DllCall`, Win32 library mapping, machine & environment variables, native COM shims & `DBusObject`, universal XKB/Wayland/AT-SPI2, and `/proc/self/mem`
- [windows-backend.md](../windows-backend.md) and [desktop-backend-windows.md](desktop-backend-windows.md) — native Windows backend details
- [platforms.md](../platforms.md) — platform matrix across Linux, Windows, macOS and FreeBSD

## The seventeen capabilities

`ahk::desktop::Desktop` is the sum of seventeen traits and has no method of
its own. A desktop writes the ones it has, and the methods it does not write
fall back to a default; most of the defaults refuse with a sentence such as
"this desktop cannot ...", and a few answer the empty value of a machine that
does not say.

| Trait | What it is for | The box implements it |
| --- | --- | --- |
| `Keyboard` | Type text, press a key, hold a key, read which keys are down. | Yes, with uinput. |
| `Pointer` | Click, move, hold and release a button, read the position, set the speed and the delay. | Yes, with an absolute uinput pointer. |
| `Screen` | Capture a region, read a pixel, search for a colour, read the size of the screen. | Yes, with `grim`. |
| `WindowsRead` | Whether a window is active, whether one exists, the title of the active one. | Yes, through the compositor. |
| `WindowsChange` | The change of a window: move it, write its title, make it active, close it. | Yes, through the compositor. |
| `Processes` | Run a command, launch a program, read and write an environment variable. | Yes, through `sh -c`. |
| `Files` | Every file, folder and ini operation, and the working directory. | Yes, on the filesystem. |
| `Clipboard` | Read the text of the clipboard, write it. | Yes, with `wl-paste` / `wl-copy` or `xclip` / `xsel`. |
| `Timers` | Whether the desktop takes the timers over. | Yes -- and it does not take them over. |
| `Hotkeys` | Register a hotkey, take one away, list them, ask which one fired. | Yes, by watching the keyboard. |
| `Native` | Call a function of a library. | Yes, with a trampoline. |
| `Com` | The object model of the session: an object of another program, and the members of it. | Yes, with D-Bus, with the shims of the COM of the v1, and with the guest for the `ProgID`s of Windows. |
| `Sound` | Read and set the volume, read and set the mute, play a file, play a tone. | Yes, with `pactl` and `paplay`. |
| `Machine` | The user, the computer, the shell, the folders, the version, the language, the elevation, the idle times. | Yes, from the Linux machine. |
| `Dialogs` | An input box, a file selection, a folder selection. | Yes, with `zenity`. |
| `Network` | Download a file. | Yes, with `curl`. |
| `Pictures` | Load a picture, look for a picture on the screen. | Yes, with the `png` crate and `grim`. |

The windows are two traits and not one: `WindowsRead` asks the machine
and `WindowsChange` writes to it. A name that asks a question and a name
that writes one do not need the same capability of the machine, and a
host that carries one of them does not have to carry the other. The
trait `Windows` is the sum of the two and has no method of its own: it is
the name that `Desktop` carries and the name that the callers know.

The design decision behind the split is in the trait itself: a desktop
with a keyboard and no pointer says so about the pointer alone, and the
script that asks for the pointer is told why it cannot have it. There is
no blanket implementation, so a new implementor writes all seventeen and
the compiler makes sure none of them was forgotten.

The rule that follows from it: **a question the machine cannot answer
fails with the reason.** It does not answer `false`, and it does not
answer zero. A script that cannot tell whether the right window is in
front has to stop, because a script that types into the wrong window is
worse than a script that fails.

## The platforms, side by side

The names of the dialect are the same on every platform. The desktop is
the one thing that differs, and it differs a lot.

| Area | Linux + Wayland (the box) | Linux + X11 | FreeBSD | macOS | Windows (this workstation) |
| --- | --- | --- | --- | --- | --- |
| Keyboard | uinput device, 4 s to appear | XTEST through Xlib, or uinput | XTEST through Xlib | CoreGraphics events, with Accessibility | `SendInput`, `WH_JOURNALPLAYBACK` (`SendPlay`) and `BlockInput` of user32 |
| Pointer | Absolute uinput device | XTEST, honours the server's focus | XTEST, honours the server's focus | CoreGraphics events, with Accessibility | `SendInput` of user32 |
| Screen | `grim` | `XGetImage` through Xlib | `XGetImage` through Xlib | `screencapture`; size and monitors from CoreGraphics | `BitBlt` and `GetDIBits` |
| The reading of a window | `ext_foreign_toplevel_list_v1` + `zcosmic_toplevel_info_v1` | Xlib toplevels | Xlib toplevels | `CGWindowListCopyWindowInfo` for the listing and the pid, and the children of the Accessibility for the text and the controls | `EnumWindows` and the criteria of user32 |
| The window of the script | the GTK helper of the window | the GTK helper of the window | the GTK helper of the window | the helper of a Mac (`helper/ahk-gui-mac.py`), in the same JSON-lines of the helper of the box | the windows of user32 |
| The change of a window of another program | the IPC of the compositor, and the reason when it has none | the Xlib toplevel list and the EWMH | the Xlib toplevel list and the EWMH | the Accessibility: `AXPosition`, `AXSize`, `AXTitle`, `AXRaise` and the buttons of the close and of the zoom | `EnumWindows` and the criteria of user32 |
| Clipboard | `wl-paste` / `wl-copy` | `xclip` or `xsel`, or the reason | `xclip` or `xsel` | `pbpaste` / `pbcopy` | The clipboard of user32 |
| Sound | `pactl` / `paplay` | The same commands | native base `/usr/sbin/mixer` for master and microphone volume/mute; `paplay`/`pw-play`/`play`/`aplay` for playback | CoreAudio, the AppleScript mixer, `afplay` | The endpoint volume of WASAPI |
| Dialogs | `zenity` | `zenity` | `zenity` / `notify-send` from FreeBSD ports | `osascript` for the pickers; the box of a message is drawn by the helper of the window, with the icon of the script | The `IFileDialog` of the shell |
| Files | The filesystem | The filesystem | The filesystem | The filesystem -- works | The filesystem -- works |
| Network | `curl` | `curl` | `curl` | `curl` -- works | `curl` -- works |
| Hotkeys | A watched `/dev/input/eventN` (hotkeys, hotstrings, selective `InputHook` via `EVIOCGRAB` + `/dev/uinput`) | The X11 keys of the server + `/dev/input/eventN` selective `InputHook` | `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) hotstrings and hook keybindings, and `XGrabKeyboard` selective `InputHook` | Carbon `RegisterEventHotKey` + `CGEventTap` hotstrings and `InputHook` | `RegisterHotKey` + `WH_KEYBOARD_LL`/`WH_MOUSE_LL` `InputHook` and hotstrings |
| Native calls | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` | `dlopen` / `dlsym` -- works, with the trampoline of the machine | `LoadLibraryW` / `GetProcAddress` -- works |
| Libraries of Windows | The raven | The raven | refuses: there is no loader of Windows | refuses: there is no loader of Windows | Called directly; there is no raven |
| Machine | The Linux machine | The Linux machine | The environment | The Unix machine | The environment |
| Pictures | `png` + `grim` | `png` + `XGetImage` | `png` | `png` | `png` for a file, the capture for the screen |
| The memory of a process | `/proc/self/mem` | `/proc/self/mem` | `/proc/self/mem`, when the procfs is mounted | `mach_vm_read_overwrite` and `mach_vm_write` | `ReadProcessMemory` |
| The object model | the shims, D-Bus and the guest | the shims, D-Bus and the guest | the shims and D-Bus | the AppleScript of an application | COM |

The backend is three implementations of the same seventeen traits:

- `LabDesktop`, in `ahk-box::desktop` and its sibling modules, is the
  uinput/Wayland one. It is the one the runner makes by default, and it
  compiles everywhere and works on Linux.
- `X11Desktop`, in `ahk-box::x11`, is the X11 one. It is compile-gated to
  Linux and FreeBSD, and it is selected by `AHK_DESKTOP=x11` when the
  Xlib and XTEST symbols resolve. It is additive: nothing in
  `desktop.rs` changes its behaviour when it is chosen.
- `WindowsDesktop`, in `ahk-box::windows`, is the Windows one. It is
  compile-gated to Windows and the runner makes it there by the target
  alone (`crates/ahk-cli/src/main.rs:154-171`): there is no switch to
  pick it, because the Linux desktop is not there to be picked instead.
  The plan of it is in [`windows-backend.md`](../windows-backend.md).

The desktop of a Mac is the `LabDesktop` of the box with the branches of
macOS: the clipboard, the screen, the dialogs, the play of a sound and
the opening of a file go through the tools of the system, and the
keyboard, the pointer and the monitors are the CoreGraphics of the
machine (`ahk-box::macos::desktop`). A process that the person did not
allow to post events refuses with the name of the Accessibility
permission, and the keys it held are let go when the run ends. The
windows of the session and foreign window controls come from
`ahk-box::macos::windows` and `ahk-box::macos::accessibility`, the hotkeys
(Carbon `RegisterEventHotKey`), hotstrings (`CGEventTap` +
`CGEventKeyboardGetUnicodeString`), and live `InputHook` (`CGEventTap`)
from `ahk-box::macos::hotkeys`, the sound from `ahk-box::macos::sound`,
application automation from `ahk-box::macos::applescript`, process memory
from `mach_vm_read_overwrite`/`mach_vm_write`, and the script's GUI and
popup menus from the PyObjC helper (`helper/ahk-gui-mac.py`). A process
that the person did not allow to post events or read the screen refuses
with the name of the permission, and the keys, buttons and hotkeys it
held are released when the run ends. The foreign-window messaging, the
folder save/name picker, the object interface of the AppleScript and every
op of the macOS GUI helper (`64/64`, 0 refused) are carried now; what still
refuses with the reason of the machine is always-on-top/alpha/region on a
foreign window (the Accessibility of a Mac has no attribute of that kind).

The desktop of FreeBSD is the `X11Desktop` of `ahk-box::x11`, and it is
the default there (`ahk-box::freebsd`): a FreeBSD has no uinput device,
and the runner does not start on a desktop whose keyboard refuses. The
two desktops are separate: the only code they share is `ahk-box::bsd`,
the few primitives of the data layer that the two machines really have in
common (the table of processes out of `ps`, the BSD layout of a
`sockaddr`, the number of `O_NONBLOCK`). That module is the whole of the
sharing, and each desktop names what it takes from it, so that the two
can be separated again by deleting one file.

The names are the names of v2 on every platform; the desktop of this
tree is the Linux one, and the Windows one answers the questions the
machine of the script runs on.

FreeBSD is the other host the crate names: it has no `/dev/uinput`, so it
is the X11 backend and nothing else.

### What "fails" means, precisely

A capability that the host does not have does not answer `false` and does
not answer zero. It answers `Err` with a sentence, and the runtime turns
that into the `error` of the report. A script can catch it with `try`,
and a client reads it out of `error`.

The one thing that is not a failure on any host is a question whose
answer is genuinely "no": a window that is not there is `Absent` and
`WinExist` answers 0, and a file that is not there is the empty text. The
difference between "no" and "cannot tell" is the whole point of the
`WindowAnswer` enum, and it is the reason the focus check on a Wayland
session is a pixel and not a window title.

## Driving a real desktop

A script of this runtime does what a person would do:

- it types keys into whatever has the focus;
- it moves the real pointer and clicks real things;
- it can launch programs, and they stay launched after the script ends;
- it can write the clipboard, and the clipboard is shared with everything;
- it can set the volume of the machine;
- it can ask the user a question and wait for the answer.

Three habits make that safe.

**Read the script before you run it.** There is no sandbox and no
permission prompt: `Send "rm -rf"` typed into a terminal is a person
typing it. A script that came from somewhere else is a script to read
first.

**Keep the emergency stop in mind.** The run is stoppable from outside
through the pid file, and the pid file is described in
[the runner and the report](../runner-and-report.md#the-pid-file-and-the-emergency-stop).
The `--timeout` flag and the step rail are the bounds inside the runtime,
and neither of them stops a statement that is already slow.

**Check the focus, do not assume it.** A script that types into the wrong
window is worse than a script that fails. The three readings that work
whatever the desktop is are `MouseGetPos`, `PixelGetColor` and
`PixelSearch`, and they are read from the frame the compositor draws.
`WinActive` and `WinExist` are the window-level questions, and on a
compositor that does not publish the focus the answer is a reason and not
a guess.

The first use of the keyboard and of the pointer costs four seconds each,
because the compositor has to adopt the device. A script that clicks once
and reads a pixel is a script that takes nine seconds, and that is not a
regression: it is the price of the device being a real device.

---
