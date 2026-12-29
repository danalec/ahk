#!/usr/bin/env python3
"""Run the probes of the decision D6 through the launcher of the threads.

    python scripts/d6-proxy-probes/run.py                # every probe
    python scripts/d6-proxy-probes/run.py d6-names       # one probe

Every probe is one process on a desktop of its own (see `launcher.py` of
`scripts/h5-threads-probes`), and the answer of a probe is the file
`<name>.txt` next to it plus the `<name>.json` of the launcher. Nothing of a
probe may appear on the interactive desktop: the runner prints the violations
of each run and exits 1 when one of them is not empty.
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

# The two releases of the fork: the binaries that carry the module of the
# threads, which the headless builds do not.
V1 = PROJECT / "ahkdll-v1-release/x64w/AutoHotkey.exe"
V2 = PROJECT / "ahkdll-v2-release/x64w/AutoHotkey.exe"

# The probes, and how long each one may take before the launcher kills it.
PROBES = {
    "d6-names": (V2, 15000),
    "d6-objshare-text": (V2, 12000),
    "d6-threadobj": (V2, 25000),
    "d6-threadobj-type": (V2, 15000),
    "d6-threadobj-exitapp": (V2, 15000),
    "d6-threadobj-arity4": (V2, 12000),
    "d6-parentthread": (V2, 20000),
    "d6-h1-threadobj": (V1, 10000),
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
