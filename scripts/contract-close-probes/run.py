#!/usr/bin/env python3
"""Measure the ten names of the 13 pending rows of the contract of the AHK_H.

    python scripts/contract-close-probes/run.py write       # write the probes
    python scripts/contract-close-probes/run.py reference   # the two releases
    python scripts/contract-close-probes/run.py tree        # this tree
    python scripts/contract-close-probes/run.py all

Every name is asked the same questions of the two releases and of this tree:

* `call` -- the name called as a function of a script, inside a function that
  is never called: the answer is the load, and nothing of the name runs (a
  command that would touch the machine never runs);
* `run` -- the name called with no argument at the top of the script, with a
  line written before and after it: the answer is what the call gives, and
  the line before says whether the refusal came at the load or at the call;
* `command` -- the name written as a command, inside a function that is
  never called: the answer is the load;
* `read` -- the v2 alone: the name read as a value (`%name%`), which answers
  a `Func` when the name is a function of a script;
* `directive` and `directive-arg` -- the directive at the top of the script,
  bare and with the parameter its page documents.

The two extra probes are the two facts the pages of `WinApi` and `Macro`
carry: `winapi-table-name` calls a name of the table of `WinApi` directly
(the page documents `OutputVar := Function(Arg1, Arg2, ...)`), and
`macro-prefix` defines a function with the `macro` prefix of the v2-H.

The forms of the rows that the round of the contract carried are in
`the_forms`: the `SplashImage` of the h2 -- the call with no parameter, with
one to seven of them, `Off`, `Show`, a file that is not there, the letters of
the options, a letter that is no option, the shape of the failure of a call
and the type of the name -- and the three directives of the h2 with a
parameter that is not the one of the page (`#UseStdLib Off`,
`#UseStdLib Maybe`, `#CriticalObjectSleepTime Maybe` and
`#CriticalObjectTimeOut Maybe`).

A probe of a release runs through `scripts/h5-threads-probes/launcher.py`,
which is the only way a reference binary runs: the answer is the file
`<probe>.txt` beside the probe, and the report `<probe>.json` carries the
windows of the desktop of the probe -- which is where the text of a dialog
of the load is. A probe of the tree runs with
`target/debug/ahk.exe --dialect=h1|h2 --auto-ok`, and its answer is the
standard output, the standard error and the exit code; its probes carry the
prefix `tree-`, so the two answers of one question are two files.

Python 3 standard library only.
"""

import json
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PROJECT = pathlib.Path(r"C:\Users\danalec\Documents\src\ahk-project")

# The two releases of the fork: the authority of the contract.
RELEASES = {
    "h1": PROJECT / "ahkdll-v1-release/x64w/AutoHotkey.exe",
    "h2": PROJECT / "ahkdll-v2-release/x64w/AutoHotkey.exe",
}
LAUNCHER = ROOT / "scripts/h5-threads-probes/launcher.py"
TREE = ROOT / "target/debug/ahk.exe"
TIMEOUT_MS = 15000

# The ten names of the 13 pending rows: the slug, the name, the kind and the
# gate of the row of the contract.
NAMES = [
    ("winapi", "WinApi", "function", "both"),
    ("setnumscrollcapslockstate", "SetNumScrollCapsLockState", "function", "h1"),
    ("allowsamelinecomments", "#AllowSameLineComments", "directive", "h1"),
    ("binrun", "BinRun", "function", "both"),
    ("resdllcreate", "ResDllCreate", "function", "both"),
    ("macro", "Macro", "function", "h2"),
    ("usestdlib", "#UseStdLib", "directive", "h2"),
    ("criticalobjectsleeptime", "#CriticalObjectSleepTime", "directive", "h2"),
    ("criticalobjecttimeout", "#CriticalObjectTimeOut", "directive", "h2"),
    ("splashimage", "SplashImage", "function", "h2"),
]

