#!/usr/bin/env python3
"""Reusable Zero-Popup Context Matrix & Surface Parity Harness for AutoHotkey (v2 & v2.1).

Generates batched self-contained AHK scripts from `--surface --json` plus 4 systematic suites:
  - Suite A: Full surface metadata & reflection (functions, commands, classes, methods, variables)
  - Suite B: Function x 9 Parser/Runtime Contexts matrix (expr, command, FastExpr loop, closure,
             class/static/param-prop, first-class/Bind/spread, v2.1 unset, error shapes, nested)
  - Suite C: VarRef (&out) scope & error side-effect matrix (local, assigned, captured, global)
  - Suite D: Parser & grammar edge-case matrix (check accept/reject + run semantics)

Zero desktop popups: vanilla runs ONLY via ahk-mcp `probe_matrix` (`mode="run"`/`"check"`), and
local Rust verification runs via `target/release/ahk.exe --mcp` over stdio JSON-RPC.
"""

import argparse
import collections
import json
import os
import re
import subprocess
import sys

RUST_AHK_DEFAULT = os.path.join(
    os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))),
    "target",
    "release",
    "ahk.exe",
)

# Helper prelude embedded in every runtime batch script.
RUNTIME_PRELUDE = r'''_Repr(v) {
    if !IsSet(v)
        return "unset"
    t := Type(v)
    if (t = "String")
        return StrReplace(StrReplace(StrReplace(StrReplace(v, "`r", "\r"), "`n", "\n"), "`t", "\t"), "|", "\x7c")
    if (t = "Integer")
        return String(v)
    if (t = "Float")
        return String(Round(v, 6))
    if (t = "Array") {
        s := "["
        for i, item in v {
            if (i > 1)
                s .= ","
            s .= IsSet(item) ? _Repr(item) : "unset"
        }
        return s . "]"
    }
    if (t = "Map") {
        arr := []
        for k, val in v
            arr.Push(_Repr(k) . "=" . _Repr(val))
        return "{" . _Join(arr, ",") . "}"
    }
    if (v is Func)
        return "Func:" . v.Name
    if (v is Class)
        return "Class:" . v.Prototype.__Class
    if (t = "RegExMatchInfo")
        return "Match(" . v.Pos . "," . v.Len . "," . v[0] . ")"
    if (t = "Buffer")
        return "Buf(" . v.Size . ")"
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

_Out := ""
_Emit(id, status, payload) {
    global _Out
    _Out .= "CASE|" . id . "|" . status . "|" . payload . "`n"
}
'''

RUNTIME_EPILOGUE = '''FileAppend(_Out, "*", "UTF-8")
'''

SUITE_A_HELPERS = r'''_ChkFn(cid, fn) {
    if (fn is Func)
        _Emit(cid, "OK", Type(fn) . "|" . fn.Name . "|" . fn.MinParams . "|" . fn.MaxParams . "|" . fn.IsVariadic . "|" . fn.IsBuiltIn)
    else
        _Emit(cid, "OK", Type(fn))
}
_ChkCls(cid, cls) {
    _Emit(cid, "OK", Type(cls) . "|" . cls.Prototype.__Class . "|" . ObjGetBase(cls).__Class)
}
_ChkMeth(cid, cls, m_name) {
    try {
        _p := cls.Prototype
        if _p.HasMethod(m_name) {
            _m := _p.GetMethod(m_name)
            _Emit(cid, "OK", "proto|" . Type(_m) . "|" . _m.MinParams . "|" . _m.MaxParams . "|" . _m.IsVariadic . "|" . _m.IsBuiltIn)
        } else if cls.HasMethod(m_name) {
            _m := cls.GetMethod(m_name)
            _Emit(cid, "OK", "static|" . Type(_m) . "|" . _m.MinParams . "|" . _m.MaxParams . "|" . _m.IsVariadic . "|" . _m.IsBuiltIn)
        } else if _p.HasProp(m_name) {
            _Emit(cid, "OK", "prop")
        } else {
            _Emit(cid, "MISSING", "not_found")
        }
    } catch as _e {
        _Emit(cid, "ERR", _e.__Class)
    }
}
'''

# Control-flow keywords or symbols in `--surface` that are not standalone expression values in v2.0/v2.1.
NON_VALUE_SURFACE_NAMES_V2 = {
    "throw",
    "break",
    "continue",
    "else",
    "finally",
    "for",
    "goto",
    "if",
    "loop",
    "return",
    "switch",
    "try",
    "until",
    "while",
}
NON_VALUE_SURFACE_NAMES_V21 = NON_VALUE_SURFACE_NAMES_V2 - {"throw"}

# Variables whose runtime *value* is host/PID/time-dependent, so Suite A only validates `IsSet` + `Type`.
SKIP_VAR_CHECK = {
    "Clipboard",
    "A_Clipboard",
    "ErrorLevel",
}

# Representative classes whose prototypes/methods can be safely instantiated or queried on `--surface`.
CLASS_METHOD_NON_VALUE_OR_ALT = {
    # Class methods only vs prototype methods — handled via `HasMethod` checks on both `Cls` and `Cls.Prototype`.
}


def load_surface(rust_bin: str, dialect: str) -> dict:
    args = [rust_bin]
    if dialect == "v2.1":
        args.append("--dialect=v2.1")
    args += ["--surface", "--json"]
    out = subprocess.check_output(args, stdin=subprocess.DEVNULL, text=True)
    return json.loads(out)


def _chunk(items, size):
    for i in range(0, len(items), size):
        yield items[i : i + size]


def _make_run_batch(batch_id: str, header: str, body_lines: list[str]) -> dict:
    parts = []
    if header:
        parts.append(header.rstrip())
    parts.append(RUNTIME_PRELUDE.strip())
    parts.extend(body_lines)
    parts.append(RUNTIME_EPILOGUE.strip())
    return {"id": batch_id, "source": "\n".join(parts) + "\n"}


