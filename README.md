<p align="center">
  <img src="resources/logo.png" width="128" height="128" alt="ahk" />
</p>

# ahk

**An AutoHotkey interpreter in Rust — every dialect, cross-platform native backends, and AI-agent ready out of the box.**

Write, check, debug, compile, and automate AutoHotkey scripts across **Windows**, **Linux**, **macOS**, and **FreeBSD** from a single self-contained binary — with structured JSON reports, memory-only GUI mode, and an integrated MCP server.

- **Every AHK dialect in one binary** — supports **v2** (v2.0.33, default), **v1** (v1.1.37.02), **v2.1** (`v2.1-alpha.40`), **KeySharp** (`ks`/`ks20`), and **AutoHotkey_H** (`h1`/`h2`) with a full lexer, AST, parser, runtime, and built-in class library.
- **Cross-platform native backends + `no_std` core** — native keyboard, pointer, screen capture, windows, menus, GUI, hotkeys, hotstrings, `InputHook`, sound, clipboard, registry, and COM/D-Bus backends, backed by a `#![no_std]` core crate (`crates/ahk`) for embedded targets.
- **Built for AI agents & hardened by default** — connects straight to coding agents via `ahk --mcp` / `ahk --mcp-config`, with automatic 16 KiB `ArtifactStore` spilling (`artifact_query`), popup-free `--headless-gui`, and **Security 3-Lite** confinement.