# The parameter the page of a directive documents, when it takes one.
THE_PARAMETER_OF_A_DIRECTIVE = {
    "#UseStdLib": "On",
    "#CriticalObjectSleepTime": "1",
    "#CriticalObjectTimeOut": "1",
}


def the_probes(tag=""):
    """Every probe: `(dialect, the name of the file, the text of the script)`."""
    probes = []
    for dialect in ("h1", "h2"):
        for slug, name, kind, _gate in NAMES:
            if kind == "function":
                probes.append((dialect, f"{tag}{dialect}-{slug}-call", the_call(dialect, tag, slug, name)))
                probes.append((dialect, f"{tag}{dialect}-{slug}-run", the_run(dialect, tag, slug, name)))
                probes.append(
                    (dialect, f"{tag}{dialect}-{slug}-command", the_command(dialect, tag, slug, name))
                )
                if dialect == "h2":
                    probes.append(
                        (dialect, f"{tag}{dialect}-{slug}-read", the_read(dialect, tag, slug, name))
                    )
                    # The v2-H of this host warns at the load of a name that
                    # is read as a variable and never assigned, and the dialog
                    # of the warning stops the run: the same three questions
                    # with the warnings of an unset variable off answer what
                    # the name gives at the run. The directive is the one of
                    # the v2 (`#Warn Type, Mode`): `#Warn Off` is refused by
                    # the release and by the tree with "Parameter #1 invalid."
                    probes.append(
                        (
                            dialect,
                            f"{tag}{dialect}-{slug}-call-nowarn",
                            the_call(dialect, tag, slug, name, nowarn=True),
                        )
                    )
                    probes.append(
                        (
                            dialect,
                            f"{tag}{dialect}-{slug}-run-nowarn",
                            the_run(dialect, tag, slug, name, nowarn=True),
                        )
                    )
                    probes.append(
                        (
                            dialect,
                            f"{tag}{dialect}-{slug}-read-nowarn",
                            the_read(dialect, tag, slug, name, nowarn=True),
                        )
                    )
            else:
                probes.append(
                    (
                        dialect,
                        f"{tag}{dialect}-{slug}-directive",
                        the_directive(dialect, tag, slug, name, ""),
                    )
                )
                parameter = THE_PARAMETER_OF_A_DIRECTIVE.get(name)
                if parameter:
                    probes.append(
                        (
                            dialect,
                            f"{tag}{dialect}-{slug}-directive-arg",
                            the_directive(dialect, tag, slug, name, parameter),
                        )
                    )
        # The two facts of the pages of `WinApi` and `Macro`.
        probes.append((dialect, f"{tag}{dialect}-winapi-table-name", the_table_name(dialect, tag)))
        probes.append((dialect, f"{tag}{dialect}-macro-prefix", the_macro_prefix(dialect, tag)))
        if dialect == "h2":
            probes.extend(the_macro_semantics(tag))
    # The forms of the rows that the round of the contract carried: the
    # `SplashImage` of the h2 and the three directives of the h2.
    probes.extend(the_forms(tag))
    return probes


