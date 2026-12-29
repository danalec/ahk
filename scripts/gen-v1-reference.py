#!/usr/bin/env python3
"""Write the catalogue of the names of the v1, with the state of each one.

    python scripts/gen-v1-reference.py            # write docs/ahk-v1-reference.md
    python scripts/gen-v1-reference.py --check    # fail when the page moved

The page is a catalogue: every name of the v1.1.37.02, with the shape of
its parameters and the state the tree answers for it.

Two facts feed it, and neither one is written by hand:

* `crates/ahk/reference/ahk-v1.1.37.02.surface.tsv` -- the names of the
  dialect, measured on the official binary: their kind, the fewest and the
  most parameters they take, and the shape of each parameter.
* `ahk --surface --dialect=v1 --json` -- the state of each name in this
  tree: `value` when the name is carried, and the reason when it is not.

The state is the answer of the runtime, not an opinion of this page: a name
that the tree refuses is refused with the reason of the tree, and the page
carries that reason word for word.

Python 3 standard library only, no dependencies.
"""

import argparse
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TSV = ROOT / "crates" / "ahk" / "reference" / "ahk-v1.1.37.02.surface.tsv"
DOC = ROOT / "docs" / "ahk-v1-reference.md"

# The runner of the tree, where the build of it puts it on this host.
RUNNER = ROOT / "target" / "release" / ("ahk.exe" if sys.platform == "win32" else "ahk")

# The sections of the page, and the columns of the table of each one.
# The commands and the functions take parameters; the variables and the
# directives do not.
SECTIONS = [
    ("## The commands", "command", ("Name", "Parameters", "Shape", "State")),
    ("## The functions", "function", ("Name", "Parameters", "Shape", "State")),
    ("## The built-in variables", "variable", ("Name", "State")),
    ("## The directives", "directive", ("Name", "State")),
]

# The line that counts the entries, and the line that says how the page is
# made. Both are written by the generator, so they cannot drift from the
# tables below them.
THE_SUMMARY = (
    "> **{total} entries: {values} answer with a value, "
    "{refusals} are refused, {pending} are pending.**"
)
THE_MAKE = "Regenerate this chapter with `python scripts/gen-v1-reference.py`."


def the_rows_of_the_table():
    """The rows of the surface table of the v1: `(kind, name, min, max, shape)`."""
    rows = []
    for line in TSV.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        fields = line.split("\t")
        if fields[0] == "kind":
            continue
        kind, _klass, name, low, high, shape = fields
        rows.append((kind, name, low, high, shape))
    return rows


def the_states_of_the_tree(runner):
    """The state of each name of the v1, as the tree answers it."""
    if not runner.exists():
        raise SystemExit(
            "the runner is not built: `cargo build --release -p ahk-cli` puts it at %s"
            % runner
        )
    raw = subprocess.run(
        [str(runner), "--surface", "--dialect=v1", "--json"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    surface = json.loads(raw)
    return surface


def the_parameters(low, high):
    """The parameters of a name: `1 to any` is the 255 of the v1."""
    top = "any" if high == "255" else high
    return "%s to %s" % (low, top)


def the_shape(shape):
    """The shape of the parameters of a name, as the table writes it."""
    if not shape:
        return "--"
    return "`%s`" % shape


def the_table_of(rows, states, columns):
    """The lines of the table of a section."""
    lines = [
        "| " + " | ".join(columns) + " |",
        "|---|" + "---|" * (len(columns) - 1),
    ]
    for kind, name, low, high, shape in rows:
        state = states.get(name.lower())
        if state is None:
            raise SystemExit("the tree does not know the name %r" % name)
        if len(columns) == 4:
            lines.append(
                "| `%s` | %s | %s | %s |"
                % (name, the_parameters(low, high), the_shape(shape), state)
            )
        else:
            lines.append("| `%s` | %s |" % (name, state))
    return lines


def the_newline_of_the_page():
    """The line ending the page uses, so that the generator keeps it."""
    raw = DOC.read_bytes()
    return "\r\n" if b"\r\n" in raw else "\n"


def the_page(runner):
    """The whole page, with its tables and its counts."""
    rows = the_rows_of_the_table()
    surface = the_states_of_the_tree(runner)
    states = {entry["name"].lower(): entry["state"] for entry in surface["entries"]}

    newline = the_newline_of_the_page()
    lines = DOC.read_bytes().decode("utf-8").split(newline)

    # the counts of the summary
    out = []
    for line in lines:
        if line.startswith("> **") and "entries:" in line:
            line = THE_SUMMARY.format(
                total=surface["total"],
                values=surface["values"],
                refusals=surface["refusals"],
                pending=surface["pending"],
            )
        elif line.startswith("Regenerate this chapter with "):
            line = THE_MAKE
        out.append(line)
    lines = out

    # the tables of the sections
    for heading, kind, columns in SECTIONS:
        members = [row for row in rows if row[0] == kind]
        table = the_table_of(members, states, columns)
        start = None
        for index, line in enumerate(lines):
            if line.strip() == heading:
                start = index
                break
        if start is None:
            raise SystemExit("the page has no section %r" % heading)
        # the header of the table is the line after the section, and the
        # rows are the lines after the separator.
        head = None
        for index in range(start + 1, len(lines)):
            if lines[index].startswith("| Name |"):
                head = index
                break
        if head is None:
            raise SystemExit("the section %r has no table" % heading)
        end = head + 2
        while end < len(lines) and lines[end].startswith("| `"):
            end += 1
        lines[head:end] = table

    return newline.join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="fail when the page is not the one the generator writes",
    )
    parser.add_argument(
        "--binary",
        default=str(RUNNER),
        help="the runner that answers the surface of the v1",
    )
    args = parser.parse_args()

    page = the_page(pathlib.Path(args.binary))
    if args.check:
        current = DOC.read_bytes().decode("utf-8")
        if current != page:
            print("the page is not the one the generator writes: %s" % DOC)
            return 1
        print("the page is the one the generator writes")
        return 0
    DOC.write_bytes(page.encode("utf-8"))
    print("the page is written: %s" % DOC)
    return 0


if __name__ == "__main__":
    sys.exit(main())
