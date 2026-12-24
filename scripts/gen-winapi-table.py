"""The WinApi table of the AHK_H, out of the pages of the two CHM.

    python scripts/gen-winapi-table.py <page of the v1-H> <page of the v2-H> <output>

The pages are the `WinApi.htm` of the two releases, the HTML of the CHM: a
table of three columns by DLL -- the letters of the parameters, the type of
the answer of the machine, and the function with its prototype -- under a
heading that names the DLL. The text of the same table is read too, one row
of the table on a line: `| the ahk definition | the type of the machine | the
prototype |`, under a heading that names the DLL.

The output is the table the `WinApi` of the tree reads (a block begins with
the DLL its functions are in, a line that begins with `@`):

    @advapi32.dll
    AbortSystemShutdown	si

The letters are the ones of the page, and they are checked here: every
letter is one of the mini-language of `DynaCall` (`i6` is one type and not
two letters, so a row that has one is read like every other), the `u` is a
prefix and not a type, the count of the parameters of a row is the count of
the prototype (a prototype that is `(void)` has none, and a variadic one is
not counted), and a name is written once in a DLL. The two pages are
compared, and the table is not written when they differ: the difference is
decided by hand. The table is not written when a page gives no row at all,
either: an empty table is a mistake, not a table.
"""
import io
import re
import sys
from html import unescape

BASES = ("i6", "i", "s", "a", "w", "h", "c", "f", "d", "t", "v", "x", "y", "z")
ROW = re.compile(r"^[a-z0-9*]+$")
PROTOTYPE = re.compile(r"^\w+\(")
DLL = re.compile(r"^[A-Za-z0-9_]+\.dll$")

# The HTML of the page: a heading that names the DLL, and a row of the table
# (the last cell of a row is not closed on the pages of the CHM).
HTML_TABLE = re.compile(r"(?i)<table\b")
HTML_PIECE = re.compile(r"(?is)<h([1-6])\b[^>]*>(.*?)</h\1>|<tr\b[^>]*>(.*?)</tr>")
HTML_CELL = re.compile(r"(?i)<td\b[^>]*>")
HTML_LINK = re.compile(r"(?is)<a\b[^>]*>(.*?)</a>")
HTML_TAG = re.compile(r"(?s)<[^>]+>")

WRITTEN = """# The table of the `WinApi` of the AHK_H dialects.
#
# A block begins with the DLL its functions are in (`@dll`), and a row is
# the name of a function and the letters of its parameters, the last one
# the type of the answer. The letters are the mini-language of `DynaCall`
# (`crates/ahk/src/h/native.rs` reads them): `i` Int, `s` Str, `a` AStr,
# `w` WStr, `h` Short, `c` Char, `f` Float, `d` Double, `t` PTR, `i6`
# Int64, `u` the prefix of the unsigned, `y` Short, `z` UShort.
#
# The table is the one the page `WinApi` of the two CHM documents, read
# out of them by `scripts/gen-winapi-table.py`: the two pages agree on
# every row ({0} rows in {1} DLLs). The prototypes beside the letters on
# the page are not copied -- they are the ones of the SDK of Windows --
# and the table keeps what the marshalling of a call needs: the DLL, the
# name and the types.
#
# A name that a function or a command of the dialect has already (`Send`,
# `Sleep`, ...) is called with an underscore at the end: `Send_`.
"""


def the_tokens(letters):
    """The parameters of a definition, or `None` when a letter is not a type.

    Every token ends at a base type: `u`, `*` and `p` are prefixes of the
    type that follows them.
    """
    tokens, index = [], 0
    while index < len(letters):
        char = letters[index]
        if char in "u*p":
            index += 1
            continue
        for base in BASES:
            if letters.startswith(base, index):
                tokens.append(base)
                index += len(base)
                break
        else:
            return None
    return tokens


def the_count_of_the_prototype(prototype):
    """The count of the parameters of a prototype, and whether it is variadic."""
    _, _, rest = prototype.partition("(")
    rest = rest.rstrip(")").strip()
    if rest == "" or rest.lower() == "void":
        return 0, False
    depth, parts, current = 0, [], ""
    for char in rest:
        if char in "([":
            depth += 1
        elif char in ")]":
            depth -= 1
        if char == "," and depth == 0:
            parts.append(current)
            current = ""
        else:
            current += char
    parts.append(current)
    variadic = any(part.strip() == "..." for part in parts)
    return len([part for part in parts if part.strip() and part.strip() != "..."]), variadic


def the_text_of_the_file(path):
    """The text of a page: UTF-8, and Windows-1252 when it is not UTF-8."""
    raw = io.open(path, "rb").read()
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw.decode("cp1252", errors="replace")


def the_text_of_the_markup(markup):
    """The text of a piece of markup: the tags out, the entities in."""
    return unescape(HTML_TAG.sub("", markup)).strip()