# The cases of the semantics of the `macro` prefix of the v2-H: the ones the
# tests of the tree (`crates/ahk/tests/h_macro.rs`) pin, asked of the release
# and of the tree. `(the slug, the definitions, the call or None)`.
THE_CASES_OF_A_MACRO = [
    (
        "caller-global",
        'g := "global"\nmacro top(p) {\n return p "|" g\n}\n',
        'top("P")',
    ),
    (
        "caller-local",
        'caller() {\n local v\n v := "before"\n r := mid("M")\n return r "|" v\n}\n'
        'macro mid(p) {\n v := v "!"\n return p "|" v\n}\n',
        "caller()",
    ),
    (
        "read-caller",
        'caller() {\n local v\n v := "before"\n r := mid()\n return r "|" v\n}\n'
        "macro mid() {\n return v\n}\n",
        "caller()",
    ),
    (
        "write-caller",
        'caller() {\n local v\n v := "before"\n r := mid()\n return r "|" v\n}\n'
        'macro mid() {\n v := "changed"\n return v\n}\n',
        "caller()",
    ),
    (
        "static-shadow",
        'shadower() {\n static p := "static-p"\n return sh("arg")\n}\n'
        "macro sh(p) {\n return p\n}\n",
        "shadower()",
    ),
    (
        "byref",
        'dyn() {\n local d\n d := "dyn"\n return dynmacro(&d)\n}\n'
        "macro dynmacro(&x) {\n return x\n}\n",
        "dyn()",
    ),
    (
        "own-local",
        'own() {\n local w\n w := "caller-w"\n r := withlocal()\n return r "|" w\n}\n'
        'macro withlocal() {\n local w\n w := "macro-w"\n return w\n}\n',
        "own()",
    ),
    (
        "global-in-macro",
        "macro bad(p) {\n global g\n return p\n}\n",
        None,
    ),
    (
        "tab-after-keyword",
        "macro\ttabbed(p) {\n return p\n}\n",
        None,
    ),
]


def the_macro_semantics(tag):
    """The probes of the semantics of the `macro` prefix of the v2-H."""
    probes = []
    for slug, definitions, call in THE_CASES_OF_A_MACRO:
        probe = f"{tag}h2-macro-{slug}"
        comment = (
            f"The semantics of the `macro` prefix of the v2-H, case `{slug}`: "
            "the answer is the load, and the call when the case has one."
        )
        body = definitions + the_line("h2", "loaded")
        if call:
            body += f"y := {call}\n" + f'FileAppend("call -> " y "`n", out)\n'
        probes.append(("h2", probe, the_head("h2", probe, comment) + body + the_tail("h2")))
    return probes


def the_call_in_a_try(arguments):
    """One call of `SplashImage` inside a `try`: the value, or the message."""
    return (
        'FileAppend("loaded`n", out)\n'
        "try {\n"
        f"    x := SplashImage({arguments})\n"
        '    FileAppend("value -> " x "`n", out)\n'
        "} catch as e {\n"
        '    FileAppend("failed -> " e.Message "`n", out)\n'
        "}\n"
    )


