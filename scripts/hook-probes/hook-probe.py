# SPDX-License-Identifier: AGPL-3.0-only
"""Run a probe of the hook of the keyboard, push keys, and print the log the
probe wrote.

    python scripts/hook-probes/hook-probe.py <probe.ahk> <official|tree> [options] [word ...]

The words say what is pushed. A word is a text (`btw`), a key in braces
(`{F9}`, `{Space}`, `{Win down}`, `{Win up}`) or a combination (`Win+e`,
`Ctrl+Alt+e`, `Ctrl+q`): the modifiers go down, the key goes down and up, and
the modifiers go up. The keys are injected with `keybd_event` and carry no
mark, so the official of the v2.0.33 and the tree both see them
(`mark-of-the-send.py` reads the mark of what a script sends).

    --log PATH        where the probe writes (the runner names it to the
                      probe in `AHK_PROBE_LOG`; the default is a file of the
                      temporary folder, named after the probe)
    --wait SECONDS    the time before the first key when the keys go to
                      whatever has the focus, and the time the window of
                      the probe is waited for with `--own-window`
                      (default: 2)
    --settle SECONDS  the time after the window took the focus (default: 0.6)
    --after SECONDS   the time after the last key (default: 2.2)
    --own-window      push the keys only into the window of the probe: the
                      window is waited for and asked once, and nothing is
                      pushed when it did not take the focus

The tree runs from `AHK_RUST` (default: `target/debug/ahk.exe`). The official
is the copy of the v2.0.33 of scoop, the vanilla release -- the copy that is
installed in `Program Files` is another version -- and `AHK_V2` says another
one. `AHK_V1` and `official-v1` are the v1.1.37.02, the same way.
"""

import argparse
import ctypes
import os
import pathlib
import subprocess
import sys
import tempfile
import time

user32 = ctypes.windll.user32
user32.keybd_event.argtypes = [ctypes.c_ubyte, ctypes.c_ubyte, ctypes.c_ulong, ctypes.c_size_t]
user32.MapVirtualKeyW.argtypes = [ctypes.c_uint, ctypes.c_uint]
user32.MapVirtualKeyW.restype = ctypes.c_uint
user32.GetForegroundWindow.restype = ctypes.c_void_p
user32.GetWindowThreadProcessId.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_ulong)]
user32.GetClassNameW.argtypes = [ctypes.c_void_p, ctypes.c_wchar_p, ctypes.c_int]
user32.SetForegroundWindow.argtypes = [ctypes.c_void_p]
user32.SetForegroundWindow.restype = ctypes.c_int
user32.IsWindowVisible.argtypes = [ctypes.c_void_p]
P = ctypes.c_void_p
L = ctypes.c_longlong
WNDENUMPROC = ctypes.WINFUNCTYPE(ctypes.c_bool, P, L)
user32.EnumWindows.argtypes = [WNDENUMPROC, L]
KEYEVENTF_KEYUP = 0x0002

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
THE_SCOOP = (
    pathlib.Path(os.environ.get("USERPROFILE", r"C:\Users\default"))
    / "scoop"
    / "apps"
    / "autohotkey"
    / "current"
)
THE_INSTALLED = pathlib.Path(r"C:\Program Files\AutoHotkey")

# The keys the words name, by the number Windows gives them.
MODIFIERS = {"Win": 0x5B, "Ctrl": 0xA2, "Shift": 0xA0, "Alt": 0xA4}
NAMED = {
    " ": 0x20,
    "Space": 0x20,
    "Enter": 0x0D,
    "Return": 0x0D,
    "Tab": 0x09,
    "Backspace": 0x08,
    "BS": 0x08,
    "Esc": 0x1B,
    "Escape": 0x1B,
    "Ins": 0x2D,
    "Insert": 0x2D,
    "Del": 0x2E,
    "Delete": 0x2E,
    "Home": 0x24,
    "End": 0x23,
    "PgUp": 0x21,
    "PgDn": 0x22,
    "Up": 0x26,
    "Down": 0x28,
    "Left": 0x25,
    "Right": 0x27,
    ".": 0xBE,
    ",": 0xBC,
    "-": 0xBD,
    "=": 0xBB,
    "/": 0xBF,
    ";": 0xBA,
    "'": 0xDE,
    "[": 0xDB,
    "]": 0xDD,
    "\\": 0xDC,
    "`": 0xC0,
}


