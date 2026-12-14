"""Cut the code of QPV out of the script, to probe it.

    python scripts/extract-qpv-code.py --out target/tmp/qpvprobe2

The script of QPV (`quick-picto-viewer.ahk`) is the one that the owner runs
with the tree.  When the tree shows a bug, the code that the bug is in is
copied out of the script, verbatim, into a small probe that runs on both the
tree and the binary of the official v1: a code that is transcribed by hand
proves nothing.

The probe keeps the name of the function and the lines of the script as they
are; only the lines that the probe needs around them are written.
"""

from __future__ import annotations

import argparse
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
QPV = REPO / "target" / "tmp" / "qpvprobe" / "qpv" / "quick-picto-viewer.ahk"
QPV_REPO = Path(r"C:\Users\danalec\Documents\src\Quick-Picto-Viewer")


def the_lines(path: Path) -> list[str]:
    return path.read_text(encoding="utf-8", errors="replace").splitlines()


def cut(lines: list[str], first: int, last: int) -> str:
    """The lines of the script, from the first to the last, both included."""
    return "\n".join(lines[first - 1 : last])


def find(lines: list[str], needle: str, after: int = 0) -> int:
    """The number of the first line that holds the needle, after the line."""
    for number in range(after, len(lines)):
        if needle in lines[number]:
            return number + 1
    raise SystemExit("the script does not hold %r" % needle)


def the_end_of_the_function(lines: list[str], start: int) -> int:
    """The number of the line that closes the function that starts there.

    The functions of the script of QPV close with a brace that sits in the
    first column, so the end of the function is the first line that is
    exactly one brace.
    """
    for number in range(start, len(lines)):
        if lines[number] == "}":
            return number + 1
    raise SystemExit("the function that starts at the line %d never closes" % start)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="target/tmp/qpvprobe2")
    parser.add_argument("--qpv", default=str(QPV))
    args = parser.parse_args()

    source = Path(args.qpv)
    if not source.exists():
        raise SystemExit("the script of QPV is not here: %s" % source)
    lines = the_lines(source)
    out = REPO / args.out
    out.mkdir(parents=True, exist_ok=True)

    # The function that erases the history of the files that were opened.
    erase_at = find(lines, "EraseOpenedHistory() {")
    erase_end = the_end_of_the_function(lines, erase_at)
    erase = cut(lines, erase_at, erase_end)

    # The function that builds the menu of the recent files.
    menu_at = find(lines, "createMenuOpenRecents(modus:=0) {")
    menu_end = the_end_of_the_function(lines, menu_at)
    menu = cut(lines, menu_at, menu_end)

    # The chain that records the files that were opened: the reader, the
    # one that writes, and the two helpers that they use.
    pieces = {
        "qpv-trimmer.ahk.inc": "Trimmer(string, whatTrim:=\"\") {",
        "qpv-file-rexists.ahk.inc": "FileRexists(filePath, loose:=1) {",
        "qpv-list-make-unique.ahk.inc": "List_MakeUnique(ByRef oList, Delimiter:=\"`n\", Case_Sensitive:=0, keepAsEmpty:=0) {",
        "qpv-read-recent-images.ahk.inc": "readRecentOpenedImagesEntries(forceNewList:=0, doFiltering:=1) {",
        "qpv-record-images-opened.ahk.inc": "RecordImagesOpenedManager(entry2add) {",
    }
    for name, needle in pieces.items():
        at = find(lines, needle)
        end = the_end_of_the_function(lines, at)
        (out / name).write_text(cut(lines, at, end) + "\n", encoding="utf-8")

    (out / "qpv-erase-opened-history.ahk.inc").write_text(erase + "\n", encoding="utf-8")
    (out / "qpv-create-menu-open-recents.ahk.inc").write_text(menu + "\n", encoding="utf-8")
    print("the erase function: %s" % (out / "qpv-erase-opened-history.ahk.inc"))
    print("the menu function:  %s" % (out / "qpv-create-menu-open-recents.ahk.inc"))
    for name in pieces:
        print("the piece:         %s" % (out / name))

    # The library of QPV has the GetFileAttributesEx, which is not a
    # function of any runtime: it is the call of the API of the machine.
    lib = REPO / "target" / "tmp" / "qpvprobe" / "qpv" / "lib" / "shell-stuff.ahk"
    if not lib.exists():
        lib = QPV_REPO / "lib" / "shell-stuff.ahk"
    if lib.exists():
        lib_lines = the_lines(lib)
        for name, needle in {
            "qpv-get-file-attributes-ex.ahk.inc": "GetFileAttributesEx(inFile, getAttributes:=0, getAccessTime:=0) {",
            "qpv-file-time-to-system-time.ahk.inc": "FileTimeToSystemTime(ptr) {",
            "qpv-path-to-extended-path.ahk.inc": "PathToExtendedPath(",
        }.items():
            at = find(lib_lines, needle)
            end = the_end_of_the_function(lib_lines, at)
            (out / name).write_text(cut(lib_lines, at, end) + "\n", encoding="utf-8")
            print("the piece of the library: %s" % (out / name))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
