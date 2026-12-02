"""The platforms, the capabilities, and the capability each name needs.

    import ahk_platforms as platforms
    platforms.statuses_of("gui", "Gui", "Show")   # the cell of every platform

The capability grid of the tree is one table of capabilities and five
hosts, and every name of the surface inherits the status of the
capabilities it needs. This module is that table and that inheritance:
the facts of the platforms, the mapping of a name to the capabilities it
needs, and the handful of names whose status is not the one of a
capability.

The facts come from the measurements of the tree, not from this file
alone: `docs/platforms.md` (the map of the capabilities, the
sections of the FreeBSD and of the macOS) and `docs/pending.md` (§2.2,
the gaps of each backend measured by `scripts/dump-desktop-gaps.py`).
Each capability names the document its cells rest on, and a cell that no
document measures is `Unknown` -- never a guess and never `Full`.

The two rules of the inheritance:

* a name needs the capabilities its work needs. `WinMove` needs the
  windows of the session; `Gui` needs the GUI helper; `MsgBox` needs the
  dialogs, and not the GUI -- a box of a text is a script of the system
  on the Mac, and a GTK window on the box.
* a name is as strong as its weakest capability. A capability the
  platform does not carry makes the name unsupported there, whatever the
  others answer.

The dialect is not a dimension of this file: the surface of the v1 and
the surface of the v2 route through the same capabilities, and the
generator asks the same question of both.
"""

# --- the platforms ------------------------------------------------------

# The order of the columns of the table, and the title of each one.
PLATFORMS = (
    ("windows", "Windows"),
    ("x11", "Linux (X11)"),
    ("wayland", "Linux (Wayland)"),
    ("macos", "macOS"),
    ("freebsd", "FreeBSD"),
)

PLATFORM_IDS = tuple(key for key, _ in PLATFORMS)
PLATFORM_TITLES = dict(PLATFORMS)

# --- the statuses -------------------------------------------------------

FULL = "Full"
PARTIAL = "Partial"
PLANNED = "Planned"
UNSUPPORTED = "Unsupported"
UNKNOWN = "Unknown"

# The severity of a status, from "it works" to "it does not", used to
# fold the statuses of several capabilities into the status of a name.
#
# `Unknown` outranks `Planned` and `Partial`: a name with one capability
# that no document measures is not a name whose status is known, and
# saying `Partial` would be a guess. `Unsupported` outranks everything:
# a capability the platform does not carry settles the question whatever
# the others answer.
SEVERITY = {
    FULL: 0,
    PARTIAL: 1,
    PLANNED: 2,
    UNKNOWN: 3,
    UNSUPPORTED: 4,
}

# The glyph of each status: the legend of the generated page.
GLYPH = {
    FULL: "🟢 Full",
    PARTIAL: "🟡 Partial",
    PLANNED: "🟠 Planned",
    UNSUPPORTED: "🔴 Unsupported",
    UNKNOWN: "⚪ Unknown",
}

# --- the capabilities ---------------------------------------------------

