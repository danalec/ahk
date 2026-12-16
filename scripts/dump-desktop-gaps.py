"""The capabilities that a backend does not have, as a table.

    python scripts/dump-desktop-gaps.py [backend ...]

The `Desktop` trait of the `ahk` crate is the sum of the capability traits,
and every method of them has a body that refuses with the reason: a
backend that does not implement a method inherits the refusal, and the
name is in the refusal of the tree.

The dump answers, for each backend, the names that it does not
implement -- the capabilities that the machine of that backend does not
have. It is the measurement of the parity: the AHK_X11 does on Linux the
names of this list.

Two things decide what is a gap:

* The body of the method in the trait has to **refuse**. A method whose
  body answers is the same for every backend -- the state of a joystick
  that the tree does not read is the empty text, and the timer of the
  script is not taken over by anybody -- and it is not a gap of anybody.
* The backend has to **not implement** the method. A backend that writes
  its methods in a macro hides them from the reader of the file, and the
  methods of the macro are the methods of the `impl` that invokes it.

The backends are the ones of `ahk-box`:

| The name | The backend |
|---|---|
| `lab` | the Linux desktop of the box (`LabDesktop`) |
| `x11` | the X11 backend (`X11Desktop`) |
| `windows` | the Windows backend (`WindowsDesktop`) |

"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

TRAITS = ROOT / "crates/ahk/src/desktop/mod.rs"

# The backends and the files that carry their implementations. The Linux
# desktop of the box is spread over three files, and the X11 backend is
# one.
BACKENDS = {
    "lab": [
        ROOT / "crates/ahk-box/src/desktop.rs",
        ROOT / "crates/ahk-box/src/files.rs",
        ROOT / "crates/ahk-box/src/pictures.rs",
    ],
    "x11": [ROOT / "crates/ahk-box/src/x11.rs"],
    "windows": sorted((ROOT / "crates/ahk-box/src/windows").rglob("*.rs")),
}


def the_body_of(text, start):
    """The text of the braces that open at `start`."""
    depth = 1
    index = start
    while index < len(text) and depth:
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
        index += 1
    return text[start:index]


def the_traits_of(text):
    """The name of every trait of the file, and the body of it."""
    for match in re.finditer(r"pub trait (\w+)(?::[^{]+)?\s*\{", text):
        yield match.group(1), the_body_of(text, match.end())


def the_methods_of(body):
    """The methods of a trait body, whether each one has a body, whether
    the body refuses, and whether the body answers that the machine does
    not say.

    The methods that have no body are the ones that every backend has to
    have: they are not a gap of anybody. The methods whose body refuses
    are the capabilities that a backend has to have: the backend that does
    not implement one inherits the refusal of the trait, and the machine
    of that backend does not have the capability.

    The methods that answer `Ok(None)` are the ones of a machine that does
    not say: the answer of the trait for them is the empty one, and the
    backend that carries one says in its notes why the machine does not
    know.
    """
    for match in re.finditer(r"(?m)^    fn ([a-z_0-9]+)\(", body):
        index = body.index("(", match.start())
        depth = 0
        while index < len(body):
            if body[index] == "(":
                depth += 1
            elif body[index] == ")":
                depth -= 1
                if depth == 0:
                    break
            index += 1
        tail = body[index + 1 : index + 200]
        stop = len(tail)
        for mark in ("{", ";"):
            where = tail.find(mark)
            if where != -1:
                stop = min(stop, where)
        has_body = tail[:stop].strip() != ""
        refuses = False
        silent = False
        if has_body:
            # The body of the method starts at the brace that opens it.
            start = index + 1 + tail.find("{")
            inner = the_body_of(body, start + 1).strip()
            refuses = inner.startswith("Err(")
            # The answer of a machine that does not say is the empty one:
            # the method answers `Ok(None)` and the script is told that the
            # machine does not know. A method that answers a value as well
            # is not one of them: the empty one is its fallback, and not
            # its answer. The method that answers only the empty one has a
            # single answer in its body.
            answers = inner.count("Ok(")
            silent = not refuses and answers == 1 and "Ok(None)" in inner
        yield match.group(1), has_body, refuses, silent


def the_aliases_of(text):
    """The aliases of the traits that a file imports.

    A backend that has a type of the same name as a trait imports the
    trait under another name (`use ahk::desktop::Windows as
    WindowsCapability`), and the impl block carries the alias. The name of
    the trait is the name that the import renames. The import is often
    a block of many lines, so the alias is looked for inside the whole
    statement and not only in its first line.
    """
    aliases = {}
    for statement in re.finditer(r"(?ms)^\s*use\s+[^;]*;", text):
        for match in re.finditer(r"(\w+)\s+as\s+(\w+)", statement.group(0)):
            aliases[match.group(2)] = match.group(1)
    return aliases


def the_macros_of(text):
    """The methods that each `macro_rules!` of the file carries.

    A backend that writes its methods in a macro hides them from the
    reader of the file: the methods of the macro are the methods of the
    `impl` that invokes it. The methods of the macro are one level deeper
    than the methods of the `impl`, and the reader looks for them there.
    """
    found = {}
    for match in re.finditer(r"macro_rules!\s+(\w+)\s*\{", text):
        body = the_body_of(text, match.end())
        found[match.group(1)] = set(re.findall(r"(?m)^        fn ([a-z_0-9]+)\(", body))
    return found


def the_impls_of(text, macros):
    """The methods that each `impl Trait for Type` block carries, the ones
    whose body refuses, and the ones whose body answers that the machine
    does not say.

    The methods that refuse are the ones where the backend says that the
    machine does not have the capability, with the reason of it. They are
    not the same as the methods that the backend does not implement: the
    script gets a refusal with the reason of the machine in one case and
    the generic refusal of the trait in the other.
    """
    found = {}
    refusing = {}
    silent = {}
    aliases = the_aliases_of(text)
    # The trait of the impl is a path (`ahk::desktop::Windows`), and the
    # name of it is the last piece of the path.
    for match in re.finditer(
        r"impl(?:<[^>]*>)?\s+([\w:]+)\s+for\s+([\w:]+)[^{]*\{", text
    ):
        trait = match.group(1).split("::")[-1]
        trait = aliases.get(trait, trait)
        body = the_body_of(text, match.end())
        names = set(re.findall(r"(?m)^    fn ([a-z_0-9]+)\(", body))
        # The macro that the impl invokes carries the methods that the
        # impl does not write itself. The macro may live in another file
        # of the backend, and the table of them is the one of the backend.
        for invocation in re.findall(r"(\w+)!\s*\(\s*\)\s*;", body):
            names |= macros.get(invocation, set())
        found.setdefault(trait, set()).update(names)
        for method, has_body, says_no, does_not_say in the_methods_of(body):
            if has_body and says_no:
                refusing.setdefault(trait, set()).add(method)
            if has_body and does_not_say:
                silent.setdefault(trait, set()).add(method)
    return found, refusing, silent


def the_impls_of_the_backend(files):
    """The methods that the backend carries, over all of its files, the
    ones whose body refuses, and the ones whose body answers that the
    machine does not say."""
    found = {}
    refusing = {}
    silent = {}
    macros = {}
    texts = [file.read_text(encoding="utf-8") for file in files]
    for text in texts:
        macros.update(the_macros_of(text))
    for text in texts:
        methods, says_no, does_not_say = the_impls_of(text, macros)
        for trait, names in methods.items():
            found.setdefault(trait, set()).update(names)
        for trait, names in says_no.items():
            refusing.setdefault(trait, set()).update(names)
        for trait, names in does_not_say.items():
            silent.setdefault(trait, set()).update(names)
    return found, refusing, silent


def main():
    args = sys.argv[1:]
    check = False
    if "--check" in args:
        check = True
        args = [arg for arg in args if arg != "--check"]
    wanted = args or list(BACKENDS)
    traits = dict(the_traits_of(TRAITS.read_text(encoding="utf-8")))
    backends = {}
    refusals = {}
    silences = {}
    for name in wanted:
        if name in BACKENDS:
            methods, says_no, does_not_say = the_impls_of_the_backend(BACKENDS[name])
            backends[name] = methods
            refusals[name] = says_no
            silences[name] = does_not_say
    unknown = [name for name in wanted if name not in BACKENDS]
    for name in unknown:
        print("unknown backend: %s" % name)
        print("the ones that are: %s" % ", ".join(sorted(BACKENDS)))
        return 2

    total = 0
    per_backend = {name: 0 for name in wanted}
    # The capabilities that the machine of the backend does not have, and
    # that the backend says with the reason of it.
    with_the_reason = {name: [] for name in wanted}
    # The capabilities that the machine of the backend does not say, and
    # that the backend answers with the empty answer of the trait.
    does_not_say = {name: [] for name in wanted}
    for trait in sorted(traits):
        methods = list(the_methods_of(traits[trait]))
        # The methods that have no body are the ones that every backend
        # has to have: they are not a gap of anybody.
        required = [name for name, has_body, _, _ in methods if not has_body]
        gaps = {}
        for name in wanted:
            implemented = backends[name].get(trait, set())
            missing = [
                method
                for method, has_body, refuses, _ in methods
                if has_body and refuses and method not in implemented
            ]
            if missing:
                gaps[name] = missing
            # The methods that the backend implements and that refuse: the
            # machine of the backend does not have the capability, and the
            # script is told why.
            for method, has_body, refuses, _ in methods:
                if not has_body or not refuses or method not in implemented:
                    continue
                if method in refusals[name].get(trait, set()):
                    with_the_reason[name].append(method)
            # The methods that the trait refuses by default and that the
            # backend answers with the empty one: the machine does not say,
            # and the backend says why in its notes.
            for method, has_body, refuses, _ in methods:
                if not has_body or not refuses or method not in implemented:
                    continue
                if method in silences[name].get(trait, set()):
                    does_not_say[name].append(method)
        if not gaps:
            continue
        print("=== %s (%d methods)" % (trait, len(methods)))
        for name in wanted:
            missing = gaps.get(name)
            if not missing:
                continue
            total += len(missing)
            per_backend[name] += len(missing)
            print("    %-8s %2d missing: %s" % (name, len(missing), ", ".join(missing)))
        if required:
            print("    (every backend has these: %s)" % ", ".join(required))
        print()
    print("the sum of the gaps: %d" % total)
    for name in wanted:
        print("    %-8s %d gaps" % (name, per_backend[name]))
        if with_the_reason[name]:
            print(
                "    %-8s the machine does not have them either, and the backend says why: %s"
                % (name, ", ".join(sorted(with_the_reason[name])))
            )
        if does_not_say[name]:
            print(
                "    %-8s the machine does not say, and the backend answers with the empty one: %s"
                % (name, ", ".join(sorted(does_not_say[name])))
            )
    if check and total > 0:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
