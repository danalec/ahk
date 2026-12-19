#!/usr/bin/env python3
"""Headless Official-Oracle Differential Gate (Zero Desktop Dependencies).

Runs directly against official AutoHotkey v1.1.37.02 (`AutoHotkeyU64.exe`) and
v2.0.34/v2.0.33 (`AutoHotkey64.exe`) plus the compiled Rust `ahk` binary
without requiring `probe_through_the_launcher.py` or `ahk-mcp`. Designed for
both local WSL/Windows runs and GitHub Actions `windows-2022` CI.

Suites:
  - `v2`:    All cases in `scripts/differential/cases/*.ahk` (v2 oracle vs Rust `v2`)
  - `cross`: Headless v1 + v2 cross-dialect parity & isolation probes

Exit codes:
  0: All cases matched with 0 errors.
  1: One or more mismatches or execution errors.
  2: Missing binary / invalid configuration.
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
CASES_DIR = REPO_ROOT / "scripts" / "differential" / "cases"

WARNING_BLOCK = re.compile(
    r"(?m)^[^\n]*\(\d+\) : ==> Warning:[^\n]*(?:\n[ \t]+Specifically:[^\n]*)?\n?"
)
RUST_WARNING_ELEMENT = re.compile(r"^\(\d+\) : ==> Warning:")
REAL_ERROR_PREFIX = re.compile(r"(?m)^[^\n]*\(\d+\) : ==> ")


@dataclass(frozen=True)
class CrossProbe:
    name: str
    dialect: str  # "v1" or "v2"
    script: str


def is_wsl_targeting_exe(exe: Path) -> bool:
    return os.name != "nt" and exe.name.lower().endswith(".exe")


def to_win_path(path: Path | str) -> str:
    raw = str(path)
    m = re.match(r"^/mnt/([a-zA-Z])/(.*)$", raw)
    if m:
        drive = m.group(1).upper()
        rest = m.group(2).replace("/", "\\")
        return f"{drive}:\\{rest}"
    if raw.startswith("/"):
        try:
            out = subprocess.check_output(["wslpath", "-w", raw], text=True).strip()
            if out:
                return out
        except OSError:
            pass
    return raw


def _win_temp_root() -> Path:
    if os.name == "nt":
        return Path(tempfile.gettempdir())
    win_local = Path("/mnt/c/Users") / os.environ.get("USER", "danalec") / "AppData" / "Local" / "Temp"
    if win_local.is_dir():
        return win_local
    danalec_tmp = Path("/mnt/c/Users/danalec/AppData/Local/Temp")
    if danalec_tmp.is_dir():
        return danalec_tmp
    return Path(tempfile.gettempdir())


def _kill_tree(proc: subprocess.Popen[bytes]) -> None:
    if os.name == "nt":
        try:
            subprocess.run(
                ["taskkill", "/F", "/T", "/PID", str(proc.pid)],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                check=False,
            )
        except OSError:
            pass
    else:
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
        except OSError:
            pass
    try:
        proc.kill()
    except OSError:
        pass


def _run_proc(
    argv: list[str], cwd: Path, timeout: int, extra_env: dict[str, str] | None = None
) -> tuple[bool, int | None, str, str]:
    env = os.environ.copy()
    if extra_env:
        env.update(extra_env)
    proc = subprocess.Popen(
        argv,
        cwd=str(cwd),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=env,
        creationflags=getattr(subprocess, "CREATE_NEW_PROCESS_GROUP", 0) if os.name == "nt" else 0,
        start_new_session=os.name != "nt",
    )
    timed_out = False
    try:
        out_b, err_b = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        timed_out = True
        _kill_tree(proc)
        try:
            out_b, err_b = proc.communicate(timeout=5)
        except subprocess.TimeoutExpired:
            out_b, err_b = b"", b""
    return (
        timed_out,
        proc.returncode,
        out_b.decode("utf-8", "replace"),
        err_b.decode("utf-8", "replace"),
    )


def _path_variants(p: Path) -> list[str]:
    out = [str(p)]
    try:
        out.append(str(p.resolve()))
    except OSError:
        pass
    return out


def _normalize_paths(text: str, script_refs: list[str], cwd: Path, root: Path) -> str:
    if not text:
        return text
    replacements = [(s, "<script>") for s in script_refs if s]
    for p in _path_variants(cwd):
        replacements.extend([(p, "<cwd>"), (to_win_path(Path(p)), "<cwd>")])
    for p in _path_variants(root):
        replacements.extend([(p, "<root>"), (to_win_path(Path(p)), "<root>")])
    for needle, tag in replacements:
        if needle:
            text = text.replace(needle, tag)
    return text


def _official_answer(
    exe: Path,
    dialect: str,
    script_path: Path,
    cwd: Path,
    timeout: int,
    extra_env: dict[str, str] | None = None,
) -> str:
    arg_script = to_win_path(script_path) if is_wsl_targeting_exe(exe) else str(script_path)
    flag = "/ErrorStdOut" if dialect == "v1" else "/ErrorStdOut=UTF-8"
    timed_out, rc, stdout, stderr = _run_proc([str(exe), flag, arg_script], cwd, timeout, extra_env)
    if timed_out:
        return "TIMEOUT(killed)"
    if rc is not None and rc not in (0, 1, 2):
        return f"CRASH(exit={rc})"
    refs = [s for p in _path_variants(script_path) for s in (p, to_win_path(Path(p)))]
    out = WARNING_BLOCK.sub("", stdout.replace("\r\n", "\n"))
    out = _normalize_paths(out, refs, cwd, REPO_ROOT).rstrip("\r\n")
    err = _normalize_paths(stderr.replace("\r\n", "\n"), refs, cwd, REPO_ROOT).rstrip("\r\n")
    err = REAL_ERROR_PREFIX.sub("", err)
    if out:
        return f"{out}\nSTDERR:{err}" if err else out
    if err:
        return f"STDERR:{err}"
    return ""


def _rust_answer(
    rust_exe: Path,
    dialect: str,
    script_path: Path,
    cwd: Path,
    timeout: int,
    extra_env: dict[str, str] | None = None,
) -> str:
    import json

    arg_script = to_win_path(script_path) if is_wsl_targeting_exe(rust_exe) else str(script_path)
    cmd = [
        str(rust_exe),
        f"--dialect={dialect}",
        "--headless",
        "--timeout",
        str(timeout),
        arg_script,
    ]
    timed_out, rc, stdout, stderr = _run_proc(cmd, cwd, timeout + 5, extra_env)
    if timed_out:
        return "TIMEOUT(killed)"
    if rc is not None and rc not in (0, 1, 2):
        return f"CRASH(exit={rc})"
    raw = stdout.strip()
    refs = [s for p in _path_variants(script_path) for s in (p, to_win_path(Path(p)))]
    if not raw:
        err = _normalize_paths(stderr, refs, cwd, REPO_ROOT).strip()
        return f"STDERR:{err}" if err else "NO-REPORT"
    try:
        report = json.loads(raw)
    except json.JSONDecodeError:
        return f"BAD-JSON:{raw[:300]}"
    parts = []
    for elem in report.get("output") or []:
        text = str(elem)
        if RUST_WARNING_ELEMENT.match(text):
            continue
        parts.append(text)
    answer = WARNING_BLOCK.sub("", "".join(parts).replace("\r\n", "\n"))
    answer = _normalize_paths(answer, refs, cwd, REPO_ROOT).rstrip("\r\n")
    if answer:
        return answer
    err = report.get("error")
    if err:
        return "ERROR:" + _normalize_paths(str(err).replace("\r\n", "\n"), refs, cwd, REPO_ROOT).strip()
    return ""


def _compare_key(answer: str) -> str:
    return re.sub(r"^(STDERR:|ERROR:)", "", answer)


def _v1_wrap(body: str, defs: str = "") -> str:
    indented = "\n".join("    " + ln for ln in body.strip().splitlines())
    defs_block = f"\n{defs.strip()}\n" if defs.strip() else "\n"
    return (
        "#NoEnv\n"
        "#ErrorStdOut\n"
        "_Emit(s) {\n"
        "    FileAppend, % s . \"`n\", *, UTF-8\n"
        "}\n"
        "try {\n"
        f"{indented}\n"
        "} catch e {\n"
        "    _Emit(\"UNCAUGHT|\" . e.Message)\n"
        "}\n"
        "ExitApp\n"
        f"{defs_block}"
    )


def _v2_wrap(body: str) -> str:
    return (
        "#ErrorStdOut\n"
        "#Warn All, StdOut\n"
        "OnError(_CiBackstop)\n"
        "_CiBackstop(e, mode) {\n"
        "    FileAppend(\"UNCAUGHT|\" . Type(e) . \"|\" . e.Message . \"`n\", \"*\", \"UTF-8\")\n"
        "    return 1\n"
        "}\n"
        "_Emit(s) {\n"
        "    FileAppend(String(s) . \"`n\", \"*\", \"UTF-8\")\n"
        "}\n"
        f"{body.strip()}\n"
    )


def cross_probes() -> list[CrossProbe]:
    probes: list[CrossProbe] = []

    def add(name: str, dialect: str, body: str, defs: str = "", raw: bool = False) -> None:
        src = body if raw else (_v1_wrap(body, defs) if dialect == "v1" else _v2_wrap(body))
        probes.append(CrossProbe(name=name, dialect=dialect, script=src))

    # 1. RegExMatch / RegExReplace negative/zero StartingPos
    add(
        "regex_starting_pos",
        "v1",
        """