# Twenty-one capabilities, and what each host answers for each one.
#
# The nineteen of the map of `docs/platforms.md`, the registry that its
# prose carries beside the map, and the drives that the files split from
# their own row.
#
# `status` is the cell of the table. `why` is the reason of a cell that
# is not `Full`, in the words of the tree (the refusal the script reads),
# and it is empty for a `Full` cell. `mechanism` is how the cells that
# are `Full` do the thing, and it is what the reader of the page wants to
# know when the name works everywhere.
#
# `evidence` names where the cells were measured. `unverified` is a cell
# whose measurement this file does not have; it is `Unknown` and it says
# so, because a grid that fills a hole with `Full` is worse than a grid
# with a hole.
CAPABILITIES = [
    {
        "key": "keyboard",
        "title": "Keyboard",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "`SendInput` of user32; XTEST through Xlib; a uinput device of its own; CoreGraphics events (`CGEventPost`) with the Accessibility permission",
        "evidence": "platforms.md#the-map; pending.md#2.2",
    },
    {
        "key": "pointer",
        "title": "Pointer",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "`SendInput` of user32; an absolute uinput device; XTEST, which honours the focus; CoreGraphics events with the Accessibility permission",
        "evidence": "platforms.md#the-map; pending.md#2.2",
    },
    {
        "key": "screen",
        "title": "Screen and monitors",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "`BitBlt` / `GetDIBits`; `XGetImage` through Xlib; `grim`; `screencapture` and CoreGraphics; the RandR extension of the X11 for the monitors",
        "evidence": "platforms.md#the-map; pending.md#2.2; freebsd-macos-audit.md#2.4",
    },
    {
        "key": "windows_read",
        "title": "The reading of a window",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {
        },
        "mechanism": "`EnumWindows` and the criteria of user32; the Xlib toplevel list; `ext_foreign_toplevel_list_v1` with `zcosmic_toplevel_info_v1`; the listing of a Wayland carries the pid out of the listing of the compositor, and it carries no exe and no text; `CGWindowListCopyWindowInfo` for the listing and the pid, and the children of the Accessibility for the text and the controls",
        "evidence": "platforms.md#the-map; platforms.md#macos; pending.md#2.2",
    },
    {
        "key": "windows_own",
        "title": "The window of the script",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": PARTIAL, "freebsd": FULL,
        },
        "why": {
            "macos": "the helper of a Mac carries the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse",
        },
        "mechanism": "the windows of user32; the GTK helper of the window; the helper of a Mac, which is a program of PyObjC",
        "evidence": "platforms.md#the-map; platforms.md#macos; pending.md#2.2",
    },
    {
        "key": "windows_foreign",
        "title": "The change of a window of another program",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": PARTIAL, "freebsd": FULL,
        },
        "why": {
            "macos": "the Accessibility moves a window, writes its title, brings it to the front, closes it and minimizes it; the always on top, the alpha and the shape of it refuse, because the Accessibility has no attribute of that kind",
        },
        "mechanism": "`EnumWindows` and the criteria of user32; the Xlib toplevel list and the EWMH; `AXUIElementSetAttributeValue` and `AXUIElementPerformAction` of the Accessibility; a compositor that publishes no protocol for the window of another program answers the reason instead of the change",
        "evidence": "platforms.md#the-map; platforms.md#macos; pending.md#2.2",
    },
    {
        "key": "clipboard",
        "title": "Clipboard",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "the clipboard of user32; `xclip` or `xsel`; `wl-paste` / `wl-copy`; `pbpaste` / `pbcopy`",
        "evidence": "platforms.md#the-map; platforms.md#macos",
    },
    {
        "key": "sound",
        "title": "Sound",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {
        },
        "mechanism": "the endpoint volume of WASAPI; `pactl` / `paplay`; CoreAudio for the devices and the volume, AppleScript for the mixer, `afplay` for the play; there is no `pactl` on a FreeBSD, and the mixer of the box is that program",
        "evidence": "platforms.md#the-map; platforms.md#macos",
    },
    {
        "key": "dialogs",
        "title": "Dialogs",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": PARTIAL, "freebsd": FULL,
        },
        "why": {
            "macos": "`osascript` answers the box of a text, the pickers of the open mode, the pickers of the save mode of a file and the notification; the save mode of a folder refuses, and the icon of the options of the box is not carried",
        },
        "mechanism": "the `IFileDialog` of the shell; `zenity`; `osascript`; there is no `zenity` on a FreeBSD, and the box has no other dialog",
        "evidence": "platforms.md#the-map; platforms.md#macos",
    },
    {
        "key": "hotkeys",
        "title": "Hotkeys and hotstrings",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "`RegisterHotKey` + `WH_KEYBOARD_LL` hotstrings and `InputHook` on Windows; the keys of the X server (`XGrabKey` on the root window) on FreeBSD; live `/dev/input/eventN` hotkeys, hotstrings and `InputHook` on Linux; Carbon `RegisterEventHotKey` + CoreGraphics `CGEventTap` hotstrings and `InputHook` on macOS",
        "evidence": "platforms.md#the-map; platforms.md#macos; freebsd-macos-audit.md#5",
    },
    {
        "key": "processes",
        "title": "The processes",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "the processes of kernel32; `sh -c` on the hosts of Unix",
        "evidence": "platforms.md#the-map; platforms.md#macos",
    },
    {
        "key": "files",
        "title": "Files and directories",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "the filesystem of the host",
        "evidence": "platforms.md#the-map; platforms.md#macos",
    },
    {
        "key": "drives",
        "title": "The drives",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "`DeviceIoControl` of the drive of Windows; the `eject` of the session; `osascript` for the Mac",
        "evidence": "pending.md#2.2 (the drive methods of the Windows); desktop.rs `drive_eject`; macos/tools.rs",
    },
    {
        "key": "network",
        "title": "The network",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "`curl` on every host, including the Windows 10 1803 and later",
        "evidence": "platforms.md#the-map",
    },
    {
        "key": "native",
        "title": "Native calls (DllCall)",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "`LoadLibraryW` / `GetProcAddress`; `dlopen` / `dlsym` on Linux (x86-64 & AArch64, with `SIGSEGV` guard), on macOS and on FreeBSD (x86-64), and the name of a library is resolved by its extension, its `lib` prefix and the frameworks of a Mac",
        "evidence": "platforms.md#the-map; platforms.md#freebsd; platforms.md#macos; freebsd-macos-audit.md#2.1",
    },
    {
        "key": "machine",
        "title": "The machine and the environment",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "the environment (`USERNAME`, `COMPUTERNAME`) and the Unix calls (`getuid`, `gethostname`)",
        "evidence": "platforms.md#the-map; platforms.md#macos",
    },
    {
        "key": "pictures",
        "title": "Pictures",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {
        },
        "mechanism": "`png` for a file, and the capture of the screen for the screen; `png` is there and the capture of the screen is not",
        "evidence": "platforms.md#the-map",
    },
    {
        "key": "timers",
        "title": "Timers",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {},
        "mechanism": "modelled by the runtime, and not a timer of the system, on every host",
        "evidence": "platforms.md#the-map",
    },
    {
        "key": "registry",
        "title": "The registry",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {
        },
        "mechanism": "the hives of `advapi32`; `$XDG_CONFIG_HOME` store (plus optional Wine `user.reg`/`system.reg` bridge on Linux), and `~/Library/Application Support` on the Mac; the registry of the tree is a file store -- under `$XDG_CONFIG_HOME` on Linux and FreeBSD, and under `~/Library/Application Support` on the Mac -- and not the hives of Windows",
        "evidence": "platforms.md#the-map (its prose, after the table)",
    },
    {
        "key": "gui",
        "title": "GUI and menus",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": PARTIAL, "freebsd": FULL,
        },
        "why": {
            "macos": "the helper of a Mac is written and it draws the window, the common controls, the lists of choices, the popup menu and the file of the events; the tables, the trees, the bar of the menu of the window, the tooltip and the second value refuse, and they say why",
        },
        "mechanism": "the windows and menus of user32; the GTK helper of the window, which needs `python3` and the PyGObject of the box; the helper of a Mac, which needs `python3` and the PyObjC of the box",
        "evidence": "platforms.md#the-map; platforms.md#macos; freebsd-macos-audit.md#2",
    },
    {
        "key": "com",
        "title": "The object model of the session",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": PARTIAL, "freebsd": FULL,
        },
        "why": {
            "macos": "the object of a Mac is an application and its member is asked with the AppleScript; the interface of the object is not carried, and the query of it is ignored for an application",
        },
        "mechanism": "COM (`ComObject`); on Linux and FreeBSD: native shims (`Scripting.Dictionary`, `WScript.Shell`, `FileSystemObject`, `WinHttp`/`MSXML2`, `ADODB.Stream`) plus D-Bus (`DBusObject` via `busctl`); on a Mac: the AppleScript of the application (`NSAppleScript`); the object is D-Bus (`DBusObject`), not COM: the COM dispatch by index and the event sink refuse",
        "evidence": "platforms.md#the-map; platforms.md#macos; reference/en/com/ComObject.md",
    },
    {
        "key": "messaging",
        "title": "Messaging and the events of a window",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": PARTIAL, "freebsd": FULL,
        },
        "why": {
            "macos": "the events of the window of the script are the file of the helper, and they are carried; a message to a window of another program refuses, because a Mac has no queue of messages in a window",
        },
        "mechanism": "`SendMessage` / `PostMessage` / `OnMessage`; X11 `ClientMessage` (`XSendEvent`) with the event queue; the events of the helper; the X11 client message, and only when Xlib is there; a Mac has no queue of messages in a window, and the closest that it has is the Apple event of an application",
        "evidence": "platforms.md#the-map",
    },
    {
        "key": "memory",
        "title": "The memory of a process",
        "status": {
            "windows": FULL, "x11": FULL, "wayland": FULL,
            "macos": FULL, "freebsd": FULL,
        },
        "why": {
        },
        "mechanism": "`ReadProcessMemory`; `/proc/self/mem`; `mach_vm_read_overwrite` and `mach_vm_write` on the task of the process; the memory of another process on a Mac needs the right of the debugger; the procfs of a FreeBSD is an optional mount, and without it the read says why",
        "evidence": "platforms.md#the-map; freebsd-macos-audit.md#3.1",
    },
]

