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

How the 741 names of the dialect fall on each host. The `Full` row is the share of the surface that does its work with no limit on that machine.

| The status | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD |
|---|---|---|---|---|---|
| 🟢 Full | 736 | 734 | 734 | 518 | 724 |
| 🟡 Partial | 4 | 4 | 4 | 213 | 7 |
| 🟠 Planned | 0 | 0 | 0 | 0 | 0 |
| 🔴 Unsupported | 1 | 3 | 3 | 3 | 3 |
| ⚪ Unknown | 0 | 0 | 0 | 7 | 7 |
| **The names** | 741 | 741 | 741 | 741 | 741 |

## The families

The same names, by family. `all` means every name of the family is `Full` on that host; a number is the names that are `Full` out of the family.

| The family | Names | Windows | Linux (X11) | Linux (Wayland) | macOS | FreeBSD |
|---|---|---|---|---|---|---|
| The parser and the run of a script | 37 | all | all | all | 36 of 37 | all |
| The core of the language | 87 | all | all | all | 85 of 87 | 86 of 87 |
| The objects of the language | 56 | all | all | all | 55 of 56 | all |
| The dates and the times | 23 | all | all | all | all | all |
| The files and the drives | 93 | all | 91 of 93 | 91 of 93 | 81 of 93 | 83 of 93 |
| The keys, the pointer and the hotkeys | 91 | 89 of 91 | 89 of 91 | 89 of 91 | 89 of 91 | 89 of 91 |
| The windows, the GUI and the menus | 260 | all | all | all | 70 of 260 | all |
| The screen and the pixels | 7 | all | all | all | all | all |
| The native calls and the memory | 13 | all | all | all | 12 of 13 | 12 of 13 |
| The registry | 11 | all | all | all | all | all |
| The object model of the session | 17 | all | all | all | 6 of 17 | all |
| The machine and the environment | 35 | 32 of 35 | 32 of 35 | 32 of 35 | 32 of 35 | 32 of 35 |
| The clipboard | 3 | all | all | all | all | all |
| The sound | 8 | all | all | all | all | all |

## The shapes of the difference

The names that are not `Full` on every host, grouped by the shape of their difference: the same status on the same hosts, for the same reason, is one row. The table of the family of a name, below, carries the name itself.

