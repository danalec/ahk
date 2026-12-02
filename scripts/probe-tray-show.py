"""The `Menu, Tray, Show` of the v1, in the three runtimes.

The show of the menu of the tray is the one command of the tray that
waits for the user, so the probe cannot only read the answer of the
runtime: it has to watch the machine for the window of the menu while
the runtime runs. The window of a menu of the machine is the one of the
class "#32768".

The answer of a runtime has two parts: the shape of it -- does the
runtime show the menu and wait for the user, or does it go on -- and
the place of the menu. The place of the menu is the place that the
script gives, added to the origin of the `CoordMode` of the menu: the
place of the window that is in front of the machine, the place of the
screen, or the place of the client area of that window. The probe reads
the window that is in front before the run, because the runtime takes
the focus of the machine when it shows the menu.
"""

from __future__ import annotations

import ctypes
import ctypes.wintypes as wintypes
import os
import re
import subprocess
import tempfile
import time
from pathlib import Path

REPO = Path(r"C:\Users\danalec\Documents\src\ahk")
TREE = REPO / "target" / "release" / "ahk.exe"
V1 = Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"
AHKH = REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe"

user32 = ctypes.windll.user32

# The window of a menu that the machine shows is the one of this class.
THE_CLASS_OF_A_MENU = "#32768"

# The time that the probe waits for the user of the machine.
THE_WAIT = 5.0

# How far the place of the menu may be from the place that is wanted: the
# window that is in front can move a little while the runtime runs.
THE_TOLERANCE = 4

PREAMBLE = "Cb:\nx := 1\nCb() {\nreturn\n}\n"