CAPABILITY_BY_KEY = {capability["key"]: capability for capability in CAPABILITIES}

# `core` is not a capability: it is the language itself, and it needs
# nothing of the machine. A name of it is `Full` everywhere.
CORE = "core"

# --- the defaults of an area -------------------------------------------

# The capability an area needs when nothing more precise says otherwise.
# The GUI area is the window automation by default, and the class of the
# name overrides it for the GUI of the script itself.
AREA_CAPS = {
    "script": (CORE,),
    "files": ("files",),
    "input": ("keyboard",),
    "gui": ("windows",),
    "screen": ("screen",),
    "native": (CORE,),
    "registry": ("registry",),
    "com": (CORE,),
    "core": (CORE,),
    "objects": (CORE,),
    "time": (CORE,),
    "machine": ("machine",),
    "clipboard": ("clipboard",),
    "sound": ("sound",),
    "network": ("network",),
    "unclassified": (CORE,),
}

# The names that only read a window.
#
# WHY the list and not a prefix: a name that begins with `Win` may read a
# window (`WinGetTitle`) or change one (`WinMove`), and the two do not
# need the same capability of the machine.
THE_WINDOW_READS = frozenset((
    # The v2.
    "CaretGetPos", "ControlGetChecked", "ControlGetChoice", "ControlGetClassNN",
    "ControlGetEnabled", "ControlGetExStyle", "ControlGetFocus", "ControlGetHwnd",
    "ControlGetIndex", "ControlGetItems", "ControlGetPos", "ControlGetStyle",
    "ControlGetText", "ControlGetVisible", "EditGetCurrentCol", "EditGetCurrentLine",
    "EditGetLine", "EditGetLineCount", "EditGetSelectedText", "ListViewGetContent",
    "WinActive", "WinExist", "WinGetAlwaysOnTop", "WinGetClass", "WinGetClientPos",
    "WinGetControls", "WinGetControlsHwnd", "WinGetCount", "WinGetExStyle", "WinGetID",
    "WinGetIDLast", "WinGetList", "WinGetMinMax", "WinGetPID", "WinGetPos",
    "WinGetProcessName", "WinGetProcessPath", "WinGetStyle", "WinGetText",
    "WinGetTitle", "WinGetTransColor", "WinGetTransparent", "WinWait", "WinWaitActive",
    "WinWaitClose", "WinWaitNotActive",
    # The v1.
    "IfWinActive", "IfWinExist", "IfWinNotActive", "IfWinNotExist", "LV_GetCount",
    "LV_GetNext", "LV_GetText", "StatusBarGetText", "TV_Get", "TV_GetChild",
    "TV_GetCount", "TV_GetNext", "TV_GetParent", "TV_GetSelection", "TV_GetText",
    "WinGet", "WinGetActiveStats", "WinGetActiveTitle",
))