def the_key(name):
    """The number of the key a word names."""
    if name in MODIFIERS:
        return MODIFIERS[name]
    if name in NAMED:
        return NAMED[name]
    if len(name) == 1 and ("a" <= name <= "z" or "A" <= name <= "Z"):
        return 0x41 + ord(name.lower()) - ord("a")
    if len(name) == 1 and name.isdigit():
        return 0x30 + int(name)
    if len(name) in (2, 3) and name[0] in "fF" and name[1:].isdigit() and 1 <= int(name[1:]) <= 24:
        return 0x6F + int(name[1:])
    raise SystemExit(f"hook-probe: no key is named {name!r}")


def the_pushes(word):
    """The pushes of one word: pairs of the key and whether it goes down."""
    if word.startswith("{") and word.endswith("}"):
        inner = word[1:-1]
        for tail, down in ((" down", True), (" up", False)):
            if inner.endswith(tail):
                return [(the_key(inner[: -len(tail)].strip()), down)]
        key = the_key(inner)
        return [(key, True), (key, False)]
    if "+" in word:
        parts = word.split("+")
        held = [the_key(part) for part in parts[:-1]]
        key = the_key(parts[-1])
        return (
            [(one, True) for one in held]
            + [(key, True), (key, False)]
            + [(one, False) for one in reversed(held)]
        )
    # A text: one character after the other. A capital asks the shift.
    pushes = []
    for character in word:
        key = the_key(character.lower())
        if character.isupper():
            pushes += [(MODIFIERS["Shift"], True), (key, True), (key, False), (MODIFIERS["Shift"], False)]
        else:
            pushes += [(key, True), (key, False)]
    return pushes


def the_push(pushes, pace):
    for key, down in pushes:
        user32.keybd_event(key, user32.MapVirtualKeyW(key, 0), 0 if down else KEYEVENTF_KEYUP, 0)
        time.sleep(pace)


def the_window_of(pid):
    """The window of the script of a process: the visible one of its class."""
    found = []

    def visit(hwnd, _):
        owner = ctypes.c_ulong()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value != pid:
            return True
        name = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, name, 64)
        if name.value == "AutoHotkeyGUI" and user32.IsWindowVisible(hwnd):
            found.append(hwnd)
        return True

    user32.EnumWindows(WNDENUMPROC(visit), 0)
    return found[0] if found else None


def the_binary(engine):
    """The program that runs the probe, and whether it is the tree."""
    said = os.environ.get("AHK_V2")
    if engine == "official":
        said = said or str(THE_SCOOP / "v2" / "AutoHotkey64.exe")
        if not pathlib.Path(said).exists():
            raise SystemExit(f"hook-probe: the official of the v2 is not at {said}; say AHK_V2")
        return [said], False
    said = said or str(THE_SCOOP / "v1.1.37.02" / "AutoHotkeyU64.exe")
    if engine == "official-v1":
        said = os.environ.get("AHK_V1") or said
        if not pathlib.Path(said).exists():
            said = str(THE_INSTALLED / "v1.1.37.02" / "AutoHotkeyU64.exe")
        if not pathlib.Path(said).exists():
            raise SystemExit(f"hook-probe: the official of the v1 is not at {said}; say AHK_V1")
        return [said], False
    if engine == "tree":
        said = os.environ.get("AHK_RUST") or str(ROOT / "target" / "debug" / "ahk.exe")
        if not pathlib.Path(said).exists():
            raise SystemExit(f"hook-probe: the tree is not built at {said}; say AHK_RUST")
        return [said, "--auto-ok"], True
    raise SystemExit("hook-probe: the engine is official, official-v1 or tree")


def the_leftovers(probe):
    """The processes that run the probe already.

    A probe of the hook stays for the whole of its run, and one that was
    left behind answers the keys with the ones of the new run: the measured
    answer is then the answer of two scripts. The runner refuses to start
    while one is there.
    """
    found = []
    command = [
        "powershell",
        "-NoProfile",
        "-Command",
        "Get-CimInstance Win32_Process | ForEach-Object { \"$($_.ProcessId)`t$($_.CommandLine)\" }",
    ]
    listing = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    wanted = str(probe).lower()
    for line in listing.stdout.decode("utf-8", errors="replace").splitlines():
        number, _, the_command = line.partition("\t")
        if wanted in the_command.lower() and "hook-probe.py" not in the_command:
            found.append(f"{number} ({the_command.strip()[:120]})")
    return found


