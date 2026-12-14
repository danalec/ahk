#!/usr/bin/env python3
"""Render beginner-friendly GitHub Release notes for ahk.

    python3 scripts/release/release-notes.py --version 0.9.2 --out .dist-notes.md

Reads bullet highlights from `docs/changes/v<version>-changes.md` when present,
and emits a consistent download guide table matching the published release assets.
"""

from __future__ import annotations

import argparse
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
REPO_URL = "https://github.com/danalec/ahk"


def extract_highlights(changes_path: pathlib.Path) -> list[str]:
    """Return top-level bullet lines from the English changelog if available."""
    if not changes_path.is_file():
        return []
    lines = changes_path.read_text(encoding="utf-8").splitlines()
    bullets: list[str] = []
    in_body = False
    for raw in lines:
        stripped = raw.strip()
        if stripped.startswith("## What "):
            in_body = True
            continue
        if in_body and stripped.startswith("## "):
            break
        if in_body and stripped.startswith("- "):
            bullets.append(stripped)
    if bullets:
        return bullets
    # Fallback: collect bullets after the `Language:` header line.
    seen_lang = False
    for raw in lines:
        stripped = raw.strip()
        if stripped.startswith("Language:"):
            seen_lang = True
            continue
        if seen_lang and stripped.startswith("- "):
            bullets.append(stripped)
    return bullets


