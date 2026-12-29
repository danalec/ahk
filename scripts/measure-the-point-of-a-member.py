r"""The point of a member and the name of the legacy condition, on the binary and on the tree.

    python scripts/measure-the-point-of-a-member.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, the items 28 and 29)
leaves two gaps of the v1 open:

- the point of a member and the text of a member are complaints of their own,
  and the tree refuses them in an expression only: the `if (a.)` is a script
  that loads for the tree and the official refuses it with "Ambiguous or
  invalid use of "."", and the `x := a.` is refused by the tree with a
  "Syntax error." where the official refuses it with the complaint of the
  point;
- the name of the legacy condition is the symbol that the script wrote and
  not the token of it: the `if a;b = 1` is refused by the official with the
  name "a;b" and the tree does not refuse it.

This script measures the cases on the reference binaries (the v1.1.37.02 and
the v2.0.33, the headless build) and on the tree, side by side, the way the
other `measure-*.py` scripts do.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run that reaches the runtime of the official hangs: the v1 opens a dialog of
the machine for an error of the runtime, and the script kills it.  The script
says `TIMEOUT` for such a run, and the verdict of it is not known.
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
    # The point of a member.
    ("the point of a member in a condition", "v1", "if (a.)\n"),
    ("the point of a member in an expression", "v1", "x := a.\n"),
    ("the point of a member in the condition of a while", "v1", "while (a.)\n"),
    ("the point of a member in a legacy condition", "v1", "if a. = 1\n"),
    ("the point of a member before an operator", "v1", "x := a. + 1\n"),
    ("the point of a member twice", "v1", "x := a..b\n"),
    ("the point of a member after a member", "v1", "x := a.b.\n"),
    ("the member that works", "v1", "x := a.b\n"),
    ("the member that works in a condition", "v1", "if (a.b)\n"),
    ("the member that is a number", "v1", "x := a.5\n"),
    ("the point of a member in a name that the script builds", "v1", "x := a.b%c\n"),
    ("the point of a member in a name that the script builds in a condition", "v1", "if (a.b%c)\n"),
    ("the point of a member in a name that the script builds twice", "v1", "x := %a.b%\n"),
    ("the point of a member before a name that the script builds", "v1", "x := a.%b%\n"),
    # The text of a member.
    ("the text of a member in a condition", "v1", 'if (a."b")\n'),
    ("the text of a member in an expression", "v1", 'x := a."b"\n'),
    ("the text of a member in the condition of a while", "v1", 'while (a."b")\n'),
    # The quote of the name, which is closed.
    ("the quote of the name in a condition", "v1", 'if (a"b")\n'),
    ("the quote of the name in an expression", "v1", 'x := a"b"\n'),
    # The name of the legacy condition.
    ("the name of the legacy condition with a semicolon", "v1", "if a;b = 1\n"),
    ("the name of the legacy condition with two semicolons", "v1", "if a;b;c = 1\n"),
    ("the name of the legacy condition with a number", "v1", "if 1;b = 1\n"),
    ("the name of the legacy condition of a form", "v1", "if a;b in c\n"),
    ("the name of the legacy condition with a space", "v1", "if a b = 1\n"),
    ("the name of the legacy condition with a comma", "v1", "if a, b = 1\n"),
    ("the name of the legacy condition with a comma inside", "v1", "if a;b,b = 1\n"),
    ("the name of the legacy condition with a spaced semicolon", "v1", "if a ; b = 1\n"),
    ("the name of the legacy condition with a quote", "v1", 'if a"b" = 1\n'),
    ("the name of the legacy condition with a backslash", "v1", "if a\\b = 1\n"),
    # The v2, which the change of the v1 does not touch.
    ("the point of a member in an expression of the v2", "v2", "x := a.\n"),
    ("the text of a member in an expression of the v2", "v2", 'x := a."b"\n'),
]


def run_official(binary, body, work, timeout=8):
    """The refusal of the official, without the file and the line in front."""
    script = work / "case.ahk"
    script.write_bytes(body.replace("\n", "\r\n").encode("utf-8"))
    process = subprocess.Popen(
        [str(binary), "/ErrorStdOut", str(script)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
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


def main():
    print("The point of a member and the name of the legacy condition, measured on %s."
          % date.today().isoformat())
    for label, path in (("the v1", V1), ("the v2", V2), ("the tree", TREE)):
        print("    %s: %s (%s)" % (label, path, "here" if path.exists() else "MISSING"))
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        for label, dialect, body in CASES:
            binary = V1 if dialect == "v1" else V2
            official, official_line = run_official(binary, body, work)
            tree, tree_line = run_tree(body, work, dialect)
            compare(label, official, official_line, tree, tree_line)


if __name__ == "__main__":
    sys.exit(main())