p1 := RegExMatch("abc", ".", m1, -1)
p2 := RegExMatch("abc", ".", m2, 0)
s1 := RegExReplace("abc", ".", "X", , , -1)
s2 := RegExReplace("abc", ".", "X", , , 0)
_Emit(p1 . "|" . m1 . "|" . p2 . "|" . m2 . "|" . s1 . "|" . s2)
""",
    )
    add(
        "regex_starting_pos",
        "v2",
        """
a := RegExMatch("abc", ".", &o, -3)
s := a . ":" . o[0]
b := RegExMatch("abc", ".", &o, -1)
s .= "|" . b . ":" . o[0]
c := RegExMatch("abc", ".", &o, 0)
s .= "|" . c
t := RegExReplace("abc", ".", "X", , , -1)
s .= "|" . t
_Emit(s)
""",
    )

    # 2. SetEnv vs EnvSet in v1
    add(
        "setenv_vs_envset",
        "v1",
        """
SetEnv, MyLocalProbeVar,   hello world  
EnvGet, env_check, MyLocalProbeVar
_Emit("[" . MyLocalProbeVar . "]|[" . env_check . "]")
""",
    )

    # 3. Classes and A_TrayMenu isolation
    add(
        "v2_classes_not_in_v1",
        "v1",
        """
