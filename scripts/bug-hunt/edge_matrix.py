#!/usr/bin/env python3
"""Front 1: Differential Edge-Case Matrix (Official AutoHotkey v1/v2 vs Rust ahk.exe)."""

from __future__ import annotations

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]


def _is_wsl_win_exe(exe: Path) -> bool:
    return os.name != "nt" and exe.suffix.lower() == ".exe"


def _to_win_path(p: Path) -> str:
    if os.name == "nt":
        return str(p)
    raw = str(p)
    m = re.match(r"^/mnt/([a-zA-Z])/(.*)$", raw)
    if m:
        drive = m.group(1).upper()
        rest = m.group(2).replace("/", "\\")
        return f"{drive}:\\{rest}"
    res = subprocess.run(
        ["wslpath", "-w", raw],
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        check=True,
    )
    return res.stdout.strip()


def _win_temp_root() -> Path:
    if os.name == "nt":
        return Path(tempfile.gettempdir())
    for cand in (
        Path("/mnt/c/Users") / os.environ.get("USER", "danalec") / "AppData" / "Local" / "Temp",
        Path("/mnt/c/Users/danalec/AppData/Local/Temp"),
    ):
        if cand.is_dir():
            return cand
    return Path(tempfile.gettempdir())


def _find_exe(explicit: str | None, candidates: list[Path]) -> Path | None:
    if explicit:
        p = Path(explicit)
        return p.resolve() if p.is_file() else p
    for cand in candidates:
        if cand.is_file():
            return cand.resolve()
    return None


def find_rust_ahk(explicit: str | None) -> Path | None:
    if explicit:
        p = Path(explicit)
        return p.resolve() if p.is_file() else None
    candidates = [
        REPO_ROOT / "target" / "debug" / "ahk.exe",
        REPO_ROOT / "target" / "release" / "ahk.exe",
        REPO_ROOT / "target" / "debug" / "ahk",
        REPO_ROOT / "target" / "release" / "ahk",
    ]
    existing = [c.resolve() for c in candidates if c.is_file()]
    if not existing:
        return None
    return max(existing, key=lambda p: p.stat().st_mtime)


def find_v1_oracle(explicit: str | None) -> Path | None:
    return _find_exe(
        explicit or os.environ.get("AHK_V1_ORACLE"),
        [
            REPO_ROOT.parent / "ahk-mcp" / "oracles" / "v1" / "AutoHotkeyU64.exe",
            REPO_ROOT.parent / "refs" / "AutoHotkey-1.1.37.02" / "AutoHotkeyU64.exe",
        ],
    )


def find_v2_oracle(explicit: str | None) -> Path | None:
    return _find_exe(
        explicit or os.environ.get("AHK_V2_ORACLE"),
        [
            REPO_ROOT.parent / "ahk-mcp" / "oracles" / "v2" / "AutoHotkey64.exe",
            REPO_ROOT.parent / "refs" / "AutoHotkey-2.0.33" / "AutoHotkey64.exe",
        ],
    )


PRELUDE_V2 = r'''#Requires AutoHotkey v2.0
_OutPath := "__OUT_PATH__"

_Repr(v) {
    if !IsSet(v)
        return "unset"
    t := Type(v)
    if (t = "String")
        return StrReplace(StrReplace(StrReplace(v, "`r", "\r"), "`n", "\n"), "`t", "\t")
    if (t = "Integer" || t = "Float")
        return String(v)
    if (t = "Array") {
        s := "["
        for i, item in v {
            if (i > 1)
                s .= ","
            s .= IsSet(item) ? (Type(item) . ":" . _Repr(item)) : "unset"
        }
        return s . "]"
    }
    if (t = "Map") {
        arr := []
        for k, val in v
            arr.Push(_Repr(k) . "=" . _Repr(val))
        return "{" . _Join(arr, ",") . "}"
    }
    return t
}

_Join(arr, sep) {
    out := ""
    for i, item in arr {
        if (i > 1)
            out .= sep
        out .= item
    }
    return out
}

_WriteResult(line) {
    global _OutPath
    try FileDelete(_OutPath)
    FileAppend(line, _OutPath, "UTF-8")
}

try {
    _res := _Probe()
    if !IsSet(_res)
        _WriteResult("OK|unset|unset")
    else
        _WriteResult("OK|" . Type(_res) . "|" . _Repr(_res))
} catch as _e {
    _WriteResult("ERR|" . Type(_e) . "|" . _e.What . "|" . _e.Message)
}
ExitApp(0)
'''

PRELUDE_V1 = r'''#NoEnv
SetBatchLines, -1
_OutPath := "__OUT_PATH__"

_ReprV1(v) {
    if IsObject(v) {
        if (ObjGetCapacity(v) != "") {
            s := "["
            for i, item in v {
                if (i > 1)
                    s .= ","
                s .= _ReprV1(item)
            }
            if (ObjCount(v) = v.Length())
                return s . "]"
        }
        s := "{"
        first := 1
        for k, val in v {
            if (!first)
                s .= ","
            first := 0
            s .= _ReprV1(k) . "=" . _ReprV1(val)
        }
        return s . "}"
    }
    v := StrReplace(v, "`r", "\r")
    v := StrReplace(v, "`n", "\n")
    v := StrReplace(v, "`t", "\t")
    return v
}

_WriteResult(line) {
    global _OutPath
    IfExist, % _OutPath
        FileDelete, % _OutPath
    FileAppend, % line, % _OutPath, UTF-8
}

try {
    _res := _Probe()
    _WriteResult("OK|" . _ReprV1(_res))
} catch _e {
    _WriteResult("ERR|" . (IsObject(_e) ? _e.Message : _e))
}
ExitApp, 0
'''

