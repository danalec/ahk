"""The two other changes of the v2.0.33, measured on the binary and on the tree.

    python scripts/measure-the-changes-of-the-2-0-33.py

The changelog of the v2.0.33 names three changes that a script can see:

* the `A_IsAdmin` checks the elevation of the token directly, and not
  through the service control manager -- the answer is the same, and the
  probe says so;
* the `#Include *resource` does not query the file system any more;
* the characters between 0xFC00 and 0xFFFF are valid at the start and at
  the end of a RegEx pattern or haystack -- that one has its own probe,
  `scripts/measure-the-characters-of-the-edge.py`.

This probe asks the binary of the v2.0.33 and the tree the same
questions, and puts the answers side by side.

"""

import json
import os
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent

THE_TREE = ROOT / "target/release/ahk.exe"
THE_BINARY = pathlib.Path(
    r"C:\Users\danalec\Documents\src\ahk-v2-headless\bin\AutoHotkey64.exe"
)

# The cases: the name of the case, and the script of it.
THE_CASES = [
    ("the `A_IsAdmin`", 'FileAppend(A_IsAdmin ? "yes" : "no", "*")'),
    (
        "the `#Include *resource`",
        '#Include *resource\nFileAppend("loaded", "*")',
    ),
]


def the_answer_of_the_binary(script, directory):
    """The answer of the binary of the upstream: what it writes."""
    path = directory / "the_case.ahk"
    path.write_text(script, encoding="utf-8")
    done = subprocess.run(
        [str(THE_BINARY), "/ErrorStdOut", "--headless", str(path)],
        capture_output=True,
        text=True,
        timeout=30,
        cwd=str(directory),
    )
    answer = (done.stdout or "").strip()
    if not answer:
        answer = (done.stderr or "").strip()
    return answer.replace("\n", " ")[:60]


def the_answer_of_the_tree(script, directory):
    """The answer of the tree: the `output` of its report."""
    path = directory / "the_case.ahk"
    path.write_text(script, encoding="utf-8")
    done = subprocess.run(
        [str(THE_TREE), str(path)],
        capture_output=True,
        text=True,
        timeout=60,
        cwd=str(directory),
    )
    try:
        report = json.loads(done.stdout)
    except json.JSONDecodeError:
        return "<no report>"
    if report.get("ok") is False:
        return "error: " + str(report.get("error")).replace("\n", " ")[:60]
    return "".join(report.get("output") or [])


def main():
    if not THE_TREE.is_file():
        print("the tree is not built: cargo build --release -p ahk-cli")
        return 2
    directory = pathlib.Path(tempfile.mkdtemp(prefix="ahk-2033-"))
    print("%-24s %-42s %s" % ("the case", "the v2.0.33", "the tree"))
    print("-" * 100)
    wrong = 0
    for name, body in THE_CASES:
        script = "#ErrorStdOut\n#Warn All, StdOut\n" + body + "\n"
        binary = the_answer_of_the_binary(script, directory)
        tree = the_answer_of_the_tree(script, directory)
        print("%-24s %-42s %s" % (name, binary, tree))
        if binary != tree:
            wrong += 1
    print()
    print("the cases where the tree is not the v2.0.33: %d" % wrong)
    return 0


if __name__ == "__main__":
    sys.exit(main())
