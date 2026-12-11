#!/usr/bin/env python3
"""Write the capability grid: every name of the surface, on every host.

    python scripts/gen-capability-matrix.py            # write docs/capabilities*.md
    python scripts/gen-capability-matrix.py --check    # fail when the pages moved
    python scripts/gen-capability-matrix.py --dialect=v1 --unclassified

The grid answers one question per name and per host: does this name do
its work on this machine? The answer is not measured from the binary --
the surface of the tree answers `value` for every name on every host, and
what differs is the capability the name needs. So the page is the
reading of two tables:

* `crates/ahk/reference/*.surface.tsv` -- the names, their kind and their
  class, which is the surface of the dialect;
* `crates/ahk/reference/ahk-platforms.py` -- the capabilities
  and their status on the five hosts, and the capability each name
  needs.

A name inherits the weakest status of the capabilities it needs. A name
that no rule places is not guessed: the generator names it and fails, so
a name added to the surface is a name the grid knows, or a name the
build refuses.

The statuses are the ones the documents measure, and the capability
table of the page names the document behind each one. A cell that no
document measures is `Unknown`, and the legend says why that is a
status and not a hole.

Python 3 standard library only, no dependencies.
"""

import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REFERENCE = ROOT / "crates" / "ahk" / "reference"
DOCS = ROOT / "docs"

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(REFERENCE))

import ahk_platforms as platforms  # noqa: E402  (the path is set above)
import surface_areas  # noqa: E402

# The dialect, its table and the page it writes.
DIALECTS = {
    "v2": {
        "title": "AutoHotkey v2.0.33",
        "surface": REFERENCE / "ahk-v2.0.33.surface.tsv",
        "page": DOCS / "capabilities.md",
    },
    "v2.1": {
        "title": "AutoHotkey v2.1 (alpha.39)",
        "surface": REFERENCE / "ahk-v2.1.surface.tsv",
        "page": DOCS / "capabilities-v2.1.md",
    },
    "v1": {
        "title": "AutoHotkey v1.1.37.02",
        "surface": REFERENCE / "ahk-v1.1.37.02.surface.tsv",
        "page": DOCS / "capabilities-v1.md",
    },
}

# The areas of the page, in the order they appear. The areas are the ones
# of `surface_areas.py`, with a title of the page that is a sentence and
# not a slug.
AREA_TITLES = {
    "script": "The parser and the run of a script",
    "files": "The files and the drives",
    "input": "The keys, the pointer and the hotkeys",
    "gui": "The windows, the GUI and the menus",
    "screen": "The screen and the pixels",
    "native": "The native calls and the memory",
    "registry": "The registry",
    "com": "The object model of the session",
    "core": "The core of the language",
    "objects": "The objects of the language",
    "time": "The dates and the times",
    "machine": "The machine and the environment",
    "clipboard": "The clipboard",
    "sound": "The sound",
    "network": "The network",
    "unclassified": "The names without a family",
}

AREA_ORDER = [
    "script", "core", "objects", "time", "files", "input", "gui", "screen",
    "native", "memory_placeholder", "registry", "com", "machine",
    "clipboard", "sound", "network", "unclassified",
]


# --- the surface --------------------------------------------------------


def read_surface(path):
    """The rows of a surface table: `(kind, class, name)`."""
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        fields = line.split("\t")
        if fields[0] == "kind":
            continue
        kind, klass, name = fields[0], fields[1], fields[2]
        rows.append((kind, klass, name))
    return rows


