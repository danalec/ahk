"""Which refusal of the tree is of the load and which is of the expression.

    python scripts/measure-the-phases.py

The binary of the v2.0.33 loads a script in two phases: the lines of it are
read and classified first, and the expressions of them are parsed after.
The refusal of the load is the one that is reported, and the refusal of an
expression is the one that is reported when the load has none.

This script pairs each refusal of the tree with the refusal of an
expression -- "Invalid property name in object literal.", which is of the
expression -- and asks the official which of the two it reports.  The
refusal that wins is of the load.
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
V2 = Path(r"C:\Users\danalec\Documents\src\ahk-v2-headless\bin\AutoHotkey64.exe")

# The refusal of the expression: it is the one that is known to be of the
# expression, and it is the yardstick of every other one.
THE_EXPRESSION = "x := {1.5: 1}\n"

# The scripts that each one of them makes.
THE_CANDIDATES = [
    ("the declaration at the top level", "Static A := 1\n"),
    ("the brace that closes nothing", "}\n"),
    ("the block that is not closed", "if 1 {\n"),
    ("the parenthesis that is not closed", "x := (1\n"),
    ("the else without an if", "else\n"),
    ("the assignment that has no name", "1 := 2\n"),
    ("the question that asks nothing", "x := 1 ? 2\n"),
    ("the operator that begins the line", "+ 1\n"),
    ("the comma that is not a parameter", "f(1, 2)\n"),
    ("the directive that is not one", "#Nope\n"),
    ("the label that is written twice", "a:\nb:\na:\n"),
    ("the hotkey that is written twice", "F3::\nF3::\n"),
]


def run(binary, body, work, timeout=10):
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
        return None, None
    text = ((out or "") + (err or "")).strip()
    if not text:
        return None, None
    found = re.search(r"\((\d+)\)\s*:\s*==>\s?", text)
    line = int(found.group(1)) if found else None
    if found:
        text = text[found.end():]
    return text.strip(), line


def run_tree(body, work):
    script = work / "case.ahk"
    script.write_bytes(body.replace("\n", "\r\n").encode("utf-8"))
    process = subprocess.run(
        [str(TREE), "--dialect=v2", str(script)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=25,
    )
    raw = (process.stdout or "") + (process.stderr or "")
    try:
        report = json.loads(raw)
    except json.JSONDecodeError:
        return raw.strip(), None
    return report.get("error"), report.get("error_line")


def main():
    print("The refusals of the tree, and the phase of each one, measured on %s."
          % date.today().isoformat())
    print("    the v2: %s" % V2)
    print("    the tree: %s" % TREE)
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        for label, body in THE_CANDIDATES:
            alone, alone_line = run_tree(body, work)
            if alone is None:
                print("--- %s: the tree loads it" % label)
                continue
            paired, paired_line = run(V2, THE_EXPRESSION + body, work)
            if paired is None:
                print("--- %s: the official loads the pair" % label)
                continue
            # The refusal of the expression is "Invalid property name in
            # object literal." and it is on the first line of the pair.
            the_expression_wins = "Invalid property name" in paired
            print("--- %s" % label)
            print("    the tree:    %s   (line %s)" % (alone.replace("\n", " | "), alone_line))
            print("    the official: %s   (line %s)" % (paired.replace("\n", " | "), paired_line))
            print("    the phase: %s"
                  % ("the expression" if the_expression_wins else "the load"))


if __name__ == "__main__":
    sys.exit(main())