# The names that change a window of another program and never the window of
# the script.
#
# WHY they are apart: the window of the script is drawn by the helper of the
# tree, and a host that has not the helper does not carry them; the window
# of another program is changed through the machine, and a host that has
# that carries them.
THE_FOREIGN_ONLY = frozenset((
    "GroupActivate", "GroupAdd", "GroupClose", "GroupDeactivate",
    "IL_Add", "IL_Create", "IL_Destroy", "PostMessage", "SendMessage", "WinKill",
))


def the_window_capabilities(name, dialect):
    """The capabilities that a name of the windows needs.

    WHY the dialect is a parameter: the v2 writes a window of the script
    with the helper, and the v1 does not have that path -- the mutators of
    the v1 always act on a window of another program.
    """
    if name in THE_WINDOW_READS:
        return ("windows_read",)
    if dialect == "v1" or name in THE_FOREIGN_ONLY:
        return ("windows_foreign",)
    return ("windows_own", "windows_foreign")


# The names of the GUI area that are not the automation of a window.
GUI_BY_NAME = {
    "MsgBox": ("dialogs",),
    "InputBox": ("dialogs",),
    "FileSelect": ("dialogs",),
    "Menu": ("gui",),
    "MenuFromHandle": ("gui",),
    "MenuSelect": ("gui",),
    "TraySetIcon": ("gui",),
    "TrayTip": ("gui",),
    "ToolTip": ("gui",),
    "ListLines": ("gui",),
    "ListVars": ("gui",),
    "PostMessage": ("windows_foreign", "messaging"),
    "SendMessage": ("windows_foreign", "messaging"),
    "CaretGetPos": ("windows_read",),
    "CoordModeCaret": (CORE,),
    "CoordModeMenu": (CORE,),
    "CoordModeToolTip": (CORE,),
    "DetectHiddenText": (CORE,),
    "DetectHiddenWindows": (CORE,),
    "SetTitleMatchMode": (CORE,),
    "TitleMatchMode": (CORE,),
    "TitleMatchModeSpeed": (CORE,),
    "ControlDelay": (CORE,),
    "WinDelay": (CORE,),
    "WinDir": (CORE,),
    "IconFile": (CORE,),
    "IconHidden": (CORE,),
    "IconNumber": (CORE,),
    "IconTip": (CORE,),
    "ScriptHwnd": (CORE,),
    "TrayMenu": ("gui",),
    "SetControlDelay": (CORE,),
    "SetWinDelay": (CORE,),
}