def grid_of(dialect):
    """The names of a dialect, their area, their statuses and their notes.

    A name that the table carries twice (a command that is also a
    variable, a property with a setter) is one row of the grid, and it
    needs the union of the capabilities of its rows: the name answers the
    same question whichever kind the script wrote.
    """
    table = DIALECTS[dialect]
    areas = {}
    caps = {}
    unplaced = []
    for kind, klass, name in read_surface(table["surface"]):
        area = surface_areas.area_of(name, dialect, klass) or "unclassified"
        found = platforms.caps_of(area, klass, name, dialect)
        areas.setdefault(name, area)
        if not found:
            unplaced.append(name)
            continue
        # The area of the first row is the home of the name; the
        # capabilities of every row are the ones the name needs, because
        # a command that is also a variable answers both questions.
        caps[name] = tuple(dict.fromkeys(caps.get(name, ()) + found))

    unclassified = sorted(set(unplaced))

    names = {}
    for name, area in areas.items():
        if not caps.get(name):
            continue
        status, reasons = platforms.statuses_of_caps(caps[name], name)
        names[name] = {
            "area": area,
            "caps": caps[name],
            "status": status,
            "reasons": reasons,
        }
    return names, unclassified


# --- the page -----------------------------------------------------------


def cell(status):
    return platforms.GLYPH[status]


def note_of(row):
    """The reason of every host where the name is not `Full`."""
    parts = []
    for platform in platforms.PLATFORM_IDS:
        status = row["status"][platform]
        if status == platforms.FULL:
            continue
        reason = row["reasons"].get(platform, "")
        parts.append((platform, reason or status.lower()))

    # A name the tree refuses itself answers the same reason on every
    # host, and writing it five times is not a reading.
    if len(parts) == len(platforms.PLATFORM_IDS) and len({reason for _, reason in parts}) == 1:
        return f"on every host: {parts[0][1]}"

    return "; ".join(
        f"{platforms.PLATFORM_TITLES[platform]}: {reason}" for platform, reason in parts
    )


def cap_title(caps):
    """The capabilities of a name, as a cell: the language, or their names."""
    titles = [
        platforms.CAPABILITY_BY_KEY[key]["title"]
        for key in caps
        if key != platforms.CORE
    ]
    if not titles:
        return "the language"
    return ", ".join(titles)


# The number of the capabilities, as the prose of the page writes it.
#
# WHY the words and not the digits: the page reads as prose, and a count
# that a change of the facts can make stale is a count that is wrong the
# day after the change. The count comes from the facts, so the two cannot
# drift apart.
THE_ONES = (
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight",
    "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
    "sixteen", "seventeen", "eighteen", "nineteen",
)
THE_TENS = (
    "", "", "twenty", "thirty", "forty", "fifty",
    "sixty", "seventy", "eighty", "ninety",
)


def the_number_as_words(number):
    """The number, as the prose of the page writes it."""
    if number < len(THE_ONES):
        return THE_ONES[number]
    tens, ones = divmod(number, 10)
    if ones == 0:
        return THE_TENS[tens]
    return f"{THE_TENS[tens]}-{THE_ONES[ones]}"


def the_count_of_the_capabilities():
    """How many capabilities the facts carry, as the prose writes it."""
    return the_number_as_words(len(platforms.CAPABILITIES))


def the_capability_table():
    lines = [
        "| The capability | " + " | ".join(title for _, title in platforms.PLATFORMS) + " | How it is done | The measurement |",
        "|---|" + "---|" * len(platforms.PLATFORMS) + "---|---|",
    ]
    for capability in platforms.CAPABILITIES:
        cells = [cell(capability["status"][platform]) for platform in platforms.PLATFORM_IDS]
        lines.append(
            f"| {capability['title']} | "
            + " | ".join(cells)
            + f" | {capability['mechanism']} | {capability['evidence']} |"
        )
    return lines


def status_counts(rows):
    """The count of each status, on each host."""
    counts = {
        status: {platform: 0 for platform in platforms.PLATFORM_IDS}
        for status in platforms.GLYPH
    }
    for row in rows.values():
        for platform in platforms.PLATFORM_IDS:
            counts[row["status"][platform]][platform] += 1
    return counts


