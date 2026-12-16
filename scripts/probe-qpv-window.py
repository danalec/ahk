"""Start the script of QPV and print the title of its window.

    python scripts/probe-qpv-window.py --runtime tree

The script of QPV writes the name of the file that it opened in the title
of its window: the title says whether the arguments of the script were
taken.
"""

from __future__ import annotations

import argparse
import ctypes
import ctypes.wintypes as wintypes
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
RUN = REPO / "target" / "tmp" / "qpv-run"

user32 = ctypes.WinDLL("user32", use_last_error=True)
ENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

user32.GetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetWindowTextW.restype = ctypes.c_int
user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.GetClassNameW.restype = ctypes.c_int
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.IsWindowVisible.restype = wintypes.BOOL


def windows_of(pid: int):
    found = []

    def visit(window, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == pid:
            text = ctypes.create_unicode_buffer(512)
            user32.GetWindowTextW(window, text, 512)
            name = ctypes.create_unicode_buffer(256)
            user32.GetClassNameW(window, name, 256)
            found.append((name.value, text.value, bool(user32.IsWindowVisible(window))))
        return True

    user32.EnumWindows(ENUMPROC(visit), 0)
    return found


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--runtime", default="tree")
    parser.add_argument("--wait", type=float, default=25.0)
    args = parser.parse_args()

    runtimes = {
        "tree": [str(REPO / "target" / "release" / "ahk.exe"), "--dialect=v1"],
        "ahkh": [str(REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe")],
    }
    image = RUN / "resources" / "brush-texture-1.png"
    command = runtimes[args.runtime] + [str(RUN / "quick-picto-viewer.ahk"), str(image)]

    process = subprocess.Popen(command, cwd=str(RUN), stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, text=True)
    try:
        time.sleep(args.wait)
        for name, text, visible in windows_of(process.pid):
            print("  class=%r visible=%s title=%r" % (name, visible, text))
    finally:
        if process.poll() is None:
            process.kill()
    return 0


if __name__ == "__main__":
    sys.exit(main())
