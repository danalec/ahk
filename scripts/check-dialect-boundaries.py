#!/usr/bin/env python3
"""Dialect Boundary Ratchet Gate.

Enforces Phase 0 isolation invariants so cross-dialect coupling between `v1`
and `v2` cannot grow while Phase 1 decouples shared handlers into `core_ops`:

1. No new direct `v2` handlers in `crates/ahk/src/v1/table.rs`.
2. No increase in `v1/*.rs -> crate::{builtins,files,date,settings,...}::*` calls.
3. No increase in `v2` modules (`builtins.rs`, `variables.rs`, `classes/*`)
   reaching back into `crate::v1::*`.
4. No new ambiguous `dialect.name() == "v2"` checks outside `dialect.rs`
   (`V2::name()` returns `"v2"` for `v2`, `v2.1`, `h2`, `ks`, and `ks20`).

Pass `--print-current` to inspect live metrics (useful when tightening the
baseline as decoupling progresses).
"""

from __future__ import annotations

import argparse
import glob
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
AHK_SRC = REPO_ROOT / "crates" / "ahk" / "src"

# Ratchet 1: Direct v2 handlers referenced by crates/ahk/src/v1/table.rs
# (anything not starting with `super::`, `crate::v1::`, or `crate::h::`).
ALLOWED_V1_TABLE_SHARED_HANDLERS: dict[str, int] = {}

# Ratchet 2: Cross-calls or direct module imports from crates/ahk/src/v1/*.rs into shared v2 modules.
V1_TO_V2_RE = re.compile(
    r"crate::(?:builtins|files|date|settings|hotkeys|dialogs|pictures|classes|variables)\b"
    r"|(?<!crate::v1::)(?<!super::)(?<!self::)\b(?:builtins|dialogs|pictures|classes)::[A-Za-z0-9_]+"
)
MAX_V1_TO_V2_CALLS_BY_FILE: dict[str, int] = {}

# Ratchet 7: Forbid raw `is_the_v1` branching inside builtins/*.rs and classes/*.rs
# (must use dedicated v1 handlers or explicit compile-time DialectPolicy flags).
BUILTINS_CLASSES_V1_BRANCH_RE = re.compile(r"\bis_the_v1\b")

# Ratchet 5: Forbid wildcard `use crate::builtins::*;` in v1/table.rs.
FORBIDDEN_V1_TABLE_WILDCARD_RE = re.compile(r"use\s+crate::builtins::\*")

# Ratchet 6: Forbid dialect-branching or v1/au3 coupling inside core_ops/*.rs code lines.
CORE_OPS_FORBIDDEN_RE = re.compile(
    r"\b(?:is_the_v1|legacy_commands|is_keysharp|is_the_h|is_au3|set_the_error_level)\b|crate::(?:v1|au3)::"
)

# Ratchet 8: Forbid au3 modules from calling AHK dialect handlers (builtins, v1, classes, variables, h).
AU3_TO_AHK_RE = re.compile(
    r"crate::(?:builtins|v1|classes|variables|h|extensions)\b"
)

# Ratchet 9: Forbid AHK dialect modules from reaching into crate::au3::*.
AHK_TO_AU3_RE = re.compile(r"crate::au3::")

# Ratchet 3: Reverse calls from v2 surface modules into crate::v1::*.
V2_TO_V1_RE = re.compile(r"crate::v1::")
MAX_V2_TO_V1_CALLS_BY_FILE: dict[str, int] = {}

# Ratchet 4: Ambiguous `.name() == "v2"` checks outside dialect.rs.
AMBIGUOUS_NAME_RE = re.compile(
    r'\.name\(\)\s*(?:==|!=)\s*"v2"|\.name\(\)\.eq_ignore_ascii_case\("v2"\)'
)
MAX_AMBIGUOUS_NAME_CHECKS_BY_FILE: dict[str, int] = {}


def rel_path(path: Path) -> str:
    return path.relative_to(REPO_ROOT).as_posix()


