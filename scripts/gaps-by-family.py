#!/usr/bin/env python3
"""The gaps of the backends, by the family they belong to.

    python scripts/gaps-by-family.py [lab|x11|windows]...

The instrument of the gaps is `scripts/dump-desktop-gaps.py`: it counts,
method by method, the methods whose body in the trait of the desktop
*refuses* and that a backend does not implement. The number alone is
hard to read, because a gap of the trait `Windows` is a window of Windows
and a gap of the trait `Com` is the object model of the session.

This script groups the same numbers by the family of the work, and it
says how much of it the two backends of Linux share: the X11 backend
runs on the same machine and asks the box for the capabilities that are
not about X11, so the work that is really left is the union of the two,
and not their sum.

The answer is one line per family and one line per backend, and the
names of the methods of the last line of a family are the ones that are
left.
"""

import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

# The families, in the order of the size of the work.
THE_FAMILIES = [
    ("the styles, the transparency and the handles of Windows", ("style", "trans", "hwnds", "classnn")),
    ("the placement and the state of a window of another program", (
        "always_on_top",
        "set_window_enabled",
        "move_window",
        "set_window_alpha",
        "set_window_title",
        "set_window_region",
        "the_window_at",
    )),
    ("the messages of the machine", ("watch_a_message", "post_a_message", "send_a_message")),
    ("the GUI of the v1", ("v1_gui_", "v1_lv_", "v1_tv_", "v1_sb_", "v1_il_")),
    ("the menus", ("menu_", "the_menu")),
    ("the object model of the session", ("com_",)),
    ("the window of the script", ("script_window",)),
    ("the pointer and the screen", ("cursor_shape", "clip_cursor", "monitor_work_area")),
]


def the_gaps(backend: str) -> list[str]:
    """The names of the methods that the backend does not carry."""
    result = subprocess.run(
        [sys.executable, str(ROOT / "scripts" / "dump-desktop-gaps.py"), backend],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        cwd=ROOT,
    )
    names: list[str] = []
    for line in re.findall(r"missing:\s*(.+)", result.stdout):
        names += [name.strip() for name in line.split(",") if name.strip()]
    return names


def the_family(name: str) -> str:
    for family, keys in THE_FAMILIES:
        if any(key in name for key in keys):
            return family
    return "the other capabilities"


def main() -> int:
    backends = sys.argv[1:] or ["lab", "x11"]
    gaps = {backend: the_gaps(backend) for backend in backends}
    for backend in backends:
        names = gaps[backend]
        print("=== %s: %d gaps" % (backend, len(names)))
        families: dict[str, list[str]] = {}
        for name in names:
            families.setdefault(the_family(name), []).append(name)
        for family in sorted(families, key=lambda f: -len(families[f])):
            print("  %3d  %s" % (len(families[family]), family))
            print("       %s" % ", ".join(sorted(families[family])))
    if "lab" in gaps and "x11" in gaps:
        box = set(gaps["lab"])
        server = set(gaps["x11"])
        shared = box & server
        print("=== the work that is really left")
        print("  %d of the box, %d of the X11 backend" % (len(box), len(server)))
        if not server:
            print("  the X11 backend has no gap left: the work that is left is the %d of the box"
                  % len(box))
        else:
            print("  %d of the gaps of the X11 backend are gaps of the box too, so the"
                  " work is the %d of the union and not the %d of the sum"
                  % (len(shared), len(box | server), len(box) + len(server)))
        print("  only of the box (%d): %s" % (len(box - server), ", ".join(sorted(box - server))))
        print("  only of the X11 backend (%d): %s"
              % (len(server - box), ", ".join(sorted(server - box))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