def the_summary(name, rows):
    counts = status_counts(rows)
    total = len(rows)
    lines = [
        "| The status | " + " | ".join(title for _, title in platforms.PLATFORMS) + " |",
        "|---|" + "---|" * len(platforms.PLATFORMS),
    ]
    for status in (platforms.FULL, platforms.PARTIAL, platforms.PLANNED,
                   platforms.UNSUPPORTED, platforms.UNKNOWN):
        lines.append(
            f"| {platforms.GLYPH[status]} | "
            + " | ".join(str(counts[status][platform]) for platform in platforms.PLATFORM_IDS)
            + " |"
        )
    lines.append("| **The names** | " + " | ".join(str(total) for _ in platforms.PLATFORMS) + " |")
    return lines


def the_area_table(rows):
    # The areas that carry a name, in the order of the page.
    by_area = {}
    for name, row in rows.items():
        by_area.setdefault(row["area"], []).append(name)

    order = [area for area in AREA_ORDER if area in by_area]
    lines = [
        "| The family | Names | " + " | ".join(title for _, title in platforms.PLATFORMS) + " |",
        "|---|---|" + "---|" * len(platforms.PLATFORMS),
    ]
    for area in order:
        members = [rows[name] for name in by_area[area]]
        cells = []
        for platform in platforms.PLATFORM_IDS:
            full = sum(1 for row in members if row["status"][platform] == platforms.FULL)
            if full == len(members):
                cells.append("all")
            else:
                cells.append(f"{full} of {len(members)}")
        lines.append(f"| {AREA_TITLES.get(area, area)} | {len(members)} | " + " | ".join(cells) + " |")
    return lines, order, by_area


def the_differences(rows):
    """The shapes of the difference, and the names of each one.

    A hundreds-row table that repeats the reason of the GUI helper is not
    a reading. The names of one shape -- the same status on the same
    hosts, for the same reason -- are one row, and the names are listed
    in it. The reader who wants one name finds it in the table of its
    family, below.
    """
    shapes = {}
    for name in sorted(rows):
        row = rows[name]
        if all(row["status"][platform] == platforms.FULL for platform in platforms.PLATFORM_IDS):
            continue
        key = (
            tuple((platform, row["status"][platform]) for platform in platforms.PLATFORM_IDS
                  if row["status"][platform] != platforms.FULL),
            note_of(row),
        )
        shapes.setdefault(key, []).append(name)

    lines = [
        "| The hosts that differ | Names | The names | The reason |",
        "|---|---|---|---|",
    ]
    for (signature, reason), names in sorted(shapes.items(), key=lambda item: (-len(item[1]), item[1][0])):
        hosts = ", ".join(
            f"{platforms.PLATFORM_TITLES[platform]}: {status.lower()}"
            for platform, status in signature
        )
        shown = ", ".join(f"`{name}`" for name in names[:12])
        if len(names) > 12:
            shown += f", and {len(names) - 12} more"
        lines.append(f"| {hosts} | {len(names)} | {shown} | {reason} |")
    return lines


def the_name_table(rows, area):
    lines = [
        "| The capability | " + " | ".join(title for _, title in platforms.PLATFORMS) + " | The capability it needs | The notes |",
        "|---|" + "---|" * len(platforms.PLATFORMS) + "---|---|",
    ]
    members = sorted(name for name, row in rows.items() if row["area"] == area)
    for name in members:
        row = rows[name]
        cells = [cell(row["status"][platform]) for platform in platforms.PLATFORM_IDS]
        lines.append(
            f"| `{name}` | " + " | ".join(cells)
            + f" | {cap_title(row['caps'])} | {note_of(row)} |"
        )
    return lines


