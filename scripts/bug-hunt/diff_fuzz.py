#!/usr/bin/env python3
"""Targeted differential fuzzer / edge-case corpus across v1, v2, v2.1, and AutoIt3.

Runs generated and curated adversarial cases against official interpreters
(`AutoHotkey*.exe` and `AutoIt3_x64.exe`) and Rust `target/release/ahk.exe`,
printing exact divergences.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import au3_oracle_gate as au3_gate  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parents[2]
ORACLES = {
    "v1": Path("/mnt/c/Users/danalec/Documents/src/ahk-project/ahk-mcp/oracles/v1/AutoHotkeyU64.exe"),
    "v2": Path("/mnt/c/Users/danalec/Documents/src/ahk-project/ahk-mcp/oracles/v2/AutoHotkey64.exe"),
    "v2.1": Path("/mnt/c/Users/danalec/Documents/src/ahk-project/ahk-mcp/oracles/v2.1/AutoHotkey64.exe"),
}


def run_ahk_official(exe: Path, source: str) -> tuple[bool, str]:
    with tempfile.NamedTemporaryFile(mode="w", suffix=".ahk", encoding="utf-8", delete=False) as tf:
        tf.write(source)
        p = Path(tf.name)
    try:
        wp = au3_gate.to_windows_path(p)
        try:
            proc = subprocess.run(
                [str(exe), "/ErrorStdOut", wp],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                stdin=subprocess.DEVNULL,
                timeout=8,
                check=False,
            )
            return (proc.returncode == 0, proc.stdout.replace("\r\n", "\n"))
        except subprocess.TimeoutExpired:
            return (False, "<TIMEOUT>")
    finally:
        p.unlink(missing_ok=True)


def run_rust_dialect(rust_bin: Path, dialect: str, source: str) -> tuple[bool, str]:
    proc = subprocess.run(
        [str(rust_bin), f"--dialect={dialect}", "--auto-ok", "--headless-gui", "--timeout=10"],
        input=source,
        capture_output=True,
        text=True,
        timeout=20,
        check=False,
    )
    try:
        payload = json.loads(proc.stdout)
        out = "".join(payload.get("output", []))
        if payload.get("console"):
            out = payload["console"]
        return (bool(payload.get("ok")), out.replace("\r\n", "\n"))
    except Exception:
        return (False, proc.stdout + proc.stderr)


def v2_cases(seed: int, n_fuzz: int) -> list[tuple[str, str]]:
    rng = random.Random(seed)
    cases: list[tuple[str, str]] = [
        ("try_finally_return_override", '''
F() {
    try {
        return 1
    } finally {
        return 2
    }
}
FileAppend(F(), "*")
'''),
        ("try_finally_throw_caught", '''
log := ""
try {
    try {
        log .= "a"
        throw ValueError("boom")
    } finally {
        log .= "b"
    }
} catch as e {
    log .= "c:" Type(e)
}
FileAppend(log, "*")
'''),
        ("try_finally_break_loop", '''
log := ""
Loop 3 {
    try {
        log .= A_Index
        if A_Index = 2
            break
    } finally {
        log .= "f"
    }
}
FileAppend(log, "*")
'''),
        ("closure_capture_loop_var", '''
fns := []
Loop 3 {
    x := A_Index
    fns.Push(() => x)
}
FileAppend(fns[1]() "|" fns[2]() "|" fns[3](), "*")
'''),
        ("closure_nested_varref", '''
Make() {
    v := 10
    Inc() {
        v += 5
        return &v
    }
    r := Inc()
    %r% += 3
    return v
}
FileAppend(Make(), "*")
'''),
        ("getter_throws_in_try", '''
class C {
    Bad {
        get => (throw IndexError("no"))
    }
}
c := C()
try {
    x := c.Bad
} catch as e {
    FileAppend(Type(e) "|" e.Message, "*")
}
'''),
        ("enum_throws_mid_iteration", '''
class BadEnum {
    __Enum(n) {
        i := 0
        Step(&v) {
            i += 1
            if i = 2
                throw ValueError("mid")
            v := i
            return i <= 3
        }
        return Step
    }
}
out := ""
try {
    for x in BadEnum()
        out .= x ","
} catch as e {
    out .= Type(e)
}
FileAppend(out, "*")
'''),
        ("numeric_string_coercions", '''
out := ""
for expr in [
    () => 1 + "2",
    () => "0x10" + 5,
    () => " 3.5 " * 2,
    () => "1e2" + 0,
    () => (1 = "1"),
    () => (1 == "1"),
    () => (0 = ""),
    () => ("0" ? 1 : 0),
    () => ("" ? 1 : 0),
    () => (0.0 ? 1 : 0),
] {
    try {
        out .= expr() "|"
    } catch as e {
        out .= Type(e) "|"
    }
}
FileAppend(out, "*")
'''),
        ("regex_flags_edge", '''
m1 := RegExMatch("ab`ncd", "m)^cd", &r1)
m2 := RegExMatch("a`nb", "s)a.b", &r2)
m3 := RegExMatch("ABC", "i)abc", &r3)
m4 := RegExMatch("abc", "b(.)", &r4)
r5 := RegExReplace("a1b2c3", "(\\d)", "[$1]", &cnt, 2)
m6 := RegExMatch("abcdef", "cd", &r6, -4)
FileAppend(m1 "|" r1[0] "|" m2 "|" m3 "|" (r4 ? r4[1] : "") "|" r5 ":" cnt "|" m6, "*")
'''),
        ("buffer_numget_numput_bounds", '''
b := Buffer(16, 0)
NumPut("int", -42, "double", 3.25, b, 0)
a := NumGet(b, 0, "int")
c := NumGet(b, 4, "double")
err := ""
try {
    NumGet(b, 15, "int")
} catch as e {
    err := Type(e)
}
FileAppend(a "|" c "|" err, "*")
'''),
        ("map_case_and_unset_item", '''
m := Map()
m.CaseSense := false
m["Foo"] := 1
out := m["foo"] "|" m.Has("FOO") "|" m.Count
try {
    x := m["missing"]
} catch as e {
    out .= "|" Type(e)
}
m.Default := 99
out .= "|" m["missing"]
FileAppend(out, "*")
'''),
        ("variadic_spread_and_optional_holes", '''
F(a := 1, b := 2, c := 3) {
    return a "," b "," c
}
arr := [10, , 30]
FileAppend(F(, 20) "|" F(arr*), "*")
'''),
        ("shift_div_mod_edges", '''
out := ""
for fn in [
    () => 1 << 63,
    () => -1 >> 1,
    () => -1 >>> 1,
    () => 1 << 64,
    () => Mod(-7, 3),
    () => Mod(7, -3),
    () => 7 // 2,
    () => -7 // 2,
    () => 7 // -2,
    () => 1 // 0,
    () => 1 / 0,
    () => (" +0x10 " + 0),
    () => ("-0.0" + 0),
    () => ("1e-2" * 100),
    () => (-2 ** 2),
    () => ((-2) ** 2),
    () => (2 ** 3 ** 2),
] {
    try {
        v := fn()
        out .= Type(v) ":" String(v) "|"
    } catch as e {
        out .= Type(e) "|"
    }
}
FileAppend(out, "*")
'''),
        ("try_finally_continue_and_sparse_array", '''
log := ""
Loop 4 {
    try {
        log .= A_Index
        if A_Index = 2
            continue
        log .= "b"
    } finally {
        log .= "f"
    }
}
arr := [10, , 30]
s := ""
for k, v in arr
    s .= k ":" (IsSet(v) ? v : "_") ","
arr.InsertAt(2, 20)
arr.RemoveAt(-1)
FileAppend(log "||" s "||" arr.Length ":" arr[2], "*")
'''),
        ("switch_casesense_and_map_clone", '''
out := ""
switch "AbC", "Off" {
    case "abc": out .= "off1"
    default: out .= "off0"
}
switch "AbC", "On" {
    case "abc": out .= "|on1"
    default: out .= "|on0"
}
m := Map()
m.CaseSense := "Off"
m["Key"] := 7
m2 := m.Clone()
m2["key"] := 9
out .= "|" m["KEY"] "|" m2["KEY"] "|" m.Count "|" m2.Count
FileAppend(out, "*")
'''),
        ("buffer_strput_strget_utf16_utf8", '''
b := Buffer(32, 0)
n8 := StrPut("Olá", b, "UTF-8")
s8 := StrGet(b, "UTF-8")
n16 := StrPut("Hi!", b, 4, "UTF-16")
s16 := StrGet(b, "UTF-16")
FileAppend(n8 "|" s8 "|" n16 "|" s16, "*", "UTF-8")
'''),
        ("regex_unicode_lookahead_backref", '''
p1 := RegExMatch("foo123bar", "([a-z]+)(?=\\d+)", &m1)
p2 := RegExMatch("aabbcc", "(.)\\1", &m2)
p3 := RegExMatch("αβγδ", "β(.)", &m3)
r4 := RegExReplace("x1y2z3", "(\\d)", "$1$1", &c4, -1, 3)
FileAppend(p1 ":" m1[1] "|" p2 ":" m2[0] "|" p3 ":" m3[1] "|" r4 ":" c4, "*", "UTF-8")
'''),
        ("fast_int_edge_cases", '''
F(n) {
    if n <= 1
        return n
    return F(n - 1) + F(n - 2)
}
G(x) {
    if x
        return 7
}
s := 0
Loop 5000 {
    s += (A_Index * 3) & 255
}
FileAppend(F(10) "|" Type(G(0)) "|" s, "*")
'''),
    ]
    # Randomized expression fuzzing covering precedence, shifts, division, concat, ternary
    num_lits = ["0", "1", "-1", "2", "3", "7", "0x10", "1.5", "-2.5", '"2"', '"0"', '"0x0A"']
    bin_ops = ["+", "-", "*", "/", "//", "**", "&", "|", "^", "<<", ">>", ">>>", ".", "=", "==", "!=", "<", "<=", ">", ">="]
    for i in range(n_fuzz):
        a = rng.choice(num_lits)
        b = rng.choice(num_lits)
        c = rng.choice(num_lits)
        op1 = rng.choice(bin_ops)
        op2 = rng.choice(bin_ops)
        expr = f"({a} {op1} {b}) {op2} {c}"
        src = f'try {{\n  v := {expr}\n  FileAppend(Type(v) "|" String(v), "*")\n}} catch as e {{\n  FileAppend(Type(e), "*")\n}}\n'
        cases.append((f"fuzz_expr_{i}", src))
    return cases


def v21_extra_cases() -> list[tuple[str, str]]:
    return [
        ("v21_struct_nested_alignment", '''
#Requires AutoHotkey >=2.1-alpha.40
struct Inner {
    a : UInt8
    b : Int32
}
struct Outer {
    x : UInt8
    in1 : Inner
}
FileAppend(ObjGetDataSize(Inner()) "|" ObjGetDataSize(Outer()), "*")
'''),
        ("v21_maybe_unset_prop", '''
class Box {
    v := unset
    GetV() {
        return this.v ?? "none"
    }
}
b := Box()
r1 := b.GetV()
b.v := 42
r2 := b.GetV()
FileAppend(r1 "|" r2, "*")
'''),
        ("v21_fat_arrow_closure_scope", '''
x := 10
f := (a) => (b := a + x, b * 2)
FileAppend(f(5), "*")
'''),
    ]


def v1_cases(seed: int, n_fuzz: int) -> list[tuple[str, str]]:
    rng = random.Random(seed)
    cases = [
        ("v1_pow_left_assoc_and_div", '''
#NoEnv
a := 2 ** 3 ** 2
b := 7 // 2
c := 7 / 2
d := -2 ** 2
FileAppend, % a "|" b "|" c "|" d, *
'''),
        ("v1_legacy_if_and_empty_truth", '''
#NoEnv
x := "0"
y := ""
z := 0
FileAppend, % (x ? 1 : 0) "|" (y ? 1 : 0) "|" (z ? 1 : 0) "|" ("abc" = "ABC") "|" ("abc" == "ABC"), *
'''),
        ("v1_byref_and_default", '''
#NoEnv
Bump(ByRef v, d := 5) {
    v += d
    return v
}
n := 10
r := Bump(n)
FileAppend, % r "|" n, *
'''),
        ("v1_regex_negative_pos_and_obj", '''
#NoEnv
p1 := RegExMatch("abcdef", "cd", m1, -4)
p2 := RegExMatch("abc123", "O)([a-z]+)(\\d+)", m2)
FileAppend, % p1 "|" m1 "|" p2 "|" m2.Value(1) "|" m2.Value(2), *
'''),
        ("v1_try_finally_and_exception", '''
#NoEnv
log := ""
try {
    try {
        log .= "a"
        throw Exception("boom", "Fn", "ex")
    } finally {
        log .= "b"
    }
} catch e {
    log .= "c:" e.Message ":" e.What ":" e.Extra
}
FileAppend, % log, *
'''),
        ("v1_number_strings_and_fast_loop_edges", '''
#NoEnv
a := "00123"
b := "0x10"
c := " 5 "
s := 0
Loop, 1000 {
    s += (A_Index * 3) & 255
}
z := "00"
Loop, 3 {
    z += A_Index
}
FileAppend, % (a + 1) "|" (b + 1) "|" (c + 1) "|" s "|" z "|" ("0" + 7) "|" (("0" + 7) / 1.5), *
'''),
        ("v1_legacy_if_between_in_contains", '''
#NoEnv
out := ""
x := 5
if x between 1 and 10
    out .= "B1"
if x not between 6 and 10
    out .= "B2"
y := "cat"
if y in dog,cat,bird
    out .= "I1"
z := "hello world"
if z contains wor,zzz
    out .= "C1"
FileAppend, % out, *
'''),
        ("v1_try_finally_break_continue_loop", '''
#NoEnv
log := ""
Loop, 4 {
    try {
        log .= A_Index
        if (A_Index = 2)
            continue
        if (A_Index = 3)
            break
        log .= "x"
    } finally {
        log .= "f"
    }
}
FileAppend, % log, *
'''),
        ("v1_shifts_and_unsigned_edges", '''
#NoEnv
FileAppend, % (1 << 5) "|" (32 >> 2) "|" (-7 // 2) "|" (7 // -2) "|" (Mod(-7, 3)) "|" (Mod(7, -3)), *
'''),
    ]
    num_lits = ["0", "1", "-1", "2", "3", "7", "0x10", "1.5", '"2"', '"0"']
    bin_ops = ["+", "-", "*", "/", "//", "**", "&", "|", "^", "<<", ">>", ".", "=", "==", "!=", "<", ">"]
    for i in range(n_fuzz):
        a = rng.choice(num_lits)
        b = rng.choice(num_lits)
        c = rng.choice(num_lits)
        op1 = rng.choice(bin_ops)
        op2 = rng.choice(bin_ops)
        src = f'#NoEnv\nv := ({a} {op1} {b}) {op2} {c}\nFileAppend, % v, *\n'
        cases.append((f"v1_fuzz_{i}", src))
    return cases


def au3_cases(seed: int, n_fuzz: int) -> list[tuple[str, str]]:
    rng = random.Random(seed)
    cases = [
        ("au3_byref_nested_and_default", '''
Func Inc(ByRef $x, $d = 5)
    $x += $d
    Return $x
EndFunc
Local $a = 10
ConsoleWrite(Inc($a) & "|" & $a)
'''),
        ("au3_switch_continuecase_select", '''
Local $s = ""
Switch 2
    Case 1 To 3
        $s &= "a"
        ContinueCase
    Case 2
        $s &= "b"
    Case Else
        $s &= "c"
EndSwitch
ConsoleWrite($s)
'''),
        ("au3_dllstruct_align_and_types", '''
Local $t = DllStructCreate("byte a;int b;double c;char s[4]")
DllStructSetData($t, "a", 5)
DllStructSetData($t, "b", -123)
DllStructSetData($t, "c", 2.5)
DllStructSetData($t, "s", "hi")
ConsoleWrite(DllStructGetSize($t) & "|" & DllStructGetData($t, "a") & "|" & DllStructGetData($t, "b") & "|" & DllStructGetData($t, "c") & "|" & DllStructGetData($t, "s"))
'''),
        ("au3_regex_groups_and_backref", '''
Local $a = StringRegExp("foo123bar", "([a-z]+)(\\d+)", 3)
Local $r = StringRegExpReplace("aabbcc", "(.)\\1", "$1")
ConsoleWrite($a[0] & "|" & $a[1] & "|" & $r)
'''),
        ("au3_map_and_array_edges", '''
Local $m[]
$m["k"] = 42
$m[7] = "seven"
ConsoleWrite(MapExists($m, "k") & "|" & $m["k"] & "|" & $m[7] & "|" & VarGetType($m["missing"]))
'''),
        ("au3_string_format_split_stripws", '''
Local $a1 = StringSplit("a,b,c", ",", 0)
Local $a2 = StringSplit("a,b,c", ",", 2)
Local $a3 = StringSplit("a--b--c", "--", 1)
ConsoleWrite(StringFormat("%+05d|%.3f|%X", 7, 1.5, 255) & "|" & $a1[0] & ":" & $a2[0] & ":" & $a3[0] & "|" & StringStripWS("  a  b  ", 7) & "|" & StringStripWS("  a  b  ", 8))
'''),
        ("au3_bit_hex_dec_rounding_edges", '''
ConsoleWrite(BitRotate(1, -1, "B") & "|" & BitShift(-1, 1) & "|" & Hex(-1, 8) & "|" & Dec("FF") & "|" & Int(-3.9) & "|" & Floor(-3.1) & "|" & Ceiling(-3.1) & "|" & Round(-3.5) & "|" & Round(3.5))
'''),
        ("au3_for_neg_step_and_2d_forin", '''
Local $s = ""
For $i = 5 To 1 Step -2
    $s &= $i & ","
Next
Local $d2[2][2] = [[1, 2], [3, 4]]
Local $c = 0
For $v In $d2
    $c += 1
Next
ConsoleWrite($s & "|" & $c)
'''),
        ("au3_byref_array_elem_and_number_flags", '''
Func Bump(ByRef $x)
    $x += 10
EndFunc
Local $a[2] = [3, 7]
Bump($a[1])
ConsoleWrite($a[0] & ":" & $a[1] & "|" & VarGetType(Number("42", 1)) & ":" & Number("42", 1) & "|" & VarGetType(Number("42", 3)) & ":" & Number("42", 3) & "|" & VarGetType(Number("42", 2)))
'''),
        ("au3_arith_special_values_and_types", '''
ConsoleWrite(String(1 / 0) & "|" & String(-1 / 0) & "|" & String(0 / 0) & "|" & VarGetType(True ^ 0) & "|" & VarGetType((2 ^ 3) * 7) & "|" & String(0.0 * -1) & "|" & VarGetType(0 * -1))
'''),
        ("au3_regex_modes_and_binary_mid", '''
Local $r1 = StringRegExp("ab12cd34", "\\d+", 1)
Local $r3 = StringRegExp("ab12cd34", "\\d+", 3)
Local $r4 = StringRegExp("ab12cd34", "(\\d+)", 4)
Local $b = Binary("Hello")
ConsoleWrite(UBound($r1) & ":" & $r1[0] & "|" & UBound($r3) & ":" & $r3[1] & "|" & UBound($r4) & ":" & UBound($r4[0]) & "|" & BinaryToString(BinaryMid($b, 2, 3)))
'''),
    ]
    num_lits = ["0", "1", "-1", "2", "3", "7", "0x10", "1.5", '"2"', '"0"', '"abc"']
    bin_ops = ["+", "-", "*", "/", "^", "&", "=", "==", "<>", "<", "<=", ">", ">="]
    for i in range(n_fuzz):
        a = rng.choice(num_lits)
        b = rng.choice(num_lits)
        c = rng.choice(num_lits)
        op1 = rng.choice(bin_ops)
        op2 = rng.choice(bin_ops)
        src = f'Local $v = ({a} {op1} {b}) {op2} {c}\nConsoleWrite(VarGetType($v) & "|" & String($v))\n'
        cases.append((f"au3_fuzz_{i}", src))
    return cases


def main() -> int:
    parser = argparse.ArgumentParser(description="Differential fuzzer across AHK and AutoIt oracles.")
    parser.add_argument("--rust", default=str(REPO_ROOT / "target" / "release" / "ahk.exe"))
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--fuzz", type=int, default=20, help="Random expression cases per dialect")
    parser.add_argument("--dialect", default="all", help="all | v1 | v2 | v2.1 | au3")
    args = parser.parse_args()

    rust_bin = Path(args.rust)
    autoit_dir = au3_gate.detect_autoit_dir(None)
    want = {"v1", "v2", "v2.1", "au3"} if args.dialect == "all" else {args.dialect}
    total = 0
    fails = 0

    for d in ["v1", "v2", "v2.1"]:
        if d not in want or not ORACLES[d].is_file():
            continue
        cases = v1_cases(args.seed, args.fuzz) if d == "v1" else v2_cases(args.seed, args.fuzz)
        if d == "v2.1":
            cases += v21_extra_cases()
        d_fail = 0
        for name, src in cases:
            total += 1
            off_ok, off_out = run_ahk_official(ORACLES[d], src)
            rst_ok, rst_out = run_rust_dialect(rust_bin, d, src)
            if off_ok != rst_ok or off_out != rst_out:
                fails += 1
                d_fail += 1
                print(f"FAIL [{d}/{name}]")
                print(f"  src:      {src.strip()!r}")
                print(f"  official: ok={off_ok} out={off_out!r}")
                print(f"  rust:     ok={rst_ok} out={rst_out!r}")
        print(f"diff_fuzz [{d}]: {len(cases) - d_fail}/{len(cases)} passed")

    if "au3" in want and autoit_dir is not None:
        cases = au3_cases(args.seed, args.fuzz)
        d_fail = 0
        for name, src in cases:
            total += 1
            off_ok, off_out, _ = au3_gate.run_official(autoit_dir, src)
            rst_ok, rst_out, _ = au3_gate.run_rust(rust_bin, src, autoit_dir, False)
            if off_ok != rst_ok or off_out != rst_out:
                fails += 1
                d_fail += 1
                print(f"FAIL [au3/{name}]")
                print(f"  official: ok={off_ok} out={off_out!r}")
                print(f"  rust:     ok={rst_ok} out={rst_out!r}")
        print(f"diff_fuzz [au3]: {len(cases) - d_fail}/{len(cases)} passed")

    print(f"\ndiff_fuzz total: {total - fails}/{total} passed, {fails} diverged")
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
