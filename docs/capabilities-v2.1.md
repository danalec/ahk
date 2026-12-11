# The capability grid of the AutoHotkey v2.1 (alpha.39)

> **Generated.** The generator is `scripts/gen-capability-matrix.py`, and the facts it reads are `crates/ahk/reference/ahk_platforms.py` and the surface table of the dialect. Do not edit this page: edit the facts, or the rule, and run the generator.

The grid places **741 names** of the surface -- the 877 entries of the table of the AutoHotkey v2.1 (alpha.39), with the names that the table carries twice written once -- against **five hosts**. Every name of the tree answers `value` in the surface of the dialect on every host -- the state of the dialect is not the question of this page. The question here is the one a script asks at the run: when this name does its work, does the machine it runs on have the capability the work needs?

The answer is inherited, and the inheritance is the design of the tree: a name does its work through the capabilities of the `Desktop` trait -- the twenty-three of this page are that trait, read the way a script asks for them -- and a platform carries a capability or it does not. So the page is the **capability** table first, and then every name with the capability it needs and the status it inherits.

- [The legend](#the-legend)
- [How a name inherits its status](#how-a-name-inherits-its-status)
- [The capabilities](#the-capabilities)
- [The summary](#the-summary)
- [The families](#the-families)
- [The shapes of the difference](#the-shapes-of-the-difference)
- [The grid, name by name](#the-grid-name-by-name)
  - [The parser and the run of a script](#the-parser-and-the-run-of-a-script)
  - [The core of the language](#the-core-of-the-language)
  - [The objects of the language](#the-objects-of-the-language)
  - [The dates and the times](#the-dates-and-the-times)
  - [The files and the drives](#the-files-and-the-drives)
  - [The keys, the pointer and the hotkeys](#the-keys-the-pointer-and-the-hotkeys)
  - [The windows, the GUI and the menus](#the-windows-the-gui-and-the-menus)
  - [The screen and the pixels](#the-screen-and-the-pixels)
  - [The native calls and the memory](#the-native-calls-and-the-memory)
  - [The registry](#the-registry)
  - [The object model of the session](#the-object-model-of-the-session)
  - [The machine and the environment](#the-machine-and-the-environment)
  - [The clipboard](#the-clipboard)
  - [The sound](#the-sound)
- [Regenerating](#regenerating)

---

## The legend

| The mark | The status | What it means |
|---|---|---|
| 🟢 Full | Full | the capability is carried, and the name does its work |
| 🟡 Partial | Partial | the capability is carried with a limit the note names: a permission, a tool of the session, or a part of the work that refuses |
| 🟠 Planned | Planned | the capability is not carried, and the tree intends to carry it |
| 🔴 Unsupported | Unsupported | the capability is not carried and no document intends it: the call answers the reason |
| ⚪ Unknown | Unknown | no document of the tree measures this name on this host. The tree carries the name; what the host answers is not written down |

`Unknown` is a status and not a hole. A cell that no measurement covers says so, because a grid that fills it with `Full` is a claim the tree cannot keep, and a grid that fills it with `Unsupported` is a claim that is not true either.

## How a name inherits its status

1. The name belongs to a family -- the files, the keys, the windows, the registry -- from `scripts/surface_areas.py`, the same table the surface pages use.
2. The family, the class, and a rule of `ahk-platforms.py` name the capabilities the name needs. `Gui.Show` needs the GUI; `MsgBox` needs the dialogs, not the GUI; `WinMove` needs the windows of the session; `PostMessage` needs the windows and the messaging.
3. The name takes the **weakest** status of its capabilities on each host. One capability the host does not carry is enough to make the name unsupported there.

A name that no rule places is not guessed: the generator fails with the name, so a name added to the surface is a name the grid knows.

## The capabilities

The twenty-three capabilities and what each host answers. The measurement column is the document behind the row: an `Unknown` is a row whose hosts the documents do not cover.

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | How it is done | The measurement |
|---|---|---|---|---|---|---|---|
| Keyboard | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `SendInput` and `WH_JOURNALPLAYBACK` (`SendPlay`) + `BlockInput` of user32 on Windows; XTEST and `XGetKeyboardControl` (lock LEDs) through Xlib; a uinput device of its own; CoreGraphics events (`CGEventPost`) with Accessibility plus Carbon TIS (`TISCopyCurrentKeyboardInputSource`) for layout on macOS | platforms.md#the-map; pending.md#2.2 |
| Pointer | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `SendInput` of user32; an absolute uinput device; XTEST + XFixes cursor shape on X11/FreeBSD; CoreGraphics events (`CGEventPost`) with Accessibility plus AppKit `NSCursor` (`currentSystemCursor`) for cursor shape on macOS | platforms.md#the-map; pending.md#2.2 |
| Screen and monitors | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `BitBlt` / `GetDIBits`; `XGetImage`, `XDisplayWidth`/`XDisplayWidthMM` (DPI), and RandR through Xlib; `grim`; `screencapture` and CoreGraphics | platforms.md#the-map; pending.md#2.2; freebsd-macos-audit.md#2 |
| The reading of a window | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `EnumWindows` and the criteria of user32; the Xlib toplevel list; `ext_foreign_toplevel_list_v1` with `zcosmic_toplevel_info_v1`; the listing of a Wayland carries the pid out of the listing of the compositor, and it carries no exe and no text; `CGWindowListCopyWindowInfo` for the listing and the pid, and the children of the Accessibility for the text and the controls | platforms.md#the-map; platforms.md#macos; pending.md#2.2 |
| The window of the script | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the windows of user32; the GTK3 helper (`ahk-gui.py`, auto-discovering `python3` / `python3.13`..`python3.9` on Linux and FreeBSD); the PyObjC AppKit helper on macOS (`ahk-gui-mac.py`, 64/64 ops carried, 0 refused) | platforms.md#the-map; platforms.md#macos; pending.md#2.2 |
| The change of a window of another program | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `EnumWindows` and user32 on Windows; Xlib + EWMH on X11/FreeBSD; Wayland compositor protocols; Accessibility (`AXPosition`, `AXSize`, `AXTitle`, `AXRaise`, `AXMinimized`, `AXHidden`, close/minimize/zoom buttons) on macOS (foreign window always-on-top/alpha/shape refuse where the OS compositor or Accessibility does not expose them) | platforms.md#the-map; platforms.md#macos; pending.md#2.2 |
| Clipboard | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the clipboard of user32; the selections of the X server (`XConvertSelection`); `wl-paste` / `wl-copy`; `pbpaste` / `pbcopy` | platforms.md#the-map; platforms.md#macos |
| Sound | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | WASAPI endpoint volume on Windows; `pactl` / `paplay` on Linux; native FreeBSD base `/usr/sbin/mixer` plus `paplay`/`pw-play`/`play`/`aplay`; CoreAudio multi-device volume (`vmvc`/`volm`) & mute (`mute`) with AppleScript fallback and `afplay` on macOS | platforms.md#the-map; platforms.md#macos |
| Dialogs | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `IFileDialog` / `MessageBoxW` on Windows; `zenity` / `notify-send` on Linux and FreeBSD; `osascript` (open/save files, folder open, folder save/name via `choose file name`, input box, notifications) and PyObjC `NSAlert` with custom/option icons on macOS | platforms.md#the-map; platforms.md#macos |
| Hotkeys and hotstrings | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `RegisterHotKey` + `WH_KEYBOARD_LL` hotstrings and `InputHook` on Windows; Linux `/dev/input/eventN` hotkeys, hotstrings, and per-key selective `InputHook` capture (`EVIOCGRAB` + `/dev/uinput` pass-through + shared watcher) on X11 and Wayland; X11 `XGrabKey` + XInput2 (`libXi.so.6` `XI_RawKey*`/`XI_RawButton*`) hotstrings, hook hotkeys, and `XGrabKeyboard` selective `InputHook` on FreeBSD and X11 without `evdev`; Carbon `RegisterEventHotKey` + CoreGraphics `CGEventTap` hotstrings and selective `InputHook` on macOS | platforms.md#the-map; platforms.md#macos; freebsd-macos-audit.md#5 |
| The processes | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the processes of kernel32; `sh -c` on the hosts of Unix | platforms.md#the-map; platforms.md#macos |
| Files and directories | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the filesystem of the host, plus `open` on macOS and `xdg-open` on Linux/FreeBSD desktops | platforms.md#the-map; platforms.md#macos |
| The drives | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `DeviceIoControl` on Windows; `df` + `lsblk`/`eject`/`udisksctl` on Linux; `getfsstat` + `diskutil` (`list`, `info`, `rename`, `eject`, `apfs lockVolume`/`unlockVolume`, `unmount`/`mount`) on macOS; `mount` + `sysctl`/`glabel`/`geom`/`tunefs`/`cdcontrol` + `CDIOCPREVENT`/`CDIOCALLOW` ioctls on FreeBSD | pending.md#2.2; platforms.md#the-map; desktop.rs `drive_eject` |
| The network | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `curl` on every host, including the Windows 10 1803 and later | platforms.md#the-map |
| Native calls (DllCall) | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `LoadLibraryW` / `GetProcAddress`; `dlopen` / `dlsym` on Linux (x86-64 & AArch64, with `SIGSEGV` guard), on macOS and on FreeBSD (x86-64), and the name of a library is resolved by its extension, its `lib` prefix and the frameworks of a Mac | platforms.md#the-map; platforms.md#freebsd; platforms.md#macos; freebsd-macos-audit.md#2 |
| The machine and the environment | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the environment (`USERNAME`, `COMPUTERNAME`) and the Unix calls (`getuid`, `gethostname`) | platforms.md#the-map; platforms.md#macos |
| Pictures | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `png` for a file, and the capture of the screen for the screen; `png` is there and the capture of the screen is not | platforms.md#the-map |
| Timers | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | modelled by the runtime, and not a timer of the system, on every host | platforms.md#the-map |
| The registry | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the hives of `advapi32`; `$XDG_CONFIG_HOME` store (plus optional Wine `user.reg`/`system.reg` bridge on Linux), and `~/Library/Application Support` on the Mac; the registry of the tree is a file store -- under `$XDG_CONFIG_HOME` on Linux and FreeBSD, and under `~/Library/Application Support` on the Mac -- and not the hives of Windows | platforms.md#the-map (its prose, after the table) |
| GUI and menus | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the windows and menus of user32; the GTK3 helper (`ahk-gui.py`, 63/63 ops, auto-discovering `python3` / `python3.13`..`python3.9` on Linux and FreeBSD); the PyObjC AppKit helper on macOS (`ahk-gui-mac.py`, 64/64 ops, 0 refused) | platforms.md#the-map; platforms.md#macos; freebsd-macos-audit.md#5 |
| The object model of the session | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | COM (`ComObject`) on Windows; native COM shims plus session D-Bus (`DBusObject` via `busctl` with `dbus-send`/`dbus-monitor` fallback) on Linux and FreeBSD; native COM shims plus `NSAppleScript` (with `ComObjQuery` sub-target scoping and `ComObjConnect`) on macOS | platforms.md#the-map; platforms.md#macos; reference/en/com/ComObject.md |
| Messaging and the events of a window | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `SendMessage` / `PostMessage` / `OnMessage` on Windows; X11 `ClientMessage` (`XSendEvent`) + event queue on X11/FreeBSD; script window & broadcast queue on Wayland; script window & broadcast queue plus native Win32 message translation (`WM_CLOSE`, `WM_QUIT`, `WM_ACTIVATE`, `WM_SYSCOMMAND`, `WM_CHAR` via Accessibility & `CGEventPostToPid`) on macOS | platforms.md#the-map |
| The memory of a process | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `ReadProcessMemory`; `/proc/self/mem`; `mach_vm_read_overwrite` and `mach_vm_write` on the task of the process; the memory of another process on a Mac needs the right of the debugger; the procfs of a FreeBSD is a mount that the host needs (`procfs /proc procfs rw 0 0` in `/etc/fstab`), and without it the read says why | platforms.md#the-map; freebsd-macos-audit.md#2.1 |

## The summary

How the 741 names of the dialect fall on each host. The `Full` row is the share of the surface that does its work with no limit on that machine.

| The status | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD |
|---|---|---|---|---|---|
| 🟢 Full | 741 | 741 | 741 | 741 | 741 |
| 🟡 Partial | 0 | 0 | 0 | 0 | 0 |
| 🟠 Planned | 0 | 0 | 0 | 0 | 0 |
| 🔴 Unsupported | 0 | 0 | 0 | 0 | 0 |
| ⚪ Unknown | 0 | 0 | 0 | 0 | 0 |
| **The names** | 741 | 741 | 741 | 741 | 741 |

## The families

The same names, by family. `all` means every name of the family is `Full` on that host; a number is the names that are `Full` out of the family.

| The family | Names | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD |
|---|---|---|---|---|---|---|
| The parser and the run of a script | 37 | all | all | all | all | all |
| The core of the language | 87 | all | all | all | all | all |
| The objects of the language | 56 | all | all | all | all | all |
| The dates and the times | 23 | all | all | all | all | all |
| The files and the drives | 93 | all | all | all | all | all |
| The keys, the pointer and the hotkeys | 91 | all | all | all | all | all |
| The windows, the GUI and the menus | 260 | all | all | all | all | all |
| The screen and the pixels | 7 | all | all | all | all | all |
| The native calls and the memory | 13 | all | all | all | all | all |
| The registry | 11 | all | all | all | all | all |
| The object model of the session | 17 | all | all | all | all | all |
| The machine and the environment | 35 | all | all | all | all | all |
| The clipboard | 3 | all | all | all | all | all |
| The sound | 8 | all | all | all | all | all |

## The shapes of the difference

The names that are not `Full` on every host, grouped by the shape of their difference: the same status on the same hosts, for the same reason, is one row. The table of the family of a name, below, carries the name itself.

| The hosts that differ | Names | The names | The reason |
|---|---|---|---|

## The grid, name by name

Every name of the surface, in the family it belongs to, with the capability it needs and the status it inherits on each host.

### The parser and the run of a script

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `AllowMainWindow` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `CoordMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Critical` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `EndChar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `EnvGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `EnvSet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Exit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ExitApp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Index` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `InitialWorkingDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Is64bitOS` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `IsAdmin` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `IsCompiled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsCritical` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsPaused` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsSuspended` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `LineFile` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `LineNumber` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Module` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `OnError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `OnExit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `OnMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Messaging and the events of a window, GUI and menus |  |
| `Pause` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Persistent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Reload` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ScriptDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ScriptFullPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ScriptName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetTimer` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Timers |  |
| `SetWorkingDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sleep` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Space` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Suspend` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Tab` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ThisFunc` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Thread` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `WorkingDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The core of the language

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `ACos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ASin` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ATan` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ATan2` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Abs` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Any` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Ceil` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Chr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Class` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Cos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Error` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Exp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Extra` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Float` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Floor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Format` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `GetMethod` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `HasBase` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `HasMethod` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `HasProp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `InStr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IndexError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Integer` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsAlnum` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsAlpha` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsDigit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsFloat` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsInteger` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsLower` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsNumber` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsObject` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsSetRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsSpace` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsUpper` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsXDigit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `LTrim` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Line` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Ln` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Log` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Max` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MemberError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MemoryError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Message` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MethodError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Mod` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Number` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `OSError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Ord` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Primitive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `PropertyError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Prototype` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RTrim` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Random` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RegExMatch` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RegExReplace` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Round` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sin` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sort` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sqrt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Stack` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrCompare` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrLen` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrLower` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrPut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrReplace` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrSplit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrTitle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrUpper` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `String` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SubStr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Tan` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `TargetError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Throw` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `TimeoutError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Trim` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Type` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `TypeError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `UnsetError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `UnsetItemError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ValueError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `VerCompare` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `What` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ZeroDivisionError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `__Init` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The objects of the language

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `Array` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Base` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Bind` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `BoundFunc` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Call` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Capacity` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `CaseSense` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Clear` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Clone` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Closure` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Count` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DefineProp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DeleteProp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Enumerator` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Float32` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Float64` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Func` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Get` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetOwnPropDesc` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Has` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `HasOwnProp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `InsertAt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Int16` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Int32` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Int64` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Int8` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IntPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsBuiltIn` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsByRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsOptional` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsVariadic` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Map` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MaxParams` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MinParams` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjAddRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjGetBase` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjGetCapacity` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjHasOwnProp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjOwnPropCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjOwnProps` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjSetBase` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjSetCapacity` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Object` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `OwnProps` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Pop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `PropRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Props` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Push` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RegExMatchInfo` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RemoveAt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Set` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Struct` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `UInt16` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `UInt32` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `UInt8` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `VarRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The dates and the times

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `DD` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DDD` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DDDD` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DateAdd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DateDiff` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `FormatTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Hour` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MDay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MM` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MMM` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MMMM` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `MSec` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Min` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Mon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Now` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `NowUTC` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sec` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `TickCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `WDay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `YDay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `YWeek` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `YYYY` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Year` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The files and the drives

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `AtEOF` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Close` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `DirCopy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `DirCreate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `DirDelete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `DirExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `DirMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `DirSelect` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Download` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `DriveEject` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetCapacity` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetFilesystem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetLabel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetList` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetSerial` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetSpaceFree` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetStatus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetStatusCD` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetType` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveLock` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveRetract` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveSetLabel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveUnlock` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `Encoding` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `File` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileAppend` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileCopy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileCreateShortcut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileDelete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileEncoding` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetAttrib` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetShortcut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetSize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetVersion` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileInstall` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `FileMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileOpen` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRead` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRecycle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRecycleEmpty` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileSelect` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Dialogs |  |
| `FileSetAttrib` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileSetTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Handle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories, GUI and menus |  |
| `IniDelete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `IniRead` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `IniWrite` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Length` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopField` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileAttrib` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileExt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileFullPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFilePath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileShortName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileShortPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileSize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileSizeKB` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileSizeMB` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileTimeAccessed` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileTimeCreated` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopFileTimeModified` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `LoopReadLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Pos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `RawRead` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `RawWrite` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Read` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadChar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadDouble` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadFloat` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadInt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadInt64` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadShort` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadUChar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadUInt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `ReadUShort` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Seek` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `SplitPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Write` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteChar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteDouble` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteFloat` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteInt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteInt64` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteShort` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteUChar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteUInt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `WriteUShort` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |

### The keys, the pointer and the hotkeys

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `A_HotIf` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_KeybdHookInstalled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_MouseHookInstalled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `BackspaceIsUndo` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `BlockInput` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `CallbackCreate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Native calls (DllCall) |  |
| `CallbackFree` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Native calls (DllCall) |  |
| `CaseSensitive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Click` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `ClipWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `CoordModeMouse` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `CoordModePixel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `Cursor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `DefaultMouseSpeed` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `EndKey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `EndMods` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `EndReason` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `EventInfo` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `FindAnywhere` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `GetKeyName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `GetKeySC` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `GetKeyState` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `GetKeyVK` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `HotIf` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `HotIfWinActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `HotIfWinExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `HotIfWinNotActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `HotIfWinNotExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Hotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `HotkeyInterval` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `HotkeyModifierTimeout` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Hotstring` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `InProgress` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Input` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `InputHook` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `InstallKeybdHook` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `InstallMouseHook` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `IsLabel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyDelayPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyDuration` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyDurationPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyHistory` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyOpt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `ListHotkeys` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Match` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `MaxHotkeysPerInterval` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `MenuMaskKey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `MinSendLevel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `MouseClick` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `MouseClickDrag` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `MouseDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `MouseDelayPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `MouseGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `MouseMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `NotifyNonText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `OnChar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `OnEnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `OnKeyDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `OnKeyUp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `PriorHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `PriorKey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Send` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SendEvent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SendInput` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SendLevel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SendMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SendPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SendText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SetCapsLockState` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SetDefaultMouseSpeed` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SetKeyDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SetMouseDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SetNumLockState` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SetScrollLockState` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SetStoreCapsLockMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Start` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Stop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `StoreCapsLockMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `ThisHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `TimeIdle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `TimeIdleKeyboard` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `TimeIdleMouse` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `TimeIdlePhysical` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `TimeSincePriorHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `TimeSinceThisHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Timeout` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `VisibleNonText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `VisibleText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Wait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |

### The windows, the GUI and the menus

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `Add` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddActiveX` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddButton` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddCheckBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddComboBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddCustom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddDDL` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddDateTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddDropDownList` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddEdit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddGroupBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddLink` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddListBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddListView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddMonthCal` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddPic` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddPicture` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddProgress` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddRadio` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddSlider` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddStandard` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddStatusBar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddTab` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddTab2` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddTab3` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddTreeView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `AddUpDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `BackColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `CaretGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `Check` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Choose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ClassNN` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ClickCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ControlAddItem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlChooseIndex` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlChooseString` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlClick` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ControlDeleteItem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlFindItem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlFocus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlGetChecked` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetChoice` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetClassNN` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetEnabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetExStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetFocus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetIndex` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetItems` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetVisible` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlHide` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlHideDropDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlSend` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlSendText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlSetChecked` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlSetEnabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlSetExStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlSetStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlSetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlShow` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `ControlShowDropDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `CoordModeCaret` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `CoordModeMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `CoordModeToolTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Default` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Delete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `DeleteCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Destroy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `DetectHiddenText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DetectHiddenWindows` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Disable` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Edit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `EditGetCurrentCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditGetCurrentLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditGetLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditGetLineCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditGetSelectedText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditPaste` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `Enable` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Enabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Flash` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Focus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Focused` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `FocusedCtrl` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `FontHandle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetChild` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetClientPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetNext` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetParent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetPrev` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetSelection` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GroupActivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program |  |
| `GroupAdd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program |  |
| `GroupClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program |  |
| `GroupDeactivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program |  |
| `Gui` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.ActiveX` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Button` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.CheckBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.ComboBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Control` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Custom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.DDL` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.DateTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Edit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.GroupBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Hotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Link` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.List` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.ListBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.ListView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.MonthCal` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Pic` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Progress` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Radio` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Slider` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.StatusBar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Tab` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.Text` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.TreeView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Gui.UpDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GuiCtrlFromHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `GuiFromHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Hide` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Hwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `IL_Add` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program |  |
| `IL_Create` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program |  |
| `IL_Destroy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program |  |
| `IconFile` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IconHidden` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IconNumber` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IconTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `InputBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Dialogs |  |
| `Insert` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `InsertCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ListLines` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ListVars` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ListViewGetContent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `MarginX` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `MarginY` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Maximize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Menu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `MenuBar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `MenuFromHandle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `MenuSelect` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Minimize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Modify` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ModifyCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `MonitorGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `MonitorGetCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `MonitorGetName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `MonitorGetPrimary` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `MonitorGetWorkArea` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `Move` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `MsgBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Dialogs |  |
| `Name` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `OnCommand` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `OnEvent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `OnNotify` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Opt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `PostMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program, Messaging and the events of a window |  |
| `Redraw` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Rename` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Restore` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ScriptHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SendMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program, Messaging and the events of a window |  |
| `SetColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `SetControlDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetCue` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `SetFont` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `SetFormat` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `SetIcon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `SetImageList` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `SetParts` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `SetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `SetTitleMatchMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetWinDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Show` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `StatusBarGetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `StatusBarWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `Submit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Text` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Title` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `TitleMatchMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `TitleMatchModeSpeed` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ToggleCheck` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ToggleEnable` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `ToolTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `TrayMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `TraySetIcon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `TrayTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Uncheck` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `UseTab` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Value` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `Visible` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `WinActivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinActivateBottom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `WinDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `WinExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetAlwaysOnTop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetClass` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetClientPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetControls` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetControlsHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetEnabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinGetExStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetID` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetIDLast` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetList` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetMinMax` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetPID` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetProcessName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetProcessPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetTitle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetTransColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetTransparent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinHide` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinKill` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The change of a window of another program |  |
| `WinMaximize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinMinimize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinMinimizeAll` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinMinimizeAllUndo` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinMoveBottom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinMoveTop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinRedraw` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinRestore` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinSetAlwaysOnTop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinSetEnabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinSetExStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinSetRegion` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinSetStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinSetTitle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinSetTransColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinSetTransparent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinShow` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The window of the script, The change of a window of another program |  |
| `WinWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitNotActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `__Enum` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `__Item` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus |  |
| `__New` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | GUI and menus, Keyboard |  |

### The screen and the pixels

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `ImageSearch` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `LoadPicture` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `PixelGetColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `PixelSearch` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `ScreenDPI` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `ScreenHeight` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `ScreenWidth` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |

### The native calls and the memory

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `Buffer` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DllCall` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Native calls (DllCall) |  |
| `LastError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `NumGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `NumPut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjCreateWithDataPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjGetDataPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjGetDataSize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjSetDataPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Ptr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `PtrSize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Size` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `VarSetStrCapacity` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The registry

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `LoopRegKey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `LoopRegName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `LoopRegTimeModified` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `LoopRegType` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegCreateKey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegDelete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegDeleteKey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegRead` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegWrite` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `SetRegView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |

### The object model of the session

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `ComCall` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObjActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObjConnect` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObjFlags` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObjFromPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObjGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObjQuery` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObjType` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObjValue` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComObject` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ComValue` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The object model of the session |  |
| `ObjBindMethod` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjFromPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjFromPtrAddRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjPtrAddRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjRelease` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The machine and the environment

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `AhkPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `AhkVersion` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `AppData` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `AppDataCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `ComSpec` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `ComputerName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Desktop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `DesktopCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Language` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `MyDocuments` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `OSVersion` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `OutputDebug` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `ProcessClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProcessExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProcessGetName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProcessGetParent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProcessGetPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProcessSetPriority` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProcessWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProcessWaitClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProgramFiles` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Programs` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `ProgramsCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Run` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `RunAs` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RunWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `Shutdown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StartMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `StartMenuCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Startup` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `StartupCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `SysGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `SysGetIPAddresses` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The network |  |
| `Temp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `UserName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |

### The clipboard

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `Clipboard` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `ClipboardAll` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `OnClipboardChange` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |

### The sound

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `SoundBeep` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundGetInterface` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundGetMute` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundGetName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundGetVolume` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundSetMute` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundSetVolume` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |

## Regenerating

```sh
python scripts/gen-capability-matrix.py            # v2, and the v1
python scripts/gen-capability-matrix.py --check    # the drift gate
```

The page is a reading of `crates/ahk/reference/ahk-platforms.py`. A capability that the tree gains, loses or moves on a host is one cell of that file; a name that needs a different capability is one rule of it. The generator writes both pages from the one file, so the v1 and the v2 cannot disagree about a host.