# ---------------------------------------------------------------------------
# Suite A: Full Surface Metadata & Reflection (functions, commands, classes, methods, vars)
# ---------------------------------------------------------------------------
def build_suite_a(surface: dict, dialect: str) -> list[dict]:
    req_header = "#Requires AutoHotkey v2.0" if dialect == "v2" else "#Requires AutoHotkey >=2.1-alpha"
    non_values = NON_VALUE_SURFACE_NAMES_V2 if dialect == "v2" else NON_VALUE_SURFACE_NAMES_V21
    prefix = "v2" if dialect == "v2" else "v21"

    fn_entries = [
        e for e in surface["entries"]
        if e["kind"] in ("function", "command") and e["name"].lower() not in non_values
    ]
    cls_entries = [e for e in surface["entries"] if e["kind"] == "class"]
    meth_entries = [e for e in surface["entries"] if e["kind"] == "method"]
    var_entries = [
        e for e in surface["entries"]
        if e["kind"] == "variable" and e["name"] not in SKIP_VAR_CHECK
    ]

    batches = []

    # 1. Functions & commands metadata (~120 per script, compact via _ChkFn)
    for b_idx, group in enumerate(_chunk(fn_entries, 120), 1):
        lines = [SUITE_A_HELPERS.strip()]
        for e in group:
            name = e["name"]
            cid = f"A_fn_{prefix}_{name}"
            lines.append(f'try _ChkFn("{cid}", {name})\ncatch as _e\n    _Emit("{cid}", "ERR", _e.__Class)')
        batches.append(_make_run_batch(f"{prefix}_meta_fn_{b_idx}", req_header, lines))

    # 2. Classes metadata + prototype check (all in 1 script)
    lines = [SUITE_A_HELPERS.strip()]
    for e in cls_entries:
        name = e["name"]
        cid = f"A_cls_{prefix}_{name}"
        lines.append(f'try _ChkCls("{cid}", {name})\ncatch as _e\n    _Emit("{cid}", "ERR", _e.__Class)')
    batches.append(_make_run_batch(f"{prefix}_meta_cls_1", req_header, lines))

    # 3. Class methods metadata (~120 per script, compact via _ChkMeth)
    for b_idx, group in enumerate(_chunk(meth_entries, 120), 1):
        lines = [SUITE_A_HELPERS.strip()]
        for e in group:
            cls_name = e["class"]
            m_name = e["name"]
            cid = f"A_meth_{prefix}_{cls_name}_{m_name}"
            lines.append(f'try _ChkMeth("{cid}", {cls_name}, "{m_name}")\ncatch as _e\n    _Emit("{cid}", "ERR", _e.__Class)')
        batches.append(_make_run_batch(f"{prefix}_meta_meth_{b_idx}", req_header, lines))

    # 4. Built-in variables existence & Type
    for b_idx, group in enumerate(_chunk(var_entries, 140), 1):
        lines = []
        for e in group:
            raw = e["name"]
            vname = raw if raw.startswith("A_") else f"A_{raw}"
            cid = f"A_var_{prefix}_{vname}"
            lines.append(f'try _Emit("{cid}", "OK", IsSet({vname}) . "|" . (IsSet({vname}) ? Type({vname}) : "unset"))\ncatch as _e\n    _Emit("{cid}", "ERR", _e.__Class)')
        batches.append(_make_run_batch(f"{prefix}_meta_var_{b_idx}", req_header, lines))

    # 5. Representative .Bind() & arity error matrix across built-ins
    arity_specs = [
        ("Abs", "Abs()", "Abs(1, 2)"),
        ("SubStr", 'SubStr("abc")', 'SubStr("abc", 1, 2, 3)'),
        ("InStr", 'InStr("abc")', 'InStr("abc", "a", 0, 1, 1, 9)'),
        ("StrReplace", 'StrReplace("a")', 'StrReplace("a", "b", "c", 0, &c, 1, 2)'),
        ("StrSplit", 'StrSplit()', 'StrSplit("a", ",", "", 1, 2)'),
        ("Format", 'Format()', None),
        ("Round", 'Round()', 'Round(1.5, 1, 2)'),
        ("Min", 'Min()', None),
        ("Max", 'Max()', None),
        ("Ord", 'Ord()', 'Ord("a", 2)'),
        ("Chr", 'Chr()', 'Chr(65, 2)'),
        ("StrCompare", 'StrCompare("a")', 'StrCompare("a", "b", 0, 1)'),
        ("VerCompare", 'VerCompare("1.0")', 'VerCompare("1.0", "1.0", 0)'),
        ("Buffer", None, 'Buffer(4, 0, 1)'),
        ("NumGet", 'NumGet(Buffer(4))', 'NumGet(Buffer(4), 0, "Int", 1)'),
        ("NumPut", 'NumPut("Int")', None),
        ("RegExMatch", 'RegExMatch("a")', 'RegExMatch("a", "a", &m, 1, 2)'),
        ("RegExReplace", 'RegExReplace("a")', 'RegExReplace("a", "a", "b", &c, 1, 1, 2)'),
        ("SplitPath", 'SplitPath()', 'SplitPath("a", &n, &d, &x, &no, &dr, 9)'),
        ("DateAdd", 'DateAdd("20250101")', 'DateAdd("20250101", 1, "D", 2)'),
        ("DateDiff", 'DateDiff("20250101", "20250101")', 'DateDiff("20250101", "20250101", "D", 2)'),
    ]
    lines = []
    for name, too_few, too_many in arity_specs:
        if too_few:
            ind_call = too_few.replace(f"{name}(", "_fn(", 1)
            lines.append(
                f'try {{\n'
                f'    _fn := {name}\n'
                f'    _r := {ind_call}\n'
                f'    _Emit("A_arity_{prefix}_{name}_few", "OK", _Repr(_r))\n'
                f'}} catch as _e {{\n'
                f'    _Emit("A_arity_{prefix}_{name}_few", "ERR", _e.__Class)\n'
                f'}}'
            )
        if too_many:
            ind_call = too_many.replace(f"{name}(", "_fn(", 1)
            lines.append(
                f'try {{\n'
                f'    _fn := {name}\n'
                f'    _r := {ind_call}\n'
                f'    _Emit("A_arity_{prefix}_{name}_many", "OK", _Repr(_r))\n'
                f'}} catch as _e {{\n'
                f'    _Emit("A_arity_{prefix}_{name}_many", "ERR", _e.__Class)\n'
                f'}}'
            )
    batches.append(_make_run_batch(f"{prefix}_meta_arity_1", req_header, lines))
    return batches


