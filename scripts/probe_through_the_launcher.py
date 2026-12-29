#!/usr/bin/env python3
"""Run a probe of a reference binary through the launcher of h5-threads-probes.

    python scripts/probe_through_the_launcher.py --exe <exe> --script <ahk> \
        [--timeout-ms 20000] [--switch <word> ...] [--arg <word> ...] \
        [--stdout-file <file>] [--stderr-file <file>] [--cwd <folder>] \
        [--report <json>]

    python scripts/probe_through_the_launcher.py --self-check

WHY: a reference binary that is started directly can open a window on the
desktop of the owner -- the exception handler of the fork opens its error
dialog even in the headless build, so `--headless` is not a protection. The
launcher (`scripts/h5-threads-probes/launcher.py`) makes a desktop that is not
the interactive one, starts the probe on it, watches the interactive desktop
for a window of the tree of the probe, kills the tree on a timeout and writes
a report. It is the only way a probe of a reference binary runs: this module
is the one place that knows how to call it, so that a harness does not start
a reference binary with `subprocess`.

A binary of the TREE (`target/debug/ahk.exe`, `target/release/ahk.exe`) is
not a reference binary: the runner of the tree is headless and opens nothing,
so a harness still starts it directly.

WHAT a harness gets back (`run_a_probe`): a `TheRun` with the answer of the
probe (`answer`, `stdout`, `stderr` -- read from the files the harness asked
for), the exit code of the probe (`exit_code`, `None` when the probe never
ran), `timed_out`, and the `violations` of the launcher. The launcher itself
answers 0 when nothing of the probe appeared on the interactive desktop, 2
when something did, 3 when the desktop could not be made (the probe did not
run) and 4 when the process could not be started.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
LAUNCHER = HERE / "h5-threads-probes" / "launcher.py"

# The exit codes of the launcher.
CLEAN = 0
A_WINDOW_REACHED_THE_INTERACTIVE_DESKTOP = 2
NO_DESKTOP = 3
NO_PROCESS = 4


class TheRun:
    """What one probe did, as the launcher reported it."""

    def __init__(self, report, launcher_code, answer=None, stdout="", stderr=""):
        self.report = report or {}
        self.launcher_code = launcher_code
        self.answer = answer
        self.stdout = stdout
        self.stderr = stderr
        self.ran = bool(self.report.get("ran"))
        self.exit_code = self.report.get("exit_code")
        self.timed_out = bool(self.report.get("timed_out"))
        self.violations = list(self.report.get("violations") or [])
        self.new_windows = list((self.report.get("watcher") or {}).get("new_windows") or [])
        self.probe_windows = list((self.report.get("probe_desktop") or {}).get("windows") or [])

    def the_texts_of_the_probe_desktop(self):
        """Every text of the windows of the probe desktop: titles and controls."""
        texts = []
        for window in self.probe_windows:
            if window.get("title"):
                texts.append(window["title"])
            for child in window.get("children") or []:
                texts.append(child)
        return texts

    def __repr__(self):
        return (
            f"TheRun(ran={self.ran} exit_code={self.exit_code} timed_out={self.timed_out} "
            f"violations={self.violations})"
        )


def _read(path):
    if path is None:
        return ""
    try:
        return pathlib.Path(path).read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def run_a_probe(
    exe,
    script,
    timeout_ms=20000,
    switches=(),
    args=(),
    cwd=None,
    stdout_file=None,
    stderr_file=None,
    report_file=None,
    answer_file=None,
    environment=None,
):
    """Run one probe of a reference binary through the launcher.

    `switches` are the switches of the binary and go before the script (an
    interpreter reads `/ErrorStdOut` or `--headless` only there); `args` are
    the arguments of the script and go after it. `stdout_file` and
    `stderr_file` are the files the probe writes its standard streams into:
    a probe that is started by the launcher has no console, and the launcher
    gives it a file instead. `answer_file` is a file the probe writes itself,
    and its text is the answer.
    """
    own_report = report_file is None
    if own_report:
        handle = tempfile.NamedTemporaryFile(prefix="ahk-probe-report-", suffix=".json",
                                             delete=False)
        handle.close()
        report_file = handle.name
    command = [
        sys.executable,
        str(LAUNCHER),
        "--exe",
        str(exe),
        "--script",
        str(script),
        "--report",
        str(report_file),
        "--timeout-ms",
        str(int(timeout_ms)),
    ]
    if cwd is not None:
        command += ["--cwd", str(cwd)]
    if stdout_file is not None:
        command += ["--stdout-file", str(stdout_file)]
    if stderr_file is not None:
        command += ["--stderr-file", str(stderr_file)]
    for word in switches:
        command += ["--switch", str(word)]
    for word in args:
        command += ["--arg", str(word)]

    done = subprocess.run(command, capture_output=True, text=True, env=environment)
    report = None
    try:
        with open(report_file, encoding="utf-8") as handle:
            report = json.load(handle)
    except (OSError, ValueError):
        report = None
    if own_report:
        try:
            os.unlink(report_file)
        except OSError:
            pass
    if report is None:
        # The launcher did not write a report: it is not a run, and the
        # reason is what it printed.
        report = {
            "ran": False,
            "exit_code": None,
            "timed_out": False,
            "violations": [f"the launcher wrote no report: {done.stdout.strip()} "
                           f"{done.stderr.strip()}".strip()],
        }
    return TheRun(
        report,
        done.returncode,
        answer=_read(answer_file) if answer_file is not None else None,
        stdout=_read(stdout_file),
        stderr=_read(stderr_file),
    )


# --------------------------------------------------------------------------
# The self check: the rule, and the proof that the launcher keeps it.
# --------------------------------------------------------------------------

# The harnesses of this item: each of them started a reference binary with
# `subprocess` before, and none of them may start one itself now.
THE_HARNESSES = (
    "differential.py",
    "v1-probes.sh",
    "pairs-check.py",
    "v2-probes/probe.py",
    "corpus-check.py",
)

# The harnesses whose every reference binary goes through this helper: each of
# them has to name the helper, or the check fails.
THE_HARNESSES_THAT_MUST_USE_THE_HELPER = (
    "differential.py",
    "v1-probes.sh",
    "pairs-check.py",
)

# What a direct start of a process looks like in a harness, and what names a
# reference binary in it.
THE_START = re.compile(
    r"subprocess\.(?:Popen|run|call|check_call|check_output)\s*\(|"
    r"os\.system\s*\(|"
    r"Start-Process|"
    r"run_process\s*\(|"
    r"Mcp\s*\(|McpClient\s*\(|Server\s*\(|"
    r'^\s*"\$(?:exe|V1|v1|VANILLA)"\s',
    re.MULTILINE,
)
THE_REFERENCE = re.compile(
    r"AutoHotkeyU64\.exe|AutoHotkey64\.exe|AutoHotkey\.exe|"
    r"ahk-v1-headless|ahk-v2-headless|ahk-v2\.1-headless|ahk-headless|"
    r"ahkdll-v1-release|ahkdll-v2-release|"
    r"the_v1\(\)|the_v2\(\)|V1_REFERENCE|V2_REFERENCE|VANILLA|"
    r"AHK_V1|AHK_V2|"
    r"args\.v1|args\.v2|args\.reference|reference_argv|self\.exe|"
    r"engines\[\"real\"\]|engines\['real'\]"
)
# A line that asks this helper is not a direct start.
THE_HELPER = re.compile(r"probe_through_the_launcher|run_a_probe")

# The shell harness starts one binary itself: the tree's, which takes
# `--dialect`. A line that starts `$exe` without it is a reference binary
# started directly, whatever the line says.
THE_DIRECT_LINE_OF_THE_SHELL = re.compile(r'^\s*"\$exe"', re.MULTILINE)

# The places that still start a reference binary themselves, with the reason.
# A place that is not here fails the check; a place that is here and is gone
# from the source fails it too, so that the debt cannot rot in silence.
#
# WHY these three are still direct: the launcher starts `<exe> <script>
# [args]`, gives the probe no standard handles and waits for it to end. An
# MCP server is `<exe> --mcp`: there is no script, it lives as long as the
# harness talks to it, and it is driven over a pipe in both directions. That
# is another contract than the one of the launcher, and it is not this item's
# to invent.
THE_PLACES_THAT_ARE_STILL_DIRECT = (
    (
        "pairs-check.py",
        'Mcp([str(args.v2), "--mcp"]',
        "the v2.0.33 is asked through its MCP server over stdio",
    ),
    (
        "v2-probes/probe.py",
        "Server(VANILLA)",
        "the v2.0.33 is asked through its MCP server over stdio",
    ),
    (
        "corpus-check.py",
        'McpClient(reference_argv, "reference"',
        "the v2.0.33 is asked through its MCP server over stdio",
    ),
)


def the_places_that_start_a_reference(path):
    """The places of a harness that start a reference binary themselves.

    A start is the whole call, not one line: `subprocess.run(` on a line and
    the binary on the next one is one start. Each place is answered as the
    number of its first line and the text of the call, cut for the report.
    """
    text = path.read_text(encoding="utf-8", errors="replace")
    found = []
    for match in THE_START.finditer(text):
        end = match.end()
        if text[end - 1] == "(":
            depth = 1
            while depth and end < len(text):
                if text[end] == "(":
                    depth += 1
                elif text[end] == ")":
                    depth -= 1
                end += 1
        else:
            end = text.find("\n", end)
            if end < 0:
                end = len(text)
        call = " ".join(text[match.start():end].split())
        if THE_REFERENCE.search(call) and not THE_HELPER.search(call):
            number = text.count("\n", 0, match.start()) + 1
            found.append((number, call[:200]))
    return found


def the_binary_of_the_v2():
    """The v2.0.33 the measurements use, also from a worktree checkout.

    `reference_binaries` looks for the sibling of this repository, and a
    worktree under `.worktrees/` has its siblings one level up: the parents
    are searched as well, so that the check runs in a worktree too.
    """
    import reference_binaries

    said = reference_binaries.the_v2()
    if said.exists():
        return said
    for parent in HERE.parents:
        candidate = parent / "ahk-v2-headless" / "bin" / "AutoHotkey64.exe"
        if candidate.exists():
            return candidate
    return said


def the_self_check():
    """The rule (no harness starts a reference binary itself) and the proof.

    The proof is a real probe of a real reference binary through the
    launcher: the probe writes an answer, writes to its standard streams and
    makes a window. The window must be on the desktop of the probe and
    nothing of the probe may be on the interactive desktop.
    """
    failures = []

    # 1. The rule, read from the sources.
    for name in THE_HARNESSES:
        path = HERE / name
        if not path.is_file():
            failures.append(f"the harness is not there: {name}")
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        if name in THE_HARNESSES_THAT_MUST_USE_THE_HELPER and not THE_HELPER.search(text):
            failures.append(f"{name} does not ask the helper for a reference binary")
        declared = [place for place in THE_PLACES_THAT_ARE_STILL_DIRECT if place[0] == name]
        for number, call in the_places_that_start_a_reference(path):
            if not any(place[1] in call for place in declared):
                failures.append(f"{name}:{number} starts a reference binary itself: {call}")
        for place in declared:
            if place[1] not in text:
                failures.append(
                    f"{name}: the declared place is gone, drop it from the check: {place[1]}"
                )
        if name.endswith(".sh"):
            # The only binary the shell starts itself is the tree's.
            for number, line in enumerate(text.splitlines(), start=1):
                if THE_DIRECT_LINE_OF_THE_SHELL.search(line) and "--dialect" not in line:
                    failures.append(
                        f"{name}:{number} starts a binary that is not the tree: {line.strip()}"
                    )

    # 2. The proof, on the real binaries.
    sys.path.insert(0, str(HERE))
    import reference_binaries

    v1 = reference_binaries.the_v1()
    v2 = the_binary_of_the_v2()
    with tempfile.TemporaryDirectory(prefix="ahk-probe-self-check-") as folder:
        folder = pathlib.Path(folder)

        # The probe of the v1: an answer, both standard streams and a window.
        answer = folder / "answer.txt"
        out = folder / "out.txt"
        err = folder / "err.txt"
        probe = folder / "probe.ahk"
        probe.write_text(
            'FileAppend, the-answer-of-the-probe, %A_ScriptDir%\\answer.txt\n'
            'FileAppend, the-stdout-of-the-probe`n, *\n'
            'FileAppend, the-stderr-of-the-probe`n, **\n'
            'MsgBox, 4096, the-title-of-the-probe, the-message-of-the-probe, 2\n'
            "ExitApp\n",
            encoding="utf-8",
        )
        run = run_a_probe(
            v1,
            probe,
            timeout_ms=20000,
            stdout_file=out,
            stderr_file=err,
            answer_file=answer,
        )
        if run.launcher_code != CLEAN:
            failures.append(f"the probe of the v1 did not run clean: {run.launcher_code}")
        if run.violations:
            failures.append(f"the probe of the v1 has violations: {run.violations}")
        leaks = [window for window in run.new_windows if window.get("of_the_probe")]
        if leaks:
            failures.append(f"a window of the probe was on the interactive desktop: {leaks}")
        texts = run.the_texts_of_the_probe_desktop()
        if "the-message-of-the-probe" not in texts:
            failures.append(f"the window of the probe was not seen on its desktop: {texts}")
        if (run.answer or "").strip() != "the-answer-of-the-probe":
            failures.append(f"the answer of the probe is not the one it wrote: {run.answer!r}")
        if "the-stdout-of-the-probe" not in run.stdout:
            failures.append(f"the stdout of the probe did not reach its file: {run.stdout!r}")
        if "the-stderr-of-the-probe" not in run.stderr:
            failures.append(f"the stderr of the probe did not reach its file: {run.stderr!r}")

        # The probe of the v2: a switch before the script, and a load error
        # that goes to the stream instead of a dialog.
        bad = folder / "bad.ahk"
        bad.write_text("#ErrorStdOut\nx := (1 +\n", encoding="utf-8")
        run = run_a_probe(
            v2,
            bad,
            timeout_ms=20000,
            switches=("/ErrorStdOut",),
            stdout_file=folder / "bad-out.txt",
            stderr_file=folder / "bad-err.txt",
        )
        if run.launcher_code != CLEAN or run.violations:
            failures.append(f"the probe of the v2 was not clean: {run.launcher_code} "
                            f"{run.violations}")
        if run.timed_out:
            failures.append("the load error of the v2 opened a dialog instead of answering")
        if "Missing" not in run.stderr:
            failures.append(f"the load error of the v2 is not on its stderr: {run.stderr!r}")

    for place in THE_PLACES_THAT_ARE_STILL_DIRECT:
        print("still direct, and why: %s -- %s" % (place[0], place[2]))
    for failure in failures:
        print("FAILURE: %s" % failure)
    if not failures:
        print("the self check of the helper passed: %d harnesses read, %d places declared"
              % (len(THE_HARNESSES), len(THE_PLACES_THAT_ARE_STILL_DIRECT)))
    return 1 if failures else 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--exe")
    parser.add_argument("--script")
    parser.add_argument("--report", default=None)
    parser.add_argument("--timeout-ms", type=int, default=20000)
    parser.add_argument("--switch", action="append", default=[])
    parser.add_argument("--arg", action="append", default=[])
    parser.add_argument("--stdout-file", default=None)
    parser.add_argument("--stderr-file", default=None)
    parser.add_argument("--cwd", default=None)
    parser.add_argument("--self-check", action="store_true")
    args = parser.parse_args(argv)
    if args.self_check:
        return the_self_check()
    if not (args.exe and args.script):
        print("--exe and --script are required", file=sys.stderr)
        return 64
    run = run_a_probe(
        args.exe,
        args.script,
        timeout_ms=args.timeout_ms,
        switches=args.switch,
        args=args.arg,
        cwd=args.cwd,
        stdout_file=args.stdout_file,
        stderr_file=args.stderr_file,
        report_file=args.report,
    )
    print(
        "ran=%s exit=%s timed_out=%s violations=%d"
        % (run.ran, run.exit_code, run.timed_out, len(run.violations))
    )
    for violation in run.violations:
        print("VIOLATION: %s" % violation)
    return run.launcher_code


if __name__ == "__main__":
    sys.exit(main())