# The forms of the `SplashImage` of the v2-H: the name of the form, the
# comment, and the body of the script. Every probe runs with the warnings of
# an unset variable off, because the load of the library of the release
# carries a warning of its own (`SplashImage_Struct`) that stops the run.
THE_FORMS_OF_SPLASH_IMAGE = [
    (
        "noarg",
        "`SplashImage` called with no parameter: the answer is the message of "
        "the failure, when the call fails.",
        the_call_in_a_try(""),
    ),
    (
        "off",
        '`SplashImage("Off")`: the answer is the value of the call, or the '
        "message of the failure.",
        the_call_in_a_try('"Off"'),
    ),
    (
        "show",
        '`SplashImage("Show")`: the answer is the value of the call, or the '
        "message of the failure.",
        the_call_in_a_try('"Show"'),
    ),
    (
        "file",
        "`SplashImage` with an image file that is not there: the answer is "
        "the value of the call, or the message of the failure.",
        the_call_in_a_try('"no-such-image.bmp"'),
    ),
    (
        "letters",
        "`SplashImage` with the letters of the options of its page: the "
        "answer is the value of the call, or the message of the failure.",
        the_call_in_a_try('"no-such-image.bmp", "abcFMprtwhxyz"'),
    ),
    (
        "unknown-letter",
        "`SplashImage` with a letter that is no option of its page: the "
        "answer is the value of the call, or the message of the failure.",
        the_call_in_a_try('"no-such-image.bmp", "q"'),
    ),
    (
        "seven",
        "`SplashImage` with seven parameters, one more than the six of the "
        "definition of the library: the answer is the message of the failure.",
        the_call_in_a_try('"Off", "a", "b", "c", "d", "e", "f"'),
    ),
    (
        "error",
        "The shape of the failure of a call of `SplashImage` with a "
        "parameter: the message, the what, the extra, the file and the line.",
        'FileAppend("loaded`n", out)\n'
        "try {\n"
        '    x := SplashImage("Off")\n'
        '    FileAppend("value -> " x "`n", out)\n'
        "} catch as e {\n"
        '    FileAppend("message -> " e.Message "`n", out)\n'
        '    FileAppend("what -> " e.What "`n", out)\n'
        '    FileAppend("extra -> " e.Extra "`n", out)\n'
        '    FileAppend("file -> " e.File "`n", out)\n'
        '    FileAppend("line -> " e.Line "`n", out)\n'
        "}\n",
    ),
    (
        "arity",
        "The arity of `SplashImage`: a call with no parameter and with one "
        "to seven of them, each one inside a `try` of its own.",
        'FileAppend("loaded`n", out)\n'
        + "".join(
            "try {\n"
            f"    x := SplashImage({arguments})\n"
            f'    FileAppend("{count} -> value " x "`n", out)\n'
            "} catch as e {\n"
            f'    FileAppend("{count} -> " e.Message "`n", out)\n'
            "}\n"
            for count, arguments in enumerate(
                [
                    "",
                    '"a"',
                    '"a", "b"',
                    '"a", "b", "c"',
                    '"a", "b", "c", "d"',
                    '"a", "b", "c", "d", "e"',
                    '"a", "b", "c", "d", "e", "f"',
                    '"a", "b", "c", "d", "e", "f", "g"',
                ]
            )
        ),
    ),
    (
        "type",
        "`SplashImage` read as a value of the v2-H: the answer is the type of "
        "the name.",
        'FileAppend("loaded`n", out)\n'
        "try {\n"
        '    FileAppend("type -> " Type(SplashImage) "`n", out)\n'
        "} catch as e {\n"
        '    FileAppend("failed -> " e.Message "`n", out)\n'
        "}\n",
    ),
]

# The forms of the directives of the h2 that this round carried: the slug,
# the name of the directive, the form, and the parameter of the form.
THE_FORMS_OF_A_DIRECTIVE = [
    ("usestdlib", "#UseStdLib", "off", "Off"),
    ("usestdlib", "#UseStdLib", "other", "Maybe"),
    ("criticalobjectsleeptime", "#CriticalObjectSleepTime", "other", "Maybe"),
    ("criticalobjecttimeout", "#CriticalObjectTimeOut", "other", "Maybe"),
]


def the_forms(tag=""):
    """The probes of the forms of the rows that this round carried."""
    probes = []
    for form, comment, body in THE_FORMS_OF_SPLASH_IMAGE:
        probe = f"{tag}h2-splashimage-form-{form}"
        probes.append(
            ("h2", probe, the_head("h2", probe, comment, nowarn=True) + body + the_tail("h2"))
        )
    for slug, name, form, parameter in THE_FORMS_OF_A_DIRECTIVE:
        probe = f"{tag}h2-{slug}-directive-{form}"
        comment = f"`{name} {parameter}` at the top of the script: the answer is the load."
        probes.append(
            (
                "h2",
                probe,
                "#NoTrayIcon\n"
                f"; {comment}\n"
                f"{name} {parameter}\n"
                + the_head("h2", probe, "").split("\n", 2)[2]
                + the_line("h2", "loaded")
                + the_tail("h2"),
            )
        )
    return probes


def the_head(dialect, probe, comment, nowarn=False):
    """The head of a probe: no tray, the comment and the file of the answer."""
    quiet = "#Warn VarUnset, Off\n" if nowarn else ""
    if dialect == "h1":
        return (
            quiet
            + "#NoTrayIcon\n"
            f"; {comment}\n"
            f'out := A_ScriptDir "\\{probe}.txt"\n'
            "FileDelete, %out%\n"
        )
    return (
        quiet
        + "#NoTrayIcon\n"
        f"; {comment}\n"
        f'out := A_ScriptDir "\\{probe}.txt"\n'
        "if FileExist(out)\n"
        "    FileDelete(out)\n"
    )


