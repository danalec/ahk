"""Put a probe in the List_MakeUnique of the chain of QPV.

    python scripts/probe-qpv-lmu.py

The chain of the recents of QPV calls `List_MakeUnique()`, whose delimiter
arrives as a text.  The probe says what arrived, in the file that has the
code in it and in the file that includes it.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WORK = REPO / "target" / "tmp" / "qpvprobe2"
TREE = REPO / "target" / "release" / "ahk.exe"
AHKH = REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe"

ANCHOR = 'List_MakeUnique(ByRef oList, Delimiter:="`n", Case_Sensitive:=0, keepAsEmpty:=0) {\n'
PROBE = (
    'List_MakeUnique(ByRef oList, Delimiter:="`n", Case_Sensitive:=0, keepAsEmpty:=0) {\n'
    '   probeText := "the delimiter is [" Delimiter "] the length is " StrLen(Delimiter)'
    ' " the text is [" oList "]"\\n"\n'
    '   FileAppend, %probeText%, %A_ScriptDir%\\lmu-probe.txt\n'
)

SEED = (
    "[RecentImgOpened]\r\n"
    "E1=C:\\Users\\danalec\\Documents\\src\\ahk\\target\\tmp\\qpvprobe2\\the-old-image.png\r\n"
)


def patch() -> None:
    piece = WORK / "qpv-list-make-unique.ahk.inc"
    text = piece.read_text(encoding="utf-8")
    if "the delimiter is" in text:
        return
    if ANCHOR not in text:
        raise SystemExit("the piece does not hold the function")
    piece.write_text(text.replace(ANCHOR, PROBE, 1), encoding="utf-8")


def run(command: list[str]) -> str:
    (WORK / "chain-recents.ini").write_text(SEED, encoding="utf-8")
    answer = WORK / "lmu-probe.txt"
    if answer.exists():
        answer.unlink()
    process = subprocess.Popen(
        command, cwd=str(WORK), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        process.communicate(timeout=60)
    except subprocess.TimeoutExpired:
        process.kill()
        process.communicate()
    return answer.read_text(encoding="utf-8", errors="replace") if answer.exists() else "(nothing)"


def main() -> int:
    patch()
    script = str(WORK / "probe-chain.ahk")
    print("=== the AHK-H ===")
    print(run([str(AHKH), "/ErrorStdOut", script]))
    print("=== the tree ===")
    print(run([str(TREE), "--dialect=v1", script]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
