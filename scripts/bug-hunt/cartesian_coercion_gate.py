#!/usr/bin/env python3
"""Exhaustive Cartesian coercion, 64-bit algebraic, and AST-vs-FastLoop oracle gate.

Validates the finite Cartesian product (AbstractValue x Operator x Dialect) plus
64-bit integer overflow/power/shift/comparison edge cases against the official
AutoHotkey binaries (v2.0.33, v2.1-alpha.40, v1.1.37.02, h1) and pairs with the
machine-checked Lean 4 micro-model in `formal/AhkSpec.lean`.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_RUST = ROOT / "target" / "debug" / "ahk.exe"
ORACLES = {
    "v1":   ROOT.parent / "ahk-mcp" / "oracles" / "v1" / "AutoHotkeyU64.exe",
    "v2":   ROOT.parent / "ahk-mcp" / "oracles" / "v2" / "AutoHotkey64.exe",
    "v2.1": ROOT.parent / "ahk-mcp" / "oracles" / "v2.1" / "AutoHotkey64.exe",
    "h1":   ROOT.parent / "ahk-mcp" / "oracles" / "h-v1" / "x64w" / "AutoHotkey.exe",
}

VALS_V2 = [
    ("int", "5"), ("neg", "-5"), ("zero", "0"),
    ("flt0", "5.0"), ("flt5", "5.5"),
    ("str_int", '"5"'), ("str_hex", '"0x10"'), ("str_flt", '"5.0"'), ("str_sci", '"1e2"'),
    ("str_emp", '""'), ("str_abc", '"abc"'), ("obj", "{}"),
]

VALS_V1 = [
    ("int", "5"), ("neg", "-5"), ("zero", "0"),
    ("flt0", "5.0"), ("flt5", "5.5"),
    ("str_int", '"5"'), ("str_flt", '"5.0"'), ("str_emp", '""'), ("str_abc", '"abc"'),
]


def build_v2_cases() -> list[tuple[str, str]]:
    cases: list[tuple[str, str]] = []
    for uname, uop in [("uplus", "+"), ("uminus", "-"), ("bitnot", "~"), ("lnot", "!")]:
        for vname, vlit in VALS_V2:
            cases.append((f"{uname}_{vname}", f"r := {uop}({vlit})"))
    for oname, op in [
        ("add", "+"), ("sub", "-"), ("mul", "*"), ("div", "/"),
        ("fdiv", "//"), ("pow", "**"),
        ("band", "&"), ("bor", "|"), ("bxor", "^"),
        ("shl", "<<"), ("shr", ">>"), ("ushr", ">>>"),
        ("cat", "."), ("eq", "="), ("eeq", "=="), ("lt", "<"), ("le", "<="),
    ]:
        for vname, vlit in VALS_V2:
            cases.append((f"L_{oname}_{vname}", f"r := ({vlit}) {op} 2"))
            cases.append((f"R_{oname}_{vname}", f"r := 5 {op} ({vlit})"))
    cases.extend([
        ("i64min_neg", "x := -9223372036854775807 - 1\nr := -x"),
        ("i64min_sub_1", "x := -9223372036854775807 - 1\nr := x - 1"),
        ("i64max_add_1", "x := 9223372036854775807\nr := x + 1"),
        ("i64min_div_neg1", "x := -9223372036854775807 - 1\nr := x / -1"),
        ("i64min_mul_neg1", "x := -9223372036854775807 - 1\nr := x * -1"),
        ("big_i64_gt_int", "r := (9007199254740993 > 9007199254740992)"),
        ("big_i64_gt_str", 'r := (9007199254740993 > "9007199254740992")'),
        ("fl_big_i64_gt_str", 's := 0\nLoop 2\n  s := (9007199254740993 > "9007199254740992")\nr := s'),
        ("shl_0", "r := 1 << 0"), ("shl_63", "r := 1 << 63"),
        ("shl_64", "r := 1 << 64"), ("shl_neg1", "r := 1 << -1"),
        ("shr_63_neg", "r := -1 >> 63"), ("ushr_63_neg", "r := -1 >>> 63"),
        ("ushr_1_neg", "r := -1 >>> 1"), ("shr_64", "r := 1 >> 64"), ("ushr_64", "r := 1 >>> 64"),
        ("pow_0_0", "r := 0 ** 0"), ("pow_00_0", "r := 0.0 ** 0"), ("pow_0_00", "r := 0 ** 0.0"),
        ("pow_0_neg1", "r := 0 ** -1"), ("pow_00_neg1", "r := 0.0 ** -1"), ("pow_0_neg05", "r := 0 ** -0.5"),
        ("pow_neg2_3", "r := (-2) ** 3"), ("pow_neg2_2", "r := (-2) ** 2"), ("pow_neg2_05", "r := (-2) ** 0.5"),
        ("pow_2_62", "r := 2 ** 62"), ("pow_2_63", "r := 2 ** 63"), ("pow_2_64", "r := 2 ** 64"),
        ("pow_3_40", "r := 3 ** 40"), ("pow_10_20", "r := 10 ** 20"), ("pow_1_1000", "r := 1 ** 1000"),
        ("pow_neg1_1001", "r := (-1) ** 1001"), ("pow_2_10000", "r := 2 ** 10000"), ("pow_2_neg1", "r := 2 ** -1"),
        ("fl_pow_0_0", "s := 0\nLoop 2\n  s := 0 ** 0\nr := s"),
        ("fl_pow_2_63", "s := 0\nLoop 2\n  s := 2 ** 63\nr := s"),
        ("fl_shl_64", "s := 0\nLoop 2\n  s := 1 << 64\nr := s"),
        ("fl_i64max_wrap", "s := 9223372036854775807\nLoop 2\n  s := s + 1\nr := s"),
        ("fl_cat_obj", 's := ""\nLoop 2\n  s := {} . "a"\nr := s'),
    ])
    return cases


def build_v1_cases() -> list[tuple[str, str]]:
    cases: list[tuple[str, str]] = []
    for uname, uop in [("uplus", "+"), ("uminus", "-"), ("bitnot", "~"), ("lnot", "!")]:
        for vname, vlit in VALS_V1:
            cases.append((f"{uname}_{vname}", f"{uop}({vlit})"))
    for oname, op in [
        ("add", "+"), ("sub", "-"), ("mul", "*"), ("div", "/"),
        ("fdiv", "//"), ("pow", "**"),
        ("band", "&"), ("bor", "|"), ("bxor", "^"),
        ("shl", "<<"), ("shr", ">>"),
        ("cat", "."), ("eq", "="), ("eeq", "=="), ("lt", "<"), ("le", "<="),
    ]:
        for vname, vlit in VALS_V1:
            cases.append((f"L_{oname}_{vname}", f"({vlit}) {op} 2"))
            cases.append((f"R_{oname}_{vname}", f"5 {op} ({vlit})"))
    cases.extend([
        ("pow_0_0", "0 ** 0"), ("pow_0_neg1", "0 ** -1"), ("pow_neg2_3", "(-2) ** 3"),
        ("pow_neg2_05", "(-2) ** 0.5"), ("shl_64", "1 << 64"), ("shl_neg1", "1 << -1"),
        ("div_zero", "5 / 0"), ("fdiv_zero", "5 // 0"), ("fdiv_flt", "10 // 1.7"),
        ("fdiv_neg_flt", "-5.5 // 2"),
    ])
    return cases


def to_win_path(path: str) -> str:
    return subprocess.check_output(["wslpath", "-w", path], text=True).strip()


def run_chunk(exe: Path, dialect: str, chunk: list[tuple[str, str]], is_rust: bool) -> dict[str, str]:
    lines: list[str] = []
    if dialect in ("v1", "h1"):
        lines.extend(["#NoEnv", "#Warn All, Off", 'out := ""'])
        for name, expr in chunk:
            lines.append(f"r := ({expr})")
            lines.append(f'out .= "{name}=" . r . "`n"')
        lines.extend(["FileAppend, % out, *", "ExitApp"])
    else:
        req = "v2.0" if dialect == "v2" else "v2.1-alpha"
        lines.extend([f"#Requires AutoHotkey {req}", "#Warn All, Off", 'out := ""'])
        for name, body in chunk:
            lines.append("try {")
            lines.append(f"    {body}")
            lines.append(f'    out .= "{name}=" Type(r) ":" String(r) "`n"')
            lines.append("} catch as e {")
            lines.append(f'    out .= "{name}=ERR:" Type(e) ":" e.Message "`n"')
            lines.append("}")
        lines.extend(['FileAppend(out, "*")', "ExitApp(0)"])
    with tempfile.NamedTemporaryFile("w", suffix=".ahk", delete=False, encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
        path = f.name
    try:
        wp = to_win_path(path)
        cmd = [str(exe), "--dialect", dialect, wp] if is_rust else [str(exe), "/ErrorStdOut", wp]
        proc = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=15)
        raw = json.loads(proc.stdout).get("console", "") if is_rust else proc.stdout
        return dict(line.split("=", 1) for line in raw.splitlines() if "=" in line)
    finally:
        os.unlink(path)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rust", type=Path, default=DEFAULT_RUST)
    args = parser.parse_args()

    total_diffs = 0
    total_cases = 0
    suites = [
        ("v2", build_v2_cases()),
        ("v2.1", build_v2_cases()),
        ("v1", build_v1_cases()),
        ("h1", build_v1_cases()),
    ]
    for dialect, cases in suites:
        oracle = ORACLES[dialect]
        if not oracle.exists():
            print(f"[{dialect:4}] SKIP (missing oracle {oracle})")
            continue
        o_map: dict[str, str] = {}
        r_map: dict[str, str] = {}
        for i in range(0, len(cases), 70):
            chunk = cases[i : i + 70]
            o_map.update(run_chunk(oracle, dialect, chunk, False))
            r_map.update(run_chunk(args.rust, dialect, chunk, True))
        diffs = [(n, o_map.get(n), r_map.get(n)) for n, _ in cases if o_map.get(n) != r_map.get(n)]
        total_cases += len(cases)
        total_diffs += len(diffs)
        print(f"[{dialect:4}] {len(cases) - len(diffs)}/{len(cases)} matched ({len(diffs)} diffs)")
        for n, ov, rv in diffs[:20]:
            print(f"  DIFF {n:20} | oracle={ov!r} vs rust={rv!r}")

    print(f"TOTAL: {total_cases - total_diffs}/{total_cases} matched ({total_diffs} diffs)")
    return 1 if total_diffs else 0


if __name__ == "__main__":
    sys.exit(main())
