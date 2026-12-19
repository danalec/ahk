"""Put the probes in the copy of QPV that the run directory holds.

    python scripts/patch-qpv-probe.py

The copy of the script of QPV in the run directory gets three lines that
say what the script sees: the state of the canvas, the arguments of the
script, and what the recorder of the recent files sees.

The text of a probe is built in a variable first: the parameters of a
command of the v1 are cut at the commas, and a text that has a comma in it
is two parameters.

The copy in the directory of the run is the one that is changed; the script
of the owner is not touched.
"""

from __future__ import annotations

import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
RUN = REPO / "target" / "tmp" / "qpv-run" / "quick-picto-viewer.ahk"

PROBES = [
    (
        "RecordImagesOpenedManager(entry2add) {\n",
        "RecordImagesOpenedManager(entry2add) {\n"
        '   probeText := "RECORD: the entry is [" entry2add "] the allow is " allowRecordHistory " the private is " userPrivateMode " the exists is " FileRexists(entry2add) " the match is " RegExMatch(entry2add, RegExFilesPattern) "`n"\n'
        '   FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n'
        '   probeText := "GUARD: the len is " (StrLen(entry2add)<5) " the allow is " (!allowRecordHistory) " the private is " (userPrivateMode=1) " the exists is " (!FileRexists(entry2add)) " the match is " (!RegExMatch(entry2add, RegExFilesPattern)) " the whole is " (StrLen(entry2add)<5 || !allowRecordHistory || userPrivateMode=1 || !FileRexists(entry2add) || !RegExMatch(entry2add, RegExFilesPattern)) "`n"\n'
        '   FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n',
    ),
    (
        "       IniRead, newEntry, % mainRecentsFile, RecentImgOpened, E%A_Index%, @\n"
        "       newEntry := Trimmer(newEntry)\n",
        "       IniRead, newEntry, % mainRecentsFile, RecentImgOpened, E%A_Index%, @\n"
        '       probeText := "READ: the index is " A_Index " the entry is [" newEntry "] the file is [" mainRecentsFile "]`n"\n'
        '       FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n'
        "       newEntry := Trimmer(newEntry)\n"
        '       probeText := "AFTER THE TRIM: the entry is [" newEntry "]`n"\n'
        '       FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n',
    ),
    (
        "       If !RegExMatch(newEntry, RegExFilesPattern)\n          Continue\n",
        "       If !RegExMatch(newEntry, RegExFilesPattern)\n          Continue\n"
        '       probeText := "AFTER THE MATCH: the entry is [" newEntry "]`n"\n'
        '       FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n',
    ),
    (
        "       If (StrLen(newEntry)>4 && doFiltering=1)\n          historyList .= newEntry \"`n\"\n",
        "       If (StrLen(newEntry)>4 && doFiltering=1)\n          historyList .= newEntry \"`n\"\n"
        '       probeText := "AFTER THE APPEND: the history is [" historyList "] the filtering is " doFiltering "`n"\n'
        '       FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n',
    ),
    (
        "   List_MakeUnique(historyList, \"`n\", 0, 1)\n",
        '   probeText := "READER: the end, the history is [" historyList "]`n"\n'
        '   FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n'
        "   List_MakeUnique(historyList, \"`n\", 0, 1)\n",
    ),
    (
        "  Loop, Parse, historyList, `n, `r\n  {\n",
        "  Loop, Parse, historyList, `n, `r\n  {\n"
        '      probeText := "FIELD: the index is " A_Index " the field is [" A_LoopField "] the max is " maxRecentOpenedFolders "`n"\n'
        '      FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n',
    ),
    (
        "  historyList := entry2add \"`n\" historyList\n",
        "  historyList := entry2add \"`n\" historyList\n"
        '  probeText := "LIST: the history is [" historyList "]`n"\n'
        '  FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n',
    ),
    (
        "      countItemz++\n",
        "      countItemz++\n"
        '      probeText := "WRITE: the index is " A_Index " the field is [" A_LoopField "] the count is " countItemz " the file is [" mainRecentsFile "] the max is " maxRecentOpenedFolders "`n"\n'
        '      FileAppend, %probeText%, %A_ScriptDir%\\record-probe.log\n',
    ),
]


def main() -> int:
    if not RUN.exists():
        raise SystemExit("the copy of QPV is not here: %s" % RUN)
    text = RUN.read_text(encoding="utf-8", errors="replace")
    if "TOP: the canvas is" in text:
        print("the probes are already in the copy")
        return 0
    for anchor, replacement in PROBES:
        if anchor not in text:
            raise SystemExit("the copy of QPV does not hold %r" % anchor)
        text = text.replace(anchor, replacement, 1)
    RUN.write_text(text, encoding="utf-8", errors="replace")
    print("the probes are in the copy: %s" % RUN)
    return 0


if __name__ == "__main__":
    sys.exit(main())