# ---------------------------------------------------------------------------
# Suite B: Function x 9 Parser/Runtime Contexts Matrix
# ---------------------------------------------------------------------------
# Each spec: dict with id, setup (optional lines before target expr), expr (evaluated expression),
# optional cmd_stmt (command-style call assigning to `_cr` via helper or mutating var),
# optional fn_name & args (for first-class / Bind / spread),
# optional hole_fn & hole_args (for omitted middle/leading optional arg `.Bind(, x)`),
# optional err_expr (for Catch e.__Class|e.What),
# optional v21_only (bool)
CTX_SPECS = [
    # Strings & RegEx
    {"id": "StrLen", "expr": 'StrLen("ação123")', "fn": "StrLen", "args": ['"ação123"'], "err": 'StrLen([])'},
    {"id": "SubStr_neg", "expr": 'SubStr("abcdef", -4, -1)', "fn": "SubStr", "args": ['"abcdef"', "-4", "-1"], "err": 'SubStr("abc", 0)'},
    {"id": "SubStr_omit_len", "expr": 'SubStr("abcdef", 3)', "fn": "SubStr", "args": ['"abcdef"', "3"], "hole": ("SubStr", ['"abcdef"', "", "2"])},
    {"id": "InStr_rev", "expr": 'InStr("ababa", "a", false, -1, 2)', "fn": "InStr", "args": ['"ababa"', '"a"', "false", "-1", "2"], "err": 'InStr("abc", "")'},
    {"id": "StrReplace_basic", "expr": 'StrReplace("foo bar foo", "foo", "baz")', "fn": "StrReplace", "args": ['"foo bar foo"', '"foo"', '"baz"'], "err": 'StrReplace("a", "", "b")'},
    {"id": "StrSplit_omit", "expr": 'StrSplit(" a : b : c ", ":", " ")', "fn": "StrSplit", "args": ['" a : b : c "', '":"', '" "'], "hole": ("StrSplit", ['" a : b "', "", '" "'])},
    {"id": "Trim_ws", "expr": 'Trim(" `t`r`nabc`n ")', "fn": "Trim", "args": ['" `t`r`nabc`n "']},
    {"id": "LTrim_RTrim", "expr": 'LTrim("xxabyy", "x") . "|" . RTrim("xxabyy", "y")', "fn": "LTrim", "args": ['"xxabyy"', '"x"']},
    {"id": "StrCase", "expr": 'StrLower("AbC") . "|" . StrUpper("AbC") . "|" . StrTitle("hello WORLD")', "fn": "StrTitle", "args": ['"hello WORLD"']},
    {"id": "StrCompare_logical", "expr": '(StrCompare("a2", "a10", "Logical") < 0) . "|" . StrCompare("a", "A", false)', "fn": "StrCompare", "args": ['"a"', '"A"', "false"]},
    {"id": "Format_fmt", "expr": 'Format("{2}:{1:04d}:{3:.2f}:0x{:X}", 7, "ok", 3.14159, 255)', "fn": "Format", "args": ['"{1}:{2}"', "7", '"ok"'], "err": 'Format("{9}", 1)'},
    {"id": "Ord_Chr", "expr": 'Ord("A") . "|" . Chr(66) . "|" . Ord("")', "fn": "Ord", "args": ['"A"'], "err": 'Chr(-1)'},
    {"id": "Sort_opts", "expr": 'Sort("10,2,10,1", "N U R D,")', "fn": "Sort", "args": ['"10,2,10,1"', '"N U R D,"'], "err": 'Sort("a,b", "Dx")'},
    {"id": "VerCompare", "expr": '(VerCompare("2.1-alpha.40", "2.1-alpha.9") > 0) . "|" . VerCompare("2.0", "2.0.0")', "fn": "VerCompare", "args": ['"2.0.33"', '"2.0.19"']},
    {"id": "RegExMatch_match", "expr": '(RegExMatch("id=42", "(\\w+)=(\\d+)", &_m) ? _m[1] . ":" . _m[2] : "0")', "fn": "RegExMatch", "args": ['"id=42"', '"\\\\d+"'], "err": 'RegExMatch("a", "[unclosed")'},
    {"id": "RegExReplace_fn", "expr": 'RegExReplace("a1b22", "\\d+", "[$0]")', "fn": "RegExReplace", "args": ['"a1b22"', '"\\\\d+"', '"X"'], "err": 'RegExReplace("a", "[unclosed", "x")'},
    # Math & Conversions
    {"id": "Abs_mix", "expr": 'Abs(-42) . "|" . Abs(-3.5)', "fn": "Abs", "args": ["-42"], "err": 'Abs("nope")'},
    {"id": "Round_edges", "expr": 'Round(1234, -2) . "|" . Round(2.5) . "|" . Round(-2.5) . "|" . Type(Round(3.5))', "fn": "Round", "args": ["3.14159", "2"], "err": 'Round("nope")'},
    {"id": "Floor_Ceil", "expr": 'Floor(-2.3) . "|" . Ceil(-2.3) . "|" . Type(Floor(2.9))', "fn": "Floor", "args": ["-2.3"], "err": 'Ceil("nope")'},
    {"id": "Mod_neg", "expr": 'Mod(-7, 3) . "|" . Mod(7, -3) . "|" . Round(Mod(5.5, 2.0), 2)', "fn": "Mod", "args": ["-7", "3"], "err": 'Mod(5, 0)'},
    {"id": "Sqrt_Trig", "expr": 'Round(Sqrt(9), 2) . "|" . Round(Sin(0), 2) . "|" . Round(Cos(0), 2) . "|" . Round(ATan(1) * 4, 4)', "fn": "Sqrt", "args": ["9"], "err": 'Sqrt(-1)'},
    {"id": "Min_Max", "expr": 'Min(5, -2, 3.5) . "|" . Max("10", 2, 8.5)', "fn": "Max", "args": ["5", "-2", "9"], "err": 'Min("a", 1)'},
    {"id": "Integer_Float_String", "expr": 'Integer("0x10") . "|" . Integer(-3.9) . "|" . Float("2.5") . "|" . String(42)', "fn": "Integer", "args": ['"0x10"'], "err": 'Integer("12abc")'},
    {"id": "Number_IsPreds", "expr": 'Number("3.5") . "|" . IsInteger(5) . "|" . IsFloat(5.0) . "|" . IsNumber("42") . "|" . IsObject([])', "fn": "IsNumber", "args": ['"42"']},
    # Dates & Paths
    {"id": "DateAdd_Diff", "expr": 'DateAdd("20240228000000", 2, "Days") . "|" . DateDiff("20240301", "20240228", "Days")', "fn": "DateAdd", "args": ['"20240228"', "2", '"Days"'], "err": 'DateAdd("bad", 1, "D")'},
    {"id": "FormatTime", "expr": 'FormatTime("20210101", "yyyy-MM-dd YWeek")', "fn": "FormatTime", "args": ['"20210101"', '"yyyy-MM-dd"']},
    {"id": "SplitPath_fn", "expr": '((SplitPath("C:\\dir\\sub\\file.txt", &_sn, &_sd, &_se, &_sb, &_sv)), _sn . "|" . _sd . "|" . _se . "|" . _sb . "|" . _sv)'},
    # Collections & Objects
    {"id": "Array_ops", "setup": '_a := [10, 20, 30]', "expr": '(_a.Push(40), _a.Length . "|" . _a[-1] . "|" . _a.Pop() . "|" . _a.Has(2) . "|" . _a.Get(2))', "err": '[1].Get(9)'},
    {"id": "Array_InsertRemove", "setup": '_a := [1, 3]', "expr": '(_a.InsertAt(2, 2), _r := _a.RemoveAt(1), _r . "|" . _a.Length . "|" . _a[1])', "err": '[1].RemoveAt(9)'},
    {"id": "Map_ops", "setup": '_m := Map("a", 1, "B", 2)', "expr": '(_m.Has("A") . "|" . _m.Get("A") . "|" . _m.Get("missing", 99) . "|" . _m.Delete("b") . "|" . _m.Count)', "err": 'Map().Get("x")'},
    {"id": "Object_Props", "setup": '_o := {x: 10}', "expr": '(_o.DefineProp("Y", {get: (this) => this.x + 5}), _o.HasProp("Y") . "|" . _o.Y . "|" . ObjOwnPropCount(_o))', "err": '{}.GetMethod("nope")'},
    {"id": "Object_DefineProp_Call", "setup": '_o := {}', "expr": '(_o.DefineProp("F", {call: (this, a) => a * 2}), _o.HasMethod("F") . "|" . _o.F(21))'},
    {"id": "Object_Base", "setup": '_x := {}', "expr": '(ObjSetBase(_x, _CM_B.Prototype), _x.HasBase(_CM_B.Prototype) . "|" . (ObjGetBase(_x) == _CM_B.Prototype) . "|" . _x.M())', "err": 'ObjSetBase({}, 123)'},
    {"id": "Buffer_NumGetPut", "setup": '_b := Buffer(16, 0)', "expr": '(NumPut("Int", -123, "Double", 2.5, _b, 0), NumGet(_b, 0, "Int") . "|" . Round(NumGet(_b, 4, "Double"), 2))', "err": 'NumGet(Buffer(2), 0, "Int")'},
    {"id": "StrPut_StrGet", "setup": '_sb := Buffer(32, 0)', "expr": '(_n := StrPut("hi ação", _sb, "UTF-8"), _n . "|" . StrGet(_sb, "UTF-8"))'},
    {"id": "Func_Bind_Call", "setup": '_add(a := 1, b := 2, c := 3) => a . "|" . b . "|" . c\n_bf := _add.Bind(, 20)', "expr": '_bf(10, 30) . "|" . _bf() . "|" . _add.IsOptional(1) . "|" . _bf.Name'},
    {"id": "ObjBindMethod_fn", "setup": '_obj := {v: 5}\n_obj.DefineProp("Inc", {call: (this, d := 1) => this.v + d})', "expr": 'ObjBindMethod(_obj, "Inc", 4)()' },
    {"id": "Error_types", "expr": 'ValueError("bad", -1, "ex").__Class . "|" . IndexError("oob").HasBase(ValueError.Prototype)'},
    {"id": "v21_Struct_Array_Ptr", "expr": '(_ptcls := _CM_PT[2], _ptarr := _ptcls(), _ptarr[1].x := 7, _ptarr[2].y := 9, _p := _CM_PT.Ptr(), _p.Value := ObjGetDataPtr(_ptarr), Type(_ptcls) . "|" . Type(_ptarr) . "|" . ObjGetDataSize(_ptarr) . "|" . _p.y . "|" . (_ptarr is Struct.Array))', "v21_only": True},
    {"id": "v21_CallbackCreate", "setup": '_cb(x, y) => x + y', "expr": 'IsInteger(CallbackCreate(_cb, , [Int32, Int32, Int32]))', "v21_only": True, "err": 'CallbackCreate("not_a_func")'},
]