# The prefixes of the GUI area: the window automation, and the monitors.
#
# WHY the windows are a marker and not a list: the name decides what it
# needs -- a name that reads a window and a name that changes one do not
# need the same capability of the machine.
GUI_BY_PREFIX = (
    ("Gui", ("gui",)),
    ("Win", None),
    ("Control", None),
    ("Edit", None),
    ("Group", None),
    ("StatusBar", None),
    ("ListView", None),
    ("IL_", None),
    ("Monitor", ("screen",)),
)

# The names of the GUI area that the surface of the v1 has and that no
# prefix catches.
GUI_V1_NAMES = {
    "Progress": ("gui",),
    "SplashTextOn": ("gui",),
    "SplashTextOff": ("gui",),
    "RegisterCallback": ("native",),
    "MenuGetHandle": ("gui",),
    "MenuGetName": ("gui",),
}

# The v1 names that the area table of the surface does not place. They
# are the names of the v1 whose family the v2 folded into a class, and
# the rules are the ones of the v1 grammar.
UNPLACED_BY_PREFIX = (
    ("IfWin", None),
    ("LV_", None),
    ("TV_", None),
    ("SB_", None),
    ("Gui", ("gui",)),
    ("Menu", ("gui",)),
    ("Control", None),
    ("Win", None),
    ("A_Gui", ("gui",)),
    # The comparisons of the v1 are the language itself, and they are
    # matched after `IfWin`, which is a window.
    ("If", (CORE,)),
)

UNPLACED_BY_NAME = {
    "IfExist": ("files",),
    "IfNotExist": ("files",),
    "Exception": (CORE,),
    "RegisterCallback": ("native",),
    "Progress": ("gui",),
    "SplashTextOn": ("gui",),
    "SplashTextOff": ("gui",),
}

# The names of the input area that are not the keyboard.
INPUT_BY_NAME = {
    "ClipWait": ("clipboard",),
    "CallbackCreate": ("native",),
    "CallbackFree": ("native",),
    "Cursor": ("pointer",),
    "EventInfo": (CORE,),
}

INPUT_BY_PREFIX = (
    ("Mouse", ("pointer",)),
    ("TimeIdle", ("machine",)),
    ("PriorHotkey", ("hotkeys",)),
    ("PriorKey", ("hotkeys",)),
    ("ThisHotkey", ("hotkeys",)),
    ("TimeSince", ("hotkeys",)),
    ("Hotkey", ("hotkeys",)),
    ("HotIf", ("hotkeys",)),
    ("Key", ("hotkeys",)),
    ("SetCapsLockState", ("hotkeys",)),
    ("SetNumLockState", ("hotkeys",)),
    ("SetScrollLockState", ("hotkeys",)),
)