def main():
    main_with(sys.argv[1:])


def main_with(argv):
    """The run, with the words of the command line given by the caller."""
    parser = argparse.ArgumentParser(description="run a probe of the hook of the keyboard")
    parser.add_argument("probe")
    parser.add_argument("engine")
    parser.add_argument("words", nargs="*")
    parser.add_argument("--log")
    parser.add_argument("--wait", type=float, default=2.0, help="the time before the first key")
    parser.add_argument("--settle", type=float, default=0.6, help="the time after the window took the focus")
    parser.add_argument("--after", type=float, default=2.2)
    parser.add_argument("--pace", type=float, default=0.05, help="the time between two pushes")
    parser.add_argument("--own-window", action="store_true")
    # A word that begins with a space is not an argument the parser knows
    # where to put when it comes after an option: the ones it leaves out are
    # words too.
    args, the_rest = parser.parse_known_args(
        [word for word in argv if word != "--"]
    )
    args.words = args.words + [word for word in the_rest if word != "--"]

    probe = pathlib.Path(args.probe).resolve()
    the_left = the_leftovers(probe)
    if the_left:
        raise SystemExit("hook-probe: the probe is running already; end it first:\n    " + "\n    ".join(the_left))
    the_log = pathlib.Path(args.log) if args.log else pathlib.Path(tempfile.gettempdir()) / "ahk-hook-probes" / f"{probe.stem}.log"
    the_log.parent.mkdir(parents=True, exist_ok=True)
    if the_log.exists():
        the_log.unlink()
    command, is_tree = the_binary(args.engine)
    command += [str(probe)]
    the_environment = dict(os.environ, AHK_PROBE_LOG=str(the_log))
    process = subprocess.Popen(command, env=the_environment, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        the_run(process, args, the_log, is_tree)
    finally:
        # The probe stays for the whole of its run: it is ended here, whatever
        # happened above -- a probe left behind answers the keys of the next
        # run.
        if process.poll() is None:
            process.kill()
        process.communicate(timeout=10)


def the_run(process, args, the_log, is_tree):
    typed = True
    if not args.own_window:
        # The probe is given the time to load and to register what it
        # watches: a key that comes before that is a key of another program
        # -- measured, the `Win+e` pushed at once opened the Explorer.
        time.sleep(args.wait)
    if args.own_window:        # No key is pushed to give the focus to the window of the probe: an
        # Alt that is tapped for that puts the window of the foreground in
        # the mode of its menu, and the script of the probe is not answered
        # until the mode is over. The window is waited for instead, and
        # asked once.
        typed = False
        deadline = time.monotonic() + args.wait
        hwnd = None
        while time.monotonic() < deadline and process.poll() is None:
            hwnd = the_window_of(process.pid)
            if hwnd and user32.GetForegroundWindow() == hwnd:
                break
            time.sleep(0.05)
        if hwnd:
            if user32.GetForegroundWindow() != hwnd:
                user32.SetForegroundWindow(hwnd)
                deadline = time.monotonic() + 2.0
                while time.monotonic() < deadline and process.poll() is None:
                    if user32.GetForegroundWindow() == hwnd:
                        break
                    time.sleep(0.05)
            typed = user32.GetForegroundWindow() == hwnd
            # The activation of a window takes its time, and a key that comes
            # in the middle of it is a key lost.
            time.sleep(args.settle)
    pushes = [push for word in args.words for push in the_pushes(word)]
    if typed:
        the_push(pushes, args.pace)
    time.sleep(args.after)
    process.kill()
    out, err = process.communicate(timeout=10)
    print(f"--- {args.engine} {' '.join(args.words)!r}:")
    if not typed:
        print("    the window of the probe did not take the focus; nothing was pushed")
    if is_tree and os.environ.get("AHK_PROBE_STDERR"):
        for line in err.decode("utf-8", errors="replace").splitlines():
            print("    stderr:", line)
    if is_tree:
        for line in out.decode("utf-8", errors="replace").splitlines():
            print("    stdout:", line[:400])
    if the_log.exists():
        for line in the_log.read_text(encoding="utf-8", errors="replace").splitlines():
            print("   ", line)
    else:
        print("    (no log)")


if __name__ == "__main__":
    main()
