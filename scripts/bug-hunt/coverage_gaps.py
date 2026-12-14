#!/usr/bin/env python3
"""Front 5: Surface + Corpus Usage Frequency + LLVM Coverage Gap Auditor."""

import argparse
import json
import os
import re
import subprocess
import sys

ROOTS = [
    r"C:\Users\danalec\Documents\src\ahk-project\ahk-scripts",
    r"C:\Users\danalec\Documents\src\ahk-project\ahk-scripts-v2",
    r"C:\Users\danalec\Documents\src\ahk-project\test-scripts",
]
RUST_AHK = r"C:\Users\danalec\Documents\src\ahk-project\ahk\target\release\ahk.exe"
SCRATCH_COV = r"C:\Users\danalec\Documents\src\ahk-project\ahk\scripts\bug-hunt\llvm-cov-summary.txt"


def scan_corpus_frequencies(surface_names, max_files=1200):
    freq = {n.lower(): 0 for n in surface_names}
    call_re = re.compile(r"\b([A-Za-z_][A-Za-z0-9_]{1,40})\s*(?:\(|,)")
    scanned = 0
    for root in ROOTS:
        if not os.path.exists(root):
            continue
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in (".git", "node_modules", "__pycache__")]
            for fn in filenames:
                if not fn.lower().endswith(".ahk"):
                    continue
                full = os.path.join(dirpath, fn)
                try:
                    if os.path.getsize(full) > 200_000:
                        continue
                    with open(full, "r", encoding="utf-8-sig", errors="replace") as fp:
                        text = fp.read()
                except OSError:
                    continue
                for m in call_re.finditer(text):
                    k = m.group(1).lower()
                    if k in freq:
                        freq[k] += 1
                scanned += 1
                if scanned >= max_files:
                    return scanned, freq
    return scanned, freq


def find_rustup_llvm_tool(tool_name):
    userprofile = os.environ.get("USERPROFILE", "")
    toolchains = os.path.join(userprofile, ".rustup", "toolchains")
    if os.path.isdir(toolchains):
        for entry in sorted(os.listdir(toolchains), reverse=True):
            cand = os.path.join(toolchains, entry, "lib", "rustlib", "x86_64-pc-windows-msvc", "bin", tool_name)
            if os.path.isfile(cand):
                return cand
    scoop_cand = os.path.join(r"C:\Users\danalec\scoop\apps\llvm\current\bin", tool_name)
    if os.path.isfile(scoop_cand):
        return scoop_cand
    return tool_name


def run_llvm_cov(use_linux=False):
    import glob
    import shutil
    import tempfile

    prof_dir = tempfile.mkdtemp(prefix="ahk_cov_")
    try:
        env = os.environ.copy()
        env["RUSTFLAGS"] = "-C instrument-coverage"
        env["LLVM_PROFILE_FILE"] = os.path.join(prof_dir, "ahk-%p-%m.profraw")
        target_dir = os.path.join(os.getcwd(), "target", "llvm-cov-manual")
        p = subprocess.run(
            ["cargo.exe", "test", "-p", "ahk", "--lib", "--target-dir", target_dir],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=300,
        )
        test_out = p.stdout.decode("utf-8", errors="replace")
        if p.returncode != 0:
            return ("failed", test_out)
        exes = sorted(
            glob.glob(os.path.join(target_dir, "debug", "build", "ahk", "*", "out", "ahk-*.exe")),
            key=os.path.getmtime,
            reverse=True,
        )
        if not exes:
            exes = sorted(
                glob.glob(os.path.join(target_dir, "debug", "deps", "ahk-*.exe")),
                key=os.path.getmtime,
                reverse=True,
            )
        profraws = glob.glob(os.path.join(prof_dir, "*.profraw"))
        if not exes or not profraws:
            return ("failed", f"missing exe ({len(exes)}) or profraw ({len(profraws)})\n{test_out[-800:]}")
        merged = os.path.join(prof_dir, "merged.profdata")
        profdata_bin = find_rustup_llvm_tool("llvm-profdata.exe")
        cov_bin = find_rustup_llvm_tool("llvm-cov.exe")
        subprocess.run([profdata_bin, "merge", "-sparse", *profraws, "-o", merged], check=True, timeout=60)
        rep = subprocess.run(
            [
                cov_bin,
                "report",
                "--ignore-filename-regex=\\.cargo|rustc",
                exes[0],
                f"--instr-profile={merged}",
                os.path.join("crates", "ahk", "src", "builtins.rs"),
                os.path.join("crates", "ahk", "src", "classes"),
            ],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=60,
        )
        return ("windows-llvm-cov", rep.stdout.decode("utf-8", errors="replace"))
    finally:
        shutil.rmtree(prof_dir, ignore_errors=True)


def parse_cov_table(text):
    rows = []
    # cargo-llvm-cov summary table columns: Filename Regions Missed Cover Functions Missed Cover Lines Missed Cover ...
    line_re = re.compile(
        r"^(?P<file>\S+?)\s+\d+\s+\d+\s+(?P<reg>[0-9.]+)%\s+\d+\s+\d+\s+(?P<fn>[0-9.]+)%\s+(?P<lines>\d+)\s+(?P<missed>\d+)\s+(?P<lcov>[0-9.]+)%"
    )
    for ln in text.splitlines():
        m = line_re.match(ln.strip())
        if m:
            rows.append({
                "file": m.group("file").replace("\\", "/"),
                "region_pct": float(m.group("reg")),
                "fn_pct": float(m.group("fn")),
                "lines": int(m.group("lines")),
                "missed": int(m.group("missed")),
                "line_pct": float(m.group("lcov")),
            })
    return rows


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--linux-cov", action="store_true")
    ap.add_argument("--skip-cov", action="store_true")
    args = ap.parse_args()

    surf_raw = subprocess.check_output([RUST_AHK, "--surface", "--behavior", "--json"], timeout=15)
    surf = json.loads(surf_raw.decode("utf-8"))
    entries = surf.get("entries", [])
    names = [e["name"] for e in entries if isinstance(e, dict) and "name" in e]
    print(f"Surface entries: {len(names)} (total={surf.get('total')}, refusals={surf.get('refusals')})", flush=True)

    scanned, freq = scan_corpus_frequencies(names)
    top = sorted(freq.items(), key=lambda kv: (-kv[1], kv[0]))[:30]
    print(f"\nTop 30 surface builtins/keywords across {scanned} corpus files:", flush=True)
    for name, count in top:
        print(f"  {name:24s} {count:6d}", flush=True)

    if args.skip_cov:
        return 0

    print("\nRunning llvm-cov summary (--lib -p ahk)...", flush=True)
    mode, cov_text = run_llvm_cov(use_linux=args.linux_cov)
    print(f"Coverage source: {mode}", flush=True)
    rows = parse_cov_table(cov_text)
    focus = [r for r in rows if ("builtins" in r["file"] or "classes/" in r["file"] or r["file"] == "TOTAL")]
    focus.sort(key=lambda r: (1 if r["file"] == "TOTAL" else 0, r["line_pct"]))
    print("\nLowest line-coverage modules in builtins / classes:", flush=True)
    for r in focus:
        print(f"  {r['file']:42s} lines={r['lines']:5d} missed={r['missed']:5d} line={r['line_pct']:6.2f}% reg={r['region_pct']:6.2f}% fn={r['fn_pct']:6.2f}%", flush=True)
    if not rows:
        print(cov_text[-1500:])
    return 0


if __name__ == "__main__":
    sys.exit(main())