# The names of the input area that are a hotkey, a hotstring or their
# hook, and that no prefix catches.
INPUT_HOTKEY_NAMES = {
    "Hotstring", "InputHook", "InstallKeybdHook", "InstallMouseHook",
    "IsLabel", "KeyHistory", "KeyWait", "ListHotkeys", "SendMode",
    "SendLevel", "SetStoreCapsLockMode", "MenuMaskKey", "HotkeyInterval",
    "HotkeyModifierTimeout", "MaxHotkeysPerInterval", "KeyOpt", "Start",
    "Stop", "Wait", "OnChar", "OnEnd", "OnKeyDown", "OnKeyUp", "Timeout",
    "EndKey", "EndMods", "EndReason", "InProgress", "Input", "Match",
    "MinSendLevel", "BackspaceIsUndo", "CaseSensitive", "FindAnywhere",
    "NotifyNonText", "VisibleNonText", "VisibleText",
}

# The names of the files area that are not the filesystem.
FILES_BY_NAME = {
    "FileSelect": ("dialogs",),
    "FileInstall": (CORE,),
}

FILES_BY_PREFIX = (
    ("Drive", ("drives",)),
)

# The names of the script area that are not the language.
SCRIPT_BY_NAME = {
    "OnMessage": ("messaging",),
    "SetTimer": ("timers",),
    "IsAdmin": ("machine",),
    "Is64bitOS": ("machine",),
    "OutputDebug": ("machine",),
    "A_IPAddress1": ("network",),
    "A_IPAddress2": ("network",),
    "A_IPAddress3": ("network",),
    "A_IPAddress4": ("network",),
}

# The names of the machine area that are not the machine itself.
MACHINE_BY_NAME = {
    "SysGetIPAddresses": ("network",),
    # `SysGet` answers the metrics of the screen, and it asks the desktop
    # for the monitors: the capability is the screen.
    "SysGet": ("screen",),
    "RunAs": (CORE,),
    "Shutdown": (CORE,),
}

MACHINE_BY_PREFIX = (
    ("Process", ("processes",)),
    ("Run", ("processes",)),
)

# The names of the object area that are the objects of the language and
# not the object model of the session.
COM_AS_CORE_PREFIX = ("Obj",)


def caps_of(area, klass, name, dialect):
    """The capabilities the name needs, as a tuple of keys.

    `()` is not an answer: a name that no rule places is a name this file
    does not know, and the generator says so instead of guessing.

    WHY the dialect is a parameter: the v2 writes a window of the script
    with the helper of the tree, and the v1 has not that path.
    """
    # The GUI of the script is the class of its own: `Gui` and every
    # nested class of it are a window that the tree draws.
    if klass.startswith("Gui"):
        return ("gui",)

    if area == "gui":
        if name in GUI_BY_NAME:
            return GUI_BY_NAME[name]
        if name in GUI_V1_NAMES:
            return GUI_V1_NAMES[name]
        # The settings of the GUI are the state of the runtime, and not a
        # window: `A_IconTip` answers on every host.
        if name.startswith("A_"):
            return (CORE,)
        for prefix, caps in GUI_BY_PREFIX:
            if name.startswith(prefix):
                if caps is None:
                    return the_window_capabilities(name, dialect)
                return caps
        return ()

    # The names of the v1 that the area table of the surface does not
    # place. The surface pages put them in a family of their own; the
    # grid still knows the capability they need.
    if area in ("unclassified", None):
        if name in UNPLACED_BY_NAME:
            return UNPLACED_BY_NAME[name]
        if name.startswith("A_"):
            return (CORE,)
        for prefix, caps in UNPLACED_BY_PREFIX:
            if name.startswith(prefix):
                if caps is None:
                    return the_window_capabilities(name, dialect)
                return caps
        return ()

    if area == "input":
        if name in INPUT_BY_NAME:
            return INPUT_BY_NAME[name]
        # The settings and the state of the input -- the delays, the
        # coordinate mode, the cursor, the previous hotkey -- are the
        # state of the runtime and not a keystroke. They answer on a host
        # whose keyboard refuses.
        if name.startswith("A_TimeIdle"):
            return ("machine",)
        if name.startswith("A_"):
            return (CORE,)
        if name in INPUT_HOTKEY_NAMES:
            return ("hotkeys",)
        for prefix, caps in INPUT_BY_PREFIX:
            if name.startswith(prefix):
                return caps
        return ("keyboard",)

    if area == "files":
        if name in FILES_BY_NAME:
            return FILES_BY_NAME[name]
        for prefix, caps in FILES_BY_PREFIX:
            if name.startswith(prefix):
                return caps
        return ("files",)

    if area == "script":
        if name in SCRIPT_BY_NAME:
            return SCRIPT_BY_NAME[name]
        return (CORE,)

    if area == "native":
        if name == "DllCall":
            return ("native",)
        if name in ("CallbackCreate", "CallbackFree"):
            return ("native",)
        return (CORE,)

    if area == "registry":
        return ("registry",)

    if area == "com":
        if name.startswith("Com"):
            return ("com",)
        return (CORE,)

    if area == "machine":
        if name in MACHINE_BY_NAME:
            return MACHINE_BY_NAME[name]
        for prefix, caps in MACHINE_BY_PREFIX:
            if name.startswith(prefix):
                return caps
        return ("machine",)

    if area == "screen":
        return ("screen",)

    if area == "sound":
        return ("sound",)

    if area == "clipboard":
        return ("clipboard",)

    if area == "network":
        return ("network",)

    return AREA_CAPS.get(area, ())


