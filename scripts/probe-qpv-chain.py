"""Compare the chain of the recents of QPV on the tree and on the AHK-H.

    python scripts/probe-qpv-chain.py

The chain is the code of QPV that reads the files that were opened, that
writes them, and that erases them: `readRecentOpenedImagesEntries()`,
`RecordImagesOpenedManager()` and `EraseOpenedHistory()`, cut out of the
script of QPV, verbatim.

The two runtimes start from the same file of the recents, and their answers
are printed side by side.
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


def run(command: list[str], name: str) -> str:
    """The answer of a runtime: the last block that it wrote."""
    ini = WORK / "chain-recents.ini"
    ini.write_text(SEED, encoding="utf-8")
    # The answer of the probe is appended to: the file of the last run is
    # the one that counts.
    stale = WORK / "chain-answer.txt"
    if stale.exists():
        stale.unlink()
    process = subprocess.Popen(
        command, cwd=str(WORK), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        process.communicate(timeout=60)
    except subprocess.TimeoutExpired:
        process.kill()
        process.communicate()
    answer = WORK / "chain-answer.txt"
    if not answer.exists():
        return "(the runtime wrote nothing)"
    blocks = answer.read_text(encoding="utf-8", errors="replace").split("the file after the erase")
    block = blocks[-2] if len(blocks) > 1 else blocks[-1]
    # The file of the recents has the line endings of the runtime that
    # wrote it: the answer is the same when they are the same.
    return block.replace("\r\n", "\n").strip()


def main() -> int:
    script = str(WORK / "probe-chain.ahk")
    print("=== the AHK-H (the runtime that QPV asks for) ===")
    ahkh = run([str(AHKH), "/ErrorStdOut", script], "ahkh")
    print(ahkh)
    print()
    print("=== the official v1 ===")
    v1 = run([str(V1), "/ErrorStdOut", script], "v1")
    print(v1)
    print()
    print("=== the tree ===")
    tree = run([str(TREE), "--dialect=v1", script], "tree")
    print(tree)
    print()
    print("=== the verdict: %s ===" % ("the same" if ahkh == tree == v1 else "DIFFERENT"))
    return 0 if ahkh == tree == v1 else 1


if __name__ == "__main__":
    sys.exit(main())