def measure_v1_table_shared_handlers() -> dict[str, int]:
    table_path = AHK_SRC / "v1" / "table.rs"
    text = table_path.read_text(encoding="utf-8")
    counts: dict[str, int] = {}
    for match in re.finditer(r"handler:\s*([^,\n]+)", text):
        handler = match.group(1).strip()
        if handler.startswith(("super::", "crate::v1::", "crate::h::")):
            continue
        counts[handler] = counts.get(handler, 0) + 1
    return dict(sorted(counts.items()))


def measure_v1_to_v2_calls() -> dict[str, int]:
    counts: dict[str, int] = {}
    for path in sorted((AHK_SRC / "v1").glob("*.rs")):
        hit_count = 0
        for line in path.read_text(encoding="utf-8").splitlines():
            code_only = line.split("//", 1)[0]
            hit_count += len(V1_TO_V2_RE.findall(code_only))
        if hit_count:
            counts[rel_path(path)] = hit_count
    return counts


def measure_v1_branching_in_builtins_and_classes() -> dict[str, list[int]]:
    hits: dict[str, list[int]] = {}
    for sub in ("builtins", "classes"):
        for path in sorted((AHK_SRC / sub).glob("*.rs")):
            lines = [
                idx
                for idx, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1)
                if BUILTINS_CLASSES_V1_BRANCH_RE.search(line.split("//", 1)[0])
            ]
            if lines:
                hits[rel_path(path)] = lines
    return hits


def measure_v2_to_v1_calls() -> dict[str, int]:
    builtins_dir = AHK_SRC / "builtins"
    builtins_targets = (
        sorted(builtins_dir.glob("*.rs")) if builtins_dir.is_dir() else [AHK_SRC / "builtins.rs"]
    )
    targets = [
        *builtins_targets,
        AHK_SRC / "variables.rs",
        *sorted((AHK_SRC / "classes").glob("*.rs")),
    ]
    counts: dict[str, int] = {}
    for path in targets:
        text = path.read_text(encoding="utf-8")
        hits = V2_TO_V1_RE.findall(text)
        if hits:
            counts[rel_path(path)] = len(hits)
    return counts


def measure_ambiguous_name_checks() -> dict[str, list[int]]:
    hits_by_file: dict[str, list[int]] = {}
    for path in sorted(AHK_SRC.rglob("*.rs")):
        rp = rel_path(path)
        if rp == "crates/ahk/src/dialect.rs":
            continue
        lines = path.read_text(encoding="utf-8").splitlines()
        line_nums = [idx for idx, line in enumerate(lines, 1) if AMBIGUOUS_NAME_RE.search(line)]
        if line_nums:
            hits_by_file[rp] = line_nums
    return hits_by_file


def measure_au3_to_ahk_calls() -> dict[str, list[int]]:
    au3_dir = AHK_SRC / "au3"
    hits: dict[str, list[int]] = {}
    if not au3_dir.is_dir():
        return hits
    for path in sorted(au3_dir.rglob("*.rs")):
        lines = [
            idx
            for idx, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1)
            if AU3_TO_AHK_RE.search(line.split("//", 1)[0])
        ]
        if lines:
            hits[rel_path(path)] = lines
    return hits


def measure_ahk_to_au3_calls() -> dict[str, list[int]]:
    hits: dict[str, list[int]] = {}
    targets: list[Path] = []
    for sub in ("builtins", "v1", "classes", "h"):
        d = AHK_SRC / sub
        if d.is_dir():
            targets.extend(sorted(d.rglob("*.rs")))
    for single in ("variables.rs", "h.rs", "extensions.rs"):
        p = AHK_SRC / single
        if p.is_file():
            targets.append(p)
    for path in targets:
        lines = [
            idx
            for idx, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1)
            if AHK_TO_AU3_RE.search(line.split("//", 1)[0])
        ]
        if lines:
            hits[rel_path(path)] = lines
    return hits


