#!/usr/bin/env python3
"""The Cross-Dialect Isolation Gate.

The tree speaks seven dialects: the v1 family (`v1`, `h1`) and the v2 family
(`v2`, `v2.1`, `h2`, `ks`, `ks20`). A rule of one family is not a rule of the
other, and this gate is the fast check that the rules stay where they belong.
It has two halves:

1. the Rust half, `cargo test -p ahk --test dialect_isolation`, which pins
   every dialect against the others with a desktop of the test;
2. the live half, a handful of probes through the runner of the tree, one per
   dialect, that fail when a rule of one dialect leaks into another.

`--oracles` runs the same probes through the release binary as well and reports
every answer the two binaries disagree on, which is the differential check of
the tree against itself before a release.

Exit codes: 0 when every check passed, 1 when a check failed, 2 when the gate
could not run at all (no runner binary, or no cargo on the PATH).
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Sequence

REPO_ROOT = Path(__file__).resolve().parents[2]

# The two families. The names are the ones the runner takes after
# `--dialect=`, and the v2 family is the family that follows the rules of the
# v2: the `h2` adds names to it and changes none of its rules.
THE_V1_FAMILY = ("v1", "h1")
THE_V2_FAMILY = ("v2", "v2.1", "h2", "ks", "ks20")
EVERY_DIALECT = THE_V1_FAMILY + THE_V2_FAMILY

# The seconds a probe may take. The runner has a budget of its own
# (`--timeout`), and this one is the second wall behind it.
THE_TIMEOUT = 60

# The bytes of the output of a failed run that are shown. A cargo run that
# failed prints the failures first, and the whole log is not the report.
THE_SHOWN_TAIL = 8000

# The scripts of the probes. The v1 family writes with the command form of
# `FileAppend` and the v2 family with the function form: the same name in two
# grammars, and a probe written in one form would be refused by the other
# family for the wrong reason.

# The `StartingPos` of the v1 counts from the end of the text: the `-1` is the
# second character of "abc" and the `0` is the third.
THE_REGEX_OF_THE_V1 = """
p1 := RegExMatch("abc", ".", m1, -1)
p2 := RegExMatch("abc", ".", m2, 0)
s1 := RegExReplace("abc", ".", "X", , , -1)
s2 := RegExReplace("abc", ".", "X", , , 0)
FileAppend, % p1 . "|" . m1 . "|" . p2 . "|" . m2 . "|" . s1 . "|" . s2, *
"""

# The `StartingPos` of the v2 counts a positive one from the one and a
# negative one from the end, and the zero is past the text.
THE_REGEX_OF_THE_V2 = """
a := RegExMatch("abc", ".", &o, -3)
s := a . ":" . o[0]
b := RegExMatch("abc", ".", &o, -1)
s := s . "|" . b . ":" . o[0]
c := RegExMatch("abc", ".", &o, 0)
s := s . "|" . c
t := RegExReplace("abc", ".", "X", , , -1)
s := s . "|" . t
FileAppend(s, "*")
"""

# The `SetEnv` of the v1 writes a variable of the script.
THE_SET_ENV_OF_THE_V1 = """
SetEnv, MyLocalVar, hello world
FileAppend, % "[" . MyLocalVar . "]", *
"""

# The classes of the v2 are names of a variable of the script in the v1.
THE_CLASSES_OF_THE_V1 = """
FileAppend, % "[" . Map . "][" . Buffer . "][" . Error . "]", *
"""

THE_CLASSES_OF_THE_V2 = """
FileAppend(Type(Map) . "|" . Type(Buffer) . "|" . Type(Error), "*")
"""

# `A_TrayMenu` is a built-in variable of the v2 and a variable of the script
# in the v1.
THE_TRAY_MENU_OF_THE_V1 = """
FileAppend, % "[" . A_TrayMenu . "]", *
"""

# The `Show` of an `Error` is a method of the v2.1.
THE_SHOW_OF_THE_ERROR = """
e := Error("x")
e.Show()
FileAppend("shown", "*")
"""

# The `StartsWith` of a text is a method of the KeySharp dialects.
THE_STARTS_WITH = """
FileAppend("abc".StartsWith("a"), "*")
"""


@dataclass(frozen=True)
class Check:
    """One probe: a script, the dialect it is written for, and the answer.

    `ok` is whether the script is expected to finish, and `text` is the exact
    text it must write to the standard output when it does.
    """

    name: str
    dialect: str
    script: str
    ok: bool
    text: str | None = None


@dataclass(frozen=True)
class Answer:
    """What the runner answered: how it exited, and what it printed."""

    code: int
    out: str
    err: str

    @property
    def text(self) -> str:
        """The text of the standard output, without the line breaks around it."""
        return self.out.strip()

    @property
    def refused_the_command_line(self) -> bool:
        """Whether the runner exited on the flags and not on the script.

        The runner exits with 2 when it does not know a flag, and a probe that
        the runner never ran is not a probe that the script failed.
        """
        return self.code == 2 and "Error at line " not in self.out and "Error at line " not in self.err


def the_checks() -> list[Check]:
    """The probes of the gate: one row per dialect that the rule is of."""
    checks: list[Check] = []

    def a_rule(
        name: str,
        dialects: Sequence[str],
        script: str,
        ok: bool,
        text: str | None = None,
    ) -> None:
        """Add one rule, once for every dialect that carries it."""
        checks.extend(Check(name, dialect, script, ok, text) for dialect in dialects)

    # The place of a match and of a replacement: the two families count it
    # differently, and neither count is the count of the other.
    a_rule(
        "the StartingPos of a match",
        THE_V1_FAMILY,
        THE_REGEX_OF_THE_V1,
        True,
        "2|b|3|c|aXX|abX",
    )
    a_rule(
        "the StartingPos of a match",
        THE_V2_FAMILY,
        THE_REGEX_OF_THE_V2,
        True,
        "1:a|3:c|0|abX",
    )

    # The two writers of a name.
    a_rule(
        "SetEnv writes a variable of the script",
        THE_V1_FAMILY,
        THE_SET_ENV_OF_THE_V1,
        True,
        "[hello world]",
    )

    # The classes of the runtime, and the built-in variables of the v2.
    a_rule("Map is a variable of the v1", THE_V1_FAMILY, THE_CLASSES_OF_THE_V1, True, "[][][]")
    a_rule(
        "Map is a class of the v2",
        ("v2", "v2.1"),
        THE_CLASSES_OF_THE_V2,
        True,
        "Class|Class|Class",
    )
    a_rule(
        "A_TrayMenu is a variable of the v1",
        THE_V1_FAMILY,
        THE_TRAY_MENU_OF_THE_V1,
        True,
        "[]",
    )

    # The methods and the classes of the extensions.
    a_rule("Error.Show is of the v2.1", ("v2.1",), THE_SHOW_OF_THE_ERROR, True, "shown")
    a_rule("Error.Show is not of the v2", ("v2",), THE_SHOW_OF_THE_ERROR, False)
    a_rule("StartsWith is not of the v2 family", ("v2", "v2.1"), THE_STARTS_WITH, False)
    a_rule("StartsWith is of the KeySharp dialects", ("ks", "ks20"), THE_STARTS_WITH, True, "1")

    # `unset` is a keyword refused on assignment in v2/v2.1/h2, but a normal var in v1/h1.
    a_rule("unset is a variable in v1", THE_V1_FAMILY, "unset := 42\nFileAppend, % unset, *\n", True, "42")
    a_rule("unset cannot be assigned in v2", ("v2", "v2.1", "h2"), "unset := 42\n", False)

    # Writable built-in VarRef is v2.1-only (refused at load in v2/h2).
    a_rule("&A_SendLevel is rejected in v2/h2", ("v2", "h2"), "x := &A_SendLevel\n", False)
    a_rule(
        "&A_SendLevel is writable in v2.1",
        ("v2.1",),
        "S(&r, v) => (r := v)\no := A_SendLevel\nS(&A_SendLevel, 4)\ng := A_SendLevel\nA_SendLevel := o\nFileAppend(g, '*')\n",
        True,
        "4",
    )

    return checks


def the_answer_of(runner: Path, dialect: str, script: str) -> Answer:
    """Run one script of one dialect through the runner.

    The script goes in on the standard input, which is the way the runner reads
    a script that is not a file, and `/ErrorStdOut` prints the console of the
    script raw instead of the report of the run. `--auto-ok` and
    `--headless-gui` keep the dialogs of a probe in memory: a probe is a
    question about the rules of a dialect, and it is not a question for a
    person at the screen.
    """
    command = [
        str(runner),
        f"--dialect={dialect}",
        "--timeout=30",
        "--auto-ok",
        "--headless-gui",
        "/ErrorStdOut",
    ]
    try:
        done = subprocess.run(
            command,
            cwd=REPO_ROOT,
            input=script,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=THE_TIMEOUT,
            check=False,
        )
    except subprocess.TimeoutExpired:
        return Answer(-1, "", "the runner did not finish in time")
    except OSError as error:
        return Answer(-1, "", str(error))
    return Answer(done.returncode, done.stdout, done.stderr)


def the_check_holds(check: Check, answer: Answer) -> bool:
    """Whether the answer of the runner is the one the check asks for."""
    if answer.refused_the_command_line:
        return False
    if not check.ok:
        return answer.code != 0
    if answer.code != 0:
        return False
    return check.text is None or answer.text == check.text


def the_failure_of(check: Check, answer: Answer) -> str:
    """The line of the report that says what the runner answered."""
    if answer.refused_the_command_line:
        return (
            f"{check.dialect:<5} {check.name}: the runner refused the command line "
            f"(exit 2): {the_one_line(answer.err)}"
        )
    if answer.code != 0:
        return (
            f"{check.dialect:<5} {check.name}: the script failed and the check wants it "
            f"to finish: {the_one_line(answer.err or answer.out)}"
        )
    wanted = "the script to fail" if not check.ok else repr(check.text)
    return (
        f"{check.dialect:<5} {check.name}: the check wants {wanted}, the runner "
        f"answered {answer.text!r}"
    )


def the_one_line(text: str) -> str:
    """The first line of a message that is not empty, or the whole of one line."""
    for line in text.splitlines():
        if line.strip():
            return line.strip()
    return "(the runner said nothing)"


def the_failures_of(runner: Path, checks: Sequence[Check]) -> list[str]:
    """Every check that the runner does not answer the way the check asks."""
    failures: list[str] = []
    for check in checks:
        answer = the_answer_of(runner, check.dialect, check.script)
        if not the_check_holds(check, answer):
            failures.append(the_failure_of(check, answer))
    return failures


def the_disagreements(binary: Path, oracle: Path, checks: Sequence[Check]) -> list[str]:
    """Every probe that the two binaries answer differently."""
    notes: list[str] = []
    for check in checks:
        here = the_answer_of(binary, check.dialect, check.script)
        there = the_answer_of(oracle, check.dialect, check.script)
        if the_check_holds(check, here) == the_check_holds(check, there):
            continue
        notes.append(
            f"{check.dialect:<5} {check.name}: {binary.name} answered {here.text!r} "
            f"(exit {here.code}), {oracle.name} answered {there.text!r} (exit {there.code})"
        )
    return notes


def the_cargo_test() -> bool:
    """The Rust half of the gate: the integration test of the dialects."""
    cargo = shutil.which("cargo.exe") or shutil.which("cargo")
    if cargo is None:
        print("the gate cannot run: there is no cargo on the PATH")
        return False
    command = [
        cargo,
        "test",
        "-p",
        "ahk",
        "--test",
        "dialect_isolation",
        "--",
        "--test-threads=1",
    ]
    print(f"$ {' '.join(command)}")
    done = subprocess.run(
        command,
        cwd=REPO_ROOT,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    if done.returncode == 0:
        print("the Rust half passed: the dialects are isolated in the tree")
        return True
    print(done.stdout[-THE_SHOWN_TAIL:])
    print(done.stderr[-THE_SHOWN_TAIL:], file=sys.stderr)
    print("the Rust half failed: a dialect leaked into another")
    return False


def the_runner(binary: str | None) -> Path | None:
    """The binary of the live half: the one that was named, or the release one."""
    if binary is not None:
        path = Path(binary)
        if path.is_file():
            return path
        if path.suffix == "":
            exe = path.with_suffix(".exe")
            if exe.is_file():
                return exe
        return None
    for profile in ("release", "debug"):
        for name in ("ahk.exe", "ahk"):
            path = REPO_ROOT / "target" / profile / name
            if path.is_file():
                return path
    return None


def main(argv: Sequence[str] | None = None) -> int:
    """Run the gate and say whether every check passed."""
    parser = argparse.ArgumentParser(
        description="The fast cross-dialect isolation gate of the tree.",
    )
    parser.add_argument(
        "--skip-cargo",
        action="store_true",
        help="skip the Rust half, and probe the binary alone",
    )
    parser.add_argument(
        "--binary",
        metavar="PATH",
        help="the runner to probe (default: target/release/ahk.exe, or the debug one)",
    )
    parser.add_argument(
        "--oracles",
        action="store_true",
        help="also probe the release binary, and report every answer the two disagree on",
    )
    arguments = parser.parse_args(argv)

    passed = True
    if not arguments.skip_cargo:
        passed = the_cargo_test()

    runner = the_runner(arguments.binary)
    if runner is None:
        print(
            "the gate cannot probe: there is no runner. Build one with "
            "`cargo build --release -p ahk-cli`, or name one with --binary.",
            file=sys.stderr,
        )
        return 2

    checks = the_checks()
    print(f"probing {runner} with {len(checks)} checks over {len(EVERY_DIALECT)} dialects")
    failures = the_failures_of(runner, checks)
    for failure in failures:
        print(f"  FAIL {failure}")

    if arguments.oracles:
        oracle = REPO_ROOT / "target" / "release" / ("ahk.exe" if os.name == "nt" else "ahk")
        if not oracle.is_file() or oracle.samefile(runner):
            print("  the oracles need a release binary apart from the one that is probed")
            passed = False
        else:
            disagreements = the_disagreements(runner, oracle, checks)
            for note in disagreements:
                print(f"  DIFF {note}")
            if disagreements:
                print(f"the two binaries disagree on {len(disagreements)} of {len(checks)} probes")
                passed = False
            else:
                print(f"the two binaries agree on every one of the {len(checks)} probes")

    if failures:
        print(f"the gate is open: {len(failures)} of {len(checks)} checks failed")
        passed = False
    elif passed:
        print(f"the gate is closed: every one of the {len(checks)} checks passed")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
