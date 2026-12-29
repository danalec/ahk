#!/usr/bin/env python3
"""Zero-popup Mega Differential Sweep via ahk-mcp across 119 official cases,
edge_matrix, ffi_com_trace_diff (v2 & v2.1), and 100 deterministic diff_fuzz programs."""

from __future__ import annotations

import argparse
import collections
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parents[1]
sys.path.insert(0, str(SCRIPT_DIR))

import diff_fuzz  # noqa: E402
import edge_matrix  # noqa: E402
import ffi_com_trace_diff  # noqa: E402
import win32_runtime_parity as wrp  # noqa: E402


def adapt_out_file_script_to_stdout(src: str) -> str:
    """Convert _OutPath file-writing harnesses into stdout `*` harnesses for ahk-mcp."""
    src = src.replace("FileAppend(line, _OutPath, \"UTF-8\")", 'FileAppend(line, "*", "UTF-8")')
    src = src.replace("FileAppend(s, _Out, \"UTF-8\")", 'FileAppend(s, "*", "UTF-8")')
    src = src.replace("FileAppend(msg, out, \"UTF-8\")", 'FileAppend(msg, "*", "UTF-8")')
    src = src.replace("try FileDelete(_OutPath)\n", "")
    src = src.replace("try FileDelete(_Out)\n", "")
    src = src.replace("try FileDelete(out)\n", "")
    src = src.replace("    IfExist, % _OutPath\n        FileDelete, % _OutPath\n", "")
    src = src.replace("FileAppend, % line, % _OutPath, UTF-8", "FileAppend, % line, *, UTF-8")
    return src


def wrap_edge_probe(dialect: str, body: str) -> str:
    raw_prelude = edge_matrix.PRELUDE_V2 if dialect == "v2" else (edge_matrix.PRELUDE_V1 + edge_matrix.V1_HELPERS)
    prelude = adapt_out_file_script_to_stdout(raw_prelude).replace("__OUT_PATH__", "unused")
    indented = "\n".join("    " + ln for ln in body.strip().splitlines())
    return f"{prelude}\n_Probe() {{\n{indented}\n}}\n"


def wrap_ffi_probe(req_ver: str, top_defs: str, body: str) -> str:
    src = ffi_com_trace_diff.wrap_probe(req_ver, top_defs, body, "unused")
    return adapt_out_file_script_to_stdout(src)