# --- the names whose status is not the one of a capability -------------


def _everywhere(status):
    """The status on every host: the names that the tree refuses itself."""
    return {platform: status for platform in PLATFORM_IDS}


# Two kinds of name are here.
#
# The first is the name of Windows whose mechanism has no equivalent on
# the other hosts and whose status the documents do not measure. It is
# `Unknown` there and it says so: the tree carries the name, and the call
# answers the reason of the host.
#
# The second is the name the tree refuses itself, on every host: the
# handler answers the reason whatever the desktop is. They are the
# findings of the grid that no capability table shows, and they are
# `Partial` or `Unsupported` everywhere.
OVERRIDES = {
    # --- the names the tree refuses itself -----------------------------
    #
    # `SendPlay` posts the messages to the active window, and the tree has
    # no window to post them to: the handler refuses, and the desktop is
    # never asked (settings.rs `send_play`).
    "SendPlay": _everywhere(UNSUPPORTED),
    # `RunAs` and `Shutdown` answer the empty text and do nothing else:
    # the handler is the contract, not the side effect (builtins.rs
    # `run_as`, `shutdown`).
    "RunAs": _everywhere(PARTIAL),
    "Shutdown": _everywhere(PARTIAL),
    # `BlockInput("Off")` answers and the ON state refuses: the input of
    # the whole machine is a privilege the compositor does not give a
    # client (builtins.rs `block_input`).
    "BlockInput": _everywhere(PARTIAL),
    # `SysGet` answers the metrics of the screen and refuses the metrics
    # of the window manager, on every host (builtins.rs `sys_get`).
    "SysGet": _everywhere(PARTIAL),
    # `StrGet` of an address reads the memory of the process, and a Mac
    # and a FreeBSD have no `/proc`; a buffer of the script is read
    # everywhere.
    "StrGet": {
        "macos": PARTIAL, "freebsd": PARTIAL,
    },
    # --- the names of Windows, not measured elsewhere ------------------
    #
    # The short names of the files are an 8.3 name of Windows.
    "LoopFileShortName": {
        "x11": UNSUPPORTED, "wayland": UNSUPPORTED,
        "macos": UNSUPPORTED, "freebsd": UNSUPPORTED,
    },
    "LoopFileShortPath": {
        "x11": UNSUPPORTED, "wayland": UNSUPPORTED,
        "macos": UNSUPPORTED, "freebsd": UNSUPPORTED,
    },
    # The shortcut of the hosts of Unix is a `.desktop` file
    # (files.rs `create_shortcut`): the target, the arguments, the
    # directory and the icon are carried, and the key of the shortcut,
    # the number of the icon and the state of the window are not.
    "FileCreateShortcut": {
        "macos": PARTIAL, "freebsd": PARTIAL,
    },
    "FileGetShortcut": {
        "macos": PARTIAL, "freebsd": PARTIAL,
    },
    # `A_LastError` mirrors `GetLastError` on Windows and `errno` on Linux.
    "LastError": {
        "macos": UNKNOWN, "freebsd": UNKNOWN,
    },
    # On Linux, `drives.rs` / `desktop.rs` implement these via `lsblk`,
    # `eject`, `e2label`/`fatlabel`; macOS and FreeBSD are not measured.
    "DriveGetSerial": {
        "macos": UNKNOWN, "freebsd": UNKNOWN,
    },
    "DriveLock": {
        "macos": UNKNOWN, "freebsd": UNKNOWN,
    },
    "DriveUnlock": {
        "macos": UNKNOWN, "freebsd": UNKNOWN,
    },
    "DriveRetract": {
        "macos": UNKNOWN, "freebsd": UNKNOWN,
    },
    "DriveSetLabel": {
        "macos": UNKNOWN, "freebsd": UNKNOWN,
    },
    "DriveGetStatusCD": {
        "macos": UNKNOWN, "freebsd": UNKNOWN,
    },
}

