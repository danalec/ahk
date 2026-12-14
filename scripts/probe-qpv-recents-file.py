"""The file of the recents that the chain of QPV writes, byte for byte.

    python scripts/probe-qpv-recents-file.py

The chain of the recents of QPV writes the file of the recents with the
`IniWrite` of the runtime.  The probe runs the chain under the AHK-H, under
the v1.1.37.02 and under the tree, and prints the bytes of the file that
each one of them leaves.
"""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WORK = REPO / "target" / "tmp" / "qpvprobe2"
TREE = REPO / "target" / "release" / "ahk.exe"
AHKH = REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe"
V1 = Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"

SEED = (
    "[RecentImgOpened]\r\n"
    "E1=C:\\Users\\danalec\\Documents\\src\\ahk\\target\\tmp\\qpvprobe2\\the-old-image.png\r\n"
    "[RecentFolderOpened]\r\n"
    "E1=C:\\Users\\danalec\\Documents\\src\\ahk\\target\\tmp\\qpvprobe2\r\n"
)


def the_shape(text: str) -> str:
    out = []
    for character in text:
        if character == "\r":
            out.append("<CR>")
        elif character == "\n":
            out.append("<LF>\\n")
        else:
            out.append(character)
    return "".join(out)


def run(command: list[str]) -> str:
    ini = WORK / "chain-recents.ini"
    ini.write_bytes(SEED.encode("utf-8"))
    process = subprocess.Popen(
        command + [str(WORK / "probe-chain.ahk")], cwd=str(WORK),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        process.communicate(timeout=60)
    except subprocess.TimeoutExpired:
        process.kill()
        process.communicate()
    if not ini.exists():
        return "(the runtime wrote nothing)"
    return the_shape(ini.read_bytes().decode("utf-8", errors="replace"))


def main() -> int:
    answers = {}
    for name, command in (
        ("the AHK-H", [str(AHKH), "/ErrorStdOut"]),
        ("the official v1", [str(V1), "/ErrorStdOut"]),
        ("the tree", [str(TREE), "--dialect=v1"]),
    ):
        answers[name] = run(command)
        print("=== %s ===" % name)
        print(answers[name])
        print()
    print("=== the verdict: %s ===" % (
        "the same"
        if answers["the AHK-H"] == answers["the official v1"] == answers["the tree"]
        else "DIFFERENT"
    ))
    return 0


if __name__ == "__main__":
    sys.exit(main())
