#!/usr/bin/env python3
"""Run the probes of the threads of the AHK_H through the launcher.

    python scripts/h5-threads-probes/run.py                # every probe
    python scripts/h5-threads-probes/run.py probe-h1-two   # one probe

Every probe is one process on a desktop of its own (see `launcher.py`),
and the answer of a probe is the file `probe-<name>.txt` next to it plus
the `probe-<name>.json` of the launcher. Nothing of a probe may appear on
the interactive desktop: the runner prints the violations of each run and
exits 1 when one of them is not empty.
"""

import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PROJECT = pathlib.Path(r"C:\Users\danalec\Documents\src\ahk-project")

# The two releases of the fork: the binary of the v1-H carries the module
# of the threads in a resource (the headless build of the fork does not),
# and the binary of the v2-H exports `NewThread`.
V1 = PROJECT / "ahkdll-v1-release/x64w/AutoHotkey.exe"
V2 = PROJECT / "ahkdll-v2-release/x64w/AutoHotkey.exe"

# The probes, and how long each one may take before the launcher kills it.
PROBES = {
    # The two smokes: the second one makes a window, so that the watcher of
    # the probe desktop has something to read and the watcher of the
    # interactive desktop has something to miss.
    "smoke-v1": (V1, 15000),
    "smoke-v1b": (V1, 15000),
    "probe-h1-thread": (V1, 15000),
    "probe-h1-file": (V1, 15000),
    "probe-h1-numeric": (V1, 15000),
    "probe-h1-two": (V1, 15000),
    # The variables of a thread of the v1-H: the reads and the writes of a
    # global, of a built-in variable and of a name that is not the name of a
    # variable.
    "probe-h1-thread-vars": (V1, 15000),
    "probe-h1-arity": (V1, 10000),
    "probe-h1-error": (V1, 10000),
    "probe-h1-direct": (V1, 15000),
    "probe-h1-names": (V1, 8000),
    "probe-h1-name-newthread": (V1, 8000),
    "probe-h1-name-threadobj": (V1, 8000),
    # The first parameter of `AhkThread` when it is not a script: the empty
    # text starts a thread, and a text that begins with a number hangs the
    # caller of the fork (the launcher kills it at the timeout).
    "probe-h1-extra": (V1, 12000),
    # A title in the place of `IsFile`: the caller of the fork hangs, and
    # the launcher kills it at the timeout.
    "probe-h1-title": (V1, 10000),
    "probe-h2-newthread": (V2, 15000),
    "probe-h2-handshake": (V2, 15000),
    # The `Wait` of `NewThread`: a bounded wait answers for a thread whose
    # script does not load, and the default wait never answers (the launcher
    # kills the probe at the timeout).
    "probe-h2-wait-bounded": (V2, 15000),
    "probe-h2-wait-forever": (V2, 15000),
    "probe-h2-two": (V2, 15000),
    "probe-h2-threadobj": (V2, 15000),
    "probe-h2-errors": (V2, 10000),
    # The variables of a thread of the v2-H: the runner asks the built-in
    # variables, which is the default of the probe. The two reads that hang
    # the caller are asked one at a time through the launcher, with
    # `--arg novar` and `--arg notaname`.
    "probe-h2-thread-vars": (V2, 12000),
    "probe-h2-names": (V2, 8000),
    # The arity of `NewThread`: the five parameters of its page load, and a
    # sixth is refused at the load (the probe writes no line at all).
    "probe-h2-arity5": (V2, 10000),
    "probe-h2-arity6": (V2, 10000),
}


def run(name):
    exe, timeout = PROBES[name]
    script = HERE / f"{name}.ahk"
    report = HERE / f"{name}.json"
    answer = subprocess.run(
        [
            sys.executable,
            str(HERE / "launcher.py"),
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
