"""Open the popup menu of a script and click an item of it.

    python scripts/probe-qpv-show.py --runtime tree
    python scripts/probe-qpv-show.py --runtime ahkh
    python scripts/probe-qpv-show.py --runtime v1

QPV opens the menu of the recent files with `Menu, PVopenF, Show, mX, mY`
(the right mouse button on the toolbar lands there).  This probe starts a
script that opens a popup menu, waits for the window of the menu (the class
of the machine is "#32768"), prints the items of it, and clicks one.

The answer of the runtime is the text that the script writes when the menu
is closed.
"""

from __future__ import annotations

import argparse
import ctypes
import ctypes.wintypes as wintypes
import os
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WORK = REPO / "target" / "tmp" / "qpvprobe2"

user32 = ctypes.WinDLL("user32", use_last_error=True)

MIIM_ID = 0x00000002
MIIM_STRING = 0x00000040
WM_COMMAND = 0x0111
MN_GETHMENU = 0x01E5


class MENUITEMINFOW(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.DWORD),
        ("fMask", wintypes.DWORD),
        ("fType", wintypes.UINT),
        ("fState", wintypes.UINT),
        ("wID", wintypes.UINT),
        ("hSubMenu", wintypes.HMENU),
        ("hbmpChecked", wintypes.HBITMAP),
        ("hbmpUnchecked", wintypes.HBITMAP),
        ("dwItemData", ctypes.POINTER(wintypes.ULONG)),
        ("dwTypeData", wintypes.LPWSTR),
        ("cch", wintypes.UINT),
        ("hbmpItem", wintypes.HBITMAP),
    ]


user32.GetMenuItemInfoW.argtypes = [
    wintypes.HMENU, wintypes.UINT, ctypes.c_bool, ctypes.POINTER(MENUITEMINFOW),
]
user32.GetMenuItemInfoW.restype = wintypes.BOOL
user32.GetMenuItemCount.argtypes = [wintypes.HMENU]
user32.GetMenuItemCount.restype = ctypes.c_int
user32.GetMenu.argtypes = [wintypes.HWND]
user32.GetMenu.restype = wintypes.HMENU
user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetClassNameW.restype = ctypes.c_int
user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetWindowTextW.restype = ctypes.c_int
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.IsWindowVisible.restype = wintypes.BOOL
user32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.SendMessageW.restype = wintypes.LPARAM
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.PostMessageW.restype = wintypes.BOOL

ENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


def windows_of(pid: int) -> list[tuple[int, str, str, bool]]:
    found: list[tuple[int, str, str, bool]] = []

    def visit(window, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == pid:
            text = ctypes.create_unicode_buffer(512)
            user32.GetWindowTextW(window, text, 512)
            name = ctypes.create_unicode_buffer(256)
            user32.GetClassNameW(window, name, 256)
            found.append((window, name.value, text.value, bool(user32.IsWindowVisible(window))))
        return True

    user32.EnumWindows(ENUMPROC(visit), 0)
    return found


def item_of(menu: int, place: int):
    info = MENUITEMINFOW()
    info.cbSize = ctypes.sizeof(MENUITEMINFOW)
    info.fMask = MIIM_STRING | MIIM_ID
    buffer = ctypes.create_unicode_buffer(512)
    info.dwTypeData = ctypes.cast(buffer, wintypes.LPWSTR)
    info.cch = 511
    if not user32.GetMenuItemInfoW(menu, place, True, ctypes.byref(info)):
        return None
    return buffer.value, int(info.wID)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--runtime", default="tree")
    parser.add_argument("--script", default="probe-show.ahk")
    parser.add_argument("--wait", type=float, default=20.0)
    parser.add_argument("--click", type=int, default=1)
    args = parser.parse_args()

    runtimes = {
        "tree": [str(REPO / "target" / "release" / "ahk.exe"), "--dialect=v1"],
        "ahkh": [str(REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe")],
        "v1": [
            str(Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"),
            "/ErrorStdOut",
        ],
    }
    script = WORK / args.script
    command = runtimes[args.runtime] + [str(script)]

    answer = WORK / "show-answer.txt"
    if answer.exists():
        answer.unlink()

    print("the runtime: %s" % args.runtime)
    process = subprocess.Popen(
        command, cwd=str(WORK), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        popup = 0
        owner = 0
        deadline = time.time() + args.wait
        while time.time() < deadline and not popup:
            if process.poll() is not None:
                print("the script ended before the menu appeared")
                break
            for held, name, text, visible in windows_of(process.pid):
                if name == "#32768":
                    popup = held
                elif visible:
                    owner = held
            time.sleep(0.2)

        if not popup:
            print("the menu of the machine did not appear")
            for held, name, text, visible in windows_of(process.pid):
                print("  0x%X class=%r visible=%s title=%r" % (held, name, visible, text))
            return 1

        # The popup of a menu is not the menu of a window: the message
        # MN_GETHMENU asks the window of the menu for the menu of it.
        menu = 0
        for held, name, text, visible in windows_of(process.pid):
            if name != "#32768":
                continue
            found = user32.SendMessageW(held, MN_GETHMENU, 0, 0)
            count = user32.GetMenuItemCount(found) if found else 0
            print("the window of a menu 0x%X holds the menu 0x%X with %s items"
                  % (held, found or 0, count))
            if count > 0 and not menu:
                popup = held
                menu = found
        if not menu:
            menu = user32.GetMenu(popup)
        print("the popup 0x%X has a menu 0x%X" % (popup, menu or 0))
        count = user32.GetMenuItemCount(menu) if menu else 0
        print("the items of the popup: %s" % count)
        for place in range(count):
            print("  [%s] %r" % (place, item_of(menu, place)))

        if menu and 0 <= args.click < count:
            held = item_of(menu, args.click)
            if held:
                print("the click on the item %s: id=%s" % (args.click, held[1]))
                user32.PostMessageW(owner or popup, WM_COMMAND, held[1], 0)
        time.sleep(2.0)
        print("the answer of the script: %r" % (answer.read_text(encoding="utf-8", errors="replace")
                                                if answer.exists() else None))
        return 0
    finally:
        if process.poll() is None:
            process.kill()
        try:
            out, _ = process.communicate(timeout=10)
            if out and out.strip():
                print("--- what the child said ---")
                print(out.strip()[-1200:])
        except Exception:
            pass


if __name__ == "__main__":
    sys.exit(main())

