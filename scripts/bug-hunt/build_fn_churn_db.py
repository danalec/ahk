#!/usr/bin/env python3
"""Build a SQLite database of all Rust functions and AHK symbols with Forgejo churn counts.

Replays `forgejo/master` (`--first-parent -m --reverse --root -U0 --no-renames`)
in a single streaming pass over `*.rs` files, reconstructing exact before/after
file contents and function line spans at every commit, then verifies the final
reconstructed tree against `forgejo/master` blobs via `git cat-file --batch`.

Outputs (default): `.dev/forgejo_function_churn.sqlite`
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import sqlite3
import subprocess
import sys
import time
from collections import defaultdict
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Iterator

REPO_ROOT = Path(__file__).resolve().parents[2]
AUDIT_REGISTRY_DIR = REPO_ROOT / "scripts" / "bug-hunt"
AUDIT_DIR = REPO_ROOT / "crates" / "ahk" / "reference" / "audit"
DEFAULT_DB = REPO_ROOT / ".dev" / "forgejo_function_churn.sqlite"

if str(AUDIT_REGISTRY_DIR) not in sys.path:
    sys.path.insert(0, str(AUDIT_REGISTRY_DIR))

import audit_registry as ar  # noqa: E402

HUNK_RE = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
FN_DECL_RE = re.compile(
    r"^\s*(?:(?:pub(?:\s*\([^)]*\))?)\s+)?"
    r"(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?"
    r"(?:extern\s+(?:\"[^\"]*\"\s+)?)?"
    r"fn\s+([A-Za-z_][A-Za-z0-9_]*)\b"
)
IMPL_RE = re.compile(r"^\s*(?:unsafe\s+)?impl(?:\s*<[^>]*>)?\s+(.+?)\s*(?:where\b|\{|$)")
MOD_RE = re.compile(r"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{")
TRAIT_RE = re.compile(r"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?(?:unsafe\s+)?trait\s+([A-Za-z_][A-Za-z0-9_]*)\b")
VIS_RE = re.compile(r"^\s*(pub(?:\s*\([^)]*\))?)\s+")
QUOTED_RE = re.compile(r'"([A-Za-z_][A-Za-z0-9_.#]*)"')
CALL_IDENT_RE = re.compile(r"\b([a-z_][a-z0-9_]*)\s*\(")

AHK_DISPATCH_FILES = (
    "crates/ahk/src/builtins/table.rs",
    "crates/ahk/src/builtins.rs",
    "crates/ahk/src/v1/table.rs",
    "crates/ahk/src/h.rs",
    "crates/ahk/src/variables.rs",
    "crates/ahk/src/v1/variables.rs",
    "crates/ahk/src/extensions.rs",
    "crates/ahk/src/h/struct_object.rs",
)


@dataclass
class FnSpan:
    name: str
    owner: str
    mod_path: str
    start_line: int  # 1-based inclusive
    end_line: int    # 1-based inclusive
    visibility: str
    is_async: bool
    is_unsafe: bool
    is_test: bool
    signature: str
    body_sha: str

    @property
    def qualified(self) -> str:
        parts = []
        if self.mod_path:
            parts.append(self.mod_path)
        if self.owner:
            parts.append(self.owner)
        parts.append(self.name)
        return "::".join(parts)

    @property
    def key(self) -> tuple[str, str, str]:
        return (self.mod_path, self.owner, self.name)


def git_exe() -> str:
    return "git.exe" if os.name != "nt" and Path("/mnt/c").exists() else "git"


def crate_of(path: str) -> str:
    parts = path.split("/")
    if len(parts) >= 2 and parts[0] == "crates":
        return parts[1]
    return parts[0] if parts else ""


def is_test_path(path: str) -> bool:
    return (
        "/tests/" in path
        or path.startswith("tests/")
        or path.endswith(("/tests.rs", "_tests.rs", "_test.rs"))
    )


def module_family(path: str) -> tuple[str, str]:
    """Group split submodules with their monolith parent without merging sibling modules.

    Examples:
      `crates/ahk/src/builtins.rs`                -> `("crates/ahk/src", "builtins")`
      `crates/ahk/src/builtins/windows_system.rs` -> `("crates/ahk/src", "builtins")`
      `crates/ahk/src/classes/gui.rs`             -> `("crates/ahk/src/classes", "gui")`
      `crates/ahk/src/classes/map.rs`             -> `("crates/ahk/src/classes", "map")`
    """
    parts = path.split("/")
    if len(parts) >= 4 and parts[0] == "crates" and parts[2] == "src":
        stem_dir = parts[3]
        if len(parts) == 4:
            stem = stem_dir[:-3] if stem_dir.endswith(".rs") else stem_dir
            return ("/".join(parts[:3]), stem)
        if stem_dir == "classes":
            file_stem = parts[4][:-3] if parts[4].endswith(".rs") else parts[4]
            return ("/".join(parts[:4]), file_stem)
        return ("/".join(parts[:3]), stem_dir)
    parent = "/".join(parts[:-1])
    stem = parts[-1][:-3] if parts[-1].endswith(".rs") else parts[-1]
    if stem == "mod" and len(parts) >= 2:
        return ("/".join(parts[:-2]), parts[-2])
    return (parent, stem)


def move_group_key(path: str, mod_path: str, owner: str, name: str, is_test: bool) -> tuple:
    if is_test or is_test_path(path):
        return ("test", path, mod_path, owner, name)
    if owner:
        return ("impl", crate_of(path), owner, name)
    fam_dir, fam_stem = module_family(path)
    return ("free", fam_dir, fam_stem, mod_path, name)


def extract_impl_owner(header: str) -> str:
    m = IMPL_RE.match(header)
    if not m:
        return ""
    body = m.group(1).strip()
    # Handle `Trait for Type` -> take `Type`
    if " for " in body:
        body = body.split(" for ", 1)[1].strip()
    # Remove trailing `{` or `where ...`
    body = body.split("{", 1)[0].strip()
    # Remove generic arguments `<...>` recursively
    out = []
    depth = 0
    for ch in body:
        if ch == "<":
            depth += 1
        elif ch == ">":
            depth = max(0, depth - 1)
        elif depth == 0:
            out.append(ch)
    cleaned = "".join(out).strip()
    # Take the last path segment (ignoring refs/tuples gracefully)
    cleaned = cleaned.lstrip("&").strip()
    if "::" in cleaned:
        cleaned = cleaned.rsplit("::", 1)[-1].strip()
    return cleaned[:80]


def strip_rust_line_code(
    line: str, state: list[int]
) -> str:
    """Replace strings, char literals, and comments with spaces while tracking multiline state.

    state = [block_comment_depth, raw_str_hashes (-1 = not in raw str), in_normal_str]
    """
    n = len(line)
    i = 0
    out: list[str] = []
    bc_depth, raw_hashes, in_str = state

    while i < n:
        ch = line[i]
        nxt = line[i + 1] if i + 1 < n else ""

        if bc_depth > 0:
            if ch == "/" and nxt == "*":
                bc_depth += 1
                out.append("  ")
                i += 2
            elif ch == "*" and nxt == "/":
                bc_depth -= 1
                out.append("  ")
                i += 2
            else:
                out.append(" ")
                i += 1
            continue

        if raw_hashes >= 0:
            if ch == '"':
                end_ok = True
                if raw_hashes > 0:
                    if i + 1 + raw_hashes <= n and all(
                        line[i + 1 + k] == "#" for k in range(raw_hashes)
                    ):
                        out.append(" " * (1 + raw_hashes))
                        i += 1 + raw_hashes
                        raw_hashes = -1
                        continue
                    end_ok = False
                if end_ok:
                    out.append(" ")
                    i += 1
                    raw_hashes = -1
                    continue
            out.append(" ")
            i += 1
            continue

        if in_str:
            if ch == "\\":
                out.append("  " if i + 1 < n else " ")
                i += 2
            elif ch == '"':
                in_str = 0
                out.append(" ")
                i += 1
            else:
                out.append(" ")
                i += 1
            continue

        # Normal code
        if ch == "/" and nxt == "/":
            out.append(" " * (n - i))
            break
        if ch == "/" and nxt == "*":
            bc_depth = 1
            out.append("  ")
            i += 2
            continue
        # Raw string literal: r"...", r#"..."#, br#"..."#
        if ch == "r" or (ch == "b" and nxt == "r"):
            prev = line[i - 1] if i > 0 else " "
            if not (prev.isalnum() or prev == "_"):
                j = i + (2 if ch == "b" else 1)
                hashes = 0
                while j < n and line[j] == "#":
                    hashes += 1
                    j += 1
                if j < n and line[j] == '"':
                    raw_hashes = hashes
                    out.append(" " * (j - i + 1))
                    i = j + 1
                    continue
        if ch == '"':
            in_str = 1
            out.append(" ")
            i += 1
            continue
        if ch == "'":
            # Distinguish char literal `'x'` / `'\n'` from lifetime `'a`
            if nxt == "\\":
                close = line.find("'", i + 2)
                if close != -1 and close - i <= 12:
                    out.append(" " * (close - i + 1))
                    i = close + 1
                    continue
            elif i + 2 < n and line[i + 2] == "'":
                out.append("   ")
                i += 3
                continue
            out.append("'")
            i += 1
            continue

        out.append(ch)
        i += 1

    state[0] = bc_depth
    state[1] = raw_hashes
    state[2] = in_str
    return "".join(out)


def parse_rust_functions(lines: list[str]) -> list[FnSpan]:
    """Extract all Rust `fn` definitions (with body braces) from file lines."""
    spans: list[FnSpan] = []
    state = [0, -1, 0]
    depth = 0
    # Stack entries: (open_depth, kind, label, fn_meta_or_none)
    stack: list[tuple[int, str, str, dict | None]] = []
    pending_fn: dict | None = None
    pending_scope: tuple[str, str] | None = None
    pending_buf: list[str] = []
    pending_attr_test = False
    pending_cfg_test = False
    cfg_test_depths: list[int] = []
    attr_depth = 0
    attr_is_test_buf: list[str] = []

    def current_owner() -> str:
        for _, kind, label, _ in reversed(stack):
            if kind in ("impl", "trait"):
                return label
            if kind == "fn":
                break
        return ""

    def current_mod() -> str:
        return "::".join(label for _, kind, label, _ in stack if kind == "mod")

    def in_test_scope() -> bool:
        return bool(cfg_test_depths)

    for idx, raw in enumerate(lines, start=1):
        code = strip_rust_line_code(raw, state)
        stripped = code.strip()
        raw_stripped = raw.strip()

        # Track #[test] / #[cfg(test)] attributes (on raw text before stripping, ignore comments)
        if attr_depth > 0 or (
            stripped.startswith("#[") and pending_fn is None and pending_scope is None
        ):
            attr_is_test_buf.append(raw_stripped)
            attr_depth += stripped.count("[") - stripped.count("]")
            if attr_depth <= 0:
                attr_depth = 0
                joined = " ".join(attr_is_test_buf)
                attr_is_test_buf.clear()
                if re.search(r"#\[\s*(?:[\w:]+::)?test\b", joined):
                    pending_attr_test = True
                if re.search(r"#\[\s*cfg\s*\(\s*test\s*\)", joined):
                    pending_cfg_test = True
        elif not stripped:
            pass

        # Start tracking a new fn / impl / trait / mod header at top-level or inside impl/trait/mod
        # (Allow nested `fn` inside functions too — check pending_fn is None.)
        if pending_fn is None and pending_scope is None and stripped:
            m_fn = FN_DECL_RE.match(raw) if not stripped.startswith("//") else None
            # Verify match isn't inside a comment/string by checking `code`
            if m_fn and FN_DECL_RE.match(code):
                fn_name = m_fn.group(1)
                vis_m = VIS_RE.match(code)
                vis = vis_m.group(1) if vis_m else ""
                is_async = bool(re.search(r"\basync\s+fn\b", code))
                is_unsafe = bool(re.search(r"\bunsafe\s+(?:extern\s+)?fn\b", code))
                pending_fn = {
                    "name": fn_name,
                    "owner": current_owner(),
                    "mod_path": current_mod(),
                    "start_line": idx,
                    "visibility": vis,
                    "is_async": is_async,
                    "is_unsafe": is_unsafe,
                    "is_test": pending_attr_test or in_test_scope(),
                    "signature": raw_stripped[:200],
                }
                pending_attr_test = False
                pending_cfg_test = False
                pending_buf = [code]
            elif (
                (m_mod := MOD_RE.match(code))
                and not stripped.startswith("mod ")
                or MOD_RE.match(code)
            ):
                m_mod = MOD_RE.match(code)
                if m_mod:
                    pending_scope = ("mod", m_mod.group(1))
                    if pending_cfg_test:
                        pending_scope = ("mod_test", m_mod.group(1))
                        pending_cfg_test = False
                    pending_attr_test = False
                    pending_buf = [code]
            elif re.match(r"^\s*(?:unsafe\s+)?impl\b", code):
                pending_scope = ("impl", "")
                pending_buf = [code]
                pending_attr_test = False
            elif m_tr := TRAIT_RE.match(code):
                pending_scope = ("trait", m_tr.group(1))
                pending_buf = [code]
                pending_attr_test = False
            elif pending_cfg_test and stripped.startswith(("mod ", "pub mod ", "pub(")):
                m_mod2 = re.match(
                    r"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)", code
                )
                if m_mod2:
                    pending_scope = ("mod_test", m_mod2.group(1))
                    pending_cfg_test = False
                    pending_buf = [code]
            elif (
                pending_attr_test
                and not stripped.startswith(("#", "///", "//!", "const ", "static ", "type "))
                and not FN_DECL_RE.match(code)
            ):
                # Attribute belonged to something else
                pending_attr_test = False
        elif pending_fn is not None:
            pending_buf.append(code)
        elif pending_scope is not None:
            pending_buf.append(code)

        # Walk braces character by character on `code`
        for ch in code:
            if ch == "{":
                if pending_fn is not None:
                    # Only open the fn body if paren balance in header is closed
                    header_joined = " ".join(pending_buf)
                    # Check if we are in the body brace (not a const generic/default)
                    if "(" in header_joined and header_joined.count("(") <= header_joined.count(")"):
                        stack.append((depth, "fn", pending_fn["name"], pending_fn))
                        pending_fn = None
                        pending_buf = []
                    else:
                        stack.append((depth, "other", "", None))
                elif pending_scope is not None:
                    skind, slabel = pending_scope
                    if skind == "impl":
                        slabel = extract_impl_owner(" ".join(pending_buf))
                        stack.append((depth, "impl", slabel, None))
                    elif skind == "mod_test":
                        cfg_test_depths.append(depth)
                        stack.append((depth, "mod", slabel, None))
                    else:
                        stack.append((depth, skind, slabel, None))
                    pending_scope = None
                    pending_buf = []
                else:
                    stack.append((depth, "other", "", None))
                depth += 1
            elif ch == "}":
                depth = max(0, depth - 1)
                if stack and stack[-1][0] == depth:
                    _, kind, _, meta = stack.pop()
                    if cfg_test_depths and cfg_test_depths[-1] == depth:
                        cfg_test_depths.pop()
                    if kind == "fn" and meta is not None:
                        s = meta["start_line"]
                        body_text = "\n".join(lines[s - 1 : idx])
                        sha = hashlib.sha256(body_text.encode("utf-8", "replace")).hexdigest()[:16]
                        spans.append(
                            FnSpan(
                                name=meta["name"],
                                owner=meta["owner"],
                                mod_path=meta["mod_path"],
                                start_line=s,
                                end_line=idx,
                                visibility=meta["visibility"],
                                is_async=meta["is_async"],
                                is_unsafe=meta["is_unsafe"],
                                is_test=meta["is_test"],
                                signature=meta["signature"],
                                body_sha=sha,
                            )
                        )
            elif ch == ";":
                if pending_fn is not None:
                    header_joined = " ".join(pending_buf)
                    # Trait method declaration or extern fn declaration without body
                    if "(" in header_joined and header_joined.count("(") <= header_joined.count(")"):
                        pending_fn = None
                        pending_buf = []
                elif pending_scope is not None:
                    # `mod foo;`
                    pending_scope = None
                    pending_buf = []
                    pending_cfg_test = False

    spans.sort(key=lambda sp: (sp.start_line, -sp.end_line))
    return spans


def overlapping_spans(
    spans: list[FnSpan], start: int, count: int
) -> list[FnSpan]:
    if count <= 0:
        # Pure insertion/deletion boundary: match enclosing function strictly inside its body
        # (start < fn.start_line or start > fn.end_line does not touch the fn)
        return [sp for sp in spans if sp.start_line <= start <= sp.end_line]
    end = start + count - 1
    return [sp for sp in spans if sp.start_line <= end and sp.end_line >= start]


def normalize_lines(raw_bytes: bytes) -> list[str]:
    text = raw_bytes.decode("utf-8", "replace")
    return text.splitlines()


def apply_hunks(old_lines: list[str], hunks: list[tuple[int, int, int, int, list[str]]]) -> list[str]:
    """Apply unified-diff `-U0` hunks cleanly to `old_lines`."""
    new_lines: list[str] = []
    old_pos = 0  # 0-based index into old_lines
    for old_start, old_count, _new_start, _new_count, adds in hunks:
        if old_count == 0:
            # In unified diff `-U0`, insertion happens AFTER `old_start` (0 means before line 1).
            idx = old_start
        else:
            idx = old_start - 1
        idx = max(old_pos, min(idx, len(old_lines)))
        new_lines.extend(old_lines[old_pos:idx])
        new_lines.extend(adds)
        old_pos = min(idx + old_count, len(old_lines))
    new_lines.extend(old_lines[old_pos:])
    return new_lines


def is_dispatch_file(path: str) -> bool:
    if path in AHK_DISPATCH_FILES:
        return True
    if path.startswith("crates/ahk/src/classes/") and path.endswith(".rs"):
        return True
    return False


def extract_quoted_symbols(lines: list[str], start: int, count: int) -> set[str]:
    if count <= 0 or not lines:
        return set()
    lo = max(0, start - 1)
    hi = min(len(lines), start - 1 + count)
    found: set[str] = set()
    for ln in lines[lo:hi]:
        for m in QUOTED_RE.finditer(ln):
            val = m.group(1)
            if 1 <= len(val) <= 64:
                found.add(val.lower())
    return found


def stream_commits(git_bin: str, ref: str) -> tuple[dict[str, dict], set[str]]:
    """Collect metadata for all commits reachable from `ref` plus first-parent set."""
    all_commits: dict[str, dict] = {}
    first_parent: set[str] = set()

    fp_out = subprocess.check_output(
        [git_bin, "--no-optional-locks", "rev-list", "--first-parent", ref],
        stdin=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    ).decode("utf-8", "replace")
    for line in fp_out.splitlines():
        h = line.strip()
        if h:
            first_parent.add(h)

    log_out = subprocess.check_output(
        [
            git_bin,
            "--no-optional-locks",
            "log",
            "--reverse",
            "--format=%H%x00%h%x00%aI%x00%an%x00%P%x00%s",
            ref,
        ],
        stdin=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    ).decode("utf-8", "replace")
    for order, line in enumerate(log_out.splitlines(), start=1):
        parts = line.split("\x00", 5)
        if len(parts) < 6:
            continue
        full_hash, short_hash, date_iso, author, parents, subject = parts
        is_merge = 1 if len(parents.split()) > 1 else 0
        all_commits[full_hash] = {
            "hash": full_hash,
            "short_hash": short_hash,
            "date_iso": date_iso,
            "author": author,
            "subject": subject,
            "is_merge": is_merge,
            "on_first_parent": 1 if full_hash in first_parent else 0,
            "seq": order,
            "rs_files_changed": 0,
            "rs_insertions": 0,
            "rs_deletions": 0,
        }
    return all_commits, first_parent


def iter_rs_diffs(
    git_bin: str, ref: str
) -> Iterator[tuple[str, list[tuple[str, str, list[tuple[int, int, int, int, list[str]]]]]]]:
    """Stream `(commit_hash, [(path, status, hunks), ...])` for first-parent replay."""
    proc = subprocess.Popen(
        [
            git_bin,
            "--no-optional-locks",
            "-c",
            "core.quotepath=false",
            "log",
            "--first-parent",
            "-m",
            "--reverse",
            "--root",
            "--no-color",
            "--no-renames",
            "-U0",
            "--format=@@COMMIT@@%H",
            ref,
            "--",
            "*.rs",
        ],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        bufsize=1024 * 1024,
    )
    assert proc.stdout is not None

    cur_commit: str | None = None
    cur_files: list[tuple[str, str, list[tuple[int, int, int, int, list[str]]]]] = []
    cur_path: str | None = None
    cur_status = "M"
    cur_hunks: list[tuple[int, int, int, int, list[str]]] = []
    cur_hunk_hdr: tuple[int, int, int, int] | None = None
    cur_adds: list[str] = []

    def flush_hunk() -> None:
        nonlocal cur_hunk_hdr, cur_adds
        if cur_hunk_hdr is not None:
            o_s, o_c, n_s, n_c = cur_hunk_hdr
            cur_hunks.append((o_s, o_c, n_s, n_c, cur_adds))
            cur_hunk_hdr = None
            cur_adds = []

    def flush_file() -> None:
        nonlocal cur_path, cur_status, cur_hunks
        flush_hunk()
        if cur_path is not None:
            cur_files.append((cur_path, cur_status, cur_hunks))
            cur_path = None
            cur_status = "M"
            cur_hunks = []

    for raw in proc.stdout:
        line = raw.decode("utf-8", "replace")
        if line.endswith("\n"):
            line = line[:-1]
        if line.endswith("\r"):
            line = line[:-1]

        if line.startswith("@@COMMIT@@"):
            flush_file()
            if cur_commit is not None:
                yield (cur_commit, cur_files)
            cur_commit = line[10:].strip()
            cur_files = []
            continue

        if line.startswith("diff --git "):
            flush_file()
            # Parse b/<path> carefully
            rest = line[11:]
            marker = " b/"
            idx = rest.find(marker)
            if idx != -1:
                cur_path = rest[idx + 3 :]
            cur_status = "M"
            continue

        if cur_path is None:
            continue

        if line.startswith("new file mode "):
            cur_status = "A"
            continue
        if line.startswith("deleted file mode "):
            cur_status = "D"
            continue
        if line.startswith(("index ", "--- ", "+++ ", "old mode ", "new mode ")):
            continue
        if line.startswith("@@ "):
            m = HUNK_RE.match(line)
            if m:
                flush_hunk()
                o_s = int(m.group(1))
                o_c = int(m.group(2)) if m.group(2) is not None else 1
                n_s = int(m.group(3))
                n_c = int(m.group(4)) if m.group(4) is not None else 1
                cur_hunk_hdr = (o_s, o_c, n_s, n_c)
                cur_adds = []
            continue
        if cur_hunk_hdr is not None:
            if line.startswith("+"):
                cur_adds.append(line[1:])
            # `-` lines and `\ No newline at end of file` are ignored because we slice old_lines

    flush_file()
    if cur_commit is not None:
        yield (cur_commit, cur_files)

    rc = proc.wait()
    if rc != 0:
        err = proc.stderr.read().decode("utf-8", "replace") if proc.stderr else ""
        raise RuntimeError(f"git log failed ({rc}): {err}")


def verify_reconstructed_tree(
    git_bin: str, ref: str, files: dict[str, list[str]]
) -> tuple[int, int, list[str]]:
    """Verify reconstructed `*.rs` line counts against `forgejo/master` blobs."""
    ls_out = subprocess.check_output(
        [git_bin, "--no-optional-locks", "-c", "core.quotepath=false", "ls-tree", "-r", ref],
        stdin=subprocess.DEVNULL,
    ).decode("utf-8", "replace")
    expected: dict[str, str] = {}
    for line in ls_out.splitlines():
        if "\t" not in line:
            continue
        meta, path = line.split("\t", 1)
        if not path.endswith(".rs"):
            continue
        parts = meta.split()
        if len(parts) >= 3 and parts[1] == "blob":
            expected[path] = parts[2]

    mismatches: list[str] = []
    extra = sorted(set(files) - set(expected))
    missing = sorted(set(expected) - set(files))
    for p in extra:
        mismatches.append(f"EXTRA:{p}")
    for p in missing:
        mismatches.append(f"MISSING:{p}")

    # Batch-read actual blobs via `git cat-file --batch`
    common = sorted(set(expected) & set(files))
    batch_in = "\n".join(expected[p] for p in common).encode("utf-8") + b"\n"
    proc = subprocess.run(
        [git_bin, "--no-optional-locks", "cat-file", "--batch"],
        input=batch_in,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    )
    buf = proc.stdout
    pos = 0
    matched = 0
    for path in common:
        nl = buf.index(b"\n", pos)
        hdr = buf[pos:nl].decode("ascii")
        pos = nl + 1
        size = int(hdr.split()[2])
        blob = buf[pos : pos + size]
        pos += size + 1  # trailing LF
        actual_lines = blob.decode("utf-8", "replace").splitlines()
        if actual_lines == files[path]:
            matched += 1
        else:
            mismatches.append(f"DIFF:{path} (reconstructed={len(files[path])} vs git={len(actual_lines)})")
    return matched, len(expected), mismatches


def resolve_ahk_symbols(
    live_fns_by_file: dict[str, list[FnSpan]],
    files: dict[str, list[str]],
) -> list[dict]:
    """Map every symbol in `crates/ahk/reference/audit/*.tsv` to its Rust handler."""
    hh = ar.HandlerHasher()
    # Index live functions by (rel_to_src, name) and (full_path, name)
    fn_by_rel_name: dict[tuple[str, str], FnSpan] = {}
    fn_by_name_src: dict[str, tuple[str, FnSpan]] = {}
    for path, spans in live_fns_by_file.items():
        if not path.startswith("crates/ahk/src/"):
            continue
        rel = path[len("crates/ahk/src/") :]
        for sp in spans:
            fn_by_rel_name.setdefault((rel, sp.name), sp)
            fn_by_name_src.setdefault(sp.name, (rel, sp))

    def resolve_handler_loc(expr: str, v1_mode: bool) -> tuple[str, str]:
        tail = expr.split("::")[-1]
        candidates: list[str] = []
        if v1_mode:
            if "::" in expr:
                candidates.append(f"v1/{expr.split('::')[-2]}.rs")
            candidates.extend(
                [
                    "v1.rs",
                    "v1/mod.rs",
                    "v1/commands.rs",
                    "v1/families.rs",
                    "v1/names.rs",
                    "v1/strings.rs",
                    "v1/files.rs",
                    "v1/windows.rs",
                    "v1/math.rs",
                    "v1/controls.rs",
                    "v1/builtins_bridge.rs",
                    "v1/only_in_the_v1.rs",
                    "v1/memory.rs",
                    "v1/menus.rs",
                    "v1/patterns.rs",
                    "v1/arrays.rs",
                    "v1/ini_reg.rs",
                    "v1/misc.rs",
                    "h/archive.rs",
                    "h/native.rs",
                    "h/winapi.rs",
                    "h/threads.rs",
                    "h/control.rs",
                    "h/createscript.rs",
                    "h/dynacall.rs",
                    "h/memory.rs",
                    "h/sevenzip.rs",
                    "h/splash.rs",
                    "h/struct_object.rs",
                    "h/zip.rs",
                ]
            )
        else:
            if "::" in expr:
                mod = expr.split("::")[-2]
                candidates.extend([f"builtins/{mod}.rs", f"h/{mod}.rs", f"classes/{mod}.rs"])
            candidates.extend(
                sorted(
                    p[len("crates/ahk/src/") :]
                    for p in files
                    if p.startswith("crates/ahk/src/builtins/") and p.endswith(".rs")
                )
            )
            candidates.extend(["builtins.rs", "h.rs"])
        for rel in candidates:
            if (rel, tail) in fn_by_rel_name:
                return (f"crates/ahk/src/{rel}", tail)
        if tail in fn_by_name_src:
            rel, _ = fn_by_name_src[tail]
            return (f"crates/ahk/src/{rel}", tail)
        return ("", tail)

    # Also parse H extension tables in `crates/ahk/src/h.rs`
    h_handlers: dict[str, tuple[str, str]] = {}
    h_path = "crates/ahk/src/h.rs"
    if h_path in files:
        h_text = "\n".join(files[h_path])
        pat = re.compile(r"Builtin\s*\{(?P<body>.*?)\n\s*\}", re.DOTALL)
        for m in pat.finditer(h_text):
            body = m.group("body")
            nm = re.search(r'name:\s*"([^"]+)"', body)
            hm = re.search(r"handler:\s*([A-Za-z0-9_:]+)", body)
            if nm and hm:
                h_handlers[nm.group(1).lower()] = (hm.group(1), "")

    rows: list[dict] = []
    for dialect in ("v1", "v2", "v2.1", "h1", "h2", "ks"):
        tsv = AUDIT_DIR / f"{dialect}.tsv"
        if not tsv.exists():
            continue
        lines = tsv.read_text(encoding="utf-8").splitlines()
        if not lines:
            continue
        header = lines[0].split("\t")
        for line in lines[1:]:
            if not line.strip():
                continue
            vals = line.split("\t")
            rec = {header[i]: (vals[i] if i < len(vals) else "") for i in range(len(header))}
            sym = rec.get("symbol", "")
            kind = rec.get("kind", "")
            cls = rec.get("class", "")
            base_name = sym.split(".")[-1] if cls else sym
            key = base_name.lower()

            handler_file = ""
            handler_fn = ""
            dispatch_file = ""
            if cls or kind == "class":
                target_cls = cls or sym
                mod_rel = ar.CLASS_MODULE_MAP.get(target_cls)
                if not mod_rel and target_cls.startswith("Gui."):
                    mod_rel = "classes/gui.rs"
                full_mod = f"crates/ahk/src/{mod_rel or 'classes/mod.rs'}"
                if full_mod in files:
                    dispatch_file = full_mod
                    handler_file = full_mod
                    if kind != "class":
                        mod_text = "\n".join(files[full_mod])
                        arm = re.search(
                            rf'"{re.escape(base_name)}"\s*=>([^\n]*)',
                            mod_text,
                            re.IGNORECASE,
                        )
                        if arm:
                            rhs = arm.group(1)
                            for cm in CALL_IDENT_RE.finditer(rhs):
                                cand = cm.group(1)
                                if cand not in ("some", "ok", "err", "value", "box", "vec"):
                                    rel = mod_rel or "classes/mod.rs"
                                    if (rel, cand) in fn_by_rel_name:
                                        handler_fn = cand
                                        break
            if not handler_fn and dialect in ("v1", "h1") and key in hh._v1_handlers:
                expr, _ = hh._v1_handlers[key]
                dispatch_file = "crates/ahk/src/v1/table.rs"
                handler_file, handler_fn = resolve_handler_loc(expr, v1_mode=True)
            if not handler_fn and key in hh._v2_handlers:
                expr, _ = hh._v2_handlers[key]
                if not dispatch_file:
                    dispatch_file = "crates/ahk/src/builtins/table.rs"
                handler_file, handler_fn = resolve_handler_loc(expr, v1_mode=False)
            if not handler_fn and dialect in ("h1", "h2") and key in h_handlers:
                expr, _ = h_handlers[key]
                dispatch_file = "crates/ahk/src/h.rs"
                handler_file, handler_fn = resolve_handler_loc(
                    expr, v1_mode=(dialect == "h1")
                )
            if not dispatch_file and kind == "variable":
                bare = sym[2:].lower() if sym.lower().startswith("a_") else key
                for vf in (
                    "crates/ahk/src/variables.rs",
                    "crates/ahk/src/v1/variables.rs",
                    "crates/ahk/src/extensions.rs",
                ):
                    if vf in files:
                        txt = "\n".join(files[vf]).lower()
                        if f'"{bare}"' in txt or f'"{key}"' in txt:
                            dispatch_file = vf
                            if not handler_file:
                                handler_file = vf
                            break

            rows.append(
                {
                    "dialect": dialect,
                    "symbol": sym,
                    "kind": kind,
                    "class_name": cls,
                    "family": rec.get("family", ""),
                    "status": rec.get("status", ""),
                    "oracle": rec.get("oracle", ""),
                    "test_ref": rec.get("test_ref", ""),
                    "handler_sha": rec.get("handler_sha", ""),
                    "handler_file": handler_file,
                    "handler_fn": handler_fn,
                    "dispatch_file": dispatch_file,
                    "lookup_key": base_name.lower(),
                }
            )
    return rows


def create_schema(conn: sqlite3.Connection) -> None:
    conn.executescript(
        """
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;

        DROP VIEW IF EXISTS v_functions_never_modified_after_add;
        DROP VIEW IF EXISTS v_hotspots_by_dialect;
        DROP VIEW IF EXISTS v_hotspots_by_crate;
        DROP VIEW IF EXISTS v_hotspots_by_file;
        DROP VIEW IF EXISTS v_ahk_functions_by_name;
        DROP VIEW IF EXISTS v_top_ahk_functions;
        DROP VIEW IF EXISTS v_top_rust_functions;

        DROP TABLE IF EXISTS ahk_symbol_touches;
        DROP TABLE IF EXISTS ahk_symbols;
        DROP TABLE IF EXISTS function_touches;
        DROP TABLE IF EXISTS rust_functions;
        DROP TABLE IF EXISTS commits;
        DROP TABLE IF EXISTS metadata;

        CREATE TABLE metadata (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE commits (
            hash TEXT PRIMARY KEY,
            short_hash TEXT NOT NULL,
            seq INTEGER NOT NULL,
            date_iso TEXT NOT NULL,
            author TEXT NOT NULL,
            subject TEXT NOT NULL,
            is_merge INTEGER NOT NULL,
            on_first_parent INTEGER NOT NULL,
            rs_files_changed INTEGER NOT NULL,
            rs_insertions INTEGER NOT NULL,
            rs_deletions INTEGER NOT NULL
        );

        CREATE TABLE rust_functions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            file_path TEXT NOT NULL,
            crate_name TEXT NOT NULL,
            mod_path TEXT NOT NULL,
            owner TEXT NOT NULL,
            name TEXT NOT NULL,
            qualified_name TEXT NOT NULL,
            visibility TEXT NOT NULL,
            is_async INTEGER NOT NULL,
            is_unsafe INTEGER NOT NULL,
            is_test INTEGER NOT NULL,
            is_alive INTEGER NOT NULL,
            start_line INTEGER,
            end_line INTEGER,
            body_lines INTEGER,
            signature TEXT NOT NULL,
            touch_count INTEGER NOT NULL,
            add_count INTEGER NOT NULL,
            modify_count INTEGER NOT NULL,
            delete_count INTEGER NOT NULL,
            total_touches_across_moves INTEGER NOT NULL DEFAULT 0,
            distinct_files_across_moves INTEGER NOT NULL DEFAULT 1,
            lines_added INTEGER NOT NULL,
            lines_deleted INTEGER NOT NULL,
            distinct_authors INTEGER NOT NULL,
            first_commit TEXT,
            first_date TEXT,
            last_commit TEXT,
            last_date TEXT,
            UNIQUE(file_path, mod_path, owner, name)
        );

        CREATE TABLE function_touches (
            function_id INTEGER NOT NULL,
            commit_hash TEXT NOT NULL,
            change_kind TEXT NOT NULL,
            lines_added INTEGER NOT NULL,
            lines_deleted INTEGER NOT NULL,
            PRIMARY KEY (function_id, commit_hash),
            FOREIGN KEY (function_id) REFERENCES rust_functions(id),
            FOREIGN KEY (commit_hash) REFERENCES commits(hash)
        );

        CREATE TABLE ahk_symbols (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            dialect TEXT NOT NULL,
            symbol TEXT NOT NULL,
            kind TEXT NOT NULL,
            class_name TEXT NOT NULL,
            family TEXT NOT NULL,
            status TEXT NOT NULL,
            oracle TEXT NOT NULL,
            test_ref TEXT NOT NULL,
            handler_sha TEXT NOT NULL,
            handler_file TEXT NOT NULL,
            handler_fn TEXT NOT NULL,
            dispatch_file TEXT NOT NULL,
            handler_direct_touches INTEGER NOT NULL,
            handler_touches_across_moves INTEGER NOT NULL,
            dispatch_touches INTEGER NOT NULL,
            total_distinct_commits INTEGER NOT NULL,
            last_commit TEXT,
            last_date TEXT,
            UNIQUE(dialect, symbol, kind, class_name)
        );

        CREATE TABLE ahk_symbol_touches (
            symbol_id INTEGER NOT NULL,
            commit_hash TEXT NOT NULL,
            source TEXT NOT NULL,
            PRIMARY KEY (symbol_id, commit_hash, source),
            FOREIGN KEY (symbol_id) REFERENCES ahk_symbols(id),
            FOREIGN KEY (commit_hash) REFERENCES commits(hash)
        );

        CREATE INDEX idx_rf_name ON rust_functions(name);
        CREATE INDEX idx_rf_crate_owner_name ON rust_functions(crate_name, owner, name);
        CREATE INDEX idx_rf_touches ON rust_functions(touch_count DESC);
        CREATE INDEX idx_rf_total_touches ON rust_functions(total_touches_across_moves DESC);
        CREATE INDEX idx_rf_file ON rust_functions(file_path);
        CREATE INDEX idx_ft_commit ON function_touches(commit_hash);
        CREATE INDEX idx_ahk_symbol ON ahk_symbols(symbol);
        CREATE INDEX idx_ahk_dialect ON ahk_symbols(dialect);
        CREATE INDEX idx_ahk_touches ON ahk_symbols(total_distinct_commits DESC);
        CREATE INDEX idx_ast_commit ON ahk_symbol_touches(commit_hash);

        CREATE VIEW v_top_rust_functions AS
        SELECT
            id,
            crate_name,
            file_path,
            qualified_name,
            is_test,
            body_lines,
            touch_count AS current_file_touches,
            modify_count,
            total_touches_across_moves,
            distinct_files_across_moves,
            lines_added,
            lines_deleted,
            distinct_authors,
            first_date,
            last_date
        FROM rust_functions
        WHERE is_alive = 1
        ORDER BY total_touches_across_moves DESC, current_file_touches DESC, lines_added + lines_deleted DESC;

        CREATE VIEW v_top_ahk_functions AS
        SELECT
            id,
            dialect,
            symbol,
            kind,
            class_name,
            family,
            status,
            handler_file,
            handler_fn,
            handler_direct_touches,
            handler_touches_across_moves,
            dispatch_touches,
            total_distinct_commits,
            last_date
        FROM ahk_symbols
        ORDER BY total_distinct_commits DESC, handler_touches_across_moves DESC, symbol ASC;

        CREATE VIEW v_ahk_functions_by_name AS
        SELECT
            symbol,
            kind,
            class_name,
            COUNT(DISTINCT dialect) AS dialect_count,
            GROUP_CONCAT(DISTINCT dialect) AS dialects,
            MAX(total_distinct_commits) AS max_distinct_commits,
            MAX(handler_touches_across_moves) AS max_handler_touches,
            MAX(dispatch_touches) AS max_dispatch_touches,
            MAX(last_date) AS last_date
        FROM ahk_symbols
        GROUP BY symbol, kind, class_name
        ORDER BY max_distinct_commits DESC, symbol ASC;

        CREATE VIEW v_hotspots_by_file AS
        SELECT
            file_path,
            crate_name,
            COUNT(*) AS alive_functions,
            SUM(touch_count) AS total_fn_touches,
            SUM(lines_added) AS total_lines_added,
            SUM(lines_deleted) AS total_lines_deleted,
            MAX(touch_count) AS max_fn_touches,
            MAX(last_date) AS last_date
        FROM rust_functions
        WHERE is_alive = 1
        GROUP BY file_path, crate_name
        ORDER BY total_fn_touches DESC;

        CREATE VIEW v_hotspots_by_crate AS
        SELECT
            crate_name,
            COUNT(*) AS alive_functions,
            SUM(touch_count) AS total_fn_touches,
            SUM(lines_added) AS total_lines_added,
            SUM(lines_deleted) AS total_lines_deleted,
            MAX(touch_count) AS max_fn_touches
        FROM rust_functions
        WHERE is_alive = 1
        GROUP BY crate_name
        ORDER BY total_fn_touches DESC;

        CREATE VIEW v_hotspots_by_dialect AS
        SELECT
            dialect,
            COUNT(*) AS symbols,
            SUM(CASE WHEN total_distinct_commits > 0 THEN 1 ELSE 0 END) AS mapped_symbols,
            ROUND(AVG(total_distinct_commits), 2) AS avg_commits,
            MAX(total_distinct_commits) AS max_commits
        FROM ahk_symbols
        GROUP BY dialect
        ORDER BY avg_commits DESC;

        CREATE VIEW v_functions_never_modified_after_add AS
        SELECT
            crate_name,
            file_path,
            qualified_name,
            body_lines,
            first_date,
            is_test
        FROM rust_functions
        WHERE is_alive = 1 AND modify_count = 0
        ORDER BY first_date ASC, file_path ASC, name ASC;
        """
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ref", default="forgejo/master", help="Git ref to replay")
    parser.add_argument("--out", type=Path, default=DEFAULT_DB, help="Output SQLite DB path")
    args = parser.parse_args()

    t0 = time.monotonic()
    git_bin = git_exe()
    head_hash = subprocess.check_output(
        [git_bin, "--no-optional-locks", "rev-parse", args.ref],
        stdin=subprocess.DEVNULL,
    ).decode("ascii").strip()

    print(f"Collecting commit metadata for {args.ref} ({head_hash[:9]})...")
    commits, _first_parent = stream_commits(git_bin, args.ref)
    print(f"  total reachable commits: {len(commits)}")

    # In-memory reconstructed file state + live function spans
    files: dict[str, list[str]] = {}
    spans_by_file: dict[str, list[FnSpan]] = {}

    # Track per (file_path, mod_path, owner, name) history
    fn_meta: dict[tuple[str, str, str, str], dict] = {}
    fn_touches: dict[tuple[str, str, str, str], dict[str, tuple[str, int, int]]] = defaultdict(dict)
    # Track quoted AHK symbol touches inside dispatch/class files: (file_path, lower_symbol) -> set(commit_hash)
    dispatch_touches: dict[tuple[str, str], set[str]] = defaultdict(set)

    processed = 0
    for commit_hash, file_entries in iter_rs_diffs(git_bin, args.ref):
        processed += 1
        cmeta = commits.get(commit_hash)
        if cmeta is None:
            continue
        cmeta["rs_files_changed"] = len(file_entries)

        for path, status, hunks in file_entries:
            old_lines = files.get(path, [])
            old_spans = spans_by_file.get(path, [])
            ins = sum(len(adds) for _, _, _, _, adds in hunks)
            dels = sum(oc for _, oc, _, _, _ in hunks)
            cmeta["rs_insertions"] += ins
            cmeta["rs_deletions"] += dels

            if status == "D":
                new_lines: list[str] = []
                files.pop(path, None)
                spans_by_file.pop(path, None)
                new_spans: list[FnSpan] = []
            else:
                new_lines = apply_hunks(old_lines, hunks)
                files[path] = new_lines
                new_spans = parse_rust_functions(new_lines)
                spans_by_file[path] = new_spans

            old_by_key = {sp.key: sp for sp in old_spans}
            new_by_key = {sp.key: sp for sp in new_spans}

            per_fn_stat: dict[tuple[str, str, str], list[int]] = defaultdict(lambda: [0, 0])
            per_fn_kind: dict[tuple[str, str, str], str] = {}

            check_dispatch = is_dispatch_file(path)

            for o_s, o_c, n_s, n_c, adds in hunks:
                if check_dispatch:
                    for sym_low in extract_quoted_symbols(old_lines, o_s, o_c):
                        dispatch_touches[(path, sym_low)].add(commit_hash)
                    for sym_low in extract_quoted_symbols(new_lines, n_s, n_c):
                        dispatch_touches[(path, sym_low)].add(commit_hash)

                hit_old = overlapping_spans(old_spans, o_s, o_c)
                hit_new = overlapping_spans(new_spans, n_s, n_c)

                for sp in hit_old:
                    del_lines = (
                        max(0, min(o_s + o_c - 1, sp.end_line) - max(o_s, sp.start_line) + 1)
                        if o_c > 0
                        else 0
                    )
                    per_fn_stat[sp.key][1] += del_lines
                    if sp.key not in new_by_key:
                        per_fn_kind[sp.key] = "deleted"
                    else:
                        per_fn_kind.setdefault(sp.key, "modified")

                for sp in hit_new:
                    add_lines = (
                        max(
                            0,
                            min(n_s + len(adds) - 1, sp.end_line) - max(n_s, sp.start_line) + 1,
                        )
                        if adds
                        else 0
                    )
                    per_fn_stat[sp.key][0] += add_lines
                    if sp.key not in old_by_key:
                        per_fn_kind[sp.key] = "added"
                    else:
                        per_fn_kind.setdefault(sp.key, "modified")

            # Also mark functions whose body vanished completely or appeared fresh (e.g. file add/del)
            for key, sp in new_by_key.items():
                if key not in old_by_key and key not in per_fn_kind:
                    per_fn_kind[key] = "added"
                    per_fn_stat[key][0] += sp.end_line - sp.start_line + 1
            for key, sp in old_by_key.items():
                if key not in new_by_key and key not in per_fn_kind:
                    per_fn_kind[key] = "deleted"
                    per_fn_stat[key][1] += sp.end_line - sp.start_line + 1

            for key, kind in per_fn_kind.items():
                sp = new_by_key.get(key) or old_by_key[key]
                fkey = (path, sp.mod_path, sp.owner, sp.name)
                la, ld = per_fn_stat[key]
                prev = fn_touches[fkey].get(commit_hash)
                if prev is None:
                    fn_touches[fkey][commit_hash] = (kind, la, ld)
                else:
                    pk, pla, pld = prev
                    # Prefer added/deleted over modified if both seen in same commit
                    nk = kind if pk == "modified" else pk
                    fn_touches[fkey][commit_hash] = (nk, pla + la, pld + ld)

                meta = fn_meta.get(fkey)
                if meta is None:
                    fn_meta[fkey] = {
                        "file_path": path,
                        "crate_name": crate_of(path),
                        "mod_path": sp.mod_path,
                        "owner": sp.owner,
                        "name": sp.name,
                        "qualified_name": sp.qualified,
                        "visibility": sp.visibility,
                        "is_async": int(sp.is_async),
                        "is_unsafe": int(sp.is_unsafe),
                        "is_test": int(sp.is_test or is_test_path(path)),
                        "signature": sp.signature,
                    }
                else:
                    if sp.key in new_by_key:
                        meta["visibility"] = sp.visibility
                        meta["is_async"] = int(sp.is_async)
                        meta["is_unsafe"] = int(sp.is_unsafe)
                        meta["is_test"] = int(sp.is_test or is_test_path(path))
                        meta["signature"] = sp.signature

        if processed % 200 == 0:
            print(f"  replayed {processed} first-parent commits touching *.rs...")

    print(f"Finished replay: {processed} first-parent *.rs commits, {len(fn_meta)} (file, fn) records.")

    matched, total_rs, mismatches = verify_reconstructed_tree(git_bin, args.ref, files)
    print(f"Tree verification against {args.ref}: {matched}/{total_rs} exact .rs file matches.")
    if mismatches:
        print("MISMATCH SAMPLE:", mismatches[:10], file=sys.stderr)
        return 2

    # Compute live status and cross-file move aggregates
    live_map: dict[tuple[str, str, str, str], FnSpan] = {}
    for path, spans in spans_by_file.items():
        for sp in spans:
            live_map[(path, sp.mod_path, sp.owner, sp.name)] = sp

    # Group distinct commit hashes across file splits without merging sibling modules or tests.
    move_commits: dict[tuple, set[str]] = defaultdict(set)
    move_files: dict[tuple, set[str]] = defaultdict(set)
    for fkey, touches in fn_touches.items():
        path, mp, owner, name = fkey
        is_t = bool(fn_meta[fkey]["is_test"])
        mkey = move_group_key(path, mp, owner, name, is_t)
        move_commits[mkey].update(touches.keys())
        move_files[mkey].add(path)

    # Resolve AHK symbols from audit/*.tsv
    print("Resolving AHK symbols from audit/*.tsv...")
    ahk_rows = resolve_ahk_symbols(spans_by_file, files)
    print(f"  resolved {len(ahk_rows)} AHK dialect symbol rows.")

    # Write SQLite DB atomically
    args.out.parent.mkdir(parents=True, exist_ok=True)
    tmp_db = args.out.with_suffix(args.out.suffix + ".tmp")
    if tmp_db.exists():
        tmp_db.unlink()

    conn = sqlite3.connect(str(tmp_db))
    try:
        create_schema(conn)
        cur = conn.cursor()

        # Metadata
        meta_items = [
            ("source_ref", args.ref),
            ("head_commit", head_hash),
            ("head_date", commits[head_hash]["date_iso"] if head_hash in commits else ""),
            ("oldest_date", min((c["date_iso"] for c in commits.values()), default="")),
            ("total_commits", str(len(commits))),
            ("first_parent_rs_commits", str(processed)),
            ("rs_files_verified", f"{matched}/{total_rs}"),
            ("rust_function_records", str(len(fn_meta))),
            ("rust_functions_alive", str(len(live_map))),
            ("ahk_symbol_rows", str(len(ahk_rows))),
            ("generated_at_utc", datetime.now(timezone.utc).isoformat()),
        ]
        cur.executemany("INSERT INTO metadata(key, value) VALUES (?, ?)", meta_items)

        # Commits
        cur.executemany(
            """
            INSERT INTO commits(
                hash, short_hash, seq, date_iso, author, subject,
                is_merge, on_first_parent, rs_files_changed, rs_insertions, rs_deletions
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """,
            [
                (
                    c["hash"],
                    c["short_hash"],
                    c["seq"],
                    c["date_iso"],
                    c["author"],
                    c["subject"],
                    c["is_merge"],
                    c["on_first_parent"],
                    c["rs_files_changed"],
                    c["rs_insertions"],
                    c["rs_deletions"],
                )
                for c in commits.values()
            ],
        )

        # Rust functions + touches
        fkey_to_id: dict[tuple[str, str, str, str], int] = {}
        touch_batch: list[tuple[int, str, str, int, int]] = []
        for fkey, meta in sorted(fn_meta.items()):
            touches = fn_touches[fkey]
            ordered = sorted(touches.keys(), key=lambda h: commits[h]["seq"])
            add_c = sum(1 for k, _, _ in touches.values() if k == "added")
            mod_c = sum(1 for k, _, _ in touches.values() if k == "modified")
            del_c = sum(1 for k, _, _ in touches.values() if k == "deleted")
            la_sum = sum(la for _, la, _ in touches.values())
            ld_sum = sum(ld for _, _, ld in touches.values())
            authors = {commits[h]["author"] for h in ordered}
            first_h = ordered[0] if ordered else None
            last_h = ordered[-1] if ordered else None
            live = live_map.get(fkey)
            mkey = move_group_key(
                meta["file_path"],
                meta["mod_path"],
                meta["owner"],
                meta["name"],
                bool(meta["is_test"]),
            )

            cur.execute(
                """
                INSERT INTO rust_functions(
                    file_path, crate_name, mod_path, owner, name, qualified_name,
                    visibility, is_async, is_unsafe, is_test, is_alive,
                    start_line, end_line, body_lines, signature,
                    touch_count, add_count, modify_count, delete_count,
                    total_touches_across_moves, distinct_files_across_moves,
                    lines_added, lines_deleted, distinct_authors,
                    first_commit, first_date, last_commit, last_date
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    meta["file_path"],
                    meta["crate_name"],
                    meta["mod_path"],
                    meta["owner"],
                    meta["name"],
                    meta["qualified_name"],
                    meta["visibility"],
                    meta["is_async"],
                    meta["is_unsafe"],
                    meta["is_test"],
                    1 if live is not None else 0,
                    live.start_line if live else None,
                    live.end_line if live else None,
                    (live.end_line - live.start_line + 1) if live else None,
                    meta["signature"],
                    len(touches),
                    add_c,
                    mod_c,
                    del_c,
                    len(move_commits[mkey]),
                    len(move_files[mkey]),
                    la_sum,
                    ld_sum,
                    len(authors),
                    first_h,
                    commits[first_h]["date_iso"] if first_h else None,
                    last_h,
                    commits[last_h]["date_iso"] if last_h else None,
                ),
            )
            fid = int(cur.lastrowid)
            fkey_to_id[fkey] = fid
            for ch, (ckind, la, ld) in touches.items():
                touch_batch.append((fid, ch, ckind, la, ld))

        cur.executemany(
            """
            INSERT INTO function_touches(function_id, commit_hash, change_kind, lines_added, lines_deleted)
            VALUES (?, ?, ?, ?, ?)
            """,
            touch_batch,
        )

        # Index live rust_functions by (file_path, name) for fast AHK linking
        rf_commits_by_file_name: dict[tuple[str, str], set[str]] = defaultdict(set)
        rf_move_commits_by_file_name: dict[tuple[str, str], set[str]] = defaultdict(set)
        for fkey, touches in fn_touches.items():
            path, mp, owner, name = fkey
            is_t = bool(fn_meta[fkey]["is_test"])
            rf_commits_by_file_name[(path, name)].update(touches.keys())
            rf_move_commits_by_file_name[(path, name)].update(
                move_commits[move_group_key(path, mp, owner, name, is_t)]
            )

        ahk_touch_batch: list[tuple[int, str, str]] = []
        for row in ahk_rows:
            hf = row["handler_file"]
            hfn = row["handler_fn"]
            df = row["dispatch_file"]
            lk = row["lookup_key"]

            direct = rf_commits_by_file_name.get((hf, hfn), set()) if hf and hfn else set()
            across = rf_move_commits_by_file_name.get((hf, hfn), set()) if hf and hfn else set()
            disp = set()
            if df:
                disp.update(dispatch_touches.get((df, lk), set()))
                if lk.startswith("a_"):
                    disp.update(dispatch_touches.get((df, lk[2:]), set()))

            combined = across | disp
            ordered = sorted(combined, key=lambda h: commits[h]["seq"])
            last_h = ordered[-1] if ordered else None

            cur.execute(
                """
                INSERT INTO ahk_symbols(
                    dialect, symbol, kind, class_name, family, status, oracle,
                    test_ref, handler_sha, handler_file, handler_fn, dispatch_file,
                    handler_direct_touches, handler_touches_across_moves,
                    dispatch_touches, total_distinct_commits, last_commit, last_date
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    row["dialect"],
                    row["symbol"],
                    row["kind"],
                    row["class_name"],
                    row["family"],
                    row["status"],
                    row["oracle"],
                    row["test_ref"],
                    row["handler_sha"],
                    hf,
                    hfn,
                    df,
                    len(direct),
                    len(across),
                    len(disp),
                    len(combined),
                    last_h,
                    commits[last_h]["date_iso"] if last_h else None,
                ),
            )
            sid = int(cur.lastrowid)
            for ch in direct:
                ahk_touch_batch.append((sid, ch, "handler"))
            for ch in across - direct:
                ahk_touch_batch.append((sid, ch, "handler_moved"))
            for ch in disp:
                ahk_touch_batch.append((sid, ch, "dispatch"))

        cur.executemany(
            """
            INSERT INTO ahk_symbol_touches(symbol_id, commit_hash, source)
            VALUES (?, ?, ?)
            """,
            ahk_touch_batch,
        )

        conn.commit()
    finally:
        conn.close()

    os.replace(tmp_db, args.out)
    elapsed = time.monotonic() - t0
    size_mb = args.out.stat().st_size / (1024 * 1024)
    print(f"Wrote {args.out} ({size_mb:.2f} MB) in {elapsed:.1f}s.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