# Each entry: (category, id, probe_body_inside__Probe)
PROBES_V2 = [
    # --- String builtins ---
    ("str", "StrLen_ascii", 'return StrLen("hello")'),
    ("str", "StrLen_empty", 'return StrLen("")'),
    ("str", "StrLen_unicode_bmp", 'return StrLen("ação")'),
    ("str", "StrLen_num_coercion", 'return StrLen(12345)'),
    ("str", "SubStr_basic", 'return SubStr("abcdef", 2, 3)'),
    ("str", "SubStr_neg_start", 'return SubStr("abcdef", -3)'),
    ("str", "SubStr_neg_start_neg_len", 'return SubStr("abcdef", -4, -1)'),
    ("str", "SubStr_pos_start_neg_len", 'return SubStr("abcdef", 2, -2)'),
    ("str", "SubStr_zero_start_err", 'return SubStr("abcdef", 0)'),
    ("str", "SubStr_zero_len", 'return SubStr("abcdef", 2, 0)'),
    ("str", "SubStr_oob_start", 'return SubStr("abc", 10)'),
    ("str", "InStr_basic", 'return InStr("hello world", "lo")'),
    ("str", "InStr_case_insensitive", 'return InStr("Hello", "ELL")'),
    ("str", "InStr_case_sensitive_miss", 'return InStr("Hello", "ELL", true)'),
    ("str", "InStr_neg_start_rev", 'return InStr("abcabc", "ab", false, -1)'),
    ("str", "InStr_occurrence_2", 'return InStr("ababa", "a", false, 1, 2)'),
    ("str", "InStr_occurrence_neg2", 'return InStr("ababa", "a", false, -1, -2)'),
    ("str", "InStr_empty_needle_err", 'return InStr("abc", "")'),
    ("str", "InStr_zero_start_err", 'return InStr("abc", "a", false, 0)'),
    ("str", "StrReplace_count", 'c := 0\nr := StrReplace("aba", "a", "x",, &c)\nreturn r . ":" . c'),
    ("str", "StrReplace_limit", 'c := 0\nr := StrReplace("aaaa", "a", "b", false, &c, 2)\nreturn r . ":" . c'),
    ("str", "StrReplace_empty_needle_err", 'return StrReplace("abc", "", "x")'),
    ("str", "StrSplit_basic", 'return StrSplit("a,b,,c", ",")'),
    ("str", "StrSplit_omit_chars", 'return StrSplit(" a , b ", ",", " ")'),
    ("str", "StrSplit_max_parts", 'return StrSplit("a:b:c:d", ":",, 2)'),
    ("str", "StrSplit_empty_delim", 'return StrSplit("abc")'),
    ("str", "Trim_default_ws", 'return Trim(" `t`r`nabc`n`r`t ")'),
    ("str", "LTrim_RTrim_custom", 'return LTrim("xxabxx", "x") . "|" . RTrim("xxabxx", "x")'),
    ("str", "Format_positional_fmt", 'return Format("{2}:{1:04d}:{3:.2f}", 7, "x", 3.14159)'),
    ("str", "Format_hex_upper", 'return Format("0x{:04X}", 255)'),
    ("str", "Ord_Chr_roundtrip", 'return Ord("A") . ":" . Chr(66) . ":" . Ord("")'),
    ("str", "StrCase_lower_upper_title", 'return StrLower("AbC") . "|" . StrUpper("AbC") . "|" . StrTitle("hello WORLD test")'),
    ("str", "StrCompare_modes", 'return StrCompare("a", "A", false) . "|" . (StrCompare("a", "A", true) > 0) . "|" . (StrCompare("a2", "a10", "Logical") < 0)'),
    ("str", "Sort_numeric_uniq_rev", 'return Sort("10,2,10,1", "N U R D,")'),

    # --- Math & Conversions ---
    ("math", "Abs_int_float_neg", 'return Abs(-42) . "|" . Abs(-3.5)'),
    ("math", "Abs_int_min_edge", 'return Abs(-9223372036854775807)'),
    ("math", "Round_neg_ndigits", 'return Round(1234, -2) . "|" . Round(3.14159, 2) . "|" . Type(Round(3.5))'),
    ("math", "Round_half_away_from_zero", 'return Round(2.5) . "|" . Round(-2.5)'),
    ("math", "Floor_Ceil_neg", 'return Floor(-2.3) . "|" . Ceil(-2.3) . "|" . Type(Floor(2.9))'),
    ("math", "Mod_floats_and_neg", 'return Mod(7, 3) . "|" . Mod(-7, 3) . "|" . Round(Mod(5.5, 2.0), 2)'),
    ("math", "Mod_zero_div_err", 'return Mod(5, 0)'),
    ("math", "Sqrt_neg_err", 'return Sqrt(-1)'),
    ("math", "Min_Max_mixed", 'return Min(5, -2, 3.5) . "|" . Max("10", 2, 8.5)'),
    ("math", "Min_no_args_err", 'return Min()'),
    ("math", "Integer_coercion", 'return Integer("0x10") . "|" . Integer(3.9) . "|" . Integer(-3.9)'),
    ("math", "Integer_bad_str_err", 'return Integer("12abc")'),
    ("math", "Float_coercion", 'return Float("3.25") . "|" . Float(7)'),
    ("math", "Number_coercion", 'return Type(Number("42")) . ":" . Type(Number("42.5")) . ":" . Type(Number("0xFF"))'),
    ("math", "Number_bad_str_err", 'return Number("xyz")'),
    ("math", "String_coercion", 'return String(42) . "|" . String(1.5)'),
    ("math", "Type_primitives", 'return Type(1) . "|" . Type(1.0) . "|" . Type("a") . "|" . Type([])'),
    ("math", "IsNumber_IsInt_IsFloat", 'return IsNumber("12.3") . IsNumber("0x10") . IsInteger("42") . IsInteger(42.0) . IsFloat(42.0) . IsFloat("3.1")'),
    ("math", "IsCharPredicates", 'return IsSpace(" `t`n") . IsAlpha("abc") . IsAlnum("a1") . IsXDigit("deadBEEF") . IsXDigit("0x10")'),
    ("math", "IntDiv_zero_err", 'return 10 // 0'),
    ("math", "Div_zero_err", 'return 10 / 0'),
    ("math", "BitShift_shifts", 'return (1 << 4) . "|" . (-16 >> 2) . "|" . (-1 >>> 60)'),
    ("math", "NullCoalesce_unset", 'a := unset\nreturn (a ?? "fb") . "|" . (0 ?? "fb") . "|" . ("" ?? "fb")'),
    ("math", "ShortCircuit_and_or", 'c := 0\nf := () => (c += 1, true)\nr := (false && f()) || (true || f())\nreturn c . "|" . r'),

    # --- Collections: Array, Map, Object ---
    ("coll", "Array_neg_index_rw", 'a := [10, 20, 30]\na[-1] := 99\nreturn a[1] . "|" . a[-1] . "|" . a[-3]'),
    ("coll", "Array_oob_err", 'a := [1, 2]\nreturn a[3]'),
    ("coll", "Array_neg_oob_err", 'a := [1, 2]\nreturn a[-3]'),
    ("coll", "Array_unset_slot_err", 'a := [1, , 3]\nreturn a.Has(1) . a.Has(2) . a.Has(3) . ":" . a[2]'),
    ("coll", "Array_Push_Pop_Insert_Remove", 'a := [1, 4]\na.InsertAt(2, 2, 3)\nx := a.RemoveAt(2)\np := a.Pop()\nreturn a.Length . ":" . x . ":" . p . ":" . a[1] . "," . a[2]'),
    ("coll", "Array_Delete_keeps_length", 'a := [10, 20, 30]\nd := a.Delete(2)\nreturn a.Length . ":" . a.Has(2) . ":" . d'),
    ("coll", "Array_Pop_empty_err", 'a := []\nreturn a.Pop()'),
    ("coll", "Array_Clone_shallow", 'inner := [1]\na := [inner]\nb := a.Clone()\nb[1].Push(2)\nb.Push(9)\nreturn a.Length . ":" . a[1].Length . ":" . b.Length'),
    ("coll", "Array_Length_resize", 'a := [1, 2, 3, 4]\na.Length := 2\na.Length := 4\nreturn a.Length . ":" . a.Has(2) . a.Has(3) . a.Has(4)'),
    ("coll", "Map_casesense_default", 'm := Map("Ab", 1)\nm.CaseSense := "Off"\nreturn m["ab"] . "|" . m.Has("AB")'),
    ("coll", "Map_casesense_on_conflict_err", 'm := Map("a", 1, "A", 2)\nm.CaseSense := false\nreturn m.Count'),
    ("coll", "Map_Default_prop", 'm := Map("a", 1)\nm.Default := "miss"\nreturn m["a"] . "|" . m["b"] . "|" . m.Has("b")'),
    ("coll", "Map_Get_default_param", 'm := Map("a", 1)\nreturn m.Get("a", 9) . "|" . m.Get("b", 9)'),
    ("coll", "Map_Get_missing_err", 'm := Map("a", 1)\nreturn m.Get("missing")'),
    ("coll", "Map_Delete_and_Clear", 'm := Map("a", 1, "b", 2)\nd := m.Delete("a")\nc := m.Count\nm.Clear()\nreturn d . ":" . c . ":" . m.Count'),
    ("coll", "Map_Clone", 'm1 := Map("a", 1)\nm2 := m1.Clone()\nm2["a"] := 99\nreturn m1["a"] . ":" . m2["a"]'),
    ("coll", "Obj_OwnProps_HasOwnProp", 'o := {a: 1, b: 2}\nreturn o.HasOwnProp("a") . o.HasOwnProp("c") . ObjOwnPropCount(o)'),
    ("coll", "Obj_DefineProp_getter_setter", 'o := {}\nb := 10\no.DefineProp("v", {Get: (this) => b, Set: (this, x) => b := x * 2})\no.v := 7\nreturn o.v . ":" . b'),
    ("coll", "Obj_GetOwnPropDesc_val", 'o := {x: 42}\nd := o.GetOwnPropDesc("x")\nreturn d.Value'),
    ("coll", "Obj_Clone_protects_base", 'class C {\n f() => 1\n}\nx := C()\ny := x.Clone()\nreturn Type(y) . ":" . y.f()'),
    ("coll", "For_custom_Call_2var", 'class Seq {\n __Enum(n) {\n  i := 0\n  return (&a, &b) => (i < 2 ? (i += 1, a := i, b := i * 10, true) : false)\n }\n}\ns := ""\nfor k, v in Seq()\n s .= k . "=" . v . ";"\nreturn s'),

    # --- RegEx ---
    ("regex", "RegExMatch_basic_and_out", 'p := RegExMatch("abc123def", "\\d+", &m)\nreturn p . ":" . m[0] . ":" . m.Pos . ":" . m.Len'),
    ("regex", "RegExMatch_groups_named", 'p := RegExMatch("2026-12-09", "(?<y>\\d+)-(\\d+)-(?<d>\\d+)", &m)\nreturn p . "|" . m["y"] . "|" . m[2] . "|" . m.d . "|" . m.Count . "|" . m.Name[1]'),
    ("regex", "RegExMatch_neg_start", 'p := RegExMatch("ab12cd34ef", "\\d+", &m, -4)\nreturn p . ":" . (IsObject(m) ? m[0] : "")'),
    ("regex", "RegExMatch_zero_start_err", 'return RegExMatch("abc", "a",, 0)'),
    ("regex", "RegExMatch_bad_pattern_err", 'return RegExMatch("abc", "[unclosed")'),
    ("regex", "RegExMatch_mark", 'RegExMatch("foo", "(?:foo(*MARK:yes))", &m)\nreturn m.Mark'),
    ("regex", "RegExReplace_refs", 'c := 0\nr := RegExReplace("a=1 b=2", "(\\w)=(\\d)", "$2->$1", &c)\nreturn r . "|" . c'),
    ("regex", "RegExReplace_dollar0_and_limit", 'c := 0\nr := RegExReplace("111", "\\d", "[$0]", &c, 2)\nreturn r . "|" . c'),
    ("regex", "RegExReplace_case_i_multiline", 'return RegExReplace("Hello`nworld", "im)^world", "AHK")'),
    ("regex", "RegExReplace_zero_start_err", 'return RegExReplace("abc", "a", "b",, -1, 0)'),

    # --- Buffer & Binary ---
    ("buf", "Buffer_size_and_resize", 'b := Buffer(8, 0xAA)\nv1 := NumGet(b, 0, "UChar")\nb.Size := 16\nreturn b.Size . ":" . v1'),
    ("buf", "NumPut_NumGet_types", 'b := Buffer(32, 0)\nNumPut("Char", -5, "UChar", 250, "Short", -300, "UShort", 60000, "Int", -100000, "UInt", 3000000000, "Float", 1.5, "Double", 2.25, b)\nreturn NumGet(b,0,"Char") . "|" . NumGet(b,1,"UChar") . "|" . NumGet(b,2,"Short") . "|" . NumGet(b,4,"UShort") . "|" . NumGet(b,6,"Int") . "|" . NumGet(b,10,"UInt") . "|" . NumGet(b,14,"Float") . "|" . NumGet(b,18,"Double")'),
    ("buf", "NumGet_oob_err", 'b := Buffer(4, 0)\nreturn NumGet(b, 2, "Int")'),
    ("buf", "NumPut_oob_err", 'b := Buffer(4, 0)\nNumPut("Int64", 1, b)'),
    ("buf", "NumGet_null_ptr_err", 'return NumGet(0, 0, "Int")'),
    ("buf", "StrPut_StrGet_utf8_utf16", 'b := Buffer(64, 0)\nn := StrPut("Olá", b, "UTF-8")\ns := StrGet(b, "UTF-8")\nb2 := Buffer(64, 0)\nn2 := StrPut("Olá", b2, "UTF-16")\ns2 := StrGet(b2, "UTF-16")\nreturn n . ":" . s . "|" . n2 . ":" . s2'),
    ("buf", "StrPut_measure_size", 'return StrPut("abc", "UTF-8") . "|" . StrPut("abc", "UTF-16")'),

    # --- Date & File ---
    ("date", "DateAdd_days_hours_seconds", 'return DateAdd("20240228120000", 2, "Days") . "|" . DateAdd("20240101230000", 2, "Hours") . "|" . DateAdd("20240101000050", 15, "Seconds")'),
    ("date", "DateDiff_units", 'return DateDiff("20240301000000", "20240228000000", "Days") . "|" . DateDiff("20240101000230", "20240101000000", "Seconds")'),
    ("date", "DateAdd_bad_date_err", 'return DateAdd("notadate", 1, "Days")'),
    ("date", "DateAdd_bad_unit_err", 'return DateAdd("20240101", 1, "Weeks")'),
    ("date", "FormatTime_custom", 'return FormatTime("20240229140509", "yyyy-MM-dd HH:mm:ss")'),
    ("file", "SplitPath_full", 'SplitPath("C:\\dir\\sub\\name.tar.gz", &fn, &dir, &ext, &noext, &drv)\nreturn fn . "|" . dir . "|" . ext . "|" . noext . "|" . drv'),
    ("file", "FileOpen_rw_seek_encoding", 'p := A_ScriptDir . "\\ahk_edge_matrix_io.txt"\ntry FileDelete(p)\nf := FileOpen(p, "w", "UTF-8")\nf.Write("ABÇ")\nf.Close()\ns := FileRead(p, "UTF-8")\nf2 := FileOpen(p, "r", "UTF-8")\nf2.Seek(1, 0)\npos := f2.Pos\nf2.Close()\nFileDelete(p)\nreturn s . "|" . pos'),
    ("file", "FileRead_missing_err", 'return FileRead(A_Temp . "\\definitely_does_not_exist_991122.txt")'),
    ("file", "FileExist_dir_and_file", 'return (FileExist(A_WinDir) != "") . "|" . FileExist(A_Temp . "\\definitely_does_not_exist_991122.txt")'),

    # --- Errors, Func, Classes, VarRef ---
    ("lang", "Error_classes_hierarchy", 'return (TypeError("x") is ValueError) . "|" . (ValueError("x") is Error) . "|" . (IndexError("x") is Error)'),
    ("lang", "Func_Bind_arity_props", 'fn := (a, b := 2, c*) => a + b + c.Length\nb := fn.Bind(10)\nreturn fn.MinParams . "|" . fn.MaxParams . "|" . fn.IsVariadic . "|" . b(5, 9, 8)'),
    ("lang", "Func_arity_err", 'fn := (a, b) => a + b\nreturn fn(1)'),
    ("lang", "VarRef_mutate", 'inc(&x) => x += 5\nv := 10\ninc(&v)\nreturn v'),
    ("lang", "VarRef_type_and_deref", 'v := 7\nr := &v\n%r% := 42\nreturn Type(r) . ":" . v'),
    ("lang", "Closure_captures_loop_or_outer", 'mk(x) => (y) => x + y\nf := mk(10)\nreturn f(5)'),
    ("lang", "Try_Catch_Else_Finally", 'log := ""\ntry {\n x := 10\n} catch {\n log .= "c"\n} else {\n log .= "e"\n} finally {\n log .= "f"\n}\nreturn log'),
    ("lang", "Switch_case_match_and_default", 'f(v) {\n switch v {\n  case 1, 2: return "low"\n  case "hi": return "greet"\n  default: return "other"\n }\n}\nreturn f(2) . "|" . f("HI") . "|" . f(9)'),
    ("lang", "Class_extends_super_prop", 'class Base {\n __New(v) {\n  this.v := v\n }\n Calc(n) => this.v + n\n}\nclass Sub extends Base {\n Calc(n) => super.Calc(n) * 2\n}\nreturn Sub(3).Calc(4)'),
    ("lang", "Recursion_and_ObjHasProp", 'class A {\n p => 99\n}\na := A()\nreturn HasProp(a, "p") . HasOwnProp(a, "p") . a.p'),

    # --- Extra edge cases ---
    ("lang", "Switch_casesense_off_and_on", 'f(cs) {\n switch "HI", cs {\n  case "hi": return "y"\n  default: return "n"\n }\n}\nreturn f("Off") . "|" . f("On") . "|" . f(false)'),
    ("str", "StrSplit_trailing_delim", 'return StrSplit("a,", ",")'),
    ("str", "SubStr_unicode_supplementary", 's := Chr(0x1F600) . "ab"\nreturn StrLen(s) . "|" . Ord(SubStr(s, 1, 1)) . "|" . Ord(SubStr(s, 2, 1)) . "|" . SubStr(s, 1, 2) . "|" . Ord(SubStr(s, 3, 1))'),
    ("str", "Format_percent_and_padding", 'return Format("{:-5s}|{:05d}", "hi", -7)'),
    ("str", "InStr_start_past_end", 'return InStr("abc", "a", false, 10)'),
    ("math", "Float_special_format_and_eq", 'return (0.1 + 0.2 = 0.3) . "|" . (Round(0.1 + 0.2, 2) = 0.3)'),
    ("math", "BitAnd_BitOr_BitXor_BitNot", 'return (0xF0 & 0x3C) . "|" . (0x0A | 0x05) . "|" . (0xFF ^ 0x0F) . "|" . (~0)'),
    ("coll", "Map_int_vs_str_keys", 'm := Map(1, "int", "1", "str")\nreturn m.Count . "|" . m[1] . "|" . m["1"]'),
    ("coll", "Array_Default_prop", 'a := [10, , 30]\na.Default := -1\nreturn a[1] . "|" . a[2] . "|" . a.Has(2)'),
    ("coll", "ObjGetBase_ObjSetBase", 'b := {k: 77}\no := {}\nObjSetBase(o, b)\nreturn (ObjGetBase(o) == b) . "|" . o.k'),
    ("regex", "RegExMatch_J_duplicate_names", 'RegExMatch("12", "(?J)(?<x>a)|(?<x>\\d+)", &m)\nreturn m.x'),
    ("buf", "Buffer_neg_size_err", 'return Buffer(-1)'),
    ("date", "DateDiff_negative_and_leap", 'return DateDiff("20230228", "20230301", "Days") . "|" . DateDiff("20240301", "20240228", "Days")'),
    ("file", "SplitPath_empty_and_unc", 'SplitPath("\\\\srv\\share\\f.txt", &fn, &dir, &ext, &noext, &drv)\nreturn fn . "|" . dir . "|" . ext . "|" . noext . "|" . drv'),
    ("lang", "Variadic_spread_call", 'sum(a, b, c) => a + b + c\narr := [2, 3]\nreturn sum(1, arr*)'),
]