# The cases: the body of the script, the origin of the place of the menu
# ("window", "screen" or "client") and the place that the script gives.
CASES = [
    ("the show of the menu of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Show\n", None, None),
    ("the show of the menu of the tray with a place",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Show, 10, 10\n", "window", (10, 10)),
    ("the show of a menu of the script with a place",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Show, 10, 10\n", "window", (10, 10)),
    ("the show of a menu of the script with the place of the screen",
     "CoordMode, Menu, Screen\nMenu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Show, 10, 10\n",
     "screen", (10, 10)),
    ("the show of a menu of the script with the place of the client area",
     "CoordMode, Menu, Client\nMenu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Show, 10, 10\n",
     "client", (10, 10)),
]


class TheAnswer:
    """The answer of a runtime: the shape of it, the place of the menu and
    the size of it."""

    def __init__(self, shape: str, place: tuple[int, int] | None, size: tuple[int, int] | None):
        self.shape = shape
        self.place = place
        self.size = size

    def __str__(self) -> str:
        if self.place is None:
            return self.shape
        return "%s -- the menu at (%d, %d) with the size %dx%d" % (
            self.shape,
            self.place[0],
            self.place[1],
            self.size[0] if self.size else 0,
            self.size[1] if self.size else 0,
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


def the_window_in_front() -> tuple[int, int]:
    """The place of the window that has the focus of the machine."""
    hwnd = user32.GetForegroundWindow()
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    return rect.left, rect.top


def the_client_in_front() -> tuple[int, int]:
    """The place of the client area of the window that has the focus."""
    hwnd = user32.GetForegroundWindow()
    point = wintypes.POINT(0, 0)
    user32.ClientToScreen(hwnd, ctypes.byref(point))
    return point.x, point.y


def the_complaint(text: str) -> str:
    text = text.replace("\r\n", " ").replace("\n", " ")
    text = re.sub(r"\s+", " ", text).strip()
    if text.startswith("OK | "):
        text = text[len("OK | "):]
    if text.startswith("Error: "):
        text = text[len("Error: "):]
    # The official writes the place of the line in front of the complaint.
    if " : ==> " in text:
        text = text.split(" : ==> ", 1)[1]
    if text.startswith("==> "):
        text = text[len("==> "):]
    marker = '"error":'
    if marker in text:
        start = text.index(marker) + len(marker)
        end = text.find('"', start)
        text = text[start:end]
    text = text.replace("\\n", " ").replace("\\t", " ")
    for mark in ("Line#", "--->"):
        if mark in text:
            text = text[: text.index(mark)]
    return re.sub(r"\s+", " ", text).strip()


def the_answer_of_a_process(process: subprocess.Popen) -> TheAnswer:
    """The answer of a runtime that is running."""
    deadline = time.time() + THE_WAIT
    showed = None
    while time.time() < deadline:
        # The window of the menu is looked for before the state of the
        # runtime is read: the user of the machine can dismiss the menu
        # with a click, and the runtime goes on when it happens.
        if showed is None:
            for window in the_windows_of_the_class(THE_CLASS_OF_A_MENU):
                if window[0] == process.pid:
                    showed = window
                    break
        if process.poll() is not None:
            break
        time.sleep(0.05)
    if showed is not None:
        # The window of the menu is made at the place zero and moved to
        # the place that it goes to, so the place is read again after the
        # move.
        time.sleep(0.25)
        for window in the_windows_of_the_class(THE_CLASS_OF_A_MENU):
            if window[0] == process.pid:
                showed = window
                break
        return TheAnswer("shows the menu", (showed[1], showed[2]), (showed[3], showed[4]))
    if process.poll() is not None:
        out = ""
        try:
            out = process.stdout.read() if process.stdout else ""
        except Exception:
            out = ""
        if process.returncode == 0:
            return TheAnswer("accepted and shows nothing", None, None)
        return TheAnswer("refused: " + the_complaint(out or ""), None, None)
    process.kill()
    try:
        process.communicate(timeout=5)
    except Exception:
        pass
    return TheAnswer("the runtime did not stop and showed no menu", None, None)


def the_answer_of_a_binary(binary: Path, script: Path, work: Path) -> TheAnswer:
    process = subprocess.Popen(
        [str(binary), "/ErrorStdOut", str(script)], cwd=str(work),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    return the_answer_of_a_process(process)


def the_answer_of_the_tree(script: Path, work: Path) -> TheAnswer:
    process = subprocess.Popen(
        [str(TREE), str(script)], cwd=str(work),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    return the_answer_of_a_process(process)


def the_place_that_is_wanted(origin: str | None, given: tuple[int, int] | None):
    """The place of the menu that the rule of the v1 says."""
    if origin is None or given is None:
        return None
    if origin == "screen":
        return given
    if origin == "client":
        x, y = the_client_in_front()
        return (x + given[0], y + given[1])
    x, y = the_window_in_front()
    return (x + given[0], y + given[1])


def the_same_place(one, other) -> bool:
    if one is None or other is None:
        return True
    return abs(one[0] - other[0]) <= THE_TOLERANCE and abs(one[1] - other[1]) <= THE_TOLERANCE


def the_same_size(one, other) -> bool:
    """The size of the menu is the size of the items of it: the menu of the
    tray of the v1 has the standard items and the one of the tree has them
    too."""
    if one is None or other is None:
        return True
    return abs(one[0] - other[0]) <= THE_TOLERANCE and abs(one[1] - other[1]) <= THE_TOLERANCE


different = 0
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
    work = Path(folder)
    script = work / "case.ahk"
    for label, body, origin, given in CASES:
        script.write_bytes(
            ("#Requires AutoHotkey v1.1\n" + PREAMBLE + body).replace("\n", "\r\n").encode("utf-8")
        )
        print("--- %s" % label)
        # The window that is in front is read before every runtime: the
        # runtime takes the focus of the machine when it shows the menu,
        # and the user of the machine can change the window that is in
        # front between two runtimes.
        wanted_official = the_place_that_is_wanted(origin, given)
        official = the_answer_of_a_binary(V1, script, work)
        wanted_ahkh = the_place_that_is_wanted(origin, given)
        ahkh = (
            the_answer_of_a_binary(AHKH, script, work)
            if AHKH.exists()
            else TheAnswer("(no AHK-H)", None, None)
        )
        wanted_tree = the_place_that_is_wanted(origin, given)
        tree = the_answer_of_the_tree(script, work)
        same = official.shape == tree.shape
        if not same:
            different += 1
        verdict = "the same" if same else "DIFFERENT"
        if same and not the_same_place(official.place, wanted_official):
            verdict = "the same, the place of the official is not the one that is wanted"
        if same and not the_same_place(tree.place, wanted_tree):
            verdict = "the same, the place of the tree is not the one that is wanted"
        if same and not the_same_size(official.size, tree.size):
            verdict = "the same, the size of the menu is not the one that is wanted"
        print("    the place that is wanted: %s" % (wanted_official,))
        print("    the official: %s" % official)
        print("    the AHK-H:    %s" % ahkh)
        print("    the tree:     %s" % tree)
        print("    the verdict:  %s" % verdict)
print()
print("the cases that are different: %d of %d" % (different, len(CASES)))