_Emit("[" . Map . "][" . Buffer . "][" . Error . "][" . A_TrayMenu . "]")
""",
    )
    add(
        "v2_classes_and_traymenu",
        "v2",
        """
_Emit(Type(Map) . "|" . Type(Buffer) . "|" . Type(Error) . "|" . Type(A_TrayMenu))
""",
    )

    # 4. ** operator associativity (left in v1 vs right in v2)
    add("power_associativity", "v1", "_Emit(2**3**2 . \"|\" . (-2**2))")
    add("power_associativity", "v2", "_Emit((2**3**2) . \"|\" . (-2**2))")

    # 5. == and numeric vars comparison
    add(
        "eq_and_numeric_vars",
        "v1",
        """
a := "010", b := 10, s1 := "Abc", s2 := "abc"
_Emit((a == b) . "|" . (a = b) . "|" . (s1 == s2) . "|" . (s1 = s2))
""",
    )
    add(
        "eq_and_numeric_vars",
        "v2",
        """
a := "010", b := 10, s1 := "Abc", s2 := "abc"
_Emit((a == b) . "|" . (a = b) . "|" . (s1 == s2) . "|" . (s1 = s2))
""",
    )

    # 6. SetFormat float/hex in v1 vs v2 strictness
    add(
        "setformat_v1",
        "v1",
        """
