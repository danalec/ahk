"""The items that the gaps report leaves open, measured on the binaries.

    python scripts/measure-the-open-items.py

The gaps report (`docs/ahk-gaps-report.md`, section 3) closes every item of
the list but three.  This script measures those three on the reference
binaries and on the tree, side by side, the way the other `measure-*.py`
scripts do:

- the line of the v1 that is a name that the script builds (`%A%` alone),
- the refusal of the v2 that comes after the refusal of a line (the official
  goes on and names the last one, the tree stops at the first),
- the call of the v1 that carries a continuation section (the official names
  the text of the section, the tree names a placeholder of it).

The reference binaries are the ones of the box:

- the v1: `%TEMP%\\ahk_init\\v1\\bin\\AutoHotkeyU64.exe` (v1.1.37.02),
- the v2: `C:\\Users\\danalec\\Documents\\src\\ahk-v2-headless\\bin\\AutoHotkey64.exe`
  (v2.0.33, the headless build: it opens no dialog, so a run cannot hang).

The tree is the release build: `cargo build --release -p ahk-cli`.

Every run is bounded by a timeout, because the official opens a dialog of the
machine for a warning that `/ErrorStdOut` does not take away.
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

# The refusal of the official carries the file and the line in front of it:
#   <file> (2) : ==> This line does not contain a recognized action.
# The tree carries the line and the column beside the text of the refusal.
OFFICIAL_HEAD = re.compile(r"^.*\(\d+\)\s*:\s*==>\s?", re.S)

# The three items, and the cases of each one.
CASES = [
    (
        "the line of the v1 that is a name that the script builds",
        "v1", V1,
        [
            ("the %A% alone", 'A := "x"\n%A%\n'),
            ("the %A% with a space around it", 'A := "x"\n  %A%  \n'),
        ],
    ),
    (
        "the refusal of the v2 that comes after the refusal of a line",
        "v2", V2,
        [
            (
                "the declaration of the seventh line",
                'x := {1.5: 1}\n'
                'y := 2\n'
                'z := 3\n'
                'w := 4\n'
                'v := 5\n'
                'u := 6\n'
                'Static Views := {0x00: "Icon"}\n',
            ),
            (
                "two lines that the v2 refuses",
                "a := {1.5: 1}\nb := {1.5: 2}\n",
            ),
        ],
    ),
    (
        "the call of the v1 that carries a continuation section",
        "v1", V1,
        [
            (
                "the call with a section",
                'MyFunction(\n"echo hello")\n',
            ),
            (
                "the call with a section of many lines",
                'MyFunction(\n'
                '"echo Put your commands here,\n'
                'echo each one will be run,\n'
                'echo and you\'ll get the output.")\n',
            ),
            (
                "the call with a section inside an expression",
                'x := MyFunction(\n"echo hello")\n',
            ),
        ],
    ),
]


def run_official(binary, body, work, timeout=10):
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
        return None, None, "TIMEOUT (a dialog of the machine)"
    text = ((out or "") + (err or "")).strip()
    if not text:
        return None, None, ""
    return *split_official(text), None


def split_official(text):
    """The text of the refusal of the official and the line it names."""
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
    process = subprocess.run(
        [str(TREE), "--dialect=%s" % dialect, str(script)],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=25,
    )
    raw = (process.stdout or "") + (process.stderr or "")
    try:
        report = json.loads(raw)
    except json.JSONDecodeError:
        return raw.strip(), None
    return report.get("error"), report.get("error_line")


def compare(label, official, official_line, tree, tree_line, note=""):
    """The two answers side by side, and the verdict."""
    print("--- %s" % label)
    print("    the official: %s   (line %s)" % (official, official_line))
    print("    the tree:    %s   (line %s)" % (tree, tree_line))
    same = official == tree and official_line == tree_line
    print("    the verdict: %s" % ("the same" if same else "DIFFERENT"))
    if note:
        print("    %s" % note)


def main():
    print("The items that the gaps report leaves open, measured on %s." % date.today().isoformat())
    for label, path in (("the v1", V1), ("the v2", V2), ("the tree", TREE)):
        print("    %s: %s (%s)" % (label, path, "here" if path.exists() else "MISSING"))
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        for title, dialect, binary, cases in CASES:
            print()
            print("=== %s" % title)
            for label, body in cases:
                official, official_line, problem = run_official(binary, body, work)
                tree, tree_line = run_tree(body, work, dialect)
                compare(label, official, official_line, tree, tree_line, problem or "")


if __name__ == "__main__":
    sys.exit(main())
