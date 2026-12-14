# Documentation

Everything you need to install, run, debug, and contribute to `ahk` — from
getting-started guides and AI-agent playbooks to dialect specs, platform
backends, and release notes. Large documents are split into focused chapters
under `guide/`, `backend/`, `dialects/`, `installs/`, `changes/`, `design/`,
`platforms/`, `reports/`, `internal/`, and `surface/`.

- [Reading paths](#reading-paths)
- [Installation and user guides](#installation-and-user-guides)
- [Reference and surface catalogues](#reference-and-surface-catalogues)
- [Dialects](#dialects)
- [Platforms and desktop backends](#platforms-and-desktop-backends)
- [Design, performance and packaging](#design-performance-and-packaging)
- [Status, gaps and audits](#status-gaps-and-audits)
- [Release notes](#release-notes)
- [Automated doc gates](#automated-doc-gates)

---

## Reading paths

### New user: install and run a script

1. **[install.md](install.md)** — quick install commands across Windows, macOS, Linux, and FreeBSD, checksums, and building from source.
2. **OS install guides** — step-by-step setup for [Windows](installs/windows-install.md), [macOS](installs/macos-install.md), [Linux](installs/linux-install.md), and [FreeBSD](installs/freebsd-install.md).
3. **[language-guide.md](language-guide.md)** — learn the language in four chapters ([basics](guide/basics.md), [operators & control flow](guide/expressions-and-control.md), [functions & classes](guide/functions-and-classes.md), [errors, directives & hotkeys](guide/errors-directives-hotkeys.md)).
4. **[runner-and-report.md](runner-and-report.md)** — CLI flags (`--check`, `--compile`, `--headless-gui`, `--spy`, `--debug`), stdin/stdout, and the JSON report schema.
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

1. **[architecture.md](architecture.md)** — workspace overview, script lifecycle, lexer, parser, AST, dialect layer, tree-walking runtime, and `Desktop` boundary with diagrams.
2. **[pending.md](pending.md)** & **[ahk-gaps-report.md](ahk-gaps-report.md)** — live status dashboard and gap tracking.
3. **[desktop-backend.md](design/desktop-backend.md)** & **[platforms.md](platforms.md)** — 17 modular desktop traits and 5-host capability matrix.
4. **[windows-backend.md](windows-backend.md)** & **[windows-legacy.md](windows-legacy.md)** — Windows 11/10 native backend and Windows XP/7 floors.
5. **[ahk-v1-dialect.md](dialects/ahk-v1-dialect.md)**, **[ahk-v2.1-dialect.md](dialects/ahk-v2.1-dialect.md)**, **[ahk-h-dialect.md](dialects/ahk-h-dialect.md)** — dialect specifications and phase logs.
6. **[../scripts/README.md](../scripts/README.md)** — verification, measurement, and doc-generation scripts.

---

## Installation and user guides

| Document | Scope |
|---|---|
| [install.md](install.md) | Unified installation hub: WinGet, Scoop, Homebrew, signed APT repo, `.deb`/`.rpm`, AUR, Nix, FreeBSD, checksums, and building from source |
| [windows-install.md](installs/windows-install.md) | Step-by-step Windows installation: Winget, Scoop, portable ZIPs (`x86_64`, Windows 11 ARM64, 32-bit/XP), checksums, `PATH`, and troubleshooting |
| [macos-install.md](installs/macos-install.md) | Step-by-step macOS installation: Homebrew, `universal2`/`aarch64`/`x86_64` archives, Gatekeeper quarantine, Accessibility/Input Monitoring permissions, and PyObjC helper |
| [linux-install.md](installs/linux-install.md) | Step-by-step Linux installation: `.deb` (Debian, Ubuntu, Linux Mint), `.rpm` (Fedora, RHEL, Rocky, Alma, openSUSE), AUR (Arch), portable archive, `x86_64` and `aarch64`, verification, and troubleshooting |
| [freebsd-install.md](installs/freebsd-install.md) | Step-by-step FreeBSD installation: X11 runtime packages, Cargo/source build, optional GTK helpers, and `procfs` |
| [language-guide.md](language-guide.md) | Language overview and index to the four chapters: [basics](guide/basics.md), [expressions & control flow](guide/expressions-and-control.md), [functions & classes](guide/functions-and-classes.md), and [errors, directives & hotkeys](guide/errors-directives-hotkeys.md) |
| [runner-and-report.md](runner-and-report.md) | `ahk` CLI flags, stdin/stdout, JSON report contract, includes, pid file, guard rails, and timeouts |
| [errors.md](errors.md) | Load vs. run errors, the 14 v2 error classes, `try`/`catch`/`throw`/`OnError`, and v1 leniency |
| [mcp.md](mcp.md) | Built-in MCP server (`ahk --mcp` / `--mcp-config` / `--serve`) with `check`, `run`, `surface`, `v1`, `diff`, `artifact_query`, MCP `prompts` & `resources`, and Security 3-Lite controls |
| [repl-and-window-spy.md](guide/repl-and-window-spy.md) | Window Spy architecture and usage (and interactive REPL scope note) |

---

## Reference and surface catalogues

| Document | Scope |
|---|---|
| [surface/README.md](surface/README.md) | Multilingual surface catalogue hub ([index](surface/index.md), [crosswalk](surface/crosswalk.md), [v2](surface/v2.md), [v1](surface/v1.md), [keysharp](surface/keysharp.md), [families/](surface/families/)) |
| [reference/index.md](reference/index.md) | CHM-shaped per-name reference pages across v2, v1, and KeySharp |
| [ahk-v2-reference.md](ahk-v2-reference.md) | Every AutoHotkey v2.0.34 command, function, built-in variable, class, and method |
| [ahk-v1-reference.md](ahk-v1-reference.md) | Every AutoHotkey v1.1.37.02 command, function, built-in variable, and directive |
| [capabilities.md](capabilities.md) | Generated v2 capability grid across Windows, Linux X11, Linux Wayland, macOS, and FreeBSD |
| [capabilities-v2.1.md](capabilities-v2.1.md) | Generated v2.1 (alpha.40) capability grid across the five hosts |
| [capabilities-v1.md](capabilities-v1.md) | Generated v1.1.37.02 capability grid across the five hosts |

---

## Dialects

| Document | Scope |
|---|---|
| [dialects.md](dialects/dialects.md) | Dialect selection gate (`--dialect`, `#Requires`), v2-vs-v1 reference, and porting guides |
| [ahk-v1-dialect.md](dialects/ahk-v1-dialect.md) | AutoHotkey v1.1.37.02 plan and summary; detailed records in [dialects/v1-measurements.md](dialects/v1-measurements.md) and [dialects/v1-phases.md](dialects/v1-phases.md) |
| [v1-differences.md](dialects/v1-differences.md) | Practical v1 runtime differences (timers, untyped catch, `DllCall`, method callbacks, icons) |
| [v1-gui.md](dialects/v1-gui.md), [v1-menu.md](dialects/v1-menu.md), [v1-hook.md](dialects/v1-hook.md) | Focused records for v1 GUI, v1 menus, and v1 input hooks |
| [ahk-v2.1-dialect.md](dialects/ahk-v2.1-dialect.md) | AutoHotkey v2.1 gate and carried mechanisms ([gap analysis](dialects/ahk-v2.1-gap-analysis.md), [reference matrix](ahk-v2.1-reference-matrix.md)) |
| [ahk-ks-dialect.md](dialects/ahk-ks-dialect.md) | KeySharp extensions (`--dialect=ks`, `--dialect=ks20`) and surface audit |
| [ahk-h-dialect.md](dialects/ahk-h-dialect.md) | AutoHotkey_H (`--dialect=h1`, `--dialect=h2`) comparison, guardrails, and gate; phase-by-phase H0–H8 record in [dialects/h-phases.md](dialects/h-phases.md) |
| [reports/pending-deferred.md §3.7](reports/pending-deferred.md#37-the-successor-dialect-the-d) | Notes on the successor dialect ("the D") |

---

## Platforms and desktop backends

| Document | Scope |
|---|---|
| [platforms.md](platforms.md) | Platform & installation portal, crate layout, 23-capability × 5-host map, targets, and CI gates; per-OS platform guides in [platforms/windows.md](platforms/windows.md), [platforms/linux.md](platforms/linux.md), [platforms/macos.md](platforms/macos.md), and [platforms/freebsd.md](platforms/freebsd.md) |
| [desktop-backend.md](design/desktop-backend.md) | Desktop backend overview and trait map; deep dives in [backend/capabilities.md](backend/capabilities.md) (input, windows, hotkeys, X11, GUI) and [backend/native-and-ipc.md](backend/native-and-ipc.md) (`DllCall`, COM/D-Bus, Wayland/XKB, memory) |
| [windows-backend.md](windows-backend.md) | Native Windows 10/11 backend architecture, Win32 mapping, DPI, and threading |
| [desktop-backend-windows.md](design/desktop-backend-windows.md) | Supplemental Windows desktop backend notes |
| [windows-legacy.md](windows-legacy.md) | Windows XP (SP3 / x64 SP2) and Windows 7 floors, import-table gate, and shared codebase rules |
| [window-style-mapping.md](window-style-mapping.md) | `WinGetStyle` / `WinSetStyle` bit flags and X11 attribute mapping |
| [wayland-toplevel-enumeration.md](wayland-toplevel-enumeration.md) | Wayland window listing via `ext_foreign_toplevel_list_v1` and `zcosmic_toplevel_info_v1` |
| [freebsd-macos-audit.md](freebsd-macos-audit.md) | Measured FreeBSD X11 probes and macOS native desktop audit (CoreGraphics, `CGEventTap`, PyObjC) |
| [compatibility.md](platforms/compatibility.md) | Cross-platform compatibility plan (`WindowsRead`/`WindowsChange`, `WinGetCapability`, verification checklist) |
| [dllcall-macos-report.md](internal/dllcall-macos-report.md) | macOS `DllCall` trampoline analysis and ABI notes ([implementation prompt](internal/dllcall-macos-implementation-prompt.md)) |

---

## Design, performance and packaging

| Document | Scope |
|---|---|
| [architecture.md](architecture.md) | End-to-end architecture with Mermaid diagrams: 4-crate layout, script loader, lexer, parser, AST, dialect trait, runtime, and `Desktop` boundary |
| [ahk2exe-design.md](design/ahk2exe-design.md) | Mainline `ahk2exe` direct Rust AOT design (`crates/ahk-exe`), `;@Ahk2Exe-*`, `FileInstall`, and PE `.rsrc` / Unix bundle packing |
| [simd.md](design/simd.md) | Which workloads benefit from SIMD builds (`x86-64-v2/v3/v4`, ARM baselines) and CI/package flags |
| [performance.md](performance.md) | Benchmarks against official AutoHotkey binaries, hot-path costs, and optimization levers |
| [file-family-v2.md](file-family-v2.md) | Measured v2 file family semantics (`FileInstall`, `FileSetTime`, `FileSetAttrib`, `DirDelete`) |
| [../packaging/README.md](../packaging/README.md) | Release archive layout, `.deb`/`.rpm` packaging, icons, Homebrew, Scoop, Nix, and AUR |

---

## Status, gaps and audits

| Document | Scope |
|---|---|
| [pending.md](pending.md) | Live status dashboard of open vs. closed areas; detailed deferred & historical breakdown in [reports/pending-deferred.md](reports/pending-deferred.md) |
| [ahk-gaps-report.md](ahk-gaps-report.md) | Surface summary and open gaps; detailed records in [reports/gaps-behaviour.md](reports/gaps-behaviour.md) and [reports/gaps-work-order.md](reports/gaps-work-order.md) |
| [v2-capability-report.md](v2-capability-report.md) | Generated v2 surface counts broken down by area |
| [ahk-x11-comparison.md](ahk-x11-comparison.md) | High-level comparison against AHK_X11 and roadmap; full inventory and suggestions in [reports/ahk-x11-inventory.md](reports/ahk-x11-inventory.md) and [reports/ahk-x11-suggestions.md](reports/ahk-x11-suggestions.md) |
| [corpus/v2-corpus-gaps.md](corpus/v2-corpus-gaps.md) | 1,745 real-world v2 scripts checked against the runner ([Windows corpus TSV](corpus/windows-corpus.tsv), [Windows hook TSV](corpus/hook-windows.tsv)) |
| [rgx-readers-module.md](internal/rgx-readers-module.md) | Internal design note on future `rgx` reader module integration |

---

## Release notes

| Document | Scope |
|---|---|
| [v0.9.9-changes.md](changes/v0.9.9-changes.md) | Release 0.9.9: standalone AHK v2 Toolbar (`tools/bar.ahk`) & UIA Window Spy (`tools/spy.ahk`), `no_std` `SevenZip` / 7z archive codec, dark Win32 GUI controls, `tanukijson` 0.4.0 JSON opt, and runtime/`ahk-dll`/`ahk-box`/CLI hardening |
| [v0.9.8-changes.md](changes/v0.9.8-changes.md) | Release 0.9.8: `v2` `Menu`/`MenuBar` `HMENU` leak fix & `Gui.Destroy()` clean exit, `v1` COM `For` & numeric args, `-V`/`--version`, and `0` desktop trait gaps across `windows`/`lab`/`x11` |
| [v0.9.7-changes.md](changes/v0.9.7-changes.md) | Release 0.9.7: `63/63` live Win32 & host-op parity sweep, `WindowsXP` VM verification (`EnvUpdate`, Recycle Bin, `Shutdown`), PCRE/v1 parity fixes, and `2,476/2,480` audited (`0` stale) |
| [v0.9.6-changes.md](changes/v0.9.6-changes.md) | Release 0.9.6: Win32/GUI/COM/AHK_H differential parity (`43/43` via `ahk-mcp`), COM `For`, `Gui.Submit`/`AltSubmit`/`Hwnd`, `OnMessage` sync `LRESULT`, `DetectHiddenWindows(false)` `ahk_id`, audio prefix lookup, v1/LV fixes, and `2,426/2,480` verified (`0` stale) |
| [v0.9.5-changes.md](changes/v0.9.5-changes.md) | Release 0.9.5: AutoHotkey v2.0.34 alignment, Win/Alt menu masking (`#4`), fast `#HotIf WinActive` & O(1) active-window lookup (`#5`), and v1/QPV parity fixes |
| [v0.9.4-changes.md](changes/v0.9.4-changes.md) | Release 0.9.4: 100% 6-dialect audit (`2,480/2,480` symbols across `v1`, `v2`, `v2.1-alpha.40`, `h1`, `h2`, `ks`), `v2`/`v2.1` Tracks 1–5, Keysharp, and AHK_H parity fixes |
| [v2.0.34-changes.md](changes/v2.0.34-changes.md) | Alignment with upstream AutoHotkey v2.0.34 |


---

## Automated doc gates

Several documents are checked automatically on every CI run (see
[../scripts/README.md](../scripts/README.md)):

- `python3 scripts/check-surface-docs.py --binary target/debug/ahk` — verifies `docs/surface/`, `docs/v2-capability-report.md`, and surface counts across `docs/ahk-gaps-report.md`, `docs/dialects/dialects.md`, `docs/runner-and-report.md`, and `docs/dialects/ahk-v1-dialect.md`.
- `python3 scripts/gen-capability-matrix.py --check` — verifies `docs/capabilities.md`, `docs/capabilities-v2.1.md`, and `docs/capabilities-v1.md` against `crates/ahk/reference/ahk_platforms.py`.
- `python3 scripts/gen-v1-reference.py --check --binary target/debug/ahk` — verifies `docs/ahk-v1-reference.md`.
- `python3 scripts/take-the-today-out.py --check` — guards against calendar-dated phrasing in status prose.
- `python3 scripts/check-docs-i18n.py` — verifies the pages of `docs/installs/`, `docs/changes/` and `docs/design/` and their twelve translations: the switcher, the anchors, the links and the encoding.