PROBES_V1 = [
    # --- v1 String builtins & legacy commands (12) ---
    ("str", "v1_StrLen_SubStr_1based_0meansEnd", 'return StrLen("ação") . "|" . SubStr("abcdef", 2, 3) . "|" . SubStr("abcdef", 0) . "|" . SubStr("abcdef", -2, 2)'),
    ("str", "v1_InStr_rev_and_occ", 'return InStr("hello world", "lo") . "|" . InStr("abcabc", "ab", false, 0) . "|" . InStr("ababa", "a", false, 1, 2)'),
    ("str", "v1_StrReplace_count_limit", 'r := StrReplace("aaaa", "a", "b", c, 2)\nreturn r . ":" . c'),
    ("str", "v1_StrSplit_and_Trim", 'parts := StrSplit(" a , b , c ", ",", " ")\nreturn parts.Length() . ":" . parts[2] . "|" . Trim("xxabxx", "x")'),
    ("str", "v1_Format_Ord_Chr", 'return Format("{2}:{1:04d}", 7, "x") . "|" . Ord("A") . ":" . Chr(66)'),
    ("str", "v1_Sort_cmd", 's := "10,2,10,1"\nSort, s, N U R D,\nreturn s'),
    ("str", "v1_StringLeft_Right_Mid", 'StringLeft, l, abcdef, 2\nStringRight, r, abcdef, 2\nStringMid, m, abcdef, 2, 3\nreturn l . "|" . r . "|" . m'),
    ("str", "v1_StringGetPos_and_ErrorLevel", 's := "abcdef"\nStringGetPos, p1, s, cd\ne1 := ErrorLevel\nStringGetPos, p2, s, zz\ne2 := ErrorLevel\nreturn p1 . ":" . e1 . "|" . p2 . ":" . e2'),
    ("str", "v1_StringReplace_UseErrorLevel", 'x := "aba"\nStringReplace, out, x, a, Z, UseErrorLevel\nreturn out . ":" . ErrorLevel'),
    ("str", "v1_AutoTrim_default", 'v := "  hi  "\nLegacy = %v%\nreturn "[" . Legacy . "]"'),
    ("str", "v1_StringUpper_Lower_Title", 'StringLower, lo, AbC\nStringUpper, up, AbC\nStringUpper, ti, hello WORLD, T\nreturn lo . "|" . up . "|" . ti'),
    ("str", "v1_FormatTime", 'FormatTime, out, 20240229140509, yyyy-MM-dd HH:mm:ss\nreturn out'),

    # --- v1 Math & Coercion & Truthiness (11) ---
    ("math", "v1_Abs_Round_Floor_Ceil", 'return Abs(-42) . "|" . Round(3.14159, 2) . "|" . Floor(-2.3) . "|" . Ceil(-2.3)'),
    ("math", "v1_Mod_Min_Max", 'return Mod(7, 3) . "|" . Mod(-7, 3) . "|" . Min(5, -2, 3.5) . "|" . Max("10", 2, 8.5)'),
    ("math", "v1_quoted_string_arith_and_num", 'a := "5" + 1\nb := "0x10"\nc := b + 1\nd := 0 + "abc"\nreturn "[" . a . "]|[" . c . "]|[" . d . "]"'),
    ("math", "v1_quoted_truthiness_vs_var_vs_if", 'z := "0"\na := ("0" ? 1 : 0)\nb := ("0" . "" ? 1 : 0)\nc := (z ? 1 : 0)\nd := (!"0")\ne := 0\nif ("0")\n    e := 1\nreturn a . "|" . b . "|" . c . "|" . d . "|" . e'),
    ("math", "v1_and_or_return_bool_1_or_0", 'return ("a" && "b") . "|" . (0 || "hello") . "|" . ("" && "x")'),
    ("math", "v1_div_by_zero_returns_blank", 'x := 1 / 0\ny := 5 // 0\nreturn "[" . x . "]|[" . y . "]"'),
    ("math", "v1_unary_not_bitwise", 'x := "00"\nreturn (!x) . "|" . (!"00") . "|" . (~0) . "|" . (1 << 4)'),
    ("math", "v1_EnvAdd_EnvSub_EnvMult_EnvDiv", 'x := 10\nEnvAdd, x, 5\nEnvSub, x, 3\nEnvMult, x, 2\nEnvDiv, x, 4\nreturn x'),
    ("math", "v1_SetFormat_FloatFast", 'SetFormat, FloatFast, 0.2\nv := 1.0 + 2.345\nreturn v'),
    ("math", "v1_ternary_precedence", 'x := 2\nreturn (x = 1 ? "one" : x = 2 ? "two" : "other")'),
    ("math", "v1_concat_operator_implicit_and_dot", 'a := "hi" "!"\nb := 1 . 2\nreturn a . "|" . b'),

    # --- v1 Objects & Arrays (7) ---
    ("coll", "v1_Array_1based_and_Push_Pop", 'a := [10, 20, 30]\na.Push(40)\np := a.Pop()\nreturn a.Length() . ":" . a[1] . ":" . a[3] . ":" . p'),
    ("coll", "v1_Object_HasKey_Delete_Count", 'o := {a: 1, B: 2}\nd := o.Delete("a")\nreturn o.HasKey("b") . "|" . o.HasKey("a") . "|" . d . "|" . o.Count()'),
    ("coll", "v1_Object_int_vs_str_keys", 'o := Object(1, "int", "1", "str")\nreturn o.Count() . "|" . o[1] . "|" . o["1"]'),
    ("coll", "v1_Object_Clone_and_For", 'o := {a: 10, b: 20}\nc := o.Clone()\nc.a := 99\ns := ""\nfor k, v in o\n    s .= k . "=" . v . ";"\nreturn o.a . "|" . c.a . "|" . s'),
    ("coll", "v1_Object_InsertAt_RemoveAt", 'a := [1, 4]\na.InsertAt(2, 2, 3)\nr := a.RemoveAt(2)\nreturn a.Length() . ":" . r . ":" . a[2]'),
    ("coll", "v1_auto_vivify_nested_key", 'o := {}\no["a", "b"] := 77\nreturn o["a"]["b"]'),
    ("coll", "v1_missing_key_is_blank", 'o := {a: 1}\nreturn "[" . o["missing"] . "]"'),

    # --- v1 RegEx (4) ---
    ("regex", "v1_RegExMatch_default_and_O_mode", 'p1 := RegExMatch("abc123def", "\\d+", m1)\np2 := RegExMatch("abc456def", "O)(\\d+)", m2)\nreturn p1 . ":" . m1 . "|" . p2 . ":" . m2[1] . ":" . m2.Pos(1) . ":" . m2.Len(1)'),
    ("regex", "v1_RegExMatch_pseudo_array", 'p := RegExMatch("2026-12-09", "(\\d+)-(\\d+)", g)\nreturn p . "|" . g . "|" . g1 . "|" . g2'),
    ("regex", "v1_RegExReplace_refs_and_ErrorLevel", 'r := RegExReplace("a=1 b=2", "(\\w)=(\\d)", "$2->$1", cnt)\nreturn r . "|" . cnt . "|" . ErrorLevel'),
    ("regex", "v1_RegExMatch_zero_start_from_end", 'return RegExMatch("abc12", "\\d+", m, 0) . ":" . m'),

    # --- v1 Language, Func/BoundFunc, ByRef, Try/Catch, Pseudo-arrays (8) ---
    ("lang", "v1_Func_BoundFunc_Call", 'f := Func("_HelperAdd")\nb := f.Bind(10)\nreturn f.Name . "|" . f.MinParams . "|" . f.MaxParams . "|" . b.Call(5)'),
    ("lang", "v1_ByRef_swap", 'a := 3\nb := 9\n_SwapV1(a, b)\nreturn a . "|" . b'),
    ("lang", "v1_Variadic_and_spread", 'arr := [2, 3, 4]\nreturn _SumV1(1, arr*)'),
    ("lang", "v1_Try_Catch_Finally_Throw", 'log := ""\ntry {\n    log .= "t"\n    throw Exception("boom", -1, "ex")\n} catch e {\n    log .= "|c:" . e.Message\n} finally {\n    log .= "|f"\n}\nreturn log'),
    ("lang", "v1_ErrorLevel_commands_and_return", 'EnvSet, _AHK_V1_EM_TEST, 123\nEnvGet, got, _AHK_V1_EM_TEST\nreturn got . "|" . ErrorLevel'),
    ("lang", "v1_Switch_default_case_insensitive", 'v := "HI"\nsw := "no"\nswitch v {\ncase "hi": sw := "yes"\ndefault: sw := "def"\n}\nreturn sw'),
    ("lang", "v1_StringSplit_cmd_pseudo_array", 'StringSplit, p, % "a,b,c", `,\nreturn p0 . "|" . p1 . "|" . p2 . "|" . p3'),
    ("lang", "v1_Global_assume_local_and_static", 'return _StaticCtr() . "|" . _StaticCtr() . "|" . _StaticCtr()'),
]