# Command-syntax statement probes (without parens, testing parser command-mode calls).
CMD_PROBES = [
    ("SplitPath_cmd", 'SplitPath "C:\\dir\\a.txt", &outN, &outD, &outE\nv := outN . "|" . outD . "|" . outE', "v"),
    ("StrReplace_cmd", 'StrReplace "aba", "a", "z",, &cnt\nv := cnt', "v"),
    ("RegExMatch_cmd", 'RegExMatch "k=99", "\\d+", &m\nv := m[0]', "v"),
    ("RegExReplace_cmd", 'RegExReplace "a1b2", "\\d", "X", &c\nv := c', "v"),
]


def _make_expr_body(spec: dict, context_kind: str, dialect: str, req_prefix: str) -> str:
    cid = f"B_{context_kind}_{dialect}_{spec['id']}"
    setup = spec.get("setup", "")
    expr = spec["expr"]
    setup_indented = "\n    ".join(setup.splitlines()) if setup else ""

    if context_kind == "top_expr":
        body = f'{setup}\n_res := ({expr})\n_Emit("{cid}", "OK", _Repr(_res))'
    elif context_kind == "fn_loop_fast":
        # Wrapping inside a function with `Loop 2` triggers FastStmt / FastExpr compilation.
        fn_name = f"_FnFast_{spec['id']}"
        inner_setup = "\n        ".join(setup.splitlines()) if setup else ""
        helper = (
            f"{fn_name}() {{\n"
            + f"    _acc := \"\"\n"
            + f"    Loop 2 {{\n"
            + (f"        {inner_setup}\n" if inner_setup else "")
            + f"        _v := ({expr})\n"
            + f"        if (A_Index = 2)\n"
            + f"            _acc := _Repr(_v)\n"
            + f"    }}\n"
            + f"    return _acc\n"
            + f"}}"
        )
        return f'try {{\n{helper}\n_Emit("{cid}", "OK", {fn_name}())\n}} catch as _e {{\n_Emit("{cid}", "ERR", _e.__Class)\n}}'
    elif context_kind == "fat_arrow_closure":
        body = (
            f'{setup}\n'
            f'_tag := "C"\n'
            f'_cl := () => _tag . ":" . _Repr(({expr}))\n'
            f'_Emit("{cid}", "OK", _cl())'
        )
    elif context_kind == "class_method":
        cls = f"_Cls_{spec['id']}"
        return (
            f'try {{\n'
            f'class {cls} {{\n'
            f'    static CallIt() {{\n'
            + (f'        {setup_indented}\n' if setup_indented else '')
            + f'        return _Repr(({expr}))\n'
            f'    }}\n'
            f'    Prop[k] {{\n'
            f'        get => k . ":" . {cls}.CallIt()\n'
            f'    }}\n'
            f'}}\n'
            f'_inst := {cls}()\n'
            f'_Emit("{cid}", "OK", _inst.Prop["K"])\n'
            f'}} catch as _e {{\n'
            f'    _Emit("{cid}", "ERR", _e.__Class)\n'
            f'}}'
        )
    elif context_kind == "first_class_bind":
        fn_name = spec.get("fn")
        args = spec.get("args", [])
        if not fn_name:
            return ""
        arg_list = ", ".join(args)
        hole_part = ""
        if spec.get("hole"):
            h_fn, h_args = spec["hole"]
            hole_args = ", ".join(h_args)
            hole_part = f'\n_hbf := {h_fn}.Bind({hole_args})\n_hr := _Repr(_hbf())'
        else:
            hole_part = '\n_hr := ""'
        body = (
            f'_fref := {fn_name}\n'
            f'_arr := [{arg_list}]\n'
            f'_r1 := _Repr(_fref(_arr*))\n'
            f'_r2 := _Repr(_fref.Call({arg_list}))'
            f'{hole_part}\n'
            f'_Emit("{cid}", "OK", _r1 . "|" . _r2 . (_hr != "" ? "|" . _hr : ""))'
        )
    elif context_kind == "nested_expr":
        body = (
            f'{setup}\n'
            f'_n1 := (1 ? ({expr}) : 0)\n'
            f'_n2 := [_n1]\n'
            f'_n3 := {{val: _n2[1]}}\n'
            f'_Emit("{cid}", "OK", _Repr(_n3.val))'
        )
    elif context_kind == "error_shape":
        err_expr = spec.get("err")
        if not err_expr:
            return ""
        return (
            f'try {{\n'
            f'    _x := ({err_expr})\n'
            f'    _Emit("{cid}", "NO_ERR", _Repr(_x))\n'
            f'}} catch as _e {{\n'
            f'    _Emit("{cid}", "ERR", _e.__Class . "|" . _e.What)\n'
            f'}}'
        )
    else:
        return ""

    return (
        f'try {{\n'
        f'    ' + "\n    ".join(body.splitlines()) + "\n"
        f'}} catch as _e {{\n'
        f'    _Emit("{cid}", "ERR", _e.__Class)\n'
        f'}}'
    )


