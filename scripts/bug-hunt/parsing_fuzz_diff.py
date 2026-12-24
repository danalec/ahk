#!/usr/bin/env python3
"""Adversarial Parsing, Mini-Language & PCRE2 5-Oracle Differential Fuzzer with Shrinker.

Compares Rust ahk.exe directly against all 5 official AutoHotkey binaries:
  - v2   (AutoHotkey 2.0.33)
  - v2.1 (AutoHotkey 2.1-alpha.40)
  - v1   (AutoHotkey 1.1.37.02)
  - h1   (AHK_H v1 x64w)
  - h2   (AHK_H v2 x64w)

Features:
  - Fast single-process batch execution per dialect
  - Automatic per-case isolation fallback if any batch encounters a load/syntax error
  - Automatic delta-debugging line shrinker (`--shrink`) for any real divergence
"""

from __future__ import annotations

import argparse
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
ORACLES_ROOT = REPO_ROOT.parent / "ahk-mcp" / "oracles"
ALL_DIALECTS = ("v2", "v2.1", "v1", "h1", "h2")


def to_win_path(p: Path) -> str:
    raw = str(p)
    m = re.match(r"^/mnt/([a-zA-Z])/(.*)$", raw)
    if m:
        return f"{m.group(1).upper()}:\\{m.group(2).replace('/', '\\')}"
    return raw


def win_temp_dir() -> Path:
    for cand in (
        Path("/mnt/c/Users/danalec/AppData/Local/Temp"),
        Path(tempfile.gettempdir()),
    ):
        if cand.is_dir():
            return cand
    return Path(tempfile.gettempdir())


def find_rust_ahk() -> Path:
    candidates = [
        p.resolve()
        for p in (
            REPO_ROOT / "target" / "debug" / "ahk.exe",
            REPO_ROOT / "target" / "release" / "ahk.exe",
        )
        if p.is_file()
    ]
    if not candidates:
        raise FileNotFoundError("target/{debug,release}/ahk.exe not found")
    return max(candidates, key=lambda p: p.stat().st_mtime)


def find_oracle(dialect: str) -> Path:
    mapping = {
        "v2": ORACLES_ROOT / "v2" / "AutoHotkey64.exe",
        "v2.1": ORACLES_ROOT / "v2.1" / "AutoHotkey64.exe",
        "v1": ORACLES_ROOT / "v1" / "AutoHotkeyU64.exe",
        "h1": ORACLES_ROOT / "h-v1" / "x64w" / "AutoHotkey.exe",
        "h2": ORACLES_ROOT / "h-v2" / "x64w" / "AutoHotkey.exe",
    }
    p = mapping[dialect]
    if not p.is_file():
        raise FileNotFoundError(f"oracle for {dialect} not found at {p}")
    return p.resolve()


def is_v1_family(dialect: str) -> bool:
    return dialect in ("v1", "h1")


def run_exe(
    exe: Path, script_path: Path, extra_args: list[str], timeout: float = 8.0
) -> tuple[int, str, str]:
    cmd = [str(exe), *extra_args, to_win_path(script_path)]
    try:
        res = subprocess.run(
            cmd,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout,
        )
        return res.returncode, res.stdout, res.stderr
    except subprocess.TimeoutExpired:
        return -999, "", "TIMEOUT"