V1_HELPERS = r'''
_HelperAdd(a, b := 2) {
    return a + b
}
_SwapV1(ByRef a, ByRef b) {
    t := a
    a := b
    b := t
}
_SumV1(args*) {
    total := 0
    for _, v in args
        total += v
    return total
}
_StaticCtr() {
    static n := 0
    n += 1
    return n
}
'''


def run_one(args):
    dialect, cat, pid, body, exe_path, extra_flags = args
    tmp_root = _win_temp_root() if _is_wsl_win_exe(exe_path) else None
    d = tempfile.mkdtemp(prefix="ahk_em_", dir=tmp_root)
    try:
        script_path = Path(d) / "probe.ahk"
        out_path = Path(d) / "out.txt"
        target_out = _to_win_path(out_path) if _is_wsl_win_exe(exe_path) else str(out_path)
        target_script = _to_win_path(script_path) if _is_wsl_win_exe(exe_path) else str(script_path)

        indented = "\n".join("    " + ln for ln in body.splitlines())
        prelude = PRELUDE_V2 if dialect == "v2" else PRELUDE_V1
        helpers = "" if dialect == "v2" else V1_HELPERS
        src = (
            prelude.replace("__OUT_PATH__", target_out.replace("\\", "\\\\"))
            + helpers
            + "\n_Probe() {\n"
            + indented
            + "\n}\n"
        )
        script_path.write_text(src, encoding="utf-8-sig" if dialect == "v1" else "utf-8")
        cmd = [str(exe_path), *extra_flags, target_script]
        try:
            proc = subprocess.run(
                cmd,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=20,
            )
        except subprocess.TimeoutExpired:
            return ("TIMEOUT", "")
        if out_path.is_file():
            return ("RUN", out_path.read_text(encoding="utf-8-sig", errors="replace").strip())
        err = proc.stderr.decode("utf-8", errors="replace").strip()
        out = proc.stdout.decode("utf-8", errors="replace").strip()
        return (f"LOADFAIL({proc.returncode})", err or out)
    finally:
        shutil.rmtree(d, ignore_errors=True)


