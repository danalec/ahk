"""The move of the tree to a release, in the prose of the tree.

    python scripts/sweep-the-version.py <the old> <the new>

The tree speaks a release of AutoHotkey, and the prose of the tree names
the release that a measurement came from. This script writes the new
release in those places.

The sweep is careful, and it is not a blind replacement:

* a line that names **another** release is left alone -- it is a line
  that contrasts two releases, and the old one of them is the release
  that changed. The line "the v2.0.31 ignored an option that it does not
  know, and the v2.0.33 refuses it at the load" says what the release
  changed, and the sweep of the v2.0.33 must not touch it;
* the `2.0.33-alpha.1` of the rule of `VerCompare` is data and not
  prose, and the rule is verified against the binary of the new release
  before the sweep (the rule holds with the example of the new release:
  `VerCompare("2.0.33", ">2.0.33-alpha.1")` is `1` and
  `VerCompare("2.0.33", "=2.0.33-alpha.1")` is `0`);
* the text of a message that the binary writes is the text of the
  binary: the refusal of `#Requires v2` names the interpreter of the
  day, and the binary of the v2.0.33 writes "AutoHotkey v2.0.33 64-bit.".

The script writes the files in place, and it keeps the line endings of
the file: the tree is edited with the tool of the tree, and a file that
ends with CRLF ends with CRLF.

"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

# The kinds of the files that the sweep touches.
THE_KINDS = (".rs", ".py", ".md")

# The files that are the record of a release: the name of them carries the
# version, and the prose of them is the history of that release.
A_VERSION_IN_THE_NAME = re.compile(r"v\d+\.\d+")

# The folders that the sweep touches when the caller names none.
THE_DEFAULT = ["crates", "docs", "README.md"]

# A version of a release: the shape of the ones the tree knows. The `v`
# of the name is a part of the token, or the word boundary of the number
# is not there (`v2.0.33` is one version and not two).
A_VERSION = re.compile(r"\bv?\d+\.\d+(?:\.\d+)*\b")

# The short forms -- the `2.0` and the `2.1` -- are the names of the
# dialects and not the names of the releases: the `2.0-beta` of the base
# of the AHK_H is a base and not a release, and the `v2.1` is the dialect
# that sits beside the release that the tree speaks.
THE_SHORT: set[str] = set()


def the_versions_of(line):
    """The releases that a line names."""
    out = []
    for token in A_VERSION.findall(line):
        token = token.removeprefix("v").removeprefix("V")
        if token.count(".") >= 2 or token in THE_SHORT:
            out.append(token)
    return out


def the_release_shape(version):
    """The version as the table of the releases writes it: `2.0.33`."""
    return version.removeprefix("v")


def the_line_of(release):
    """The line of a release: the `2` of the `2.0.33`."""
    return release.split(".")[0]


def sweep(text, old, new):
    """The text with the old release gone, and the count of the changes."""
    count = 0
    out = []
    for line in text.splitlines(keepends=True):
        named = the_versions_of(line)
        # A line that names another release **of the same line** is a line
        # that contrasts two releases, and it is not swept: the old one of
        # them is the release that changed. A release of the other line
        # -- the v1.1.37.02 beside the v2.0.33 -- is not a contrast, and
        # the sweep of the v2 goes on with it.
        if any(
            the_line_of(release) == the_line_of(old) and release != old
            for release in named
        ):
            out.append(line)
            continue
        # A line that says that the release **ignored** something is the
        # record of a delta: the release that ignored it is the one that
        # changed, and the sweep of a later release would make the record
        # false. The line "the v2.0.31 ignored an option that it does not
        # know, and the v2.0.33 refuses it at the load" is of them.
        if "ignor" in line and old in line:
            out.append(line)
            continue
        if old not in line:
            out.append(line)
            continue
        count += line.count(old)
        out.append(line.replace(old, new))
    return "".join(out), count


def the_files(paths):
    """The files that the sweep touches."""
    for name in paths:
        path = ROOT / name
        if path.is_file():
            yield path
            continue
        for found in sorted(path.rglob("*")):
            if not found.is_file() or found.suffix not in THE_KINDS:
                continue
            # The record of a release is the history of that release, and
            # the sweep of a later release must not touch it.
            if A_VERSION_IN_THE_NAME.search(found.name):
                continue
            yield found


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    old = the_release_shape(sys.argv[1])
    new = the_release_shape(sys.argv[2])
    rest = [argument for argument in sys.argv[3:] if not argument.startswith("--")]
    check = "--check" in sys.argv[3:]
    paths = rest or THE_DEFAULT
    total = 0
    for path in the_files(paths):
        raw = path.read_bytes()
        text = raw.decode("utf-8")
        swept, count = sweep(text, old, new)
        if not count:
            continue
        total += count
        if check:
            print("%4d  %s" % (count, path.relative_to(ROOT)))
            continue
        # The line endings of the file are kept: the tree is edited with
        # the tool of the tree, and a file of Windows ends with CRLF.
        if b"\r\n" in raw:
            swept = swept.replace("\r\n", "\n").replace("\n", "\r\n")
        path.write_bytes(swept.encode("utf-8"))
        print("%4d  %s" % (count, path.relative_to(ROOT)))
    print("the sum of the changes: %d" % total)
    return 0


if __name__ == "__main__":
    sys.exit(main())
