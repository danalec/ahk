"""The characters of the edge of a RegEx, measured on the binaries and on the tree.

    python scripts/measure-the-characters-of-the-edge.py

The v2.0.32 refused the characters whose ordinal value is between 0xFC00
and 0xFFFF when they are at the start or at the end of a pattern or of a
haystack, and the v2.0.33 fixed it -- the fix is the one that the
changelog of the v2.0.33 names ("[broken by v2.0.32]").

The probe asks the three engines the same questions: the binary of the
v2.0.32, the binary of the v2.0.33 and the tree. The tree is UTF-8 and
has no surrogate, so the question is not the one of the crash of the
v2.0.32 -- it is whether the tree reads the characters of the edge the
way the v2.0.33 reads them.

Every script writes one line, and the lines of the three engines are put
side by side. The answer of the tree is the `output` of its report.

"""

import json
import os
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent

THE_TREE = ROOT / "target/release/ahk.exe"
# The v2.0.32: the release that refused the characters of the edge. The
# headless build is the v2.0.33 now, so the older of the two is the
# release binary.
THE_OLD = pathlib.Path(os.environ.get("TEMP", tempfile.gettempdir()))
THE_OLD = THE_OLD / "ahk-v2-measure-2.0.32" / "AutoHotkey64.exe"
THE_NEW = pathlib.Path(os.environ.get("TEMP", tempfile.gettempdir()))
THE_NEW = THE_NEW / "ahk-v2-measure-2.0.33" / "AutoHotkey64.exe"

# The characters of the edge: the first of the range and the last of it.
THE_CHARACTERS = (0xFC00, 0xFFFF)

# The cases: the name of the case, the haystack, and the pattern.
def the_cases():
    for code in THE_CHARACTERS:
        character = "Chr(0x%X)" % code
        yield (
            "the haystack begins with it",
            '%s "abc"' % character,
            '"a"',
        )
        yield (
            "the haystack ends with it",
            '"abc" %s' % character,
            '"c"',
        )
        yield (
            "the haystack has it in the middle",
            '"a" %s "b"' % character,
            character,
        )
        yield (
            "the pattern is it",
            '"x"',
            character,
        )
        yield (
            "the pattern begins with it",
            '"x"',
            '%s "b"' % character,
        )
        yield (
            "the pattern ends with it",
            '"x"',
            '"b" %s' % character,
        )
        yield (
            "the pattern has it in the middle",
            '"x"',
            '"b" %s "c"' % character,
        )


def the_script(haystack, pattern):
    """The script of a case: the probe, and the answer of it."""
    return (
        '#ErrorStdOut\n'
        '#Warn All, StdOut\n'
        'try {\n'
        '    if RegExMatch(%s, %s)\n'
        '        FileAppend("found", "*")\n'
        '    else\n'
        '        FileAppend("none", "*")\n'
        '} catch as e {\n'
        '    FileAppend("error: " e.Message, "*")\n'
        '}\n' % (haystack, pattern)
    )


def the_answer_of_the_real(binary, script, directory):
    """The answer of a binary of the upstream: what it writes."""
    if not binary.is_file():
        return None
    path = directory / "the_case.ahk"
    path.write_text(script, encoding="utf-8")
    try:
        done = subprocess.run(
            [str(binary), "/ErrorStdOut", str(path)],
            capture_output=True,
            text=True,
            timeout=30,
            cwd=str(directory),
        )
    except subprocess.TimeoutExpired:
        return "<timeout>"
    answer = (done.stdout or "").strip()
    if not answer:
        answer = (done.stderr or "").strip()
    return answer


def the_answer_of_the_tree(script, directory):
    """The answer of the tree: the `output` of its report."""
    path = directory / "the_case.ahk"
    path.write_text(script, encoding="utf-8")
    done = subprocess.run(
        [str(THE_TREE), str(path)],
        capture_output=True,
        text=True,
        timeout=60,
        cwd=str(directory),
    )
    try:
        report = json.loads(done.stdout)
    except json.JSONDecodeError:
        return "<no report>"
    if report.get("ok") is False:
        return "error: " + str(report.get("error"))
    return "".join(report.get("output") or [])


def main():
    if not THE_TREE.is_file():
        print("the tree is not built: cargo build --release -p ahk-cli")
        return 2
    directory = pathlib.Path(tempfile.mkdtemp(prefix="ahk-edge-"))
    print("%-34s %-16s %-16s %-16s" % ("the case", "v2.0.32", "v2.0.33", "the tree"))
    print("-" * 84)
    wrong = 0
    for name, haystack, pattern in the_cases():
        script = the_script(haystack, pattern)
        old = the_answer_of_the_real(THE_OLD, script, directory)
        new = the_answer_of_the_real(THE_NEW, script, directory)
        tree = the_answer_of_the_tree(script, directory)
        print("%-34s %-16s %-16s %-16s" % (name, old, new, tree))
        if new != tree:
            wrong += 1
    print()
    print("the cases where the tree is not the v2.0.33: %d" % wrong)
    return 0


if __name__ == "__main__":
    sys.exit(main())
