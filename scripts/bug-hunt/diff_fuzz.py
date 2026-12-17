#!/usr/bin/env python3
"""Front 2: Deterministic Differential Expression & Language Fuzzer with Line Shrinker."""

from __future__ import annotations

import argparse
import os
import random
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


# ---------------------------------------------------------------------------
# AutoHotkey v2 generator
# ---------------------------------------------------------------------------


def gen_expr(rng, vars_pool, depth=0):
    if depth >= 2:
        return rng.choice(
            vars_pool
            + [
                "0",
                "1",
                "-1",
                "2",
                "3",
                "7",
                "10",
                "-5",
                "2.5",
                '"a"',
                '"A"',
                '"abc"',
                '"12"',
                '""',
            ]
        )
    kind = rng.choice(["arith", "cmp", "logic", "ternary", "coalesce", "str", "call"])
    if kind == "arith":
        a = gen_expr(rng, vars_pool, depth + 1)
        b = gen_expr(rng, vars_pool, depth + 1)
        op = rng.choice(["+", "-", "*"])
        return f"(Integer({a}) {op} Integer({b}))"
    if kind == "cmp":
        a = gen_expr(rng, vars_pool, depth + 1)
        b = gen_expr(rng, vars_pool, depth + 1)
        op = rng.choice(["=", "==", "!=", "<", ">"])
        return f"({a} {op} {b})"
    if kind == "logic":
        a = gen_expr(rng, vars_pool, depth + 1)
        b = gen_expr(rng, vars_pool, depth + 1)
        op = rng.choice(["&&", "||"])
        return f"(({a}) {op} ({b}))"
    if kind == "ternary":
        c = rng.choice(["1", "0", "x > 2", 's = "a"'])
        t = gen_expr(rng, vars_pool, depth + 1)
        f = gen_expr(rng, vars_pool, depth + 1)
        return f"(({c}) ? ({t}) : ({f}))"
    if kind == "coalesce":
        u_or_v = rng.choice(["u", "x"])
        fb = rng.choice(['"fb"', "99", "x + 1"])
        return f"({u_or_v} ?? ({fb}))"
    if kind == "str":
        a = gen_expr(rng, vars_pool, depth + 1)
        b = gen_expr(rng, vars_pool, depth + 1)
        return f"(String({a}) . String({b}))"
    sub = rng.choice(
        [
            f"StrLen(String({gen_expr(rng, vars_pool, depth + 1)}))",
            f'SubStr("abcdef", {rng.choice([1, 2, -2])}, {rng.choice([1, 2])})',
            f'RegExReplace("ab12cd34", "\\d+", "X", &rc, {rng.choice([-1, 1])})',
            f"Abs({rng.choice([-7, -2, 5])})",
            f'Round({rng.choice(["3.5", "-2.5", "123.456"])}, {rng.choice([0, 1])})',
        ]
    )
    return sub