def build_v2_family_cases(dialect: str, rng: random.Random, count: int) -> list[tuple[str, str]]:
    """Adversarial v2 / v2.1 / h2 parsing, precedence, continuation, PCRE2, Format, Sort, Date, CSV."""
    cases: list[tuple[str, str]] = [
        ("prec_pow_unary", 'out := (-2 ** 2) . "|" . ((-2) ** 2) . "|" . (2 ** -2) . "|" . (- -3 ** 2)'),
        ("prec_ternary_assign", 'a := 0, b := 0\nr := (1 ? a := 10 : b := 20)\nout := r . "|" . a . "|" . b'),
        ("prec_ternary_chain", 'out := (0 ? 1 : 0 ? 2 : 1 ? 3 : 4) . "|" . (1 ? 0 ? 5 : 6 : 7)'),
        ("prec_comma_last", 'a := 0\nr := (a := 1, a += 2, a * 10)\nout := r . "|" . a'),
        ("prec_floordiv_neg", 'out := (5 // 2) . "|" . (-5 // 2) . "|" . (5 // -2) . "|" . (-5 // -2)'),
        ("prec_shift_bitwise", 'out := (1 << 5) . "|" . (-16 >> 2) . "|" . (-1 >>> 60) . "|" . (~0)'),
        ("cont_join_ltrim", 's := "\n(\nLTrim Join|\n    alpha\n    beta\n    gamma\n)"\nout := s'),
        ("cont_comments_tick", 's := "\n(\nLTrim Comments Join,\n    one ; trailing\n    two\n)"\nout := s'),
        ("arrow_obj_literal", 'mk := (a, b := 3) => {x: a, y: b, sum: a + b}\no := mk(4)\nout := o.x . "|" . o.y . "|" . o.sum'),
        ("try_else_finally", 't := ""\ntry {\n    t .= "T"\n} catch {\n    t .= "C"\n} else {\n    t .= "E"\n} finally {\n    t .= "F"\n}\nout := t'),
        ("switch_no_val", 'x := 7\nr := ""\nswitch {\n    case x < 5: r := "lo"\n    case x = 7, x = 8: r := "mid"\n    default: r := "hi"\n}\nout := r'),
        ("pcre2_named_atomic", 'm := ""\np := RegExMatch("aaabbb123", "(?>a+)(?<num>\\d+)", &m)\nout := p . "|" . (IsObject(m) ? m["num"] : "")'),
        ("pcre2_prune_skip", 'out := RegExMatch("ac", "a(*PRUNE)b|ac") . "|" . RegExMatch("ac", "a(*SKIP)b|ac") . "|" . RegExMatch("ab", "a(*MARK:M1)b", &m) . "|" . m.Mark'),
        ("pcre2_replace_case", 'out := RegExReplace("hello world", "(\\w+)", "$T1") . "|" . RegExReplace("abc123", "(?<w>[a-z]+)", "$U{w}")'),
        ("format_specs", 'out := Format("{1:06d}|{2:-5s}|{3:.2f}|{4:U}|{5:T}|{{ok}}", 42, "hi", 3.14159, "ab", "hello world")'),
        ("format_int_bases", 'out := Format("{1:#06x}|{1:#06X}|{1:#o}|{2:+05d}|{2: 5d}", 255, 42)'),
        ("sort_opts", 's := "10,2,1,2,20"\nout := Sort(s, "N U D,") . "|" . Sort("b,A,c,a", "D, U")'),
        ("date_math_fmt", 'd := DateAdd("20260228120000", 1, "Days")\nout := d . "|" . DateDiff(d, "20260228120000", "Hours") . "|" . FormatTime(d, "yyyy-MM-dd")'),
        ("csv_loop_parse", 'res := ""\nLoop Parse, \'"a,b","c""d",plain\', "CSV"\n    res .= "[" . A_LoopField . "]"\nout := res'),
        ("strsplit_omit", 'p := StrSplit("  a;b , c  ", [";", ","], " ")\nout := p.Length . "|" . p[1] . "|" . p[2] . "|" . p[3]'),
    ]

    if dialect in ("v2", "v2.1"):
        # Note: HotKeyIt's frozen `ahkdll-v2-release` (v2.0-beta) predates v2.0 GA
        # `unset` value expressions and fat-arrow parameter default expressions.
        cases.extend([
            ("prec_coalesce_chain", 'u := unset\nv := unset\nw := 42\nout := (u ?? v ?? w) . "|" . (u ?? 9 + 1)'),
            ("arrow_nested_default", 'f := (x, cb := (k := 2) => k * 3) => x + cb()\nout := f(10) . "|" . f(10, (k := 5) => k + 1)'),
        ])
    if dialect == "v2.1":
        cases.extend([
            ("v21_safe_nav", 'o := {a: {b: 9}}\nn := unset\nout := (o?.a?.b ?? -1) . "|" . (n?.a ?? 77)'),
        ])
    elif dialect == "h2":
        cases.extend([
            ("h2_c_struct_sizeof", 's := Struct("UINT a; USHORT b; BYTE c[2];")\ns.a := 100\ns.b := 20\nout := SizeOf(s) . "|" . s.a . "|" . s.b'),
        ])

    for i in range(count):
        kind = i % 3
        if kind == 0:
            a = rng.choice([-7, -2, 0, 1, 3, 9])
            b = rng.choice([-3, 1, 2, 5])
            c = rng.choice([0, 1, 2])
            op1 = rng.choice(["+", "-", "*", "//", "&", "|", "^"])
            op2 = rng.choice(["=", "==", "!=", "<", ">"])
            code = f'x := {a}, y := {b}, z := {c}\nout := (x {op1} y) . "|" . (x {op2} y) . "|" . (z ? x : y)'
            cases.append((f"rand_expr_{i}", code))
        elif kind == 1:
            pat = rng.choice([
                r"(?i)ab+c",
                r"(?<k>\d+)-[a-z]+",
                r"(?:foo|bar)\d?",
                r"(?=a)a+b",
                r"\b\w{2,4}\b",
            ])
            subj = rng.choice(["ABBC", "123-xyz", "foo9bar", "aaab", "hi there 99"])
            code = f'm := ""\np := RegExMatch("{subj}", "{pat}", &m)\nout := p . "|" . (IsObject(m) ? m[0] : "")'
            cases.append((f"rand_regex_{i}", code))
        else:
            w = rng.choice([1, 4, 8])
            pr = rng.choice([0, 1, 3])
            n = rng.choice([-12.3456, 0.0, 7.5, 100.125])
            code = f'out := Format("{{1:{w}.{pr}f}}|{{2:0{w}x}}", {n}, {rng.choice([0, 15, 255, 4096])})'
            cases.append((f"rand_fmt_{i}", code))
    return cases