def the_page(dialect):
    table = DIALECTS[dialect]
    rows, unclassified = grid_of(dialect)
    if unclassified:
        raise SystemExit(
            "the grid does not know the capability of "
            + ", ".join(repr(name) for name in unclassified)
            + " -- add a rule to crates/ahk/reference/ahk-platforms.py"
        )

    entries = len(read_surface(table["surface"]))
    out = []
    out.append(f"# The capability grid of the {table['title']}")
    out.append("")
    out.append(
        "> **Generated.** The generator is `scripts/gen-capability-matrix.py`, and the "
        "facts it reads are `crates/ahk/reference/ahk_platforms.py` and the surface "
        "table of the dialect. Do not edit this page: edit the facts, or the rule, and "
        "run the generator."
    )
    out.append("")
    out.append(
        f"The grid places **{len(rows)} names** of the surface -- the {entries} entries "
        f"of the table of the {table['title']}, with the names that the table carries "
        "twice written once -- against **five hosts**. "
        "Every name of the tree answers `value` in the surface of the dialect on every "
        "host -- the state of the dialect is not the question of this page. The question "
        "here is the one a script asks at the run: when this name does its work, does the "
        "machine it runs on have the capability the work needs?"
    )
    out.append("")
    out.append(
        "The answer is inherited, and the inheritance is the design of the tree: a name "
        "does its work through the capabilities of the `Desktop` trait -- the "
        f"{the_count_of_the_capabilities()} "
        "of this page are that trait, read the way a script asks for them -- and a "
        "platform carries a capability or it does not. So the page is the "
        "**capability** table first, and then every name with the capability it needs and "
        "the status it inherits."
    )
    out.append("")
    out.append("- [The legend](#the-legend)")
    out.append("- [How a name inherits its status](#how-a-name-inherits-its-status)")
    out.append("- [The capabilities](#the-capabilities)")
    out.append("- [The summary](#the-summary)")
    out.append("- [The families](#the-families)")
    out.append("- [The shapes of the difference](#the-shapes-of-the-difference)")
    out.append("- [The grid, name by name](#the-grid-name-by-name)")
    for area in AREA_ORDER:
        if any(row["area"] == area for row in rows.values()):
            out.append(f"  - [{AREA_TITLES.get(area, area)}](#{anchor(AREA_TITLES.get(area, area))})")
    out.append("- [Regenerating](#regenerating)")
    out.append("")
    out.append("---")
    out.append("")
    out.append("## The legend")
    out.append("")
    out.append("| The mark | The status | What it means |")
    out.append("|---|---|---|")
    out.append("| 🟢 Full | Full | the capability is carried, and the name does its work |")
    out.append("| 🟡 Partial | Partial | the capability is carried with a limit the note names: a permission, a tool of the session, or a part of the work that refuses |")
    out.append("| 🟠 Planned | Planned | the capability is not carried, and the tree intends to carry it |")
    out.append("| 🔴 Unsupported | Unsupported | the capability is not carried and no document intends it: the call answers the reason |")
    out.append("| ⚪ Unknown | Unknown | no document of the tree measures this name on this host. The tree carries the name; what the host answers is not written down |")
    out.append("")
    out.append(
        "`Unknown` is a status and not a hole. A cell that no measurement covers says "
        "so, because a grid that fills it with `Full` is a claim the tree cannot keep, "
        "and a grid that fills it with `Unsupported` is a claim that is not true either."
    )
    out.append("")
    out.append("## How a name inherits its status")
    out.append("")
    out.append(
        "1. The name belongs to a family -- the files, the keys, the windows, the "
        "registry -- from `scripts/surface_areas.py`, the same table the surface pages use."
    )
    out.append(
        "2. The family, the class, and a rule of `ahk-platforms.py` name the capabilities "
        "the name needs. `Gui.Show` needs the GUI; `MsgBox` needs the dialogs, not the GUI; "
        "`WinMove` needs the windows of the session; `PostMessage` needs the windows and "
        "the messaging."
    )
    out.append(
        "3. The name takes the **weakest** status of its capabilities on each host. One "
        "capability the host does not carry is enough to make the name unsupported there."
    )
    out.append("")
    out.append(
        "A name that no rule places is not guessed: the generator fails with the name, so "
        "a name added to the surface is a name the grid knows."
    )
    out.append("")
    out.append("## The capabilities")
    out.append("")
    out.append(
        f"The {the_count_of_the_capabilities()} capabilities and what each host answers. "
        "The measurement column "
        "is the document behind the row: an `Unknown` is a row whose hosts the documents "
        "do not cover."
    )
    out.append("")
    out.extend(the_capability_table())
    out.append("")
    out.append("## The summary")
    out.append("")
    out.append(
        f"How the {len(rows)} names of the dialect fall on each host. The `Full` row is "
        "the share of the surface that does its work with no limit on that machine."
    )
    out.append("")
    out.extend(the_summary(table["title"], rows))
    out.append("")
    out.append("## The families")
    out.append("")
    out.append(
        "The same names, by family. `all` means every name of the family is `Full` on "
        "that host; a number is the names that are `Full` out of the family."
    )
    out.append("")
    area_lines, order, by_area = the_area_table(rows)
    out.extend(area_lines)
    out.append("")
    out.append("## The shapes of the difference")
    out.append("")
    out.append(
        "The names that are not `Full` on every host, grouped by the shape of their "
        "difference: the same status on the same hosts, for the same reason, is one row. "
        "The table of the family of a name, below, carries the name itself."
    )
    out.append("")
    out.extend(the_differences(rows))
    out.append("")
    out.append("## The grid, name by name")
    out.append("")
    out.append(
        "Every name of the surface, in the family it belongs to, with the capability it "
        "needs and the status it inherits on each host."
    )
    if "unclassified" in order:
        out.append("")
        out.append(
            "The last family is the one of the surface pages: the names that the area "
            "table does not place. They are not without a capability -- the grid knows the "
            "one they need -- and they are without a family of the page."
        )
    out.append("")
    for area in order:
        title = AREA_TITLES.get(area, area)
        out.append(f"### {title}")
        out.append("")
        out.extend(the_name_table(rows, area))
        out.append("")
    out.append("## Regenerating")
    out.append("")
    out.append("```sh")
    out.append("python scripts/gen-capability-matrix.py            # v2, and the v1")
    out.append("python scripts/gen-capability-matrix.py --check    # the drift gate")
    out.append("```")
    out.append("")
    out.append(
        "The page is a reading of `crates/ahk/reference/ahk-platforms.py`. A capability "
        "that the tree gains, loses or moves on a host is one cell of that file; a name "
        "that needs a different capability is one rule of it. The generator writes both "
        "pages from the one file, so the v1 and the v2 cannot disagree about a host."
    )
    out.append("")
    return "\n".join(out) + "\n"