def generate_program(rng, idx):
    variant = idx % 6
    top_defs = []
    lines = [
        "x := " + str(rng.choice([0, 1, 2, 5, -3])),
        "y := " + str(rng.choice([1, 2, 4, -1])),
        's := "' + rng.choice(["ab", "AB", "123", "hi there"]) + '"',
        "u := " + rng.choice(["unset", "7", '""']),
        "rc := 0",
        'out := ""',
    ]

    if variant == 0:
        e1 = gen_expr(rng, ["x", "y", "s"], 0)
        e2 = gen_expr(rng, ["x", "y", "s"], 0)
        e3 = gen_expr(rng, ["x", "y"], 0)
        lines += [
            "sc := 0",
            "bump := (v) => (sc += 1, v)",
            "r0 := (false && bump(1)) || (bump(2) && true)",
            f"r1 := {e1}",
            f"r2 := {e2}",
            f"r3 := {e3}",
            'out := sc . "|" . r0 . "|" . r1 . "|" . r2 . "|" . r3',
        ]
    elif variant == 1:
        cs = rng.choice(['"On"', '"Off"', "false", "true"])
        vals = [rng.choice([1, 2, -1, 10]) for _ in range(3)]
        lines += [
            f"arr := [{vals[0]}, {vals[1]}, {vals[2]}]",
            f"arr.Push({rng.choice([5, 9])})",
            "arr[-1] := arr[1] + 10",
            "if (arr.Length > 2)",
            "    arr.RemoveAt(2)",
            'm := Map("a", 1, "B", 2)',
            f"m.CaseSense := {cs}",
            'm["c"] := m.Get("A", 99)',
            "acc := 0",
            "for i, v in arr",
            "    acc += i * v",
            'out := arr.Length . "|" . acc . "|" . m.Count . "|" . m["c"]',
        ]
    elif variant == 2:
        dval = rng.choice([5, 10, 0])
        lines += [
            f"mk(base, d := {dval}) {{",
            "    acc := base",
            "    return (k := 1, more*) => (acc += k + d + more.Length, acc)",
            "}",
            "sw(&a, &b) {",
            "    t := a",
            "    a := b",
            "    b := t",
            "}",
            "f := mk(3)",
            "v1 := f(2)",
            "v2 := f(, 7, 8)",
            "a := x",
            "b := y",
            "sw(&a, &b)",
            'out := v1 . "|" . v2 . "|" . a . "|" . b',
        ]
    elif variant == 3:
        throw_cond = rng.choice(["true", "false"])
        cs = rng.choice(['""', '"Off"', '"On"'])
        lines += [
            "trace := []",
            "try {",
            '    trace.Push("t")',
            f"    if ({throw_cond})",
            '        throw ValueError("boom", -1, "ex")',
            "} catch ValueError as e {",
            '    trace.Push("c:" . Type(e))',
            "} else {",
            '    trace.Push("else")',
            "} finally {",
            '    trace.Push("fin")',
            "}",
            "sum := 0",
            "loop 6 {",
            "    if (A_Index = 2)",
            "        continue",
            "    if (A_Index = 5)",
            "        break",
            "    sum += A_Index",
            "}",
            "sw_in := s",
            'sw_res := "none"',
            ("switch sw_in {\n" if cs == '""' else f"switch sw_in, {cs} {{\n")
            + '    case "ab", "123": sw_res := "hit"\n'
            + '    default: sw_res := "def"\n}',
            'out := trace.Length . "|" . trace[2] . "|" . sum . "|" . sw_res',
        ]
    elif variant == 4:
        init_val = rng.choice([2, 5, 9])
        top_defs += [
            "class Base {",
            "    _v := 0",
            "    __New(v := 1) {",
            "        this._v := v",
            "    }",
            "    Val {",
            "        get => this._v",
            "        set => this._v := value",
            "    }",
            "    Calc(n) => this._v + n",
            "}",
            "class Child extends Base {",
            "    __New(v) => super.__New(v * 2)",
            "    Calc(n) => super.Calc(n) + 10",
            "}",
        ]
        lines += [
            f"obj := Child({init_val})",
            "a1 := obj.Calc(3)",
            "obj.Val := 20",
            "a2 := obj.Calc(1)",
            'out := Type(obj) . "|" . (obj is Base) . "|" . a1 . "|" . a2',
        ]
    else:
        pat = rng.choice([r"(?P<n>\d+)", r"(\w+)(\d*)"])
        subj = rng.choice(['"item42end"', '"ab12cd"', '"hello"'])
        lines += [
            'm := ""',
            f'pos := RegExMatch({subj}, "{pat}", &m)',
            'm0 := IsObject(m) ? m[0] : ""',
            "mp := IsObject(m) ? m.Pos : 0",
            f'rep := RegExReplace({subj}, "\\d+", "[$0]", &cnt)',
            'parts := StrSplit("a:b:c", ":")',
            "o := {p1: pos, p2: parts.Length}",
            'out := pos . "|" . m0 . "|" . mp . "|" . rep . "|" . cnt . "|" . ObjOwnPropCount(o)',
        ]
    return ("\n".join(top_defs), "\n".join(lines))


def wrap_body(prog, out_path):
    top_defs, body = prog if isinstance(prog, tuple) else ("", prog)
    indented = "\n".join("    " + ln for ln in body.splitlines())
    out_esc = out_path.replace("\\", "\\\\")
    return f"""#Requires AutoHotkey v2.0
_Out := "{out_esc}"
_Emit(s) {{
    try FileDelete(_Out)
    FileAppend(s, _Out, "UTF-8")
}}
{top_defs}
_Run() {{
{indented}
    return out
}}
try {{
    r := _Run()
    _Emit("OK|" . Type(r) . "|" . String(r))
}} catch as e {{
    _Emit("ERR|" . Type(e))
}}
ExitApp(0)
"""


