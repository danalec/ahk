r"""The padding of the complaint of the `between` of the legacy `if` of the v1.

    python scripts/measure-the-between.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, item 38) is the
padding of the complaint of the `between`: the official of the v1 names the
line of the condition with the word of the form replaced by a comma and by
the spaces that keep the length of the line, and the tree computed the width
of the padding from the tokens of the line and not from the line of the
script.  The name that an escape made is shorter than the name that the
script wrote, and the padding of the tree was one space short.

The other complaints of the v1 that name the text of the line are measured
too, to know that they are right: the `in`, the `contains` and the `is`.

The `is` is a gap of its own: the official names the type of it -- the `if x
is 1` is refused with "Parameter #2 invalid." and the "1" -- and the tree
does not name the "1".  The script says so and fails when it finds it.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run that reaches the runtime of the official hangs: the v1 opens a dialog of
the machine for an error of the runtime, and the script kills it.  The script
says `TIMEOUT` for such a run, and the verdict of it is not known.

The bytes are compared: the official writes the refusal to the standard
error, and the text of it may carry a backspace.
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

# The cases: a label, and the body of the script.
CASES = [
    ("the between with the escape", "if a`b between c, d\n"),
    ("the between without the escape", "if a between c, d\n"),
    ("the between with a backslash in the name", "if a\\b between c, d\n"),
    ("the between with one bound", "if x between 1\n"),
    ("the between without a bound", "if x between\n"),
    ("the between without a bound and with a space", "if x between \n"),
    ("the between with the escape and without a bound", "if a`b between\n"),
    ("the between with the escape and with a space", "if a`b between \n"),
    ("the between with the escape and with a space at the end", "if a`b between c, d \n"),
    ("the between with the escape and with two bounds", "if a`b between c, d, e\n"),
    ("the between with the word in upper case", "if x BETWEEN 1\n"),
    ("the between with the word in mixed case", "if x Between 1\n"),
    ("the between with spaces before it", "  if x between 1\n"),
    ("the between with a comment after it", "if x between 1 ; comment\n"),
    ("the between with a tab after it", "if x between\t1\n"),
    ("the between with two bounds", "if x between 1, 2\n"),
    ("the between with the word and", "if x between 1 and 2\n"),
    # -- the other complaints of the v1 that name the text of the line. ------
    ("the in without a list", "if x in\n"),
    ("the contains without a list", "if x contains\n"),
    ("the not in without a list", "if x not in\n"),
    ("the is with a type that is not there", "if x is 1\n"),
    ("the in with a list", "if x in a, b\n"),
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
    print("The padding of the complaint of the between, measured on %s." % date.today().isoformat())
    for label, path in (("the v1", V1), ("the tree", TREE)):
        print("    %s: %s (%s)" % (label, path, "here" if path.exists() else "MISSING"))
    different = 0
    unknown = 0
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        for label, body in CASES:
            official, official_line = run_official(V1, body, work)
            tree, tree_line = run_tree(body, work)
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
