"""The chain of the recents of QPV, with the code in the file of the probe.

    python scripts/probe-qpv-chain-inline.py

The chain of the recents of QPV is in files that the probe includes.  This
script writes the same probe with the code in the file itself, so that the
answer of the tree says whether the lines of the included files are the
lines that the parser reads.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WORK = REPO / "target" / "tmp" / "qpvprobe2"
TREE = REPO / "target" / "release" / "ahk.exe"
AHKH = REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe"

PIECES = [
    "qpv-path-to-extended-path.ahk.inc",
    "qpv-file-time-to-system-time.ahk.inc",
    "qpv-get-file-attributes-ex.ahk.inc",
    "qpv-trimmer.ahk.inc",
    "qpv-file-rexists.ahk.inc",
    "qpv-list-make-unique.ahk.inc",
    "qpv-read-recent-images.ahk.inc",
    "qpv-record-images-opened.ahk.inc",
    "qpv-erase-opened-history.ahk.inc",
]

HEAD = r"""#Requires AutoHotkey v1.1
Global mainRecentsFile := A_ScriptDir "\chain-recents.ini"
   , maxRecentOpenedFolders := 6
   , allowRecordHistory := 1, userPrivateMode := 0
   , RegExFilesPattern := "i)^(.\:\\).*(\.(png|jpg|jpeg|bmp|gif))$"

"""

BODY = """
out := ""
theImage := A_ScriptDir "\\the-image.png"
IniWrite, % A_ScriptDir "\\the-old-image.png", % mainRecentsFile, RecentImgOpened, E1
out := out "the list that the reader gives: [" readRecentOpenedImagesEntries() "]`n"
RecordImagesOpenedManager(theImage)
FileRead, content, % mainRecentsFile
out := out "the file after the record: [" content "]`n"
EraseOpenedHistory()
FileRead, content, % mainRecentsFile
out := out "the file after the erase: [" content "]`n"
FileAppend, %out%, %A_ScriptDir%\\chain-inline-answer.txt
ExitApp
"""

SEED = (
    "[RecentImgOpened]\r\n"
    "E1=C:\\Users\\danalec\\Documents\\src\\ahk\\target\\tmp\\qpvprobe2\\the-old-image.png\r\n"
    "[RecentFolderOpened]\r\n"
    "E1=C:\\Users\\danalec\\Documents\\src\\ahk\\target\\tmp\\qpvprobe2\r\n"
)


def the_probe() -> Path:
    body = HEAD
    for piece in PIECES:
        body += (WORK / piece).read_text(encoding="utf-8") + "\n"
    body += BODY
    path = WORK / "probe-chain-inline.ahk"
    path.write_text(body, encoding="utf-8")
    return path


def run(command: list[str]) -> str:
    (WORK / "chain-recents.ini").write_text(SEED, encoding="utf-8")
    # The answer of the probe is appended to: the file of the last run is
    # the one that counts.
    answer = WORK / "chain-inline-answer.txt"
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
    answer = WORK / "chain-inline-answer.txt"
    if not answer.exists():
        return "(nothing)"
    # The file of the recents has the line endings of the runtime that
    # wrote it, and the v1 writes an empty line between the sections of
    # it: the answer is the same when the empty lines are the only
    # difference.
    lines = [
        line
        for line in answer.read_text(encoding="utf-8", errors="replace")
        .replace("\r\n", "\n")
        .split("\n")
        if line.strip()
    ]
    return "\n".join(lines).strip()


def main() -> int:
    script = the_probe()
    print("=== the AHK-H ===")
    ahkh = run([str(AHKH), "/ErrorStdOut", str(script)])
    print(ahkh)
    print("=== the tree ===")
    tree = run([str(TREE), "--dialect=v1", str(script)])
    print(tree)
    print("=== the verdict: %s ===" % ("the same" if ahkh.strip() == tree.strip() else "DIFFERENT"))
    return 0 if ahkh.strip() == tree.strip() else 1


if __name__ == "__main__":
    sys.exit(main())