def the_rows_of_the_html(text):
    """The rows of the table of an HTML page: the DLL, the name, the letters
    and the prototype.

    The page has a table by DLL, under a heading that names the DLL. A row
    of it has three cells: the letters of the parameters, the type of the
    answer of the machine, and the function with its prototype (the name of
    the function is the text of the link of the third cell).
    """
    rows, dll = [], ""
    for piece in HTML_PIECE.finditer(text):
        if piece.group(2) is not None:
            heading = the_text_of_the_markup(piece.group(2))
            if DLL.match(heading):
                dll = heading.lower()
            continue
        cells = HTML_CELL.split(piece.group(3))[1:]
        if len(cells) != 3:
            continue
        letters = the_text_of_the_markup(cells[0])
        prototype = the_text_of_the_markup(cells[2])
        if not ROW.match(letters) or not PROTOTYPE.match(prototype):
            continue
        link = HTML_LINK.search(cells[2])
        name = the_text_of_the_markup(link.group(1)) if link else prototype.partition("(")[0]
        rows.append((dll, name, letters, prototype))
    return rows


def the_rows_of_the_text(text):
    """The rows of the table of a text page: the DLL, the name, the letters
    and the prototype.

    A row of the table is one line: `| the letters | the type of the machine
    | the prototype |`, under a heading that names the DLL.
    """
    rows, dll = [], ""
    for line in text.splitlines():
        line = line.strip()
        if DLL.match(line):
            dll = line.lower()
        elif line.startswith("|"):
            cells = [cell.strip() for cell in line.strip("|").split("|")]
            if len(cells) == 3 and ROW.match(cells[0]) and PROTOTYPE.match(cells[2]):
                rows.append((dll, cells[2].partition("(")[0], cells[0], cells[2]))
    return rows


def the_rows_of_the_page(path):
    """The rows of the table of a page: the DLL, the name, the letters and
    the prototype.

    The page is the HTML of the `WinApi.htm` of a CHM, or the text of the
    same table.
    """
    text = the_text_of_the_file(path)
    if HTML_TABLE.search(text):
        return the_rows_of_the_html(text)
    return the_rows_of_the_text(text)


def without_the_twice(rows):
    """The rows without the ones the page writes twice, the same.

    The page repeats a line of the table of the kernel32 verbatim (eleven
    of them): the first one is the row, and the second one adds nothing.
    """
    kept, seen = [], set()
    for row in rows:
        key = (row[0], row[1].lower(), row[2])
        if key in seen:
            continue
        seen.add(key)
        kept.append(row)
    return kept, len(rows) - len(kept)


def the_complaints_of(rows, prototypes, label):
    complaints, seen = [], {}
    for dll, name, letters, _ in rows:
        key = (dll, name.lower())
        if key in seen:
            if seen[key] == letters:
                continue
            complaints.append("{0}: {1} is written twice in {2}, with {3} and with {4}".format(
                label, name, dll, seen[key], letters))
        seen[key] = letters
        tokens = the_tokens(letters)
        if tokens is None:
            complaints.append("{0}: {1} of {2} has a letter that is not a type: {3}".format(label, name, dll, letters))
            continue
        count, variadic = the_count_of_the_prototype(prototypes[key])
        # The last token is the type of the answer.
        if not variadic and len(tokens) - 1 != count:
            complaints.append("{0}: {1} of {2} gives {3} parameters and the prototype has {4}".format(
                label, name, dll, len(tokens) - 1, count))
    return complaints


def main(argv):
    if len(argv) != 4:
        print(__doc__)
        return 2
    rows_of_first = the_rows_of_the_page(argv[1])
    rows_of_second = the_rows_of_the_page(argv[2])
    if not rows_of_first or not rows_of_second:
        print("the page of the v1-H has {0} rows and the page of the v2-H has {1}: the table is not written".format(
            len(rows_of_first), len(rows_of_second)))
        return 1
    first, repeated = without_the_twice(rows_of_first)
    second, _ = without_the_twice(rows_of_second)
    table_of_first = {(dll, name.lower()): letters for dll, name, letters, _ in first}
    table_of_second = {(dll, name.lower()): letters for dll, name, letters, _ in second}
    difference = sorted(
        key for key in set(table_of_first) | set(table_of_second)
        if table_of_first.get(key) != table_of_second.get(key)
    )
    print("rows: {0} in the page of the v1-H ({1} written twice there), {2} in the page of the v2-H, {3} differ".format(
        len(first), repeated, len(second), len(difference)))
    for key in difference[:40]:
        print("  {0}\\{1}: {2} | {3}".format(key[0], key[1], table_of_first.get(key), table_of_second.get(key)))
    prototypes = {(dll, name.lower()): prototype for dll, name, _, prototype in first}
    complaints = the_complaints_of(first, prototypes, "v1-H")
    for complaint in complaints[:40]:
        print("  " + complaint)
    if difference or complaints:
        print("{0} differences and {1} complaints: the table is not written".format(len(difference), len(complaints)))
        return 1
    with io.open(argv[3], "w", encoding="utf-8", newline="\n") as out:
        out.write(WRITTEN.format(len(first), len({dll for dll, _, _, _ in first})))
        dll = ""
        for the_dll, name, letters, _ in first:
            if the_dll != dll:
                dll = the_dll
                out.write("@{0}\n".format(dll))
            out.write("{0}\t{1}\n".format(name, letters))
    print("written: {0} ({1} rows)".format(argv[3], len(first)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
