#!/usr/bin/env python3
"""Record and verify multi-dialect golden corpus snapshots against official AHK binaries.

Each `.case` file under `crates/ahk/tests/oracle_corpus/cases/` stores:
  === META ===
  id: <case_id>
  category: <category>
  dialects: v1,v2,v2.1

  === SOURCE ===  (or `=== SOURCE v1 ===`, `=== SOURCE v2 ===`, `=== SOURCE v2.1 ===`)
  <source code>

  === ORACLE v1 (1.1.37.02) ===
  status: OK | RUNTIME_ERR | LOAD_ERR
  stdout:
  <recorded stdout>
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
CASES_DIR = REPO_ROOT / "crates" / "ahk" / "tests" / "oracle_corpus" / "cases"

ORACLE_CANDIDATES: dict[str, list[Path]] = {
    "v1": [REPO_ROOT.parent / "ahk-mcp" / "oracles" / "v1" / "AutoHotkeyU64.exe"],
    "v2": [REPO_ROOT.parent / "ahk-mcp" / "oracles" / "v2" / "AutoHotkey64.exe"],
    "v2.1": [REPO_ROOT.parent / "ahk-mcp" / "oracles" / "v2.1" / "AutoHotkey64.exe"],
}

LOAD_ERR_MARKERS = (
    "Line Text:",
    "This line does not contain a recognized action",
    "Unexpected",
    "Missing",
    "Invalid",
    "Parameter #",
    "Too few parameters",
    "Too many parameters",
    "Duplicate declaration",
    "Syntax error",
)


def is_wsl_win_exe(exe: Path) -> bool:
    return os.name != "nt" and exe.suffix.lower() == ".exe"


def to_win_path(p: Path) -> str:
    if os.name == "nt":
        return str(p)
    res = subprocess.run(
        ["wslpath", "-w", str(p)],
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        check=True,
    )
    return res.stdout.strip()


def win_temp_dir() -> Path:
    if os.name == "nt":
        return Path(tempfile.gettempdir())
    for candidate in [
        Path("/mnt/c/Users") / os.environ.get("USER", "danalec") / "AppData" / "Local" / "Temp",
        Path("/mnt/c/Users/danalec/AppData/Local/Temp"),
    ]:
        if candidate.is_dir():
            return candidate
    return Path(tempfile.gettempdir())


def find_oracle(dialect: str) -> Path | None:
    env_key = f"AHK_{dialect.upper().replace('.', '_')}_ORACLE"
    if os.environ.get(env_key):
        p = Path(os.environ[env_key]).resolve()
        return p if p.is_file() else None
    for cand in ORACLE_CANDIDATES.get(dialect, []):
        if cand.is_file():
            return cand.resolve()
    return None


def _run_proc(argv: list[str], cwd: Path, timeout: int = 8) -> tuple[bool, int | None, str, str]:
    proc = subprocess.Popen(
        argv,
        cwd=str(cwd),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        start_new_session=os.name != "nt",
    )
    try:
        out_b, err_b = proc.communicate(timeout=timeout)
        return (
            False,
            proc.returncode,
            out_b.decode("utf-8", "replace"),
            err_b.decode("utf-8", "replace"),
        )
    except subprocess.TimeoutExpired:
        if os.name == "nt":
            try:
                subprocess.run(
                    ["taskkill", "/F", "/T", "/PID", str(proc.pid)],
                    stdin=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    check=False,
                )
            except OSError:
                pass
        else:
            try:
                os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
            except OSError:
                pass
        proc.kill()
        try:
            proc.communicate(timeout=2)
        except subprocess.TimeoutExpired:
            pass
        return True, None, "", "TIMEOUT"


def probe_version(exe: Path, dialect: str, tmp_root: Path) -> str:
    sp = tmp_root / f"ver_{dialect}.ahk"
    if dialect == "v1":
        sp.write_text("FileAppend, % A_AhkVersion, *\nExitApp\n", encoding="utf-8-sig")
    else:
        sp.write_text('FileAppend A_AhkVersion, "*"\nExitApp\n', encoding="utf-8-sig")
    arg = to_win_path(sp) if is_wsl_win_exe(exe) else str(sp)
    flag = "/ErrorStdOut" if dialect == "v1" else "/ErrorStdOut=UTF-8"
    _, _, out, _ = _run_proc([str(exe), flag, arg], tmp_root, timeout=6)
    v = out.strip()
    return v if v else dialect


def parse_case_file(path: Path) -> dict[str, object]:
    text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
    sections: dict[str, str] = {}
    section_order: list[str] = []
    cur_name: str | None = None
    cur_lines: list[str] = []
    for line in text.split("\n"):
        m = re.match(r"^===\s*(.+?)\s*===$", line)
        if m:
            if cur_name is not None:
                sections[cur_name] = "\n".join(cur_lines).strip("\n")
            cur_name = m.group(1)
            section_order.append(cur_name)
            cur_lines = []
        else:
            cur_lines.append(line)
    if cur_name is not None:
        sections[cur_name] = "\n".join(cur_lines).strip("\n")

    meta: dict[str, str] = {}
    for line in sections.get("META", "").splitlines():
        if ":" in line:
            k, v = line.split(":", 1)
            meta[k.strip()] = v.strip()

    sources: dict[str, str] = {}
    common_src = sections.get("SOURCE", "")
    for d in ("v1", "v2", "v2.1"):
        specific = sections.get(f"SOURCE {d}")
        if specific is not None:
            sources[d] = specific
        elif common_src:
            sources[d] = common_src

    oracles: dict[str, tuple[str, dict[str, str], str]] = {}
    for name in section_order:
        om = re.match(r"^ORACLE\s+(\S+)(?:\s+\(([^)]+)\))?$", name)
        if om:
            d = om.group(1)
            ver = om.group(2) or ""
            body = sections[name]
            fields: dict[str, str] = {}
            stdout_lines: list[str] = []
            in_stdout = False
            for ln in body.splitlines():
                if in_stdout:
                    stdout_lines.append(ln)
                elif ln == "stdout:":
                    in_stdout = True
                elif ":" in ln:
                    k, v = ln.split(":", 1)
                    fields[k.strip()] = v.strip()
            oracles[d] = (ver, fields, "\n".join(stdout_lines))

    return {
        "meta": meta,
        "sources": sources,
        "sections": sections,
        "oracles": oracles,
    }


def run_oracle_case(exe: Path, dialect: str, src: str, tmp_root: Path, case_id: str) -> tuple[str, str]:
    d = tmp_root / f"{case_id}_{dialect}"
    d.mkdir(parents=True, exist_ok=True)
    sp = d / "case.ahk"
    enc = "utf-8-sig" if dialect == "v1" else "utf-8"
    body = src if src.endswith("\n") else src + "\n"
    if "ExitApp" not in body:
        body += "ExitApp\n"
    sp.write_text(body, encoding=enc)
    arg = to_win_path(sp) if is_wsl_win_exe(exe) else str(sp)
    flag = "/ErrorStdOut" if dialect == "v1" else "/ErrorStdOut=UTF-8"
    timed_out, rc, out, err = _run_proc([str(exe), flag, arg], d, timeout=8)
    if timed_out:
        return "TIMEOUT", ""
    combined_err = (err or "").replace("\r\n", "\n").strip()
    out_norm = out.replace("\r\n", "\n")
    # Note: AutoHotkey v2 writes uncaught errors to stdout with ExitCode 2 if ErrorStdOut is used!
    if rc == 0:
        return "OK", out_norm.rstrip("\n")
    text_err = combined_err or out_norm
    if rc == 2 or any(tok in text_err for tok in ("Line Text:", "Unexpected", "Syntax", "Call to nonexistent", "Invalid", "Duplicate")):
        if "Error:" in text_err and "Line Text:" not in text_err:
            return "RUNTIME_ERR", out_norm.rstrip("\n")
        return "LOAD_ERR", ""
    return "RUNTIME_ERR", out_norm.rstrip("\n")


def format_case_file(parsed: dict[str, object], recorded_oracles: list[tuple[str, str, str, str]]) -> str:
    meta: dict[str, str] = parsed["meta"]  # type: ignore[assignment]
    sections: dict[str, str] = parsed["sections"]  # type: ignore[assignment]
    lines: list[str] = ["=== META ==="]
    for k in ("id", "category", "dialects"):
        if k in meta:
            lines.append(f"{k}: {meta[k]}")
    lines.append("")
    if "SOURCE" in sections:
        lines.append("=== SOURCE ===")
        lines.append(sections["SOURCE"])
        lines.append("")
    for d in ("v1", "v2", "v2.1"):
        key = f"SOURCE {d}"
        if key in sections:
            lines.append(f"=== {key} ===")
            lines.append(sections[key])
            lines.append("")
    for d, ver, status, stdout_txt in recorded_oracles:
        hdr = f"=== ORACLE {d} ({ver}) ===" if ver else f"=== ORACLE {d} ==="
        lines.append(hdr)
        lines.append(f"status: {status}")
        lines.append("stdout:")
        if stdout_txt:
            lines.append(stdout_txt)
        lines.append("")
    return "\n".join(lines).rstrip("\n") + "\n"


def main() -> int:
    ap = argparse.ArgumentParser(description="Record or verify oracle_corpus .case snapshots.")
    ap.add_argument("--verify", action="store_true", help="Verify recorded snapshots match live oracles.")
    ap.add_argument("--case", default="", help="Only process a specific case id.")
    args = ap.parse_args()

    oracles_exe: dict[str, Path] = {}
    for d in ("v1", "v2", "v2.1"):
        p = find_oracle(d)
        if not p:
            print(f"ERROR: official oracle for {d} not found.", file=sys.stderr)
            return 2
        oracles_exe[d] = p

    case_files = sorted(CASES_DIR.glob("*.case"))
    if not case_files:
        print(f"ERROR: no .case files in {CASES_DIR}", file=sys.stderr)
        return 2

    mismatches = 0
    processed = 0
    tmp_root = Path(tempfile.mkdtemp(dir=win_temp_dir(), prefix="ahk_rec_"))
    try:
        versions = {d: probe_version(exe, d, tmp_root) for d, exe in oracles_exe.items()}
        for cf in case_files:
            parsed = parse_case_file(cf)
            meta: dict[str, str] = parsed["meta"]  # type: ignore[assignment]
            cid = meta.get("id", cf.stem)
            if args.case and cid != args.case:
                continue
            dialects = [d.strip() for d in meta.get("dialects", "v1,v2").split(",") if d.strip()]
            sources: dict[str, str] = parsed["sources"]  # type: ignore[assignment]
            existing_oracles: dict[str, tuple[str, dict[str, str], str]] = parsed["oracles"]  # type: ignore[assignment]
            recorded: list[tuple[str, str, str, str]] = []
            for d in dialects:
                if d not in sources:
                    print(f"ERROR: {cf.name} lists dialect {d} without source.", file=sys.stderr)
                    return 2
                status, stdout_txt = run_oracle_case(oracles_exe[d], d, sources[d], tmp_root, cid)
                ver = versions[d]
                if args.verify:
                    prev = existing_oracles.get(d)
                    if not prev:
                        print(f"MISMATCH {cid} [{d}]: missing recorded oracle snapshot", file=sys.stderr)
                        mismatches += 1
                    else:
                        _, prev_fields, prev_out = prev
                        prev_status = prev_fields.get("status", "")
                        if prev_status != status or (status == "OK" and prev_out != stdout_txt):
                            print(
                                f"MISMATCH {cid} [{d}]: recorded=({prev_status}, {prev_out!r}) vs live=({status}, {stdout_txt!r})",
                                file=sys.stderr,
                            )
                            mismatches += 1
                recorded.append((d, ver, status, stdout_txt))
            if not args.verify:
                cf.write_text(format_case_file(parsed, recorded), encoding="utf-8")
            processed += 1
    finally:
        shutil.rmtree(tmp_root, ignore_errors=True)

    if args.verify:
        if mismatches:
            print(f"record-oracle --verify FAILED: {mismatches} mismatch(es) across {processed} cases", file=sys.stderr)
            return 1
        print(f"record-oracle --verify PASSED: {processed} cases matched live oracles ({versions})")
        return 0

    print(f"Recorded {processed} oracle corpus cases ({versions})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
