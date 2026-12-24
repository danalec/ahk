<p align="center">
  <img src="resources/logo.png" width="128" height="128" alt="ahk" />
</p>

# ahk

**An AutoHotkey interpreter in Rust — every dialect, cross-platform native backends, and AI-agent ready out of the box.**

Write, check, debug, compile, and automate AutoHotkey scripts across **Windows**, **Linux**, **macOS**, and **FreeBSD** from a single binary, backed by a `#![no_std]` core crate (`crates/ahk`).

- **Documentation:** [`docs/README.md`](docs/README.md) · **Install:** [`docs/install.md`](docs/install.md)
- **Built-in surface (13 languages):** [`docs/surface/README.md`](docs/surface/README.md) · **Reference:** [`docs/reference/index.md`](docs/reference/index.md)
- **Companion upstream MCP debugger:** [`danalec/ahk-mcp`](https://github.com/danalec/ahk-mcp) · **Downloads:** [GitHub Releases](https://github.com/danalec/ahk/releases/latest)

---

## Install

Prebuilt binaries, native packages, checksums (`SHA256SUMS`), and source-build instructions live in **[`docs/install.md`](docs/install.md)** and [GitHub Releases](https://github.com/danalec/ahk/releases/latest):

| OS | Quickest install | Full guide |
|---|---|---|
| **Windows** (x64, ARM64, 32-bit / XP) | `winget install danalec.ahk` or `scoop bucket add alts https://github.com/danalec/scoop-alts && scoop install alts/ahk` | [Windows guide](docs/installs/windows-install.md) |
| **macOS** (Apple Silicon, Intel, Universal2) | `brew install danalec/ahk/ahk` | [macOS guide](docs/installs/macos-install.md) |
| **Linux** (APT repo, `.deb`, `.rpm`, AUR, Nix) | Signed APT repo ([`danalec/apt`](https://github.com/danalec/apt)), `.deb`/`.rpm`, `yay -S ahk`, or `nix run github:danalec/ahk` | [Linux guide](docs/installs/linux-install.md) |
| **FreeBSD** / **Any OS (Cargo)** | `cargo install ahk-cli` (Rust `1.100+`, Rust 2024 edition) | [FreeBSD guide](docs/installs/freebsd-install.md) · [All options](docs/install.md) |

---

## Quick start

```sh
echo 'MsgBox "hello"' | ahk --auto-ok   # run inline v2 from stdin (`--auto-ok` answers dialogs)
ahk script.ahk arg1 arg2                # run a file (`A_Args` receives script args)
ahk --check script.ahk                  # syntax & #Requires check without executing
ahk --compile script.ahk                # build a standalone executable
ahk --trace script.ahk                  # capture head+tail execution trace and diagnostics
ahk --spy                               # launch built-in Window Spy (Windows UIA / Linux X11, Wayland & AT-SPI2 / --text)
```

Every run writes a structured JSON report to **stdout** (`ok`, `steps`, `output`, `warnings`, `error`, `error_line`, `dialogs`, `variables`). See [`docs/runner-and-report.md`](docs/runner-and-report.md) for CLI flags and the full JSON schema.

---

## AI agents & `ahk-mcp`

```sh
ahk --mcp-config claude   # also: cursor, antigravity, vscode, codex, json, toml, all (--json)
ahk --mcp                 # stdio JSON-RPC 2.0 server (or tokenized TCP: ahk --serve=7739)
```

- **Built-in MCP server (`ahk --mcp`)** — exposes `check`, `run` (with optional `trace: true` profiling and `--headless-gui`), `surface`, `v1`, `diff`, `artifact_query` (automatic 16 KiB `ArtifactStore` spilling), `prompts`, and `resources`, hardened by **Security 3-Lite**. See [`docs/mcp.md`](docs/mcp.md) and [`skills/ahk/SKILL.md`](skills/ahk/SKILL.md).
- **Companion project: [`danalec/ahk-mcp`](https://github.com/danalec/ahk-mcp)** — an Apache-2.0 in-memory MCP debugger, flight recorder, QPC profiler, hardware watchpoint & hook/key-history inspector, VST-Patchbay monitor, and upstream MCP aggregator for **unmodified upstream AutoHotkey** (`v1.1`, `v2.0`, `v2.1-alpha`, `AutoHotkey_H v1/v2`). Pair it with `ahk --mcp` via `AHK_REFERENCE_MCP` for side-by-side `diff` parity testing.

---

## Dialects & platforms

- **Dialects (`--dialect=<name>` or `#Requires`)** — **v2** (`v2.0.34`, default), **v1** (`v1.1.37.02`), **v2.1** (`v2.1-alpha.40`), **KeySharp** (`ks`/`ks20`), and **AutoHotkey_H** (`h1`/`h2`). See [`docs/dialects/dialects.md`](docs/dialects/dialects.md) and [`docs/dialects/ahk-h-dialect.md`](docs/dialects/ahk-h-dialect.md).
- **Platforms** — native backends for **Windows** (10/11 x64, ARM64, XP SP3 / x64 SP2), **Linux** (Wayland & X11), **macOS** (CoreGraphics / Accessibility / PyObjC), **FreeBSD** (X11), and bare-metal **`no_std`**. See [`docs/platforms.md`](docs/platforms.md) and capability grids for [v2](docs/capabilities.md), [v2.1](docs/capabilities-v2.1.md), and [v1](docs/capabilities-v1.md).

---

## Workspace & development

- [`ahk`](https://crates.io/crates/ahk) (`crates/ahk`) — `#![no_std]`-compatible language core and 17 modular `Desktop` capability traits.
- [`ahk-box`](https://crates.io/crates/ahk-box) (`crates/ahk-box`) — cross-platform native desktop backends.
- [`ahk-cli`](https://crates.io/crates/ahk-cli) (`crates/ahk-cli`) — `ahk` runner, `--compile`, DBGp `--debug`, `--spy`, and `--mcp` (powered by `tanukijson`).
- `ahk-dll` (`crates/ahk-dll`) — AutoHotkey_H embeddable `cdylib`, in-process COM server, and `mini`/`v2-shape` profiles.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf
```

---

## Star history

<a href="https://star-history.com/#danalec/ahk&Date">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=danalec/ahk&type=Date&theme=dark">
<source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=danalec/ahk&type=Date">
<img alt="Star History Chart" src="https://api.star-history.com/svg?repos=danalec/ahk&type=Date">
</picture>
</a>

## License

Dual-licensed under **AGPL-3.0-only** and a **Commercial License** — see [LICENSE](LICENSE) and [LICENSE-COMMERCIAL](LICENSE-COMMERCIAL). For commercial licensing inquiries, contact Dan Alec (`danalec@gmail.com`).
