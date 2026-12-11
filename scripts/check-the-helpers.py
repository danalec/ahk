"""The ops of the tree against the ops of the helpers.

    python scripts/check-the-helpers.py

The GUI of the script, the box of a message and the tray of a Mac are a
program of PyObjC, and it only runs on a Mac. The op that the tree asks
of it and that it does not know is a silence: the helper answers nothing,
and the tree waits for an answer that never comes.

The check is a reading of two sources: the ops that the tree sends, in
the Rust of the desktop, and the ops that each helper knows, in the
python of it. The gate is the difference, and the control is the gate
itself: an op that the tree sends and that no helper knows fails here.

WHY the python is not run: the helper of a Mac imports the AppKit, and a
host that is not a Mac cannot import it. The parser of the python does
not import anything, and the shape of the helper is read here and in the
CI.
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCES = ROOT / "crates/ahk-box/src"
HELPERS = ROOT / "crates/ahk-box/helper"

# The op of the tray of the script: the window of the script has no icon
# of its own, and the tray is the other program.
THE_ICON_IS_OF_THE_TRAY = {"icon"}

# The op of the box of a message of a Mac: the helper of a Mac draws it
# with an `NSAlert`, and the box of the box is drawn by the `zenity` of the
# system. The op is of a Mac alone.
THE_MESSAGE_IS_OF_A_MAC = {"message"}


def the_ops_the_tree_sends() -> set:
    """The names of the ops that the Rust of the desktop sends."""
    found = set()
    for path in sorted(SOURCES.rglob("*.rs")):
        # `linux_spy.rs` talks to its own inline GTK Window Spy script, not
        # to the shared macOS/Linux GUI helpers (`ahk-gui.py`, `ahk-gui-mac.py`).
        if path.name == "linux_spy.rs":
            continue
        text = path.read_text(encoding="utf-8")
        for match in re.finditer(r'\\?"op\\?"\s*:\s*\\?"([a-z0-9-]+)\\?"', text):
            found.add(match.group(1))
    return found


def the_ops_a_helper_knows(path: pathlib.Path) -> set:
    """The names of the ops that the python of the helper handles.

    An op is known when the helper has a branch for it: the branch that
    does the thing, and the branch that refuses it with the reason of the
    machine. The branch that refuses a list of ops at once counts as the
    branch of each one of them.
    """
    text = path.read_text(encoding="utf-8")
    found = set()
    for match in re.finditer(r'op\s*==\s*["\']([a-z0-9-]+)["\']', text):
        found.add(match.group(1))
    for match in re.finditer(r'op\s+in\s+\(([^)]*)\)', text):
        for name in re.findall(r'["\']([a-z0-9-]+)["\']', match.group(1)):
            found.add(name)
    return found


def the_ops_a_helper_refuses(path: pathlib.Path) -> dict:
    """The ops that the helper refuses, and the reason of each one.

    A branch that answers with `the_not_carried` is a branch that refuses
    the op with the reason of the machine: the op is carried by the tree,
    and the machine of that host cannot do it.

    WHY the reason matters: the notes of the capability of the grid name
    the parts that refuse, and the gate is what says that the names are
    the ones of the helper.
    """
    text = path.read_text(encoding="utf-8")
    refused = {}
    branches = list(
        re.finditer(
            r'(?:el)?if\s+op\s*(?:==\s*["\']([a-z0-9-]+)["\']|in\s+\(([^)]*)\))\s*:', text
        )
    )
    for index, branch in enumerate(branches):
        names = []
        if branch.group(1):
            names = [branch.group(1)]
        else:
            names = re.findall(r'["\']([a-z0-9-]+)["\']', branch.group(2))
        # The body of the branch is the text between it and the next one.
        end = branches[index + 1].start() if index + 1 < len(branches) else len(text)
        body = text[branch.end() : end]
        reason = re.search(r'the_not_carried\(\s*op\s*,\s*["\']([^"\']*)["\']', body)
        if not reason:
            continue
        for name in names:
            refused[name] = reason.group(1)
    return refused


def main() -> int:
    """The ops that the tree sends and that a helper does not know."""
    sent = the_ops_the_tree_sends()
    print("the ops that the tree sends: %d" % len(sent))
    failures = 0
    for name, without in (
        ("ahk-gui.py", THE_MESSAGE_IS_OF_A_MAC | THE_ICON_IS_OF_THE_TRAY),
        ("ahk-gui-mac.py", THE_ICON_IS_OF_THE_TRAY),
    ):
        path = HELPERS / name
        if not path.is_file():
            print("  the helper is not there: %s" % path)
            failures += 1
            continue
        known = the_ops_a_helper_knows(path)
        wanted = sent - without
        missing = sorted(wanted - known)
        print("  %s knows %d ops, and misses %d" % (name, len(known), len(missing)))
        for op in missing:
            print("    the op that the tree sends and that the helper does not know: %s" % op)
        failures += len(missing)
    tray = HELPERS / "ahk-tray.py"
    if not tray.is_file():
        print("  the helper of the tray is not there: %s" % tray)
        failures += 1
    else:
        known = the_ops_a_helper_knows(tray)
        missing = sorted((THE_ICON_IS_OF_THE_TRAY | {"quit"}) - known)
        print("  ahk-tray.py knows %d ops, and misses %d" % (len(known), len(missing)))
        for op in missing:
            print("    the op of the tray that the helper does not know: %s" % op)
        failures += len(missing)
    # The ops that the helper of a Mac refuses are the parts of the GUI
    # that the machine of that host cannot do, and the notes of the
    # capability of the grid name them.
    mac = HELPERS / "ahk-gui-mac.py"
    if mac.is_file():
        refused = the_ops_a_helper_refuses(mac)
        print("  ahk-gui-mac.py refuses %d ops:" % len(refused))
        for op in sorted(refused):
            print("    %s: %s" % (op, refused[op]))
    if failures:
        print("the check failed: %d" % failures)
        return 1
    print("every helper knows every op that the tree sends")
    return 0


if __name__ == "__main__":
    sys.exit(main())
