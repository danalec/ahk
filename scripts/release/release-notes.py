#!/usr/bin/env python3
"""Render beginner-friendly GitHub Release notes for ahk.

    python3 scripts/release/release-notes.py --version 0.9.15 --out .dist-notes.md

Reads bullet highlights from `docs/changes/v<version>-changes.md` when present,
and emits a beginner-friendly Quick Install table with direct one-click download
links plus a collapsible block covering all standalone archives, distro packages,
legacy Windows XP builds, and crates.io.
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

    parts: list[str] = [
        "Cross-platform AutoHotkey interpreter in Rust supporting all 7 dialects (`v2`, `v1`, `v2.1`, `ks`, `ks20`, `h1`, `h2`), native desktop backends, and built-in MCP tooling.",
        "",
        "### Quick Install",
        "",
        "| Platform | Recommended (one-click download or command) | Notes |",
        "|---|---|---|",
        (
            f"| **Windows** | "
            f"**[Download Portable ZIP (64-bit)]({dl}/ahk-v{v}-x86_64-windows.zip)** · "
            f"[ARM64 ZIP]({dl}/ahk-v{v}-aarch64-windows.zip) · "
            f"[32-bit / XP]({dl}/ahk-v{v}-i686-windows-xp.zip) · "
            f"[XP x64]({dl}/ahk-v{v}-x86_64-windows-xp.zip)<br>"
            f"`winget install danalec.ahk` · "
            f"`scoop bucket add alts https://github.com/danalec/scoop-alts && scoop install alts/ahk` | "
            f"Static CRT — runs on clean Windows 10/11 without VC++ Redistributable; XP builds target SP3 / x64 SP2 |"
        ),
        (
            f"| **macOS** | "
            f"**[Download Universal (.tar.gz)]({dl}/ahk-v{v}-universal2-macos.tar.gz)** · "
            f"[Apple Silicon]({dl}/ahk-v{v}-aarch64-macos.tar.gz) · "
            f"[Intel]({dl}/ahk-v{v}-x86_64-macos.tar.gz)<br>"
            f"`brew install danalec/ahk/ahk` | "
            f"Universal2 runs natively on Apple Silicon & Intel (`xattr -dr com.apple.quarantine ahk` if downloaded manually) |"
        ),
        (
            f"| **Linux & FreeBSD** | "
            f"**[Download .deb (x64)]({dl}/ahk-v{v}-x86_64-linux-gnu.deb)** · "
            f"[.deb (ARM64)]({dl}/ahk-v{v}-aarch64-linux-gnu.deb) · "
            f"[.rpm (x64)]({dl}/ahk-v{v}-x86_64-linux-gnu.rpm) · "
            f"[.rpm (ARM64)]({dl}/ahk-v{v}-aarch64-linux-gnu.rpm) · "
            f"[Tarball (x64)]({dl}/ahk-v{v}-x86_64-linux-gnu.tar.gz)<br>"
            f"APT: [`danalec/apt`](https://github.com/danalec/apt) · AUR: `yay -S ahk` · Nix: `nix run github:danalec/ahk` · FreeBSD: `cargo install ahk-cli` | "
            f"Linux `glibc 2.31+` (`x86_64` & `aarch64`) with Wayland & X11 backends; FreeBSD builds natively from crates.io |"
        ),
        "",
        "<details>",
        "<summary>All standalone archives, distro packages (.deb, .rpm), legacy Windows XP builds, and crates.io</summary>",
        "",
        "#### Standalone archives & distro packages",
        f"- **Windows x64 (10 / 11):** [`ahk-v{v}-x86_64-windows.zip`]({dl}/ahk-v{v}-x86_64-windows.zip) ([`.sha256`]({dl}/ahk-v{v}-x86_64-windows.zip.sha256))",
        f"- **Windows ARM64 (11 on ARM):** [`ahk-v{v}-aarch64-windows.zip`]({dl}/ahk-v{v}-aarch64-windows.zip) ([`.sha256`]({dl}/ahk-v{v}-aarch64-windows.zip.sha256))",
        f"- **Windows 32-bit / XP SP3:** [`ahk-v{v}-i686-windows-xp.zip`]({dl}/ahk-v{v}-i686-windows-xp.zip) ([`.sha256`]({dl}/ahk-v{v}-i686-windows-xp.zip.sha256))",
        f"- **Windows XP x64 SP2:** [`ahk-v{v}-x86_64-windows-xp.zip`]({dl}/ahk-v{v}-x86_64-windows-xp.zip) ([`.sha256`]({dl}/ahk-v{v}-x86_64-windows-xp.zip.sha256))",
        f"- **macOS Universal2:** [`ahk-v{v}-universal2-macos.tar.gz`]({dl}/ahk-v{v}-universal2-macos.tar.gz) · **ARM64:** [`ahk-v{v}-aarch64-macos.tar.gz`]({dl}/ahk-v{v}-aarch64-macos.tar.gz) · **Intel:** [`ahk-v{v}-x86_64-macos.tar.gz`]({dl}/ahk-v{v}-x86_64-macos.tar.gz)",
        f"- **Linux Debian/Ubuntu (`.deb`):** [`ahk-v{v}-x86_64-linux-gnu.deb`]({dl}/ahk-v{v}-x86_64-linux-gnu.deb) · [`ahk-v{v}-aarch64-linux-gnu.deb`]({dl}/ahk-v{v}-aarch64-linux-gnu.deb)",
        f"- **Linux Fedora/RHEL/openSUSE (`.rpm`):** [`ahk-v{v}-x86_64-linux-gnu.rpm`]({dl}/ahk-v{v}-x86_64-linux-gnu.rpm) · [`ahk-v{v}-aarch64-linux-gnu.rpm`]({dl}/ahk-v{v}-aarch64-linux-gnu.rpm)",
        f"- **Linux Portable (`.tar.gz`):** [`ahk-v{v}-x86_64-linux-gnu.tar.gz`]({dl}/ahk-v{v}-x86_64-linux-gnu.tar.gz) · [`ahk-v{v}-aarch64-linux-gnu.tar.gz`]({dl}/ahk-v{v}-aarch64-linux-gnu.tar.gz)",
        f"- **All SHA-256 digests:** [`SHA256SUMS`]({dl}/SHA256SUMS) (`sha256sum --ignore-missing -c SHA256SUMS`)",
        "",
        "#### Rust crates (`crates.io`)",
        "- [`ahk-cli`](https://crates.io/crates/ahk-cli) (`cargo install ahk-cli`) · [`ahk`](https://crates.io/crates/ahk) (`#![no_std]` core) · [`ahk-box`](https://crates.io/crates/ahk-box) (native desktop backends)",
        "",
        "</details>",
        "",
        f"### What's new in v{v}",
        "",
    ]
    if highlights:
        parts.extend(highlights)
    else:
        parts.append(f"- Release `v{v}` (see [commit log]({REPO_URL}/commits/v{v})).")
    parts.append("")
    if changes_path.is_file():
        parts.append(
            f"Full changelog (13 languages): "
            f"[docs/changes/v{v}-changes.md]({REPO_URL}/blob/master/docs/changes/v{v}-changes.md) · "
            f"Install guides: [docs/install.md]({REPO_URL}/blob/master/docs/install.md)"
        )
    else:
        parts.append(f"Full commit log: [{REPO_URL}/commits/v{v}]({REPO_URL}/commits/v{v})")
    parts.append("")
    return "\n".join(parts)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True, help="Release version or tag (e.g. 0.9.15 or v0.9.15)")
    parser.add_argument("--changes", help="Path to English v<version>-changes.md file")
    parser.add_argument("--out", help="Output Markdown path (defaults to stdout)")
    args = parser.parse_args()

    v = args.version.lstrip("v")
    changes_path = pathlib.Path(args.changes) if args.changes else ROOT / "docs" / "changes" / f"v{v}-changes.md"
    markdown = render(v, changes_path)
    if args.out:
        pathlib.Path(args.out).write_text(markdown, encoding="utf-8")
    else:
        sys.stdout.write(markdown)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
