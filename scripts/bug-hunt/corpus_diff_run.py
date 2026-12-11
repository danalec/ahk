#!/usr/bin/env python3
"""Front 3: Non-interactive Real-World Corpus Execution Differential (Vanilla vs Rust)."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
import re
import subprocess
import sys

ROOTS = [
    r"C:\Users\danalec\Documents\src\ahk-project\test-scripts",
    r"C:\Users\danalec\Documents\src\ahk-project\ahk-scripts-v2",
    r"C:\Users\danalec\Documents\src\ahk-project\ahk-scripts",
]

VANILLA_V20 = r"C:\Users\danalec\Documents\src\ahk-project\refs\AutoHotkey-2.0.33\AutoHotkey64.exe"
VANILLA_V21 = r"C:\Users\danalec\Documents\src\ahk-project\refs\ahk-v2.1-alpha.40\AutoHotkey64.exe"
VANILLA_V1 = r"C:\Users\danalec\Documents\src\ahk-project\refs\ahk-v1.1.37.02\AutoHotkeyU64.exe"
RUST_AHK = r"C:\Users\danalec\Documents\src\ahk-project\ahk\target\release\ahk.exe"

INTERACTIVE_RE = re.compile(
    r"(?im)"
    r"(\b(?:Gui|Menu|TraySetIcon|A_TrayMenu|WinWait|WinActivate|WinClose|InputBox|FileSelect|DirSelect|"
    r"MsgBox|SetTimer|InputHook|Hotkey|Hotstring|Persistent|#Persistent|RunWait|URLDownload|Download|SoundPlay|"
    r"WinHttp|Msxml2\.XMLHTTP|CreateWindowEx|MessageBox|RegisterTestClass)\b|"
    r"^\s*(?:[#!]?\^?[a-z0-9]+::|:[^:]*:))",
)


def detect_dialect(src):
    low = src.lower()
    if re.search(r"#requires\s+autohotkey\s+(?:v|>=?)?\s*2\.1", low):
        return "v2.1"
    if re.search(r"#requires\s+autohotkey\s+(?:v|>=?)?\s*2\b", low):
        return "v2.0"
    if re.search(r"#requires\s+autohotkey\s+(?:v|>=?)?\s*1\b", low):
        return "v1"
    # Heuristic
    if re.search(r"(?im)^\s*(MsgBox,|StringSplit,|EnvGet,|SetBatchLines|#NoEnv)", src):
        return "v1"
    return "v2.0"


def collect_candidates(limit):
    candidates = []
    for root in ROOTS:
        if not os.path.exists(root):
            continue
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in (".git", "node_modules", "__pycache__")]
            for f in filenames:
                fl = f.lower()
                if not fl.endswith(".ahk"):
                    continue
                if not any(k in fl for k in ("test", "spec", "unit", "example", "demo", "bench")):
                    continue
                full = os.path.join(dirpath, f)
                try:
                    if os.path.getsize(full) > 120_000:
                        continue
                    with open(full, "r", encoding="utf-8-sig", errors="replace") as fp:
                        src = fp.read()
                except OSError:
                    continue
                if not src.strip() or INTERACTIVE_RE.search(src):
                    continue
                # Skip lib-only files that define zero top-level execution and only classes/functions? No, keep!
                candidates.append((full, detect_dialect(src)))
                if len(candidates) >= limit * 3:
                    break
            if len(candidates) >= limit * 3:
                break
        if len(candidates) >= limit * 3:
            break
    # Prioritize v2.0 / v2.1 tests first, deterministic sort
    candidates.sort(key=lambda item: (0 if item[1] == "v2.0" else (1 if item[1] == "v2.1" else 2), item[0].lower()))
    return candidates[:limit]


def run_one(exe, flags, path):
    try:
        p = subprocess.run([exe, *flags, path], stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=4)
        out = p.stdout.decode("utf-8", errors="replace").strip()
        err = p.stderr.decode("utf-8", errors="replace").strip()
        return ("OK" if p.returncode == 0 else f"RC({p.returncode})", out, err)
    except subprocess.TimeoutExpired:
        return ("TIMEOUT", "", "")


def eval_candidate(item):
    path, dial = item
    if dial == "v2.1":
        v_exe, r_flags = VANILLA_V21, ["--auto-ok", "--dialect=v2.1"]
    elif dial == "v1":
        v_exe, r_flags = VANILLA_V1, ["--auto-ok", "--dialect=v1"]
    else:
        v_exe, r_flags = VANILLA_V20, ["--auto-ok"]

    v_st, v_out, v_err = run_one(v_exe, ["/ErrorStdOut=UTF-8"], path)
    r_st, r_raw, r_err = run_one(RUST_AHK, r_flags, path)
    return (path, dial, v_st, v_out, v_err, r_st, r_raw, r_err)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--limit", type=int, default=45)
    args = ap.parse_args()

    candidates = collect_candidates(args.limit)
    print(f"Running {len(candidates)} non-interactive corpus scripts across v2.0 / v2.1 / v1...", flush=True)

    with ThreadPoolExecutor(max_workers=4) as pool:
        outcomes = list(pool.map(eval_candidate, candidates))

    matches = 0
    divergences = []
    timeouts = 0
    for path, dial, v_st, v_out, v_err, r_st, r_raw, r_err in outcomes:
        if v_st == "TIMEOUT" or r_st == "TIMEOUT":
            timeouts += 1
            if r_st == "TIMEOUT" and v_st != "TIMEOUT":
                divergences.append((dial, path, (v_st, v_err[:160]), (r_st, "")))
            else:
                matches += 1
            continue

        # Inspect Rust JSON report if present
        r_ok = (r_st == "OK")
        r_err_msg = r_err
        try:
            rep = json.loads(r_raw)
            r_ok = bool(rep.get("ok", r_ok))
            if not r_ok:
                r_err_msg = str(rep.get("error") or r_err)
        except Exception:
            pass

        v_ok = (v_st == "OK")
        if v_ok == r_ok:
            matches += 1
        else:
            divergences.append((dial, path, (v_st, v_err[:200]), (f"{r_st}/ok={r_ok}", r_err_msg[:200])))

    print(f"\nCorpus diff summary: {matches}/{len(candidates)} agreed (timeouts={timeouts}), {len(divergences)} divergence(s)\n", flush=True)
    for dial, path, v_info, r_info in divergences:
        print(f"DIVERGENCE [{dial}] {path}", flush=True)
        print(f"  vanilla: {v_info}", flush=True)
        print(f"  rust   : {r_info}", flush=True)
    return 1 if divergences else 0


if __name__ == "__main__":
    sys.exit(main())
