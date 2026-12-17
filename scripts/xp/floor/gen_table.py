"""Write the table of the floor probe.

The table is the UNION of the imports of every binary of the tree that
goes to the machine of the lab, built for thirty-two bits:

    python scripts/xp/floor/gen_table.py \\
        target/i686-win7-windows-gnu/release/ahk.exe \\
        /tmp/helloxp/target/i686-win7-windows-gnu/release/hello.exe \\
        > scripts/xp/floor/src/table.rs

The probe carries that table and asks the XP machine, one symbol at a
time, which of them it has.

WHY the union and not one binary: the gate (`scripts/xp/gate.py`) is an
oracle of three answers -- measured missing, measured present, never
asked about -- and it fails on the third.  A table taken from `ahk.exe`
alone leaves the gate unable to vouch for the minimal `hello` that is
the reproducer of the lab, and `hello` imports more than `ahk.exe`
does: the `--gc-sections` of the tree cuts from `ahk.exe` the sections
it never references, and the sockets of `ws2_32` and the `userenv` are
among them.  The floor has to cover what is actually run.

The API sets are the DLLs of the table of the modern binary that XP
does not have as such: the symbol is asked of the DLL that holds it on
the old machines (the kernel32 of the waits, the user32 of the
windows), so that the answer of the machine is about the *symbol* and
not about the name of the DLL.

The table before it is an input too (`--also`): the symbols that the
lab has already taken to the machine stay in the table, even when the
binary that brought them is gone from the machine of the user (the
`hello` of the reproducer lives in a temporary folder).  The floor of a
machine does not shrink because a binary was deleted, and the probe
asks the machine about those symbols again, so the answer of the floor
is one measurement and not two.
"""

import argparse
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))

import gate  # noqa: E402

# Table line format: ("dll", "symbol"),
THE_LINE = re.compile(r'\("([^"]+)", "([^"]+)"\),')

# The API set and the DLL of the old machines that holds the symbol.
CANONICAL = {
    "api-ms-win-core-synch-l1-2-0.dll": "kernel32.dll",
    "api-ms-win-core-synch-l1-1-0.dll": "kernel32.dll",
    "api-ms-win-core-winrt-l1-1-0.dll": "combase.dll",
    "api-ms-win-shcore-scaling-l1-1-1.dll": "shcore.dll",
    "api-ms-win-shcore-scaling-l1-1-2.dll": "shcore.dll",
}


def the_table_of(path: str) -> set:
    """Pairs read from an existing table file."""
    pairs = set()
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            found = THE_LINE.search(line)
            if found:
                pairs.add((found.group(1).lower(), found.group(2)))
    return pairs


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", nargs="*", help="the binaries of the tree")
    parser.add_argument(
        "--also",
        action="append",
        default=[],
        help="a table that is already there: its symbols stay in the table",
    )
    parser.add_argument(
        "--out",
        default="",
        help="the file of the table; without it, the table goes to the standard output",
    )
    arguments = parser.parse_args()
    if not arguments.binaries and not arguments.also:
        print(__doc__)
        return 2
    # The union of the tables.  The count per binary goes to stderr, so
    # that stdout stays the table.
    rows = set()
    counts = []
    for path in arguments.binaries:
        with open(path, "rb") as handle:
            pe = gate.Pe(handle.read())
        from_binary = set()
        for dll, symbols in pe.imports():
            dll = CANONICAL.get(dll.lower(), dll)
            for symbol in symbols:
                from_binary.add((dll, symbol))
        rows |= from_binary
        counts.append((path, len(from_binary)))
    for path in arguments.also:
        from_binary = the_table_of(path)
        rows |= from_binary
        counts.append((path, len(from_binary)))
    rows = sorted(rows)
    out = open(arguments.out, "w", encoding="utf-8", newline="\r\n") if arguments.out else sys.stdout
    out.write("// The table of the floor probe: the symbols of the tree, and the\n")
    out.write("// DLL that holds each of them.  It is written by\n")
    out.write("// `scripts/xp/floor/gen_table.py`, from the UNION of the tables of\n")
    out.write("// the imports of every binary of the tree that goes to the machine\n")
    out.write("// of the lab, built for thirty-two bits.\n")
    out.write("pub const SYMBOLS: &[(&str, &str)] = &[\n")
    for dll, symbol in rows:
        out.write('    ("%s", "%s"),\n' % (dll, symbol))
    out.write("];\n")
    if arguments.out:
        out.close()
    sys.stderr.write("the union: %d symbols\n" % len(rows))
    for path, total in counts:
        sys.stderr.write("  %5d  %s\n" % (total, path))
    return 0


if __name__ == "__main__":
    sys.exit(main())
