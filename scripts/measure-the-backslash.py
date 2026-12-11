r"""The backslash of the v1 and of the v2, measured on the binary and on the tree.

    python scripts/measure-the-backslash.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, item 25) closed the
backslash of the v1: the backslash is a letter of a name of the v1, and it is
an illegal character in an expression where it is not a name.

The item 37 is the backslash of the v2: the v2 has its own rule, and the
tree does not follow it yet.  The rule of the v2 is measured here, side by
side with the tree: the backslash is not a letter of a name, and it is an
illegal character in an expression.  The line that begins with a name and
that carries the backslash is a line that holds no action, and the target of
an assignment that carries it is a line that holds no action too -- the item
that is the target of the v2 is an expression, and the complaint of the
backslash is the one of the expression.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run that reaches the runtime of the official hangs: the v1 opens a dialog of
the machine for an error of the runtime, and the script kills it.  The script
says `TIMEOUT` for such a run, and the verdict of it is not known.

The two streams of the official are read, and the bytes are compared: the
official writes the refusal to the standard error, and the text of it may
carry a backspace.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from datetime import date
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TREE = REPO / "target" / "release" / "ahk.exe"
V1 = Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"
V2 = Path(r"C:\Users\danalec\Documents\src\ahk-v2-headless\bin\AutoHotkey64.exe")

# The cases: a label, the dialect, and the body of the script.
CASES = [
    ("the backslash in the name of an assignment", "v1", "A\\B := 1\n"),
    ("the backslash in an expression", "v1", "x := a\\b\n"),
    ("the backslash at the start of an expression", "v1", "x := \\b\n"),
    ("the backslash at the end of the name of an assignment", "v1", "A\\ := 1\n"),
    ("the backslash at the start of the name of an assignment", "v1", "\\A := 1\n"),
    ("the backslash twice in the name of an assignment", "v1", "A\\B\\C := 1\n"),
    ("the backslash twice in an expression", "v1", "x := a\\b\\c\n"),
    ("the backslash in the name of a legacy assignment", "v1", "A\\B = 1\n"),
    ("the quote in the name of a legacy assignment", "v1", "a\"b\" = 5\n"),
    ("the backslash in the name that the script builds", "v1", "a\\b% := 1\n"),
    ("the quote in the name that the script builds", "v1", "a\"b% := 1\n"),
    ("the percent sign of the target of an assignment", "v1", "a% := 1\n"),
    ("the percent sign of the target of an assignment with a number", "v1", "a%5 := 1\n"),
    ("the percent sign of the name that the script builds", "v1", "a%b% := 1\n"),
    ("the quote in the name of the target of an assignment", "v1", "a\"b := 1\n"),
    ("the backslash in the name that the script builds in an expression", "v1", "x := %a\\b%\n"),
    ("the backslash in the name of a command", "v1", "MsgBox, A\\B\n"),
    ("the backslash in the name of a command that builds it", "v1", "MsgBox, %a\\b%\n"),
    ("the backslash in the name of a function", "v1", "f\\g() {\n}\n"),
    ("the backslash in the call of a function", "v1", "f\\g(1)\n"),
    ("the backslash in the call of a function in an expression", "v1", "x := f\\g(1)\n"),
    ("the backslash in a comparison", "v1", "if (a\\b = 1)\n"),
    ("the quote in a comparison", "v1", "if (a\"b\")\n"),
    ("the backslash in the condition of a while", "v1", "while (a\\b = 1)\n"),
    ("the quote in the condition of a while", "v1", "while (a\"b\")\n"),
    ("the backslash in the name of the legacy condition", "v1", "if a\\b = 1\n"),
    ("the quote in the name of the legacy condition", "v1", "if a\"b\" = 1\n"),
    ("the backslash in the name of the legacy form", "v1", "if a\\b in c\n"),
    ("the failure of the condition as an expression", "v1", "if := 5\n"),
    ("the failure of the condition as an expression with a number", "v1", "if 1 := 5\n"),
    ("the backslash in the index of an array", "v1", "x := a[1\\2]\n"),
    ("the backslash in a name of an expression", "v1", "x := A\\B\n"),
    ("the backslash and a point", "v1", "x := a\\b.c\n"),
    ("the backslash after a text", "v1", 'x := "a"\\b\n'),
    ("the backslash in the tail of a list", "v1", "x := 1, A\\B\n"),
    ("the backslash in the target of a member", "v1", "a\\b.Prop := 5\n"),
    ("the backslash alone on a line", "v1", "A\\B\n"),
    ("the backslash in a label", "v1", "A\\B:\n"),
    ("the backslash in the name of a directive", "v1", "#Incl\\ude\n"),
    ("the backslash in the target of an assignment of the v2", "v2", "A\\B := 1\n"),
    ("the backslash in an expression of the v2", "v2", "x := a\\b\n"),
    # -- the family of the backslash of the v2. -----------------------------
    ("the backslash in a name of the v2", "v2", "A\\B\n"),
    ("the backslash in a call of the v2", "v2", "A\\B()\n"),
    ("the backslash in the target of an assignment of the v2 with a value", "v2", "A\\B := 1 + 2\n"),
    ("the backslash in the target of a member of the v2", "v2", "A.B\\C := 1\n"),
    ("the backslash in the target of an item of the v2", "v2", "A[1]\\B := 1\n"),
    ("the backslash in the target of an assignment of the v2 with a percent sign", "v2", "a\\b% := 1\n"),
    ("the backslash at the start of a statement of the v2", "v2", "\\x := 1\n"),
    ("the backslash alone on a line of the v2", "v2", "\\\n"),
    ("the backslash at the start of an expression of the v2", "v2", "x := \\\n"),
    ("the backslash in a name of an expression of the v2", "v2", "x := A\\B\n"),
    ("the backslash in a number of the v2", "v2", "x := 1\\2\n"),
    ("the backslash in an expression with a value of the v2", "v2", "x := a\\b + 1\n"),
    ("the backslash in the name that the script builds of the v2", "v2", "x := %a\\b%\n"),
    ("the backslash in the name that the script builds of the v2 with a value", "v2", "x := %a\\b% + 1\n"),
    ("the backslash in a group of the v2", "v2", "x := (a\\b)\n"),
    ("the backslash in an item of the v2", "v2", "x := [a\\b]\n"),
    ("the backslash in a call of the v2 with the parenthesis", "v2", "f(a\\b)\n"),
    ("the backslash in the member of the v2", "v2", "x := a.b\\c\n"),
    ("the backslash in the condition of the v2", "v2", "if a\\b\n"),
    ("the backslash in the condition of the v2 with the parenthesis", "v2", "if (a\\b)\n"),
    ("the backslash in the condition of the v2 with a comparison", "v2", "if (a\\b = 1)\n"),
    ("the backslash in the condition of the while of the v2", "v2", "while (a\\b)\n"),
    ("the backslash in the parameter of a command of the v2", "v2", "MsgBox, a\\b\n"),
    ("the backslash in the parameter of a command of the v2 with a file", "v2", "FileAppend, a\\b, *\n"),
    ("the backslash in the target of the v2", "v2", "A.B := \\C\n"),
    ("the backslash in the value of the v2", "v2", "x := A\\B\n"),
    # -- the neighbours of the backslash of the v2. --------------------------
    ("the backslash in a text of the v2", "v2", 'x := "a\\b"\n'),
    ("the backslash in a text of a command of the v2", "v2", "MsgBox, C:\\x\n"),
]


def run_official(binary, body, work, timeout=8):
    """The refusal of the official, without the file and the line in front."""
    script = work / "case.ahk"
    script.write_bytes(body.replace("\n", "\r\n").encode("utf-8"))
    process = subprocess.Popen(
        [str(binary), "/ErrorStdOut", str(script)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    try:
        out, err = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        process.communicate()
        return "TIMEOUT", None
    # The official writes the refusal to the standard error, and the text of
    # it may carry a backspace: the bytes are the answer.
    raw = (out or b"") + (err or b"")
    marker = b"==> "
    at = raw.find(marker)
    if at < 0:
        return None, None
    text = raw[at + len(marker):].rstrip(b"\r\n")
    line = None
    found = re.search(rb"\((\d+)\)\s*:\s*==>\s?", raw[: at + len(marker)])
    if found:
        line = int(found.group(1))
    return text.decode("utf-8", "replace"), line


def run_tree(body, work, dialect="v2"):
    """The refusal of the tree, and the line it names."""
    script = work / "case.ahk"
    script.write_bytes(body.replace("\n", "\r\n").encode("utf-8"))
    try:
        process = subprocess.run(
            [str(TREE), "--dialect=%s" % dialect, str(script)],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=20,
        )
    except subprocess.TimeoutExpired:
        return "TIMEOUT", None
    raw = (process.stdout or "") + (process.stderr or "")
    try:
        report = json.loads(raw)
    except json.JSONDecodeError:
        return raw.strip(), None
    return report.get("error"), report.get("error_line")


def compare(label, official, official_line, tree, tree_line):
    """The two answers side by side, and the verdict."""
    print("--- %s" % label)
    print("    the official: %s   (line %s)" % (official, official_line))
    print("    the tree:    %s   (line %s)" % (tree, tree_line))
    same = official == tree and official_line == tree_line
    print("    the verdict: %s" % ("the same" if same else "DIFFERENT"))
    return same


def main():
    print("The backslash of the v1 and of the v2, measured on %s." % date.today().isoformat())
    for label, path in (("the v1", V1), ("the v2", V2), ("the tree", TREE)):
        print("    %s: %s (%s)" % (label, path, "here" if path.exists() else "MISSING"))
    different = 0
    unknown = 0
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        for label, dialect, body in CASES:
            binary = V1 if dialect == "v1" else V2
            official, official_line = run_official(binary, body, work)
            tree, tree_line = run_tree(body, work, dialect)
            if official == "TIMEOUT" or tree == "TIMEOUT":
                unknown += 1
                continue
            if not compare(label, official, official_line, tree, tree_line):
                different += 1
    print("the cases that are different: %d" % different)
    print("the cases that are not known: %d" % unknown)
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