# ---------------------------------------------------------------------------
# AutoHotkey v1 generator
# ---------------------------------------------------------------------------


def gen_expr_v1(rng, vars_pool, depth=0):
    num_atoms = ["0", "1", "-1", "2", "3", "7", "10", "-5", "2.5"]
    if depth >= 2:
        return rng.choice(vars_pool + num_atoms + ['"a"', '"A"', '"abc"', '"12"', '""', '"0"'])
    kind = rng.choice(["arith", "cmp", "logic", "ternary", "concat", "call"])
    if kind == "arith":
        a = rng.choice(["x", "y"] + num_atoms[:6])
        b = rng.choice(["x", "y"] + num_atoms[:6])
        op = rng.choice(["+", "-", "*"])
        return f"(({a}) {op} ({b}))"
    if kind == "cmp":
        a = gen_expr_v1(rng, vars_pool, depth + 1)
        b = gen_expr_v1(rng, vars_pool, depth + 1)
        op = rng.choice(["=", "==", "!=", "<", ">"])
        return f"({a} {op} {b})"
    if kind == "logic":
        a = gen_expr_v1(rng, vars_pool, depth + 1)
        b = gen_expr_v1(rng, vars_pool, depth + 1)
        op = rng.choice(["&&", "||"])
        return f"(({a}) {op} ({b}))"
    if kind == "ternary":
        c = rng.choice(["1", "0", '"0"', "x > 2", 's = "a"'])
        t = gen_expr_v1(rng, vars_pool, depth + 1)
        f = gen_expr_v1(rng, vars_pool, depth + 1)
        return f"(({c}) ? ({t}) : ({f}))"
    if kind == "concat":
        a = gen_expr_v1(rng, vars_pool, depth + 1)
        b = gen_expr_v1(rng, vars_pool, depth + 1)
        return f"(({a}) . ({b}))"
    return rng.choice(
        [
            f"StrLen({gen_expr_v1(rng, vars_pool, depth + 1)})",
            f'SubStr("abcdef", {rng.choice([1, 2, -2])}, {rng.choice([1, 2])})',
            f'RegExReplace("ab12cd34", "\\d+", "X", rc, {rng.choice([-1, 1])})',
            f"Abs({rng.choice([-7, -2, 5])})",
            f'Round({rng.choice(["3.5", "-2.5", "123.456"])}, {rng.choice([0, 1])})',
        ]
    )


