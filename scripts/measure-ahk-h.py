#!/usr/bin/env python3
"""Write the contract of the AHK_H dialects, out of the two releases.

    python scripts/measure-ahk-h.py            # write crates/ahk/reference/ahk-h.surface.tsv
    python scripts/measure-ahk-h.py --check    # fail when the table is not the one of the releases

The contract is one row per name that a release adds to the base of its
fork:

* the v1-H (`ahkdll-v1-release`) is the v1.1.37.02 with the additions, so
  a name is of this fork when its page is in the CHM of the release and it
  is not in the table of the v1.1.37.02 of this tree;
* the v2-H (`ahkdll-v2-release`) is the AHK_H 2.0-beta with the
  additions, and a name is of this fork when its page is in the CHM of the
  release and it is not in the table of the v2.0.33 of this tree.

The pages come out of the CHM with `hh.exe -decompile` (Windows), and the
names of the export tables come out of the PE export directories of the
`x64w` binaries with the small reader below. A page named `_X` is the
directive `#X`, the way the CHM of AutoHotkey names its directives; a name
that begins with `A_` is a variable; the rest are functions of the script,
and the exports are callable as functions of the script too.

The tree is measured, not the opinion of a page: the contract says what
the two releases add, and the parity test of the crate says what this tree
does with each name. Python 3 standard library only.
"""

import argparse
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def the_release(name: str) -> Path:
    """The directory of a release, beside the tree or above a worktree."""
    for above in [ROOT, *ROOT.parents]:
        candidate = above / name
        if candidate.is_dir():
            return candidate
    sys.exit(f"the release is not there: {name} (looked above {ROOT})")


RELEASES = {
    "h1": the_release("ahkdll-v1-release"),
    "h2": the_release("ahkdll-v2-release"),
}
CHMS = {"h1": "AutoHotkey_H.chm", "h2": "AutoHotkey_H v2.chm"}
PAGES = {"h1": "docs/lib", "h2": "docs/commands"}
# The pages that carry the variables of the fork, and the shape of each:
# the v1 lists them in the table of the section `id="ahkh"` of the manual
# (the item of the list that begins `AutoHotkey_H:` links to it with its
# `(...more...)`), and the v2 in the table under `id="vars"`.
VARIABLES = {"h1": "docs/Variables.htm", "h2": "docs/AutoHotkey.htm"}
BINARIES = ("x64w/AutoHotkey.dll", "x64w/AutoHotkey.exe")
BASE = {
    "h1": ROOT / "crates/ahk/reference/ahk-v1.1.37.02.surface.tsv",
    "h2": ROOT / "crates/ahk/reference/ahk-v2.0.33.surface.tsv",
}
OUT = ROOT / "crates/ahk/reference/ahk-h.surface.tsv"

HEADER = """\
# The contract of the AHK_H dialects, read out of the two releases.
#
# kind      function, variable or directive
# class     the class a member belongs to, empty here
# name      the name of the row
# dialect   h1, h2 or both
#
# One row per name that a release adds to the base of its fork: the pages
# of the CHM of the release that the table of the base does not carry, and
# the names of the export tables of the x64w binaries.
#
# Written by scripts/measure-ahk-h.py; the releases it reads are the two
# directories beside the tree (`ahkdll-v1-release`, `ahkdll-v2-release`),
# and the CHM and the two x64w binaries of each one are what it reads. Do
# not edit the rows by hand: a phase of the plan moves the state of a name
# in the parity test, not the row here.
kind\tclass\tname\tdialect
"""

IDENTIFIER = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")

# The pages of the CHM that are not a name of the script: the language
# constructs, the section pages of the manual and the exports of the
# module that a script does not call. The list is of the manual, and it
# does not grow with a release.
NOT_A_NAME = {
    "block",
    "break",
    "catch",
    "continue",
    "else",
    "enumerator",
    "file",
    "finally",
    "for",
    "getkey",
    "gosub",
    "goto",
    "guicontrols",
    "ifbetween",
    "ifexpression",
    "ifin",
    "ifis",
    "index",
    "listview",
    "loop",
    "loopfile",
    "loopparse",
    "loopreadfile",
    "loopreg",
    "math",
    "objectextended",
    "return",
    "setexpression",
    "switch",
    "throw",
    "treeview",
    "try",
    "until",
    "while",
}
NOT_A_NAME_PREFIXES = ("com_", "dll", "g_", "minhook")

# The names whose page of the fork says that they are a class: the row of
# the contract is a class and not a function. `JSON` is the one of the
# v2-H ("JSON is a built-in Class that can stringify Objects and parse
# JSON string").
THE_CLASSES = {"json"}

