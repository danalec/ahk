#!/usr/bin/env python3
"""Run the probes of the exports of the AHK_H through the launcher.

    python scripts/h8-probes/run.py                  # every probe
    python scripts/h8-probes/run.py v1-instance      # one probe

Every probe is one process on a desktop of its own (see
`scripts/h5-threads-probes/launcher.py`): the process is the host of
`host.py`, which loads the dll of a release of the fork and calls its
exports. The answer of a probe is `reports/<name>.answer.json` plus the
`reports/<name>.json` of the launcher. Nothing of a probe may appear on the
interactive desktop: the runner prints the violations of each run and exits
1 when one of them is not empty.
"""

import json
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PROJECT = pathlib.Path(r"C:\Users\danalec\Documents\src\ahk-project")
LAUNCHER = ROOT / "scripts/h5-threads-probes/launcher.py"

# The dll of each release: the exports of the v1-H take no id of a thread,
# and the ones of the v2-H take it last.
DLLS = {
    "v1": PROJECT / "ahkdll-v1-release/x64w/AutoHotkey.dll",
    "v2": PROJECT / "ahkdll-v2-release/x64w/AutoHotkey.dll",
}

REPORTS = HERE / "reports"

# How long each probe may take before the launcher kills it. A probe whose
# call hangs is killed at its timeout: the answer file keeps the steps that
# came before the call.
TIMEOUTS = {
    "v1-instance": 25000,
    "v1-post-missing": 12000,
    "v1-post-few": 12000,
    "v1-executeline-number": 12000,
    "v1-pause-on": 12000,
    "v1-terminate": 15000,
    "v1-reload": 20000,
    "v1-two": 20000,
    "v1-addfile": 15000,
    "v2-thread": 30000,
    "v2-post-missing": 12000,
    "v2-function-unknown": 10000,
    "v2-post-unknown": 10000,
    "v2-assign-live": 12000,
    "v2-pause": 15000,
    "v2-ended": 20000,
    "v2-broken": 15000,
    "v2-two": 20000,
}
THE_DEFAULT_TIMEOUT = 15000


def the_line_of_an_answer(answer):
    """One line per step: what the step was and what it answered."""
    lines = []
    for step in answer.get("steps", []):
        label = step["label"]
        if "answer" in step:
            value = step["answer"]
            if "text" in value:
                shown = f"text {value['text']!r}"
            elif value.get("null"):
                shown = "NULL"
            elif "hex" in value:
                shown = f"{value['value']} ({value['hex']})"
            else:
                shown = str(value.get("value"))
            lines.append(f"  {label}: {shown}")
        elif "error" in step:
            lines.append(f"  {label}: ERROR {step['error']}")
        elif "sleep" in step:
            lines.append(f"  {label}: slept {step['sleep']} ms")
        elif "note" in step:
            lines.append(f"  # {step['note']}")
    lines.append(f"  ended={answer.get('ended')}")
    return "\n".join(lines)


def the_texts_of_the_probe_desktop(report):
    """The windows the probe made on its own desktop, with the text of their
    controls: that is where a message box of the fork keeps its message."""
    out = []
    desktop = report.get("probe_desktop") or {}
    for window in desktop.get("windows") or []:
        children = window.get("children") or []
        out.append(
            f"  window {window.get('class')!r} {window.get('title')!r}: {children}"
        )
    return "\n".join(out)


def run(name, scenarios):
    kind = scenarios[name]["kind"]
    dll = DLLS[kind]
    answer_path = REPORTS / f"{name}.answer.json"
    report_path = REPORTS / f"{name}.json"
    result = subprocess.run(
        [
            sys.executable,
            str(LAUNCHER),
            "--exe",
            sys.executable,
            "--script",
            str(HERE / "host.py"),
            "--arg",
            str(dll),
            "--arg",
            name,
            "--arg",
            str(answer_path),
            "--report",
            str(report_path),
            "--timeout-ms",
            str(TIMEOUTS.get(name, THE_DEFAULT_TIMEOUT)),
        ],
        capture_output=True,
        text=True,
    )
    print(result.stdout.strip() or result.stderr.strip())
    if answer_path.exists():
        answer = json.loads(answer_path.read_text(encoding="utf-8"))
        print(the_line_of_an_answer(answer))
    else:
        print(f"--- {name}: no answer file")
    if report_path.exists():
        report = json.loads(report_path.read_text(encoding="utf-8"))
        texts = the_texts_of_the_probe_desktop(report)
        if texts:
            print("--- the windows of the probe desktop")
            print(texts)
    return result.returncode


def main():
    sys.path.insert(0, str(HERE))
    import host  # the scenarios; importing it starts nothing

    REPORTS.mkdir(exist_ok=True)
    arguments = sys.argv[1:]
    skipped = []
    while "--skip" in arguments:
        at = arguments.index("--skip")
        skipped.append(arguments[at + 1])
        del arguments[at : at + 2]
    names = arguments or [name for name in host.SCENARIOS if name not in skipped]
    codes = {}
    for name in names:
        if name not in host.SCENARIOS:
            print(f"unknown probe: {name}")
            return 2
        print(f"=== {name}")
        codes[name] = run(name, host.SCENARIOS)
    bad = {name: code for name, code in codes.items() if code != 0}
    if bad:
        print(f"the runs that were not clean: {bad}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