def check_all(print_current: bool = False) -> int:
    v1_table = measure_v1_table_shared_handlers()
    v1_to_v2 = measure_v1_to_v2_calls()
    v2_to_v1 = measure_v2_to_v1_calls()
    ambiguous = measure_ambiguous_name_checks()
    v1_branches = measure_v1_branching_in_builtins_and_classes()
    au3_to_ahk = measure_au3_to_ahk_calls()
    ahk_to_au3 = measure_ahk_to_au3_calls()

    if print_current:
        print(f"v1_table_shared_handlers ({len(v1_table)} unique, {sum(v1_table.values())} rows):")
        for k, v in v1_table.items():
            print(f"  {k}: {v}")
        print(f"\nv1_to_v2_calls ({sum(v1_to_v2.values())} total):")
        for k, v in v1_to_v2.items():
            print(f"  {k}: {v}")
        print(f"\nv2_to_v1_calls ({sum(v2_to_v1.values())} total):")
        for k, v in v2_to_v1.items():
            print(f"  {k}: {v}")
        print(f"\nambiguous_name_checks ({sum(len(v) for v in ambiguous.values())} total):")
        for k, v in ambiguous.items():
            print(f"  {k}: lines {v}")
        print(f"\nbuiltins_classes_is_the_v1 ({sum(len(v) for v in v1_branches.values())} total):")
        for k, v in v1_branches.items():
            print(f"  {k}: lines {v}")
        print()

    errors: list[str] = []
    tighten_hints: list[str] = []

    # Check Ratchet 1
    for handler, count in v1_table.items():
        allowed = ALLOWED_V1_TABLE_SHARED_HANDLERS.get(handler, 0)
        if count > allowed:
            errors.append(
                f"[Ratchet 1] crates/ahk/src/v1/table.rs introduces or increases shared v2 handler "
                f"'{handler}' ({count} > allowed {allowed}). Implement in crate::v1 or core_ops instead."
            )
    if sum(v1_table.values()) < sum(ALLOWED_V1_TABLE_SHARED_HANDLERS.values()):
        tighten_hints.append(
            f"Ratchet 1 improved ({sum(v1_table.values())} < {sum(ALLOWED_V1_TABLE_SHARED_HANDLERS.values())}); "
            "tighten ALLOWED_V1_TABLE_SHARED_HANDLERS in scripts/check-dialect-boundaries.py."
        )

    # Check Ratchet 2
    for path, count in v1_to_v2.items():
        allowed = MAX_V1_TO_V2_CALLS_BY_FILE.get(path, 0)
        if count > allowed:
            errors.append(
                f"[Ratchet 2] {path} increased cross-calls into shared v2 modules ({count} > allowed {allowed})."
            )
    if sum(v1_to_v2.values()) < sum(MAX_V1_TO_V2_CALLS_BY_FILE.values()):
        tighten_hints.append(
            f"Ratchet 2 improved ({sum(v1_to_v2.values())} < {sum(MAX_V1_TO_V2_CALLS_BY_FILE.values())}); "
            "tighten MAX_V1_TO_V2_CALLS_BY_FILE in scripts/check-dialect-boundaries.py."
        )

    # Check Ratchet 3
    for path, count in v2_to_v1.items():
        allowed = MAX_V2_TO_V1_CALLS_BY_FILE.get(path, 0)
        if count > allowed:
            errors.append(
                f"[Ratchet 3] {path} increased reverse calls into crate::v1:: ({count} > allowed {allowed})."
            )
    if sum(v2_to_v1.values()) < sum(MAX_V2_TO_V1_CALLS_BY_FILE.values()):
        tighten_hints.append(
            f"Ratchet 3 improved ({sum(v2_to_v1.values())} < {sum(MAX_V2_TO_V1_CALLS_BY_FILE.values())}); "
            "tighten MAX_V2_TO_V1_CALLS_BY_FILE in scripts/check-dialect-boundaries.py."
        )

    # Check Ratchet 4
    for path, lines in ambiguous.items():
        allowed = MAX_AMBIGUOUS_NAME_CHECKS_BY_FILE.get(path, 0)
        if len(lines) > allowed:
            errors.append(
                f"[Ratchet 4] {path}:{lines} added ambiguous `.name() == \"v2\"` check "
                f"({len(lines)} > allowed {allowed}). Use `the_name_to_parse_again()` or capability methods."
            )
    total_ambig = sum(len(v) for v in ambiguous.values())
    if total_ambig < sum(MAX_AMBIGUOUS_NAME_CHECKS_BY_FILE.values()):
        tighten_hints.append(
            f"Ratchet 4 improved ({total_ambig} < {sum(MAX_AMBIGUOUS_NAME_CHECKS_BY_FILE.values())}); "
            "tighten MAX_AMBIGUOUS_NAME_CHECKS_BY_FILE in scripts/check-dialect-boundaries.py."
        )

    # Check Ratchet 5 (no wildcard `use crate::builtins::*;` in v1/table.rs)
    v1_table_text = (AHK_SRC / "v1" / "table.rs").read_text(encoding="utf-8")
    if FORBIDDEN_V1_TABLE_WILDCARD_RE.search(v1_table_text):
        errors.append(
            "[Ratchet 5] crates/ahk/src/v1/table.rs must not contain `use crate::builtins::*;`."
        )

    # Check Ratchet 6 (core_ops must remain strictly dialect-neutral)
    core_ops_dir = AHK_SRC / "core_ops"
    if core_ops_dir.exists():
        for path in sorted(core_ops_dir.rglob("*.rs")):
            for line_no, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                code_only = line.split("//", 1)[0]
                if CORE_OPS_FORBIDDEN_RE.search(code_only):
                    errors.append(
                        f"[Ratchet 6] {rel_path(path)}:{line_no} contains forbidden dialect check: {code_only.strip()}"
                    )

    # Check Ratchet 7 (zero raw is_the_v1 branching in builtins/*.rs and classes/*.rs)
    for path, lines in v1_branches.items():
        errors.append(
            f"[Ratchet 7] {path}:{lines} contains raw `is_the_v1` branching. "
            "Use dedicated v1 handlers or explicit compile-time DialectPolicy flags."
        )

    # Check Ratchet 8 (zero au3 -> AHK dialect coupling)
    for path, lines in au3_to_ahk.items():
        errors.append(
            f"[Ratchet 8] {path}:{lines} couples au3 to AHK dialect modules "
            "(builtins/v1/classes/variables/h/extensions). Use core_ops/desktop instead."
        )

    # Check Ratchet 9 (zero AHK dialect -> au3 coupling)
    for path, lines in ahk_to_au3.items():
        errors.append(
            f"[Ratchet 9] {path}:{lines} reaches into crate::au3:: from an AHK dialect module."
        )

    for hint in tighten_hints:
        print(f"HINT: {hint}")

    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1

    total_v1_branches = sum(len(v) for v in v1_branches.values())
    total_au3_to_ahk = sum(len(v) for v in au3_to_ahk.values())
    total_ahk_to_au3 = sum(len(v) for v in ahk_to_au3.values())
    print(
        "Dialect boundary check passed: "
        f"v1_table_shared={sum(v1_table.values())}/{sum(ALLOWED_V1_TABLE_SHARED_HANDLERS.values())} rows, "
        f"v1->v2={sum(v1_to_v2.values())}/{sum(MAX_V1_TO_V2_CALLS_BY_FILE.values())}, "
        f"v2->v1={sum(v2_to_v1.values())}/{sum(MAX_V2_TO_V1_CALLS_BY_FILE.values())}, "
        f"ambiguous_v2_name={total_ambig}/{sum(MAX_AMBIGUOUS_NAME_CHECKS_BY_FILE.values())}, "
        f"builtins_classes_is_the_v1={total_v1_branches}/0, "
        f"au3->ahk={total_au3_to_ahk}/0, ahk->au3={total_ahk_to_au3}/0."
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Enforce dialect boundary ratchets.")
    parser.add_argument(
        "--print-current",
        action="store_true",
        help="Print current per-file metrics before checking ratchets.",
    )
    args = parser.parse_args()
    return check_all(print_current=args.print_current)


if __name__ == "__main__":
    raise SystemExit(main())