# The names that a page of a release documents inside another page: the
# generator reads one name per page, and these have none of their own. The
# page `ObjectExtended.htm` of the v2-H names `UMap`, `UArray` and `UObject`
# beside the members of the objects. A phase that carries one of them adds
# it here, and the table is written again.
THE_NAMES_OF_A_PAGE = {
    "h2": ["UMap", "UArray", "UObject"],
}


def decompile(chm: Path, into: Path, pages: str) -> Path:
    """The pages of a CHM, out of `hh.exe`.

    `hh.exe` shows a window and may answer before the pages are written, so
    the caller waits for the pages of the commands to be there.
    """
    if sys.platform != "win32":
        sys.exit(
            "the CHM is decompiled with hh.exe, which is of Windows: "
            "run this script on the host of Windows."
        )
    if not chm.is_file():
        sys.exit(f"the CHM is not there: {chm}")
    into.mkdir(parents=True, exist_ok=True)
    # `hh.exe` reads its command line itself, and the name of the CHM of
    # the v2-H has a space in it: the copy has a name that is one word.
    local = into / "book.chm"
    shutil.copyfile(chm, local)
    subprocess.run(["hh.exe", "-decompile", str(into), str(local)], check=False)
    wanted = into / pages
    for _ in range(300):
        if wanted.is_dir() and any(wanted.glob("*.htm")):
            return into
        time.sleep(0.2)
    sys.exit(f"the pages of the CHM are not written: {wanted}")


def the_names_of_the_pages(directory: Path) -> list[str]:
    """The names of the command pages of a CHM."""
    names = []
    if not directory.is_dir():
        return names
    for page in directory.glob("*.htm"):
        name = page.stem
        if name.startswith("_"):
            name = "#" + name[1:]
        if name.startswith("#"):
            if IDENTIFIER.match(name[1:]):
                names.append(name)
            continue
        if IDENTIFIER.match(name):
            names.append(name)
    return names


def the_names_of_the_table(table: Path) -> set[str]:
    """The names of a surface table of the tree, in the lower case."""
    names = set()
    for line in table.read_text(encoding="utf-8").splitlines():
        line = line.rstrip()
        if not line or line.startswith("#") or line.startswith("kind\t"):
            continue
        fields = line.split("\t")
        if len(fields) >= 3:
            names.add(fields[2].lower())
    return names


def the_names_of_the_exports(binary: Path) -> list[str]:
    """The names of the export directory of a PE."""
    data = binary.read_bytes()
    lfanew = struct.unpack_from("<I", data, 0x3C)[0]
    if data[lfanew : lfanew + 4] != b"PE\0\0":
        return []
    coff = lfanew + 4
    sections_count = struct.unpack_from("<H", data, coff + 2)[0]
    optional_size = struct.unpack_from("<H", data, coff + 16)[0]
    optional = coff + 20
    magic = struct.unpack_from("<H", data, optional)[0]
    directories = optional + (112 if magic == 0x20B else 96)
    export_rva = struct.unpack_from("<I", data, directories)[0]
    if not export_rva:
        return []
    sections = []
    at = optional + optional_size
    for index in range(sections_count):
        base = at + index * 40
        virtual_size, address, raw_size, raw = struct.unpack_from("<IIII", data, base + 8)
        sections.append((address, max(virtual_size, raw_size), raw))

    def offset(rva: int) -> int | None:
        for address, size, raw in sections:
            if address <= rva < address + size:
                return raw + (rva - address)
        return None

    table = offset(export_rva)
    if table is None:
        return []
    count = struct.unpack_from("<I", data, table + 24)[0]
    names_rva = struct.unpack_from("<I", data, table + 32)[0]
    names = offset(names_rva)
    if names is None:
        return []
    out = []
    for index in range(count):
        rva = struct.unpack_from("<I", data, names + index * 4)[0]
        at_name = offset(rva)
        if at_name is None:
            continue
        end = data.index(b"\0", at_name)
        out.append(data[at_name:end].decode("ascii", "replace"))
    return out


def the_kind_of(name: str) -> str:
    """What a name of the contract is."""
    if name.startswith("#"):
        return "directive"
    if name.startswith("A_"):
        return "variable"
    if name.lower() in THE_CLASSES:
        return "class"
    return "function"


def the_canonical_spelling(names: list[str], pages: set[str]) -> str:
    """The spelling of an export that the contract writes.

    The v1 exports every name in four casings, and a script of the fork
    calls any of them: the contract keeps one. A spelling that the CHM of
    the release uses is the one; when none is, the spelling with the fewest
    capitals is, and the alphabetical order breaks the tie.
    """
    for name in names:
        if name in pages:
            return name
    return sorted(names, key=lambda name: (sum(1 for c in name if c.isupper()), name))[0]