def normalize_result(kind, payload):
    if kind != "RUN":
        return (kind, payload.splitlines()[0] if payload else "")
    parts = payload.split("|", 3)
    if parts[0] == "ERR" and len(parts) >= 2:
        # Compare ERR|<class_or_message_head>
        return ("ERR", parts[1])
    return tuple(parts)


def run_suite(
    dialect: str,
    probes: list[tuple[str, str, str]],
    oracle_exe: Path,
    oracle_flags: list[str],
    rust_exe: Path,
    rust_flags: list[str],
    cat_filter: str,
) -> tuple[int, list[tuple[str, str, str, str, str, str]]]:
    selected = [p for p in probes if not cat_filter or p[0] == cat_filter]
    print(f"[{dialect}] Running {len(selected)} edge-case probes against {oracle_exe.name} vs {rust_exe.name}...")

    tasks = []
    for cat, pid, body in selected:
        tasks.append((dialect, cat, pid, body, oracle_exe, oracle_flags))
        tasks.append((dialect, cat, pid, body, rust_exe, rust_flags))

    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(run_one, tasks))

    mismatches = []
    passed = 0
    for idx, (cat, pid, _body) in enumerate(selected):
        v_kind, v_pay = results[2 * idx]
        r_kind, r_pay = results[2 * idx + 1]
        vn = normalize_result(v_kind, v_pay)
        rn = normalize_result(r_kind, r_pay)

        same = False
        if vn == rn:
            same = True
        elif vn[0] == "ERR" and rn[0] == "ERR" and (vn[1] == rn[1] or dialect == "v1"):
            same = True
        elif vn[0].startswith("LOADFAIL") and rn[0].startswith("LOADFAIL"):
            same = True

        if same:
            passed += 1
        else:
            mismatches.append((cat, pid, v_kind, v_pay, r_kind, r_pay))

    print(f"[{dialect}] Summary: {passed}/{len(selected)} passed, {len(mismatches)} mismatch(es)")
    for cat, pid, vk, vp, rk, rp in mismatches:
        print(f"MISMATCH [{dialect}/{cat}] {pid}")
        print(f"  vanilla ({vk}): {vp}")
        print(f"  rust    ({rk}): {rp}")
    return len(selected), mismatches