def build_v1_family_cases(dialect: str) -> list[tuple[str, str]]:
    """Adversarial v1.1.37.02 & h1 legacy parsing, forced-expr nesting/escapes, If*, PCRE2."""
    cases = [
        ("v1_comma_first", 'a := (1, 2, 3)\nout := a'),
        ("v1_pow_unary", 'out := (-2 ** 2) . "|" . ((-2) ** 2)'),
        ("v1_numeric_str_cmp", 'a := "10"\nb := "2"\nout := (a < b ? "str" : "num") . "|" . ("01" = "1")'),
        ("v1_legacy_if_between", 'x := 5\nIf x between 1 and 10\n    out := "yes"\nElse\n    out := "no"'),
        ("v1_legacy_if_in", 'x := "beta"\nIf x in alpha,beta,gamma\n    out := "hit"\nElse\n    out := "miss"'),
        ("v1_legacy_ifequal_inline", 'x := 7\nout := "no"\nIfEqual, x, 7, out := "yes"'),
        ("v1_double_deref", 'a := "val"\nval := 99\nout := %a%'),
        ("v1_cont_section", 's =\n(\nLTrim Join|\n    one\n    two\n)\nout := s'),
        ("v1_csv_loop_parse", 'res := ""\nLoop, Parse, % """a,b"",""c""""d"",plain", CSV\n    res .= "[" . A_LoopField . "]"\nout := res'),
        ("v1_forced_substr_parens", 'res := ""\nLoop, Parse, % SubStr("a|b|c", 1, 3), |\n    res .= "[" . A_LoopField . "]"\nout := res'),
        ("v1_forced_array_brackets", 'res := ""\nLoop, Parse, % ["a|b", "c|d"][1], |\n    res .= "[" . A_LoopField . "]"\nout := res'),
        ("v1_forced_obj_braces", 'res := ""\nLoop, Parse, % {k: "x|y", m: "z"}.k, |\n    res .= "[" . A_LoopField . "]"\nout := res'),
        ("v1_forced_multi_params", 'res := ""\nvar := "a,b!c"\nLoop, Parse, var, % SubStr(",!", 1, 1), % SubStr("! ", 1, 1)\n    res .= "[" . A_LoopField . "]"\nout := res'),
        ("v1_forced_escaped_backtick", 'res := ""\nLoop, Parse, % "a|b``", |\n    res .= "[" . A_LoopField . "]"\nout := res'),
        ("v1_regex_match", 'p := RegExMatch("item42", "(\\d+)", m)\nout := p . "|" . m1'),
    ]
    if dialect == "h1":
        cases.append(("h1_sizeof_int", 'out := sizeof("Int") . "|" . sizeof("Int64")'))
    return cases