| The hosts that differ | Names | The names | The reason |
|---|---|---|---|
| macOS: partial | 136 | `Add`, `AddActiveX`, `AddButton`, `AddCheckBox`, `AddComboBox`, `AddCustom`, `AddDDL`, `AddDateTime`, `AddDropDownList`, `AddEdit`, `AddGroupBox`, `AddHotkey`, and 124 more | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| macOS: partial | 45 | `ControlAddItem`, `ControlChooseIndex`, `ControlChooseString`, `ControlClick`, `ControlDeleteItem`, `ControlFindItem`, `ControlFocus`, `ControlHide`, `ControlHideDropDown`, `ControlMove`, `ControlSend`, `ControlSendText`, and 33 more | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| macOS: partial | 11 | `ComCall`, `ComObjActive`, `ComObjConnect`, `ComObjFlags`, `ComObjFromPtr`, `ComObjGet`, `ComObjQuery`, `ComObjType`, `ComObjValue`, `ComObject`, `ComValue` | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| macOS: partial | 10 | `GroupActivate`, `GroupAdd`, `GroupClose`, `GroupDeactivate`, `IL_Add`, `IL_Create`, `IL_Destroy`, `PostMessage`, `SendMessage`, `WinKill` | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| macOS: partial | 3 | `FileSelect`, `InputBox`, `MsgBox` | macOS: `osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses, and the icon of the options of the box is not carried |
| macOS: unknown, FreeBSD: unknown | 2 | `DriveLock`, `DriveUnlock` | macOS: the lock of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the lock of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| Windows: partial, Linux (X11): partial, Linux (Wayland): partial, macOS: partial, FreeBSD: partial | 1 | `BlockInput` | on every host: the OFF state answers, and the ON state refuses: the input of the whole machine is a privilege the compositor does not give a client |
| macOS: unknown, FreeBSD: unknown | 1 | `DriveGetSerial` | macOS: the serial of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the serial of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| macOS: unknown, FreeBSD: unknown | 1 | `DriveGetStatusCD` | macOS: the status of the CD of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the status of the CD of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| macOS: unknown, FreeBSD: unknown | 1 | `DriveRetract` | macOS: the tray of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the tray of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| macOS: unknown, FreeBSD: unknown | 1 | `DriveSetLabel` | macOS: the label of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the label of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| macOS: partial, FreeBSD: partial | 1 | `FileCreateShortcut` | macOS: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not carried; FreeBSD: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not carried |
| macOS: partial, FreeBSD: partial | 1 | `FileGetShortcut` | macOS: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not read; FreeBSD: the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not read |
| macOS: unknown, FreeBSD: unknown | 1 | `LastError` | macOS: `A_LastError` is the number of GetLastError, which is a thing of Windows; FreeBSD: `A_LastError` is the number of GetLastError, which is a thing of Windows |
| Linux (X11): unsupported, Linux (Wayland): unsupported, macOS: unsupported, FreeBSD: unsupported | 1 | `LoopFileShortName` | Linux (X11): the short name of a file is an 8.3 name, and 8.3 is Windows; Linux (Wayland): the short name of a file is an 8.3 name, and 8.3 is Windows; macOS: the short name of a file is an 8.3 name, and 8.3 is Windows; FreeBSD: the short name of a file is an 8.3 name, and 8.3 is Windows |
| Linux (X11): unsupported, Linux (Wayland): unsupported, macOS: unsupported, FreeBSD: unsupported | 1 | `LoopFileShortPath` | Linux (X11): the short path of a file is an 8.3 path, and 8.3 is Windows; Linux (Wayland): the short path of a file is an 8.3 path, and 8.3 is Windows; macOS: the short path of a file is an 8.3 path, and 8.3 is Windows; FreeBSD: the short path of a file is an 8.3 path, and 8.3 is Windows |
| macOS: partial | 1 | `OnMessage` | macOS: the events of the window of the script are the file of the helper, and they are carried; a message to a window of another program refuses, because a Mac has no queue of messages in a window |
| Windows: partial, Linux (X11): partial, Linux (Wayland): partial, macOS: partial, FreeBSD: partial | 1 | `RunAs` | on every host: the tree carries the name and answers the empty text: it runs nothing as another user |
| Windows: unsupported, Linux (X11): unsupported, Linux (Wayland): unsupported, macOS: unsupported, FreeBSD: unsupported | 1 | `SendPlay` | on every host: the play method posts the messages to the active window, and the tree has no window to post them to |
| Windows: partial, Linux (X11): partial, Linux (Wayland): partial, macOS: partial, FreeBSD: partial | 1 | `Shutdown` | on every host: the tree carries the name and answers the empty text: it shuts nothing down |
| macOS: partial, FreeBSD: partial | 1 | `StrGet` | macOS: an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere; FreeBSD: an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere |
| Windows: partial, Linux (X11): partial, Linux (Wayland): partial, macOS: partial, FreeBSD: partial | 1 | `SysGet` | on every host: the metrics of the screen are carried, and the metrics of the window manager refuse |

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
| `OnMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | Messaging and the events of a window, GUI and menus | macOS: the events of the window of the script are the file of the helper, and they are carried; a message to a window of another program refuses, because a Mac has no queue of messages in a window |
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
| `StrGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟡 Partial | the language | macOS: an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere; FreeBSD: an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere |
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
| `Type` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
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
| `Get` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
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
| `DriveGetSerial` | 🟢 Full | 🟢 Full | 🟢 Full | ⚪ Unknown | ⚪ Unknown | The drives | macOS: the serial of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the serial of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| `DriveGetSpaceFree` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetStatus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveGetStatusCD` | 🟢 Full | 🟢 Full | 🟢 Full | ⚪ Unknown | ⚪ Unknown | The drives | macOS: the status of the CD of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the status of the CD of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| `DriveGetType` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The drives |  |
| `DriveLock` | 🟢 Full | 🟢 Full | 🟢 Full | ⚪ Unknown | ⚪ Unknown | The drives | macOS: the lock of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the lock of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| `DriveRetract` | 🟢 Full | 🟢 Full | 🟢 Full | ⚪ Unknown | ⚪ Unknown | The drives | macOS: the tray of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the tray of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| `DriveSetLabel` | 🟢 Full | 🟢 Full | 🟢 Full | ⚪ Unknown | ⚪ Unknown | The drives | macOS: the label of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the label of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| `DriveUnlock` | 🟢 Full | 🟢 Full | 🟢 Full | ⚪ Unknown | ⚪ Unknown | The drives | macOS: the lock of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured; FreeBSD: the lock of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured |
| `Encoding` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `File` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileAppend` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileCopy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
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
| `FileOpen` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRead` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRecycle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileRecycleEmpty` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileSelect` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | Dialogs | macOS: `osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses, and the icon of the options of the box is not carried |
| `FileSetAttrib` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `FileSetTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Files and directories |  |
| `Handle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | Files and directories, GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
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
| `LoopFileShortName` | 🟢 Full | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | Files and directories | Linux (X11): the short name of a file is an 8.3 name, and 8.3 is Windows; Linux (Wayland): the short name of a file is an 8.3 name, and 8.3 is Windows; macOS: the short name of a file is an 8.3 name, and 8.3 is Windows; FreeBSD: the short name of a file is an 8.3 name, and 8.3 is Windows |
| `LoopFileShortPath` | 🟢 Full | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | Files and directories | Linux (X11): the short path of a file is an 8.3 path, and 8.3 is Windows; Linux (Wayland): the short path of a file is an 8.3 path, and 8.3 is Windows; macOS: the short path of a file is an 8.3 path, and 8.3 is Windows; FreeBSD: the short path of a file is an 8.3 path, and 8.3 is Windows |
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
| `BlockInput` | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | Keyboard | on every host: the OFF state answers, and the ON state refuses: the input of the whole machine is a privilege the compositor does not give a client |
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
| `SendPlay` | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | 🔴 Unsupported | Keyboard | on every host: the play method posts the messages to the active window, and the tree has no window to post them to |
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
| `Add` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddActiveX` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddButton` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddCheckBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddComboBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddCustom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddDDL` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddDateTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddDropDownList` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddEdit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddGroupBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddHotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddLink` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddListBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddListView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddMonthCal` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddPic` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddPicture` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddProgress` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddRadio` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddSlider` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddStandard` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddStatusBar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddTab` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddTab2` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddTab3` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddTreeView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `AddUpDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `BackColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `CaretGetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `Check` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Choose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ClassNN` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ClickCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ControlAddItem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlChooseIndex` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlChooseString` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlClick` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ControlDeleteItem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlFindItem` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlFocus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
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
| `ControlHide` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlHideDropDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlSend` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlSendText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlSetChecked` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlSetEnabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlSetExStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlSetStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlSetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlShow` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `ControlShowDropDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `CoordModeCaret` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `CoordModeMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `CoordModeToolTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Default` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Delete` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `DeleteCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Destroy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `DetectHiddenText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `DetectHiddenWindows` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Disable` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Edit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `EditGetCurrentCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditGetCurrentLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditGetLine` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditGetLineCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditGetSelectedText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `EditPaste` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `Enable` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Enabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Flash` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Focus` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Focused` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `FocusedCtrl` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `FontHandle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetChild` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetClientPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetNext` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetParent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetPrev` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetSelection` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GroupActivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `GroupAdd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `GroupClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `GroupDeactivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `Gui` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.ActiveX` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Button` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.CheckBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.ComboBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Control` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Custom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.DDL` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.DateTime` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Edit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.GroupBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Hotkey` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Link` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.List` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.ListBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.ListView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.MonthCal` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Pic` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Progress` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Radio` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Slider` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.StatusBar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Tab` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.Text` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.TreeView` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Gui.UpDown` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GuiCtrlFromHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `GuiFromHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Hide` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Hwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `IL_Add` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `IL_Create` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `IL_Destroy` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `IconFile` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IconHidden` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IconNumber` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `IconTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `InputBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | Dialogs | macOS: `osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses, and the icon of the options of the box is not carried |
| `Insert` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `InsertCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ListLines` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ListVars` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ListViewGetContent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `MarginX` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MarginY` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Maximize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Menu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MenuBar` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MenuFromHandle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MenuSelect` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Minimize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Modify` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ModifyCol` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MonitorGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `MonitorGetCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `MonitorGetName` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `MonitorGetPrimary` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `MonitorGetWorkArea` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | Screen and monitors |  |
| `Move` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `MsgBox` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | Dialogs | macOS: `osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses, and the icon of the options of the box is not carried |
| `Name` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `OnCommand` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `OnEvent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `OnNotify` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Opt` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `PostMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program, Messaging and the events of a window | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `Redraw` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Rename` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Restore` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ScriptHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SendMessage` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program, Messaging and the events of a window | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `SetColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `SetControlDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetCue` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `SetFont` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `SetFormat` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `SetIcon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `SetImageList` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `SetParts` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `SetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `SetTitleMatchMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `SetWinDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `Show` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `StatusBarGetText` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `StatusBarWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `Submit` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Text` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Title` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `TitleMatchMode` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `TitleMatchModeSpeed` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `ToggleCheck` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ToggleEnable` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `ToolTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `TrayMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `TraySetIcon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `TrayTip` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Uncheck` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `UseTab` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Value` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `Visible` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `WinActivate` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinActivateBottom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinDelay` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `WinDir` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | the language |  |
| `WinExist` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetAlwaysOnTop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetClass` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetClientPos` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetControls` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetControlsHwnd` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetCount` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinGetEnabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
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
| `WinHide` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinKill` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The change of a window of another program | macOS: the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind |
| `WinMaximize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinMinimize` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinMinimizeAll` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinMinimizeAllUndo` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinMove` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinMoveBottom` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinMoveTop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinRedraw` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinRestore` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinSetAlwaysOnTop` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinSetEnabled` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinSetExStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinSetRegion` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinSetStyle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinSetTitle` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinSetTransColor` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinSetTransparent` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinShow` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The window of the script, The change of a window of another program | macOS: the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse |
| `WinWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitClose` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `WinWaitNotActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The reading of a window |  |
| `__Enum` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `__Item` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |
| `__New` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | GUI and menus, Keyboard | macOS: the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why |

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
| `LastError` | 🟢 Full | 🟢 Full | 🟢 Full | ⚪ Unknown | ⚪ Unknown | the language | macOS: `A_LastError` is the number of GetLastError, which is a thing of Windows; FreeBSD: `A_LastError` is the number of GetLastError, which is a thing of Windows |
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
| `ComCall` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjActive` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjConnect` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjFlags` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjFromPtr` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjGet` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjQuery` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjType` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObjValue` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComObject` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
| `ComValue` | 🟢 Full | 🟢 Full | 🟢 Full | 🟡 Partial | 🟢 Full | The object model of the session | macOS: the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application |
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
| `RunAs` | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | the language | on every host: the tree carries the name and answers the empty text: it runs nothing as another user |
| `RunWait` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The processes |  |
| `Shutdown` | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | the language | on every host: the tree carries the name and answers the empty text: it shuts nothing down |
| `StartMenu` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `StartMenuCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `Startup` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `StartupCommon` | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | 🟢 Full | The machine and the environment |  |
| `SysGet` | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | 🟡 Partial | Screen and monitors | on every host: the metrics of the screen are carried, and the metrics of the window manager refuse |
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