def anchor(title):
    """The anchor of a heading: lowercase, the spaces to hyphens, the marks out."""
    kept = []
    for char in title.lower():
        if char.isalnum() or char in " -":
            kept.append(char)
    return "".join(kept).replace(" ", "-")


# --- the run ------------------------------------------------------------


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dialect", choices=sorted(DIALECTS), action="append",
                        help="the dialect to write (the default is both)")
    parser.add_argument("--check", action="store_true",
                        help="fail when a page is not the one the tree writes")
    parser.add_argument("--unclassified", action="store_true",
                        help="report the names the grid does not know, and write nothing")
    args = parser.parse_args(argv)

    dialects = args.dialect or sorted(DIALECTS)

    if args.unclassified:
        for dialect in dialects:
            _, unclassified = grid_of(dialect)
            print(f"{dialect}: {len(unclassified)} names the grid does not know")
            for name in unclassified:
                print(f"    {name}")
        return 0

    drift = []
    for dialect in dialects:
        page = DIALECTS[dialect]["page"]
        text = the_page(dialect)
        if args.check:
            if not page.exists() or page.read_text(encoding="utf-8") != text:
                drift.append(page)
            continue
        page.write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {page.relative_to(ROOT)}")

    if args.check:
        if drift:
            for page in drift:
                print(f"out of date: {page.relative_to(ROOT)}", file=sys.stderr)
            print("run python scripts/gen-capability-matrix.py", file=sys.stderr)
            return 1
        print("the pages are the ones the tree writes")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
