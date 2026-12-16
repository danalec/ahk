#!/usr/bin/env python3
r"""The shapes that are left of the poison of the v1, measured on the official
binary of v1.1.37.02 and on this tree.

    python scripts/v1-poison-probes/measure.py [--only <shape>]

WHAT is measured (`docs/pending.md`, the bucket of the divergences of the v1):
the poison of the item of a list that is not there is carried, and what is
left of it is four shapes:

| the shape | what it asks |
| --- | --- |
| `collapse` | a line of a comma whose statement holds a hole, with the
targets and the statements that the carried case does not cover: three
statements, a member, an item, a first target that is an item, a call as the
first statement, the hole inside a call that is an argument, the line of a
`try`, and a line under an `if` |
| `dynamic` | the call of the v1 through a value that is not the member
`.Call`: `g.(1)` and `F.(1)` -- the parse of the shape is measured first |
| `builtin` | the call of a built-in whose argument is a hole: `StrLen(())`,
`Func("StrLen").Call(())`, `StrLen((1,,2))` |
| `spread` | the hole beside the spread of an array: `g.Call((), a*)`, the
spread alone, and the hole AFTER the spread |

ALREADY MEASURED, reused here from the untracked folder
`scripts/v1-rest3-probes/` of the worktree `feat-v1-rest3` (read-only; it is
not this worktree's):

* `spread`, through a value with `.Call`: `e3-call-spread-and-a-hole` (the
  official answers `8 call-spread-and-a-hole x=[]`) and the cases 1..6 of
  `e1-spread` (batch3.log);
* `builtin`, through `.Call` and with no list: `e4-builtin-through-a-call`
  and `n1-builtin-holes` (batch3.log, batch4.log).

Those probes answer for the OFFICIAL only: the folder has no answer of the
tree, so the tree side of the reused cases is measured here with the same
lines, and the answer of the official is checked against the recorded one.

HOW: the official runs through `scripts/h5-threads-probes/launcher.py` only
(a desktop of its own), with `/ErrorStdOut` so that a failure that is not in a
`try` answers its text in the file of the standard error instead of opening a
dialog; the tree runs headless (`target/release/ahk.exe --dialect=v1
--auto-ok`) and answers its report as JSON -- the run, what it wrote and the
variables. Both write their answer into `answer.txt` of this folder: the
answer is the text the two have to agree on, and the refusal is the text of
the load when the script does not load.

The launcher gives the probe a standard output of its own only when a harness
asks for a file: a probe of the official is started with the console hidden
and no standard handle, and the answer goes to a FILE of the probe.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
sys.path.insert(0, str(REPO / "scripts"))

import reference_binaries  # noqa: E402
import probe_through_the_launcher  # noqa: E402

TREE = REPO / "target" / "release" / "ahk.exe"
ANSWER = HERE / "answer.txt"

# The functions, the class and the values that every probe of the poison
# knows: `F` and `G` write that they ran, `K` writes its two parameters, and
# the class writes that its method ran. What ran comes before the answer of
# the case, in order, in the same file.
HEAD = """\
F() {
  FileAppend, % "F;", %out%
  return "f"
}
G() {
  FileAppend, % "G;", %out%
  return "g"
}
K(a, b) {
  FileAppend, % "K a=[" a "] b=[" b "];", %out%
  return "k"
}
class C {
  Method() {
    FileAppend, % "M;", %out%
    return "m"
  }
}
H(a) {
  FileAppend, % "H a=[" a "];", %out%
  return "h"
}
f := new C
g := Func("F")
out := A_ScriptDir "\\answer.txt"
FileDelete, %out%
"""

# The cases: the shape, the name of the probe, the official answer that the
# folder `feat-v1-rest3` recorded for it (None when it did not measure it),
# and the lines of the case. The lines of a probe are the same under the two:
# only the answer of the official of the reused ones is taken as recorded.
CASES = [
    # -- the collapse of a line whose operand is absent. -------------------
    (
        "collapse", "three-statements", None,
        'x := 9, z := 7\ny := 5, q := 1, x := ()\n'
        'FileAppend, % "[y=" y " q=" q " x=" x "]`n", %out%\n',
    ),
    (
        "collapse", "member-target", None,
        'a := {p: 7}\ny := 5, a.p := ()\n'
        'FileAppend, % "[y=" y " p=" a.p "]`n", %out%\n',
    ),
    (
        "collapse", "item-target", None,
        'a := [7, 8]\ny := 5, a[1] := ()\n'
        'FileAppend, % "[y=" y " a1=" a[1] "]`n", %out%\n',
    ),
    (
        "collapse", "first-target-is-an-item", None,
        'a := [7, 8]\nx := 9\na[1] := 5, x := ()\n'
        'FileAppend, % "[a1=" a[1] " x=" x "]`n", %out%\n',
    ),
    (
        "collapse", "first-statement-is-a-call", None,
        'x := 9\nF(), x := ()\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    (
        "collapse", "hole-inside-a-call-argument", None,
        'x := 9\ny := 5, x := K((), F())\n'
        'FileAppend, % "[y=" y " x=" x "]`n", %out%\n',
    ),
    (
        "collapse", "the-line-of-a-try", None,
        'x := 9\ntry {\n  y := 5, x := ()\n}\n'
        'FileAppend, % "[y=" y " x=" x "]`n", %out%\n',
    ),
    (
        "collapse", "a-line-under-an-if", None,
        'x := 9\nif (1)\n  y := 5, x := ()\n'
        'FileAppend, % "[y=" y " x=" x "]`n", %out%\n',
    ),
    # -- the call through a value that is not `.Call`. ---------------------
    # The v1 calls a `Func` VALUE through the `.()`, and a function NAME
    # through `.()` is not called at all: the two are measured apart, because
    # a refusal of the load of the first would hide the answer of the second.
    (
        "dynamic", "a-value-of-func-is-called", None,
        'x := g.(1)\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    (
        "dynamic", "the-name-of-a-function-is-not-called", None,
        'x := H.(1)\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    (
        "dynamic", "a-value-of-func-called-with-no-argument", None,
        'x := g.()\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    (
        "dynamic", "a-value-of-func-called-with-a-hole", None,
        'x := g.(())\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    # -- the call through a built-in. --------------------------------------
    (
        "builtin", "strlen-of-a-hole", None,
        'x := StrLen(())\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    (
        "builtin", "strlen-of-an-item-of-a-list", None,
        'x := StrLen((1,,2))\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    # The line of the case 6 of `e4-builtin-through-a-call`.
    (
        "builtin", "func-of-strlen-of-a-hole", "6 func-of-builtin-hole x=[1]",
        'x := Func("StrLen").Call(1,,2)\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    # -- the call with a spread. -------------------------------------------
    # Measured here: the hole BEFORE the spread and the spread alone.
    (
        "spread", "hole-before-a-spread", None,
        'a := [1, 2]\nx := g.Call((), a*)\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    (
        "spread", "spread-alone", None,
        'a := [1, 2]\nx := g.Call(a*)\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    # The line of `e3-call-spread-and-a-hole`, and the case 2 of `e1-spread`.
    (
        "spread", "hole-after-a-spread", "8 call-spread-and-a-hole x=[]",
        'a := [1, 2]\nx := g.Call(a*, 1,,2)\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
    (
        "spread", "call-spread-made", "2 call-spread x=[f]",
        'a := [1, 2]\nx := g.Call(a*)\nFileAppend, % "[x=" x "]`n", %out%\n',
    ),
]


def the_script(body):
    """The script of a probe: the head and the lines of the case."""
    return HEAD + body


def _without_the_file(source):
    """The refusal of the official, with no path and no line of the file."""
    kept = []
    for line in source.replace("\r\n", "\n").split("\n"):
        text = line.strip()
        if not text:
            continue
        if text.startswith("--->") or text.startswith("Error"):
            kept.append(text.lstrip("-> \t"))
        elif text.startswith("Specifically: "):
            kept.append(text)
        elif len(text) > 2 and text[0].isdigit() and ": " in text[:5]:
            continue
        elif text.startswith("The program will exit"):
            continue
    return "\n".join(kept)


def run_the_official(binary, script):
    """What the official answers: the file of the probe, or the refusal."""
    if ANSWER.exists():
        ANSWER.unlink()
    run = probe_through_the_launcher.run_a_probe(
        binary,
        script,
        timeout_ms=15000,
        switches=["/ErrorStdOut"],
        stderr_file=HERE / "stderr.txt",
        answer_file=ANSWER,
        report_file=HERE / "report.json",
    )
    answer = run.answer or ""
    if run.timed_out:
        kind, refusal = "timeout", ""
    elif not run.ran:
        kind, refusal = "not-run", run.stderr.strip()
    elif answer:
        kind, refusal = "answer", ""
    else:
        kind = "refusal" if run.stderr.strip() else "silent"
        refusal = _without_the_file(run.stderr) if run.stderr.strip() else ""
    return {
        "kind": kind,
        "answer": answer,
        "refusal": refusal,
        "exit_code": run.exit_code,
        "violations": run.violations,
    }


def run_the_tree(binary, script):
    """What the tree answers: the same file, or the refusal of the tree.

    The runner of the tree answers its report as JSON on the standard
    output: a script that does not load is refused there (with `ok` false and
    the error of the load), and a script that runs writes the same file the
    official writes.
    """
    if ANSWER.exists():
        ANSWER.unlink()
    if not binary.exists():
        return {
            "kind": "no-binary", "answer": "", "refusal": f"{binary} is not built",
            "exit_code": None, "violations": [],
        }
    done = subprocess.run(
        [str(binary), "--dialect=v1", "--auto-ok", str(script)],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
        timeout=60, cwd=str(HERE),
    )
    report = None
    for line in reversed(done.stdout.strip().split("\n")):
        line = line.strip()
        if line.startswith("{"):
            try:
                report = json.loads(line)
                break
            except ValueError:
                continue
    answer = ANSWER.read_text(encoding="utf-8", errors="replace") if ANSWER.exists() else ""
    if report is None:
        kind, refusal = "refusal", (done.stderr.strip() or done.stdout.strip())
    elif not report.get("ok"):
        error = str(report.get("error") or "the script failed")
        line = report.get("error_line")
        if line is not None:
            error += f" (line {line})"
        kind, refusal = "refusal", error
    else:
        kind = "answer" if answer else "silent"
        refusal = ""
    return {
        "kind": kind,
        "answer": answer,
        "refusal": refusal,
        "exit_code": done.returncode,
        "violations": [],
    }


def the_same(official, tree):
    """Whether the two answers agree: the answer, or that both refuse."""
    if official["kind"] != tree["kind"]:
        return False
    if official["kind"] == "answer":
        return official["answer"] == tree["answer"]
    return True


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", default=None,
                        help="the shape: collapse, dynamic, builtin or spread")
    parser.add_argument("--official", default=None, help="the binary of the v1")
    args = parser.parse_args()

    official_binary = Path(args.official) if args.official else reference_binaries.the_v1()
    # A full run writes every probe of `CASES`: a probe of this folder that
    # the cases no longer name is one of an earlier shape of the harness, and
    # it is taken out so that the folder always holds what the run measured.
    if args.only is None:
        named = {f"probe-{shape}-{name}.ahk" for shape, name, _, _ in CASES}
        for stale in HERE.glob("probe-*.ahk"):
            if stale.name not in named:
                stale.unlink()
    rows = []
    for shape, name, recorded, body in CASES:
        if args.only and args.only != shape:
            continue
        script = HERE / f"probe-{shape}-{name}.ahk"
        script.write_text(the_script(body), encoding="utf-8", newline="\r\n")
        official = run_the_official(official_binary, script)
        tree = run_the_tree(TREE, script)
        row = {
            "shape": shape, "name": name, "script": script.name,
            "recorded": recorded, "official": official, "tree": tree,
            "agree": the_same(official, tree),
        }
        rows.append(row)
        verdict = "MATCH" if row["agree"] else "DIVERGES"
        print(f"{verdict:9} {shape:9} {name}")
        print(f"  official: {official['kind']:8} {official['answer']!r} {official['refusal']!r}")
        print(f"  tree    : {tree['kind']:8} {tree['answer']!r} {tree['refusal']!r}")
        if recorded is not None:
            print(f"  recorded: {recorded!r}")
        if official["violations"]:
            print(f"  VIOLATIONS: {official['violations']}")

    out = HERE / (f"results-{args.only}.json" if args.only else "results.json")
    out.write_text(json.dumps(rows, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"\nthe rows are in {out}")
    return 0 if all(row["agree"] for row in rows) else 1


if __name__ == "__main__":
    sys.exit(main())
