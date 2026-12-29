#!/usr/bin/env python3
"""Run the probes of `CriticalSection`, `CriticalObject` and `CreateScript`
through the launcher.

    python scripts/h5-critical-probes/run.py                # every probe
    python scripts/h5-critical-probes/run.py probe-h1-names # one probe

Every probe is one process on a desktop of its own (see `launcher.py` of
`scripts/h5-threads-probes`), and the answer of a probe is the file
`probe-<name>.txt` next to it plus the `probe-<name>.json` of the launcher.
Nothing of a probe may appear on the interactive desktop: the runner prints
the violations of each run and exits 1 when one of them is not empty.
"""

import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
PROJECT = pathlib.Path(r"C:\Users\danalec\Documents\src\ahk-project")
LAUNCHER = (
    PROJECT
    / "ahk/.worktrees/feat-ahk-h-extensions/scripts/h5-threads-probes/launcher.py"
)

# The two releases of the fork: the binaries decide.
V1 = PROJECT / "ahkdll-v1-release/x64w/AutoHotkey.exe"
V2 = PROJECT / "ahkdll-v2-release/x64w/AutoHotkey.exe"

# The probes, and how long each one may take before the launcher kills it.
PROBES = {
    "probe-h1-names": (V1, 10000),
    "probe-h1-criticalsection": (V1, 10000),
    "probe-h1-criticalsection-delete": (V1, 10000),
    "probe-h1-criticalsection-foreign": (V1, 10000),
    "probe-h1-criticalsection-object": (V1, 10000),
    "probe-h1-criticalsection-shapes": (V1, 10000),
    "probe-h1-criticalsection-empty": (V1, 10000),
    "probe-h1-criticalsection-text": (V1, 10000),
    "probe-h1-criticalsection-two": (V1, 10000),
    "probe-h1-criticalobject": (V1, 10000),
    "probe-h1-criticalobject-unwrap": (V1, 10000),
    "probe-h1-criticalobject-empty": (V1, 10000),
    "probe-h1-criticalobject-text": (V1, 10000),
    "probe-h1-criticalobject-number": (V1, 10000),
    "probe-h1-criticalobject-modes": (V1, 10000),
    "probe-h1-criticalobject-mode3": (V1, 10000),
    "probe-h1-criticalobject-noarg": (V1, 10000),
    "probe-h1-createscript": (V1, 10000),
    "probe-h1-createscript-func": (V1, 10000),
    "probe-h1-createscript-shapes": (V1, 10000),
    "probe-h1-createscript-unknown": (V1, 10000),
    "probe-h1-createscript-lines": (V1, 10000),
    "probe-h1-createscript-two": (V1, 10000),
    "probe-h1-createscript-shape1": (V1, 10000),
    "probe-h1-createscript-shape2": (V1, 10000),
    "probe-h1-createscript-shape3": (V1, 10000),
    "probe-h1-createscript-shape4": (V1, 10000),
    "probe-h1-createscript-eofblank": (V1, 10000),
    "probe-h1-createscript-eofnonl": (V1, 10000),
    "probe-h1-createscript-include": (V1, 10000),
    "probe-h1-createscript-names": (V1, 10000),
    "probe-h1-createscript-names2": (V1, 10000),
    # The v1-H refuses a call with three parameters at the load and stays
    # with its dialog: the launcher kills it at the timeout, and the text of
    # the dialog is in the report.
    "probe-h1-createscript-arity": (V1, 10000),
    "probe-h1-createscript-path": (V1, 10000),
    "probe-h1-caps": (V1, 10000),
    "probe-h1-counter": (V1, 180000),
    "probe-h1-turns": (V1, 60000),
    "probe-h2-names": (V2, 10000),
    "probe-h2-control": (V2, 10000),
    "probe-h2-criticalsection": (V2, 10000),
    "probe-h2-criticalsection-exit": (V2, 10000),
    "probe-h2-criticalsection-delete": (V2, 10000),
    "probe-h2-criticalsection-foreign": (V2, 10000),
    "probe-h2-criticalsection-object": (V2, 10000),
    "probe-h2-criticalsection-shapes": (V2, 10000),
    "probe-h2-criticalobject": (V2, 10000),
    "probe-h2-criticalobject-unwrap": (V2, 10000),
    "probe-h2-criticalobject-text": (V2, 10000),
    "probe-h2-criticalobject-modes": (V2, 10000),
    "probe-h2-criticalobject-mode3": (V2, 10000),
    "probe-h2-criticalobject-noarg": (V2, 10000),
    "probe-h2-createscript": (V2, 10000),
    "probe-h2-createscript-func": (V2, 10000),
    "probe-h2-createscript-shapes": (V2, 10000),
    "probe-h2-createscript-unknown": (V2, 10000),
    "probe-h2-createscript-unknown2": (V2, 10000),
    "probe-h2-createscript-shape1": (V2, 10000),
    "probe-h2-createscript-shape2": (V2, 10000),
    "probe-h2-createscript-shape3": (V2, 10000),
    "probe-h2-createscript-shape4": (V2, 10000),
    "probe-h2-createscript-eofblank": (V2, 10000),
    "probe-h2-createscript-eofnonl": (V2, 10000),
    "probe-h2-createscript-include": (V2, 10000),
    "probe-h2-createscript-names": (V2, 10000),
    "probe-h2-createscript-noarg": (V2, 10000),
    "probe-h2-createscript-arity": (V2, 10000),
    "probe-h2-createscript-path": (V2, 10000),
    "probe-h2-caps": (V2, 10000),
    "probe-h2-counter": (V2, 180000),
    "probe-h2-turns": (V2, 60000),
}


def run(name):
    exe, timeout = PROBES[name]
    script = HERE / f"{name}.ahk"
    report = HERE / f"{name}.json"
    answer = subprocess.run(
        [
            sys.executable,
            str(LAUNCHER),
            "--exe",
            str(exe),
            "--script",
            str(script),
            "--report",
            str(report),
            "--timeout-ms",
            str(timeout),
        ],
        capture_output=True,
        text=True,
    )
    print(answer.stdout.strip() or answer.stderr.strip())
    out = HERE / f"{name}.txt"
    if out.exists():
        print(f"--- {name}.txt")
        print(out.read_text(encoding="utf-8", errors="replace").rstrip())
    else:
        print(f"--- {name}.txt is not there")
    return answer.returncode


def main():
    names = sys.argv[1:] or list(PROBES)
    codes = {}
    for name in names:
        if name not in PROBES:
            print(f"unknown probe: {name}")
            return 2
        print(f"=== {name}")
        codes[name] = run(name)
    bad = {name: code for name, code in codes.items() if code != 0}
    if bad:
        print(f"the runs that were not clean: {bad}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
