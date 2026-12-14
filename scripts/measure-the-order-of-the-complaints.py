r"""The order of the complaints of the v1, and the names that are not looked at.

    python scripts/measure-the-order-of-the-complaints.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, the item 32) measures four
cases on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:

- the order of the two complaints: the complaint of the character comes before
  the complaint of the name -- the ``if (1) a`b;c, *`` is refused by the official
  with the complaint of the character (the semicolon) and the tree with the
  complaint of the name;
- the name of a call: the official names it with the escape expanded (the
  ``if (1) a`b(1)`` is refused with "Call to nonexistent function." and the name
  "a<backspace>(1)") and the tree with the raw text of the script;
- the percent sign of a parameter: the ``StringLen, out, a`%b`` is refused by
  the official with the complaint of the name and the tree loads it;
- the v2: the ``x := a`b`` is refused by the official with "Illegal character in
  expression." and the expanded "\x08", and the tree names the name as it was
  written (`` `b ``).

This script measures those cases and their neighbours on the reference binaries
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
    # The order of the two complaints: the character before the name.
    ("the semicolon after the escape in the tail", "v1", "if (1) a`b;c, *\n"),
    ("the semicolon after the escape in the tail without a command", "v1", "if (1) a`b;c\n"),
    ("the semicolon after the escape in an expression", "v1", "x := a`b;c\n"),
    ("the semicolon after the escape in a condition", "v1", "while a`b;c\n"),
    ("the semicolon after the escape in a number", "v1", "x := 5`b;c\n"),
    ("the semicolon after the escape in the tail of a command", "v1", "if (1) FileAppend, a`b;c, *\n"),
    ("the two semicolons after the escape", "v1", "x := a`b;c;d\n"),
    ("the semicolon alone after the escape", "v1", "x := a`b;\n"),
    ("the quote after the escape in the tail", "v1", "if (1) a`b\"c, *\n"),
    ("the backslash after the escape in the tail", "v1", "if (1) a`b\\c, *\n"),
    ("the point after the escape in the tail", "v1", "if (1) a`b.c, *\n"),
    # The name is the complaint when no character of the expression is
    # refused: the character that ends the name is the one that is glued.
    ("the escape alone in the tail", "v1", "if (1) a`b\n"),
    ("the escape alone in an expression", "v1", "x := a`b\n"),
    ("the semicolon that is not glued to the escape", "v1", "x := a`b ;c\n"),
    ("the operator between the escape and the semicolon", "v1", "x := a`b + 1;c\n"),
    ("the comma between the escape and the semicolon", "v1", "x := a`b, c;d\n"),
    ("the semicolon in the tail without an escape", "v1", "if (1) ab;c, *\n"),
    ("the quote in the tail without an escape", "v1", "if (1) ab\"c, *\n"),
    ("the backslash in the tail without an escape", "v1", "if (1) ab\\c, *\n"),
    ("the point in the tail without an escape", "v1", "if (1) ab.c, *\n"),
    ("the semicolon in the condition", "v1", "if a`b;c\n"),
    ("the quote in the condition", "v1", "if a`b\"c\n"),
    ("the quote in an expression", "v1", "x := a`b\"c\n"),
    ("the backslash in the condition", "v1", "if a`b\\c\n"),
    ("the semicolon in the legacy condition", "v1", "if a`b;c = 1\n"),
    ("the semicolon in an expression", "v1", "x := 1;c\n"),
    ("the escape in the symbol of the character", "v1", "x := 1;a`b\n"),
    ("the semicolon in a parameter", "v1", "FileAppend, a`b;c, done.txt\n"),
    ("the semicolon in the tail of a command", "v1", "if (1) FileAppend, a`b;c, *\n"),
    # The name of a call.
    ("the call of a name with an escape", "v1", "if (1) a`b(1)\n"),
    ("the call of a name with an escape in the middle", "v1", "if (1) a`b`c(1)\n"),
    ("the call of a name with an escape alone", "v1", "a`b(1)\n"),
    ("the call of a name with an escape in an expression", "v1", "x := a`b(1)\n"),
    ("the call of a name with a quote", "v1", "if (1) a\"b(1)\n"),
    ("the call of a name with a backslash", "v1", "if (1) a\\b(1)\n"),
    ("the call of a name with a percent sign", "v1", "if (1) a%b(1)\n"),
    ("the call of a name that the script builds", "v1", "if (1) %v%(1)\n"),
    ("the call of a name that the escape made", "v1", "if (1) `b(1)\n"),
    # The percent sign of a parameter.
    ("the percent sign of a parameter of a command", "v1", "StringLen, out, a`%b\n"),
    ("the percent sign of a parameter of a command without an escape", "v1", "StringLen, out, a%b\n"),
    ("the percent sign of a parameter of a command that is closed", "v1", "StringLen, out, a%b%\n"),
    ("the percent sign of a parameter of the parse loop", "v1", "Loop, Parse, a`%b, \"|\"\n"),
    ("the percent sign of a parameter of the tail", "v1", "if (1) StringLen, out, a`%b\n"),
    ("the percent sign of a parameter of a command with a quote", "v1", "StringLen, out, a`\"b\n"),
    ("the percent sign of a name of a variable", "v1", "a`%b := 5\n"),
    ("the percent sign of a text", "v1", "x := \"a`%b\"\n"),
    # The v2, which the change of the v1 does not touch.
    ("the backtick of an expression of the v2", "v2", "x := a`b\n"),
    ("the backtick of an expression of the v2 alone", "v2", "x := `b\n"),
    ("the backtick of a condition of the v2", "v2", "if a`b\n"),
    ("the backtick in the tail of the if of the v2", "v2", "if (1) a`b\n"),
    ("the backtick of an expression of the v2 with a semicolon", "v2", "x := a`b;c\n"),
    ("the backtick of a condition of the v2 with a semicolon", "v2", "if a`b;c\n"),
    ("the backtick of the v2 that carries the escape", "v2", "x := a``b\n"),
    ("the semicolon of the v2 with an escape", "v2", "x := 1; a`b\n"),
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
    print("The order of the complaints, measured on %s." % date.today().isoformat())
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
