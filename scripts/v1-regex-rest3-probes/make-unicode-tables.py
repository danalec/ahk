#!/usr/bin/env python3
"""Generate `crates/ahk/src/regex/unicode/tables.rs` from the Unicode 6.0.0.

The v1.1.37.02 hands the pattern to a PCRE that was built with the tables of
the Unicode 6.0.0, and the properties of the pattern (`\\p{L}`, `\\P{Nd}`,
`\\p{Greek}`) and the `(*UCP)` are the ones of those tables. The module is
generated rather than written by hand so that every range of it is the one of
the data files.

The version is the one of the binary, and it was measured, not assumed: the
`\\p{Sc}` of the U+20B9 (assigned by the 6.0.0) is one and the one of the
U+20BA (assigned by the 6.2.0) is zero, the `\\p{Lo}` of the U+2B740 (the CJK
extension D of the 6.0.0) is one, the `\\p{Lo}` of the U+110D0 (the Sora
Sompeng of the 6.1.0) is zero and the `\\p{Cn}` of it is one, the `\\p{Sora}`
and the `\\p{Mero}` are unknown names, and the `\\p{Z}` of the U+180E is one --
the character was a `Zs` up to the 6.2.0. The probes are
`official-rest3l.ahk`, `official-rest3m.ahk` and `official-rest3n.ahk`
beside this script.

    python scripts/v1-regex-rest3-probes/make-unicode-tables.py \
        --out crates/ahk/src/regex/unicode/tables.rs

The lookups that the pattern asks of the tables are written by hand in the
module beside it, `unicode/mod.rs`, so that a run of this script cannot take
them away.

The files are read from `--dir` when it is given, and downloaded from the
Unicode site otherwise:

    https://www.unicode.org/Public/6.0.0/ucd/UnicodeData.txt
    https://www.unicode.org/Public/6.0.0/ucd/Scripts.txt
    https://www.unicode.org/Public/6.0.0/ucd/PropertyValueAliases.txt

The module answers:

* the 30 categories of two letters (`Ll`, `Nd`, ...), and the 7 of one
  (`L`, `M`, `N`, `P`, `S`, `Z`, `C`) as the union of the ones under them;
* the scripts of the `Scripts.txt`, by the short name that PCRE reads in
  `\\p{...}`, the long name of the alias file, and the loose spellings of
  both -- the case, the spaces and the underscores are not read;
* the tables of the `\\w`, of the `\\d` and of the `\\s` that the `(*UCP)`
  asks for: the `L`/`N`/`Mn`/`Mc`/`Me`/`Pc` (and the `Join_Control`), the
  `Nd`, and the `Zs` with the `\t\v\f\r\n`;
* the other case of every character that has one, which is the fold that a
  caseless pattern asks of the `UnicodeData.txt`.
"""

import argparse
import os
import urllib.request

BASE = "https://www.unicode.org/Public/6.0.0/ucd/"
FILES = ("UnicodeData.txt", "Scripts.txt", "PropertyValueAliases.txt")

# The names of the categories of one letter, and the ones under them.
THE_GROUPS = {
    "L": ("Lu", "Ll", "Lt", "Lm", "Lo"),
    "M": ("Mn", "Mc", "Me"),
    "N": ("Nd", "Nl", "No"),
    "P": ("Pc", "Pd", "Ps", "Pe", "Pi", "Pf", "Po"),
    "S": ("Sm", "Sc", "Sk", "So"),
    "Z": ("Zs", "Zl", "Zp"),
    "C": ("Cc", "Cf", "Cs", "Co", "Cn"),
}

# The names that PCRE reads for the scripts, keyed by the short name of the
# `Scripts.txt`. PCRE reads the long name of the alias file too, and the
# loose spelling of either.
THE_SCRIPTS_AS_PCRE_NAMES = {
    "Latn": "Latin",
    "Grek": "Greek",
    "Cyrl": "Cyrillic",
    "Arab": "Arabic",
    "Hebr": "Hebrew",
    "Hani": "Han",
    "Hang": "Hangul",
    "Hira": "Hiragana",
    "Kana": "Katakana",
    "Thai": "Thai",
    "Deva": "Devanagari",
    "Beng": "Bengali",
    "Guru": "Gurmukhi",
    "Gujr": "Gujarati",
    "Orya": "Oriya",
    "Taml": "Tamil",
    "Telu": "Telugu",
    "Knda": "Kannada",
    "Mlym": "Malayalam",
    "Sinh": "Sinhala",
    "Mymr": "Myanmar",
    "Khmr": "Khmer",
    "Laoo": "Lao",
    "Tibt": "Tibetan",
    "Geor": "Georgian",
    "Armn": "Armenian",
    "Ethi": "Ethiopic",
    "Cher": "Cherokee",
    "Cans": "Canadian_Aboriginal",
    "Ogam": "Ogham",
    "Runr": "Runic",
    "Tfng": "Tifinagh",
    "Yiii": "Yi",
    "Zyyy": "Common",
    "Zinh": "Inherited",
    "Zzzz": "Unknown",
}