def eval_single_case(
    dialect: str, body: str, rust_exe: Path, oracle_exe: Path
) -> tuple[str, str]:
    """Run a single isolated snippet in both oracle and Rust for fallback/shrinking."""
    tmp = win_temp_dir()
    out_o = tmp / f"ahk_pf_single_o_{dialect}.txt"
    out_r = tmp / f"ahk_pf_single_r_{dialect}.txt"
    s_o = tmp / f"ahk_pf_single_o_{dialect}.ahk"
    s_r = tmp / f"ahk_pf_single_r_{dialect}.ahk"

    def wrap(out_file: Path) -> str:
        if is_v1_family(dialect):
            wp = to_win_path(out_file)
            return f"#NoEnv\nFileDelete, {wp}\nout := \"\"\n{body}\nFileAppend, %out%, {wp}, UTF-8\n"
        wp = to_win_path(out_file).replace("\\", "\\\\")
        return (
            f'try FileDelete("{wp}")\nout := ""\n'
            f"try {{\n{body}\n}} catch as __e {{\n    out := \"ERR:\" . Type(__e)\n}}\n"
            f'FileAppend(String(out), "{wp}", "UTF-8")\n'
        )

    s_o.write_text(wrap(out_o), encoding="utf-8")
    s_r.write_text(wrap(out_r), encoding="utf-8")
    rc_o, _, err_o = run_exe(oracle_exe, s_o, ["/ErrorStdOut"])
    rc_r, _, err_r = run_exe(rust_exe, s_r, ["--dialect", dialect])

    vo = (
        out_o.read_text(encoding="utf-8-sig", errors="replace")
        if rc_o == 0 and out_o.is_file()
        else f"<LOAD_ERR rc={rc_o}: {err_o.strip()[:120]}>"
    )
    vr = (
        out_r.read_text(encoding="utf-8-sig", errors="replace")
        if rc_r == 0 and out_r.is_file()
        else f"<LOAD_ERR rc={rc_r}: {err_r.strip()[:120]}>"
    )
    for p in (out_o, out_r, s_o, s_r):
        p.unlink(missing_ok=True)
    return vo, vr


def shrink_case(
    dialect: str, body: str, rust_exe: Path, oracle_exe: Path
) -> str:
    """Delta-debugging line shrinker keeping the oracle-vs-Rust mismatch reproducible."""
    lines = body.splitlines()
    if len(lines) <= 1:
        return body
    i = 0
    while i < len(lines) and len(lines) > 1:
        candidate = "\n".join(lines[:i] + lines[i + 1 :])
        vo, vr = eval_single_case(dialect, candidate, rust_exe, oracle_exe)
        if vo != vr:
            lines.pop(i)
        else:
            i += 1
    return "\n".join(lines)


