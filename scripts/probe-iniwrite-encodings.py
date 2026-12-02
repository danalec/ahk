"""The encoding of the file that the IniWrite writes, in the v1 and in the v2.

Every case is a file that is already there, in one encoding, and the
runtime writes a key in it.  The bytes of the file that it leaves are the
answer.
"""

from __future__ import annotations

import os
import subprocess
import tempfile
from pathlib import Path

REPO = Path(r"C:\Users\danalec\Documents\src\ahk")
TREE = REPO / "target" / "release" / "ahk.exe"
V1 = Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"
V2 = Path(r"C:\Users\danalec\Documents\src\ahk-v2-headless\bin\AutoHotkey64.exe")

BODY_V1 = """#Requires AutoHotkey v1.1
IniWrite, NewValue, %A_ScriptDir%\\file.ini, Section1, NewKey
ExitApp
"""

BODY_V2 = """#Requires AutoHotkey v2.0
IniWrite("NewValue", A_ScriptDir "\\file.ini", "Section1", "NewKey")
ExitApp
"""

SEEDS = {
    "the file in ANSI": b"[Section1]\r\nKey1=caf\xe9\r\n",
    "the file in UTF-8": "[Section1]\r\nKey1=caf\u00e9\r\n".encode("utf-8"),
    "the file in UTF-16": "[Section1]\r\nKey1=caf\u00e9\r\n".encode("utf-16"),
    "the file in UTF-16 with the byte order mark": (
        "[Section1]\r\nKey1=caf\u00e9\r\n".encode("utf-16")
    ),
}


def the_shape(raw: bytes) -> str:
    out = []
    for byte in raw:
        if byte == 13:
            out.append("<CR>")
        elif byte == 10:
            out.append("<LF>\\n")
        elif byte < 32:
            out.append("<%02X>" % byte)
        else:
            out.append(chr(byte))
    return "".join(out)


def run(binary: Path, work: Path, body: str, extra: list[str], seed: bytes) -> str:
    ini = work / "file.ini"
    ini.write_bytes(seed)
    script = work / "case.ahk"
    script.write_bytes(body.replace("\n", "\r\n").encode("utf-8"))
    process = subprocess.Popen(
        [str(binary)] + extra + [str(script)], cwd=str(work),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        out, _ = process.communicate(timeout=20)
    except subprocess.TimeoutExpired:
        process.kill()
        out, _ = process.communicate()
    answer = the_shape(ini.read_bytes()[:90])
    if out.strip():
        answer += " | " + out.strip().replace("\r\n", " ")[:80]
    return answer


with tempfile.TemporaryDirectory() as folder:
    work = Path(folder)
    for label, seed in SEEDS.items():
        print("--- %s" % label)
        print("    the official v1: %s" % run(V1, work, BODY_V1, ["/ErrorStdOut"], seed))
        print("    the v2:          %s" % run(V2, work, BODY_V2, [], seed))
        print("    the tree (v1):   %s" % run(TREE, work, BODY_V1, [], seed))
        print("    the tree (v2):   %s" % run(TREE, work, BODY_V2, [], seed))
