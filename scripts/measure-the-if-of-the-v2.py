r"""The `if` of the v2 and the line that the refusal of it names.

    python scripts/measure-the-if-of-the-v2.py

The gaps report (`docs/ahk-gaps-report.md`, section 3) carries the item of
the line of the refusal of the `if` of the v2 and the item of the `if x is`
of the v2 that has no type: the official names the line of the `if` and the
tree names the line that comes after it, and the official refuses the `is`
without a type with a complaint of its own and the tree refuses it with the
complaint of its expression.

The probe runs the binary of the v2.0.33 and the tree on the same file and
compares the bytes of the two answers: the message and the line that each
one names.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run of the official that reaches the runtime hangs: the v2 opens a dialog
of the machine for an error of the runtime.  The script says `TIMEOUT` for
such a run, and the verdict of it is not known.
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

# The cases of the v2: the shapes of the `if` and the shape of the legacy
# condition of the v1.
CASES_V2 = [
    ("the if of the v2 without a body", "if x is 1\n"),
    ("the if of the v2 with a body", "if x is 1\n  y := 1\n"),
    ("the if of the v2 with a body and a name", "if x is Integer\n  y := 1\n"),
    ("the if of the v2 whose condition fails", "if (\n"),
    ("the if of the v2 whose condition fails with a body", "if (\n  y := 1\n"),
    ("the if of the v2 with the body on the next line", "if (x)\n  y := 1\n"),
    ("the if of the v2 with the body on the line of the if", "if (x) y := 1\n"),
    ("the if of the v2 without a condition", "if\n"),
    ("the if of the v2 with an empty parenthesis", "if ()\n"),
    ("the if of the v2 with the is and without a type", "if x is\n"),
    ("the if of the v2 with the is and without a type and a body", "if x is\n  y := 1\n"),
    ("the if of the v2 with the is and a type", "if x is Integer\n"),
    ("the if of the v2 with the is and a type and a body", "if x is Integer\n  y := 1\n"),
    ("the if of the v2 with the is and a number and a body", "if x is 1\n  y := 1\n"),
    ("the if of the v2 with the legacy shape and a body", "if x is 1 or 2\n  y := 1\n"),
]

# The cases of the v1: the answers of them are closed already and they may
# not change.
CASES_V1 = [
    ("the if of the v1 with the is", "if x is 1\n"),
    ("the if of the v1 with the is and without a type", "if x is\n"),
    ("the if of the v1 with the is and a type", "if x is Integer\n"),
    ("the if of the v1 with the is and a type and a body", "if x is Integer\n  y := 1\n"),
    ("the if of the v1 with the is and a body", "if x is 1\n  y := 1\n"),
    ("the if of the v1 without a condition", "if\n"),
    ("the if of the v1 whose condition fails", "if (\n"),
    ("the if of the v1 with the body on the next line", "if (x)\n  y := 1\n"),
    ("the if of the v1 with the body on the line of the if", "if (x) y := 1\n"),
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
        # The script loads: the official says nothing.
        return "LOADED", None
    text = raw[at + len(marker):].rstrip(b"\r\n")
    line = None
    found = re.search(rb"\((\d+)\)\s*:\s*==>\s?", raw[: at + len(marker)])
    if found:
        line = int(found.group(1))
    return text.decode("utf-8", "replace"), line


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
    if report.get("error") is None:
        return "LOADED", None
    return report.get("error"), report.get("error_line")


def compare(label, official, official_line, tree, tree_line, judge_the_line=True):
    """The two answers side by side, and the verdict."""
    print("--- %s" % label)
    print("    the official: %s   (line %s)" % (official, official_line))
    print("    the tree:    %s   (line %s)" % (tree, tree_line))
    same_words = official == tree
    same_line = official_line == tree_line
    if same_words and (same_line or not judge_the_line):
        print("    the verdict: the same")
    else:
        print("    the verdict: DIFFERENT")
        if not same_words:
            print("    the difference: the words")
        if not same_line:
            print("    the difference: the line")
    return same_words and same_line


def main():
    print("The if of the v2, measured on %s." % date.today().isoformat())
    for label, path in (("the v1", V1), ("the v2", V2), ("the tree", TREE)):
        print("    %s: %s (%s)" % (label, path, "here" if path.exists() else "MISSING"))
    different = 0
    unknown = 0
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        print("the v2:")
        for label, body in CASES_V2:
            official, official_line = run_official(V2, body, work)
            tree, tree_line = run_tree(body, work, "v2")
            if official == "TIMEOUT" or tree == "TIMEOUT":
                unknown += 1
                print("--- %s" % label)
                print("    the official: %s   (line %s)" % (official, official_line))
                print("    the tree:    %s   (line %s)" % (tree, tree_line))
                print("    the verdict: not known")
                continue
            if not compare(label, official, official_line, tree, tree_line):
                different += 1
        print("the v1:")
        for label, body in CASES_V1:
            official, official_line = run_official(V1, body, work)
            tree, tree_line = run_tree(body, work, "v1")
            if official == "TIMEOUT" or tree == "TIMEOUT":
                unknown += 1
                print("--- %s" % label)
                print("    the official: %s   (line %s)" % (official, official_line))
                print("    the tree:    %s   (line %s)" % (tree, tree_line))
                print("    the verdict: not known")
                continue
            if not compare(label, official, official_line, tree, tree_line):
                different += 1
    print("the cases that are different: %d" % different)
    print("the cases that are not known: %d" % unknown)
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