def build_suite_b(dialect: str) -> list[dict]:
    variants = (
        [("v2", "#Requires AutoHotkey v2.0", False)]
        if dialect == "v2"
        else [
            ("v21c", "", True),
            ("v21s", "#Requires AutoHotkey >=2.1-alpha", True),
        ]
    )
    batches = []
    base_cls_decl = "class _CM_B {\n    M() => 7\n}\n"
    v21_decls = (
        "struct _CM_PT {\n    x : Int32\n    y : Int32\n}\n"
        "_CM_Blank() {\n}\n"
        "_CM_UnsetRet() => unset\n"
    )

    for tag, req_header, include_v21 in variants:
        specs = [s for s in CTX_SPECS if include_v21 or not s.get("v21_only")]
        extra_decl = base_cls_decl + (v21_decls if include_v21 else "")

        for ctx in [
            "top_expr",
            "fn_loop_fast",
            "fat_arrow_closure",
            "class_method",
            "first_class_bind",
            "nested_expr",
            "error_shape",
        ]:
            blocks = []
            for s in specs:
                if s.get("v21_only") and ctx == "class_method" and "_CM_PT" in s["expr"]:
                    pass
                blk = _make_expr_body(s, ctx, tag, req_header)
                if blk:
                    blocks.append(blk)
            for b_idx, group in enumerate(_chunk(blocks, 45), 1):
                batches.append(_make_run_batch(f"{tag}_ctx_{ctx}_{b_idx}", req_header + ("\n" + extra_decl if extra_decl else ""), group))

        # Command syntax context
        cmd_blocks = []
        for cname, stmt, out_var in CMD_PROBES:
            cid = f"B_cmd_{tag}_{cname}"
            cmd_blocks.append(
                f'try {{\n'
                f'    {stmt}\n'
                f'    _Emit("{cid}", "OK", _Repr({out_var}))\n'
                f'}} catch as _e {{\n'
                f'    _Emit("{cid}", "ERR", _e.__Class)\n'
                f'}}'
            )
        batches.append(_make_run_batch(f"{tag}_ctx_cmd_1", req_header, cmd_blocks))

        # Context 9: v2.1 unset tolerance across calls/items/props/IsSet/Coalesce/Maybe
        unset_checks = [
            ("fn_blank", "_CM_Blank()", True),
            ("fn_unset_ret", "_CM_UnsetRet()", True),
            ("arr_hole", "([1, unset, 3])[2]", False),
            ("map_miss", '(Map("a", 1))["no"]', False),
            ("arr_get", "([1, unset]).Get(2)", True),
            ("map_get", '(Map()).Get("no")', True),
            ("map_del", '(Map()).Delete("no")', True),
            ("arr_del", "([1, unset]).Delete(2)", True),
            ("arr_pop", "([unset]).Pop()", True),
            ("arr_rem", "([unset]).RemoveAt(1)", True),
            ("obj_delp", '({}).DeleteProp("x")', True),
            ("obj_getm", '({}).GetMethod("x")', True),
            ("obj_getp", '({}).GetOwnPropDesc("x")', True),
            ("obj_base", "ObjGetBase(Any.Prototype)", True),
            ("gui_hwnd", "GuiFromHwnd(999999)", True),
        ]
        if dialect != "v2":
            ublocks = []
            for uid, uexpr, is_call in unset_checks:
                maybe_q = "?" if is_call else ""
                ublocks.append(
                    f'try {{\n'
                    f'    _is := IsSet({uexpr})\n'
                    f'    _co := ({uexpr} ?? "U")\n'
                    f'    _ty := Type({uexpr}{maybe_q})\n'
                    f'    _dir := "noerr"\n'
                    f'    try {{\n'
                    f'        _v := {uexpr}\n'
                    f'        _dir := "val:" . _Repr(_v)\n'
                    f'    }} catch as _de {{\n'
                    f'        _dir := _de.__Class\n'
                    f'    }}\n'
                    f'    _Emit("B_unset_{tag}_{uid}", "OK", _is . "|" . _Repr(_co) . "|" . _ty . "|" . _dir)\n'
                    f'}} catch as _e {{\n'
                    f'    _Emit("B_unset_{tag}_{uid}", "ERR", _e.__Class)\n'
                    f'}}'
                )
            batches.append(_make_run_batch(f"{tag}_ctx_unset_1", req_header + "\n" + v21_decls, ublocks))

    return batches


