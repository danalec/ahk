#!/usr/bin/env python3
"""Differential Oracle Gate for AutoIt v3.3.18.0 (`--dialect=au3`).

Runs AutoIt probe scripts against both:
  1. The official AutoIt3_x64.exe (3.3.18.0) oracle, and
  2. The Rust `ahk --dialect=au3 --auto-ok` runner

and compares stdout (`ConsoleWrite` / output) and exit status.

Usage:
    python3 scripts/bug-hunt/au3_oracle_gate.py [--rust PATH] [--autoit-dir PATH] [--phase PHASE]
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]

DEFAULT_AUTOIT_DIRS = [
    Path("/mnt/c/Program Files (x86)/AutoIt3"),
    Path("C:/Program Files (x86)/AutoIt3"),
]


@dataclass(frozen=True)
class ProbeCase:
    name: str
    source: str
    phase: str = "AU3"
    use_includes: bool = False


# Comprehensive differential corpus across phases AU3-AU9.
# Every expected output is measured live against official AutoIt3_x64.exe 3.3.18.0.
PROBES: list[ProbeCase] = [
    # ---- AU3: Types, Precedence, Coercion, Control Flow, Scope ----
    ProbeCase(
        name="arith_and_pow_left_assoc",
        source='ConsoleWrite((2 ^ 3 ^ 2) & "|" & (1 + 2 * 3) & "|" & (-2 ^ 2) & "|" & (Not 2 ^ 3) & "|" & (-Not 0) & @LF)',
        phase="AU3",
    ),
    ProbeCase(
        name="logical_equal_precedence_and_truthiness",
        source=(
            'ConsoleWrite((True Or False And False) & "|" & (False And True Or True) '
            '& "|" & (Not "0") & "|" & (Not "") & "|" & (Not 0) & "|" & (Not -1) '
            '& "|" & (Not Default) & "|" & (Not Null) & @LF)'
        ),
        phase="AU3",
    ),
    ProbeCase(
        name="coercion_and_comparison_matrix",
        source=(
            'ConsoleWrite((1 + 2 & 3) & "|" & (1 & 2 + 3) & "|" & (0 = "") & "|" & (0 == "") '
            '& "|" & (True = "abc") & "|" & (Default = "") & "|" & (Null = 0) '
            '& "|" & (Null == Null) & "|" & (Default == Default) & @LF)'
        ),
        phase="AU3",
    ),
    ProbeCase(
        name="hex_int32_int64_wrap",
        source=(
            'ConsoleWrite(0x80000000 & "|" & VarGetType(0x80000000) & "|" '
            '& 0xFFFFFFFF & "|" & 0x100000000 & "|" & VarGetType(0x100000000) & @LF)'
        ),
        phase="AU3",
    ),
    ProbeCase(
        name="types_vargettype",
        source=(
            'Local $m[]\n'
            'Local $a[2] = [1, 2]\n'
            'ConsoleWrite(VarGetType(1) & "|" & VarGetType(1.5) & "|" & VarGetType(True) '
            '& "|" & VarGetType(Default) & "|" & VarGetType(Null) & "|" & VarGetType($m) '
            '& "|" & VarGetType($a) & "|" & VarGetType(Ptr(1)) & "|" & VarGetType(HWnd(1)) '
            '& "|" & IsHWnd(HWnd(1)) & "|" & IsPtr(HWnd(1)) & "|" & VarGetType(Binary("ab")) & @LF)'
        ),
        phase="AU3",
    ),
    ProbeCase(
        name="string_compare_and_concat",
        source='ConsoleWrite(("a" = "A") & "|" & ("a" == "A") & "|" & ("a" <> "b") & @LF)',
        phase="AU3",
    ),
    ProbeCase(
        name="control_flow_select_switch_continuecase",
        source=(
            'Local $out = ""\n'
            'For $n = 1 To 4\n'
            '    Switch $n\n'
            '        Case 1\n'
            '            $out &= "a"\n'
            '            ContinueCase\n'
            '        Case 2\n'
            '            $out &= "b"\n'
            '        Case 3 To 4\n'
            '            $out &= "c"\n'
            '    EndSwitch\n'
            '    $out &= ","\n'
            'Next\n'
            'Local $s = ""\n'
            'Select\n'
            '    Case 1 = 2\n'
            '        $s = "no"\n'
            '    Case 2 = 2\n'
            '        $s = "yes"\n'
            'EndSelect\n'
            'ConsoleWrite($out & $s & @LF)\n'
        ),
        phase="AU3",
    ),
    ProbeCase(
        name="loops_nested_exitloop_continueloop_forin",
        source=(
            'Local $s = ""\n'
            'For $i = 1 To 3\n'
            '    For $j = 1 To 3\n'
            '        If $i = 2 And $j = 2 Then ExitLoop 2\n'
            '        $s &= $i & $j & ";"\n'
            '    Next\n'
            'Next\n'
            'Local $a1[3] = ["x", "y", "z"]\n'
            'Local $a2[2][2] = [[1, 2], [3, 4]]\n'
            'For $v In $a1\n'
            '    $s &= $v\n'
            'Next\n'
            'For $v In $a2\n'
            '    $s &= "BAD"\n'
            'Next\n'
            'ConsoleWrite($s & @LF)\n'
        ),
        phase="AU3",
    ),
    ProbeCase(
        name="func_byref_static_enum_and_error",
        source=(
            'Enum Step *2 $E1 = 1, $E2, $E3\n'
            'Func Bump(ByRef $x, $d = 1)\n'
            '    Static $calls = 0\n'
            '    $calls += 1\n'
            '    $x += $d\n'
            '    Return SetError(7, $calls, $x)\n'
            'EndFunc\n'
            'Local $v = 10\n'
            'Local $r1 = Bump($v, 5)\n'
            'Local $err1 = @error, $ext1 = @extended\n'
            'Local $r2 = Bump($v)\n'
            'Local $err2 = @error, $ext2 = @extended\n'
            'ConsoleWrite($E1 & "," & $E2 & "," & $E3 & "|" & $v & "|" & $r1 & ":" & $err1 & ":" & $ext1 & "|" & $r2 & ":" & $err2 & ":" & $ext2 & @LF)\n'
        ),
        phase="AU3",
    ),
    ProbeCase(
        name="arrays_2d_redim_and_maps",
        source=(
            'Local $a[2] = ["a", "b"]\n'
            'ReDim $a[4]\n'
            '$a[2] = "c"\n'
            '$a[3] = "d"\n'
            'Local $m[]\n'
            '$m["k"] = 42\n'
            '$m.foo = "bar"\n'
            'MapAppend($m, "z")\n'
            'ConsoleWrite(UBound($a) & "|" & $a[0] & $a[1] & $a[2] & $a[3] '
            '& "|" & $m["k"] & "|" & $m.foo & "|" & MapExists($m, "k") & "|" & UBound($m) & @LF)\n'
        ),
        phase="AU3",
    ),
    # ---- AU4: Core Builtins (Strings, Regex, Math, Bit, Binary, Reflection, Opt) ----
    ProbeCase(
        name="string_builtins_core",
        source=(
            'Local $s = "  Hello, AutoIt World!  "\n'
            'Local $sp = StringSplit("a,b,c", ",")\n'
            'ConsoleWrite(StringLen($s) & "|" & StringStripWS($s, 3) & "|" '
            '& StringLeft("abcdef", 3) & "|" & StringRight("abcdef", 2) & "|" '
            '& StringMid("abcdef", 2, 3) & "|" & StringInStr("abracadabra", "ra", 0, 2) & "|" '
            '& StringReplace("foo bar foo", "foo", "baz") & "|" & @extended & "|" '
            '& $sp[0] & ":" & $sp[1] & ":" & $sp[3] & "|" '
            '& StringUpper("aB") & "|" & StringLower("aB") & "|" & StringReverse("abc") & @LF)\n'
        ),
        phase="AU4",
    ),
    ProbeCase(
        name="string_format_and_regex",
        source=(
            'Local $fmt = StringFormat("%04d|%.2f|%s|%X", 7, 3.14159, "ok", 255)\n'
            'Local $m0 = StringRegExp("abc123def456", "\\d+", 0)\n'
            'Local $m3 = StringRegExp("abc123def456", "\\d+", 3)\n'
            'Local $rep = StringRegExpReplace("a1b2c3", "(\\d)", "[$1]")\n'
            'Local $ext = @extended\n'
            'ConsoleWrite($fmt & "|" & $m0 & "|" & UBound($m3) & ":" & $m3[0] & "," & $m3[1] & "|" & $rep & ":" & $ext & @LF)\n'
        ),
        phase="AU4",
    ),
    ProbeCase(
        name="math_bit_binary_hex_dec",
        source=(
            'ConsoleWrite(Abs(-5) & "|" & Ceiling(2.1) & "|" & Floor(2.9) & "|" & Round(3.14159, 2) '
            '& "|" & Mod(17, 5) & "|" & Sqrt(81) & "|" '
            '& BitAND(0xF0, 0x3C) & "|" & BitOR(0x0F, 0x30) & "|" & BitXOR(0xFF, 0x0F) '
            '& "|" & BitShift(1, -4) & "|" & BitShift(32, 2) & "|" '
            '& Hex(255, 4) & "|" & Dec("00FF") & "|" '
            '& BinaryLen(StringToBinary("ABCD")) & "|" & BinaryToString(StringToBinary("ABCD")) & @LF)\n'
        ),
        phase="AU4",
    ),
    ProbeCase(
        name="reflection_call_eval_assign_execute_opt",
        source=(
            'Func Add3($a, $b, $c)\n'
            '    Return $a + $b + $c\n'
            'EndFunc\n'
            'Local $args[4] = ["CallArgArray", 10, 20, 30]\n'
            'Local $r1 = Call("Add3", $args)\n'
            'Local $fn = Add3\n'
            'Local $r2 = $fn(1, 2, 3)\n'
            'Assign("dyn_v", 99)\n'
            'Local $r3 = Eval("dyn_v")\n'
            'Local $r4 = Execute("6 * 7")\n'
            'Opt("ExpandVarStrings", 1)\n'
            'Local $who = "AU3"\n'
            'Local $exp = "Hi $who$!"\n'
            'Opt("ExpandVarStrings", 0)\n'
            'ConsoleWrite($r1 & "|" & $r2 & "|" & $r3 & "|" & IsDeclared("dyn_v") & "|" & $r4 & "|" & $exp & @LF)\n'
        ),
        phase="AU4",
    ),
    # ---- AU5: File & INI I/O ----
    ProbeCase(
        name="file_and_ini_roundtrip",
        source=(
            'Local $base = @TempDir & "\\au3_oracle_gate_test_" & Random(100000, 999999, 1)\n'
            'Local $f = $base & ".txt"\n'
            'Local $h = FileOpen($f, 2)\n'
            'FileWriteLine($h, "line1")\n'
            'FileWriteLine($h, "line2")\n'
            'FileClose($h)\n'
            'Local $r = FileOpen($f, 0)\n'
            'Local $l1 = FileReadLine($r)\n'
            'Local $l2 = FileReadLine($r)\n'
            'FileClose($r)\n'
            'Local $ini = $base & ".ini"\n'
            'IniWrite($ini, "SecA", "Key1", "Val1")\n'
            'IniWrite($ini, "SecA", "Key2", "Val2")\n'
            'Local $iv = IniRead($ini, "SecA", "Key1", "def")\n'
            'Local $sec = IniReadSection($ini, "SecA")\n'
            'Local $ex1 = FileExists($f)\n'
            'FileDelete($f)\n'
            'FileDelete($ini)\n'
            'Local $ex2 = FileExists($f)\n'
            'ConsoleWrite($l1 & "|" & $l2 & "|" & $iv & "|" & $sec[0][0] & ":" & $sec[1][0] & "=" & $sec[1][1] & "|" & $ex1 & "|" & $ex2 & @LF)\n'
        ),
        phase="AU5",
    ),
    # ---- AU7: Headless GUI state (never shown, pure state/API parity) ----
    ProbeCase(
        name="gui_hidden_controls_roundtrip",
        source=(
            'Local $hGui = GUICreate("HiddenTest", 300, 200)\n'
            'Local $alive = IsHWnd($hGui)\n'
            'Local $idLbl = GUICtrlCreateLabel("Initial", 10, 10, 100, 20)\n'
            'Local $idInp = GUICtrlCreateInput("abc", 10, 40, 100, 20)\n'
            'Local $r1 = GUICtrlRead($idLbl)\n'
            'Local $r2 = GUICtrlRead($idInp)\n'
            'GUICtrlSetData($idLbl, "Updated")\n'
            'GUICtrlSetData($idInp, "xyz")\n'
            'Local $r3 = GUICtrlRead($idLbl)\n'
            'Local $r4 = GUICtrlRead($idInp)\n'
            'Local $del = GUIDelete($hGui)\n'
            'ConsoleWrite($alive & "|" & IsHWnd($hGui) & "|" & ($idLbl > 0) & "|" & $r1 & "|" & $r2 & "|" & $r3 & "|" & $r4 & "|" & $del & @LF)\n'
        ),
        phase="AU7",
    ),
    # ---- AU8: DllStruct memory layout & binary serialization ----
    ProbeCase(
        name="dllstruct_layout_and_access",
        source=(
            'Local $t = DllStructCreate("int a;short b;byte c;char text[8];double d")\n'
            'DllStructSetData($t, "a", 123456)\n'
            'DllStructSetData($t, "b", -42)\n'
            'DllStructSetData($t, "c", 200)\n'
            'DllStructSetData($t, "text", "Hello")\n'
            'DllStructSetData($t, "d", 3.5)\n'
            'ConsoleWrite(VarGetType($t) & "|" & DllStructGetSize($t) & "|" '
            '& DllStructGetData($t, "a") & "|" & DllStructGetData($t, "b") & "|" '
            '& DllStructGetData($t, "c") & "|" & DllStructGetData($t, "text") & "|" '
            '& DllStructGetData($t, "d") & "|" & DllStructGetData($t, 1) & @LF)\n'
        ),
        phase="AU8",
    ),
    # ---- AU9: Official AutoIt 3.3.18.0 Standard UDFs (#include <...>) ----
    ProbeCase(
        name="udf_string_au3",
        source=(
            '#include <String.au3>\n'
            'Local $rep = _StringRepeat("ab", 3)\n'
            'Local $hex = _StringToHex("Hi")\n'
            'Local $back = _HexToString($hex)\n'
            'Local $ins = _StringInsert("HelloWorld", " ", 5)\n'
            'Local $prop = _StringProper("hELLo wORLd")\n'
            'Local $btw = _StringBetween("[a][b][c]", "[", "]")\n'
            'ConsoleWrite($rep & "|" & $hex & "|" & $back & "|" & $ins & "|" & $prop & "|" & UBound($btw) & ":" & $btw[0] & "," & $btw[2] & @LF)\n'
        ),
        phase="AU9",
        use_includes=True,
    ),
    ProbeCase(
        name="udf_array_au3",
        source=(
            '#include <Array.au3>\n'
            'Local $a[3] = [30, 10, 20]\n'
            '_ArrayAdd($a, 40)\n'
            '_ArraySort($a)\n'
            'Local $idx = _ArraySearch($a, 30)\n'
            'Local $s1 = _ArrayToString($a, "-")\n'
            '_ArrayReverse($a)\n'
            'Local $s2 = _ArrayToString($a, ",")\n'
            'ConsoleWrite(UBound($a) & "|" & $idx & "|" & $s1 & "|" & $s2 & @LF)\n'
        ),
        phase="AU9",
        use_includes=True,
    ),
    ProbeCase(
        name="udf_math_and_color_au3",
        source=(
            '#include <Math.au3>\n'
            '#include <Color.au3>\n'
            'Local $mx = _Max(12, 45)\n'
            'Local $mn = _Min(12, 45)\n'
            'Local $deg = Round(_Degree(3.14159265358979), 1)\n'
            'Local $c = 0x123456\n'
            'ConsoleWrite($mx & "|" & $mn & "|" & $deg & "|" '
            '& _ColorGetRed($c) & "," & _ColorGetGreen($c) & "," & _ColorGetBlue($c) & @LF)\n'
        ),
        phase="AU9",
        use_includes=True,
    ),
    ProbeCase(
        name="udf_date_au3",
        source=(
            '#include <Date.au3>\n'
            'ConsoleWrite(_DateIsLeapYear(2024) & "|" & _DateIsLeapYear(2023) '
            '& "|" & _DateDaysInMonth(2024, 2) & "|" & _DateDaysInMonth(2023, 2) '
            '& "|" & _DateDiff("D", "2024/01/01", "2024/03/01") '
            '& "|" & _DateAdd("D", 10, "2024/01/25") & @LF)\n'
        ),
        phase="AU9",
        use_includes=True,
    ),
]


def detect_rust_binary(explicit: str | None) -> Path:
    if explicit:
        p = Path(explicit).resolve()
        if p.is_file():
            return p
        raise SystemExit(f"ERROR: Rust binary not found: {p}")
    for rel in [
        "target/debug/ahk.exe",
        "target/release/ahk.exe",
        "target/debug/ahk",
        "target/release/ahk",
    ]:
        cand = REPO_ROOT / rel
        if cand.is_file():
            return cand
    raise SystemExit("ERROR: No compiled ahk binary found under target/{debug,release}.")


def detect_autoit_dir(explicit: str | None) -> Path | None:
    if explicit:
        p = Path(explicit)
        return p if (p / "AutoIt3_x64.exe").is_file() else None
    for cand in DEFAULT_AUTOIT_DIRS:
        if (cand / "AutoIt3_x64.exe").is_file():
            return cand
    return None


def to_windows_path(p: Path) -> str:
    s = str(p)
    if os.name == "nt":
        return s
    proc = subprocess.run(
        ["wslpath", "-w", s],
        capture_output=True,
        text=True,
        stdin=subprocess.DEVNULL,
        check=False,
    )
    return proc.stdout.strip() if proc.returncode == 0 else s


def run_official(autoit_dir: Path, source: str) -> tuple[bool, str, int]:
    exe = autoit_dir / "AutoIt3_x64.exe"
    with tempfile.NamedTemporaryFile(
        mode="w", suffix=".au3", encoding="utf-8", delete=False
    ) as tf:
        tf.write(source)
        path = Path(tf.name)
    try:
        win_path = to_windows_path(path)
        proc = subprocess.run(
            [str(exe), "/ErrorStdOut", win_path],
            capture_output=True,
            text=True,
            stdin=subprocess.DEVNULL,
            timeout=20,
            check=False,
        )
        return (proc.returncode == 0, proc.stdout.replace("\r\n", "\n"), proc.returncode)
    finally:
        path.unlink(missing_ok=True)


def run_rust(rust_bin: Path, source: str, autoit_dir: Path, use_includes: bool) -> tuple[bool, str, int]:
    is_windows_exe = os.name != "nt" and rust_bin.name.lower().endswith(".exe")
    env = os.environ.copy()
    if use_includes:
        inc_dir = autoit_dir / "Include"
        if inc_dir.is_dir():
            env["AHK_AU3_INCLUDE_DIR"] = (
                to_windows_path(inc_dir) if is_windows_exe else str(inc_dir)
            )
            if is_windows_exe:
                wslenv = env.get("WSLENV", "")
                env["WSLENV"] = (
                    f"{wslenv}:AHK_AU3_INCLUDE_DIR" if wslenv else "AHK_AU3_INCLUDE_DIR"
                )
    if use_includes:
        with tempfile.NamedTemporaryFile(
            mode="w", suffix=".au3", encoding="utf-8", delete=False
        ) as tf:
            tf.write(source)
            path = Path(tf.name)
        try:
            script_arg = to_windows_path(path) if is_windows_exe else str(path)
            proc = subprocess.run(
                [str(rust_bin), "--dialect=au3", "--auto-ok", "--headless-gui", "--timeout=15", script_arg],
                capture_output=True,
                text=True,
                env=env,
                timeout=25,
                check=False,
            )
        finally:
            path.unlink(missing_ok=True)
    else:
        proc = subprocess.run(
            [str(rust_bin), "--dialect=au3", "--auto-ok", "--headless-gui", "--timeout=15"],
            input=source,
            capture_output=True,
            text=True,
            env=env,
            timeout=25,
            check=False,
        )
    try:
        payload = json.loads(proc.stdout)
        out = "".join(payload.get("output", []))
        if "console" in payload and payload["console"]:
            out = payload["console"]
        return (bool(payload.get("ok")), out.replace("\r\n", "\n"), proc.returncode)
    except Exception:
        return (False, proc.stdout + proc.stderr, proc.returncode)


def main() -> int:
    parser = argparse.ArgumentParser(description="AutoIt 3.3.18.0 differential oracle gate.")
    parser.add_argument("--rust", default=None, help="Path to compiled ahk binary.")
    parser.add_argument("--autoit-dir", default=None, help="Path to AutoIt3 install.")
    parser.add_argument("--phase", default=None, help="Filter probes by phase tag.")
    args = parser.parse_args()

    rust_bin = detect_rust_binary(args.rust)
    autoit_dir = detect_autoit_dir(args.autoit_dir)
    if autoit_dir is None:
        print("SKIP: AutoIt3_x64.exe not found locally.", file=sys.stderr)
        return 0

    selected = [p for p in PROBES if args.phase is None or p.phase == args.phase]
    failed = 0
    for probe in selected:
        off_ok, off_out, off_code = run_official(autoit_dir, probe.source)
        rst_ok, rst_out, rst_code = run_rust(rust_bin, probe.source, autoit_dir, probe.use_includes)
        if off_ok != rst_ok or off_out != rst_out:
            failed += 1
            print(f"FAIL [{probe.name}] ({probe.phase})")
            print(f"  official: ok={off_ok} code={off_code} out={off_out!r}")
            print(f"  rust-au3: ok={rst_ok} code={rst_code} out={rst_out!r}")
        else:
            print(f"PASS [{probe.name}] ({probe.phase}) out={rst_out!r}")

    print(f"\nau3_oracle_gate: {len(selected) - failed}/{len(selected)} passed.")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