def generate_program_v1(rng, idx):
    variant = idx % 5
    top_defs = []
    lines = [
        "x := " + str(rng.choice([0, 1, 2, 5, -3])),
        "y := " + str(rng.choice([1, 2, 4, -1])),
        's := "' + rng.choice(["ab", "AB", "123", "hi there", "0"]) + '"',
        "rc := 0",
        'out := ""',
    ]

    if variant == 0:
        top_defs += [
            "_BumpV1(v) {",
            "    global _fz_sc",
            "    _fz_sc += 1",
            "    return v",
            "}",
        ]
        e1 = gen_expr_v1(rng, ["x", "y", "s"], 0)
        e2 = gen_expr_v1(rng, ["x", "y", "s"], 0)
        e3 = gen_expr_v1(rng, ["x", "y"], 0)
        lines += [
            "global _fz_sc := 0",
            "r0 := (0 && _BumpV1(1)) || (_BumpV1(2) && 1)",
            f"r1 := {e1}",
            f"r2 := {e2}",
            f"r3 := {e3}",
            'out := _fz_sc . "|" . r0 . "|" . r1 . "|" . r2 . "|" . r3',
        ]
    elif variant == 1:
        vals = [rng.choice([1, 2, -1, 10]) for _ in range(3)]
        lines += [
            f"arr := [{vals[0]}, {vals[1]}, {vals[2]}]",
            f"arr.Push({rng.choice([5, 9])})",
            "if (arr.Length() > 2)",
            "    arr.RemoveAt(2)",
            'o := Object("a", 1, "B", 2)',
            'o["c"] := o.HasKey("A") ? o["A"] : 99',
            "acc := 0",
            "for i, v in arr",
            "    acc += i * v",
            'out := arr.Length() . "|" . acc . "|" . o.Count() . "|" . o["c"]',
        ]
    elif variant == 2:
        dval = rng.choice([5, 10, 0])
        top_defs += [
            f"_StepV1(k := 1, d := {dval}, more*) {{",
            "    static acc := 0",
            "    acc += k + d + more.Length()",
            "    return acc",
            "}",
            "_SwapV1(ByRef a, ByRef b) {",
            "    t := a",
            "    a := b",
            "    b := t",
            "}",
        ]
        lines += [
            "v1 := _StepV1(2)",
            "v2 := _StepV1(, 7, 8)",
            "a := x",
            "b := y",
            "_SwapV1(a, b)",
            'out := v1 . "|" . v2 . "|" . a . "|" . b',
        ]
    elif variant == 3:
        throw_cond = rng.choice(["1", "0"])
        lines += [
            "trace := []",
            "try {",
            '    trace.Push("t")',
            f"    if ({throw_cond})",
            '        throw Exception("boom", -1, "ex")',
            "} catch e {",
            '    trace.Push("c:" . (IsObject(e) ? e.Message : e))',
            "} finally {",
            '    trace.Push("fin")',
            "}",
            "sum := 0",
            "Loop, 6 {",
            "    if (A_Index = 2)",
            "        continue",
            "    if (A_Index = 5)",
            "        break",
            "    sum += A_Index",
            "}",
            'sw_res := "none"',
            "switch s {",
            'case "ab", "123": sw_res := "hit"',
            'default: sw_res := "def"',
            "}",
            'out := trace.Length() . "|" . trace[2] . "|" . sum . "|" . sw_res',
        ]
    else:
        pat = rng.choice([r"O)(?P<n>\d+)", r"O)(\w+)(\d*)"])
        subj = rng.choice(['"item42end"', '"ab12cd"', '"hello"'])
        lines += [
            'm := ""',
            f'pos := RegExMatch({subj}, "{pat}", m)',
            'm0 := IsObject(m) ? m[0] : ""',
            "mp := IsObject(m) ? m.Pos(0) : 0",
            f'rep := RegExReplace({subj}, "\\d+", "[$0]", cnt)',
            'parts := StrSplit("a:b:c", ":")',
            "n1 := Abs(x) + Min(y, 3)",
            'out := pos . "|" . m0 . "|" . mp . "|" . rep . "|" . cnt . "|" . parts.Length() . "|" . n1',
        ]
    return ("\n".join(top_defs), "\n".join(lines))


def wrap_body_v1(prog, out_path):
    top_defs, body = prog if isinstance(prog, tuple) else ("", prog)
    indented = "\n".join("    " + ln for ln in body.splitlines())
    out_esc = out_path.replace("\\", "\\\\")
    return f"""#NoEnv
SetBatchLines, -1
_Out := "{out_esc}"
_Emit(s) {{
    global _Out
    IfExist, % _Out
        FileDelete, % _Out
    FileAppend, % s, % _Out, UTF-8
}}
{top_defs}
_Run() {{
{indented}
    return out
}}
try {{
    r := _Run()
    _Emit("OK|" . r)
}} catch e {{
    _Emit("ERR|" . (IsObject(e) ? e.Message : e))
}}
ExitApp, 0
"""


# ---------------------------------------------------------------------------
# Runner & shrinker
# ---------------------------------------------------------------------------


def run_pair(args):
    dialect, prog, oracle_exe, oracle_flags, rust_exe, rust_flags = args
    out = []
    for exe, flags in [(oracle_exe, oracle_flags), (rust_exe, rust_flags)]:
        tmp_root = _win_temp_root() if _is_wsl_win_exe(exe) else None
        d = tempfile.mkdtemp(prefix="ahk_fz_", dir=tmp_root)
        try:
            sp = Path(d) / "fz.ahk"
            op = Path(d) / "out.txt"
            target_out = _to_win_path(op) if _is_wsl_win_exe(exe) else str(op)
            target_script = _to_win_path(sp) if _is_wsl_win_exe(exe) else str(sp)
            src = wrap_body(prog, target_out) if dialect == "v2" else wrap_body_v1(prog, target_out)
            sp.write_text(src, encoding="utf-8-sig" if dialect == "v1" else "utf-8")
            try:
                p = subprocess.run(
                    [str(exe), *flags, target_script],
                    stdin=subprocess.DEVNULL,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                    timeout=20,
                )
                if op.is_file():
                    out.append(("RUN", op.read_text(encoding="utf-8-sig", errors="replace").strip()))
                else:
                    err = (p.stderr or p.stdout).decode("utf-8", errors="replace").splitlines()
                    out.append((f"FAIL({p.returncode})", err[0] if err else ""))
            except subprocess.TimeoutExpired:
                out.append(("TIMEOUT", ""))
        finally:
            shutil.rmtree(d, ignore_errors=True)
    return out[0], out[1]