# ---------------------------------------------------------------------------
# Suite C: VarRef (&out) Scope & Error Side-Effect Matrix
# ---------------------------------------------------------------------------
def build_suite_c(dialect: str) -> list[dict]:
    req_header = "#Requires AutoHotkey v2.0" if dialect == "v2" else "#Requires AutoHotkey >=2.1-alpha"
    tag = "v2" if dialect == "v2" else "v21"

    script_blocks = [
        f'''_VR_User_Swap(&a, &b) {{
    t := a
    a := b
    b := t
}}
_VR_User_WriteOnFail(&out) {{
    out := "written"
    throw ValueError("boom")
}}
_VR_G1 := "init_g"
_VR_G2 := "ok"
_TestVR_LocalUnassigned() {{
    StrReplace("aba", "a", "x", , &u_cnt)
    RegExMatch("id=77", "(\\d+)", &u_m)
    SplitPath("C:\\x\\y.ahk", &u_n, &u_d)
    return u_cnt . "|" . u_m[0] . "|" . u_n . "|" . u_d
}}
try {{
    _Emit("C_vr_{tag}_local_unassigned", "OK", _TestVR_LocalUnassigned())
}} catch as _e {{
    _Emit("C_vr_{tag}_local_unassigned", "ERR", _e.__Class)
}}

_TestVR_LocalAssigned() {{
    cnt := 999
    StrReplace("xyz", "q", "r", , &cnt)
    m := "keep"
    ok := RegExMatch("abc", "\\d+", &m)
    x := 1, y := 2
    _VR_User_Swap(&x, &y)
    return cnt . "|" . ok . "|" . _Repr(m) . "|" . x . "," . y
}}
try {{
    _Emit("C_vr_{tag}_local_assigned", "OK", _TestVR_LocalAssigned())
}} catch as _e {{
    _Emit("C_vr_{tag}_local_assigned", "ERR", _e.__Class)
}}

_TestVR_ClosureCaptured() {{
    cap := "before"
    fn := () => _VR_User_Swap(&cap, &_inner := "after")
    fn()
    c2 := 0
    fn2 := () => StrReplace("aa", "a", "b", , &c2)
    r2 := fn2()
    return cap . "|" . r2 . ":" . c2
}}
try {{
    _Emit("C_vr_{tag}_closure_captured", "OK", _TestVR_ClosureCaptured())
}} catch as _e {{
    _Emit("C_vr_{tag}_closure_captured", "ERR", _e.__Class)
}}

_TestVR_ErrorPreservation() {{
    keep := "orig"
    e1 := "none"
    try
        RegExMatch("abc", "[invalid", &keep)
    catch as ex
        e1 := ex.__Class
    keep2 := "orig2"
    e2 := "none"
    try
        _VR_User_WriteOnFail(&keep2)
    catch as ex
        e2 := ex.__Class
    keep3 := "orig3"
    e3 := "none"
    try
        IsSetRef(&uninit_var)
    catch as ex
        e3 := ex.__Class
    return e1 . ":" . keep . "|" . e2 . ":" . keep2 . "|" . e3 . ":" . IsSetRef(&keep3)
}}
try {{
    _Emit("C_vr_{tag}_error_preserve", "OK", _TestVR_ErrorPreservation())
}} catch as _e {{
    _Emit("C_vr_{tag}_error_preserve", "ERR", _e.__Class)
}}

try {{
    StrReplace("aaaa", "a", "b", , &_VR_G1)
    _VR_User_Swap(&_VR_G1, &_VR_G2)
    bf := _VR_User_Swap.Bind(&_VR_G1)
    bf(&_VR_G2)
    _Emit("C_vr_{tag}_global_boundfunc", "OK", _VR_G1 . "|" . _VR_G2)
}} catch as _e {{
    _Emit("C_vr_{tag}_global_boundfunc", "ERR", _e.__Class)
}}'''
    ]
    return [_make_run_batch(f"{tag}_varref_1", req_header, script_blocks)]


