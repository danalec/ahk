#!/usr/bin/env python3
"""Call the exports of a release dll of the AHK_H from a host process.

    python host.py <dll> <scenario> <answer.json>

WHY a host and not a script of the fork: the exports of the embedding are
called by a program that loaded the dll, and the two releases are the
authority of what each one answers. This host is a plain `ctypes` caller: it
loads the dll, runs the steps of one scenario in order, and writes what each
step answered to the answer file **after every step** -- a call that hangs
(the launcher kills the process at the timeout) or that faults leaves the
steps before it on record.

The host is started by `scripts/h5-threads-probes/launcher.py` on a desktop
that is not the interactive one (see `run.py`), which is the only way a probe
of this tree runs: nothing of a probe may ever appear on the desktop of the
owner.

The shapes of the calls are the ones the two releases declare:

* the v1-H takes no id of a thread -- its exports act on the one instance of
  the loaded module (`ahkgetvar(name, getVar)`, `ahkFunction(func, p1..p10)`);
* the v2-H takes the id of the thread last (`DWORD aThreadID = 0`), and 0
  addresses the thread of the process that loaded the library.

A text is a wide string (`LPTSTR` of a Unicode build), and an answer that is
a text is read out of the memory of the dll.
"""

import ctypes
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))

# The scripts the scenarios hand to the exports.
INSTANCE_OF_THE_V1 = os.path.join(HERE, "instance-v1.ahk")
INSTANCE_OF_THE_V2 = os.path.join(HERE, "instance-v2.ahk")
SECOND_INSTANCE_OF_THE_V1 = os.path.join(HERE, "instance-v1-second.ahk")
ADDED_TO_THE_V1 = os.path.join(HERE, "added-v1.ahk")
ENDED_OF_THE_V2 = os.path.join(HERE, "ended-v2.ahk")
BROKEN_OF_THE_V2 = os.path.join(HERE, "broken-v2.ahk")
BROKEN_OF_THE_V1 = os.path.join(HERE, "broken-v1.ahk")

V1 = "v1"
V2 = "v2"


def the_text_of(path):
    """The text of a script a probe hands to an export."""
    with open(path, encoding="utf-8") as handle:
        return handle.read()


THE_TEXT_OF_THE_V2 = the_text_of(INSTANCE_OF_THE_V2)
THE_TEXT_OF_THE_ENDED_V2 = the_text_of(ENDED_OF_THE_V2)
THE_TEXT_OF_THE_BROKEN_V2 = the_text_of(BROKEN_OF_THE_V2)


# ---- the arguments of a step ------------------------------------------------


def t(value):
    """A wide text."""
    return ["t", value]


def i(value):
    """A signed number of four bytes."""
    return ["i", value]


def u(value):
    """An unsigned number of four bytes."""
    return ["u", value]


def p(value):
    """A pointer-sized number."""
    return ["p", value]


def ref(label):
    """The answer of the step of that label, as a number."""
    return ["ref", label]


def the_ten(name, params, extra=()):
    """The arguments of `ahkFunction` and `ahkPostFunction`: the name of the
    function, its ten parameters (the ones that were not given are the empty
    text, the way the fork's defaults are), and what comes after them."""
    params = list(params)[:10]
    return [t(name)] + [t(value) for value in params] + [t("")] * (10 - len(params)) + list(extra)


def call(name, args, ret, label):
    return {"call": name, "args": args, "ret": ret, "label": label}


def sleep(millis, label):
    return {"sleep": millis, "label": label}


def data(name, kind, label):
    return {"data": name, "kind": kind, "label": label}


def note(text):
    return {"note": text, "label": text}


def fault(label):
    """A step that faults on purpose: the self-check of the path a call that
    faults takes in this host."""
    return {"fault": True, "label": label}


# ---- the scenarios ----------------------------------------------------------

SCENARIOS = {}


def scenario(name, kind, steps, handlers=True):
    """One probe: the steps it runs, and whether the host installs the
    handlers that end the process when a call faults.

    WHY the handlers are optional: with no thread in the table at all the
    fault of the v2-H does not reach the handlers of the host -- the process
    dies of the access violation and the system makes its own invisible
    window on the interactive desktop. Those probes run with the error mode
    of the process alone, which is what kept the desktop clean when they were
    measured the first time.
    """
    SCENARIOS[name] = {"kind": kind, "steps": steps, "handlers": handlers}


