#!/usr/bin/env python3
"""Run the probes of the tree.

    python scripts/h5-critical-probes/run-tree.py                # every probe
    python scripts/h5-critical-probes/run-tree.py tree-h1-names  # one probe

A probe of the tree runs with `target/debug/ahk.exe --dialect=h1|h2
--auto-ok`, and its answer is the standard output, the standard error, the
exit code and the file `<probe>.txt` beside it.
"""

import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
TREE = ROOT / "target/debug/ahk.exe"

PROBES = {
    "tree-h1-criticalsection": ("h1", 20000),
    "tree-h1-criticalobject": ("h1", 20000),
    "tree-h1-createscript": ("h1", 20000),
    "tree-h1-turns": ("h1", 60000),
    # The counter of the page on the threads of the tree: the number of the
    # increments of a thread is given on the command line.
    "tree-h1-counter": ("h1", 300000),
    "tree-h2-criticalsection": ("h2", 20000),
    "tree-h2-criticalobject": ("h2", 20000),
    "tree-h2-createscript": ("h2", 20000),
    "tree-h2-turns": ("h2", 60000),
}


def run(name):
    dialect, timeout_ms = PROBES[name]
    script = HERE / f"{name}.ahk"
    out = HERE / f"{name}.txt"
    if out.exists():
        out.unlink()
    answer = subprocess.run(
        [
            str(TREE),
            f"--dialect={dialect}",
            "--auto-ok",
            str(script),
        ],
        capture_output=True,
        text=True,
        timeout=timeout_ms / 1000,
    )
    print(f"exit={answer.returncode}")
    if answer.stdout.strip():
        print("--- stdout")
        print(answer.stdout.rstrip())
    if answer.stderr.strip():
        print("--- stderr")
        print(answer.stderr.rstrip())
    if out.exists():
        print(f"--- {name}.txt")
        print(out.read_text(encoding="utf-8", errors="replace").rstrip())
    else:
        print(f"--- {name}.txt is not there")
    return answer.returncode


def main():
    names = sys.argv[1:] or list(PROBES)
    for name in names:
        if name not in PROBES:
            print(f"unknown probe: {name}")
            return 2
        print(f"=== {name}")
        run(name)
    return 0


if __name__ == "__main__":
    sys.exit(main())