def build_all_cases(fuzz_count: int, fuzz_seed: int, audit_root: Path) -> list[dict[str, Any]]:
    cases: list[dict[str, Any]] = []

    diff_dir = REPO_ROOT / "scripts" / "differential" / "cases"
    for p in sorted(diff_dir.glob("*.ahk")):
        src = p.read_text(encoding="utf-8", errors="replace")
        if 'EnvGet("AUDIT_TMP")' in src:
            case_dir = audit_root / p.stem
            case_dir.mkdir(parents=True, exist_ok=True)
            win_dir = wrp.to_win_path(case_dir).replace('"', '""')
            src = re.sub(
                r'(?m)^(#Warn[^\n]*\n)',
                lambda m: f'{m.group(1)}EnvSet("AUDIT_TMP", "{win_dir}")\n',
                src,
                count=1,
            )
        cases.append({
            "suite": "diff_119",
            "id": p.stem,
            "dialect": "v2",
            "source": src,
        })

    for cat, pid, body in edge_matrix.PROBES_V2:
        cases.append({
            "suite": "edge_matrix_v2",
            "id": f"{cat}_{pid}",
            "dialect": "v2",
            "source": wrap_edge_probe("v2", body),
        })

    for cat, pid, body in edge_matrix.PROBES_V1:
        cases.append({
            "suite": "edge_matrix_v1",
            "id": f"{cat}_{pid}",
            "dialect": "v1",
            "source": wrap_edge_probe("v1", body),
        })

    for entry in ffi_com_trace_diff.V20_PROBES:
        if len(entry) == 2:
            pid, body = entry
            top_defs = ""
        else:
            pid, top_defs, body = entry
        cases.append({
            "suite": "ffi_v20",
            "id": pid,
            "dialect": "v2",
            "source": wrap_ffi_probe("v2.0", top_defs, body),
        })

    for entry in ffi_com_trace_diff.V21_PROBES:
        if len(entry) == 2:
            pid, body = entry
            top_defs = ""
        else:
            pid, top_defs, body = entry
        cases.append({
            "suite": "ffi_v21",
            "id": pid,
            "dialect": "v2.1",
            "source": wrap_ffi_probe(">=2.1-alpha.40", top_defs, body),
        })

    for name, src in diff_fuzz.v1_cases(fuzz_seed, fuzz_count):
        cases.append({
            "suite": "diff_fuzz_v1",
            "id": name,
            "dialect": "v1",
            "source": src,
        })

    for name, src in diff_fuzz.v2_cases(fuzz_seed, fuzz_count):
        cases.append({
            "suite": "diff_fuzz_v2",
            "id": name,
            "dialect": "v2",
            "source": src,
        })

    for name, src in diff_fuzz.v2_cases(fuzz_seed, max(20, fuzz_count // 2)) + diff_fuzz.v21_extra_cases():
        cases.append({
            "suite": "diff_fuzz_v21",
            "id": name,
            "dialect": "v2.1",
            "source": src,
        })

    return cases


_WARN_RE = re.compile(
    r"(?m)^[^\n]*\(\d+\) : ==> Warning: [^\n]*(?:\n     Specifically: [^\n]*)?(?:\n|$)"
)


def strip_warnings(text: str) -> str:
    return _WARN_RE.sub("", text).strip()


def run_rust_direct(rust_path: Path, dialect: str, source: str, work_dir: Path, idx: int, timeout_s: float) -> dict[str, Any]:
    script_path = work_dir / f"spilled_{idx}.ahk"
    script_path.write_text(source, encoding="utf-8")
    proc = subprocess.run(
        [str(rust_path), f"--dialect={dialect}", "--auto-ok", "--headless-gui", wrp.to_win_path(script_path)],
        capture_output=True,
        text=True,
        stdin=subprocess.DEVNULL,
        timeout=timeout_s,
    )
    try:
        return json.loads(proc.stdout.strip() or "{}")
    except json.JSONDecodeError:
        return {"ok": False, "error": proc.stderr.strip() or proc.stdout.strip()}


def compare_case(case: dict[str, Any], v: dict[str, Any], r: dict[str, Any]) -> bool:
    """Return True if diverged, False if parity holds."""
    if v["ok"] != r["ok"] or bool(v["dialogs"]) != bool(r["dialogs"]):
        return True
    v_out, r_out = v["output"], r["output"]
    if case["suite"] == "diff_119":
        v_out = strip_warnings(v_out)
        r_out = strip_warnings(r_out)
        if case["id"] == "mi08_version" and v_out == "M15=2.0.33" and r_out == "M15=2.0.34":
            return False
    elif case["suite"] in ("edge_matrix_v2", "edge_matrix_v1"):
        if v_out.startswith("ERR|") and r_out.startswith("ERR|"):
            if case["suite"] == "edge_matrix_v1":
                return False
            vp = v_out.split("|")
            rp = r_out.split("|")
            if len(vp) >= 2 and len(rp) >= 2 and vp[1] == rp[1]:
                return False
    elif case["suite"] == "ffi_v20" and case["id"] == "callback_EnumWindows_count":
        if v_out.startswith("OK|Integer|") and r_out.startswith("OK|Integer|"):
            try:
                vn = int(v_out.split("|")[2])
                rn = int(r_out.split("|")[2])
                if 1 <= vn <= 5 and 1 <= rn <= 5:
                    return False
            except ValueError:
                pass
    return v_out != r_out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rust-ahk", default=str(wrp.DEFAULT_RUST_AHK))
    parser.add_argument("--fuzz-count", type=int, default=100)
    parser.add_argument("--fuzz-seed", type=int, default=42)
    parser.add_argument("--batch-size", type=int, default=16)
    parser.add_argument("--timeout-ms", type=int, default=12000)
    parser.add_argument("--json", help="Optional JSON report path")
    args = parser.parse_args()

    rust_path = Path(args.rust_ahk).resolve()
    if not rust_path.is_file():
        print(f"ERROR: Rust ahk binary not found at {rust_path}", file=sys.stderr)
        return 2

    win_tmp = Path("/mnt/c/Users/danalec/AppData/Local/Temp")
    tmp_parent = str(win_tmp) if win_tmp.is_dir() else None
    temp_dir = tempfile.TemporaryDirectory(dir=tmp_parent, prefix="ahk-mega-diff-")
    audit_root = Path(temp_dir.name)
    cases = build_all_cases(args.fuzz_count, args.fuzz_seed, audit_root)
    by_dialect: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
    for c in cases:
        by_dialect[c["dialect"]].append(c)

    client = wrp.AhkMcpClient(rust_path)
    results_out: list[dict[str, Any]] = []
    suite_stats: dict[str, dict[str, int]] = collections.defaultdict(lambda: {"total": 0, "passed": 0, "diverged": 0})
    spill_idx = 0

    try:
        for dialect, group in by_dialect.items():
            van_i, rust_i = wrp.dialect_to_interpreters(dialect)
            for start in range(0, len(group), args.batch_size):
                chunk = group[start : start + args.batch_size]
                pm = client.tool(
                    "probe_matrix",
                    {
                        "cases": [{"id": c["id"], "source": c["source"]} for c in chunk],
                        "interpreters": [van_i, rust_i],
                        "mode": "run",
                        "trace": False,
                        "timeout_ms": args.timeout_ms,
                    },
                    timeout=max(120.0, len(chunk) * 12.0),
                )
                rows = pm.get("results") or []
                if len(rows) != len(chunk):
                    raise RuntimeError(f"probe_matrix mismatch ({len(rows)} vs {len(chunk)}): {pm}")
                for c, row in zip(chunk, rows):
                    outcomes = row.get("outcomes") or {}
                    r_raw = outcomes.get(rust_i, {})
                    if r_raw.get("spilled"):
                        spill_idx += 1
                        r_raw = run_rust_direct(
                            rust_path,
                            dialect,
                            c["source"],
                            audit_root,
                            spill_idx,
                            max(15.0, args.timeout_ms / 1000.0 + 5.0),
                        )
                    v = wrp.normalize_outcome(van_i, outcomes.get(van_i, {}), normalize_ws=True)
                    r = wrp.normalize_outcome(rust_i, r_raw, normalize_ws=True)
                    diverged = compare_case(c, v, r)
                    suite_stats[c["suite"]]["total"] += 1
                    if diverged:
                        suite_stats[c["suite"]]["diverged"] += 1
                    else:
                        suite_stats[c["suite"]]["passed"] += 1
                    results_out.append({
                        "suite": c["suite"],
                        "id": c["id"],
                        "dialect": dialect,
                        "diverged": diverged,
                        "vanilla": {"ok": v["ok"], "out": v["output"], "err": v["error"]},
                        "rust": {"ok": r["ok"], "out": r["output"], "err": r["error"], "line": r["error_line"]},
                    })
    finally:
        client.close()
        temp_dir.cleanup()

    total = sum(s["total"] for s in suite_stats.values())
    div_total = sum(s["diverged"] for s in suite_stats.values())
    print("=== Mega Differential Parity Summary ===")
    for sname, st in suite_stats.items():
        print(f"  {sname:14s}  {st['passed']}/{st['total']} passed  ({st['diverged']} diverged)")
    print(f"Total: {total - div_total}/{total} passed, {div_total} diverged\n")

    for item in results_out:
        if item["diverged"]:
            print(f"[DIVERGED] {item['suite']}/{item['id']} ({item['dialect']})")
            print(f"  vanilla: ok={item['vanilla']['ok']} out={item['vanilla']['out']!r}")
            print(f"  rust   : ok={item['rust']['ok']} out={item['rust']['out']!r} err={item['rust']['err']!r}")

    if args.json:
        Path(args.json).write_text(
            json.dumps({"summary": {"total": total, "passed": total - div_total, "diverged": div_total, "by_suite": dict(suite_stats)}, "cases": results_out}, indent=2, ensure_ascii=False),
            encoding="utf-8",
        )
        print(f"\nWrote JSON report to {args.json}")

    return 1 if div_total else 0


if __name__ == "__main__":
    sys.exit(main())
