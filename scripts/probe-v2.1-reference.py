"""Compare the tree with the official v2.1-alpha on the cases of probe-v2.1.py.

The instrument behind `docs/dialects/ahk-v2.1-dialect.md` measures the tree alone; this
one runs the same cases on the official binary and on the tree, and prints the
answers side by side.

Nothing here opens a window: every `MsgBox` of a case becomes a `FileAppend` to
the standard output, an `OnError` handler stands in for the error dialog of the
v2, and the cases that make a window (a `Gui`, a `Menu`, an `Edit`, a `ListVars`
or an `Error.Show`) are left out. So the run takes no focus of the desktop.

    python scripts/probe-v2.1-reference.py --reference <AutoHotkey64.exe>
                                              [--ahk target/release/ahk.exe]
"""
import argparse
import importlib.util
import json
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_AHK = os.path.join(HERE, "..", "target", "release", "ahk.exe")

_spec = importlib.util.spec_from_file_location(
    "probe_v21", os.path.join(HERE, "probe-v2.1.py")
)
_probe = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_probe)
CASES = _probe.CASES

# The cases that make a window are not run: this measurement takes no focus.
# `#Warn` may put a warning on a dialog, and the tree answers its own version
# with `A_AhkVersion`.
MAKES_A_WINDOW = ("Gui(", "Menu(", ".Show(", "Edit(", "ListVars(", "#Warn")
NOT_COMPARED = ("A_AhkVersion",)

PRELUDE = (
    'OnError(Handler)\n'
    'Handler(e, mode) {\n'
    '    FileAppend("THROW " e.__Class ": " e.Message "`n", "*")\n'
    '    return 1\n'
    '}\n'
)


def the_script_of_the_case(script):
    """The script of a case, with no dialog and no tray icon."""
    lines = script.split("\n")
    head = []
    while lines and lines[0].lstrip().startswith("#"):
        head.append(lines.pop(0))
    body = []
    for line in lines:
        m = re.match(r"^(\s*)MsgBox\s+(.*)$", line)
        if m:
            body.append(f'{m.group(1)}FileAppend({m.group(2)}, "*")')
        else:
            body.append(line)
    # `#Requires` has to stay the first line of the script.
    if head and head[0].lstrip().startswith("#Requires"):
        head = [head[0], "#NoTrayIcon"] + head[1:]
    else:
        head = ["#NoTrayIcon"] + head
    return "\n".join(head) + "\n" + PRELUDE + "\n".join(body) + "\n"


def the_answer_of_the_reference(exe, script, cwd):
    path = os.path.join(cwd, "case.ahk")
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(script)
    try:
        p = subprocess.run(
            [exe, "/ErrorStdOut", path],
            capture_output=True,
            timeout=10,
            cwd=cwd,
        )
    except subprocess.TimeoutExpired:
        return "TIMEOUT"
    err = p.stderr.decode("utf-8", "replace").strip()
    if err:
        first = err.split("\n")[0]
        # The prefix of the reference is "path (line) : ==> ".
        if " : ==> " in first:
            first = first.split(" : ==> ", 1)[1]
        return "LOADERR " + first
    return p.stdout.decode("utf-8", "replace")


def the_answer_of_the_tree(ahk, script, dialect):
    try:
        p = subprocess.run(
            [ahk, f"--dialect={dialect}", "--timeout=6"],
            input=script.encode("utf-8"),
            capture_output=True,
            timeout=15,
        )
    except subprocess.TimeoutExpired:
        return "TIMEOUT"
    try:
        r = json.loads(p.stdout.decode("utf-8"))
    except Exception:
        return f"(no report) rc={p.returncode}"
    if r.get("ok"):
        return "".join(r.get("output", []))
    return "FAIL " + (r.get("error") or "").split("\n")[0]


def the_same(a, b):
    return a.strip() == b.strip()


def in_a_code_span(text):
    """The answer in a code span of a table of markdown."""
    return "`" + text.strip().replace("`", "'").replace("|", "\\|") + "`"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--reference", required=True, help="the official AutoHotkey64.exe of the v2.1")
    ap.add_argument("--ahk", default=DEFAULT_AHK, help="the runner of the tree")
    ap.add_argument("--only", default=None, help="only the cases whose label carries this text")
    ap.add_argument(
        "--dialects",
        default="v2.1",
        help="the columns to compare; the v2 column needs the real v2.0.33 "
        "binary, because the v2.1 keeps its own syntax in the compatibility mode",
    )
    ap.add_argument("--markdown", default=None, help="write the table of the answers here")
    args = ap.parse_args()
    columns = tuple(args.dialects.split(","))

    same = []
    different = []
    skipped = []
    with tempfile.TemporaryDirectory() as cwd:
        for label, script, dialects in CASES:
            if args.only and args.only not in label:
                continue
            if any(word in script for word in MAKES_A_WINDOW) or label in NOT_COMPARED:
                skipped.append(label)
                print(f"{label:38} --    skipped: it makes a window or is not compared")
                continue
            for d in columns:
                if d not in dialects:
                    continue
                text = the_script_of_the_case(script)
                if d == "v2" and "#Requires" not in text:
                    # The reference answers the v2.1 mode by default; the v2
                    # column is the compatibility mode of the v2.1.
                    text = text.replace(
                        "#NoTrayIcon", "#NoTrayIcon\n#Requires AutoHotkey 2.0", 1
                    )
                reference = the_answer_of_the_reference(args.reference, text, cwd)
                tree = the_answer_of_the_tree(args.ahk, text, d)
                if the_same(reference, tree):
                    same.append((label, d, reference))
                    print(f"{label:38} {d:5} same {reference.strip()[:90]!r}")
                else:
                    different.append((label, d, reference, tree))
                    print(f"{label:38} {d:5} DIFF")
                    print(f"{'':38} ref  {reference.strip()[:160]!r}")
                    print(f"{'':38} tree {tree.strip()[:160]!r}")
    print(f"same={len(same)} different={len(different)} skipped={len(skipped)}")

    if args.markdown:
        lines = []
        lines.append("| The case | The answer of the reference | The answer of the tree |")
        lines.append("|---|---|---|")
        for label, d, reference, tree in different:
            lines.append(
                f"| {label} ({d}) | {in_a_code_span(reference)} | {in_a_code_span(tree)} |"
            )
        lines.append("")
        lines.append("## The cases that answer the same")
        lines.append("")
        lines.append(", ".join(f"{label} ({d})" for label, d, _ in same) or "(none)")
        lines.append("")
        lines.append("## The cases that were not run")
        lines.append("")
        lines.append(", ".join(skipped) or "(none)")
        lines.append("")
        with open(args.markdown, "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(lines))


if __name__ == "__main__":
    sys.exit(main())