SetFormat, Float, 0.2
x := 1.0 / 4.0
SetFormat, Integer, Hex
y := 255 + 0
_Emit(x . "|" . y)
""",
    )
    add(
        "float_and_format_v2",
        "v2",
        """
_Emit(Format("{:.2f}|0x{:X}", 1.0 / 4.0, 255))
""",
    )

    # 7. ErrorLevel in v1 vs non-pollution in v2
    add(
        "errorlevel_v1",
        "v1",
        """
ErrorLevel := 77
RegExMatch("abc", "z")
_Emit(ErrorLevel)
""",
    )
    add(
        "errorlevel_not_builtin_v2",
        "v2",
        """
ErrorLevel := 77
RegExMatch("abc", "z")
_Emit(ErrorLevel)
""",
    )

    # 8. Custom _NewEnum + ByRef in v1 For vs __Enum in v2
    add(
        "for_newenum",
        "v1",
        """
out := ""
for k, v in new C()
    out .= k . "=" . v . ";"
_Emit(out)
""",
        defs="""
class C {
    _NewEnum() {
        return new E()
    }
}
class E {
    i := 0
    Next(ByRef k, ByRef v := "") {
        this.i += 1
        if (this.i > 2)
            return false
        k := "k" . this.i
        v := this.i * 10
        return true
    }
}
""",
    )
    add(
        "for_enum",
        "v2",
        """
class C {
    __Enum(n) {
        i := 0
        return (&k, &v := unset) => (++i <= 2 ? (k := "k" . i, v := i * 10, true) : false)
    }
}
out := ""
for k, v in C()
    out .= k . "=" . v . ";"
_Emit(out)
""",
    )

    # 9. VarSetCapacity in v1 vs Buffer / VarSetStrCapacity in v2
    add(
        "varsetcapacity_v1",
        "v1",
        """
c := VarSetCapacity(buf, 8, 0x41)
b0 := NumGet(buf, 0, "UChar")
b7 := NumGet(buf, 7, "UChar")
u := VarSetCapacity(buf, -1)
_Emit((c >= 8) . "|" . b0 . "|" . b7 . "|" . u)
""",
    )
    add(
        "buffer_and_varsetstrcapacity_v2",
        "v2",
        """
buf := Buffer(8, 0x41)
s := "abc"
c := VarSetStrCapacity(&s, 32)
_Emit(buf.Size . "|" . NumGet(buf, 0, "UChar") . "|" . NumGet(buf, 7, "UChar") . "|" . (c >= 32))
""",
    )

    # 10. IsByRef / IsOptional / Func.Bind
    add(
        "func_bind_byref",
        "v1",
        """
x := 5
r1 := F(x)
g := Func("G").Bind("", 9)
_Emit(r1 . "|" . g.Call("hi"))
""",
        defs="""
F(ByRef a, b := 10, c := 20) {
    return IsByRef(a) . ":" . a . ":" . b . ":" . c
}
G(a, b, c := 3) {
    return a . "|" . b . "|" . c
}
""",
    )
    add(
        "func_bind_isbyref_isoptional",
        "v2",
        """
F(&a, b := 10) {
    return a . ":" . b
}
fn := F
_Emit(fn.IsByRef(1) . ":" . fn.IsByRef(2) . ":" . fn.IsOptional(1) . ":" . fn.IsOptional(2) . "|" . fn.Bind(, 99).Call(&z := 4))
""",
    )

    # 11. FileOpen modes, Seek, Pos, ReadLine
    add(
        "fileopen_seek",
        "v1",
        """
