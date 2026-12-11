r"""The backtick of the v1, on the binary and on the tree.

    python scripts/measure-the-backtick.py

The gaps report (`docs/ahk-gaps-report.md`, section 3) closes the semicolon of
the line of an `if` (the item 30) and names the backtick of the tail of the
same `if` as the gap that is left of the family:

- the name of the tail of the `if` of the v1 is a name of a variable, and the
  escape that it carries is expanded before the name is looked at: the
  `if (1) a`b` is refused by the official with "The following variable name
  contains an illegal character:" and the name that the escape made;
- the backtick is the escape character of the v2 as well, and the name of the
  v2 is the name that the escape made: the `x := a`b` is the name "ab".

This script measures the cases and their neighbours on the reference binaries
(the v1.1.37.02 and the v2.0.33, the headless build) and on the tree, side by
side, the way the other `measure-*.py` scripts do.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run that reaches the runtime of the official hangs: the v1 opens a dialog of
the machine for an error of the runtime, and the script kills it.  The script
says `TIMEOUT` for such a run, and the verdict of it is not known.  Every run
happens in the folder of the case, so that a file that a case writes stays
there.

The refusal of the official is written on the standard error of the process,
and the refusal of the tree is the `error` of the report of the tree.  The two
are compared byte by byte, and the text of them is printed as a `repr`, so
that a control character (the backspace of the `` `b `` of the v1) is visible.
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
    # The cases that the item names.
    ("the backtick in the tail of the if", "v1", "if (1) a`b\n"),
    ("the backtick in the legacy condition", "v1", "if a`b = 1\n"),
    ("the backtick in the condition alone", "v1", "if a`b\n"),
    ("the backtick at the end of the tail", "v1", "if (1) a`b`\n"),
    ("the backtick in an expression", "v1", "x := a`b\n"),
    ("the space in the tail of the if", "v1", "if (1) a b\n"),
    # The escapes of the name: the name that the escape made.
    ("the escape that carries a letter", "v1", "if (1) a`c\n"),
    ("the escape that carries the escape", "v1", "if (1) a``b\n"),
    ("the escape that carries a newline", "v1", "if (1) a`n\n"),
    ("the escape that carries a tab", "v1", "if (1) a`t\n"),
    ("the escape that carries a null", "v1", "if (1) a`0\n"),
    ("the escape that carries a quote", "v1", "if (1) a`\"b\n"),
    ("the escape that carries a percent sign", "v1", "if (1) a`%b\n"),
    ("the escape that carries a comma", "v1", "if (1) a`,b\n"),
    ("the escape that carries an operator", "v1", "if (1) a`+b\n"),
    ("the escape that carries a space", "v1", "if (1) a` b\n"),
    ("the escape that carries nothing", "v1", "if (1) a`\n"),
    ("the escape in the middle of the name", "v1", "if (1) a`b`c\n"),
    ("the escape in the tail with a comparison", "v1", "if (1) a`b = 1\n"),
    ("the escape in the legacy condition in a form", "v1", "if a`b in c\n"),
    ("the escape in the legacy condition between", "v1", "if a`b between c, d\n"),
    ("the escape in an expression", "v1", "x := a`b`c\n"),
    ("the escape in the text of a command", "v1", "MsgBox, a`b\n"),
    ("the escape in the parameter of a command", "v1", "FileAppend, a`b, done.txt\n"),
    ("the escape in the parameter of the tail", "v1", "if (1) FileAppend, a`b, *\n"),
    ("the escape in the condition of a while", "v1", "while a`b\n"),
    ("the escape in the text of a quote", "v1", "x := \"a`\"b\"\n"),
    # The parameters of the command of the tail.
    ("the backtick in a parameter of the command of the tail", "v1", "if (1) FileAppend, a`b, *\n"),
    ("the quote in a parameter of the command of the tail", "v1", "if (1) FileAppend, a\"b, *\n"),
    ("the space in a parameter of the command of the tail", "v1", "if (1) FileAppend, a b, *\n"),
    ("the backslash in a parameter of the command of the tail", "v1", "if (1) FileAppend, a\\b, *\n"),
    ("the semicolon in a parameter of the command of the tail", "v1", "if (1) FileAppend, a;b, *\n"),
    ("the letter in a parameter of the command of the tail", "v1", "if (1) FileAppend, a`c, *\n"),
    ("the newline in a parameter of the command of the tail", "v1", "if (1) FileAppend, a`n, *\n"),
    ("the percent in a parameter of the command of the tail", "v1", "if (1) FileAppend, a`%b, *\n"),
    ("the backtick in the tail of a name that is not a command", "v1", "if (1) zzz`b\n"),
    ("the backtick in the tail of another command", "v1", "if (1) MsgBox, a`b\n"),
    ("the backtick in the tail of a command of the v1", "v1", "if (1) FileAppend, a`b\n"),
    ("the backtick in the tail with a comparison", "v1", "if (1) a`b == 1\n"),
    # The v2, which the change of the v1 does not touch.
    ("the backtick of an expression of the v2", "v2", "x := a`b\n"),
    ("the backtick of a condition of the v2", "v2", "if a`b\n"),
    ("the backtick in the tail of the if of the v2", "v2", "if (1) a`b\n"),
]


def run_official(binary, body, work, timeout=8):
    """The refusal of the official, without the file and the line in front."""
    script = work / "case.ahk"
    script.write_bytes(body.replace("\n", "\r\n").encode("utf-8"))
    process = subprocess.Popen(
        [str(binary), "/ErrorStdOut", str(script)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, cwd=str(work),
    )
    try:
        out, err = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        process.communicate()
        return "TIMEOUT", None
    text = ((out or "") + (err or "")).strip()
    if not text:
        return "(loads)", None
    line = None
    found = re.search(r"\((\d+)\)\s*:\s*==>\s?", text)
    if found:
        line = int(found.group(1))
        text = text[found.end():]
    return text.strip(), line


def run_tree(body, work, dialect="v1"):
    """The refusal of the tree, and the line it names."""
    script = work / "case.ahk"
    script.write_bytes(body.replace("\n", "\r\n").encode("utf-8"))
    try:
        process = subprocess.run(
            [str(TREE), "--dialect=%s" % dialect, str(script)],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=20,
            cwd=str(work),
        )
    except subprocess.TimeoutExpired:
        return "TIMEOUT", None
    raw = (process.stdout or "") + (process.stderr or "")
    try:
        report = json.loads(raw)
    except json.JSONDecodeError:
        return raw.strip(), None
    if report.get("ok"):
        return "(loads)", None
    return report.get("error"), report.get("error_line")


def compare(label, official, official_line, tree, tree_line):
    """The two answers side by side, and the verdict."""
    print("--- %s" % label)
    print("    the official: %r   (line %s)" % (official, official_line))
    print("    the tree:    %r   (line %s)" % (tree, tree_line))
    same = official == tree and official_line == tree_line
    print("    the verdict: %s" % ("the same" if same else "DIFFERENT"))
    return same


def main():
    print("The backtick of the v1, measured on %s." % date.today().isoformat())
    for label, path in (("the v1", V1), ("the v2", V2), ("the tree", TREE)):
        print("    %s: %s (%s)" % (label, path, "here" if path.exists() else "MISSING"))
    the_same = 0
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        for label, dialect, body in CASES:
            binary = V1 if dialect == "v1" else V2
            official, official_line = run_official(binary, body, work)
            tree, tree_line = run_tree(body, work, dialect)
            if compare(label, official, official_line, tree, tree_line):
                the_same += 1
    print()
    print("the cases: %d   the same: %d   the different: %d"
          % (len(CASES), the_same, len(CASES) - the_same))
    return 0 if the_same == len(CASES) else 1


if __name__ == "__main__":
    sys.exit(main())
