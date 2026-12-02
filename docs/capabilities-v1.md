# The capability grid of the AutoHotkey v1.1.37.02

> **Generated.** The generator is `scripts/gen-capability-matrix.py`, and the facts it reads are `crates/ahk/reference/ahk_platforms.py` and the surface table of the dialect. Do not edit this page: edit the facts, or the rule, and run the generator.

The grid places **472 names** of the surface -- the 474 entries of the table of the AutoHotkey v1.1.37.02, with the names that the table carries twice written once -- against **five hosts**. Every name of the tree answers `value` in the surface of the dialect on every host -- the state of the dialect is not the question of this page. The question here is the one a script asks at the run: when this name does its work, does the machine it runs on have the capability the work needs?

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
  - [The names without a family](#the-names-without-a-family)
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
| Keyboard | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `SendInput` of user32; XTEST through Xlib; a uinput device of its own; CoreGraphics events (`CGEventPost`) with the Accessibility permission | platforms.md#the-map; pending.md#2.2 |
| Pointer | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `SendInput` of user32; an absolute uinput device; XTEST, which honours the focus; CoreGraphics events with the Accessibility permission | platforms.md#the-map; pending.md#2.2 |
| Screen and monitors | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `BitBlt` / `GetDIBits`; `XGetImage` through Xlib; `grim`; `screencapture` and CoreGraphics; the RandR extension of the X11 for the monitors | platforms.md#the-map; pending.md#2.2; freebsd-macos-audit.md#2.4 |
| The reading of a window | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `EnumWindows` and the criteria of user32; the Xlib toplevel list; `ext_foreign_toplevel_list_v1` with `zcosmic_toplevel_info_v1`; the listing of a Wayland carries the pid out of the listing of the compositor, and it carries no exe and no text; `CGWindowListCopyWindowInfo` for the listing and the pid, and the children of the Accessibility for the text and the controls | platforms.md#the-map; platforms.md#macos; pending.md#2.2 |
| The window of the script | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | the windows of user32; the GTK helper of the window; the helper of a Mac, which is a program of PyObjC | platforms.md#the-map; platforms.md#macos; pending.md#2.2 |
| The change of a window of another program | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | `EnumWindows` and the criteria of user32; the Xlib toplevel list and the EWMH; `AXUIElementSetAttributeValue` and `AXUIElementPerformAction` of the Accessibility; a compositor that publishes no protocol for the window of another program answers the reason instead of the change | platforms.md#the-map; platforms.md#macos; pending.md#2.2 |
| Clipboard | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the clipboard of user32; `xclip` or `xsel`; `wl-paste` / `wl-copy`; `pbpaste` / `pbcopy` | platforms.md#the-map; platforms.md#macos |
| Sound | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the endpoint volume of WASAPI; `pactl` / `paplay`; CoreAudio for the devices and the volume, AppleScript for the mixer, `afplay` for the play; there is no `pactl` on a FreeBSD, and the mixer of the box is that program | platforms.md#the-map; platforms.md#macos |
| Dialogs | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | the `IFileDialog` of the shell; `zenity`; `osascript`; there is no `zenity` on a FreeBSD, and the box has no other dialog | platforms.md#the-map; platforms.md#macos |
| Hotkeys and hotstrings | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `RegisterHotKey` + `WH_KEYBOARD_LL` hotstrings and `InputHook` on Windows; the keys of the X server (`XGrabKey` on the root window) on FreeBSD; live `/dev/input/eventN` hotkeys, hotstrings and `InputHook` on Linux; Carbon `RegisterEventHotKey` + CoreGraphics `CGEventTap` hotstrings and `InputHook` on macOS | platforms.md#the-map; platforms.md#macos; freebsd-macos-audit.md#5 |
| The processes | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the processes of kernel32; `sh -c` on the hosts of Unix | platforms.md#the-map; platforms.md#macos |
| Files and directories | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the filesystem of the host | platforms.md#the-map; platforms.md#macos |
| The drives | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `DeviceIoControl` of the drive of Windows; the `eject` of the session; `osascript` for the Mac | pending.md#2.2 (the drive methods of the Windows); desktop.rs `drive_eject`; macos/tools.rs |
| The network | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `curl` on every host, including the Windows 10 1803 and later | platforms.md#the-map |
| Native calls (DllCall) | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `LoadLibraryW` / `GetProcAddress`; `dlopen` / `dlsym` on Linux (x86-64 & AArch64, with `SIGSEGV` guard), on macOS and on FreeBSD (x86-64), and the name of a library is resolved by its extension, its `lib` prefix and the frameworks of a Mac | platforms.md#the-map; platforms.md#freebsd; platforms.md#macos; freebsd-macos-audit.md#2.1 |
| The machine and the environment | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the environment (`USERNAME`, `COMPUTERNAME`) and the Unix calls (`getuid`, `gethostname`) | platforms.md#the-map; platforms.md#macos |
| Pictures | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `png` for a file, and the capture of the screen for the screen; `png` is there and the capture of the screen is not | platforms.md#the-map |
| Timers | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | modelled by the runtime, and not a timer of the system, on every host | platforms.md#the-map |
| The registry | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the hives of `advapi32`; `$XDG_CONFIG_HOME` store (plus optional Wine `user.reg`/`system.reg` bridge on Linux), and `~/Library/Application Support` on the Mac; the registry of the tree is a file store -- under `$XDG_CONFIG_HOME` on Linux and FreeBSD, and under `~/Library/Application Support` on the Mac -- and not the hives of Windows | platforms.md#the-map (its prose, after the table) |
| GUI and menus | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | the windows and menus of user32; the GTK helper of the window, which needs `python3` and the PyGObject of the box; the helper of a Mac, which needs `python3` and the PyObjC of the box | platforms.md#the-map; platforms.md#macos; freebsd-macos-audit.md#2 |
| The object model of the session | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | COM (`ComObject`); on Linux and FreeBSD: native shims (`Scripting.Dictionary`, `WScript.Shell`, `FileSystemObject`, `WinHttp`/`MSXML2`, `ADODB.Stream`) plus D-Bus (`DBusObject` via `busctl`); on a Mac: the AppleScript of the application (`NSAppleScript`); the object is D-Bus (`DBusObject`), not COM: the COM dispatch by index and the event sink refuse | platforms.md#the-map; platforms.md#macos; reference/en/com/ComObject.md |
| Messaging and the events of a window | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | `SendMessage` / `PostMessage` / `OnMessage`; X11 `ClientMessage` (`XSendEvent`) with the event queue; the events of the helper; the X11 client message, and only when Xlib is there; a Mac has no queue of messages in a window, and the closest that it has is the Apple event of an application | platforms.md#the-map |
| The memory of a process | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | `ReadProcessMemory`; `/proc/self/mem`; `mach_vm_read_overwrite` and `mach_vm_write` on the task of the process; the memory of another process on a Mac needs the right of the debugger; the procfs of a FreeBSD is an optional mount, and without it the read says why | platforms.md#the-map; freebsd-macos-audit.md#3.1 |

## The summary

How the 472 names of the dialect fall on each host. The `Full` row is the share of the surface that does its work with no limit on that machine.

| The status | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD |
|---|---|---|---|---|---|
| 🟢 Full | 467 | 467 | 467 | 393 | 463 |
| 🟡 Partial | 4 | 4 | 4 | 77 | 7 |
| 🟠 Planned | 0 | 0 | 0 | 0 | 0 |
| 🔴 Unsupported | 1 | 1 | 1 | 1 | 1 |
| ⚪ Unknown | 0 | 0 | 0 | 1 | 1 |
| **The names** | 472 | 472 | 472 | 472 | 472 |

## The families

The same names, by family. `all` means every name of the family is `Full` on that host; a number is the names that are `Full` out of the family.

| The family | Names | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD |
|---|---|---|---|---|---|---|
| The parser and the run of a script | 90 | all | all | all | 88 of 90 | 89 of 90 |
| The core of the language | 60 | all | all | all | 59 of 60 | 59 of 60 |
| The objects of the language | 3 | all | all | all | all | all |
| The dates and the times | 13 | all | all | all | all | all |
| The files and the drives | 37 | all | all | all | 35 of 37 | 35 of 37 |
| The keys, the pointer and the hotkeys | 60 | 58 of 60 | 58 of 60 | 58 of 60 | 58 of 60 | 58 of 60 |
| The windows, the GUI and the menus | 89 | all | all | all | 42 of 89 | all |
| The screen and the pixels | 7 | all | all | all | all | all |
| The native calls and the memory | 3 | all | all | all | all | all |
| The registry | 6 | all | all | all | all | all |
| The object model of the session | 13 | all | all | all | 2 of 13 | all |
| The machine and the environment | 47 | 44 of 47 | 44 of 47 | 44 of 47 | 44 of 47 | 44 of 47 |
| The clipboard | 4 | all | all | all | all | all |
| The sound | 6 | all | all | all | all | all |
| The names without a family | 34 | all | all | all | 23 of 34 | all |

## The shapes of the difference

The names that are not `Full` on every host, grouped by the shape of their difference: the same status on the same hosts, for the same reason, is one row. The table of the family of a name, below, carries the name itself.

| The hosts that differ | Names | The names | The reason |
|---|---|---|---|
| macOS: partial | 43 | `Control`, `ControlClick`, `ControlFocus`, `ControlMove`, `ControlSend`, `ControlSendRaw`, `ControlSetText`, `Edit`, `GroupActivate`, `GroupAdd`, `GroupClose`, `GroupDeactivate`, and 31 more | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| macOS: partial | 13 | `Gui`, `GuiControl`, `GuiControlGet`, `ListLines`, `ListVars`, `Menu`, `MenuGetHandle`, `MenuGetName`, `Progress`, `SplashTextOff`, `SplashTextOn`, `ToolTip`, and 1 more | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| macOS: partial | 11 | `ComObjActive`, `ComObjArray`, `ComObjConnect`, `ComObjCreate`, `ComObjError`, `ComObjFlags`, `ComObjGet`, `ComObjQuery`, `ComObjType`, `ComObjValue`, `ComObject` | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| macOS: partial | 2 | `InputBox`, `MsgBox` | macOS: `osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses, and the icon of the options of the box is not carried |
| macOS: unknown, FreeBSD: unknown | 1 | `A_LastError` | macOS: `A_LastError` is the number of GetLastError, which is a thing of Windows; FreeBSD: `A_LastError` is the number of GetLastError, which is a thing of Windows |
| Windows: partial, Linux (X11): partial, Linux (Wayland): partial, macOS: partial, FreeBSD: partial | 1 | `BlockInput` | on every host: the OFF state answers, and the ON state refuses: the input of the whole machine is a privilege the compositor does not give a client |
| macOS: partial, FreeBSD: partial | 1 | `FileCreateShortcut` | macOS: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not carried; FreeBSD: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not carried |
| macOS: partial, FreeBSD: partial | 1 | `FileGetShortcut` | macOS: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not read; FreeBSD: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not read |
| macOS: partial | 1 | `OnMessage` | macOS: the events of the window of the script are the file of the helper, and they are carried; a message to a window of another program refuses, because a Mac has no queue of messages in a window |
| Windows: partial, Linux (X11): partial, Linux (Wayland): partial, macOS: partial, FreeBSD: partial | 1 | `RunAs` | on every host: the tree carries the name and answers the empty text: it runs nothing as another user |
| Windows: unsupported, Linux (X11): unsupported, Linux (Wayland): unsupported, macOS: unsupported, FreeBSD: unsupported | 1 | `SendPlay` | on every host: the play method posts the messages to the active window, and the tree has no window to post them to |
| Windows: partial, Linux (X11): partial, Linux (Wayland): partial, macOS: partial, FreeBSD: partial | 1 | `Shutdown` | on every host: the tree carries the name and answers the empty text: it shuts nothing down |
| macOS: partial, FreeBSD: partial | 1 | `StrGet` | macOS: an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere; FreeBSD: an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere |
| Windows: partial, Linux (X11): partial, Linux (Wayland): partial, macOS: partial, FreeBSD: partial | 1 | `SysGet` | on every host: the metrics of the screen are carried, and the metrics of the window manager refuse |

## The grid, name by name

Every name of the surface, in the family it belongs to, with the capability it needs and the status it inherits on each host.

The last family is the one of the surface pages: the names that the area table does not place. They are not without a capability -- the grid knows the one they need -- and they are without a family of the page.

### The parser and the run of a script

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `#CommentFlag` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#ErrorStdOut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#EscapeChar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#HotkeyInterval` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#HotkeyModifierTimeout` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#Hotstring` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#If` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#IfTimeout` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#IfWinActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#Include` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#InputLevel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#InstallKeybdHook` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#InstallMouseHook` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#KeyHistory` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#MaxHotkeysPerInterval` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#MaxMem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#MaxThreads` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#MaxThreadsBuffer` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#MaxThreadsPerHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#MenuMaskKey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#NoEnv` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#NoTrayIcon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#Persistent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#Requires` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#SingleInstance` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#UseHook` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#Warn` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `#WinActivateForce` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_AhkPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_AhkVersion` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_AutoTrim` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_BatchLines` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_DefaultGui` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_DefaultListView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_DefaultTreeView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_EndChar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ExitReason` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Index` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_InitialWorkingDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Is64bitOS` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IsAdmin` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IsCompiled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IsCritical` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IsPaused` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IsSuspended` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IsUnicode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_LastError` | 🟢 Full | 🟢 Full | 🟢 Full | ⚪ Unknown | ⚪ Unknown | the language | macOS: `A_LastError` is the number of GetLastError, which is a thing of Windows; FreeBSD: `A_LastError` is the number of GetLastError, which is a thing of Windows |
| `A_LineFile` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_LineNumber` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ListLines` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_NumBatchLines` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_OSType` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_OSVersion` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_PtrSize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ScriptDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ScriptFullPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ScriptHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ScriptName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Space` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Tab` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ThisFunc` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ThisLabel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ThisMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ThisMenuItem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ThisMenuItemPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_WorkingDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `CoordMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Critical` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Else` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `EnvGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `EnvSet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ErrorLevel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Exit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ExitApp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfInString` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfMsgBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfNotInString` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsFunc` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsSet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `OnError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `OnExit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `OnMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | Messaging and the events of a window | macOS: the events of the window of the script are the file of the helper, and they are carried; a message to a window of another program refuses, because a Mac has no queue of messages in a window |
| `Pause` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Reload` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetBatchLines` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetTimer` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Timers |  |
| `SetWorkingDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sleep` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Suspend` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Thread` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The core of the language

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `ACos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ASin` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ATan` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_FormatFloat` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_FormatInteger` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_StringCaseSense` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Abs` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Asc` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `AutoTrim` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Ceil` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Chr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ComObj` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ComObjMissing` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ComObjParameter` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Cos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Exp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Floor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Format` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `InStr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsByRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IsObject` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `LTrim` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Ln` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Log` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Max` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Mod` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjRawGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjRawSet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Ord` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RTrim` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Random` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RegExMatch` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `RegExReplace` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Round` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetFormat` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sin` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sort` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Sqrt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟡 Partial | the language | macOS: an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere; FreeBSD: an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere |
| `StrLen` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrPut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrReplace` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StrSplit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringCaseSense` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringLeft` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringLen` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringLower` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringMid` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringReplace` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringRight` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringSplit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringTrimLeft` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringTrimRight` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `StringUpper` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SubStr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Tan` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Transform` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Trim` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `VarSetCapacity` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `VerCompare` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The objects of the language

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `Func` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjAddRef` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Object` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The dates and the times

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `A_Hour` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_MSec` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Min` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Mon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Now` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_NowUTC` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Sec` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_WDay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_YDay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_YYYY` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Year` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `FormatTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Min` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The files and the drives

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `A_DD` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `A_DDD` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `A_DDDD` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `A_LoopField` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `A_LoopFileName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `A_LoopReadLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileAppend` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileCopy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileCopyDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileCreateDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileCreateShortcut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟡 Partial | Files and directories | macOS: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not carried; FreeBSD: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not carried |
| `FileDelete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileEncoding` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetAttrib` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetShortcut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟡 Partial | Files and directories | macOS: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not read; FreeBSD: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not read |
| `FileGetSize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileGetVersion` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileInstall` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `FileMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileMoveDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileOpen` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRead` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileReadLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRecycle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRecycleEmpty` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRemoveDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileSelectFile` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileSelectFolder` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileSetAttrib` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileSetTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `IniDelete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `IniRead` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `IniWrite` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `SplitPath` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `StringGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |

### The keys, the pointer and the hotkeys

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `A_CaretX` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_CaretY` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_CoordModeCaret` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_CoordModeMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_CoordModeMouse` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_CoordModePixel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_CoordModeToolTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Cursor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_KeyDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_KeyDelayPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_KeyDuration` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_KeyDurationPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_MouseDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_MouseDelayPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_PriorHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_PriorKey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_SendLevel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_SendMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_StoreCapsLockMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_ThisHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_TimeIdle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_TimeIdleKeyboard` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_TimeIdleMouse` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_TimeIdlePhysical` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_TimeSincePriorHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_TimeSinceThisHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `BlockInput` | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | Keyboard | on every host: the OFF state answers, and the ON state refuses: the input of the whole machine is a privilege the compositor does not give a client |
| `Click` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `ClipWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `ControlGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `GetKeyName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `GetKeySC` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `GetKeyState` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `GetKeyVK` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `Hotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Hotstring` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `Input` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `InputHook` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `IsLabel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyHistory` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `KeyWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `ListHotkeys` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `MouseClick` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `MouseClickDrag` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `MouseGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `MouseMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Pointer |  |
| `Send` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SendEvent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SendInput` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SendLevel` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SendMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SendPlay` | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | Keyboard | on every host: the play method posts the messages to the active window, and the tree has no window to post them to |
| `SendRaw` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SetCapsLockState` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SetDefaultMouseSpeed` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SetKeyDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SetMouseDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Keyboard |  |
| `SetNumLockState` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SetScrollLockState` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |
| `SetStoreCapsLockMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Hotkeys and hotstrings |  |

### The windows, the GUI and the menus

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `A_ControlDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_DetectHiddenText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_DetectHiddenWindows` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_Gui` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_GuiControl` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_GuiControlEvent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_GuiEvent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_GuiHeight` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_GuiWidth` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_GuiX` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_GuiY` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IconFile` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IconHidden` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IconNumber` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_IconTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_TitleMatchMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_TitleMatchModeSpeed` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_WinDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `A_WinDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Control` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `ControlClick` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `ControlFocus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `ControlGetFocus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlGetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `ControlMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `ControlSend` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `ControlSendRaw` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `ControlSetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `DetectHiddenText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DetectHiddenWindows` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Edit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `GroupActivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `GroupAdd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `GroupClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `GroupDeactivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `Gui` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GuiControl` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GuiControlGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `IL_Add` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `IL_Create` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `IL_Destroy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `InputBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | Dialogs | macOS: `osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses, and the icon of the options of the box is not carried |
| `ListLines` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ListVars` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Menu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MenuGetHandle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MenuGetName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MsgBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | Dialogs | macOS: `osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses, and the icon of the options of the box is not carried |
| `PostMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program, Messaging and the events of a window | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `Progress` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `RegisterCallback` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Native calls (DllCall) |  |
| `SendMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program, Messaging and the events of a window | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `SetControlDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetTitleMatchMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetWinDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SplashTextOn` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `StatusBarGetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `StatusBarWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `ToolTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `TrayTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `WinActivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinActivateBottom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetActiveStats` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetActiveTitle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetClass` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetTitle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinHide` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinKill` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinMaximize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinMenuSelectItem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinMinimize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinMinimizeAll` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinMinimizeAllUndo` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinRestore` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinSet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinSetTitle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinShow` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitNotActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |

### The screen and the pixels

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `A_ScreenDPI` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `A_ScreenHeight` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `A_ScreenWidth` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `ImageSearch` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `LoadPicture` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `PixelGetColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `PixelSearch` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |

### The native calls and the memory

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `DllCall` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Native calls (DllCall) |  |
| `NumGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `NumPut` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The registry

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `A_LoopRegName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `A_RegView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegDelete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegRead` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `RegWrite` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |
| `SetRegView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The registry |  |

### The object model of the session

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `ComObjActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjArray` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjConnect` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjCreate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjError` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjFlags` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjQuery` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjType` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjValue` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObject` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ObjBindMethod` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ObjRelease` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |

### The machine and the environment

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `A_AppData` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_AppDataCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_Args` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_ComSpec` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_ComputerName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_DefaultMouseSpeed` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_Desktop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_DesktopCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_EventInfo` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_FileEncoding` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_IPAddress1` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_Language` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_MDay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_MM` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_MMM` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_MMMM` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_MyDocuments` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_ProgramFiles` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_Programs` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_ProgramsCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_StartMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_StartMenuCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_Startup` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_StartupCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_Temp` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_TickCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_UserName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `A_YWeek` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `ComSpec` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Drive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `DriveGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `DriveSpaceFree` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `EnvAdd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `EnvDiv` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `EnvMult` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `EnvSub` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `EnvUpdate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `OutputDebug` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Process` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `ProgramFiles` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Run` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `RunAs` | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | the language | on every host: the tree carries the name and answers the empty text: it runs nothing as another user |
| `RunWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `SetEnv` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Shutdown` | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | the language | on every host: the tree carries the name and answers the empty text: it shuts nothing down |
| `SysGet` | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | Screen and monitors | on every host: the metrics of the screen are carried, and the metrics of the window manager refuse |
| `URLDownloadToFile` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |

### The clipboard

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `#ClipboardTimeout` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `A_Clipboard` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `Clipboard` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |
| `OnClipboardChange` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Clipboard |  |

### The sound

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `SoundBeep` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundGetWaveVolume` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundPlay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundSet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |
| `SoundSetWaveVolume` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Sound |  |

### The names without a family

| The capability | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD | The capability it needs | The notes |
|---|---|---|---|---|---|---|---|
| `Exception` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfEqual` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `IfGreater` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfGreaterOrEqual` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfLess` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfLessOrEqual` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfNotEqual` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IfNotExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `IfWinActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `IfWinExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `IfWinNotActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `IfWinNotExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `LV_Add` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `LV_Delete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `LV_GetCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `LV_GetNext` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `LV_GetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `LV_Modify` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `LV_ModifyCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `LV_SetImageList` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `SB_SetParts` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `SB_SetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `SplashTextOff` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `TV_Add` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `TV_Delete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `TV_Get` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `TV_GetChild` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `TV_GetCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `TV_GetNext` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `TV_GetParent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `TV_GetSelection` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `TV_GetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `TV_Modify` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |

## Regenerating

```sh
python scripts/gen-capability-matrix.py            # v2, and the v1
python scripts/gen-capability-matrix.py --check    # the drift gate
```

The page is a reading of `crates/ahk/reference/ahk-platforms.py`. A capability that the tree gains, loses or moves on a host is one cell of that file; a name that needs a different capability is one rule of it. The generator writes both pages from the one file, so the v1 and the v2 cannot disagree about a host.

