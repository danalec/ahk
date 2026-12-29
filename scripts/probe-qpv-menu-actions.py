"""Measure the actions of the Menu command of the v1, one script for each.

    python scripts/probe-qpv-menu-actions.py

QPV builds every menu through `kMenu()`, which writes the action of the menu
in the second parameter of the command `Menu`:

    Menu, % mena, % actu, % zLabelu

The actions that QPV uses are the "Add", the "Uncheck", the "Check", the
"Disable", the "Enable" and the "Rename", and the `kMenu()` of the QPV turns
the "AddSeparator" into a `Menu, % mena, Add` (the separator of the v1) and
the "Add/Uncheck" into an "Add" and an "Uncheck".

The tree has to refuse exactly the same lines that the official refuses: a
runtime that accepts more than the official is a runtime that runs scripts
that the official stops.  Every action runs in a script of its own, because
a command that the runtime refuses ends the script, and the answer of one
action must not hide the answer of the next.

The three runtimes are the official v1.1.37.02, the AHK-H (the runtime that
the QPV asks for) and the tree.  The two references have to answer the same:
when they do not, the tree follows the official and the difference is
written in the doc.

What is compared is the **decision** of each runtime -- accepted, or
refused with which complaint -- and not the text of the answer: the
official writes its complaint in a dialog and the tree writes it in its
report, and the words are not the same.
"""

from __future__ import annotations

import ctypes
import ctypes.wintypes as wintypes
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TREE = REPO / "target" / "release" / "ahk.exe"
V1 = Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"
AHKH = REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe"

user32 = ctypes.windll.user32

# The script of every case.  The label `Cb` and the function `Cb` are there:
# the official refuses the callback of an item that names neither a label
# nor a function of the script.
CASES = [
    ("the add", "Menu, M, Add, &Item, Cb\n"),
    ("the add of the item that is there", "Menu, M, Add, &Item, Cb\nMenu, M, Add, &Item, Cb\n"),
    ("the add without a callback", "Menu, M, Add, &Item\n"),
    ("the add with a callback that is not there", "Menu, M, Add, &Item, NoSuchThing\n"),
    ("the add with a submenu that is not there", "Menu, M, Add, &Item, :Sub\n"),
    ("the add with a submenu that is there",
     "Menu, Sub, Add, &Other, Cb\nMenu, M, Add, &Item, :Sub\n"),
    ("the separator", "Menu, M, Add\n"),
    ("the insert of an item that is not there", "Menu, M, Add, First, Cb\nMenu, M, Insert, Second, Cb\n"),
    ("the insert of an item that is there", "Menu, M, Add, First, Cb\nMenu, M, Insert, First, Cb\n"),
    ("the check of an item that is not there", "Menu, M, Add, First, Cb\nMenu, M, Check, NotThere\n"),
    ("the uncheck of an item that is not there", "Menu, M, Add, First, Cb\nMenu, M, Uncheck, NotThere\n"),
    ("the enable of an item that is not there", "Menu, M, Add, First, Cb\nMenu, M, Enable, NotThere\n"),
    ("the disable of an item that is not there", "Menu, M, Add, First, Cb\nMenu, M, Disable, NotThere\n"),
    ("the rename of an item that is not there", "Menu, M, Add, First, Cb\nMenu, M, Rename, Other, NotThere\n"),
    ("the delete of an item that is not there", "Menu, M, Add, First, Cb\nMenu, M, Delete, NotThere\n"),
    ("the delete of the menu", "Menu, M, Add, First, Cb\nMenu, M, Delete\n"),
    ("the delete of all the items", "Menu, M, Add, First, Cb\nMenu, M, DeleteAll\n"),
    ("the delete of all the items of an empty menu", "Menu, M, DeleteAll\n"),
    ("the check of an item of a menu that is not there", "Menu, M, Check, NotThere\n"),
    ("the add of an item of a menu that is not there", "Menu, M, Add, &Item, Cb\n"),
]

# The label `Cb` and the function `Cb` are there: the official refuses the
# callback of an item that names neither a label nor a function of the
# script.  The body of the label does not end the script: a `Return` of the
# scope of the script ends it, and every case would be answered by a script
# that never reaches the command of the case.
PREAMBLE = "Cb:\nx := 1\nCb() {\nreturn\n}\n"


def the_dialogs():
    """The dialogs of the machine, with the words of them."""
    found = []
    EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)

    def the_callback(hwnd, _):
        name = ctypes.create_unicode_buffer(256)
        user32.GetClassNameW(hwnd, name, 256)
        if name.value == "#32770":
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
    """The complaint of a runtime, with the spaces of it as one."""
    text = text.replace("\r\n", " ").replace("\n", " ")
    text = re.sub(r"\s+", " ", text).strip()
    # The dialog of the official begins with the word of the button.
    if text.startswith("OK | "):
        text = text[len("OK | "):]
    # The complaint of the official is between "Error: " and the line of it.
    if text.startswith("Error: "):
        text = text[len("Error: "):]
    # The stdout of the official is "==> <complaint>".
    if text.startswith("==> "):
        text = text[len("==> "):]
    # The tree writes the report in JSON: the complaint is the "error".
    marker = '"error":'
    if marker in text:
        start = text.index(marker) + len(marker)
        end = text.find('"', start)
        text = text[start:end]
    text = text.replace("\\n", " ").replace("\\t", " ")
    # The complaint ends where the line of the script begins.
    for mark in ("Line#", "--->"):
        if mark in text:
            text = text[: text.index(mark)]
    text = re.sub(r"\s+", " ", text).strip()
    return text


def the_answer_of_a_binary(binary: Path, script: Path, work: Path) -> str:
    """The decision of the official or of the AHK-H."""
    process = subprocess.Popen(
        [str(binary), "/ErrorStdOut", str(script)], cwd=str(work),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        out, _ = process.communicate(timeout=8)
    except subprocess.TimeoutExpired:
        # The refusal of the official is a dialog, and the dialog waits.
        time.sleep(0.6)
        dialogs = the_dialogs()
        process.kill()
        process.communicate()
        if dialogs:
            return "refused: " + the_complaint(dialogs[0])
        return "the runtime did not stop"
    if process.returncode == 0:
        return "accepted"
    return "refused: " + the_complaint(out or "")


def the_answer_of_the_tree(script: Path, work: Path) -> str:
    """The decision of the tree, and the complaint of it."""
    process = subprocess.run(
        [str(TREE), str(script)], cwd=str(work), capture_output=True, text=True,
    )
    out = (process.stdout or "") + (process.stderr or "")
    # The report of the tree is a line of JSON: the "ok" of it is the "ok"
    # of the run, and not the "ok" of a step of it.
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


def main() -> int:
    print("the actions of the Menu command, measured on the three runtimes.")
    print("the tree:    %s" % TREE)
    print("the official: %s" % V1)
    print("the AHK-H:    %s" % AHKH)
    print()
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
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
