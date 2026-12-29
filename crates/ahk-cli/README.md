# ahk-cli

The runner of the tree: a script on standard input, a report on standard
output, in JSON.

```sh
echo 'MsgBox "hello"' | ahk
```

The script may come from a file instead: the path of the file is the one
argument that is not a flag.

```sh
ahk script.ahk
```

The file is read instead of the standard input, the includes of the script
are resolved against the directory of the file, and the runtime knows the
file, so that `A_ScriptFullPath` is a full path and `Edit` and
`Reload` have a file to work with. A relative path is joined
with the working directory.

The exit code is 0 when the script finished, 1 when it failed, and 2 when it did
not parse; the report is on standard output in the three cases.

```json
{"ok":true,"steps":[{"line":1,"op":"MsgBox","detail":"hello","ok":true,"elapsed_ms":0}],"output":["hello"],...}
```

## The dialects

The default dialect is **AutoHotkey v2.0.34** (`v2`). A script can also
declare its target with `#Requires AutoHotkey ...`, or you can select any
dialect explicitly with `--dialect=<name>`:

- `v2` — AutoHotkey v2.0.34 (default)
- `v1` — AutoHotkey v1.1.37.02
- `v2.1` — AutoHotkey v2.1 (`v2.1-alpha.40` mechanisms)
- `ks` / `ks20` — KeySharp extensions (on `v2.1` or `v2.0`)
- `h1` / `h2` — AutoHotkey_H extensions (on `v1` or `v2`)

## The flags

| Flag | What it does |
| --- | --- |
| `--dialect=v1\|v2\|v2.1\|ks\|ks20\|h1\|h2` | Select the dialect (overrides `#Requires`; space-separated form accepted) |
| `--timeout=N` | Stop the script after N seconds (`60` by default; `0` disables the limit) |
| `--wait` | Keep running after top-level statements finish (hotkeys/timers/GUIs) |
| `--check` / `/Validate` (`/v`) | Load and parse the script without executing it |
| `--compile` | Bundle the runner and script (plus dialect/modules) into a standalone executable |
| `-o PATH` / `--out=PATH` | Output executable path for `--compile` |
| `*` / `--` | Read script from stdin (`*`) or end runner flags (`--`) |
| `/restart` (`/r`), `/force` (`/f`), `/CP65001` | Standard AutoHotkey instance/code-page switches |
| `--spy` | Launch built-in Window Spy (`--gui` / `--text` / `--once [--json]` / `--theme=auto\|dark\|light` / `--events`) |
| `--debug[=addr]` | Connect to a DBGp IDE/server on `host:port` (default `127.0.0.1:9000`) |
| `--auto-ok` | Automatically answer dialogs without waiting for user input |
| `--headless-gui` | Keep GUI windows and ToolTips in memory without rendering |
| `--render-gui` | Render GUI windows and ToolTips normally during `--debug` |
| `--mcp` | Serve the built-in MCP server over stdio JSON-RPC 2.0 |
| `--mcp-config[=client]` | Print MCP client configuration (`claude`, `cursor`, `antigravity`, `vscode`, `codex`, `json`, `toml`, `all`) |
| `--serve[=addr]` | Serve the MCP server over tokenized TCP (default `127.0.0.1:7739`; requires `AHK_MCP_TOKEN`) |
| `--associate` / `--unassociate` | Register or remove the `.ahk` file association (Windows) |
| `--install-gnome-bridge` | Install the optional GNOME Shell Wayland D-Bus bridge (Linux) |
| `--surface` | Print the dialect surface table (`--json`, `--behavior`, `--dialect=...`) |
| `--help` | Print the usage, and read no script |

The one argument that is not a flag is the path of the file of the
script, and it is optional: without it the script comes from the standard
input, and the runtime has no file. Arguments after the script path belong
exclusively to `A_Args`.

## The report

`ok`, `steps`, `output`, `warnings`, `notes`, `dialogs`, `error`, `error_line`,
`exit_code`, `elapsed_ms`, `variables`. A statement that completes produces a
step; a statement that fails stops the script and is reported once, in `error`
and `error_line`, and it is not a step.

## Documentation

[`docs/runner-and-report.md`](https://github.com/danalec/ahk/blob/master/docs/runner-and-report.md)
is the guide: the command, the flags, the report field by field, the guard rails
and the emergency stop.

## Licence

Dual-licensed under `AGPL-3.0-only` and a commercial license. See `LICENSE` and `LICENSE-COMMERCIAL`.