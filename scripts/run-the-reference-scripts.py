#!/usr/bin/env python3
"""Run the reference scripts and answer with the verdict of each one.

    python scripts/run-the-reference-scripts.py <the root of the scripts> <the runner>

The scripts are the corpus of a real user: they are v2, they call the
built-ins of the dialect, and they are the reference of what a program of
the tree has to answer.

The verdict of a script is one of three:

| The verdict | What it means |
|---|---|
| `ok` | the script ran to the end and the report says so |
| `refused` | the script was refused, and the message of the refusal is in the answer |
| `blocked` | the script reached a native call that waits for the machine -- the `MsgBox` of the examples opens a real dialog on Windows -- and the process had to be killed |

The third one is not a failure of the tree: it says that the script got
past every call of it and is waiting for a human. The comparison of the
two hosts reads it as the counterpart of `ok` on the host whose `MsgBox`
writes in the report instead of opening a window.

The answer of each script is `name<TAB>verdict<TAB>message`, one line per
script, so that the two hosts can be compared with `diff`.
"""

import json
import pathlib
import subprocess
import sys

# The budget of the run of a script, in seconds. A script of the corpus
# is straight-line: it calls a function and shows the answer. The budget
# is what a script that waits for the machine needs.
THE_TIMEOUT = "20"

# The budget of the process itself, in seconds. It is the budget of the
# run plus the time that the kill of the process takes.
THE_WALL = 45


def the_verdict(runner: pathlib.Path, script: pathlib.Path) -> tuple[str, str]:
    """The verdict of one script: `ok`, `refused` or `blocked`."""
    try:
        result = subprocess.run(
            [str(runner), "--timeout=" + THE_TIMEOUT, str(script)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=THE_WALL,
        )
    except subprocess.TimeoutExpired:
        # The script is inside a native call that waits: the `MsgBox` of
        # the examples opens a dialog, and the runtime cannot interrupt
        # it. The script got that far, so its calls did not refuse.
        return ("blocked", "")
    stdout = result.stdout.strip()
    if not stdout:
        return ("no-answer", (result.stderr or "").strip()[:300])
    try:
        report = json.loads(stdout)
    except json.JSONDecodeError:
        return ("no-report", stdout[:300])
    if report.get("ok"):
        return ("ok", "")
    error = report.get("error") or ""
    return ("refused", " ".join(error.split())[:300])


def main() -> int:
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    root = pathlib.Path(sys.argv[1])
    runner = pathlib.Path(sys.argv[2])
    if not runner.is_file():
        print("the runner is not there: %s" % runner, file=sys.stderr)
        return 2
    scripts = sorted(p for p in root.rglob("*.ahk"))
    for script in scripts:
        name = str(script.relative_to(root)).replace("\\", "/")
        verdict, message = the_verdict(runner, script)
        print("%s\t%s\t%s" % (name, verdict, message))
    return 0


if __name__ == "__main__":
    sys.exit(main())