def the_line(dialect, text):
    """One line of the answer file."""
    if dialect == "h1":
        return f"FileAppend, {text}`n, %out%\n"
    return f'FileAppend("{text}`n", out)\n'


def the_tail(dialect):
    return "ExitApp\n" if dialect == "h1" else "ExitApp()\n"


def the_call(dialect, tag, slug, name, nowarn=False):
    probe = f"{tag}{dialect}-{slug}-call" + ("-nowarn" if nowarn else "")
    comment = (
        f"`{name}` called as a function of a script, inside a function that is "
        "never called: the answer is the load, and nothing of the name runs."
    )
    return (
        the_head(dialect, probe, comment, nowarn)
        + the_line(dialect, "loaded")
        + f"probe() {{\n    x := {name}()\n}}\n"
        + the_tail(dialect)
    )


def the_run(dialect, tag, slug, name, nowarn=False):
    probe = f"{tag}{dialect}-{slug}-run" + ("-nowarn" if nowarn else "")
    comment = (
        f"`{name}` called with no argument at the top of the script: the line "
        "before says whether the refusal came at the load or at the call."
    )
    return (
        the_head(dialect, probe, comment, nowarn)
        + the_line(dialect, "before the call")
        + f"x := {name}()\n"
        + the_line(dialect, "after the call")
        + the_tail(dialect)
    )


def the_command(dialect, tag, slug, name):
    probe = f"{tag}{dialect}-{slug}-command"
    comment = (
        f"`{name}` written as a command, inside a function that is never "
        "called: the answer is the load, and the command never runs."
    )
    return (
        the_head(dialect, probe, comment)
        + the_line(dialect, "loaded")
        + f"probe() {{\n    {name}, On\n}}\n"
        + the_tail(dialect)
    )


def the_read(dialect, tag, slug, name, nowarn=False):
    probe = f"{tag}{dialect}-{slug}-read" + ("-nowarn" if nowarn else "")
    comment = (
        f"`{name}` read as a value of the v2: a `Func` when the name is a "
        "function of a script, and the error of the read when it is not."
    )
    if dialect == "h1":
        body = (
            "v := %" + name + "%\n"
            + the_line(dialect, f"{name}: read -> %v%")
        )
    else:
        body = (
            "try {\n"
            f"    v := %{name}%\n"
            f'    FileAppend("{name}: read -> " Type(v) "`n", out)\n'
            "} catch as e {\n"
            f'    FileAppend("{name}: read failed -> " e.Message "`n", out)\n'
            "}\n"
        )
    return the_head(dialect, probe, comment, nowarn) + body + the_tail(dialect)


def the_directive(dialect, tag, slug, name, parameter):
    probe = f"{tag}{dialect}-{slug}-directive" + ("-arg" if parameter else "")
    comment = (
        f"`{name}` at the top of the script"
        + (f", with the parameter `{parameter}` of its page" if parameter else "")
        + ": the answer is the load."
    )
    return (
        "#NoTrayIcon\n"
        f"; {comment}\n"
        f"{name} {parameter}".rstrip()
        + "\n"
        + the_head(dialect, probe, "").split("\n", 2)[2]
        + the_line(dialect, "loaded")
        + the_tail(dialect)
    )


def the_table_name(dialect, tag):
    probe = f"{tag}{dialect}-winapi-table-name"
    comment = (
        "A name of the table of the page `WinApi` called directly, the way "
        "the page documents it (`OutputVar := Function(Arg1, Arg2, ...)`)."
    )
    if dialect == "h1":
        body = "x := IsWindowVisible(0)\n" + the_line(dialect, "IsWindowVisible(0) -> %x%")
    else:
        body = (
            "x := IsWindowVisible(0)\n"
            + 'FileAppend("IsWindowVisible(0) -> " x "`n", out)\n'
        )
    return (
        the_head(dialect, probe, comment)
        + the_line(dialect, "loaded")
        + body
        + the_tail(dialect)
    )