# ---------------------------------------------------------------------------
# Suite D: Parser & Grammar Edge-Case Matrix (both `check` and `run`)
# ---------------------------------------------------------------------------
def build_suite_d(dialect: str) -> tuple[list[dict], list[dict]]:
    req_header = "#Requires AutoHotkey v2.0" if dialect == "v2" else "#Requires AutoHotkey >=2.1-alpha"
    tag = "v2" if dialect == "v2" else "v21"

    run_blocks = [
        f'''try {{
    ; Multi-line continuations, inline comments, backtick escapes
    _val := 1
        + 2 ; inline comment
        + (true
        && false ? 10 : 20)
    _txt := "a`;b``c`t" . StrLen("x`ny")
    _Emit("D_run_{tag}_continuations", "OK", _val . "|" . _Repr(_txt))
}} catch as _e {{
    _Emit("D_run_{tag}_continuations", "ERR", _e.__Class)
}}

try {{
    ; Switch/case, try/catch/else/finally
    _sw_out := ""
    for _k in [1, 2, "hi"] {{
        switch _k {{
            case 1, 3: _sw_out .= "A"
            case "hi": _sw_out .= "B"
            default: _sw_out .= "C"
        }}
    }}
    _tlog := ""
    try {{
        _x := 1 + 1
    }} catch {{
        _tlog .= "C"
    }} else {{
        _tlog .= "E"
    }} finally {{
        _tlog .= "F"
    }}
    _Emit("D_run_{tag}_switch_try_else", "OK", _sw_out . "|" . _tlog)
}} catch as _e {{
    _Emit("D_run_{tag}_switch_try_else", "ERR", _e.__Class)
}}

try {{
    ; Dynamic var %name%, dynamic prop obj.%name%, static parameterized prop, command vs expr
    _dyn_target := 55
    _dyn_name := "_dyn_target"
    _obj := {{alpha: 88}}
    _pname := "alpha"
    _Emit("D_run_{tag}_dynamic_deref", "OK", %_dyn_name% . "|" . _obj.%_pname%)
}} catch as _e {{
    _Emit("D_run_{tag}_dynamic_deref", "ERR", _e.__Class)
}}

try {{
    ; Nested closures + lambda + static local initializer inside loop
    _MkAcc(start) {{
        static once := start * 10
        cur := start
        return (step := 1) => (cur += step, once . ":" . cur)
    }}
    _fn1 := _MkAcc(2)
    _r1 := _fn1()
    _r2 := _fn1(3)
    _Emit("D_run_{tag}_closure_static", "OK", _r1 . "|" . _r2)
}} catch as _e {{
    _Emit("D_run_{tag}_closure_static", "ERR", _e.__Class)
}}'''
    ]

    if dialect == "v2.1":
        run_blocks.append(
            f'''try {{
    ; v2.1 chains, optional-skip, anonymous brace expr fn, coalescing
    _anon := ((a, b) {{
        return a * 10 + b
    }})(3, 4)
    _u := unset
    _o := {{m: (this, v := 5) => v + 1}}
    _p := (_u?.x ?? "N") . "|" . (_o?.m() ?? "N")
    _Emit("D_run_{tag}_v21_exprs", "OK", _anon . "|" . _p)
}} catch as _e {{
    _Emit("D_run_{tag}_v21_exprs", "ERR", _e.__Class)
}}'''
        )

    run_batches = [_make_run_batch(f"{tag}_grammar_run_1", req_header, run_blocks)]

    # Check-only (parse-time acceptance & syntax error rejection) cases
    check_specs = [
        ("ok_empty_fn", True, f"{req_header}\nf() {{\n}}\n"),
        ("ok_multiline_call", True, f"{req_header}\nf(a,\n  b) => a + b\nx := f(1, ; c\n  2)\n"),
        ("ok_cmd_args", True, f'{req_header}\nFileAppend "hi", "*"\n'),
        ("ok_ternary_multiline", True, f"{req_header}\nx := (1\n? 2\n: 3)\n"),
        ("err_unclosed_paren", False, f"{req_header}\nx := (1 + 2\n"),
        ("err_trailing_comma_array_ok", True, f"{req_header}\na := [1, 2,]\n"),
        ("err_assign_literal", False, f"{req_header}\n1 := 2\n"),
        ("err_isset_literal", False, f"{req_header}\nIsSet(1)\n"),
        ("err_mark_value", False, f"{req_header}\nx := IsSet((y := 1)?)\n"),
        ("err_single_line_fn_brace", False, f"{req_header}\nf() {{}}\n"),
    ]
    if dialect == "v2":
        check_specs.extend([
            ("err_v2_is_unset", False, f"{req_header}\nx := 1\ny := (x is unset)\n"),
            ("err_v2_fn_expr", False, f"{req_header}\nf := (a, b) {{\n    return a + b\n}}\n"),
        ])
    else:
        check_specs.extend([
            ("ok_v21_is_unset", True, f"{req_header}\nx := 1\ny := (x is unset)\n"),
            ("ok_v21_fn_expr", True, f"{req_header}\nf := (a, b) {{\n    return a + b\n}}\n"),
            ("ok_v21_postfix_maybe_group", True, f"{req_header}\nx := unset\nf(a?) => IsSet(a)\nz := f((x?.y)?)\n"),
            ("err_v21_postfix_binop", False, f"{req_header}\ng(a) => a\nq() {{\n    y := 1\n    return g(y + 1?)\n}}\n"),
            ("err_v21_unset_plus", False, f"{req_header}\nx := (1 + unset)\n"),
        ])

    check_batches = [
        {"id": f"{tag}_check_{cid}", "expected_ok": exp_ok, "source": src}
        for cid, exp_ok, src in check_specs
    ]
    return run_batches, check_batches


def dump_all_batches(rust_bin: str, out_dir: str, ahk_dir: str | None = None):
    os.makedirs(out_dir, exist_ok=True)
    if ahk_dir:
        os.makedirs(ahk_dir, exist_ok=True)
    for dialect, key in [("v2", "v2"), ("v2.1", "v21")]:
        surface = load_surface(rust_bin, dialect)
        run_batches = []
        run_batches.extend(build_suite_a(surface, dialect))
        run_batches.extend(build_suite_b(dialect))
        run_batches.extend(build_suite_c(dialect))
        d_run, d_check = build_suite_d(dialect)
        run_batches.extend(d_run)

        if ahk_dir:
            for item in run_batches + d_check:
                fp = os.path.join(ahk_dir, f"{item['id']}.ahk")
                with open(fp, "w", encoding="utf-8") as af:
                    af.write(item["source"])
                item["win_file"] = fp.replace("/mnt/c/", "C:\\").replace("/", "\\")

        run_path = os.path.join(out_dir, f"{key}_run.json")
        check_path = os.path.join(out_dir, f"{key}_check.json")
        with open(run_path, "w", encoding="utf-8") as f:
            json.dump({"interpreter": dialect, "mode": "run", "cases": run_batches}, f, indent=2)
        with open(check_path, "w", encoding="utf-8") as f:
            json.dump({"interpreter": dialect, "mode": "check", "cases": d_check}, f, indent=2)
        print(f"Wrote {key}: {len(run_batches)} run batches -> {run_path}, {len(d_check)} check cases -> {check_path}")


def run_rust_batches(rust_bin: str, batches_dir: str, out_path: str):
    results = {}
    proc = subprocess.Popen(
        [rust_bin, "--mcp"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    proc.stdin.write(
        json.dumps({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "context_matrix", "version": "1.0"}},
        }) + "\n"
    )
    proc.stdin.flush()
    _ = proc.stdout.readline()

    req_id = 0
    for fname in sorted(os.listdir(batches_dir)):
        if not fname.endswith(".json"):
            continue
        with open(os.path.join(batches_dir, fname), encoding="utf-8") as f:
            spec = json.load(f)
        dialect = spec["interpreter"]
        mode = spec["mode"]
        for c in spec["cases"]:
            req_id += 1
            args = {"dialect": dialect, "source": c["source"]}
            if mode == "run":
                args["inline"] = True
            proc.stdin.write(
                json.dumps({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "method": "tools/call",
                    "params": {"name": mode, "arguments": args},
                }) + "\n"
            )
            proc.stdin.flush()
            resp_line = proc.stdout.readline()
            msg = json.loads(resp_line)
            payload = {}
            if "result" in msg and msg["result"].get("content"):
                payload = json.loads(msg["result"]["content"][0]["text"])
            if payload.get("spilled"):
                direct = subprocess.run(
                    [rust_bin, f"--dialect={dialect}", "--auto-ok", "--headless-gui"],
                    input=c["source"],
                    capture_output=True,
                    text=True,
                    timeout=30,
                )
                payload = json.loads(direct.stdout or "{}")
            key = f"{dialect}:{mode}:{c['id']}"
            out_txt = payload.get("console")
            if not out_txt:
                out_txt = "".join(payload.get("output") or [])
            results[key] = {
                "dialect": dialect,
                "mode": mode,
                "id": c["id"],
                "ok": bool(payload.get("ok")),
                "output": out_txt,
                "error": payload.get("error"),
            }
    proc.stdin.close()
    proc.wait(timeout=10)
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(results, f, indent=2)
    print(f"Executed {len(results)} Rust batch cases -> {out_path}")