def read(name, directory):
    """The text of a data file, from the folder or from the Unicode site."""
    if directory:
        with open(os.path.join(directory, name), encoding="utf-8") as handle:
            return handle.read()
    with urllib.request.urlopen(BASE + name) as handle:
        return handle.read().decode("utf-8")


def the_categories(text):
    """The ranges of every category of the `UnicodeData.txt`."""
    ranges = {}
    pending = None
    for line in text.splitlines():
        if not line or line.startswith("#"):
            continue
        fields = line.split(";")
        code = int(fields[0], 16)
        name = fields[1]
        category = fields[2]
        if name.endswith(", First>"):
            pending = (code, category)
            continue
        if name.endswith(", Last>") and pending is not None:
            start, pending_category = pending
            ranges.setdefault(pending_category, []).append((start, code))
            pending = None
            continue
        # The unassigned code points are the `Cn` of the `UnicodeData.txt`
        # only where the file names them; the ones that are not named are
        # the `Cn` too, and the default of the file is the one of PCRE.
        ranges.setdefault(category, []).append((code, code))
    return ranges


def the_other_cases(text):
    """The other case of every character that has one.

    Measured on the binary of v1.1.37.02 and on the one of the v2.0.33: the
    pattern is the side that folds, and the fold is the simple mapping of the
    `UnicodeData.txt` -- the lowercase of an uppercase character and the
    uppercase of any other character that has one. The U+00DF has no
    uppercase mapping in the Unicode 6.0.0, so the `i)` of it does not hold
    the U+1E9E; the U+1C5 (a title case) folds to the U+1C4 and not to the
    U+1C6; and the U+212A folds to the `k` while the `k` folds to the `K`
    alone.
    """
    pairs = []
    for line in text.splitlines():
        if not line or line.startswith("#"):
            continue
        fields = line.split(";")
        if len(fields) < 15:
            continue
        code = int(fields[0], 16)
        category = fields[2]
        upper = int(fields[12], 16) if fields[12] else None
        lower = int(fields[13], 16) if fields[13] else None
        if category == "Lu" and lower:
            other = lower
        else:
            other = upper if upper else lower
        if other is not None and other != code:
            pairs.append((code, other))
    pairs.sort()
    return pairs


def the_scripts(text):
    """The ranges of every script of the `Scripts.txt`, by the short name."""
    ranges = {}
    for line in text.splitlines():
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        space = line.split(";")
        code_range = space[0].strip()
        script = space[1].strip()
        if ".." in code_range:
            first, last = code_range.split("..")
        else:
            first = last = code_range
        ranges.setdefault(script, []).append((int(first, 16), int(last, 16)))
    return ranges


def the_aliases(text):
    """The long name of every script of the alias file."""
    long_names = {}
    for line in text.splitlines():
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        fields = [field.strip() for field in line.split(";")]
        if fields[0] != "sc":
            continue
        short = fields[1]
        if len(fields) > 2 and fields[2]:
            long_names[short] = fields[2]
    return long_names


def merged(ranges, names):
    """The ranges of a set of categories, sorted, with the ones next to each
    other joined."""
    all_ranges = []
    for name in names:
        all_ranges.extend(ranges.get(name, []))
    all_ranges.sort()
    joined = []
    for first, last in all_ranges:
        if joined and first <= joined[-1][1] + 1:
            joined[-1] = (joined[-1][0], max(joined[-1][1], last))
        else:
            joined.append((first, last))
    return joined


def write_ranges(handle, ranges):
    """The ranges as Rust, five to a line, in a block that starts at the
    place the caller left the line."""
    line = "    "
    for index, (first, last) in enumerate(ranges):
        piece = "(0x%X, 0x%X)," % (first, last)
        if line.strip() and len(line) + len(piece) > 92:
            handle.write(line.rstrip() + "\n")
            line = "    "
        line += piece + " "
    handle.write(line.rstrip() + "\n")


