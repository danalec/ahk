# Documentation

Everything you need to install, run, debug, and contribute to `ahk` — from
getting-started guides and AI-agent playbooks to dialect specs, platform
backends, and release notes. Focused chapters live under `guide/`, `backend/`,
`dialects/`, `installs/`, `changes/`, `design/`, `platforms/`, `surface/`, and
`reference/`.

- [Reading paths](#reading-paths)
- [Installation and user guides](#installation-and-user-guides)
- [Reference and surface catalogues](#reference-and-surface-catalogues)
- [Dialects](#dialects)
- [Platforms and desktop backends](#platforms-and-desktop-backends)
- [Design, performance and packaging](#design-performance-and-packaging)
- [Release notes](#release-notes)
- [Automated doc gates](#automated-doc-gates)

---

## Reading paths

### New user: install and run a script

1. **[install.md](install.md)** — quick install commands across Windows, macOS, Linux, and FreeBSD, checksums, and building from source.
2. **OS install guides** — step-by-step setup for [Windows](installs/windows-install.md), [macOS](installs/macos-install.md), [Linux](installs/linux-install.md), and [FreeBSD](installs/freebsd-install.md).
3. **[language-guide.md](language-guide.md)** — learn the language in four chapters ([basics](guide/basics.md), [operators & control flow](guide/expressions-and-control.md), [functions & classes](guide/functions-and-classes.md), [errors, directives & hotkeys](guide/errors-directives-hotkeys.md)).
4. **[runner-and-report.md](runner-and-report.md)** — CLI flags (`--check`, `--compile`, `--headless-gui`, `--spy`, `--trace`, `--debug`), stdin/stdout, and the JSON report schema.
5. **[errors.md](errors.md)** — error hierarchy, `try` / `catch` / `throw`, `OnError`, and v1 leniency.
6. **[desktop-backend.md](design/desktop-backend.md)** — how scripts drive keyboard, mouse, windows, screen, clipboard, and GUI.

### AI agents & MCP integration

1. **[mcp.md](mcp.md)** — full JSON-RPC protocol reference: `check`, `run`, `surface`, `v1`, `diff`, `artifact_query`, MCP `prompts` & `resources`, `--serve` token auth, `AHK_MCP_*` controls, and dual-server parity.
2. **[danalec/ahk-mcp](https://github.com/danalec/ahk-mcp)** — companion in-memory MCP debugger, profiler, hook inspector, and upstream AutoHotkey aggregator.
3. **[../skills/ahk/SKILL.md](../skills/ahk/SKILL.md)** — token-efficient agent playbook for picking the lowest-cost path (`check` -> `run`, `surface`, `artifact_query`).

### Look up a built-in name

The surface subtree is generated in thirteen languages (English, Español,
Português (Brasil), Français, Italiano, Polski, Türkçe, Deutsch, Русский,
日本語, 中文（简体）, 繁體中文, and 한국어):

1. **[surface/README.md](surface/README.md)** — overview of the surface catalogue and language switcher.
2. **[surface/index.md](surface/index.md)** — alphabetical index across v2, v1, and KeySharp.
3. **[surface/v2.md](surface/v2.md)**, **[surface/v1.md](surface/v1.md)**, **[surface/keysharp.md](surface/keysharp.md)** — per-dialect summaries.
4. **[surface/families/](surface/families/)** — per-family tables with parameters and states.
5. **[surface/crosswalk.md](surface/crosswalk.md)** — v1 ↔ v2 ↔ KeySharp name crosswalk.
6. **[reference/index.md](reference/index.md)** — CHM-shaped per-name reference pages.

### Port a v1 script to v2 (or back)

1. **[dialects.md](dialects/dialects.md)** — dialect gate, side-by-side comparison, and porting checklists.
2. **[ahk-v1-reference.md](ahk-v1-reference.md)** & **[ahk-v2-reference.md](ahk-v2-reference.md)** — full name tables.
3. **[errors.md](errors.md)** — v1 leniency vs. v2 strict errors.
4. **[ahk-v1-dialect.md](dialects/ahk-v1-dialect.md)** — empirical v1.1.37.02 rules and design rationale.

### Contribute to the tree

1. **[architecture.md](architecture.md)** — workspace overview, script lifecycle, `SourceTokenizer` lexer, parser, AST, `DialectPolicy` + `core_ops/` isolation layer, tree-walking runtime, and `Desktop` boundary with diagrams.
2. **[desktop-backend.md](design/desktop-backend.md)** & **[platforms.md](platforms.md)** — 17 modular desktop traits and 5-host capability matrix.
3. **[windows-backend.md](windows-backend.md)** & **[windows-legacy.md](windows-legacy.md)** — Windows 11/10 native backend and Windows XP/7 floors.
4. **[ahk-v1-dialect.md](dialects/ahk-v1-dialect.md)**, **[ahk-v2.1-dialect.md](dialects/ahk-v2.1-dialect.md)**, **[ahk-ks-dialect.md](dialects/ahk-ks-dialect.md)**, **[ahk-h-dialect.md](dialects/ahk-h-dialect.md)** — dialect specifications and boundary contracts.
5. **[../scripts/README.md](../scripts/README.md)** — verification, differential oracle gates, and doc-generation scripts.

---

## Installation and user guides

| Document | Scope |
|---|---|
| [install.md](install.md) | Unified installation hub: WinGet, Scoop, Homebrew, signed APT repo, `.deb`/`.rpm`, AUR, Nix, FreeBSD, checksums, and building from source |
| [windows-install.md](installs/windows-install.md) | Step-by-step Windows installation: WinGet, Scoop, portable ZIPs (`x86_64`, Windows 11 ARM64, 32-bit/XP), checksums, `PATH`, and troubleshooting |
| [macos-install.md](installs/macos-install.md) | Step-by-step macOS installation: Homebrew, `universal2`/`aarch64`/`x86_64` archives, Gatekeeper quarantine, Accessibility/Input Monitoring permissions, and PyObjC helper |
| [linux-install.md](installs/linux-install.md) | Step-by-step Linux installation: `.deb` (Debian, Ubuntu, Linux Mint), `.rpm` (Fedora, RHEL, Rocky, Alma, openSUSE), AUR (Arch), portable archive, `x86_64` and `aarch64`, verification, and troubleshooting |
| [freebsd-install.md](installs/freebsd-install.md) | Step-by-step FreeBSD installation: X11 runtime packages, Cargo/source build, optional GTK helpers, and `procfs` |
| [language-guide.md](language-guide.md) | Language overview and index to the four chapters: [basics](guide/basics.md), [expressions & control flow](guide/expressions-and-control.md), [functions & classes](guide/functions-and-classes.md), and [errors, directives & hotkeys](guide/errors-directives-hotkeys.md) |
| [runner-and-report.md](runner-and-report.md) | `ahk` CLI flags, stdin/stdout, JSON report contract, includes, pid file, guard rails, and timeouts |
| [errors.md](errors.md) | Load vs. run errors, error classes, `try`/`catch`/`throw`/`OnError`, and v1 leniency |
| [mcp.md](mcp.md) | Built-in MCP server (`ahk --mcp` / `--mcp-config` / `--serve`) with `check`, `run`, `surface`, `v1`, `diff`, `artifact_query`, MCP `prompts` & `resources`, and Security 3-Lite controls |
| [repl-and-window-spy.md](guide/repl-and-window-spy.md) | Window Spy (`ahk --spy`) modes, UIA / X11 / Wayland / AT-SPI2 inspection, and JSON snapshot output |

---

## Reference and surface catalogues

| Document | Scope |
|---|---|
| [surface/README.md](surface/README.md) | Multilingual surface catalogue hub ([index](surface/index.md), [crosswalk](surface/crosswalk.md), [v2](surface/v2.md), [v1](surface/v1.md), [keysharp](surface/keysharp.md), [families/](surface/families/)) |
| [reference/index.md](reference/index.md) | CHM-shaped per-name reference pages across v2, v1, and KeySharp |
| [ahk-v2-reference.md](ahk-v2-reference.md) | Every AutoHotkey v2.0.34 command, function, built-in variable, class, and method |
| [ahk-v1-reference.md](ahk-v1-reference.md) | Every AutoHotkey v1.1.37.02 command, function, built-in variable, and directive |
| [v2-capability-report.md](v2-capability-report.md) | Generated v2 surface counts broken down by functional area |
| [capabilities.md](capabilities.md) | Generated v2 capability grid across Windows, Linux X11, Linux Wayland, macOS, and FreeBSD |
| [capabilities-v2.1.md](capabilities-v2.1.md) | Generated v2.1 (alpha.40) capability grid across the five hosts |
| [capabilities-v1.md](capabilities-v1.md) | Generated v1.1.37.02 capability grid across the five hosts |

---

## Dialects

| Document | Scope |
|---|---|
| [dialects.md](dialects/dialects.md) | Dialect selection gate (`--dialect`, `#Requires`), v2-vs-v1 reference, and porting guides |
| [ahk-v1-dialect.md](dialects/ahk-v1-dialect.md) | AutoHotkey v1.1.37.02 dialect specification, isolation gate, and empirical semantics |
| [ahk-v2.1-dialect.md](dialects/ahk-v2.1-dialect.md) | AutoHotkey v2.1 (`alpha.40`) gate, modules, `Struct`, optional chaining, and carried mechanisms |
| [ahk-ks-dialect.md](dialects/ahk-ks-dialect.md) | KeySharp extensions (`--dialect=ks`, `--dialect=ks20`), `#Import KS`, and surface audit |
| [ahk-h-dialect.md](dialects/ahk-h-dialect.md) | AutoHotkey_H (`--dialect=h1`, `--dialect=h2`) specification, `Struct`/`DynaCall`/threads/archives, and `ahk-dll` embedding |

---

## Platforms and desktop backends

| Document | Scope |
|---|---|
| [platforms.md](platforms.md) | Platform & installation portal, crate layout, 23-capability × 5-host map, targets, and CI gates; per-OS guides in [platforms/windows.md](platforms/windows.md), [platforms/linux.md](platforms/linux.md), [platforms/macos.md](platforms/macos.md), and [platforms/freebsd.md](platforms/freebsd.md) |
| [desktop-backend.md](design/desktop-backend.md) | Desktop backend overview and trait map; deep dives in [backend/capabilities.md](backend/capabilities.md) (input, windows, hotkeys, X11, GUI) and [backend/native-and-ipc.md](backend/native-and-ipc.md) (`DllCall`, COM/D-Bus, Wayland/XKB, memory) |
| [windows-backend.md](windows-backend.md) | Native Windows 10/11 backend architecture, Win32 mapping, DPI, and threading |
| [desktop-backend-windows.md](design/desktop-backend-windows.md) | Supplemental Windows desktop backend notes |
| [windows-legacy.md](windows-legacy.md) | Windows XP (SP3 / x64 SP2) and Windows 7 floors, import-table gate, and shared codebase rules |
| [window-style-mapping.md](window-style-mapping.md) | `WinGetStyle` / `WinSetStyle` bit flags and X11 attribute mapping |
| [wayland-toplevel-enumeration.md](wayland-toplevel-enumeration.md) | Wayland window listing via `ext_foreign_toplevel_list_v1` and `zcosmic_toplevel_info_v1` |
| [freebsd-macos-audit.md](freebsd-macos-audit.md) | FreeBSD X11 probes and macOS native desktop notes (CoreGraphics, `CGEventTap`, PyObjC) |

---

## Design, performance and packaging

| Document | Scope |
|---|---|
| [architecture.md](architecture.md) | End-to-end architecture with Mermaid diagrams: 4-crate layout, script loader, `SourceTokenizer`, parser, AST, `DialectPolicy` + `core_ops/`, runtime, and `Desktop` boundary |
| [ahk2exe-design.md](design/ahk2exe-design.md) | Mainline `ahk2exe` direct Rust AOT design, `;@Ahk2Exe-*`, `FileInstall`, and PE `.rsrc` / Unix bundle packing |
| [simd.md](design/simd.md) | Which workloads benefit from SIMD builds (`x86-64-v2/v3/v4`, ARM baselines) and CI/package flags |
| [performance.md](performance.md) | Benchmarks against official AutoHotkey binaries, hot-path costs, and optimization levers |
| [file-family-v2.md](file-family-v2.md) | Measured v2 file family semantics (`FileInstall`, `FileSetTime`, `FileSetAttrib`, `DirDelete`) |
| [../packaging/README.md](../packaging/README.md) | Release archive layout, `.deb`/`.rpm` packaging, icons, Homebrew, Scoop, Nix, and AUR |

---

## Release notes

| Document | Scope |
|---|---|
| [v0.9.18-changes.md](changes/v0.9.18-changes.md) | Release 0.9.18: 23 headless `ahk-mcp` parity fixes across all 7 dialects (load-time `unset`/`&BuiltInVar`/duplicate param/variadic/scope/property checks, `fast_int` 32-bit `~` & non-canonical literals & definite assignment, lazy `static` retry/recursion, v2.1 writable built-in `VarRef`, v1 `SYM_STRING` concat/ternary, `+=`/`-=` time units, `unset` variable isolation in v1/h1, and headless `LV_*`/`TV_*`/`Gui.TreeView.GetNext` parity), plus 298 refreshed audit hashes |
| [v0.9.17-changes.md](changes/v0.9.17-changes.md) | Release 0.9.17: `tanukijson 0.9.0` (`bpath 0.3.0` / `bpath-simd 0.3.0`, `AGPL-3.0-only`, zero yanked dependencies in `cargo audit`), synced `v0.9.16` packaging metadata, and clean `v0.9.17` crates.io/release rebuild |
| [v0.9.16-changes.md](changes/v0.9.16-changes.md) | Release 0.9.16: dual `AGPL-3.0-only` + Commercial license, AutoIt v3.3.18.0 dialect (`--dialect=au3`) and `autoitx-dll` C ABI (`117` exports), zero-bug parity across all 7 dialects (`au3` `430/430` probed, `diff_fuzz` `219/219`, `win32_runtime_parity` `63/63`), `#![no_std]` `fast_int` register VM & `O(log N)` indices, and modularized Linux X11/Wayland desktop backends |
| [v0.9.15-changes.md](changes/v0.9.15-changes.md) | Release 0.9.15: 100% zero `v1 <-> v2` coupling & zero `is_the_v1()` branching in `builtins/` and `classes/` via `RuntimePolicy` + `core_ops/`, 6-oracle differential gates (`v1`, `v2`, `v2.1`, `h1`, `h2`, `ks`), decomposed `SourceTokenizer`/`eval_expr`/`exec_stmt`, KeySharp parity (`ArgumentError`, `[...].Sort()`, `VarRef.Name`, `#Import KS`, `Func.IsClosure`), `super` & `v2.1` optional-chaining/coalescing parity, chunked memory-read OOM guards, and DBGp TCP FIN clean shutdown |
| [v2.0.34-changes.md](changes/v2.0.34-changes.md) | Alignment with upstream AutoHotkey v2.0.34 |

---

## Automated doc gates

Several documents are checked automatically on every CI run (see
[../scripts/README.md](../scripts/README.md)):

- `python3 scripts/check-surface-docs.py --binary target/debug/ahk` — verifies `docs/surface/`, `docs/v2-capability-report.md`, and surface counts across `docs/dialects/dialects.md`, `docs/runner-and-report.md`, and `docs/dialects/ahk-v1-dialect.md`.
- `python3 scripts/gen-capability-matrix.py --check` — verifies `docs/capabilities.md`, `docs/capabilities-v2.1.md`, and `docs/capabilities-v1.md` against `crates/ahk/reference/ahk_platforms.py`.
- `python3 scripts/gen-v1-reference.py --check --binary target/debug/ahk` — verifies `docs/ahk-v1-reference.md`.
- `python3 scripts/take-the-today-out.py --check` — guards against calendar-dated phrasing in status prose.
- `python3 scripts/check-docs-i18n.py` — verifies the pages of `docs/installs/`, `docs/changes/` and `docs/design/` and their twelve translations: the switcher, the anchors, the links and the encoding.