def run_batch(
    dialect: str,
    cases: list[tuple[str, str]],
    rust_exe: Path,
    oracle_exe: Path,
    do_shrink: bool = True,
) -> list[tuple[str, str, str, str]]:
    """Run cases in one fast batched script; automatically isolate per-case on batch error."""
    tmp = win_temp_dir()
    out_oracle = tmp / f"ahk_pf_oracle_{dialect}.txt"
    out_rust = tmp / f"ahk_pf_rust_{dialect}.txt"

    def make_batch(out_file: Path) -> str:
        if is_v1_family(dialect):
            wp = to_win_path(out_file)
            lines = ["#NoEnv", f"FileDelete, {wp}", '_buf := ""']
            for idx, (name, body) in enumerate(cases):
                lines.append(f"__case_{idx}() {{")
                lines.append('    out := ""')
                for bl in body.splitlines():
                    lines.append(bl if bl.startswith("(") or bl.startswith(")") else f"    {bl}")
                lines.append("    return out")
                lines.append("}")
                lines.append(f'_buf .= "{name}=" . __case_{idx}() . "`n"')
            lines.append(f"FileAppend, %_buf%, {wp}, UTF-8")
            return "\n".join(lines) + "\n"
        wp = to_win_path(out_file).replace("\\", "\\\\")
        lines = [f'try FileDelete("{wp}")', '_buf := ""']
        for idx, (name, body) in enumerate(cases):
            lines.append(f"__case_{idx}() {{")
            lines.append('    out := ""')
            for bl in body.splitlines():
                lines.append(bl if bl.startswith("(") or bl.startswith(")") else f"    {bl}")
            lines.append("    return out")
            lines.append("}")
            lines.append(
                f'try _buf .= "{name}=" . __case_{idx}() . "`n"\n'
                f'catch as __e\n    _buf .= "{name}=ERR:" . Type(__e) . "`n"'
            )
        lines.append(f'FileAppend(_buf, "{wp}", "UTF-8")')
        return "\n".join(lines) + "\n"

    s_oracle = tmp / f"ahk_pf_script_oracle_{dialect}.ahk"
    s_rust = tmp / f"ahk_pf_script_rust_{dialect}.ahk"
    s_oracle.write_text(make_batch(out_oracle), encoding="utf-8")
    s_rust.write_text(make_batch(out_rust), encoding="utf-8")

    rc_o, _, _ = run_exe(oracle_exe, s_oracle, ["/ErrorStdOut"])
    rc_r, _, _ = run_exe(rust_exe, s_rust, ["--dialect", dialect])

    mismatches: list[tuple[str, str, str, str]] = []
    if rc_o != 0 or rc_r != 0 or not out_oracle.is_file() or not out_rust.is_file():
        # Automatic per-case isolation fallback
        for name, body in cases:
            vo, vr = eval_single_case(dialect, body, rust_exe, oracle_exe)
            if vo != vr:
                minimized = shrink_case(dialect, body, rust_exe, oracle_exe) if do_shrink else body
                mismatches.append((name, vo, vr, minimized))
    else:
        lo = out_oracle.read_text(encoding="utf-8-sig", errors="replace").splitlines()
        lr = out_rust.read_text(encoding="utf-8-sig", errors="replace").splitlines()
        mo = dict(line.split("=", 1) for line in lo if "=" in line)
        mr = dict(line.split("=", 1) for line in lr if "=" in line)
        for name, body in cases:
            vo = mo.get(name, "<MISSING>")
            vr = mr.get(name, "<MISSING>")
            if vo != vr:
                minimized = shrink_case(dialect, body, rust_exe, oracle_exe) if do_shrink else body
                mismatches.append((name, vo, vr, minimized))

    for p in (out_oracle, out_rust, s_oracle, s_rust):
        p.unlink(missing_ok=True)
    return mismatches


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--count", type=int, default=45)
    ap.add_argument("--seed", type=int, default=20261219)
    ap.add_argument("--dialects", type=str, default="v2,v2.1,v1,h1,h2")
    ap.add_argument("--no-shrink", action="store_true")
    args = ap.parse_args()

    rust_exe = find_rust_ahk()
    selected = [d.strip() for d in args.dialects.split(",") if d.strip()]

    total_mismatches = 0
    for dialect in selected:
        if dialect not in ALL_DIALECTS:
            raise ValueError(f"unsupported dialect {dialect!r} (choose from {ALL_DIALECTS})")
        oracle_exe = find_oracle(dialect)
        rng = random.Random(args.seed)
        cases = (
            build_v1_family_cases(dialect)
            if is_v1_family(dialect)
            else build_v2_family_cases(dialect, rng, args.count)
        )
        mm = run_batch(dialect, cases, rust_exe, oracle_exe, do_shrink=not args.no_shrink)
        print(f"[{dialect}] {len(cases) - len(mm)}/{len(cases)} matched, {len(mm)} mismatch(es)")
        for name, vo, vr, mini in mm[:10]:
            print(f"  MISMATCH {name}: oracle={vo!r}  vs  rust={vr!r}")
            print(f"    minimized:\n      " + "\n      ".join(mini.splitlines()))
        total_mismatches += len(mm)
    return 1 if total_mismatches else 0


if __name__ == "__main__":
    sys.exit(main())
