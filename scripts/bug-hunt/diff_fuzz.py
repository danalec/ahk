#!/usr/bin/env python3
"""Front 2: Deterministic Differential Expression & Language Fuzzer with Line Shrinker."""

import argparse
import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

VANILLA_V20 = r"C:\Users\danalec\Documents\src\ahk-project\refs\AutoHotkey-2.0.33\AutoHotkey64.exe"
RUST_AHK = r"C:\Users\danalec\Documents\src\ahk-project\ahk\target\release\ahk.exe"


def gen_expr(rng, vars_pool, depth=0):
    if depth >= 2:
        return rng.choice(vars_pool + [
            "0", "1", "-1", "2", "3", "7", "10", "-5", "2.5",
            '"a"', '"A"', '"abc"', '"12"', '""',
        ])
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
    # call
    sub = rng.choice([
        f'StrLen(String({gen_expr(rng, vars_pool, depth + 1)}))',
        f'SubStr("abcdef", {rng.choice([1, 2, -2])}, {rng.choice([1, 2])})',
        f'RegExReplace("ab12cd34", "\\d+", "X", &rc, {rng.choice([-1, 1])})',
        f'Abs({rng.choice([-7, -2, 5])})',
        f'Round({rng.choice(["3.5", "-2.5", "123.456"])}, {rng.choice([0, 1])})',
    ])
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
        # Expressions, short-circuit, ternary, coalesce, bitwise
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
        # Array & Map mutations + for loop
        cs = rng.choice(['"On"', '"Off"', "false", "true"])
        vals = [rng.choice([1, 2, -1, 10]) for _ in range(3)]
        lines += [
            f"arr := [{vals[0]}, {vals[1]}, {vals[2]}]",
            f"arr.Push({rng.choice([5, 9])})",
            "arr[-1] := arr[1] + 10",
            "if (arr.Length > 2)",
            "    arr.RemoveAt(2)",
            f'm := Map("a", 1, "B", 2)',
            f"m.CaseSense := {cs}",
            'm["c"] := m.Get("A", 99)',
            "acc := 0",
            "for i, v in arr",
            "    acc += i * v",
            'out := arr.Length . "|" . acc . "|" . m.Count . "|" . m["c"]',
        ]
    elif variant == 2:
        # Closures, fat-arrow, optional/unset/variadic, ByRef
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
        # try/catch/else/finally + switch + loop/break/continue
        throw_cond = rng.choice(["true", "false"])
        cs = rng.choice(['""', '"Off"', '"On"'])
        lines += [
            "trace := []",
            "try {",
            "    trace.Push(\"t\")",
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
            f'switch s {",Off" if cs == "\"Off\"" else ""}' if False else f"sw_in := s",
            'sw_res := "none"',
            ("switch sw_in {\n" if cs == '""' else f"switch sw_in, {cs} {{\n")
            + '    case "ab", "123": sw_res := "hit"\n'
            + '    default: sw_res := "def"\n}',
            'out := trace.Length . "|" . trace[2] . "|" . sum . "|" . sw_res',
        ]
    elif variant == 4:
        # Classes, inheritance, super, properties (top-level class definitions)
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
        # RegExMatch + RegExReplace + Object OwnProps + StrSplit
        pat = rng.choice([r"(?P<n>\d+)", r"(\w+)(\d*)"])
        subj = rng.choice(['"item42end"', '"ab12cd"', '"hello"'])
        lines += [
            f"m := \"\"",
            f'pos := RegExMatch({subj}, "{pat}", &m)',
            "m0 := IsObject(m) ? m[0] : \"\"",
            "mp := IsObject(m) ? m.Pos : 0",
            f'rep := RegExReplace({subj}, "\\d+", "[$0]", &cnt)',
            "parts := StrSplit(\"a:b:c\", \":\")",
            'o := {p1: pos, p2: parts.Length}',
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


def run_both(body):
    out = []
    for exe, flags in [
        (VANILLA_V20, ["/ErrorStdOut=UTF-8"]),
        (RUST_AHK, ["--auto-ok"]),
    ]:
        with tempfile.TemporaryDirectory(prefix="ahk_fz_", ignore_cleanup_errors=True) as d:
            sp = os.path.join(d, "fz.ahk")
            op = os.path.join(d, "out.txt")
            with open(sp, "w", encoding="utf-8") as f:
                f.write(wrap_body(body, op))
            try:
                p = subprocess.run([exe, *flags, sp], stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=6)
                if os.path.exists(op):
                    with open(op, "r", encoding="utf-8-sig", errors="replace") as f:
                        out.append(("RUN", f.read().strip()))
                else:
                    err = (p.stderr or p.stdout).decode("utf-8", errors="replace").splitlines()
                    out.append((f"FAIL({p.returncode})", err[0] if err else ""))
            except subprocess.TimeoutExpired:
                out.append(("TIMEOUT", ""))
    return out[0], out[1]


def shrink_lines(prog):
    top_defs, body = prog if isinstance(prog, tuple) else ("", prog)
    lines = body.splitlines()
    # Keep last line (`out := ...`) intact while attempting greedy line drops
    changed = True
    while changed and len(lines) > 2:
        changed = False
        for i in range(len(lines) - 1):
            candidate = lines[:i] + lines[i + 1:]
            cand_prog = (top_defs, "\n".join(candidate))
            v, r = run_both(cand_prog)
            same_fail = v[0].startswith("FAIL(") and r[0].startswith("FAIL(")
            if v != r and not same_fail and v[0] != "TIMEOUT" and r[0] != "TIMEOUT":
                if v[0] == "RUN" or r[0] == "RUN":
                    lines = candidate
                    changed = True
                    break
    return ("\n".join([top_defs] + lines) if top_defs else "\n".join(lines))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=2026)
    ap.add_argument("--count", type=int, default=150)
    ap.add_argument("--shrink-limit", type=int, default=8)
    args = ap.parse_args()

    rng = random.Random(args.seed)
    progs = [generate_program(rng, i) for i in range(args.count)]
    print(f"Fuzzing {len(progs)} generated AHK v2 scripts (seed={args.seed})...", flush=True)

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(run_both, progs))

    mismatches = []
    for idx, (v, r) in enumerate(results):
        if v[0].startswith("FAIL(") and r[0].startswith("FAIL("):
            continue
        if v != r:
            mismatches.append((idx, progs[idx], v, r))

    print(f"\nFuzz summary: {len(progs) - len(mismatches)}/{len(progs)} matched, {len(mismatches)} mismatch(es)\n", flush=True)
    for idx, prog, v, r in mismatches[:args.shrink_limit]:
        mini = shrink_lines(prog)
        print(f"--- MISMATCH #{idx} ---", flush=True)
        print(f"  vanilla: {v}", flush=True)
        print(f"  rust   : {r}", flush=True)
        print("  minimized:", flush=True)
        for ln in mini.splitlines():
            print(f"    {ln}", flush=True)
    if len(mismatches) > args.shrink_limit:
        print(f"... ({len(mismatches) - args.shrink_limit} more mismatch(es) suppressed; rerun with higher --shrink-limit)", flush=True)
    return 1 if mismatches else 0


if __name__ == "__main__":
    sys.exit(main())