def the_macro_prefix(dialect, tag):
    probe = f"{tag}{dialect}-macro-prefix"
    comment = (
        "A function defined with the `macro` prefix of the page `Macro` of "
        "the v2-H: the answer is the load, and the call of it."
    )
    if dialect == "h1":
        body = (
            "macro probe(x) {\n    return x\n}\n"
            + the_line(dialect, "loaded")
            + 'y := probe("a")\n'
            + the_line(dialect, "probe(a) -> %y%")
        )
    else:
        body = (
            "macro probe(x) {\n    return x\n}\n"
            + the_line(dialect, "loaded")
            + 'y := probe("a")\n'
            + 'FileAppend("probe(a) -> " y "`n", out)\n'
        )
    return the_head(dialect, probe, comment) + body + the_tail(dialect)


def write():
    probes = the_probes() + the_probes("tree-")
    for _dialect, probe, text in probes:
        (HERE / f"{probe}.ahk").write_text(text, encoding="utf-8", newline="\n")
    print(f"the probes written: {len(probes)}")


def the_answer(probe):
    path = HERE / f"{probe}.txt"
    if not path.is_file():
        return "(no answer file)"
    return path.read_text(encoding="utf-8", errors="replace").strip()


def the_windows(report):
    """The dialogs of the desktop of the probe, as one text."""
    windows = (report.get("probe_desktop") or {}).get("windows") or []
    out = []
    for window in windows:
        if window.get("class") != "#32770":
            continue
        out.append(" | ".join([window.get("title", "")] + (window.get("children") or [])))
    return "\n    ".join(out)


def reference(only=None):
    codes = {}
    for dialect, probe, _text in the_probes():
        if only and only not in probe:
            continue
        script = HERE / f"{probe}.ahk"
        report = HERE / f"{probe}.json"
        answer = subprocess.run(
            [
                sys.executable,
                str(LAUNCHER),
                "--exe",
                str(RELEASES[dialect]),
                "--script",
                str(script),
                "--report",
                str(report),
                "--timeout-ms",
                str(TIMEOUT_MS),
            ],
            capture_output=True,
            text=True,
        )
        codes[probe] = answer.returncode
        data = json.loads(report.read_text(encoding="utf-8"))
        print(f"=== {probe} ({dialect}) launcher={answer.returncode}")
        print(
            f"    ran={data['ran']} exit={data['exit_code']} "
            f"timed_out={data['timed_out']} violations={len(data['violations'])}"
        )
        print(f"    answer: {the_answer(probe)}")
        windows = the_windows(data)
        if windows:
            print(f"    dialog: {windows}")
    return codes


def tree(only=None):
    codes = {}
    for dialect, probe, _text in the_probes("tree-"):
        if only and only not in probe:
            continue
        script = HERE / f"{probe}.ahk"
        answer = subprocess.run(
            [str(TREE), f"--dialect={dialect}", "--auto-ok", str(script)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        codes[probe] = answer.returncode
        print(f"=== {probe} ({dialect}) tree exit={answer.returncode}")
        out = (answer.stdout or "").strip()
        err = (answer.stderr or "").strip()
        if out:
            print(f"    stdout: {out}")
        if err:
            print(f"    stderr: {err}")
        print(f"    answer: {the_answer(probe)}")
    return codes


def main():
    what = sys.argv[1] if len(sys.argv) > 1 else "all"
    only = sys.argv[2] if len(sys.argv) > 2 else None
    if what in ("write", "all"):
        write()
    if what in ("reference", "all"):
        codes = reference(only)
        bad = {probe: code for probe, code in codes.items() if code != 0}
        print(f"the runs of the releases that were not clean: {bad}")
    if what in ("tree", "all"):
        tree(only)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
