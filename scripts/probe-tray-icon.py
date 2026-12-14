"""The icon of the tray of the script, and the menu that it opens.

The v1: the icon of the tray of the script opens the menu of the tray of
the script, and the menu is the one of the `Menu, Tray, Show` -- the ten
standard items and the items of the script.

The probe asks the window of the script the message that the shell sends
when the right button of the mouse clicks the icon, and watches the
machine for the window of the menu that opens. The size of the menu is
the proof that it is the menu of the tray of the script: the menu of the
script has the size 122x28, and the menu of the tray has the size 192x222.
"""

from __future__ import annotations

import ctypes
import ctypes.wintypes as wintypes
import os
import subprocess
import tempfile
import time
from pathlib import Path

REPO = Path(r"C:\Users\danalec\Documents\src\ahk")
TREE = REPO / "target" / "release" / "ahk.exe"

user32 = ctypes.windll.user32

# The class of the window of the script of the tree.
THE_CLASS_OF_THE_SCRIPT = "ahk-rs-script"

# The message that the shell sends to the window of the script when the
# mouse touches the icon of the tray.
THE_TRAY_MESSAGE = 0x0400 + 3

# The message of the right button of the mouse.
WM_RBUTTONUP = 0x0205

# The class of the window of a menu that a popup opens.
THE_CLASS_OF_A_MENU = "#32768"

THE_WAIT = 5.0

SCRIPT = (
    "#Requires AutoHotkey v1.1\n"
    "#Persistent\n"
    "Cb:\n"
    "Menu, Tray, Add, Item, Cb\n"
    "return\n"
)


def the_windows_of_the_class(wanted: str) -> list[tuple[int, int, int, int, int]]:
    """The windows of the machine that are of this class: the process
    that owns them, the place of them and their size."""
    found: list[tuple[int, int, int, int, int]] = []
    EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)

    def the_callback(hwnd, _):
        name = ctypes.create_unicode_buffer(256)
        user32.GetClassNameW(hwnd, name, 256)
        if name.value == wanted:
            pid = wintypes.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            rect = wintypes.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(rect))
            found.append(
                (
                    pid.value,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                )
            )
        return True

    user32.EnumWindows(EnumWindowsProc(the_callback), 0)
    return found


def the_window_of_the_script(pid: int) -> int:
    """The window of the script, the one that the icon of the tray owns."""
    for window in the_windows_of_the_class(THE_CLASS_OF_THE_SCRIPT):
        if window[0] == pid:
            return window[0]
    return 0


def the_handle_of_the_window_of_the_script(pid: int) -> int:
    """The handle of the window of the script."""
    found = 0
    EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)

    def the_callback(hwnd, _):
        nonlocal found
        name = ctypes.create_unicode_buffer(256)
        user32.GetClassNameW(hwnd, name, 256)
        if name.value == THE_CLASS_OF_THE_SCRIPT:
            owner = wintypes.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
            if owner.value == pid:
                found = hwnd
                return False
        return True

    user32.EnumWindows(EnumWindowsProc(the_callback), 0)
    return found


with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    work = Path(folder)
    script = work / "tray.ahk"
    script.write_bytes(SCRIPT.replace("\n", "\r\n").encode("utf-8"))
    process = subprocess.Popen(
        [str(TREE), str(script)], cwd=str(work),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    time.sleep(1.5)
    window = the_handle_of_the_window_of_the_script(process.pid)
    print("the window of the script: %s" % (window,))
    if not window:
        print("the runtime did not make the window of the script")
        process.kill()
        process.communicate(timeout=5)
        raise SystemExit(1)
    # The message of the shell, and the menu of the tray of the script
    # opens in the thread of the script.
    user32.PostMessageW(window, THE_TRAY_MESSAGE, 0, WM_RBUTTONUP)
    showed = None
    deadline = time.time() + THE_WAIT
    while time.time() < deadline:
        for menu in the_windows_of_the_class(THE_CLASS_OF_A_MENU):
            if menu[0] == process.pid:
                showed = menu
                break
        if showed:
            break
        time.sleep(0.05)
    if showed:
        time.sleep(0.25)
        for menu in the_windows_of_the_class(THE_CLASS_OF_A_MENU):
            if menu[0] == process.pid:
                showed = menu
                break
        print("the menu of the icon: at (%d, %d) with the size %dx%d" % (showed[1], showed[2], showed[3], showed[4]))
        if showed[3] == 192 and showed[4] == 222:
            print("the verdict: the menu of the tray of the script (the ten standard items)")
        else:
            print("the verdict: the menu is not the one of the tray of the script")
    else:
        print("the menu of the icon: it did not open")
    process.kill()
    try:
        process.communicate(timeout=5)
    except Exception:
        pass
