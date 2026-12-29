r"""The `is` of the legacy condition of the v1, measured on the binary and on the tree.

    python scripts/measure-the-is.py

The gaps report (`docs/ahk-gaps-report.md`, section 3, item 39) is the `is` of
the legacy condition of the v1: the official refuses the type that it does not
know with "Parameter #2 invalid." and the text of the type that was written,
and the tree refused it with the words alone.  The type that is not there is
refused with "\"is\" requires at least 2 parameters." and the text of the
condition up to the word, and the tree refused it with the words alone too.

The `not` that comes before the word of the form is a form of the v1 for the
`in`, the `contains` and the `between`, and it is not one for the `is`: the
official refuses the `if x not is 1` with "This line does not contain a
recognized action." and the line of the condition with the word "not" replaced
by a comma and by the spaces that keep the length of the line, and the tree
took the `not` for the negation of the form.

The v2 has its own `is` -- the operator of an expression -- and the shape of
the legacy condition is not one of its forms: the official refuses it with
"Unexpected \"If\"", because the `if` of the v2 wants the condition between
parentheses and a body.  The tree refuses it too, and the two differences
that were there -- the line of the refusal of the v2, which was the line that
comes after the line of the `if`, and the `if x is` without a type, which was
refused with the complaint of the expression of it -- are closed by the items
40 and 41 of the gaps report (`docs/ahk-gaps-report.md`, section 3).  The
probe judges the words and the line of the two answers of the v2 now.

The tree is the release build: `cargo build --release -p ahk-cli`.

A run that reaches the runtime of the official hangs: the v1 opens a dialog of
the machine for an error of the runtime, and the script kills it.  The script
says `TIMEOUT` for such a run, and the verdict of it is not known.

The two streams of the official are read, and the bytes are compared: the
official writes the refusal to the standard error, and the text of it may
carry a backspace.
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

# The cases of the v1: a label and the body of the script.
CASES_V1 = [
    ("the is with a type that is not known", "if x is 1\n"),
    ("the is with the name of a class of the v2", "if x is Object\n"),
    ("the is with the not after the word", "if x is not 1\n"),
    ("the is with the rest of the line", "if x is 1 or 2\n"),
    ("the is with the word of the between", "if x is between 1 and 2\n"),
    ("the is without a type", "if x is\n"),
    ("the is without a type and with a space", "if x is \n"),
    ("the is without a type and with the not", "if x is not\n"),
    ("the is without a type and with the not and a space", "if x is not \n"),
    ("the is without a type and with a comment", "if x is ; comment\n"),
    ("the is without a type and with two spaces", "if  x  is\n"),
    ("the is without a type and with a tab", "if x\tis\n"),
    ("the is without a type and indented", "  if x is\n"),
    ("the is with a type that is known", "if x is Integer\n"),
    ("the is with a type that is known and the not", "if x is not Integer\n"),
    ("the is with a type that is known in lower case", "if x is integer\n"),
    ("the is with a type that is known in mixed case", "if x is InTeGeR\n"),
    ("the is with a type that is a variable", "if x is %y%\n"),
    ("the is with a comment after the type", "if x is 1 ; comment\n"),
    ("the is with a comment that is not one", "if x is 1;comment\n"),
    ("the is with a float", "if x is 1.5\n"),
    ("the is with a text", 'if x is "a"\n'),
    ("the is with a name", "if x is y\n"),
    ("the is with a comma", "if x is 1, 2\n"),
    ("the is with a known type and a word after it", "if x is Integer extra\n"),
    ("the is with two spaces after the word", "if x is  1\n"),
    ("the is with a tab after the word", "if x is\t1\n"),
    ("the is with the word in upper case", "if x IS 1\n"),
    ("the is with the not in upper case", "if x is NOT 1\n"),
    ("the is with a name that carries an illegal character", "if a;b is 1\n"),
    ("the is with an illegal name and without a type", "if a;b is\n"),
    ("the is with an illegal name and with a percent", "if a;b is %\n"),
    ("the is with an illegal name and with a type that is known", "if a;b is Integer\n"),
    ("the is with the not before the word", "if x not is 1\n"),
    ("the is with the not before the word and without a type", "if x not is\n"),
    ("the is with the not before the word and with a known type", "if x not is Integer\n"),
    ("the is with an escape in the type", "if x is a`b\n"),
    ("the is with an escaped comment flag in the type", "if x is a`;b\n"),
    ("the is with an escape at the end of the line", "if x is Integer`\n"),
    ("the is with an escape in the name of the type", "if x is `Integer\n"),
]

# The cases of the v2: the same shapes, and the v2 refuses them with the
# complaint of its own `if`.
CASES_V2 = [
    ("the is of the v2 with a type that is not known", "if x is 1\n"),
    ("the is of the v2 with the name of a class", "if x is Object\n"),
    ("the is of the v2 with the not after the word", "if x is not 1\n"),
    ("the is of the v2 with the rest of the line", "if x is 1 or 2\n"),
    ("the is of the v2 with the word of the between", "if x is between 1 and 2\n"),
    ("the is of the v2 without a type", "if x is\n"),
]

# The differences of the v2 that were known: the `if` of the v2 wants the
# condition between parentheses and a body, and the tree refused the shape of
# the legacy condition with the complaint of its expression when the
# expression is not there.  The two are closed (the items 40 and 41 of the
# gaps report), and the probe judges the words and the line.
KNOWN_OF_THE_V2 = {}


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
    print("The is of the legacy condition, measured on %s." % date.today().isoformat())
    for label, path in (("the v1", V1), ("the v2", V2), ("the tree", TREE)):
        print("    %s: %s (%s)" % (label, path, "here" if path.exists() else "MISSING"))
    different = 0
    unknown = 0
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        print("the v1:")
        for label, body in CASES_V1:
            official, official_line = run_official(V1, body, work)
            tree, tree_line = run_tree(body, work, "v1")
            if official == "TIMEOUT" or tree == "TIMEOUT":
                unknown += 1
                continue
            if not compare(label, official, official_line, tree, tree_line):
                different += 1
        print("the v2:")
        for label, body in CASES_V2:
            official, official_line = run_official(V2, body, work)
            tree, tree_line = run_tree(body, work, "v2")
            if official == "TIMEOUT" or tree == "TIMEOUT":
                unknown += 1
                continue
            # The v2 has its own `is`, and the line of the refusal of the `if`
            # of the v2 is the line of the `if`: the words and the line are
            # the yardstick here.
            same_words = official == tree
            same_line = official_line == tree_line
            print("--- %s" % label)
            print("    the official: %s   (line %s)" % (official, official_line))
            print("    the tree:    %s   (line %s)" % (tree, tree_line))
            if same_words and same_line:
                print("    the verdict: the same")
            else:
                print("    the verdict: DIFFERENT")
                if not same_words:
                    print("    the difference: the words")
                if not same_line:
                    print("    the difference: the line")
                different += 1
    print("the cases that are different: %d" % different)
    print("the cases that are not known: %d" % unknown)
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
