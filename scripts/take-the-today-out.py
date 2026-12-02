"""Take the "today" out of the prose of the tree.

    python scripts/take-the-today-out.py [--check]

The state of the tree is the state of the tree: it does not become stale
because the day changes. The documents that name it say "the tree", and
the header of each one carries the commit and the release that the
measurement was made against.

The quotations keep their words: the plan of the v1 says "the tree today
interpolates `%nome%`", and that is the text of the plan.
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"

# The line of the document, and the line that replaces it.
THE_LINES = [
    (
        "ahk-gaps-report.md",
        "differences of today, which are the table of §2.2.",
        "differences of the tree, which are the table of §2.2.",
    ),
    (
        "ahk-h-dialect.md",
        "**no name of either fork is carried today**",
        "**no name of either fork is carried**",
    ),
    ("ahk-h-dialect.md", "| The tree today |", "| The tree |"),
    (
        "ahk-h-dialect.md",
        "the main thread's report as today",
        "the main thread's report",
    ),
    (
        "ahk-v1-dialect.md",
        "> **v2.0.33** today; this document is about putting the **v1** beside it,",
        "> **v2.0.33**; this document is about putting the **v1** beside it,",
    ),
    (
        "ahk-v1-dialect.md",
        "The `surface::entries()` of today reads",
        "The `surface::entries()` of the tree reads",
    ),
    (
        "ahk-v1-dialect.md",
        "The row of today is `Builtin",
        "The row of the tree is `Builtin",
    ),
    (
        "ahk-v1-dialect.md",
        "for the v2 it is what it is today; for the v1",
        "for the v2 it is what it is; for the v1",
    ),
    (
        "ahk-v1-dialect.md",
        "the `V2` (which wraps the tables of today",
        "the `V2` (which wraps the tables of the tree",
    ),
    (
        "ahk-v1-dialect.md",
        "The shape is the one of today: the name, the kind, and the state",
        "The shape is the one of the tree: the name, the kind, and the state",
    ),
    (
        "ahk-v1-dialect.md",
        "the command of today prints the text.",
        "the command of the tree prints the text.",
    ),
    (
        "ahk-v2.1-dialect.md",
        "each and the refusal the runner gives today.",
        "each and the refusal the runner gives.",
    ),
    (
        "ahk-v2.1-dialect.md",
        "the tree today (below); the rest are not measured.",
        "the tree (below); the rest are not measured.",
    ),
    (
        "ahk-x11-comparison.md",
        "**Measured on the tree of today** (`ahk --surface`):",
        "**Measured on the tree** (`ahk --surface`):",
    ),
    (
        "ahk-x11-comparison.md",
        "one of them is closed today, and the",
        "one of them is closed, and the",
    ),
    (
        "ahk-x11-comparison.md",
        "the measurement of today is **843/0**",
        "the measurement is **843/0**",
    ),
    (
        "ahk-x11-comparison.md",
        "843/0 today; the number becomes visible in every commit",
        "843/0; the number becomes visible in every commit",
    ),
    (
        "ahk-x11-comparison.md",
        "really implemented** — today 843 of 843 entries.",
        "really implemented** — 843 of 843 entries.",
    ),
    (
        "performance.md",
        "measurements are made, what they say today, and what the next steps are.",
        "measurements are made, what they say, and what the next steps are.",
    ),
    ("performance.md", "## The cost of a path, today", "## The cost of a path"),
    (
        "platforms.md",
        "The targets that build today, measured:",
        "The targets that build, measured:",
    ),
    (
        "platforms.md",
        "so the tree emends the `std` of today instead of pinning an old one.",
        "so the tree emends the `std` it has instead of pinning an old one.",
    ),
    (
        "surface/README.md",
        "answers for each of them today.",
        "answers for each of them.",
    ),
    (
        "wayland-toplevel-enumeration.md",
        "   today: the crate does not speak Wayland, and the compositor is another",
        "   the tree: the crate does not speak Wayland, and the compositor is another",
    ),
    (
        "wayland-toplevel-enumeration.md",
        "3. The `Clipboard`, which today refuses by omission of the trait, and which",
        "3. The `Clipboard`, which refuses by omission of the trait, and which",
    ),
    (
        "wayland-toplevel-enumeration.md",
        "gives the image of a specific window, which the `grim` of today does not",
        "gives the image of a specific window, which the `grim` of the tree does not",
    ),
    (
        "wayland-toplevel-enumeration.md",
        "**while** there was no path. The measurement of today is the path, and the",
        "**while** there was no path. The measurement is the path, and the",
    ),
    (
        "windows-backend.md",
        "today: per-monitor DPI awareness v2, the shell of the modern pickers,",
        "of the machine: per-monitor DPI awareness v2, the shell of the modern pickers,",
    ),
    ("windows-backend.md", "| The tree today |", "| The tree |"),
    (
        "windows-backend.md",
        "The trait is portable `std` and works on Windows today.",
        "The trait is portable `std` and works on Windows.",
    ),
    (
        "windows-backend.md",
        "are the modern shell picker of today -- `IFileDialog`,",
        "are the modern shell picker of the machine -- `IFileDialog`,",
    ),
    (
        "windows-backend.md",
        "today -- `MMDeviceEnumerator`, `IAudioEndpointVolume`, `IPropertyStore`",
        "of the machine -- `MMDeviceEnumerator`, `IAudioEndpointVolume`, `IPropertyStore`",
    ),
    (
        "windows-backend.md",
        "the tree formats it today (`ahk-box/src/locks.rs:56-63`);",
        "the tree formats it (`ahk-box/src/locks.rs:56-63`);",
    ),
    (
        "windows-backend.md",
        "The tree has no DPI awareness today, and without it every coordinate is",
        "The tree has no DPI awareness, and without it every coordinate is",
    ),
    (
        "windows-backend.md",
        "The tree has no `build.rs` today, and the cheapest way to carry a",
        "The tree has no `build.rs`, and the cheapest way to carry a",
    ),
    (
        "windows-backend.md",
        "the module is at about 8.900 lines today.",
        "the module is at about 8.900 lines.",
    ),
    (
        "windows-backend.md",
        "which is the **modern shell picker** of today (`script2.cpp:1698-1769`)",
        "which is the **modern shell picker** of the machine (`script2.cpp:1698-1769`)",
    ),
    (
        "windows-backend.md",
        "The release needs a smoke test on Windows too: today only the Linux",
        "The release needs a smoke test on Windows too: only the Linux",
    ),
]


def main() -> int:
    check = "--check" in sys.argv
    missing = []
    already = 0
    changed = 0
    for name, old, new in THE_LINES:
        path = DOCS / name
        data = path.read_bytes()
        # The bytes keep the line endings of the file.
        if old.encode("utf-8") not in data:
            if new.encode("utf-8") in data:
                # The line is already the one that the tree wants.
                already += 1
                continue
            missing.append((name, old))
            continue
        count = data.count(old.encode("utf-8"))
        data = data.replace(old.encode("utf-8"), new.encode("utf-8"))
        changed += count
        if not check:
            path.write_bytes(data)
    for name, old in missing:
        print("the line is not in %s: %s" % (name, old))
    print("the lines that changed: %d" % changed)
    print("the lines that were already done: %d" % already)
    if missing:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