def the_variables_of_the_page(page: Path, dialect: str) -> list[str]:
    """The variables of the fork, out of the page that lists them.

    The v1 manual lists them in the table of the section `id="ahkh"`, which
    the item `AutoHotkey_H:` of the list of the variables links to with its
    `(...more...)`: the first cell of every row is the name, and the rows
    that carry no name of their own (`A_LoopFileName, etc.`) are left out.
    The v2 manual lists them in the table under `id="vars"`, and the cells
    that hold a name alone are the names.
    """
    if not page.is_file():
        return []
    text = page.read_text(encoding="utf-8", errors="replace")
    if dialect == "h1":
        section = re.search(r'id="ahkh"(.*?)(?:<h[23]|$)', text, re.S)
        if not section:
            return []
        names = []
        for row in re.findall(r"<tr[^>]*>(.*?)</tr>", section.group(1), re.S):
            cell = re.search(r"<td>(.*?)</td>", row, re.S)
            if not cell:
                continue
            name = re.sub(r"<[^>]+>", "", cell.group(1)).strip()
            if IDENTIFIER.match(name):
                names.append(name)
        return names
    section = re.search(r'id="vars"(.*?)(?:<th id=|$)', text, re.S)
    if not section:
        return []
    return re.findall(r"<td>([A-Za-z_][A-Za-z0-9_]*)</td>", section.group(1))


def the_rows() -> list[tuple[str, str, str, str]]:
    """The rows of the contract, sorted by the kind and the name."""
    # The names of the additions of each fork, by the lower case of the
    # name, with the spelling the contract writes.
    additions: dict[str, dict[str, object]] = {}
    with tempfile.TemporaryDirectory(prefix="ahk-h-") as scratch:
        for dialect, release in RELEASES.items():
            pages = decompile(
                release / CHMS[dialect], Path(scratch) / dialect, PAGES[dialect]
            )
            page_names = set(the_names_of_the_pages(pages / PAGES[dialect]))
            variables = the_variables_of_the_page(
                pages / VARIABLES[dialect], dialect
            )
            kinds = {name.lower(): "variable" for name in variables}
            exports: dict[str, list[str]] = {}
            for binary in BINARIES:
                for name in the_names_of_the_exports(release / binary):
                    exports.setdefault(name.lower(), []).append(name)
            candidates: dict[str, list[str]] = {}
            for name in page_names:
                candidates.setdefault(name.lower(), []).insert(0, name)
            for name in variables:
                candidates.setdefault(name.lower(), []).append(name)
            for lower, names in exports.items():
                candidates.setdefault(lower, []).extend(names)
            for name in THE_NAMES_OF_A_PAGE.get(dialect, []):
                candidates.setdefault(name.lower(), []).insert(0, name)
            base = the_names_of_the_table(BASE[dialect])
            for lower, names in candidates.items():
                if lower in base:
                    continue
                if lower in NOT_A_NAME or lower.startswith(NOT_A_NAME_PREFIXES):
                    continue
                entry = additions.setdefault(
                    lower, {"spellings": [], "of": set(), "kind": None}
                )
                entry["spellings"].append(the_canonical_spelling(names, page_names))  # type: ignore[union-attr]
                entry["of"].add(dialect)  # type: ignore[union-attr]
                if entry["kind"] is None:
                    entry["kind"] = kinds.get(lower, the_kind_of(names[0]))
    rows = []
    for lower, entry in additions.items():
        spellings = sorted(
            entry["spellings"], key=lambda name: (sum(1 for c in name if c.isupper()), name)  # type: ignore[union-attr]
        )
        name = spellings[0]
        of = entry["of"]  # type: ignore[index]
        dialect = "both" if len(of) == 2 else next(iter(of))
        rows.append((entry["kind"] or the_kind_of(name), "", name, dialect))  # type: ignore[index]
    rows.sort(key=lambda row: (row[0], row[2].lower()))
    return rows


def the_text_of(rows: list[tuple[str, str, str, str]]) -> str:
    """The table as the file holds it."""
    lines = [HEADER]
    for kind, klass, name, dialect in rows:
        lines.append(f"{kind}\t{klass}\t{name}\t{dialect}\n")
    return "".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail when the table moved")
    parser.add_argument("--write", action="store_true", help="write the table")
    options = parser.parse_args()
    text = the_text_of(the_rows())
    if options.check:
        current = OUT.read_text(encoding="utf-8") if OUT.is_file() else ""
        if current != text:
            print(f"the table is not the one of the releases: {OUT}", file=sys.stderr)
            return 1
        print("the table is the one of the releases")
        return 0
    OUT.write_text(text, encoding="utf-8", newline="\n")
    rows = text.count("\n") - HEADER.count("\n")
    print(f"the rows of the contract: {rows}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