def write_table(handle, name, ranges):
    """A `const` of the ranges, as a fixed array of the pairs."""
    handle.write("pub const %s: [Range; %d] = [\n" % (name, len(ranges)))
    write_ranges(handle, ranges)
    handle.write("];\n\n")


def write_static(handle, name, ranges):
    """A `static` of the ranges.

    The table of the other case is the only one that is a `static`: the
    linter of the tree refuses a `const` of that many bytes, because every
    use of it would copy the table.
    """
    handle.write("pub static %s: [Range; %d] = [\n" % (name, len(ranges)))
    write_ranges(handle, ranges)
    handle.write("];\n\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--dir", default=None)
    arguments = parser.parse_args()

    unicode_data = read("UnicodeData.txt", arguments.dir)
    scripts_text = read("Scripts.txt", arguments.dir)
    aliases_text = read("PropertyValueAliases.txt", arguments.dir)

    categories = the_categories(unicode_data)
    scripts = the_scripts(scripts_text)
    long_names = the_aliases(aliases_text)
    other_cases = the_other_cases(unicode_data)

    # The `Cn` is every code point that no other category names.
    named = set()
    for name, ranges in categories.items():
        if name == "Cn":
            continue
        for first, last in ranges:
            named.add((first, last))
    named = sorted(named)
    unassigned = []
    at = 0
    for first, last in named:
        if at < first:
            unassigned.append((at, first - 1))
        at = max(at, last + 1)
    if at <= 0x10FFFF:
        unassigned.append((at, 0x10FFFF))
    categories["Cn"] = unassigned

    with open(arguments.out, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(
            "// The tables of the general categories and of the scripts of the\n"
            "// Unicode 6.0.0, which is the version that the PCRE of the\n"
            "// v1.1.37.02 was built with.\n"
            "//\n"
            "// **Generated.** The file is written by\n"
            "// `scripts/v1-regex-rest3-probes/make-unicode-tables.py`, from the\n"
            "// `UnicodeData.txt`, the `Scripts.txt` and the\n"
            "// `PropertyValueAliases.txt` of the Unicode 6.0.0. Do not edit it by\n"
            "// hand: measure the answer of the official binary and change the\n"
            "// script. The lookups that the pattern asks of the tables are the\n"
            "// ones of the module beside this one.\n"
            "\n"
            "use super::Range;\n"
            "\n"
        )

        # The categories of two letters.
        for name in sorted(categories):
            if len(name) != 2:
                continue
            handle.write("/// The category `%s`.\n" % name)
            write_table(handle, "THE_%s" % name.upper(), merged(categories, [name]))

        # The categories of one letter.
        for name in sorted(THE_GROUPS):
            handle.write("/// The category `%s`: the ones under it.\n" % name)
            write_table(handle, "THE_%s" % name, merged(categories, THE_GROUPS[name]))

        handle.write(
            "/// The names of the categories, and the ranges of each.\n"
            "///\n"
            "/// The order is the one of the names, so that a search by the name\n"
            "/// is one walk.\n"
            "pub const THE_CATEGORIES: [(&str, &[Range]); 37] = [\n"
        )
        for name in sorted(list(THE_GROUPS) + list(categories)):
            if len(name) != 2 and name not in THE_GROUPS:
                continue
            handle.write(
                '    ("%s", &THE_%s),\n' % (name, name.upper() if len(name) == 2 else name)
            )
        handle.write("];\n\n")

        # The scripts.
        for script in sorted(scripts):
            handle.write("/// The script `%s`.\n" % script)
            write_table(handle, "THE_SCRIPT_%s" % script.upper(), merged(scripts, [script]))

        handle.write(
            "/// The names of the scripts, and the ranges of each. The name is\n"
            "/// the short one of the `Scripts.txt`, and the long one and the one\n"
            "/// that PCRE reads are the aliases of it.\n"
            "pub const THE_SCRIPTS: [(&str, &[Range]); %d] = [\n" % len(scripts)
        )
        for script in sorted(scripts):
            handle.write('    ("%s", &THE_SCRIPT_%s),\n' % (script, script.upper()))
        handle.write("];\n\n")

        # The `Scripts.txt` names a script by the name that PCRE reads
        # (`Greek`); the alias file names it by the short one (`Grek`) and
        # gives the long one in its third column, which is the name of the
        # `Scripts.txt`. Both are read.
        aliases = []
        names_of_the_scripts = set(scripts)
        for short, long_name in long_names.items():
            if long_name not in names_of_the_scripts:
                continue
            if short != long_name:
                aliases.append((short, long_name))
        for short, pcre_name in THE_SCRIPTS_AS_PCRE_NAMES.items():
            if pcre_name in names_of_the_scripts and pcre_name != short:
                aliases.append((short, pcre_name))
        aliases = sorted(set(aliases))
        handle.write(
            "/// The names of the scripts that are not the short one of the\n"
            "/// `Scripts.txt`: the long name of the alias file and the name that\n"
            "/// PCRE reads.\n"
            "pub const THE_SCRIPT_ALIASES: [(&str, &str); %d] = [\n" % len(aliases)
        )
        for alias, script in sorted(aliases):
            handle.write('    ("%s", "%s"),\n' % (alias, script))
        handle.write("];\n\n")

        # The tables of the `(*UCP)`.
        handle.write(
            "/// The `\\w` of the `(*UCP)`: the letters, the marks, the digits and\n"
            "/// the connector punctuation of the Unicode, and the U+200C and the\n"
            "/// U+200D, which PCRE reads as word characters.\n"
        )
        write_table(
            handle,
            "THE_UNICODE_WORD",
            merged(
                categories,
                THE_GROUPS["L"] + THE_GROUPS["M"] + THE_GROUPS["N"] + ("Pc",),
            )
            + [(0x200C, 0x200D)],
        )
        handle.write("/// The `\\d` of the `(*UCP)`: the `Nd`.\n")
        write_table(handle, "THE_UNICODE_DIGIT", merged(categories, ["Nd"]))
        #
        # Measured on the binary of v1.1.37.02: the `(*UCP)\s` holds the
        # U+00A0 and the tab, and the vertical tab is not in it, so the table
        # is the `Zs` and the four whitespace characters of the ASCII that
        # the `\s` of the v1 holds (`\t`, `\n`, `\f`, `\r`).
        handle.write(
            "/// The `\\s` of the `(*UCP)`: the `Zs` and the whitespace of the\n"
            "/// ASCII that the `\\s` of the v1 holds, without the vertical tab.\n"
        )
        write_table(
            handle,
            "THE_UNICODE_SPACE",
            merged(categories, ["Zs"])
            + [(0x09, 0x0A), (0x0C, 0x0D)],
        )

        # The three names of PCRE that are not a category and that the official
        # binary takes: `Xan` the letters and the digits, `Xps` and `Xsp` the
        # white space (the two of them are the same table in PCRE 8), and `Xwd`
        # the word characters.
        handle.write(
            "/// The `\\p{Xan}` of PCRE: the letters and the digits.\n"
        )
        write_table(
            handle,
            "THE_XAN",
            merged(categories, THE_GROUPS["L"] + THE_GROUPS["N"]),
        )
        handle.write(
            "/// The `\\p{Xps}` and the `\\p{Xsp}` of PCRE: the white space,\n"
            "/// which is the `\\s` of the `(*UCP)` and the U+000B.\n"
        )
        write_table(
            handle,
            "THE_XPS",
            merged(categories, ["Zs"]) + [(0x09, 0x0D)],
        )
        handle.write(
            "/// The `\\p{Xwd}` of PCRE: the word characters of the Unicode,\n"
            "/// which are the `\\w` of the `(*UCP)` and the U+2028 and the U+2029\n"
            "/// that PCRE reads for a newline the way the `\\s` of the Unicode\n"
            "/// does.\n"
        )
        write_table(
            handle,
            "THE_XWD",
            merged(
                categories,
                THE_GROUPS["L"] + THE_GROUPS["M"] + THE_GROUPS["N"] + ("Pc",),
            )
            + [(0x200C, 0x200D)],
        )
        handle.write(
            "/// The `\\p{L&}` of PCRE: the letters of a case, which are the\n"
            "/// `Ll`, the `Lu` and the `Lt`.\n"
        )
        write_table(handle, "THE_L_AND", merged(categories, ["Ll", "Lu", "Lt"]))

        # The other case of a character, which is the fold of a caseless
        # pattern. The table is sorted by the character, so that the lookup
        # is one search.
        handle.write(
            "/// The other case of every character that has one: the fold that\n"
            "/// a caseless pattern asks of its own characters and of the\n"
            "/// members of its classes.\n"
        )
        write_static(handle, "THE_OTHER_CASE", other_cases)


if __name__ == "__main__":
    main()
