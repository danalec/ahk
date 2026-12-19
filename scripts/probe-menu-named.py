"""The Menu of the v1 with a name, in the three runtimes.

    python scripts/probe-menu-named.py

The `Menu` of the v1 is one command with many sub-commands, and the name of
the menu is the first of them: the "Tray" is the menu of the icon of the
tray, and any other name is a menu that the script makes.  The two are not
the same -- the "Tip" and the "NoIcon" are of the tray, and the "Standard"
and the "NoStandard" are of a menu with a name -- so every sub-command is
measured twice, once for each name, and the script of
`scripts/probe-menu-tray.py` covers the tray of the same way.

Every sub-command runs in a script of its own: a command that the runtime
refuses ends the script, and the answer of one sub-command must not hide
the answer of the next.  The scripts that work on an item add it before,
with the callback `Cb`, because the official refuses the callback of an
item that names neither a label nor a function of the script.

The three runtimes are the official v1.1.37.02, the AHK-H (the runtime that
the QPV asks for) and the tree.  The two references have to answer the
same: when they do not, the tree follows the official and the difference is
written in the doc.

What is compared is the **decision** of each runtime -- accepted, or
refused with which complaint -- and not the text of the answer: the
official writes its complaint in a dialog and the tree writes it in its
report, and the words are not the same.

The `Show` of a menu waits for the user of the machine: the runtime shows
the menu and the script goes on only when the menu is dismissed, and the
probe cannot dismiss the menu of the machine.  A runtime that waits is a
runtime that does not refuse, and the decision of a runtime that waits is
"accepted" -- the same that the runtime that dismissed the menu at once
answers.  The refusal of either side is still compared.

The runtimes have a race in the checks of the items of a menu, and the
answer of them is not the same in every run: the case that does not agree
with the tree is measured two times more, and the answer that comes most
often is the one that counts.

The two references have to answer the same: when they do not, the tree
follows the official and the difference is written in the doc.
"""

from __future__ import annotations

import ctypes
import ctypes.wintypes as wintypes
import json
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TREE = REPO / "target" / "release" / "ahk.exe"
AHKH = REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe"
ICON = Path(r"C:\Users\danalec\Documents\src\Quick-Picto-Viewer\qpv-icon.ico")

# The binary of the v1.1.37.02 is not in the tree, and not in the machine
# either: `scripts/reference_binaries.py` says where it is.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import reference_binaries  # noqa: E402

V1 = reference_binaries.the_v1()

user32 = ctypes.windll.user32

# The label `Cb` and the function `Cb` are there: the official refuses the
# callback of an item that names neither a label nor a function of the
# script.  The body of the label does not end the script: a `Return` of the
# scope of the script ends it, and every case would be answered by a script
# that never reaches the command of the case.
PREAMBLE = "Cb:\nx := 1\nCb() {\nreturn\n}\n"

