---
name: ahk
description: Optimal token-efficient playbook for AI agents using ahk (CLI and `ahk --mcp`) to parse, trace, run, surface-check, and parity-diff AutoHotkey scripts across v1, v2, v2.1, KeySharp, and AutoHotkey_H while respecting Security 3-Lite boundaries.
---

# Using `ahk` Optimally (MCP & CLI Agent Playbook)

`ahk` executes and inspects AutoHotkey scripts natively across **v2** (default), **v1**, **v2.1**, **KeySharp** (`ks`/`ks20`), and **AutoHotkey_H** (`h1`/`h2`) without needing modal UI interaction.

---

## 1. Decision Tree (Pick the Lowest-Token Path)

1. **Need to verify syntax or `#Requires` dialect before running?**
   - MCP: `check(source="...", dialect="v2")` — pinpoints `line`, `column`, and active dialect cleanly.
   - CLI: `ahk --check script.ahk`
2. **Unsure whether a built-in function, class, or method exists in a dialect?**
   - MCP: `surface(dialect="v2", name="Array.Push")` (or `surface(dialect="v2")` for summary counts).
   - CLI: `ahk --surface --dialect=v2 --json`
3. **Need execution output, steps, or call/DllCall hotspots?**
   - MCP: `run(source="...", dialect="v2", args=[...])` — omit `trace: true` for normal runs; enable `trace: true` (with bounded `trace_capacity`) only when debugging control flow or `DllCall` return codes/LastError.
4. **Output exceeded 16 KiB and spilled to `art-XXXX`?**
   - Never re-run blindly with `inline=true` first.
   - Call `artifact_query(id="art-0001", mode="stats")`, `mode="slice"` (`offset=0, limit=50`), or `mode="search"` (`query="..."`, `regex=true`, `case_insensitive=true`).
5. **Diagnosing upstream parity or porting v1 to v2?**
   - MCP: `diff(source="...", dialect="v2")` or `v1(source="...")` (uses `AHK_V1` / `AHK_REFERENCE_MCP` on the server host).
   - Guided MCP prompts: `debug-script`, `check-parity`, `port-v1-to-v2`.
6. **Need ready-to-paste client configuration?**
   - CLI: `ahk --mcp-config claude` (or `cursor`, `antigravity`, `vscode`, `codex`, `all`, plus `--json`).

---

## 2. Token-Efficient vs. Wasteful Few-Shot Patterns

| Goal | Good (low tokens, high precision) | Bad (bloated / blind) |
|---|---|---|
| Validate edit before running | `check(source=...)` -> `run(source=...)` | Running broken scripts repeatedly with `trace=true` |
| Check built-in support | `surface(dialect="v2.1", name="Module")` | Writing probe scripts to guess every method name |
| Inspect a 100 KB traced run | `artifact_query(id="art-0001", mode="search", query="win32")` | Re-running with `inline=true` and overflowing chat context |
| Compare Rust vs. official v1/v2 | `diff(source="...", dialect="v2")` | Manually pasting two full reports and diffing in prose |
| Learn active sandbox limits | Read MCP resource `ahk://security/policy` | Trial-and-error `#Include` path probing |

---

## 3. Dialect & Tool Quick Reference

- **Dialects**: `v2` (default, v2.0.33), `v1` (v1.1.37.02), `v2.1` (alpha mechanisms), `ks` (KeySharp on v2.1), `ks20` (KeySharp on v2.0), `h1` (AHK_H v1), `h2` (AHK_H v2).
- **Tools**: `check`, `run`, `surface`, `v1`, `diff`, `artifact_query`.
- **Resources**: `ahk://guide/optimal-usage` (playbook), `ahk://security/policy` (live Security 3-Lite limits).
- **Prompts**: `debug-script`, `check-parity`, `port-v1-to-v2`.

---

## 4. Security Boundaries (`--mcp` / `--serve`)

By default (`ahk --mcp`), the server enforces Security 3-Lite posture controls:
- **Script via `source` only**: server never reads arbitrary client paths; passing `path`, `auto_ok`, or `timeout` is rejected with JSON-RPC `-32602`.
- **`#Include` confinement**: locked at startup via `AHK_MCP_INCLUDE_ROOT` / `ConfineTo(cwd)` (or `AHK_MCP_NO_INCLUDE=1` to deny all includes).
- **Non-blocking execution**: dialogs auto-answer in memory and GUIs remain headless (`MemoryOnly`) unless the server host explicitly opts in (`AHK_MCP_DIALOGS=wait`, `AHK_MCP_RENDER_GUI=1`).
- **Bounded frames & artifacts**: 16 MiB default max JSON-RPC frame (`AHK_MCP_MAX_LINE_BYTES`), 16 KiB default inline threshold (`AHK_MCP_MAX_INLINE_BYTES`, hard `inline: true` cap 256 KiB), 32 MiB LRU `ArtifactStore` (`AHK_MCP_MAX_ARTIFACT_BYTES`), and optional isolated child execution (`AHK_MCP_ISOLATE=1` with elastic `AHK_MCP_MEM_LIMIT`).
