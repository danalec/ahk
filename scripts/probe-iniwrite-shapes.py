"""The IniWrite of the v1 in several shapes of file.

Every shape is written by the probe, the runtime does one IniWrite, and the
bytes of the file that it leaves are printed.
"""

from __future__ import annotations

import os
import subprocess
import tempfile
from pathlib import Path

REPO = Path(r"C:\Users\danalec\Documents\src\ahk")
TREE = REPO / "target" / "release" / "ahk.exe"
V1 = Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"
AHKH = REPO / "target" / "tmp" / "ahkh" / "x64w" / "AutoHotkey.exe"

SHAPES = [
    ("two sections and a blank line between them",
     "[Section1]\r\nKey1=Value1\r\n\r\n[Section2]\r\nKey2=Value2\r\n",
     "Section1"),
    ("the header of the section with quotes",
     '"[Section1]"\r\nKey1=Value1\r\n\r\n[Section2]\r\nKey2=Value2\r\n',
     "Section1"),
    ("the lines of the file with LF only",
     "[Section1]\nKey1=Value1\n\n[Section2]\nKey2=Value2\n",
     "Section1"),
    ("the section that does not exist",
     "[Section1]\r\nKey1=Value1\r\n\r\n[Section2]\r\nKey2=Value2\r\n",
     "Section3"),
    ("the value of the key with quotes",
     "[Section1]\r\nKey1=\"Value1\"\r\n\r\n[Section2]\r\nKey2=Value2\r\n",
     "Section1"),
    ("the section that ends with empty lines",
     "[Section1]\r\nKey1=Value1\r\n\r\n\r\n[Section2]\r\nKey2=Value2\r\n",
     "Section1"),
    ("the file with no section at all",
     "Key1=Value1\r\n",
     "Section1"),
]

BODY = """#Requires AutoHotkey v1.1
IniWrite, NewValue, %A_ScriptDir%\\file.ini, %SECTION%, NewKey
ExitApp
"""


def the_shape(text: str) -> str:
    out = []
    for character in text:
        if character == "\r":
            out.append("<CR>")
        elif character == "\n":
            out.append("<LF>\\n")
        else:
            out.append(character)
    return "".join(out)


def run(binary: Path, work: Path, extra: list[str], seed: str, section: str) -> str:
    ini = work / "file.ini"
    ini.write_bytes(seed.encode("utf-8"))
    script = work / "case.ahk"
    script.write_bytes(BODY.replace("%SECTION%", section).replace("\n", "\r\n").encode("utf-8"))
    process = subprocess.Popen(
        [str(binary)] + extra + [str(script)], cwd=str(work),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        out, _ = process.communicate(timeout=20)
    except subprocess.TimeoutExpired:
        process.kill()
        out, _ = process.communicate()
    # Only the file is compared: the tree writes its report in the standard
    # output, and the official writes nothing there.
    return the_shape(ini.read_bytes().decode("utf-8", errors="replace"))


with tempfile.TemporaryDirectory() as folder:
    work = Path(folder)
    for label, seed, section in SHAPES:
        answers = {}
        for name, binary, extra in (
            ("the official v1", V1, ["/ErrorStdOut"]),
            ("the AHK-H", AHKH, ["/ErrorStdOut"]),
            ("the tree", TREE, []),
        ):
            answers[name] = run(binary, work, extra, seed, section)
        same = answers["the official v1"] == answers["the AHK-H"] == answers["the tree"]
        print("--- %s" % label)
        print("    the official: %s" % answers["the official v1"])
        print("    the AHK-H:    %s" % answers["the AHK-H"])
        print("    the tree:     %s" % answers["the tree"])
        print("    the verdict:  %s" % ("the same" if same else "DIFFERENT"))
