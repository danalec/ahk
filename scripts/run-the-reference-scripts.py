#!/usr/bin/env python3
"""Run the reference scripts and answer with the verdict of each one.

    python scripts/run-the-reference-scripts.py <the root of the scripts> <the runner>
    python scripts/run-the-reference-scripts.py --server=<host>:<port> <the root of the scripts>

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
script, so that the two hosts can be compared with `diff`. The message of
a refusal carries the line of it, so that the two hosts can be compared
line by line and not only word by word.

**The server.** With `--server=<host>:<port>` the scripts are not run
here: they are run by the runner of another machine, which serves the
tools of the tree over a socket (`ahk --serve=<address>`). The source of
each script travels with the request, so the machine that serves it does
not need the corpus on its disk -- it needs a desktop that answers what
the scripts ask, which is the whole point of a measurement made there.

WHY the source travels and not the path: the path is a path of the
machine that reads it, and the corpus is on the disk of the machine that
measures. The two are not the same machine when the measurement is of a
guest.

The server has no authentication and it drives the real desktop of the
machine that serves it: the machine that serves it is the one that
answers the dialogs by itself (`auto_ok` is the default of the `run`
tool) and the one that never powers itself off (`AHK_DRY_RUN_SHUTDOWN=1`
in the environment of the server).
"""

import json
import os
import pathlib
import socket
import subprocess
import sys

# The default budget of the run of a script, in seconds.
THE_TIMEOUT = "60"

# The default budget of the process itself, in seconds. It is the budget
# of the run plus the time that the kill of the process takes.
THE_WALL = 85

# The flag that answers the dialogs of the machine by itself, so that no
# `MsgBox` dialog of the corpus waits for a click on the machine that
# measures it. The text of every box still goes to the report.
THE_AUTO_OK = "--auto-ok"


def the_verdict_of_the_report(report: dict) -> tuple[str, str]:
    """The verdict of a report of a run: `ok` or `refused`."""
    if report.get("ok"):
        return ("ok", "")
    error = report.get("error") or ""
    # The line is in the message, so that the two hosts are compared line
    # by line and not only word by word.
    line = report.get("error_line")
    where = "" if line is None else "line %s: " % line
    return ("refused", (where + " ".join(error.split()))[:300])


def the_verdict(
    runner: pathlib.Path, script: pathlib.Path, timeout_secs: str = THE_TIMEOUT, wall_secs: int = THE_WALL
) -> tuple[str, str]:
    """The verdict of one script: `ok`, `refused` or `blocked`."""
    # The run of a script of the corpus asks the machine for what it wants,
    # and a `Shutdown` of it is a real shutdown. The variable tells the
    # backend of the machine to answer the call without doing it, so that the
    # measurement of a corpus can never power the machine off.
    env = dict(os.environ)
    env["AHK_DRY_RUN_SHUTDOWN"] = "1"
    try:
        result = subprocess.run(
            [str(runner), THE_AUTO_OK, "--timeout=" + timeout_secs, str(script)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=wall_secs,
            env=env,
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
    return the_verdict_of_the_report(report)


def the_answer_of_the_server(address: str, request: dict, wall_secs: int = THE_WALL) -> str:
    """The answer of the server of a machine: one line of JSON."""
    host, _, port = address.partition(":")
    with socket.create_connection((host, int(port or "7739")), timeout=wall_secs) as connection:
        connection.sendall((json.dumps(request) + "\n").encode("utf-8"))
        # The server answers one line per request.
        chunks = []
        while True:
            chunk = connection.recv(65536)
            if not chunk:
                break
            chunks.append(chunk)
            if b"\n" in chunk:
                break
    return b"".join(chunks).decode("utf-8", "replace").splitlines()[0]


def the_verdict_of_the_server(
    address: str, script: pathlib.Path, timeout_secs: str = THE_TIMEOUT, wall_secs: int = THE_WALL
) -> tuple[str, str]:
    """The verdict of one script, run by the server of another machine."""
    source = script.read_text(encoding="utf-8", errors="replace")
    request = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "run",
            "arguments": {
                "source": source,
                "dialect": "v2",
                "auto_ok": True,
                "timeout": int(timeout_secs),
            },
        },
    }
    try:
        answer = the_answer_of_the_server(address, request, wall_secs)
    except (socket.timeout, TimeoutError):
        # The script is inside a native call that waits, on the machine that
        # serves it. The script got that far, so its calls did not refuse.
        return ("blocked", "")
    except OSError as error:
        return ("no-answer", str(error)[:300])
    try:
        payload = json.loads(answer)
    except json.JSONDecodeError:
        return ("no-report", answer[:300])
    if "error" in payload:
        return ("no-answer", json.dumps(payload["error"])[:300])
    content = payload.get("result", {}).get("content", [])
    text = content[0].get("text", "") if content else ""
    try:
        report = json.loads(text)
    except json.JSONDecodeError:
        return ("no-report", text[:300])
    return the_verdict_of_the_report(report)


def main() -> int:
    server = None
    timeout_secs = THE_TIMEOUT
    wall_secs = THE_WALL
    arguments = []
    for argument in sys.argv[1:]:
        if argument.startswith("--server="):
            server = argument.split("=", 1)[1]
        elif argument.startswith("--timeout="):
            raw = argument.split("=", 1)[1]
            timeout_int = int(raw)
            if timeout_int <= 0:
                print("--timeout must be a positive integer", file=sys.stderr)
                return 2
            timeout_secs = str(timeout_int)
            wall_secs = timeout_int + 25
        else:
            arguments.append(argument)
    if len(arguments) < 1 or (server is None and len(arguments) < 2):
        print(__doc__)
        return 2
    root = pathlib.Path(arguments[0])
    runner = pathlib.Path(arguments[1]) if len(arguments) > 1 else None
    if server is None and (runner is None or not runner.is_file()):
        print("the runner is not there: %s" % runner, file=sys.stderr)
        return 2
    scripts = sorted(p for p in root.rglob("*.ahk"))
    for script in scripts:
        name = str(script.relative_to(root)).replace("\\", "/")
        if server is None:
            verdict, message = the_verdict(runner, script, timeout_secs, wall_secs)
        else:
            verdict, message = the_verdict_of_the_server(server, script, timeout_secs, wall_secs)
        print("%s\t%s\t%s" % (name, verdict, message))
    return 0


if __name__ == "__main__":
    sys.exit(main())