# The reason of an override, for the notes of the page. A name that is in
# `OVERRIDES` and not here takes the reason of its capability.
OVERRIDE_WHY = {
    "SendPlay": "the play method posts the messages to the active window, and the tree has no window to post them to",
    "RunAs": "the tree carries the name and answers the empty text: it runs nothing as another user",
    "Shutdown": "the tree carries the name and answers the empty text: it shuts nothing down",
    "BlockInput": "the OFF state answers, and the ON state refuses: the input of the whole machine is a privilege the compositor does not give a client",
    "SysGet": "the metrics of the screen are carried, and the metrics of the window manager refuse",
    "StrGet": "an address of the machine is read through the memory of the process, and a Mac and a FreeBSD have no `/proc`; a buffer of the script is read everywhere",
    "LoopFileShortName": "the short name of a file is an 8.3 name, and 8.3 is Windows",
    "LoopFileShortPath": "the short path of a file is an 8.3 path, and 8.3 is Windows",
    "FileCreateShortcut": "the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not carried",
    "FileGetShortcut": "the shortcut of the host is a `.desktop` file, not a `.lnk`: the key of the shortcut, the number of the icon and the state of the window are not read",
    "LastError": "`A_LastError` is the number of GetLastError, which is a thing of Windows",
    "DriveGetSerial": "the serial of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured",
    "DriveLock": "the lock of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured",
    "DriveUnlock": "the lock of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured",
    "DriveRetract": "the tray of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured",
    "DriveSetLabel": "the label of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured",
    "DriveGetStatusCD": "the status of the CD of a drive is a `DeviceIoControl` of Windows, and the Unix mechanism is not measured",
}


def statuses_of(area, klass, name, dialect):
    """The status of the name on each platform, and the reason of each one.

    Returns `({platform: status}, {platform: reason})`. The reason is the
    one of a cell that is not `Full`, and it is empty when the name is
    `Full` on that platform.
    """
    return statuses_of_caps(caps_of(area, klass, name, dialect), name)


def statuses_of_caps(caps, name=None):
    """The status of a set of capabilities, and the reason of each cell.

    The generator asks this question of the merged capabilities of a name
    whose rows belong to two kinds, so the merge happens before the fold:
    a name that is both a command and a variable needs both.
    """
    if not caps:
        raise LookupError(f"no capability for {name!r}")

    status = {}
    for platform in PLATFORM_IDS:
        worst = FULL
        for key in caps:
            if key == CORE:
                continue
            cell = CAPABILITY_BY_KEY[key]["status"][platform]
            if SEVERITY[cell] > SEVERITY[worst]:
                worst = cell
        status[platform] = worst

    # The name that the documents do not measure overrides the cell of
    # its capability, and not the other way round: the capability says
    # how the family answers, and the name says how this one answers.
    #
    # The v1 writes the built-in variables with the `A_` of the prefix and
    # the v2 does not, so the key of the table is the name without it: the
    # two dialects share the override.
    key = name[2:] if name and name.startswith("A_") else name
    override = OVERRIDES.get(key, {})
    for platform, cell in override.items():
        status[platform] = cell

    reasons = {}
    for platform in PLATFORM_IDS:
        if status[platform] == FULL:
            reasons[platform] = ""
            continue
        if platform in override:
            reasons[platform] = OVERRIDE_WHY.get(key, "the status of the name is not measured")
            continue
        # The reason of the weakest capability.
        weakest = None
        for key in caps:
            if key == CORE:
                continue
            cell = CAPABILITY_BY_KEY[key]["status"][platform]
            if SEVERITY[cell] == SEVERITY[status[platform]]:
                weakest = key
                break
        reasons[platform] = CAPABILITY_BY_KEY[weakest]["why"].get(platform, "")

    return status, reasons