# The v1-H before any instance: the dll is loaded and no script was started.
scenario(
    "v1-nothing",
    V1,
    [
        note("the exports of the v1-H with no instance: the dll is loaded and no script was started"),
        call("ahkIsUnicode", [], "int", "ahkIsUnicode"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar"),
        call("ahkgetvar", [t("A_AhkVersion"), u(0)], "text", "ahkgetvar A_AhkVersion"),
        call("ahkgetvar", [t("myvar"), u(1)], "text", "ahkgetvar myvar by address"),
        call("ahkassign", [t("myvar"), t("hello")], "int", "ahkassign myvar"),
        call("ahkExec", [t("global zz := 5")], "int", "ahkExec"),
        call("ahkFunction", the_ten("f", ["1", "2"]), "text", "ahkFunction f"),
        call("ahkPostFunction", the_ten("f", ["1", "2"]), "int", "ahkPostFunction f"),
        call("ahkLabel", [t("mylabel"), u(0)], "int", "ahkLabel mylabel"),
        call("ahkPause", [t("")], "int", "ahkPause the empty text"),
        call("ahkPause", [t("0")], "int", "ahkPause 0"),
        call("ahkFindFunc", [t("f")], "ptr", "ahkFindFunc f"),
        call("ahkFindLabel", [t("mylabel")], "ptr", "ahkFindLabel mylabel"),
        call("addScript", [t("global zz := 5"), i(0)], "ptr", "addScript"),
        call("addFile", [t(ADDED_TO_THE_V1), i(0)], "ptr", "addFile"),
        call("ahkExecuteLine", [p(0), u(0), u(0)], "ptr", "ahkExecuteLine of NULL"),
    ],
)

# The v1-H with an instance: the safe calls, in one process.
scenario(
    "v1-instance",
    V1,
    [
        note("the exports of the v1-H on an instance that runs a script of a file"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        call("ahkReady", [], "int", "ahkReady at once"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkIsUnicode", [], "int", "ahkIsUnicode"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar"),
        call("ahkgetvar", [t("A_AhkVersion"), u(0)], "text", "ahkgetvar A_AhkVersion"),
        call("ahkgetvar", [t("myvar"), u(1)], "text", "ahkgetvar myvar by address"),
        call("ahkgetvar", [t("A_AhkVersion"), u(1)], "text", "ahkgetvar A_AhkVersion by address"),
        call("ahkgetvar", [t("nosuchvar"), u(0)], "text", "ahkgetvar nosuchvar"),
        call("ahkgetvar", [t("1abc"), u(0)], "text", "ahkgetvar 1abc"),
        call("ahkgetvar", [t("touched"), u(0)], "text", "ahkgetvar touched"),
        call("ahkassign", [t("myvar"), t("world")], "int", "ahkassign myvar"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar after the assign"),
        call("ahkassign", [t("A_AhkVersion"), t("x")], "int", "ahkassign A_AhkVersion"),
        call("ahkassign", [t("1abc"), t("x")], "int", "ahkassign 1abc"),
        call("ahkFunction", the_ten("f", ["1", "2"]), "text", "ahkFunction f 1 2"),
        call("ahkFunction", the_ten("k", ["1"]), "text", "ahkFunction k 1"),
        call("ahkFunction", the_ten("k", ["1", "", "3"]), "text", "ahkFunction k 1 empty 3"),
        call("ahkFunction", the_ten("nosuchfunc", ["1"]), "text", "ahkFunction nosuchfunc"),
        call("ahkLabel", [t("mylabel"), u(0)], "int", "ahkLabel mylabel now"),
        call("ahkgetvar", [t("touched"), u(0)], "text", "ahkgetvar touched after the label"),
        call("ahkLabel", [t("mylabel"), u(1)], "int", "ahkLabel mylabel posted"),
        sleep(300, "a moment for the posted label"),
        call("ahkgetvar", [t("touched"), u(0)], "text", "ahkgetvar touched after the posted label"),
        call("ahkLabel", [t("nolabel"), u(0)], "int", "ahkLabel nolabel"),
        call("ahkFindFunc", [t("f")], "ptr", "ahkFindFunc f"),
        call("ahkFindFunc", [t("nosuchfunc")], "ptr", "ahkFindFunc nosuchfunc"),
        call("ahkFindLabel", [t("mylabel")], "ptr", "ahkFindLabel mylabel"),
        call("ahkFindLabel", [t("nolabel")], "ptr", "ahkFindLabel nolabel"),
        call("addScript", [t("global zz := 5"), i(1)], "ptr", "addScript that runs"),
        call("ahkgetvar", [t("zz"), u(0)], "text", "ahkgetvar zz"),
        call("ahkExec", [t("global yy := 7")], "int", "ahkExec"),
        call("ahkgetvar", [t("yy"), u(0)], "text", "ahkgetvar yy"),
        call("ahkExecuteLine", [p(0), u(0), u(0)], "ptr", "ahkExecuteLine of NULL"),
        call("ahkExecuteLine", [ref("ahkExecuteLine of NULL"), u(0), u(0)], "ptr", "ahkExecuteLine of the first line"),
        call("ahkPause", [t("")], "int", "ahkPause the empty text"),
        call("ahkPause", [t("0")], "int", "ahkPause 0"),
    ],
)

# A call of a function that requires more than the ten parameters of the
# export: the fork reports the error in the thread of the script and the
# caller never answers.
scenario(
    "v1-function-eleven",
    V1,
    [
        note("ahkFunction of a function of eleven parameters"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkFunction", the_ten("m", ["1"]), "text", "ahkFunction m of eleven parameters"),
        call("ahkReady", [], "int", "ahkReady after the call"),
    ],
)

# A call that is sent to the window of an instance that is paused: the fork
# suspends the thread of the script, and the message is never served.
scenario(
    "v1-paused-function",
    V1,
    [
        note("ahkFunction on an instance that is paused"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkPause", [t("")], "int", "ahkPause the empty text"),
        call("ahkPause", [t("1")], "int", "ahkPause 1"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar of the paused instance"),
        call("ahkFunction", the_ten("f", ["1", "2"]), "text", "ahkFunction f 1 2"),
        call("ahkReady", [], "int", "ahkReady after the call"),
    ],
)

# `ahkExec` of a text that does not load: the fork shows the error of the
# load and the caller never answers.
scenario(
    "v1-exec-broken",
    V1,
    [
        note("ahkExec of a text that does not load"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkExec", [t("this is not a line ((")], "int", "ahkExec of a text that does not load"),
        call("ahkReady", [], "int", "ahkReady after the call"),
    ],
)

# `addScript` of a text that does not load.
scenario(
    "v1-addscript-broken",
    V1,
    [
        note("addScript of a text that does not load"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("addScript", [t("this is not a line (("), i(0)], "ptr", "addScript of a text that does not load"),
        call("ahkReady", [], "int", "ahkReady after the call"),
    ],
)

# A post of a function that is there: the answer of the export, and whether
# the call ran in the script.
scenario(
    "v1-post-there",
    V1,
    [
        note("ahkPostFunction of a function of the script"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkPostFunction", the_ten("setit", []), "int", "ahkPostFunction setit"),
        sleep(500, "a moment for the posted call"),
        call("ahkgetvar", [t("posted"), u(0)], "text", "ahkgetvar posted"),
    ],
)

# A post of a function that is not there: the trap of the fork.
scenario(
    "v1-post-missing",
    V1,
    [
        note("ahkPostFunction of a function that is not there"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkPostFunction", the_ten("nosuchfunc", ["1"]), "int", "ahkPostFunction nosuchfunc"),
        call("ahkReady", [], "int", "ahkReady after the post"),
    ],
)

# A post of a function with too few parameters: the fork reports the error
# in the thread of the script.
scenario(
    "v1-post-few",
    V1,
    [
        note("ahkPostFunction of a function with too few parameters"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkPostFunction", the_ten("f", ["1"]), "int", "ahkPostFunction f with one parameter"),
        call("ahkReady", [], "int", "ahkReady after the post"),
    ],
)

# A number where the pointer of a line is expected: the trap of the fork.
scenario(
    "v1-executeline-number",
    V1,
    [
        note("ahkExecuteLine with a number where the pointer of a line is expected"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkExecuteLine", [p(12345), u(1), u(1)], "ptr", "ahkExecuteLine of the number 12345"),
        call("ahkReady", [], "int", "ahkReady after the call"),
    ],
)

# A pause: the fork suspends the thread of the script and never answers.
scenario(
    "v1-pause-on",
    V1,
    [
        note("ahkPause that pauses the script"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkPause", [t("")], "int", "ahkPause the empty text"),
        call("ahkPause", [t("1")], "int", "ahkPause 1"),
        call("ahkReady", [], "int", "ahkReady after the pause"),
    ],
)

# The end of the instance, and what the exports answer afterwards.
scenario(
    "v1-terminate",
    V1,
    [
        note("ahkTerminate on an instance, and the exports after it"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkTerminate", [i(0)], "int", "ahkTerminate 0"),
        call("ahkReady", [], "int", "ahkReady after the terminate"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar after the terminate"),
        call("ahkIsUnicode", [], "int", "ahkIsUnicode after the terminate"),
    ],
)

# The reload of the instance.
scenario(
    "v1-reload",
    V1,
    [
        note("ahkReload on an instance, and the exports after it"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar"),
        call("ahkReload", [i(0)], "int", "ahkReload 0"),
        sleep(1500, "a moment for the script to load again"),
        call("ahkReady", [], "int", "ahkReady after the reload"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar after the reload"),
    ],
)

# A script of a text: the instance of `ahktextdll`.
scenario(
    "v1-textdll",
    V1,
    [
        note("ahktextdll: an instance of a text instead of a file"),
        call(
            "ahktextdll",
            [t('#Persistent\n#NoTrayIcon\nmyvar := "from the text"\n'), t(""), t("")],
            "uint",
            "ahktextdll",
        ),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar"),
    ],
)

# A script that does not load.
scenario(
    "v1-broken",
    V1,
    [
        note("ahkdll of a file that does not load"),
        call("ahkdll", [t(BROKEN_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        call("ahkReady", [], "int", "ahkReady at once"),
        sleep(1500, "a moment for the thread to end"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar"),
    ],
)

# Two instances in one process: which one do the exports of the v1-H act on?
scenario(
    "v1-two",
    V1,
    [
        note("two instances in one process: the exports of the v1-H take no id"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll the first"),
        sleep(1500, "a moment for the first script to load"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar of the first"),
        call("ahkdll", [t(SECOND_INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll the second"),
        sleep(1500, "a moment for the second script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("ahkgetvar", [t("myvar"), u(0)], "text", "ahkgetvar myvar after the second"),
        call("ahkgetvar", [t("second"), u(0)], "text", "ahkgetvar second"),
    ],
)

# A file added to the instance.
scenario(
    "v1-addfile",
    V1,
    [
        note("addFile on an instance"),
        call("ahkdll", [t(INSTANCE_OF_THE_V1), t(""), t("")], "uint", "ahkdll"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [], "int", "ahkReady"),
        call("addFile", [t(ADDED_TO_THE_V1), i(1)], "ptr", "addFile that runs"),
        call("ahkgetvar", [t("added"), u(0)], "text", "ahkgetvar added"),
        call("addFile", [t(os.path.join(HERE, "there-is-no-such-file.ahk")), i(0)], "ptr", "addFile of a file that is not there"),
        call("ahkReady", [], "int", "ahkReady after the file that is not there"),
    ],
)

def nothing_of_the_v2(name, export, args, ret, what):
    """One export of the v2-H with no thread at all: the id 0 and an id that
    names no thread.

    WHY one probe per export: the fork faults in the caller for some of them,
    and a process that faulted measures nothing more.
    """
    scenario(
        name,
        V2,
        [
            note(f"{export} of the v2-H with no thread at all ({what})"),
            call(export, args + [u(0)], ret, f"{export} of the id 0"),
            call(export, args + [u(12345)], ret, f"{export} of an id that names no thread"),
        ],
        handlers=False,
    )


# The v2-H before any thread: one probe per export.
nothing_of_the_v2("v2-nothing-ready", "ahkReady", [], "int", "the state of a script")
nothing_of_the_v2("v2-nothing-getvar", "ahkgetvar", [t("myvar"), u(0)], "text", "a variable")
nothing_of_the_v2("v2-nothing-assign", "ahkassign", [t("myvar"), t("hello")], "int", "an assign")
nothing_of_the_v2("v2-nothing-exec", "ahkExec", [t("myvar := 1")], "int", "lines")
nothing_of_the_v2("v2-nothing-label", "ahkLabel", [t("mylabel"), u(0)], "int", "a label")
nothing_of_the_v2("v2-nothing-pause", "ahkPause", [t("")], "int", "the pause")
nothing_of_the_v2("v2-nothing-findfunc", "ahkFindFunc", [t("f")], "ptr", "a function")
nothing_of_the_v2("v2-nothing-findlabel", "ahkFindLabel", [t("mylabel")], "ptr", "a label")
nothing_of_the_v2("v2-nothing-addscript", "addScript", [t("myvar := 1"), i(0)], "ptr", "code")
nothing_of_the_v2(
    "v2-nothing-executeline", "ahkExecuteLine", [p(0), u(0), u(0)], "ptr", "a line"
)

scenario(
    "v2-nothing-function",
    V2,
    [
        note("ahkFunction of the v2-H with no thread at all"),
        call("ahkFunction", the_ten("f", ["1", "2"], [u(0)]), "text", "ahkFunction of the id 0"),
        call(
            "ahkFunction",
            the_ten("f", ["1", "2"], [u(12345)]),
            "text",
            "ahkFunction of an id that names no thread",
        ),
    ],
    handlers=False,
)

scenario(
    "v2-nothing-postfunction",
    V2,
    [
        note("ahkPostFunction of the v2-H with no thread at all"),
        call("ahkPostFunction", the_ten("f", ["1", "2"], [u(0)]), "int", "ahkPostFunction of the id 0"),
        call(
            "ahkPostFunction",
            the_ten("f", ["1", "2"], [u(12345)]),
            "int",
            "ahkPostFunction of an id that names no thread",
        ),
    ],
    handlers=False,
)

# The two data exports of the v2-H, read with no thread at all.
scenario(
    "v2-datum",
    V2,
    [
        note("the two data exports of the v2-H with no thread at all"),
        data("g_FirstThreadID", "uint32", "g_FirstThreadID"),
        data("g_ThreadExitApp", "ptr", "g_ThreadExitApp"),
    ],
)


# The v2-H with a thread: the calls that answer, from the safest to the
# riskiest. A call that faults ends the process, and the step that was in
# flight stays on record; the calls that are known to fault have a probe of
# their own.
scenario(
    "v2-thread",
    V2,
    [
        note("the exports of the v2-H on a thread made by NewThread"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        data("g_FirstThreadID", "uint32", "g_FirstThreadID after NewThread"),
        call("ahkReady", [u(0)], "int", "ahkReady of 0"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkgetvar", [t("myvar"), u(0), ref("NewThread")], "text", "ahkgetvar myvar"),
        call("ahkgetvar", [t("myvar"), u(1), ref("NewThread")], "text", "ahkgetvar myvar by address"),
        call("ahkFindFunc", [t("f"), ref("NewThread")], "ptr", "ahkFindFunc f"),
        call("ahkFindFunc", [t("nosuchfunc"), ref("NewThread")], "ptr", "ahkFindFunc nosuchfunc"),
        call("ahkFindLabel", [t("mylabel"), ref("NewThread")], "ptr", "ahkFindLabel mylabel"),
        call("ahkFindLabel", [t("nolabel"), ref("NewThread")], "ptr", "ahkFindLabel nolabel"),
        call("ahkLabel", [t("mylabel"), u(0), ref("NewThread")], "int", "ahkLabel mylabel now"),
        call("ahkgetvar", [t("touched"), u(0), ref("NewThread")], "text", "ahkgetvar touched"),
        call("ahkLabel", [t("nolabel"), u(0), ref("NewThread")], "int", "ahkLabel nolabel"),
        call("ahkFunction", the_ten("f", ["1", "2"], [ref("NewThread")]), "text", "ahkFunction f 1 2"),
        call("ahkFunction", the_ten("k", ["1"], [ref("NewThread")]), "text", "ahkFunction k 1"),
        call("ahkExec", [t("yy := 7"), ref("NewThread")], "int", "ahkExec"),
        call("ahkgetvar", [t("yy"), u(0), ref("NewThread")], "text", "ahkgetvar yy"),
        call("addScript", [t("zz := 5"), i(1), ref("NewThread")], "ptr", "addScript that runs"),
        call("ahkgetvar", [t("zz"), u(0), ref("NewThread")], "text", "ahkgetvar zz"),
        call("ahkExecuteLine", [p(0), u(0), u(0), ref("NewThread")], "ptr", "ahkExecuteLine of NULL"),
    ],
)

# `ahkgetvar` of a name that is not a variable of the thread.
scenario(
    "v2-getvar-missing",
    V2,
    [
        note("ahkgetvar of the v2-H for a name that is not a variable of the thread"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkgetvar", [t("nosuchvar"), u(0), ref("NewThread")], "text", "ahkgetvar nosuchvar"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
    ],
)

# `ahkFunction` of a function that is not there, in the v2-H.
scenario(
    "v2-function-missing",
    V2,
    [
        note("ahkFunction of the v2-H for a function that is not there"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkFunction", the_ten("nosuchfunc", ["1"], [ref("NewThread")]), "text", "ahkFunction nosuchfunc"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
    ],
)

# A built-in variable through `ahkgetvar` of the v2-H.
scenario(
    "v2-builtin",
    V2,
    [
        note("ahkgetvar of a built-in variable of the v2-H"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkgetvar", [t("A_ThreadID"), u(0), ref("NewThread")], "text", "ahkgetvar A_ThreadID"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
    ],
)

# A post of a function that is there, in the v2-H.
scenario(
    "v2-post-there",
    V2,
    [
        note("ahkPostFunction of a function of the thread"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkPostFunction", the_ten("setit", [], [ref("NewThread")]), "int", "ahkPostFunction setit"),
        sleep(500, "a moment for the posted call"),
        call("ahkgetvar", [t("posted"), u(0), ref("NewThread")], "text", "ahkgetvar posted"),
    ],
)

# A post of a function that is not there, in the v2-H.
scenario(
    "v2-post-missing",
    V2,
    [
        note("ahkPostFunction of a function that is not there"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkPostFunction", the_ten("nosuchfunc", ["1"], [ref("NewThread")]), "int", "ahkPostFunction nosuchfunc"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the post"),
    ],
)

def unknown_id_of_the_v2(name, export, args, ret, what):
    """One export of the v2-H with an id that names no thread, while a thread
    runs: what the fork answers when the table of threads has an entry and
    the id is not one of them.

    WHY one probe per export: the fork faults in the caller for some of them,
    and a process that faulted measures nothing more.
    """
    scenario(
        name,
        V2,
        [
            note(f"{export} of the v2-H with an id that names no thread ({what})"),
            call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
            sleep(1200, "a moment for the script to load"),
            call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
            call(export, args + [u(12345)], ret, f"{export} of an id that names no thread"),
            call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
        ],
    )


# The v2-H with an id that names no thread, while a thread runs.
unknown_id_of_the_v2("v2-unknown-ready", "ahkReady", [], "int", "the state of a script")
unknown_id_of_the_v2("v2-unknown-getvar", "ahkgetvar", [t("myvar"), u(0)], "text", "a variable")
unknown_id_of_the_v2("v2-unknown-assign", "ahkassign", [t("myvar"), t("hello")], "int", "an assign")
unknown_id_of_the_v2("v2-unknown-exec", "ahkExec", [t("myvar := 1")], "int", "lines")
unknown_id_of_the_v2("v2-unknown-label", "ahkLabel", [t("mylabel"), u(0)], "int", "a label")
unknown_id_of_the_v2("v2-unknown-pause", "ahkPause", [t("")], "int", "the pause")
unknown_id_of_the_v2("v2-unknown-findfunc", "ahkFindFunc", [t("f")], "ptr", "a function")
unknown_id_of_the_v2("v2-unknown-findlabel", "ahkFindLabel", [t("mylabel")], "ptr", "a label")
unknown_id_of_the_v2("v2-unknown-addscript", "addScript", [t("myvar := 1"), i(0)], "ptr", "code")
unknown_id_of_the_v2(
    "v2-unknown-executeline", "ahkExecuteLine", [p(0), u(0), u(0)], "ptr", "a line"
)

scenario(
    "v2-unknown-function",
    V2,
    [
        note("ahkFunction of the v2-H with an id that names no thread"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call(
            "ahkFunction",
            the_ten("f", ["1", "2"], [u(12345)]),
            "text",
            "ahkFunction of an id that names no thread",
        ),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
    ],
)

scenario(
    "v2-unknown-postfunction",
    V2,
    [
        note("ahkPostFunction of the v2-H with an id that names no thread"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call(
            "ahkPostFunction",
            the_ten("f", ["1", "2"], [u(12345)]),
            "int",
            "ahkPostFunction of an id that names no thread",
        ),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
    ],
)

# `ahkassign` on a live thread of the v2-H: the caller hangs.
scenario(
    "v2-assign-live",
    V2,
    [
        note("ahkassign on a thread that runs"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1500, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkassign", [t("myvar"), t("world"), ref("NewThread")], "int", "ahkassign myvar"),
        call("ahkgetvar", [t("myvar"), u(0), ref("NewThread")], "text", "ahkgetvar myvar after the assign"),
    ],
)

# A pause in the v2-H: one probe for each shape the first parameter may
# have. The release exports `ahkPause` under the name of the older revision,
# and the newer sources declare `ahkPause(int aNewState, DWORD aThreadID)`:
# only a call answers which one the release takes.
scenario(
    "v2-pause-text",
    V2,
    [
        note("ahkPause of the v2-H with a text as its first parameter"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkPause", [t("1"), ref("NewThread")], "int", "ahkPause the text 1"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the pause"),
    ],
)

scenario(
    "v2-pause-int",
    V2,
    [
        note("ahkPause of the v2-H with a number as its first parameter"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkPause", [i(1), ref("NewThread")], "int", "ahkPause the number 1"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the pause"),
    ],
)

scenario(
    "v2-pause-zero",
    V2,
    [
        note("ahkPause of the v2-H with the number 0 as its first parameter"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("ahkPause", [i(0), ref("NewThread")], "int", "ahkPause the number 0"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the pause"),
    ],
)

def ended_of_the_v2(name, export, args, ret, what):
    """One export of the v2-H for a thread whose script ended.

    WHY one probe per export: the fork faults in the caller for some of them,
    and a process that faulted measures nothing more.
    """
    scenario(
        name,
        V2,
        [
            note(f"{export} of the v2-H for a thread whose script ended ({what})"),
            call("NewThread", [t(THE_TEXT_OF_THE_ENDED_V2), t(""), t("probe")], "uint", "NewThread"),
            sleep(1200, "a moment for the script to end"),
            call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread that ended"),
            call(export, args + [ref("NewThread")], ret, f"{export} of the thread that ended"),
            call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
        ],
    )


# A thread that ended: what each export answers for it.
ended_of_the_v2("v2-ended-ready", "ahkReady", [], "int", "the state of a script")
ended_of_the_v2("v2-ended-getvar", "ahkgetvar", [t("myvar"), u(0)], "text", "a variable")
ended_of_the_v2("v2-ended-assign", "ahkassign", [t("myvar"), t("x")], "int", "an assign")
ended_of_the_v2("v2-ended-exec", "ahkExec", [t("myvar := 1")], "int", "lines")
ended_of_the_v2("v2-ended-label", "ahkLabel", [t("mylabel"), u(0)], "int", "a label")
ended_of_the_v2("v2-ended-pause", "ahkPause", [t("")], "int", "the pause")
ended_of_the_v2("v2-ended-findfunc", "ahkFindFunc", [t("f")], "ptr", "a function")
ended_of_the_v2("v2-ended-findlabel", "ahkFindLabel", [t("mylabel")], "ptr", "a label")
ended_of_the_v2("v2-ended-addscript", "addScript", [t("myvar := 1"), i(0)], "ptr", "code")
ended_of_the_v2(
    "v2-ended-executeline", "ahkExecuteLine", [p(0), u(0), u(0)], "ptr", "a line"
)

# The tail of the calls of a thread that runs: the code that is added, the
# line that is executed, and the variable the added code made.
scenario(
    "v2-thread-tail",
    V2,
    [
        note("addScript and ahkExecuteLine of the v2-H on a thread that runs"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to load"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread"),
        call("addScript", [t("zz := 5"), i(1), ref("NewThread")], "ptr", "addScript that runs"),
        call("ahkgetvar", [t("zz"), u(0), ref("NewThread")], "text", "ahkgetvar zz"),
        call("ahkExecuteLine", [p(0), u(0), u(0), ref("NewThread")], "ptr", "ahkExecuteLine of NULL"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the calls"),
    ],
)

# `ahkFunction` and `ahkPostFunction` of a thread that ended.
scenario(
    "v2-ended-function",
    V2,
    [
        note("ahkFunction of the v2-H for a thread whose script ended"),
        call("NewThread", [t(THE_TEXT_OF_THE_ENDED_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to end"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread that ended"),
        call("ahkFunction", the_ten("f", ["1", "2"], [ref("NewThread")]), "text", "ahkFunction"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
    ],
)

scenario(
    "v2-ended-postfunction",
    V2,
    [
        note("ahkPostFunction of the v2-H for a thread whose script ended"),
        call("NewThread", [t(THE_TEXT_OF_THE_ENDED_V2), t(""), t("probe")], "uint", "NewThread"),
        sleep(1200, "a moment for the script to end"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady of the thread that ended"),
        call("ahkPostFunction", the_ten("f", ["1", "2"], [ref("NewThread")]), "int", "ahkPostFunction"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady after the call"),
    ],
)

# A thread whose script does not load.
scenario(
    "v2-broken",
    V2,
    [
        note("NewThread of a script that does not load"),
        call("NewThread", [t(THE_TEXT_OF_THE_BROKEN_V2), t(""), t("probe")], "uint", "NewThread"),
        data("g_FirstThreadID", "uint32", "g_FirstThreadID after NewThread"),
        sleep(1500, "a moment for the thread to end"),
        call("ahkReady", [ref("NewThread")], "int", "ahkReady"),
        call("ahkgetvar", [t("myvar"), u(0), ref("NewThread")], "text", "ahkgetvar myvar"),
    ],
)

# Two threads of the v2-H: the ids, and that a global of one is not seen by
# the other.
scenario(
    "v2-two",
    V2,
    [
        note("two threads of the v2-H"),
        call("NewThread", [t(THE_TEXT_OF_THE_V2), t(""), t("first")], "uint", "NewThread the first"),
        sleep(1200, "a moment for the first script to load"),
        call("NewThread", [t('SetTimer(() => 0, 500)\nmyvar := "second"\n'), t(""), t("second")], "uint", "NewThread the second"),
        sleep(1200, "a moment for the second script to load"),
        call("ahkReady", [ref("NewThread the first")], "int", "ahkReady of the first"),
        call("ahkReady", [ref("NewThread the second")], "int", "ahkReady of the second"),
        call("ahkgetvar", [t("myvar"), u(0), ref("NewThread the first")], "text", "ahkgetvar myvar of the first"),
        call("ahkgetvar", [t("myvar"), u(0), ref("NewThread the second")], "text", "ahkgetvar myvar of the second"),
    ],
)


# The self-check of the path a faulting call takes: the host faults on
# purpose, and the answer file must keep the step that was in flight and no
# window of the system may appear on the interactive desktop.
scenario(
    "self-check-fault",
    V1,
    [
        note("the self-check of a call that faults: the host reads the address 0"),
        call("ahkIsUnicode", [], "int", "ahkIsUnicode"),
        fault("a read of the address 0"),
        call("ahkIsUnicode", [], "int", "ahkIsUnicode after the fault"),
    ],
)


# ---- the host ---------------------------------------------------------------

THE_TYPES = {
    "t": ctypes.c_wchar_p,
    "i": ctypes.c_int,
    "u": ctypes.c_uint,
    "p": ctypes.c_void_p,
}

THE_ANSWERS = {
    "int": ctypes.c_int,
    "uint": ctypes.c_uint,
    "ptr": ctypes.c_size_t,
    "text": ctypes.c_wchar_p,
    "bool": ctypes.c_int,
}

# The error mode of the process: a call that faults in the caller must not
# make the system put a window of its own ("the program has stopped
# working") on the desktop of the owner. The windows of the fork itself --
# the dialog of a load error, on the desktop of the probe -- are not touched
# by this.
SEM_FAILCRITICALERRORS = 0x0001
SEM_NOGPFAULTERRORBOX = 0x0002
SEM_NOOPENFILEERRORBOX = 0x8000


def the_answer(ret, value):
    """What a call answered, in a shape the report can carry."""
    if ret == "text":
        if value is None:
            return {"null": True}
        return {"text": value}
    number = int(value)
    if ret == "ptr":
        return {"value": number, "hex": hex(number)}
    return {"value": number}


def the_answer_file(path):
    return path


# ---- what a call that faults does to the process ----------------------------

# The exceptions of the machine that a call of the fork dies of. A call that
# faults in the caller must end the process without the window of the system
# ("the program has stopped working") that Windows shows for a process that
# crashed: that window is made on the interactive desktop of the owner, and
# the probes of this tree never put anything there. A vectored handler ends
# the process abruptly instead, and the answer file keeps the step that was
# in flight.
EXCEPTION_ACCESS_VIOLATION = 0xC0000005
EXCEPTION_STACK_OVERFLOW = 0xC00000FD
EXCEPTION_STACK_BUFFER_OVERRUN = 0xC0000409
EXCEPTION_ILLEGAL_INSTRUCTION = 0xC000001D
THE_FAULTS = (
    EXCEPTION_ACCESS_VIOLATION,
    EXCEPTION_STACK_OVERFLOW,
    EXCEPTION_STACK_BUFFER_OVERRUN,
    EXCEPTION_ILLEGAL_INSTRUCTION,
)
EXCEPTION_CONTINUE_SEARCH = 0
# The exit code of a process that a faulting call ended.
THE_EXIT_OF_A_FAULT = 70

THE_HANDLER = ctypes.WINFUNCTYPE(ctypes.c_ulong, ctypes.c_void_p)

# The flags of the reporting of the faults of Windows: `NOUI` asks the
# system not to show a window of its own when a process dies of a fault.
WER_FAULT_REPORTING_FLAG_NOUI = 0x00000002

# The filter of the exceptions nothing handled: it ends the process the same
# way the vectored handler does, for a fault that reaches the top of the
# stack of a thread.
THE_FILTER = ctypes.WINFUNCTYPE(ctypes.c_long, ctypes.c_void_p)


def the_handlers_of_a_fault(fault_file):
    """The two handlers that end the process when a call of the fork faults:
    a vectored one (the first to see an exception) and the filter of the
    exceptions nothing handled. Each writes the code of the exception into
    `fault_file` and ends the process abruptly, so that no window of the
    system is made for a process that died of a fault."""
    descriptor = os.open(fault_file, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o644)
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.GetCurrentProcess.restype = ctypes.c_void_p
    kernel32.TerminateProcess.argtypes = [ctypes.c_void_p, ctypes.c_uint]

    def end(code):
        try:
            os.write(descriptor, f"{code:#010x}\n".encode("ascii"))
        except Exception:
            pass
        # An abrupt end: no handler of the dll runs, and the system makes no
        # window of its own.
        kernel32.TerminateProcess(kernel32.GetCurrentProcess(), THE_EXIT_OF_A_FAULT)

    def the_code_of(pointers):
        record = ctypes.c_void_p.from_address(pointers).value
        return ctypes.c_uint32.from_address(record).value

    def vectored(pointers):
        try:
            code = the_code_of(pointers)
        except Exception:
            code = 0
        if code not in THE_FAULTS:
            return EXCEPTION_CONTINUE_SEARCH
        end(code)
        return EXCEPTION_CONTINUE_SEARCH

    def unhandled(pointers):
        try:
            code = the_code_of(pointers)
        except Exception:
            code = 0
        end(code)
        return EXCEPTION_CONTINUE_SEARCH

    return THE_HANDLER(vectored), THE_FILTER(unhandled)


def main():
    if len(sys.argv) != 4:
        print("python host.py <dll> <scenario> <answer.json>", file=sys.stderr)
        return 64
    dll_path, name, answer_path = sys.argv[1], sys.argv[2], sys.argv[3]
    if name not in SCENARIOS:
        print(f"there is no scenario named {name}", file=sys.stderr)
        return 65
    steps = SCENARIOS[name]["steps"]
    record = {
        "dll": dll_path,
        "scenario": name,
        "kind": SCENARIOS[name]["kind"],
        "python": sys.version,
        "started": time.time(),
        "steps": [],
        "ended": False,
    }
    answers = {}

    def write():
        with open(answer_path, "w", encoding="utf-8") as handle:
            json.dump(record, handle, indent=2, ensure_ascii=False)

    write()
    started = time.perf_counter()
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.SetErrorMode(
        SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX
    )
    try:
        werapi = ctypes.WinDLL("werapi", use_last_error=True)
        werapi.WerSetFlags.argtypes = [ctypes.c_ulong]
        werapi.WerSetFlags(WER_FAULT_REPORTING_FLAG_NOUI)
        record["wer_no_ui"] = True
    except Exception as error:  # the library of the reporting is not there
        record["wer_no_ui"] = f"no: {error!r}"
    kernel32.AddVectoredExceptionHandler.restype = ctypes.c_void_p
    kernel32.AddVectoredExceptionHandler.argtypes = [ctypes.c_ulong, THE_HANDLER]
    kernel32.SetUnhandledExceptionFilter.restype = ctypes.c_void_p
    kernel32.SetUnhandledExceptionFilter.argtypes = [THE_FILTER]
    if SCENARIOS[name].get("handlers", True):
        the_vectored, the_unhandled = the_handlers_of_a_fault(answer_path + ".fault")
        installed = kernel32.AddVectoredExceptionHandler(1, the_vectored)
        record["vectored_handler"] = "installed" if installed else "not installed"
        kernel32.SetUnhandledExceptionFilter(the_unhandled)
    else:
        record["vectored_handler"] = "not installed: the fault of this probe does not reach it"
    write()
    dll = ctypes.WinDLL(dll_path)
    for index, step in enumerate(steps):
        entry = {
            "label": step["label"],
            "at_ms": round((time.perf_counter() - started) * 1000.0, 1),
        }
        if "call" in step:
            entry["call"] = step["call"]
            entry["args"] = [value for _, value in step["args"]]
        # The step that is in flight is on record before it is made: a call
        # that faults or hangs leaves it there.
        record["steps"].append(entry)
        write()
        try:
            if "note" in step:
                entry["note"] = step["note"]
            elif "fault" in step:
                # The read of the address 0: the fault the self-check makes.
                ctypes.string_at(0)
            elif "sleep" in step:
                entry["sleep"] = step["sleep"]
                time.sleep(step["sleep"] / 1000.0)
            elif "data" in step:
                kind = {"uint32": ctypes.c_uint32, "ptr": ctypes.c_void_p}[step["kind"]]
                value = kind.in_dll(dll, step["data"]).value
                entry["data"] = step["data"]
                entry["answer"] = {"value": int(value), "hex": hex(int(value))}
            else:
                arguments = []
                for kind, value in step["args"]:
                    if kind == "ref":
                        if value not in answers:
                            raise RuntimeError(f"the step {value} did not answer a number")
                        arguments.append(THE_TYPES["p"](answers[value]))
                    else:
                        arguments.append(THE_TYPES[kind](value))
                export = getattr(dll, step["call"])
                export.argtypes = [
                    THE_TYPES[kind] if kind != "ref" else ctypes.c_void_p
                    for kind, _ in step["args"]
                ]
                export.restype = THE_ANSWERS[step["ret"]]
                value = export(*arguments)
                entry["answer"] = the_answer(step["ret"], value)
                if step["ret"] != "text":
                    answers[step["label"]] = int(value)
        except Exception as error:  # the call faulted, or the export is not there
            entry["error"] = repr(error)
        write()
    record["ended"] = True
    write()
    return 0


if __name__ == "__main__":
    sys.exit(main())
