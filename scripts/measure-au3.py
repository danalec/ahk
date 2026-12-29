#!/usr/bin/env python3
"""Measure the AutoIt v3.3.18.0 surface from the local official installation.

Reads `Au3Check.dat` and `SciTE/au3.keywords.properties` from the installed
AutoIt3 directory (never embedding AutoIt binaries or source) and generates:

  - crates/ahk/reference/au3-3.3.18.0.surface.tsv
  - crates/ahk/reference/au3-3.3.18.0.pending.tsv  (optional --init-pending)
  - crates/ahk/reference/audit/au3.tsv             (optional --init-audit)

Usage:
    python3 scripts/measure-au3.py [--autoit-dir PATH] [--init-pending] [--init-audit]
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
REF_DIR = REPO_ROOT / "crates" / "ahk" / "reference"
AUDIT_DIR = REF_DIR / "audit"

DEFAULT_AUTOIT_DIRS = [
    Path("/mnt/c/Program Files (x86)/AutoIt3"),
    Path("C:/Program Files (x86)/AutoIt3"),
    Path("/mnt/c/Program Files/AutoIt3"),
    Path("C:/Program Files/AutoIt3"),
]

# Canonical spelling for AutoIt 3.3.18.0 directives (9 preprocessor + 6 special).
AU3_DIRECTIVES = [
    "#ce",
    "#comments-end",
    "#comments-start",
    "#cs",
    "#EndRegion",
    "#forcedef",
    "#forceref",
    "#ignorefunc",
    "#include",
    "#include-once",
    "#NoTrayIcon",
    "#OnAutoItStartRegister",
    "#pragma",
    "#Region",
    "#RequireAdmin",
]


def find_autoit_dir(explicit: str | None) -> Path:
    if explicit:
        p = Path(explicit)
        if (p / "Au3Check.dat").is_file():
            return p
        raise SystemExit(f"ERROR: Au3Check.dat not found in {p}")
    for candidate in DEFAULT_AUTOIT_DIRS:
        if (candidate / "Au3Check.dat").is_file():
            return candidate
    raise SystemExit("ERROR: Could not locate AutoIt3 installation (pass --autoit-dir).")


def parse_au3check_dat(dat_path: Path) -> tuple[list[str], list[str], list[tuple[str, int, int]], list[str]]:
    text = dat_path.read_text(encoding="utf-8", errors="replace")

    variables: list[str] = []
    macros: list[str] = []
    functions: dict[str, tuple[int, int]] = {}
    options: set[str] = set()

    for raw_line in text.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        if line.startswith("$"):
            for tok in line.split():
                if tok.startswith("$") and tok not in variables:
                    variables.append(tok)
        elif line.startswith("@"):
            for tok in line.split():
                if tok.startswith("@") and tok not in macros:
                    macros.append(tok)
        elif line.startswith("!"):
            m = re.match(r"^!([A-Za-z0-9_]+)\s+(\d+)\s+(\d+)", line)
            if m:
                name, lo, hi = m.group(1), int(m.group(2)), int(m.group(3))
                functions[name] = (lo, hi)
        elif line.startswith("%AutoItSetOption 1 "):
            opt = line.split(None, 2)[2].strip()
            if opt:
                options.add(opt)

    variables.sort(key=str.lower)
    macros.sort(key=str.lower)
    func_rows = sorted(((k, v[0], v[1]) for k, v in functions.items()), key=lambda x: x[0].lower())
    opt_rows = sorted(options, key=str.lower)
    return variables, macros, func_rows, opt_rows


def write_surface_tsv(
    out_path: Path,
    variables: list[str],
    macros: list[str],
    functions: list[tuple[str, int, int]],
    directives: list[str],
    options: list[str],
) -> list[tuple[str, str, str, str, str]]:
    lines = [
        "# The AutoIt v3.3.18.0 surface, measured from official Au3Check.dat and SciTE properties.",
        "#",
        "# Regenerate with: python3 scripts/measure-au3.py",
        "#",
        "# kind      function, macro, variable, directive, or option",
        "# class     empty for all AutoIt top-level entries",
        "# name      canonical AutoIt 3.3.18.0 spelling",
        "# handler   reserved (empty for AutoIt)",
        "# min       minimum parameter count (functions only)",
        "# max       maximum parameter count (functions only)",
        "# variant   reserved",
        "# flag      reserved",
        "kind\tclass\tname\thandler\tmin\tmax\tvariant\tflag",
    ]

    rows: list[tuple[str, str, str, str, str]] = []
    for name in sorted(directives, key=str.lower):
        lines.append(f"directive\t\t{name}\t\t\t\t\t")
        rows.append(("directive", "", name, "", ""))
    for name, lo, hi in functions:
        lines.append(f"function\t\t{name}\t\t{lo}\t{hi}\t\t")
        rows.append(("function", "", name, str(lo), str(hi)))
    for name in macros:
        lines.append(f"macro\t\t{name}\t\t\t\t\t")
        rows.append(("macro", "", name, "", ""))
    for name in options:
        lines.append(f"option\t\t{name}\t\t\t\t\t")
        rows.append(("option", "", name, "", ""))
    for name in variables:
        lines.append(f"variable\t\t{name}\t\t\t\t\t")
        rows.append(("variable", "", name, "", ""))

    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return rows


def write_pending_tsv(out_path: Path, rows: list[tuple[str, str, str, str, str]]) -> None:
    lines = [
        "# AutoIt v3.3.18.0 surface entries not yet implemented in crates/ahk/src/au3/.",
        "#",
        "# kind\tclass\tname\treason",
    ]
    for kind, cls, name, _lo, _hi in rows:
        lines.append(f"{kind}\t{cls}\t{name}\tnot-yet")
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def write_audit_tsv(out_path: Path, rows: list[tuple[str, str, str, str, str]]) -> None:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    lines = [
        "symbol\tkind\tclass\tfamily\tmin\tmax\tstatus\toracle\ttest_ref\thandler_sha\tnotes",
    ]
    for kind, cls, name, lo, hi in rows:
        family = classify_family(kind, name)
        lines.append(
            f"{name}\t{kind}\t{cls}\t{family}\t{lo}\t{hi}\tunreviewed\tautoit:3.3.18.0\t\t\t"
        )
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def classify_family(kind: str, name: str) -> str:
    if kind == "directive":
        return "directive"
    if kind == "macro":
        return "macro"
    if kind == "option":
        return "option"
    if kind == "variable":
        return "variable"
    low = name.lower()
    for prefix, fam in [
        ("guictrl", "gui"),
        ("gui", "gui"),
        ("tray", "tray"),
        ("win", "windows"),
        ("control", "controls"),
        ("statusbar", "controls"),
        ("file", "files"),
        ("dir", "files"),
        ("drive", "files"),
        ("ini", "ini"),
        ("reg", "registry"),
        ("dll", "ffi"),
        ("obj", "com"),
        ("tcp", "network"),
        ("udp", "network"),
        ("inet", "network"),
        ("http", "network"),
        ("ftp", "network"),
        ("ping", "network"),
        ("mouse", "input"),
        ("send", "input"),
        ("hotkey", "input"),
        ("pixel", "screen"),
        ("clip", "clipboard"),
        ("process", "process"),
        ("run", "process"),
        ("shell", "process"),
        ("std", "process"),
        ("string", "strings"),
        ("bit", "bitwise"),
        ("binary", "binary"),
        ("map", "maps"),
        ("is", "types"),
        ("env", "environment"),
        ("sound", "sound"),
        ("beep", "sound"),
        ("progress", "dialogs"),
        ("splash", "dialogs"),
        ("msgbox", "dialogs"),
        ("inputbox", "dialogs"),
        ("tooltip", "dialogs"),
    ]:
        if low.startswith(prefix):
            return fam
    return "core"


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate AutoIt 3.3.18.0 surface TSV files.")
    parser.add_argument("--autoit-dir", default=None, help="Path to AutoIt3 installation directory.")
    parser.add_argument("--init-pending", action="store_true", help="Write au3-3.3.18.0.pending.tsv.")
    parser.add_argument("--init-audit", action="store_true", help="Write reference/audit/au3.tsv.")
    args = parser.parse_args()

    autoit_dir = find_autoit_dir(args.autoit_dir)
    variables, macros, functions, options = parse_au3check_dat(autoit_dir / "Au3Check.dat")
    surface_path = REF_DIR / "au3-3.3.18.0.surface.tsv"
    rows = write_surface_tsv(surface_path, variables, macros, functions, AU3_DIRECTIVES, options)
    print(
        f"Wrote {surface_path.relative_to(REPO_ROOT)}: {len(rows)} rows "
        f"({len(functions)} functions, {len(macros)} macros, {len(variables)} variables, "
        f"{len(AU3_DIRECTIVES)} directives, {len(options)} options)."
    )
    if args.init_pending:
        pending_path = REF_DIR / "au3-3.3.18.0.pending.tsv"
        write_pending_tsv(pending_path, rows)
        print(f"Wrote {pending_path.relative_to(REPO_ROOT)}: {len(rows)} pending rows.")
    if args.init_audit:
        audit_path = AUDIT_DIR / "au3.tsv"
        write_audit_tsv(audit_path, rows)
        print(f"Wrote {audit_path.relative_to(REPO_ROOT)}: {len(rows)} audit rows.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