EnvGet, tmpdir, AUDIT_TMP
p := tmpdir . "\\v1_file.txt"
f := FileOpen(p, "w", "UTF-8-RAW")
f.Write("ab`ncd")
f.Close()
f := FileOpen(p, "r", "UTF-8-RAW")
l1 := RTrim(f.ReadLine(), "`r`n")
pos := f.Pos
f.Seek(0, 0)
l1b := RTrim(f.ReadLine(), "`r`n")
f.Close()
FileDelete, %p%
_Emit(l1 . "|" . (pos > 0) . "|" . l1b)
""",
    )
    add(
        "fileopen_seek",
        "v2",
        """
p := EnvGet("AUDIT_TMP") . "\\v2_file.txt"
f := FileOpen(p, "w", "UTF-8-RAW")
f.Write("ab`ncd")
f.Close()
f := FileOpen(p, "r", "UTF-8-RAW")
l1 := RTrim(f.ReadLine(), "`r`n")
pos := f.Pos
f.Seek(0, 0)
l1b := RTrim(f.ReadLine(), "`r`n")
f.Close()
FileDelete(p)
_Emit(l1 . "|" . (pos > 0) . "|" . l1b)
""",
    )

    # 12. StrCompare Logical + Error subclassing + HasProp/GetMethod + ObjSetBase (v2)
    add(
        "strcompare_and_oop_v2",
        "v2",
        """
class E1 extends ValueError {
}
class E2 extends Error {
    __New(code, msg) {
        this.code := code
        super.__New(msg, -1, "ex:" . code)
    }
}
b := { x: 10, f: (this, n) => this.y + n }
b.DefineProp("p", { get: (this) => this.y * 2 })
c := { y: 5 }
ObjSetBase(c, b)
a := E1("bad", -1, "ex")
e := E2(404, "missing")
cmp := (StrCompare("02", "2", "Logical") != 0) . ":" . (StrCompare("2", "10", "Logical") < 0)
_Emit(Type(a) . ":" . (a is ValueError) . ":" . (e is Error) . ":" . e.code . ":" . e.Extra . "|" . c.HasProp("x") . ":" . c.HasProp("p") . ":" . c.GetMethod("f").Call(c, 3) . "|" . cmp)
""",
    )

    # 13. try/catch/finally control flow
    add(
        "try_finally",
        "v1",
        """
log := ""
res := T()
_Emit(log . res)
""",
        defs="""
T() {
    global log
    try {
        log .= "try;"
        throw Exception("err", -1)
    } catch e {
        log .= "catch:" . e.Message . ";"
        return "from_catch"
    } finally {
        log .= "finally;"
    }
}
""",
    )
    add(
        "try_finally",
        "v2",
        """
log := ""
T() {
    global log
    try {
        log .= "try;"
        throw ValueError("err")
    } catch ValueError as e {
        log .= "catch:" . e.Message . ";"
        return "from_catch"
    } finally {
        log .= "finally;"
    }
}
res := T()
_Emit(log . res)
""",
    )

    # 14. SubStr / InStr / StrSplit / StrReplace edge offsets
    add(
        "string_edges",
        "v1",
        """
a := SubStr("abcdef", 0) . "|" . SubStr("abcdef", -1) . "|" . InStr("ababa", "ba", false, 0)
b := StrReplace("aaa", "a", "b", cnt, 1)
c := StrSplit("a,b,,c", ",")
_Emit(a . "|" . b . ":" . cnt . "|" . c.Length() . ":" . c[3])
""",
    )
    add(
        "string_edges",
        "v2",
        """
a := SubStr("abcdef", -2) . "|" . SubStr("abcdef", 2, -1) . "|" . InStr("ababa", "ba", , -1)
b := StrReplace("aaa", "a", "b", , &cnt, 1)
c := StrSplit("a,b,,c", ",")
_Emit(a . "|" . b . ":" . cnt . "|" . c.Length . ":" . c[3])
""",
    )

    # 15. Cross-dialect rejections (load-time errors)
    add(
        "v2_directive_rejected_in_v1",
        "v1",
        "#ErrorStdOut\n#DllLoad, kernel32.dll\n",
        raw=True,
    )
    add(
        "v1_legacy_command_rejected_in_v2",
        "v2",
        "#ErrorStdOut\nSetEnv, x, 1\n",
        raw=True,
    )

    # 16. DllCall low address refusal & floor division
    add(
        "dllcall_low_addr_and_floordiv",
        "v1",
        """
