"""Run the probes of QPV on the tree and on the binary of the official v1.

    python scripts/probe-qpv.py --probe target/tmp/qpvprobe2/probe-erase.ahk

The answer of the official is the truth, and the answer of the tree has to be
the same.  The probe writes its answer to the standard output, and the two
answers are printed side by side.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TREE = REPO / "target" / "release" / "ahk.exe"
V1 = Path(os.environ["TEMP"]) / "ahk_init" / "v1" / "bin" / "AutoHotkeyU64.exe"


def run_official(script: Path, work: Path, timeout: float = 20.0) -> str:
    """The answer of the official v1 to the probe."""
    command = [str(V1), "/ErrorStdOut", str(script)]
    process = subprocess.Popen(
        command, cwd=str(work), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        out, _ = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        process.communicate()
        return "<the official did not stop>"
    return out or ""


def run_tree(script: Path, work: Path, dialect: str = "v1", timeout: float = 40.0) -> str:
    """The answer of the tree to the probe."""
    command = [str(TREE), f"--dialect={dialect}", str(script)]
    process = subprocess.Popen(
        command, cwd=str(work), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    try:
        out, _ = process.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        process.communicate()
        return "<the tree did not stop>"
    return out or ""


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--probe", required=True)
    parser.add_argument("--dir", default="target/tmp/qpvprobe2")
    args = parser.parse_args()

    probe = Path(args.probe)
    if not probe.is_absolute():
        probe = REPO / probe
    work = REPO / args.dir
    work.mkdir(parents=True, exist_ok=True)

    official = run_official(probe, work)
    tree = run_tree(probe, work)

    print("=== the official v1 ===")
    print(official.strip() or "(nothing)")
    print()
    print("=== the tree ===")
    print(tree.strip() or "(nothing)")
    print()
    print("=== the verdict: %s ===" % ("the same" if official.strip() == tree.strip() else "DIFFERENT"))
    return 0 if official.strip() == tree.strip() else 1


if __name__ == "__main__":
    sys.exit(main())
