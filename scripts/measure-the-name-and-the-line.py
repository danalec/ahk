r"""The name that carries an escape and then a quote in the v2, and the text of the line.

    python scripts/measure-the-name-and-the-line.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, the items 35 and 36) measures
the two cases on the binaries of AutoHotkey v1.1.37.02 and of v2.0.33 on 2026-11-27:

- the name that carries an escape and then a quote, in the v2: the ``x := a`b"c``
  is refused by the official with the refusal of the quote that is not closed and the
  line of the script, and the tree with "Illegal character in expression." and the
  symbol that begins at the backtick;
- the text of the line that holds no action, in the v1: the ``a`b"c`` is refused by
  the official with "This line does not contain a recognized action." and the name
  as the script wrote it, and the tree with the escape expanded.

This script measures those cases and their neighbours on the reference binaries (the
v1.1.37.02 and the v2.0.33, the headless build) and on the tree, side by side, the
way the other `measure-*.py` scripts do.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run that reaches the runtime of the official hangs: the v1 opens a dialog of the
machine for an error of the runtime, and the script kills it.  The script says
`TIMEOUT` for such a run, and the verdict of it is not known.  Every run happens in
the folder of the case, so that a file that a case writes stays there.

The refusal of the official is written on the standard error of the process, and the
refusal of the tree is the `error` of the report of the tree.  The two are compared
byte by byte, and the text of them is printed as a `repr`, so that a control
character (the backspace of the `` `b `` of the v1) is visible.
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
    # -- the name that carries an escape and then a quote, in the v2 --------------
    ("the escape and then the quote in an expression", "v2", "x := a`b\"c\n"),
    ("the escape and then the quote in a condition", "v2", "if a`b\"c\n"),
    ("the escape and then the quote in a legacy condition", "v2", "if a`b\"c = 1\n"),
    ("the quote and then the escape in an expression", "v2", "x := a\"b`c\n"),
    ("the escape and then the two quotes in an expression", "v2", "x := a`b\"\"c\n"),
    ("the escape and then the quote of a call", "v2", "x := a`b\"c(1)\n"),
    ("the escape and then the quote of a parameter", "v2", "f(a`b\"c)\n"),
    ("the escape and then the quote of a name of a variable", "v2", "a`b\"c := 1\n"),
    ("the escape and then the quote of a label", "v2", "a`b\"c:\n"),
    ("the escape and then the quote of a parameter of a command", "v2", "MsgBox, a`b\"c\n"),
    ("the escape and then the quote that is closed", "v2", "x := a`b\"c\"\n"),
    ("the escape and then the quote after a text", "v2", "x := \"abc\" a`b\"c\n"),
    ("the escape and then the quote inside a text", "v2", "x := \"a`b\"c\"\n"),
    ("the escape alone in an expression", "v2", "x := a`b\n"),
    ("the escape alone in a condition", "v2", "if a`b\n"),
    ("the quote alone in an expression", "v2", "x := a\"b\n"),
    ("the text that is not closed alone", "v2", "x := \"abc\n"),
    # -- the text of the line that holds no action, in the v1 ---------------------
    ("the line that holds no action with an escape", "v1", "a`b\n"),
    ("the line that holds no action with a quote", "v1", "a\"b\n"),
    ("the line that holds no action with an escape and a quote", "v1", "a`b\"c\n"),
    ("the line that holds no action with a quote and an escape", "v1", "a\"b`c\n"),
    ("the line that holds no action with a newline escape", "v1", "a`n\n"),
    ("the line that holds no action with a tab escape", "v1", "a`t\n"),
    ("the line that holds no action with a space escape", "v1", "a`s\n"),
    ("the line that holds no action with a backslash", "v1", "a\\b\n"),
    ("the line that holds no action with a semicolon", "v1", "a;b\n"),
    ("the line that holds no action with a percent sign", "v1", "%A%\n"),
    ("the line that holds no action with the escape at the end", "v1", "a`\n"),
    ("the label that carries an escape and a quote", "v1", "a`b\"c:\n"),
    ("the label that carries an escape", "v1", "a`b:\n"),
    ("the label that carries a quote", "v1", "a\"b:\n"),
    ("the line that holds no action with an escape and a word after it", "v1", "a`b c\n"),
    ("the line that holds no action with an escape and a comma after it", "v1", "a`b, c\n"),
    ("the line that holds no action with an escape and a comment", "v1", "a`b ; comment\n"),
    ("the line that holds no action with spaces around it", "v1", "  a`b  \n"),
    ("the line that holds no action with an escape, a quote and a word", "v1", "a`b\"c d\n"),
    ("the line that holds no action with a function of the v1", "v1", "StrLen \"abc\"\n"),
    ("the line that holds no action with two spaces", "v1", "a  b\n"),
    ("the line that holds no action with an escape in the parameter", "v1", "a`b, c`d\n"),
    ("the line that holds no action with an escaped semicolon", "v1", "a`;b\n"),
    ("the line that holds no action with a tab before the comment", "v1", "a`b\t; comment\n"),
    ("the line that holds no action with an escape before a semicolon", "v1", "a`;b\n"),
    ("the line that holds no action with an escape before a semicolon and a space", "v1", "a`; b\n"),
    ("the line that holds no action with an escape before a comma", "v1", "a`,b\n"),
    ("the line that holds no action with an escape before a colon", "v1", "a`:b\n"),
    ("the line that holds no action with an escape before a quote", "v1", "a`\"b\n"),
    ("the line that holds no action with an escape before a percent sign", "v1", "a`%b\n"),
    ("the line that holds no action with an escape before a parenthesis", "v1", "a`(b\n"),
    ("the line that holds no action with an escaped semicolon and a comment", "v1", "a`;b ; c\n"),
    ("the line that holds no action with an escape of the v2", "v2", "a`b\"c\n"),
    ("the action of a hotkey of the v1 that holds no action", "v1", "a::b, c\n"),
    ("the action of a hotkey of the v1 with an escape", "v1", "a::b`c, d\n"),
    ("the label of the v1 with something after it", "v1", "done: FileAppend \"x\", \"*\"\n"),
    # -- the line that holds no action, in the v2 -------------------------------
    ("the line that holds no action with a hash in the v2", "v2", "x#y\n"),
    ("the line that holds no action with two spaces in the v2", "v2", "x  #y\n"),
    ("the line that holds no action with a comment in the v2", "v2", "x #y\n"),
    ("the line that holds no action with a member of the v2", "v2", "a.'b' := 5\n"),
    ("the line that holds no action with a space before the colon", "v2", "done :\n"),
    ("the escape and then the quote in the second line", "v2", "x := 1\ny := a`b\"c\n"),
    ("the escape and then the quote in the first line", "v2", "x := a`b\"c\ny := 1\n"),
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
    print("The name that carries an escape and then a quote in the v2, and the text of "
          "the line that holds no action in the v1, measured on %s." % date.today().isoformat())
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
