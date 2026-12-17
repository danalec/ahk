"""Open the menu of the recent files of QPV and look at it.

    python scripts/probe-qpv-recents.py --runtime tree
    python scripts/probe-qpv-recents.py --runtime ahkh
    python scripts/probe-qpv-recents.py --runtime v1

The script of QPV builds the menu of the recent files in `createMenuOpenRecents()`,
and the bar of the menu of the window opens it.  This probe starts the script
of QPV, waits for the window of it, opens the dropdown of the bar that holds
the recent files, and prints the items of it.

The runtime of QPV is the AHK-H (the AHK-L of the author of QPV): it is the
one that the script of QPV asks for, and the one that the answer of the tree
has to match.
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
QPV = Path(r"C:\Users\danalec\Documents\src\Quick-Picto-Viewer")

user32 = ctypes.WinDLL("user32", use_last_error=True)

MIIM_ID = 0x00000002
MIIM_SUBMENU = 0x00000004
MIIM_STRING = 0x00000040
WM_COMMAND = 0x0111
WM_INITMENUPOPUP = 0x0117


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
    info.fMask = MIIM_STRING | MIIM_ID | MIIM_SUBMENU
    buffer = ctypes.create_unicode_buffer(512)
    info.dwTypeData = ctypes.cast(buffer, wintypes.LPWSTR)
    info.cch = 511
    if not user32.GetMenuItemInfoW(menu, place, True, ctypes.byref(info)):
        return None
    return buffer.value, int(info.wID), int(info.hSubMenu or 0)


def the_items_of(menu: int) -> list[tuple[str, int, int]]:
    out = []
    for place in range(max(user32.GetMenuItemCount(menu), 0)):
        held = item_of(menu, place)
        if held is not None:
            out.append(held)
    return out


def the_tree_is_printed(menu: int, depth: int) -> None:
    """The items of a menu and of the menus that they open."""
    for text, number, child in the_items_of(menu):
        print("%s%r id=%s" % ("  " * depth, text, number))
        if child and depth < 3:
            the_tree_is_printed(child, depth + 1)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--runtime", default="tree")
    parser.add_argument("--dir", default="target/tmp/qpv-run")
    parser.add_argument("--script", default="quick-picto-viewer.ahk")
    parser.add_argument("--wait", type=float, default=60.0)
    parser.add_argument("--dialect", default="")
    args = parser.parse_args()

    runtimes = {
        "tree": [str(REPO / "target" / "release" / "ahk.exe")],
        "ahkh": [str(REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe")],
        "v1": [
            str(Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"),
            "/ErrorStdOut",
        ],
    }
    command = runtimes[args.runtime]
    if args.dialect:
        command = command + [f"--dialect={args.dialect}"]

    work = REPO / args.dir
    script = work / args.script
    command = command + [str(script)]

    print("the runtime: %s" % args.runtime)
    print("the script:  %s" % script)
    process = subprocess.Popen(
        command, cwd=str(work), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        window = 0
        hidden = 0
        deadline = time.time() + args.wait
        while time.time() < deadline and not window:
            if process.poll() is not None:
                print("the script ended before the window appeared")
                break
            for held, name, text, visible in windows_of(process.pid):
                bar = user32.GetMenu(held)
                if bar and user32.GetMenuItemCount(bar) > 0:
                    window = held
                    if not visible:
                        hidden = held
                elif not visible and name in ("AutoHotkey", "ahk-rs-script"):
                    hidden = held
            time.sleep(0.3)

        print("the windows of the script:")
        for held, name, text, visible in windows_of(process.pid):
            bar = user32.GetMenu(held)
            print(
                "  0x%X class=%r visible=%s title=%r menu=0x%X items=%s"
                % (held, name, visible, text, bar or 0,
                   user32.GetMenuItemCount(bar) if bar else 0)
            )

        if not window:
            print("no window with a bar of a menu")
            return 1

        bar = user32.GetMenu(window)
        print("--- the bar of the window")
        for text, number, child in the_items_of(bar):
            print("  %r id=%s submenu=0x%X" % (text, number, child))

        print("--- the tree of the menus")
        the_tree_is_printed(bar, 1)
        return 0
    finally:
        if process.poll() is None:
            process.kill()
        try:
            out, _ = process.communicate(timeout=10)
            if out and out.strip():
                print("--- what the child said (the last 1500 characters) ---")
                print(out.strip()[-1500:])
        except Exception:
            pass


if __name__ == "__main__":
    sys.exit(main())