- **Documentation index:** [`docs/README.md`](docs/README.md)
- **Built-in surface (13 languages):** [`docs/surface/README.md`](docs/surface/README.md)
- **Per-name reference (13 languages):** [`docs/reference/index.md`](docs/reference/index.md)
- **Latest release downloads:** [GitHub Releases](https://github.com/danalec/ahk/releases/latest)

---

## Quick start

Run an inline script on **stdin**, pass a `.ahk` file, check syntax without running, inspect live windows, or generate an MCP config — nothing to configure first:

```sh
# Run an inline v2 script from stdin (writes structured JSON report to stdout)
echo 'MsgBox "hello"' | ahk

# Run a script file directly (A_Args gets everything after the script path)
ahk script.ahk arg1 arg2

# Validate syntax and #Requires dialect without executing anything
ahk --check script.ahk

# Launch Apache-2.0 Window Spy (native UIA/GTK GUI, or --text / --once --json)
ahk --spy

# Print a ready-to-paste MCP server config for your AI coding tool
ahk --mcp-config claude
```

Every run writes a structured JSON report on **stdout**:

```json
{"ok":true,"steps":[{"line":1,"op":"MsgBox","detail":"hello","ok":true,"elapsed_ms":0}],"output":["hello"],"notes":[],"error":null,"error_line":null,"exit_code":null,"elapsed_ms":0,"variables":{},"warnings":[]}
```

Every completed statement produces a step; any failure stops execution and is reported in `error` and `error_line`. Operations a host cannot support fail honestly with a reason rather than silently returning `false`. See [`docs/runner-and-report.md`](docs/runner-and-report.md) for CLI flags, includes, timeouts, and the full JSON schema.

---

## Built for AI agents & LLMs

Coding agents (Claude Code, Cursor, Antigravity, VS Code, Codex) normally burn turns spawning shells or fighting modal `MsgBox` popups when iterating on AutoHotkey scripts. `ahk --mcp` exposes `ahk`'s parser, runtime, profiler, and dialect surface over JSON-RPC 2.0 stdio (or tokenized TCP `--serve`) with zero modal stalls:

```sh
ahk --mcp-config claude     # also: cursor, antigravity, vscode, codex, json, toml, all (--json)
ahk --mcp                   # stdio MCP server (or: AHK_MCP_TOKEN_FILE=... ahk --serve=7739)
```

| MCP surface | Purpose |
|---|---|
| `check` | Parse and resolve `#Requires` / `#Include` without executing (`ok`, `error`, `line`, `column`, `dialect`) |
| `run` | Run a script in memory with auto-answered dialogs, `--headless-gui`, and optional `trace: true` call/`DllCall` profiling |
| `surface` | Inspect dialect parity counts or query any built-in name/method (`Array.Push`) |
| `v1` & `diff` | Run against a host v1/reference runtime (`AHK_V1` / `AHK_REFERENCE_MCP`) and compare side-by-side |
| `artifact_query` | Browse, slice, and regex-search oversized outputs spilled to `art-XXXX` in the 32 MiB `ArtifactStore` |
| `prompts` & `resources` | `debug-script`, `check-parity`, `port-v1-to-v2` prompts; `ahk://guide/optimal-usage` and `ahk://security/policy` |

- **Context-window friendly by design** — tool payloads larger than 16 KiB automatically spill into queryable `art-XXXX` artifacts (`artifact_query` supports `list`, `stats`, `slice`, `search`), while `inline: true` opts into responses up to 256 KiB.
- **Security 3-Lite controls** — `#Include` directory confinement (`ConfineTo(cwd)` by default, `AHK_MCP_INCLUDE_ROOT`, or `AHK_MCP_NO_INCLUDE=1`), elastic RAM caps (`AHK_MCP_MEM_LIMIT`), optional isolated child runs (`AHK_MCP_ISOLATE=1` with stripped secrets and Win32 Job Object / isolated desktop), bounded JSON-RPC frames, and constant-time token auth on `--serve`.

See [`docs/mcp.md`](docs/mcp.md) and the ready-to-use Agent Skill playbook in [`skills/ahk/SKILL.md`](skills/ahk/SKILL.md).

---

## Common recipes

| What you want | Command |
|---|---|
| Validate syntax & `#Requires` without running | `ahk --check script.ahk` |
| Package a script into a standalone binary | `ahk --compile script.ahk` |
| Run GUI scripts in memory without flashing windows | `ahk --headless-gui script.ahk` |
| Generate MCP config for your editor or agent | `ahk --mcp-config claude` |
| Inspect live windows, controls, and UIA/AT-SPI2 | `ahk --spy` |
| Print built-in surface parity for a dialect | `ahk --surface --dialect=v2 --json` |
| Attach a DBGp debugger IDE or server | `ahk --debug=127.0.0.1:9000 script.ahk` |

---

## Install

Prebuilt binaries and native packages are published on the
[Releases page](https://github.com/danalec/ahk/releases/latest) with `.sha256`
checksums and `SHA256SUMS`. Step-by-step installation guides exist for every
supported OS:

| OS | Quickest install | Step-by-step guide |
|---|---|---|
| **Windows** (x64, ARM64, 32-bit / XP) | `winget install danalec.ahk` / `scoop install alts/ahk` | [docs/installs/windows-install.md](docs/installs/windows-install.md) |
| **macOS** (Apple Silicon, Intel, Universal2) | `brew install danalec/ahk/ahk` | [docs/installs/macos-install.md](docs/installs/macos-install.md) |
| **Linux** (`.deb`, `.rpm`, AUR, Homebrew, Nix) | `sudo apt install ./ahk-*.deb` / `sudo dnf install ./ahk-*.rpm` | [docs/installs/linux-install.md](docs/installs/linux-install.md) |
| **FreeBSD** (native X11) | `pkg install … && cargo install ahk-cli` | [docs/installs/freebsd-install.md](docs/installs/freebsd-install.md) |

### Windows

**Winget:**

```powershell
winget install danalec.ahk
```

**Scoop:**

```powershell
scoop bucket add alts https://github.com/danalec/scoop-alts
scoop install alts/ahk
```

**Portable ZIP archives** (from [Releases](https://github.com/danalec/ahk/releases/latest)):

- `ahk-v0.9.1-x86_64-windows.zip` — Windows 10 / 11 (64-bit, static CRT — no VC++ Redistributable required).
- `ahk-v0.9.1-aarch64-windows.zip` — Windows 11 on ARM (native ARM64, static CRT; `DllCall` currently refused until an ARM64 trampoline lands).
- `ahk-v0.9.1-i686-windows-xp.zip` — 32-bit Windows (XP SP3 through Windows 10 32-bit).
- `ahk-v0.9.1-x86_64-windows-xp.zip` — Windows XP x64 SP2 floor.

See [docs/installs/windows-install.md](docs/installs/windows-install.md) for checksum
verification, `PATH` setup, SmartScreen, and troubleshooting.

### macOS

**Homebrew:**

```sh
brew install danalec/ahk/ahk
```

**Release archives** (from [Releases](https://github.com/danalec/ahk/releases/latest)):

- `ahk-v0.9.1-universal2-macos.tar.gz` — single binary for both Apple Silicon and Intel Macs.
- `ahk-v0.9.1-aarch64-macos.tar.gz` — Apple Silicon (`arm64`, macOS 11.0+).
- `ahk-v0.9.1-x86_64-macos.tar.gz` — Intel (`x86_64`, macOS 10.13+).

Release binaries are not Apple Developer signed, so clear Gatekeeper quarantine
before running a manually downloaded binary:

```sh
xattr -dr com.apple.quarantine ahk
```

See [docs/installs/macos-install.md](docs/installs/macos-install.md) for checksum verification,
Accessibility / Input Monitoring permissions, and the PyObjC GUI helper.

### Linux

**Native distro packages** (`x86_64` and `aarch64`, built against glibc 2.31):

```sh
# Debian, Ubuntu, Linux Mint
sudo apt install ./ahk-v0.9.1-x86_64-linux-gnu.deb

# Fedora, RHEL, Rocky Linux, AlmaLinux, CentOS Stream
sudo dnf install ./ahk-v0.9.1-x86_64-linux-gnu.rpm

# openSUSE Leap / Tumbleweed
sudo zypper install --recommends --allow-unsigned-rpm ./ahk-v0.9.1-x86_64-linux-gnu.rpm
```

(Replace `x86_64` with `aarch64` on ARM64 machines.)

**Arch Linux (AUR):**

```sh
yay -S ahk                        # prebuilt binary
yay -S ahk-git                    # from source, native SIMD
```

**Homebrew / Nix:**

```sh
brew install danalec/ahk/ahk
nix run github:danalec/ahk
```

See [docs/installs/linux-install.md](docs/installs/linux-install.md) for architecture detection,
checksum checks, a click-by-click Linux Mint walkthrough, portable `.tar.gz`
instructions, and troubleshooting.

### FreeBSD

Install the Rust toolchain and X11 libraries, then build with Cargo:

```sh
sudo pkg install rust libX11 libXtst libXext libXrandr libXi libXfixes libxkbcommon
cargo install ahk-cli
```

See [docs/installs/freebsd-install.md](docs/installs/freebsd-install.md) for optional GTK GUI
helpers and `procfs` setup.

### From source (any platform)

```sh
cargo install ahk-cli                       # crates.io
nix build github:danalec/ahk#ahk-simd       # Nix, SIMD build
```

Or build directly from a checkout with a stable Rust toolchain (Rust 2024 edition):

```sh
cargo build --workspace
cargo build --release -p ahk-cli            # binary at target/release/ahk
```

The core language crate also builds without `std` for bare-metal targets:

```sh
cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf
```

---

## Dialects

One binary supports all AutoHotkey dialects behind `--dialect=<name>` (or
automatically via `#Requires` inside the script):

| Flag | Dialect |
|---|---|
| `--dialect=v2` | AutoHotkey v2.0.33 (default) |
| `--dialect=v1` | AutoHotkey v1.1.37.02 |
| `--dialect=v2.1` | AutoHotkey v2.1 mechanisms (`v2.1-alpha.40`) |
| `--dialect=ks` | KeySharp extensions + v2.1 mechanisms |
| `--dialect=ks20` | KeySharp extensions on v2.0 |
| `--dialect=h1` | AutoHotkey_H v1 (`v1-H`) |
| `--dialect=h2` | AutoHotkey_H v2 (`v2-H`) |

```ahk
#Requires AutoHotkey v2.0
```

See [docs/dialects/dialects.md](docs/dialects/dialects.md) for the v2-vs-v1 reference and porting
checklists, and [docs/dialects/ahk-h-dialect.md](docs/dialects/ahk-h-dialect.md) for AutoHotkey_H.

---

## Platforms

Platform details are split into per-OS guides alongside each install guide
(see the full [platforms portal](docs/platforms.md),
[desktop backend](docs/design/desktop-backend.md), capability grids for
[v2](docs/capabilities.md) / [v2.1](docs/capabilities-v2.1.md) /
[v1](docs/capabilities-v1.md), and [SIMD builds](docs/design/simd.md)):

| Platform | Install guide | Platform guide | Backend summary |
|---|---|---|---|
| **Windows** | [windows-install.md](docs/installs/windows-install.md) | [platforms/windows.md](docs/platforms/windows.md) | Complete native Win32/COM (`WH_KEYBOARD_LL`/`WH_MOUSE_LL`, GUI, menus, registry); Windows 10/11 x64 & ARM64 + XP SP3/x64 SP2 ([windows-legacy.md](docs/windows-legacy.md)) |
| **Linux** | [linux-install.md](docs/installs/linux-install.md) | [platforms/linux.md](docs/platforms/linux.md) | Wayland (`uinput`, universal XKB, compositor IPC, `evdev` hooks, AT-SPI2, GTK GUI, D-Bus/COM shims) & X11 (XTEST, Xlib, RandR) |
| **macOS** | [macos-install.md](docs/installs/macos-install.md) | [platforms/macos.md](docs/platforms/macos.md) | CoreGraphics (`CGEventPost`/`CGEventTap`), Accessibility (`AXUIElement`), Carbon hotkeys, CoreAudio, AppleScript, PyObjC GUI |
| **FreeBSD** | [freebsd-install.md](docs/installs/freebsd-install.md) | [platforms/freebsd.md](docs/platforms/freebsd.md) | Native X11 (`XGrabKey`, XTEST, RandR 1.4/1.5, `XGetImage`, `dlopen`/`dlsym`, `procfs`) |
| **Embedded / `no_std`** | [From source](#from-source-any-platform) | [platforms.md](docs/platforms.md#the-language-crate-is-portable) | `crates/ahk` builds without `std` (`thumbv7em-none-eabihf`, `x86_64-unknown-none`) |

---

## Workspace crates

- [`ahk`](https://crates.io/crates/ahk) (`crates/ahk`) — pure language core
  (`no_std`-compatible): lexer, AST, parser, runtime, built-in tables, class
  library, regex, hotkeys, and the seventeen `Desktop` capability traits.
- [`ahk-box`](https://crates.io/crates/ahk-box) (`crates/ahk-box`) — native
  desktop backends for Windows, Linux (Wayland & X11), macOS, and FreeBSD.
- [`ahk-cli`](https://crates.io/crates/ahk-cli) (`crates/ahk-cli`) — the `ahk`
  CLI runner, REPL, Window Spy, and MCP server (`ahk --mcp`).
- `ahk-dll` (`crates/ahk-dll`) — AutoHotkey_H embeddable `cdylib` (`ahktextdll`,
  `ahkdll`, `ahkExec`, in-process COM server, and `mini`/`v2-shape` profiles).

The dependency runs one way (`ahk-cli` → `ahk-box` → `ahk`), so the language
core can be tested deterministically against a fake `Desktop` without a live
GUI session.

---

## Development

```sh
cargo test --workspace                         # full test suite, no live desktop needed
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p ahk --no-default-features --target thumbv7em-none-eabihf
ahk --surface --json                           # v2 parity
ahk --surface --dialect=v1 --json              # v1 parity
ahk --surface --dialect=v2.1 --json            # v2.1 parity
ahk --surface --dialect=ks --json              # KeySharp parity
ahk --surface --dialect=ks20 --json            # KeySharp v2.0 parity
ahk --surface --dialect=h1 --json              # AutoHotkey_H v1 parity
ahk --surface --dialect=h2 --json              # AutoHotkey_H v2 parity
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

Apache 2.0. See [LICENSE](LICENSE).
