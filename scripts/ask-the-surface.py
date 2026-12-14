#!/usr/bin/env python3
"""Ask the tree's surface about a list of names.

    python scripts/ask-the-surface.py Gui Hotkey WinGetPos ...

The answer is one line per name: the name, the kind and the state.
"""

import json
import subprocess
import sys
import pathlib

RUNNER = pathlib.Path(__file__).resolve().parent.parent / "target" / "release" / "ahk.exe"


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    raw = subprocess.run(
        [str(RUNNER), "--surface", "--json"], capture_output=True, text=True, check=True
    ).stdout
    surface = json.loads(raw)
    entries = {entry["name"].lower(): entry for entry in surface["entries"]}
    for name in sys.argv[1:]:
        entry = entries.get(name.lower())
        if entry is None:
            print("%-24s ABSENT" % name)
        else:
            print("%-24s %-10s %s" % (name, entry["kind"], entry.get("state", "")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
