r"""The name that carries an escape and then a quote, and the percent sign of the tail.

    python scripts/measure-the-quote-and-the-percent-sign.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, the items 33 and 34) measures
the two cases on the binary of AutoHotkey v1.1.37.02 on 2026-11-27:

- the name that carries an escape and then a quote: the ``if (1) a`b"c, *`` is
  refused by the official with "The following variable name contains an illegal
  character:" and the name "a<backspace>"c"", and the tree with the name
  "a<backspace>";
- the percent sign of the tail of the ``if``: the ``if (1) a%b`` is refused by
  the official with "This parameter contains a variable name missing its ending
  percent sign." and the text "a%b", and the tree loads it.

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
    # The name that carries an escape and then a quote.
    ("the escape and then the quote in the tail", "v1", "if (1) a`b\"c, *\n"),
    ("the escape and then the quote in the condition", "v1", "if a`b\"c\n"),
    ("the escape and then the quote in the legacy condition", "v1", "if a`b\"c = 1\n"),
    ("the escape and then the quote in an expression", "v1", "x := a`b\"c\n"),
    ("the escape and then the quote of a name of a variable", "v1", "a`b\"c := 1\n"),
    ("the quote and then the escape in the tail", "v1", "if (1) a\"b`c, *\n"),
    ("the quote and then the escape in the condition", "v1", "if a\"b`c\n"),
    ("the escape and then the two quotes in the tail", "v1", "if (1) a`b\"\"c, *\n"),
    ("the escape and then the quote of a call in the tail", "v1", "if (1) a`b\"c(1)\n"),
    ("the escape and then the quote of a name of a variable", "v1", "a`b\"c := 1\n"),
    ("the escape and then the quote of a parameter", "v1", "StringLen, out, a`b\"c\n"),
    ("the escape and then the quote of a label", "v1", "a`b\"c:\n"),
    # The percent sign of the tail of the `if`.
    ("the percent sign of the tail", "v1", "if (1) a%b\n"),
    ("the percent sign of the tail with a call", "v1", "if (1) a%b(1)\n"),
    ("the percent sign of the tail of a command", "v1", "if (1) FileAppend, a%b, *\n"),
    ("the percent sign of the condition", "v1", "if (1%b) x\n"),
    ("the percent sign of the legacy condition", "v1", "if a%b = 1\n"),
    ("the percent sign of a parameter of a command", "v1", "StringLen, out, a%b\n"),
    ("the percent sign of the value of a legacy assignment", "v1", "x = a%b\n"),
    ("the name that the script builds in the tail", "v1", "if (1) %v%\n"),
    ("the name that the script builds and is not closed in the tail", "v1", "if (1) %v\n"),
    ("the name that the script builds and carries a text in the tail", "v1", "if (1) %v%b\n"),
    ("the name that the script builds in the condition", "v1", "if (%v%) x\n"),
    ("the empty variable reference in the tail", "v1", "if (1) %%\n"),
    ("the percent sign of the condition of a while", "v1", "while (1%b) x\n"),
    ("the label of the v1 with an escape", "v1", "a`b:\n"),
    ("the label of the v1 with a quote", "v1", "a\"b:\n"),
    ("the percent sign of an expression", "v1", "x := a%b\n"),
    ("the percent sign of the tail of the v2", "v2", "if (1) a%b\n"),
    ("the escape and then the quote of the v2", "v2", "x := a`b\"c\n"),
    ("the escape and then the quote of a condition of the v2", "v2", "if a`b\"c\n"),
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
    print("The quote after the escape, and the percent sign of the tail, measured on %s."
          % date.today().isoformat())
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
