r"""The semicolon of the v1, on the binary and on the tree.

    python scripts/measure-the-semicolon.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, the items 26 and 29)
leaves one gap of the family of the semicolon open:

- the name of the legacy condition is the symbol that the script wrote, and
  the semicolon is a part of it: the `if a;b = 1` is refused by the official
  with "The following variable name contains an illegal character:" and the
  name "a;b", and the tree refuses it the same way (the item 29);
- the comma ends the symbol, and the line is not the legacy condition any
  more: the `if a;b,b = 1` and the `if a;b` are expressions whose second
  character is illegal, and the official refuses the character with "The
  leftmost character above is illegal in an expression." and the symbol that
  begins at the semicolon. The tree loads them.

This script measures the cases and their neighbours on the reference binaries
(the v1.1.37.02 and the v2.0.33, the headless build) and on the tree, side by
side, the way the other `measure-*.py` scripts do.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run that reaches the runtime of the official hangs: the v1 opens a dialog of
the machine for an error of the runtime, and the script kills it.  The script
says `TIMEOUT` for such a run, and the verdict of it is not known.  Every run
happens in the folder of the case, so that a file that a case writes stays
there.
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
    # The cases that the item 29 closed.
    ("the name of the legacy condition with a semicolon", "v1", "if a;b = 1\n"),
    ("the name of the legacy condition with two semicolons", "v1", "if a;b;c = 1\n"),
    ("the name of the legacy condition with a number", "v1", "if 1;b = 1\n"),
    ("the name of the legacy condition of a form", "v1", "if a;b in c\n"),
    # The cases that are the gap.
    ("the semicolon of the condition with a comma", "v1", "if a;b,b = 1\n"),
    ("the semicolon of the condition alone", "v1", "if a;b\n"),
    # The neighbours: the forms that are not the legacy condition.
    ("the semicolon of an expression", "v1", "x := a;b\n"),
    ("the semicolon of a condition in a parenthesis", "v1", "if (a;b)\n"),
    ("the semicolon of the condition of a while", "v1", "while a;b\n"),
    ("the semicolon of the condition with a number", "v1", "if 1;b\n"),
    ("the semicolon at the end of the condition", "v1", "if a;\n"),
    ("the semicolon and a space in the condition", "v1", "if a; b\n"),
    ("the semicolon after a member in the condition", "v1", "if a.b;c = 1\n"),
    # The tail of the `if` of the v1, which is read as an expression too.
    ("the semicolon in the tail of the if", "v1", "if (1) x;y\n"),
    ("the semicolon in the parameter of the tail of the if", "v1", "if (1) FileAppend, a;b, *\n"),
    # The places where the rule starts and stops.
    ("the name of the legacy condition with a space", "v1", "if a b = 1\n"),
    ("the name of the legacy condition with a comma", "v1", "if a, b = 1\n"),
    ("the name of the legacy condition with a spaced semicolon", "v1", "if a ; b = 1\n"),
    ("the semicolon in the tail of the if with a space", "v1", "if (1) x ; y\n"),
    ("the tail of the if without a semicolon", "v1", "if (1) x\n"),
    # The other characters that are not one of the semicolon.
    ("the hash of the condition", "v1", "if a#b\n"),
    ("the hash of the tail of the if", "v1", "if (1) #x\n"),
    ("the backtick of the condition", "v1", "if a`b\n"),
    # The semicolon outside the `if`.
    ("the semicolon of a parameter of a command", "v1", "FileAppend, a;b, done.txt\n"),
    ("the semicolon of a line that begins with a name", "v1", "x;y\n"),
    # The v2, which the change of the v1 does not touch.
    ("the semicolon of an expression of the v2", "v2", "x := a;b\n"),
    ("the semicolon of a condition of the v2", "v2", "if a;b\n"),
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
    print("    the official: %s   (line %s)" % (official, official_line))
    print("    the tree:    %s   (line %s)" % (tree, tree_line))
    same = official == tree and official_line == tree_line
    print("    the verdict: %s" % ("the same" if same else "DIFFERENT"))
    return same


def main():
    print("The semicolon of the v1, measured on %s." % date.today().isoformat())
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