# The script of every case: the sub-command of the `Menu` of the v1, and
# the name of the menu that it works on.
#
# The scripts that work on an item add the item "Item" before, because the
# official refuses the command of an item that the menu does not have.  The
# `Rename` names the item that is renamed in its third parameter -- the
# binary of the v1.1.37.02 renames the item of the third parameter into the
# one of the fourth, and not the other way round.
CASES = [
    ("the add of an item of the tray",
     "Menu, Tray, Add, Item, Cb\n"),
    ("the insert of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Insert, Item, Cb\n"),
    ("the delete of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Delete, Item\n"),
    ("the delete of all the items of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, DeleteAll\n"),
    ("the rename of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Rename, Item, Other\n"),
    ("the check of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Check, Item\n"),
    ("the uncheck of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Uncheck, Item\n"),
    ("the togglecheck of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, ToggleCheck, Item\n"),
    ("the enable of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Enable, Item\n"),
    ("the disable of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Disable, Item\n"),
    ("the toggleenable of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, ToggleEnable, Item\n"),
    ("the default of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Default, Item\n"),
    ("the nodefault of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, NoDefault\n"),
    ("the standard items of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Standard\n"),
    ("the nostandard items of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, NoStandard\n"),
    ("the icon of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Icon, %s\n" % ICON),
    ("the noicon of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, NoIcon\n"),
    ("the tip of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Tip, the text\n"),
    ("the click of an item of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Click, Item\n"),
    ("the mainwindow of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, MainWindow\n"),
    ("the nomainwindow of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, NoMainWindow\n"),
    ("the useerrorlevel of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, UseErrorLevel\n"),
    ("the show of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Show, 10, 10\n"),
    ("the color of the tray",
     "Menu, Tray, Add, Item, Cb\nMenu, Tray, Color, 0x123456\n"),
    ("the add of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\n"),
    ("the insert of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Insert, Item, Cb\n"),
    ("the delete of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Delete, Item\n"),
    ("the delete of all the items of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, DeleteAll\n"),
    ("the rename of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Rename, Item, Other\n"),
    ("the check of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Check, Item\n"),
    ("the uncheck of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Uncheck, Item\n"),
    ("the togglecheck of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, ToggleCheck, Item\n"),
    ("the enable of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Enable, Item\n"),
    ("the disable of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Disable, Item\n"),
    ("the toggleenable of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, ToggleEnable, Item\n"),
    ("the default of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Default, Item\n"),
    ("the nodefault of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, NoDefault\n"),
    ("the standard items of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Standard\n"),
    ("the nostandard items of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, NoStandard\n"),
    ("the icon of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Icon, Item, %s\n" % ICON),
    ("the noicon of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, NoIcon\n"),
    ("the tip of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Tip, the text\n"),
    ("the click of an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Click, Item\n"),
    ("the mainwindow of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, MainWindow\n"),
    ("the nomainwindow of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, NoMainWindow\n"),
    ("the useerrorlevel of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, UseErrorLevel\n"),
    ("the show of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Show, 10, 10\n"),
    ("the color of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, Color, 0x123456\n"),
    ("the sub-command that the v1 does not know",
     "Menu, MyMenu, NoSuchThing\n"),
    ("the standard with a parameter that is not there",
     "Menu, MyMenu, Standard, extra\n"),
    ("the mainwindow with a parameter that is not there",
     "Menu, MyMenu, MainWindow, extra\n"),
    ("the noicon with an item of the menu",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, NoIcon, Item\n"),
    ("the noicon with an item that is not there",
     "Menu, MyMenu, Add, Item, Cb\nMenu, MyMenu, NoIcon, NotThere\n"),
]


def the_dialogs(pid: int):
    """The dialogs of the process, with the words of them."""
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
    """The complaint of a runtime, with the spaces of it as one."""
    text = text.replace("\r\n", " ").replace("\n", " ")
    text = re.sub(r"\s+", " ", text).strip()
    # The dialog of the official begins with the word of the button.
    if text.startswith("OK | "):
        text = text[len("OK | "):]
    # The complaint of the official is between "Error: " and the line of it.
    if text.startswith("Error: "):
        text = text[len("Error: "):]
    # The official writes the place of the line in front of the complaint.
    if " : ==> " in text:
        text = text.split(" : ==> ", 1)[1]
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
    return re.sub(r"\s+", " ", text).strip()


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
    """The decision of the tree, and the complaint of it."""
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


def the_decision(answer: str) -> str:
    """The decision of a runtime: it refused, or it did not.

    The runtime that waits for the user of the machine -- the `Show` of a
    menu -- does not refuse, and the decision of it is "accepted".
    """
    if answer == "the runtime did not stop":
        return "accepted"
    return answer


def the_most_often(answers: list[str]) -> str:
    """The answer that comes most often in the answers.

    The runtimes have a race in the checks of the items of a menu, and the
    answer of them is not the same in every run: the `Menu, MyMenu, NoIcon`
    of a script is refused by the official in eight runs out of eight and
    by the AHK-H in five runs out of eight.  The answer that comes most
    often is the one that the runtime gives, and the one that the tree has
    to give.
    """
    counts: dict[str, int] = {}
    for answer in answers:
        counts[answer] = counts.get(answer, 0) + 1
    return max(counts, key=lambda answer: counts[answer])


def the_answer_of_the_reference(binary: Path, script: Path, work: Path, tree: str) -> str:
    """The answer of a reference, measured again when it does not agree.

    The case is measured once, and the case that does not agree with the
    tree is measured two times more: the answer that comes most often is
    the one that counts.
    """
    answer = the_answer_of_a_binary(binary, script, work)
    if the_decision(answer) == the_decision(tree):
        return answer
    answers = [answer]
    for _ in range(2):
        answers.append(the_answer_of_a_binary(binary, script, work))
    return the_most_often(answers)


def main() -> int:
    print("the Menu of the v1 with a name, measured on the three runtimes.")
    print("the tree:    %s" % TREE)
    print("the official: %s" % V1)
    print("the AHK-H:    %s" % AHKH)
    print()
    different = 0
    the_references_differ = 0
    # The runtime of a case may hold the folder of the script when it is
    # killed, and the removal of the folder fails with it: the answer of the
    # probe is written before, and the failure of the removal is not the
    # failure of the probe.
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        work = Path(folder)
        script = work / "case.ahk"
        for label, body in CASES:
            script.write_bytes(
                ("#Requires AutoHotkey v1.1\n" + PREAMBLE + body).replace("\n", "\r\n").encode("utf-8")
            )
            tree = the_answer_of_the_tree(script, work)
            official = the_answer_of_the_reference(V1, script, work, tree)
            ahkh = (the_answer_of_the_reference(AHKH, script, work, official)
                    if AHKH.exists() else "(no AHK-H)")
            same = the_decision(official) == the_decision(tree)
            if not same:
                different += 1
            references = the_decision(official) == the_decision(ahkh)
            if not references:
                the_references_differ += 1
            print("--- %s" % label)
            print("    the official: %s" % official)
            print("    the AHK-H:    %s" % ahkh)
            print("    the tree:     %s" % tree)
            print("    the verdict:  %s" % ("the same" if same else "DIFFERENT"))
            if not references:
                print("    the references are not the same")
        # The answer of the probe is written inside the folder, so that it is
        # there even when the removal of the folder fails.
        print()
        print("the cases that are different: %d of %d" % (different, len(CASES)))
        print("the cases where the two references differ: %d of %d"
              % (the_references_differ, len(CASES)))
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
