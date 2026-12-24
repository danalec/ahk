"""The percent sign of the v2, measured on the binary and on the tree.

    python scripts/measure-the-percent-sign.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, the last item) leaves the
percent sign open: the tree reads the percent sign of the v2 as the beginning of
a name that the script builds, and the official does not read it that way.  The
"Continuation MIX 2025-06.ah1" of the upstream is the file that carries it, and
its twin of the v2 is the line that carries the difference.

This script measures the cases of the percent sign on the reference binaries
(the v2.0.33, the headless build: it opens no dialog of the load, so a run
cannot hang on it, and the v1.1.37.02) and on the tree, side by side, the way
the other `measure-*.py` scripts do.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run that reaches the runtime of the official hangs: the v2 opens a dialog of
the machine for an error of the runtime, and the headless build keeps it.  The
script says `TIMEOUT` for such a run, and the verdict of it is not known.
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
    ("the percent alone", "v2", "x := %\n"),
    ("the percent with a bracket", "v2", "x := %[str1]\n"),
    ("the percent with a text", "v2", 'msgbox % "hello"\n'),
    ("the percent with a number", "v2", "x := 5 % 2\n"),
    ("the percent with a text and a bracket", "v2", 'msgbox % "[" str1 "]"\n'),
    ("the percent with a text and a bracket and a brace", "v2", 'msgbox % "[" str1 "]")\n'),
    ("the percent with a text and a brace", "v2", 'x := % "a")\n'),
    ("the percent with a text and a plus", "v2", 'x := % "a" + 1)\n'),
    ("the percent with a name and a brace", "v2", "x := %a%)\n"),
    ("the percent with a name and a space and a brace", "v2", "x := %a% )\n"),
    ("the percent with a name and a brace and a name", "v2", "x := %a%)b\n"),
    ("the percent with a text and a name", "v2", 'x := % "a" b\n'),
    ("the percent with a text and a name and a brace", "v2", 'x := % "a" b)\n'),
    ("the percent with a text and a space and a brace", "v2", 'x := % "a" )\n'),
    ("the percent with a text and a list", "v2", 'x := % "a" [1]\n'),
    ("the percent with a text and a block", "v2", 'x := % "a" {\n'),
    ("the percent with a text and a name and a name and a brace", "v2", 'x := % "a" b c)\n'),
    ("the percent with a bracket and a brace", "v2", "x := % (1))\n"),
    ("the percent with a name and a plus and a brace", "v2", "x := %a + b)\n"),
    ("the percent with a text and a comment", "v2", 'x := % "a" ; a comment\n'),
    ("the percent with a text and a brace on the next line", "v2", 'x := % "a"\ny := 1)\n'),
    ("the percent with a call", "v2", "x := % f(1)\n"),
    ("the percent with a call and a brace", "v2", "x := % f(1))\n"),
    ("the percent with a text and a call", "v2", 'x := % "a" + f(1)\n'),
    ("the percent with a text and a block end", "v2", 'x := % "a" }\n'),
    ("the percent with a text and a brace and a text", "v2", 'x := % "a") b\n'),
    ("the percent with a text and a brace of a list", "v2", 'x := % "a" ]\n'),
    ("the percent with a text and a pair of braces", "v2", 'x := % "a" (1)\n'),
    ("the percent with a text and a pair of braces and a brace", "v2", 'x := % "a" (1))\n'),
    ("the percent with a text and a list that is not closed", "v2", 'x := % "a" [1\n'),
    ("the percent with a text and a list and a brace", "v2", 'x := % "a" [1]]\n'),
    ("the percent with a text and a literal", "v2", 'x := % "a" { }\n'),
    ("the percent with a text and a literal and a brace", "v2", 'x := % "a" { } )\n'),
    ("the brace of the v2 alone", "v2", "x := 1 )\n"),
    ("the block of the v2 alone", "v2", "x := 1 {\n"),
    ("the brace of the v1 alone", "v1", "x = 1 )\n"),
    ("the block of the v1 alone", "v1", "x = 1 {\n"),
    ("the percent of the v1 with a name", "v1", "A := \"x\"\nx = %A%\n"),
    ("the percent of the v1 with a name and a brace", "v1", "A := \"x\"\nx = %A%)\n"),
    ("the percent of the v1 with a number", "v1", "x = 5 % 2\n"),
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
        return None, None
    line = None
    found = re.search(r"\((\d+)\)\s*:\s*==>\s?", text)
    if found:
        line = int(found.group(1))
        text = text[found.end():]
    return text.strip(), line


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


def main():
    print("The percent sign of the v2, measured on %s." % date.today().isoformat())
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