def shrink_lines(dialect, prog, oracle_exe, oracle_flags, rust_exe, rust_flags):
    top_defs, body = prog if isinstance(prog, tuple) else ("", prog)
    lines = body.splitlines()
    changed = True
    while changed and len(lines) > 2:
        changed = False
        for i in range(len(lines) - 1):
            candidate = lines[:i] + lines[i + 1 :]
            cand_prog = (top_defs, "\n".join(candidate))
            v, r = run_pair((dialect, cand_prog, oracle_exe, oracle_flags, rust_exe, rust_flags))
            same_fail = v[0].startswith("FAIL(") and r[0].startswith("FAIL(")
            if v != r and not same_fail and v[0] != "TIMEOUT" and r[0] != "TIMEOUT":
                if v[0] == "RUN" or r[0] == "RUN":
                    lines = candidate
                    changed = True
                    break
    return "\n".join([top_defs] + lines) if top_defs else "\n".join(lines)


def fuzz_dialect(
    dialect: str,
    seed: int,
    count: int,
    shrink_limit: int,
    oracle_exe: Path,
    oracle_flags: list[str],
    rust_exe: Path,
    rust_flags: list[str],
) -> int:
    rng = random.Random(seed)
    gen = generate_program if dialect == "v2" else generate_program_v1
    progs = [gen(rng, i) for i in range(count)]
    print(f"[{dialect}] Fuzzing {len(progs)} generated AHK {dialect} scripts (seed={seed})...", flush=True)

    tasks = [(dialect, p, oracle_exe, oracle_flags, rust_exe, rust_flags) for p in progs]
    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(run_pair, tasks))

    mismatches = []
    for idx, (v, r) in enumerate(results):
        if v[0].startswith("FAIL(") and r[0].startswith("FAIL("):
            continue
        if v != r:
            mismatches.append((idx, progs[idx], v, r))

    print(
        f"[{dialect}] Fuzz summary: {len(progs) - len(mismatches)}/{len(progs)} matched, {len(mismatches)} mismatch(es)",
        flush=True,
    )
    for idx, prog, v, r in mismatches[:shrink_limit]:
        mini = shrink_lines(dialect, prog, oracle_exe, oracle_flags, rust_exe, rust_flags)
        print(f"--- [{dialect}] MISMATCH #{idx} ---", flush=True)
        print(f"  vanilla: {v}", flush=True)
        print(f"  rust   : {r}", flush=True)
        print("  minimized:", flush=True)
        for ln in mini.splitlines():
            print(f"    {ln}", flush=True)
    if len(mismatches) > shrink_limit:
        print(
            f"... ({len(mismatches) - shrink_limit} more mismatch(es) suppressed; rerun with higher --shrink-limit)",
            flush=True,
        )
    return len(mismatches)


def main():
    ap = argparse.ArgumentParser(description="Differential expression & language fuzzer (v1/v2 oracles vs Rust ahk).")
    ap.add_argument("--dialect", choices=("v1", "v2", "both"), default="v2", help="Which dialect to fuzz.")
    ap.add_argument("--seed", type=int, default=2026)
    ap.add_argument("--count", type=int, default=150)
    ap.add_argument("--shrink-limit", type=int, default=8)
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
        total_mismatches += fuzz_dialect(
            "v1",
            args.seed,
            args.count,
            args.shrink_limit,
            v1_exe,
            ["/ErrorStdOut"],
            rust_exe,
            ["--dialect=v1", "--auto-ok"],
        )

    if args.dialect in ("v2", "both"):
        v2_exe = find_v2_oracle(args.v2)
        if v2_exe is None:
            print("ERROR: Official v2 oracle not found. Pass --v2.", file=sys.stderr)
            return 2
        total_mismatches += fuzz_dialect(
            "v2",
            args.seed,
            args.count,
            args.shrink_limit,
            v2_exe,
            ["/ErrorStdOut=UTF-8"],
            rust_exe,
            ["--auto-ok"],
        )

    return 1 if total_mismatches else 0


if __name__ == "__main__":
    sys.exit(main())
