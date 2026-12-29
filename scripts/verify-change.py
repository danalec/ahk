#!/usr/bin/env python3
"""Single-Command Local Agent Verification Gate.

Runs the fast anti-regression stack in sequence with closed stdin
(`subprocess.DEVNULL`) so WSL Windows-interop calls never hang:

1. Dialect boundary ratchet (`scripts/check-dialect-boundaries.py`)
2. Audit registry integrity & zero-stale gate (`audit_registry.py check --fail-stale`)
3. Live 7-dialect cross-dialect probes (`cross_dialect_gate.py --skip-cargo`)
4. Rust dialect isolation suite (`cargo test -p ahk --test dialect_isolation`)
5. Rust oracle golden corpus & stateful runtime (`cargo test -p ahk --test oracle_corpus --test stateful_runtime`)
6. Optional `--with-oracle`: official v1/v2 headless parity (`ci_oracle_gate.py`)
7. Optional `--with-clippy`: workspace clippy (`-D warnings`)
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]


def detect_ahk_binary(explicit: str | None) -> Path | None:
    if explicit:
        p = Path(explicit).resolve()
        return p if p.is_file() else None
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


def detect_cargo(explicit: str | None, ahk_binary: Path | None) -> str | None:
    if explicit:
        return explicit
    if os.name != "nt" and ahk_binary is not None and ahk_binary.name.lower().endswith(".exe"):
        win_cargo = shutil.which("cargo.exe")
        if win_cargo:
            return win_cargo
    return shutil.which("cargo") or shutil.which("cargo.exe")


def run_step(label: str, cmd: list[str]) -> bool:
    print(f"\n==> [{label}] {' '.join(cmd)}")
    started = time.monotonic()
    proc = subprocess.run(
        cmd,
        cwd=REPO_ROOT,
        stdin=subprocess.DEVNULL,
        check=False,
    )
    elapsed = time.monotonic() - started
    if proc.returncode == 0:
        print(f"PASS [{label}] ({elapsed:.1f}s)")
        return True
    print(f"FAIL [{label}] (exit={proc.returncode}, {elapsed:.1f}s)", file=sys.stderr)
    return False


def main() -> int:
    parser = argparse.ArgumentParser(description="Run the unified local verification gate.")
    parser.add_argument("--binary", default=None, help="Path to compiled ahk binary.")
    parser.add_argument("--cargo", default=None, help="Path/name of cargo executable.")
    parser.add_argument("--no-cargo", action="store_true", help="Skip cargo test / clippy steps.")
    parser.add_argument(
        "--with-oracle",
        action="store_true",
        help="Run ci_oracle_gate.py against local official AutoHotkey v1/v2 binaries.",
    )
    parser.add_argument(
        "--strict-oracle",
        action="store_true",
        help="Require exact v2.0.34 version match (disables --allow-v2-patch-diff).",
    )
    parser.add_argument(
        "--with-clippy",
        action="store_true",
        help="Run `cargo clippy --workspace --all-targets -- -D warnings`.",
    )
    args = parser.parse_args()

    py = sys.executable
    ahk_bin = detect_ahk_binary(args.binary)
    if ahk_bin is None:
        print(
            "ERROR: No compiled ahk binary found under target/{debug,release}. "
            "Build one first (`cargo build -p ahk-cli`).",
            file=sys.stderr,
        )
        return 2

    steps: list[tuple[str, list[str]]] = [
        ("dialect-boundaries", [py, "scripts/check-dialect-boundaries.py"]),
        ("audit-registry", [py, "scripts/bug-hunt/audit_registry.py", "check", "--fail-stale"]),
        ("winget-manifests", [py, "scripts/release/winget.py", "--check"]),
        ("winget-self-test", [py, "scripts/release/winget.py", "--self-test"]),
        (
            "cross-dialect-probes",
            [
                py,
                "scripts/bug-hunt/cross_dialect_gate.py",
                "--skip-cargo",
                "--binary",
                str(ahk_bin),
            ],
        ),
    ]

    if not args.no_cargo:
        cargo = detect_cargo(args.cargo, ahk_bin)
        if cargo is None:
            print("ERROR: cargo not found on PATH.", file=sys.stderr)
            return 2
        steps.append(
            (
                "rust-dialect-isolation",
                [cargo, "test", "-p", "ahk", "--test", "dialect_isolation", "--", "--test-threads=1"],
            )
        )
        steps.append(
            (
                "rust-oracle-and-stateful",
                [
                    cargo,
                    "test",
                    "-p",
                    "ahk",
                    "--test",
                    "oracle_corpus",
                    "--test",
                    "stateful_runtime",
                    "--",
                    "--test-threads=1",
                ],
            )
        )
        if args.with_clippy:
            steps.append(
                (
                    "cargo-clippy",
                    [cargo, "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
                )
            )

    if args.with_oracle:
        cmd = [py, "scripts/bug-hunt/ci_oracle_gate.py", "--rust", str(ahk_bin)]
        if not args.strict_oracle:
            cmd.append("--allow-v2-patch-diff")
        steps.append(("official-oracle-gate", cmd))

    total_start = time.monotonic()
    for label, cmd in steps:
        if not run_step(label, cmd):
            return 1

    total_elapsed = time.monotonic() - total_start
    print(f"\nverify-change: ALL {len(steps)} GATE(S) PASSED in {total_elapsed:.1f}s.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
