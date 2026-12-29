#!/usr/bin/env python3
"""Ask the official v2.0.33 whether the recipes load.

    python scripts/check-the-recipes-against-the-official.py <the official> <the recipes>

The headless build of the official answers the errors as text: a script
that does not load says so on the error output, and a script that loads
says nothing there and writes its own answer on the standard output.

The answer of this instrument is therefore the load of each recipe, read
out of the official itself: the tree is not the judge of itself.
"""

import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

# The mark of an error of the official: the name of the script, the line
# and the message. It is the same that `scripts/differential.py` reads.
THE_ERROR = re.compile(r"(?m)^<script> \(\d+\) : ==> ")


def the_load(official: pathlib.Path, script: pathlib.Path) -> str:
    try:
        result = subprocess.run(
            [str(official), "/ErrorStdOut", str(script)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=8,
        )
    except subprocess.TimeoutExpired:
        return "loads (the script waits)"
    err = (result.stderr or "").strip()
    if THE_ERROR.search(err):
        return "DOES NOT LOAD: %s" % err[:160]
    return "loads (the script answers %r)" % ((result.stdout or "").strip()[:60])


def main() -> int:
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    official = pathlib.Path(sys.argv[1])
    folder = pathlib.Path(sys.argv[2])
    # The recipes are copied to a folder of their own: a recipe that writes
    # a file of its own -- the INI of the favourite folders -- must not
    # write it in the tree.
    with tempfile.TemporaryDirectory() as room:
        copy = pathlib.Path(room) / "recipes"
        copy.mkdir()
        for script in sorted(folder.glob("*.ahk")):
            (copy / script.name).write_bytes(script.read_bytes())
        for script in sorted(copy.glob("*.ahk")):
            print("%-26s %s" % (script.name, the_load(official, script)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