def parse_case_lines(output_text: str) -> dict[str, tuple[str, str]]:
    parsed = {}
    for line in output_text.splitlines():
        if line.startswith("CASE|"):
            parts = line.split("|", 3)
            if len(parts) == 4:
                _, cid, status, payload = parts
                parsed[cid] = (status, payload)
    return parsed


def classify_cluster(cid: str, v_val, r_val) -> str:
    if cid.startswith("A_fn_"):
        return "Cluster1_Builtin_Metadata"
    if cid.startswith("A_cls_"):
        return "Cluster1_Class_Metadata"
    if cid.startswith("A_meth_"):
        return "Cluster1_Method_Metadata"
    if cid.startswith("A_var_"):
        return "Cluster1_BuiltinVar_Metadata"
    if cid.startswith("A_arity_"):
        return "Cluster1_Arity_Validation"
    if cid.startswith("B_fn_loop_fast_"):
        return "Cluster2_FastPath_Runtime"
    if cid.startswith("C_vr_"):
        return "Cluster3_VarRef_Scopes"
    if cid.startswith("B_error_shape_"):
        return "Cluster3_Error_Class_What"
    if cid.startswith("B_cmd_"):
        return "Cluster4_Parser_Command"
    if cid.startswith("D_"):
        return "Cluster4_Parser_Grammar"
    if cid.startswith("B_unset_"):
        return "Cluster5_Unset_Semantics"
    return "Cluster5_Behavioral_Context"


def diff_results(vanilla_path: str, rust_path: str, check_fastpath_only: bool = False):
    with open(rust_path, encoding="utf-8") as f:
        rust = json.load(f)

    if check_fastpath_only:
        fast_diffs = []
        top_map = {}
        fast_map = {}
        for item in rust.values():
            if item["mode"] != "run":
                continue
            cases = parse_case_lines(item["output"])
            for cid, res in cases.items():
                if cid.startswith("B_top_expr_"):
                    top_map[(item["dialect"], cid[len("B_top_expr_"):])] = res
                elif cid.startswith("B_fn_loop_fast_"):
                    fast_map[(item["dialect"], cid[len("B_fn_loop_fast_"):])] = res
        for k, top_res in sorted(top_map.items()):
            f_res = fast_map.get(k)
            if f_res != top_res:
                fast_diffs.append((k, top_res, f_res))
        print(f"Internal FastPath check: {len(top_map)} probes, {len(fast_diffs)} divergences")
        for k, t, f in fast_diffs:
            print(f"  FASTPATH DIFF {k}: top={t} fast={f}")
        return 0 if not fast_diffs else 1

    with open(vanilla_path, encoding="utf-8") as f:
        vanilla = json.load(f)

    total_subcases = 0
    matched = 0
    diverged = []
    clusters = collections.Counter()
    samples = collections.defaultdict(list)

    for key, v_item in sorted(vanilla.items()):
        r_item = rust.get(key)
        if not r_item:
            diverged.append((key, "missing_rust", v_item, None))
            clusters["Missing_Rust_Batch"] += 1
            continue

        if v_item["mode"] == "check":
            total_subcases += 1
            v_ok = bool(v_item["ok"])
            r_ok = bool(r_item["ok"])
            if v_ok == r_ok:
                matched += 1
            else:
                cl = "Cluster4_Parser_Grammar"
                clusters[cl] += 1
                diverged.append((key, cl, v_item, r_item))
                if len(samples[cl]) < 15:
                    samples[cl].append((key, f"vanilla_ok={v_ok} err={v_item.get('error')!r}", f"rust_ok={r_ok} err={r_item.get('error')!r}"))
            continue

        v_cases = parse_case_lines(v_item.get("output", ""))
        r_cases = parse_case_lines(r_item.get("output", ""))
        if not v_cases and (not v_item["ok"] or not r_item["ok"]):
            total_subcases += 1
            if v_item["ok"] == r_item["ok"]:
                matched += 1
            else:
                cl = "Cluster4_Batch_Load_Or_Runtime_Abort"
                clusters[cl] += 1
                if len(samples[cl]) < 10:
                    samples[cl].append((key, v_item.get("error"), r_item.get("error")))
            continue

        all_cids = sorted(set(v_cases) | set(r_cases))
        for cid in all_cids:
            total_subcases += 1
            vv = v_cases.get(cid)
            rv = r_cases.get(cid)
            if vv == rv:
                matched += 1
            else:
                cl = classify_cluster(cid, vv, rv)
                clusters[cl] += 1
                diverged.append((cid, cl, vv, rv))
                if len(samples[cl]) < 12:
                    samples[cl].append((cid, vv, rv))

    print(f"Total subcases: {total_subcases} | Matched: {matched} | Diverged: {len(diverged)}")
    print("\nDivergences by root-cause cluster:")
    for cl, count in clusters.most_common():
        print(f"  {cl}: {count}")
        for cid, vv, rv in samples[cl]:
            print(f"    - {cid}: vanilla={vv} | rust={rv}")
    return 0 if not diverged else 1


def main():
    ap = argparse.ArgumentParser(description="AHK Context Matrix & Surface Parity Harness")
    ap.add_argument("--rust-bin", default=RUST_AHK_DEFAULT)
    ap.add_argument("--dump-batches", metavar="DIR")
    ap.add_argument("--ahk-dir", metavar="AHK_DIR")
    ap.add_argument("--run-rust", metavar="BATCHES_DIR")
    ap.add_argument("--out", metavar="OUT_JSON")
    ap.add_argument("--diff", nargs=2, metavar=("VANILLA_JSON", "RUST_JSON"))
    ap.add_argument("--check-fastpath-internal", metavar="RUST_JSON")
    args = ap.parse_args()

    if args.dump_batches:
        dump_all_batches(args.rust_bin, args.dump_batches, args.ahk_dir)
    elif args.run_rust:
        if not args.out:
            ap.error("--run-rust requires --out")
        run_rust_batches(args.rust_bin, args.run_rust, args.out)
    elif args.diff:
        sys.exit(diff_results(args.diff[0], args.diff[1]))
    elif args.check_fastpath_only if hasattr(args, "check_fastpath_only") else False:
        pass
    elif args.check_fastpath_internal:
        sys.exit(diff_results("", args.check_fastpath_internal, check_fastpath_only=True))
    else:
        ap.print_help()


if __name__ == "__main__":
    main()