r := DllCall("123", "Int")
_Emit(ErrorLevel . "|" . (-7 // 2) . "|" . (7.5 // 2.0))
""",
    )
    add(
        "dllcall_low_addr_and_floordiv",
        "v2",
        """
try {
    DllCall("123", "Int")
    d := "NOERR"
} catch as e {
    d := Type(e)
}
_Emit(d . "|" . (-7 // 2) . "|" . (7.5 // 2.0))
""",
    )

    return probes


def find_binary(
    explicit: str | None, env_key: str, candidates: list[Path], pick_newest: bool = False
) -> Path | None:
    if explicit:
        p = Path(explicit).resolve()
        return p if p.is_file() else None
    env_val = os.environ.get(env_key)
    if env_val:
        p = Path(env_val).resolve()
        if p.is_file():
            return p
    existing = [c.resolve() for c in candidates if c.is_file()]
    if not existing:
        return None
    if pick_newest:
        return max(existing, key=lambda p: p.stat().st_mtime)
    return existing[0]


def _run_case_pair(
    case_id: str,
    dialect: str,
    script_src: str,
    oracle_exe: Path,
    rust_exe: Path,
    tmp_root: Path,
    timeout: int,
    encoding: str,
) -> tuple[str, str, str, str]:
    case_dir = tmp_root / case_id
    case_dir.mkdir(parents=True, exist_ok=True)
    script_path = case_dir / "case.ahk"
    script_path.write_text(script_src, encoding=encoding)
    audit_tmp = case_dir / "audit_tmp"
    audit_tmp.mkdir(exist_ok=True)
    extra_env = {
        "AUDIT_TMP": to_win_path(audit_tmp)
        if (is_wsl_targeting_exe(oracle_exe) or is_wsl_targeting_exe(rust_exe))
        else str(audit_tmp)
    }

    if 'EnvGet("AUDIT_TMP")' in script_src and dialect == "v2":
        win_dir = extra_env["AUDIT_TMP"].replace('"', '""')
        patched = re.sub(
            r"(?m)^(#Warn[^\n]*\n)",
            lambda m: f'{m.group(1)}EnvSet("AUDIT_TMP", "{win_dir}")\n',
            script_src,
            count=1,
        )
        script_path.write_text(patched, encoding=encoding)

    oracle_ans = _official_answer(oracle_exe, dialect, script_path, case_dir, timeout, extra_env)
    rust_ans = _rust_answer(rust_exe, dialect, script_path, case_dir, timeout, extra_env)
    return case_id, dialect, oracle_ans, rust_ans


def main() -> int:
    parser = argparse.ArgumentParser(description="Headless official-oracle differential CI gate.")
    parser.add_argument("--v1", default=None, help="Path to official AutoHotkeyU64.exe (v1.1.37.02)")
    parser.add_argument("--v2", default=None, help="Path to official AutoHotkey64.exe (v2.0.34/v2.0.33)")
    parser.add_argument("--rust", default=None, help="Path to compiled Rust ahk binary")
    parser.add_argument("--suite", choices=("all", "v2", "cross"), default="all")
    parser.add_argument("--timeout", type=int, default=15)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument(
        "--allow-v2-patch-diff",
        action="store_true",
        help="Allow v2_cases/mi08_version 2.0.33 vs 2.0.34 patch difference on older local oracle.",
    )
    args = parser.parse_args()

    v1_exe = find_binary(
        args.v1,
        "AHK_V1",
        [
            REPO_ROOT.parent / "ahk-mcp" / "oracles" / "v1" / "AutoHotkeyU64.exe",
            Path("/mnt/c/Program Files/AutoHotkey/v1.1.37.02/AutoHotkeyU64.exe"),
        ],
    )
    v2_exe = find_binary(
        args.v2,
        "AHK_V2",
        [
            REPO_ROOT.parent / "ahk-mcp" / "oracles" / "v2" / "AutoHotkey64.exe",
        ],
    )
    rust_exe = find_binary(
        args.rust,
        "AHK_RUST",
        [
            REPO_ROOT / "target" / "release" / "ahk.exe",
            REPO_ROOT / "target" / "debug" / "ahk.exe",
            REPO_ROOT / "target" / "release" / "ahk",
            REPO_ROOT / "target" / "debug" / "ahk",
        ],
        pick_newest=True,
    )

    if rust_exe is None:
        print("ERROR: Rust ahk binary not found; pass --rust or build ahk-cli.", file=sys.stderr)
        return 2
    if v2_exe is None:
        print("ERROR: Official v2 binary not found; pass --v2 or set AHK_V2.", file=sys.stderr)
        return 2
    if args.suite in ("all", "cross") and v1_exe is None:
        print("ERROR: Official v1 binary not found; pass --v1 or set AHK_V1.", file=sys.stderr)
        return 2

    tasks: list[tuple[str, str, str, Path, str]] = []
    if args.suite in ("all", "v2"):
        for p in sorted(CASES_DIR.glob("*.ahk")):
            src = p.read_text(encoding="utf-8", errors="replace")
            tasks.append((f"v2_cases/{p.stem}", "v2", src, v2_exe, "utf-8"))

    if args.suite in ("all", "cross"):
        assert v1_exe is not None
        for probe in cross_probes():
            oracle = v1_exe if probe.dialect == "v1" else v2_exe
            enc = "utf-8-sig" if probe.dialect == "v1" else "utf-8"
            tasks.append((f"cross/{probe.dialect}/{probe.name}", probe.dialect, probe.script, oracle, enc))

    print(
        f"ci_oracle_gate: running {len(tasks)} cases "
        f"(rust={rust_exe}, v2={v2_exe}, v1={v1_exe})..."
    )

    started = time.monotonic()
    mismatches: list[tuple[str, str, str]] = []
    errors: list[tuple[str, str, str]] = []

    tmp_dir = tempfile.mkdtemp(prefix="ahk_ci_oracle_", dir=_win_temp_root())
    try:
        tmp_root = Path(tmp_dir)
        with ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            futs = [
                pool.submit(
                    _run_case_pair,
                    cid,
                    dialect,
                    src,
                    oracle,
                    rust_exe,
                    tmp_root,
                    args.timeout,
                    enc,
                )
                for cid, dialect, src, oracle, enc in tasks
            ]
            for fut in futs:
                cid, _dialect, o_ans, r_ans = fut.result()
                is_err = any(
                    a.startswith(("TIMEOUT(", "CRASH(", "NO-REPORT", "BAD-JSON:"))
                    for a in (o_ans, r_ans)
                )
                if is_err:
                    errors.append((cid, o_ans, r_ans))
                elif (
                    args.allow_v2_patch_diff
                    and cid == "v2_cases/mi08_version"
                    and o_ans == "M15=2.0.33"
                    and r_ans == "M15=2.0.34"
                ):
                    continue
                elif _compare_key(o_ans) != _compare_key(r_ans):
                    mismatches.append((cid, o_ans, r_ans))
    finally:
        shutil.rmtree(tmp_dir, ignore_errors=True)

    elapsed = time.monotonic() - started
    passed = len(tasks) - len(mismatches) - len(errors)
    print(
        f"ci_oracle_gate finished in {elapsed:.1f}s: "
        f"passed={passed}/{len(tasks)}, mismatches={len(mismatches)}, errors={len(errors)}"
    )

    for cid, o_ans, r_ans in errors[:20]:
        print(f"  ERROR {cid}\n    oracle: {o_ans!r}\n    rust:   {r_ans!r}", file=sys.stderr)
    for cid, o_ans, r_ans in mismatches[:20]:
        print(f"  DIFF  {cid}\n    oracle: {o_ans!r}\n    rust:   {r_ans!r}", file=sys.stderr)

    return 0 if not mismatches and not errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
