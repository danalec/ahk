"""The Menu of the Tray of the v1, in the three runtimes.

Every sub-command of the tray of the v1, one script for each.
"""

from __future__ import annotations

import ctypes
import ctypes.wintypes as wintypes
import json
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
ICON = Path(r"C:\Users\danalec\Documents\src\Quick-Picto-Viewer\qpv-icon.ico")

user32 = ctypes.windll.user32

PREAMBLE = "Cb:\nx := 1\nCb() {\nreturn\n}\n"

CASES = [
    ("the icon of a file that is not there",
     "Menu, Tray, Icon, C:\\does-not-exist\\fake.ico\n"),
    ("the icon of a file that is there",
     "Menu, Tray, Icon, %s\n" % ICON),
    ("the icon without a file",
     "Menu, Tray, Icon\n"),
    ("the noicon of the tray",
     "Menu, Tray, NoIcon\n"),
    ("the tip of the tray",
     "Menu, Tray, Tip, the text\n"),
    ("the tip without a text",
     "Menu, Tray, Tip\n"),
    ("the item of the tray",
     "Menu, Tray, Add, Item, Cb\n"),
    ("the item of the tray without a callback",
     "Menu, Tray, Add, Item\n"),
    ("the insert of an item of the tray",
     "Menu, Tray, Insert, Item, Cb\n"),
    ("the check of an item that is not there",
     "Menu, Tray, Check, NotThere\n"),
    ("the delete of an item that is not there",
     "Menu, Tray, Delete, NotThere\n"),
    ("the rename of an item that is not there",
     "Menu, Tray, Rename, Other, NotThere\n"),
    ("the delete of the tray",
     "Menu, Tray, Delete\n"),
    ("the delete of all the items of the tray",
     "Menu, Tray, DeleteAll\n"),
    ("the default of the tray",
     "Menu, Tray, Default\n"),
    ("the nodefault of the tray",
     "Menu, Tray, NoDefault\n"),
    ("the standard items of the tray",
     "Menu, Tray, Standard\n"),
    ("the nostandard items of the tray",
     "Menu, Tray, NoStandard\n"),
    ("the click of an item of the tray",
     "Menu, Tray, Click, NotThere\n"),
    ("the mainwindow of the tray",
     "Menu, Tray, MainWindow\n"),
    ("the useerrorlevel of the tray",
     "Menu, Tray, UseErrorLevel\n"),
    ("the show of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Show, 10, 10\n"),
    ("the color of the tray",
     "Menu, Tray, Color, 0x123456\n"),
    ("the sub-command that the v1 does not know",
     "Menu, Tray, NoSuchThing\n"),
]


def the_dialogs(pid: int):
    found = []
    EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)

    def the_callback(hwnd, _):
        name = ctypes.create_unicode_buffer(256)
        user32.GetClassNameW(hwnd, name, 256)
        if name.value == "#32770":
            owner = wintypes.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
            if owner.value != pid:
                return True
            texts = []
            EnumChildProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)

            def the_child(child, _):
                text = ctypes.create_unicode_buffer(2048)
                user32.GetWindowTextW(child, text, 2048)
                if text.value:
                    texts.append(text.value)
                return True

            user32.EnumChildWindows(hwnd, EnumChildProc(the_child), 0)
            found.append(" | ".join(texts))
        return True

    user32.EnumWindows(EnumWindowsProc(the_callback), 0)
    return found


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


def the_answer_of_a_binary(binary: Path, script: Path, work: Path) -> str:
    process = subprocess.Popen(
        [str(binary), "/ErrorStdOut", str(script)], cwd=str(work),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        out, _ = process.communicate(timeout=8)
    except subprocess.TimeoutExpired:
        time.sleep(0.6)
        dialogs = the_dialogs(process.pid)
        process.kill()
        process.communicate()
        if dialogs:
            return "refused: " + the_complaint(dialogs[0])
        return "the runtime did not stop"
    if process.returncode == 0:
        return "accepted"
    return "refused: " + the_complaint(out or "")


def the_answer_of_the_tree(script: Path, work: Path) -> str:
    # The `Menu, Tray, Show` shows the menu of the tray and waits for the
    # user of the machine, and the tree waits the same way: the run of the
    # tree has a time, like the one of the official.
    process = subprocess.Popen(
        [str(TREE), str(script)], cwd=str(work),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        out, _ = process.communicate(timeout=8)
    except subprocess.TimeoutExpired:
        time.sleep(0.6)
        dialogs = the_dialogs(process.pid)
        process.kill()
        process.communicate()
        if dialogs:
            return "refused: " + the_complaint(dialogs[0])
        return "the runtime did not stop"
    for line in out.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            report = json.loads(line)
        except ValueError:
            continue
        if report.get("ok"):
            return "accepted"
        error = report.get("error")
        if error:
            return "refused: " + the_complaint(error)
    return "the tree said nothing about it: " + out.strip()[:200]


different = 0
with tempfile.TemporaryDirectory() as folder:
    work = Path(folder)
    script = work / "case.ahk"
    for label, body in CASES:
        script.write_bytes(
            ("#Requires AutoHotkey v1.1\n" + PREAMBLE + body).replace("\n", "\r\n").encode("utf-8")
        )
        official = the_answer_of_a_binary(V1, script, work)
        ahkh = the_answer_of_a_binary(AHKH, script, work) if AHKH.exists() else "(no AHK-H)"
        tree = the_answer_of_the_tree(script, work)
        same = official == tree
        if not same:
            different += 1
        print("--- %s" % label)
        print("    the official: %s" % official)
        print("    the AHK-H:    %s" % ahkh)
        print("    the tree:     %s" % tree)
        print("    the verdict:  %s" % ("the same" if same else "DIFFERENT"))
print()
print("the cases that are different: %d of %d" % (different, len(CASES)))