def render(version: str, changes_path: pathlib.Path) -> str:
    """Render Markdown release notes for `<version>`."""
    v = version.lstrip("v")
    dl = f"{REPO_URL}/releases/download/v{v}"
    highlights = extract_highlights(changes_path)

    parts: list[str] = [f"## What's new in v{v}", ""]
    if highlights:
        parts.extend(highlights)
    else:
        parts.append(f"- Release `v{v}` (see [commit log]({REPO_URL}/commits/v{v})).")
    parts.append("")
    if changes_path.is_file():
        parts.append(
            f"Full changelog (13 languages): "
            f"[docs/changes/v{v}-changes.md]({REPO_URL}/blob/master/docs/changes/v{v}-changes.md)"
        )
    else:
        parts.append(f"Full commit log: [{REPO_URL}/commits/v{v}]({REPO_URL}/commits/v{v})")

    parts.extend(
        [
            "",
            "---",
            "",
            "## Which file should I download?",
            "",
            "| System / Distro | Recommended download (below) | Or install via package manager |",
            "|---|---|---|",
            (
                f"| **Windows 10 / 11 (64-bit — most PCs)** | "
                f"[`ahk-v{v}-x86_64-windows.zip`]({dl}/ahk-v{v}-x86_64-windows.zip) | "
                f"**Scoop:** `scoop bucket add alts https://github.com/danalec/scoop-alts && scoop install alts/ahk` · "
                f"**WinGet:** `winget install danalec.ahk` |"
            ),
            (
                f"| **Windows 11 on ARM (ARM64)** | "
                f"[`ahk-v{v}-aarch64-windows.zip`]({dl}/ahk-v{v}-aarch64-windows.zip) | "
                f"Portable ZIP (static CRT, no VC++ Redistributable needed) |"
            ),
            (
                f"| **Windows XP SP3 – Windows 10 (32-bit)** | "
                f"[`ahk-v{v}-i686-windows-xp.zip`]({dl}/ahk-v{v}-i686-windows-xp.zip) | "
                f"Legacy 32-bit portable ZIP |"
            ),
            (
                f"| **Windows XP x64 SP2 (64-bit legacy)** | "
                f"[`ahk-v{v}-x86_64-windows-xp.zip`]({dl}/ahk-v{v}-x86_64-windows-xp.zip) | "
                f"Legacy 64-bit portable ZIP |"
            ),
            (
                f"| **macOS (Apple Silicon & Intel — Universal)** | "
                f"[`ahk-v{v}-universal2-macos.tar.gz`]({dl}/ahk-v{v}-universal2-macos.tar.gz) "
                f"(or [`aarch64`]({dl}/ahk-v{v}-aarch64-macos.tar.gz) / "
                f"[`x86_64`]({dl}/ahk-v{v}-x86_64-macos.tar.gz)) | "
                f"**Homebrew:** `brew install danalec/ahk/ahk` *(if downloaded manually, run `xattr -dr com.apple.quarantine ahk`)* |"
            ),
            (
                f"| **Linux — Debian, Ubuntu, Linux Mint** | "
                f"[`ahk-v{v}-x86_64-linux-gnu.deb`]({dl}/ahk-v{v}-x86_64-linux-gnu.deb) "
                f"(ARM64: [`aarch64`]({dl}/ahk-v{v}-aarch64-linux-gnu.deb)) | "
                f"**APT repo:** [`danalec.github.io/apt`](https://github.com/danalec/apt) or `sudo apt install ./ahk-*.deb` |"
            ),
            (
                f"| **Linux — Fedora, RHEL, Rocky, Alma, openSUSE** | "
                f"[`ahk-v{v}-x86_64-linux-gnu.rpm`]({dl}/ahk-v{v}-x86_64-linux-gnu.rpm) "
                f"(ARM64: [`aarch64`]({dl}/ahk-v{v}-aarch64-linux-gnu.rpm)) | "
                f"`sudo dnf install ./ahk-*.rpm` or `sudo zypper install --allow-unsigned-rpm ./ahk-*.rpm` |"
            ),
            (
                "| **Linux — Arch, Manjaro, EndeavourOS** | "
                "Use AUR (includes `helper/` & desktop icons) | "
                "`yay -S ahk` (prebuilt) or `yay -S ahk-git` (source, native SIMD) |"
            ),
            (
                f"| **Linux — Other distros (portable) / Nix** | "
                f"[`ahk-v{v}-x86_64-linux-gnu.tar.gz`]({dl}/ahk-v{v}-x86_64-linux-gnu.tar.gz) "
                f"(ARM64: [`aarch64`]({dl}/ahk-v{v}-aarch64-linux-gnu.tar.gz)) | "
                f"Keep `helper/` next to `ahk` for GUI/tray; or `nix run github:danalec/ahk` |"
            ),
            (
                "| **FreeBSD / Build from source** | "
                "[crates.io (`ahk-cli`)](https://crates.io/crates/ahk-cli) | "
                "`cargo install ahk-cli` |"
            ),
            "",
            "### Verify checksums & get started",
            "",
            "```sh",
            f"curl -fsSLO {dl}/SHA256SUMS",
            "sha256sum --ignore-missing -c SHA256SUMS",
            "```",
            "",
            f"- **Install guides (13 languages):** [docs/install.md]({REPO_URL}/blob/master/docs/install.md)",
            "- **Quick CLI test:** `echo 'MsgBox \"hello\"' | ahk --auto-ok`",
            "- **Companion upstream MCP debugger:** [`danalec/ahk-mcp`](https://github.com/danalec/ahk-mcp)",
            "",
        ]
    )
    return "\n".join(parts)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True, help="Release version or tag (e.g. 0.9.2 or v0.9.2)")
    parser.add_argument("--changes", help="Path to English v<version>-changes.md file")
    parser.add_argument("--out", help="Output Markdown path (defaults to stdout)")
    args = parser.parse_args()

    v = args.version.lstrip("v")
    changes_path = pathlib.Path(args.changes) if args.changes else ROOT / "docs" / "changes" / f"v{v}-changes.md"
    notes = render(v, changes_path)

    if args.out:
        out_path = pathlib.Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        with out_path.open("w", encoding="utf-8", newline="\n") as handle:
            handle.write(notes)
    else:
        sys.stdout.write(notes)
    return 0


if __name__ == "__main__":
    sys.exit(main())