def main():
    ap = argparse.ArgumentParser(description="Differential edge-case matrix (v1/v2 oracles vs Rust ahk).")
    ap.add_argument("--dialect", choices=("v1", "v2", "both"), default="both", help="Which dialect matrix to run.")
    ap.add_argument("--cat", default="", help="Filter category prefix")
    ap.add_argument("--v1", default=None, help="Path to official AutoHotkey v1 AutoHotkeyU64.exe")
    ap.add_argument("--v2", default=None, help="Path to official AutoHotkey v2 AutoHotkey64.exe")
    ap.add_argument("--rust", default=None, help="Path to Rust ahk executable")
    args = ap.parse_args()

    rust_exe = find_rust_ahk(args.rust)
    if rust_exe is None:
        print("ERROR: Rust ahk binary not found. Pass --rust or build target/debug/ahk.exe.", file=sys.stderr)
        return 2

    total_mismatches = 0
    if args.dialect in ("v1", "both"):
        v1_exe = find_v1_oracle(args.v1)
        if v1_exe is None:
            print("ERROR: Official v1 oracle not found. Pass --v1.", file=sys.stderr)
            return 2
        _, mm1 = run_suite(
            "v1",
            PROBES_V1,
            v1_exe,
            ["/ErrorStdOut"],
            rust_exe,
            ["--dialect=v1", "--auto-ok"],
            args.cat,
        )
        total_mismatches += len(mm1)

    if args.dialect in ("v2", "both"):
        v2_exe = find_v2_oracle(args.v2)
        if v2_exe is None:
            print("ERROR: Official v2 oracle not found. Pass --v2.", file=sys.stderr)
            return 2
        _, mm2 = run_suite(
            "v2",
            PROBES_V2,
            v2_exe,
            ["/ErrorStdOut=UTF-8"],
            rust_exe,
            ["--auto-ok"],
            args.cat,
        )
        total_mismatches += len(mm2)

    return 1 if total_mismatches else 0


if __name__ == "__main__":
    sys.exit(main())
