# The MCP server (`ahk --mcp`)

`ahk --mcp` turns `ahk` into a Model Context Protocol (MCP) server over JSON-RPC 2.0 stdio (one JSON object per line) — or over tokenized TCP via `ahk --serve`. Editors and AI coding agents can syntax-check, execute, trace, surface-check, and parity-diff AutoHotkey scripts directly without spawning shells or getting stuck on modal dialogs.

Incoming JSON-RPC requests are parsed on demand with `tanukijson`, and responses use `ahk`'s own structured JSON report format so agents receive the exact same data as the CLI runner.

- **Tools**: `check`, `run`, `surface`, `v1`, `diff`, and `artifact_query`
- **Prompts**: `debug-script`, `check-parity`, `port-v1-to-v2`
- **Resources**: `ahk://guide/optimal-usage`, `ahk://security/policy`
- **Companion upstream debugger**: [danalec/ahk-mcp](https://github.com/danalec/ahk-mcp)
- **Agent playbook**: [`skills/ahk/SKILL.md`](../skills/ahk/SKILL.md)

## Quick setup (`--mcp`, `--mcp-config`, `--serve`)

```sh
ahk --mcp
ahk --mcp-config claude   # also: cursor, antigravity, vscode, codex, json, toml, all (--json)
```

Configure it in an MCP client as a stdio server whose command is `ahk --mcp` (use `--mcp-config` to print a ready-to-paste snippet for your editor or agent).

The same server speaks over a socket, for a machine that is not the one the
client runs on:

```sh
ahk --serve=7740
```

Every connection has a thread of its own, so a client that keeps a connection
open does not take the others with it, and the tree runs one script at a
time: the MCP takes the turn of the server for the load of a script and for
the run of it.

**Who may reach that port.** The server binds the address it is given, and
the default is the loopback of the machine: `127.0.0.1:7739`. It has no
sandbox, and the scripts it runs drive the **real** desktop of the machine
-- they type, they click and they read the screen -- so a connection has to
carry the token of the server before a single line of the protocol is read.
The token is the variable of the environment `AHK_MCP_TOKEN`, and a server
whose environment names none **does not listen at all**:

```sh
AHK_MCP_TOKEN=$(openssl rand -hex 16) ahk --serve=7740
```

The first line of a connection is `{"token":"<the token>"}`. The server
answers `{"ok":true}` and the protocol goes on behind it, or answers
`{"ok":false,"error":"the token of the connection is not the token of the
server"}` and ends the connection there -- the request that follows it is
never answered. The answer is delivered before the connection ends, which is
not free: a close that leaves what the client sent unread answers the client
with a reset of the connection, and the refusal goes with it, so the server
shuts its write side and takes that data off the socket first
(`crates/ahk-cli/tests/mcp_socket.rs` pins the case). The comparison of the
two tokens does not stop at the first
character that differs. The port is still for a trusted network (the lab
box, and the client that speaks to it), and it is not a thing to expose to
the open internet: `--serve=0.0.0.0:7739` opens it to every machine that
can route to the box.

## Available tools (`check`, `run`, `surface`, `v1`, `diff`, `artifact_query`)

| Tool | Arguments | Answer |
|---|---|---|
| `check` | `source`, `dialect?` | the load of the script: `{ok:true, dialect}` or `{ok:false, error, line, column, dialect}` |
| `run` | `source`, `dialect?`, `args?`, `trace?`, `trace_capacity?`, `inline?` | the whole report of the runner: `output`, `steps`, `error`, `warnings`, `dialogs`, `dialect`, optional `trace`/`profile` (or an `art-XXXX` spill summary) |
| `surface` | `dialect?`, `name?`, `inline?` | the count of the names of the dialect, and the state of one name of it |
| `v1` | `source`, `args?`, `inline?` | what the binary of the v1 said: `output`, `errors`, `code`, `hung` |
| `diff` | `source`, `dialect?`, `args?`, `inline?` | the answer of the tree and the answer of the v1, side by side |
| `artifact_query` | `id?`, `mode?`, `query?`, `regex?`, `case_insensitive?`, `offset?`, `limit?` | inspect large spilled outputs (`art-XXXX`): `list`, `stats`, `slice` (1-based line paging), or `search` |

`dialect` accepts `v1`, `v2`, `v2.1`, `ks`, `ks20`, `h1`, or `h2`. When omitted, the dialect comes from `#Requires` inside the script (`v1.1` → `v1`, `v2.0` → `v2`, `v2.1` → `v2.1`), defaulting to `v2`. An unrecognized dialect returns an explicit error rather than silently falling back to `v2`.

`source` is the text of the script, and it is the only way a call brings
one: the server reads **no file of the machine** for a client, so a call
cannot make it read one and cannot make it resolve the includes of a file
it did not send. The includes of the text are looked for in the working
directory of the server.

`args` is the array of the arguments of the script (`A_Args`), and a call
whose `args` is not an array of strings is refused with `-32602`.

**The posture of the machine is the server's, and never the call's.** A
call carries no flag of the dialogs and no budget of the run: a client that
could turn the dialogs off could put a modal box on the desktop of the
machine and leave a run waiting for a click, and a client that could name
the budget could hold the server. The two are read **once**, when the
server first needs them, and never again -- a script that runs inside the
server can change its own environment (`EnvSet`), and a posture that were
read during a run would be the posture of the script.

| Variable | What it says | When it is not there |
|---|---|---|
| `AHK_MCP_DIALOGS` | `wait` asks for the real dialogs of the machine; anything else keeps them answering themselves | the dialogs answer themselves |
| `AHK_MCP_TIMEOUT` | the seconds a run may take; `0` is a run that has no budget of time | ten seconds |

A value that is not understood is never a window on the desktop: an
`AHK_MCP_DIALOGS` that is not `wait` keeps the dialogs answering
themselves, and an `AHK_MCP_TIMEOUT` that is not a number is the budget of
the server. A call that carries `path`, `auto_ok` or `timeout` -- whatever
they hold -- is refused with `-32602` before a script is read, and the
refusal names them.

Measured on Windows, against the binary of the tree: a `run` of a script
that shows a `MsgBox` is answered in 0 ms and the text of the box is in the
`output` of the report; a call that sends `auto_ok: false` is refused
before the script is read; a connection whose first line is not the token
of the server is refused, and the request that follows it is never
answered. The backends of the other machines ask the same getter of the
tree (`ahk::dialogs::the_dialogs_answer_themselves`), and the macOS arm of
the backend was changed to ask it instead of reading the variable of the
environment: that arm is not compiled and not measured here -- there is no
Mac in this laboratory.

The `surface` tool takes the name of one name of the dialect, and answers
where that name stands: `value`, `refusal` or `pending`, with the reason of
the two last ones and the probe of the name when there is one. The name is
matched the way AutoHotkey matches a name -- without regard to the case --
and a name that carries the class of a method in front of it finds the
method: `Array.Push` is the `Push` of the class `Array`.

**The limit of the posture:** the `run` tool answers the dialogs, and the tree
side of the `diff` answers them as well. The `v1` tool does not: it runs the
binary of the reference, and the box of the reference opens a window of the
machine and waits for it. A script that shows a box and is measured with the
`v1` side waits for a person.

Every tool has its own schema, and the schema says what the tool wants: the
`surface` asks for no source at all, and a client that validates the arguments
of a call against the schema of the tool does not send one.

## How scripts are loaded (`ahk_cli::load`)

The MCP loads a script with the same code as the runner -- the load lives in
`ahk_cli::load` -- and the two answer the same question the same way. The
load is:

1. the includes of the script are put in place of the lines that ask for
   them, and they are looked for beside the file of the script;
2. the dialect is the one the client named, or the one the script names in
   its `#Requires`, or the v2 of the tree;
3. the modules that the script imports are found and read, and their names
   are registered, so that `Mod.Func` is a function of a module and not a
   method of an object;
4. the library of a function that the script calls and does not define is
   included, the way the v1 includes it;
5. the script is parsed.

A script that asks for a library that is not there does not load, and the
answer says so with the words of the official and the line of the directive.

The run of a script goes on a thread with a stack of its own, the way the run
of the runner goes: the frames of the tree are heavier than the ones of v2,
and a script that recurses needs a stack that the recursion rail fits in. A
script that overflows the stack of the server would take the server with it.

## Example tool call & response

A `tools/call` of `check` on a script that does not load:

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call",
 "params":{"name":"check","arguments":{"source":"x := (1 +"}}}
```

answers with the load error, the line and the column:

```json
{"ok":false,"error":"Missing \")\"\n     Specifically: x := (1 +","line":1,"column":1,"dialect":"v2"}
```

So a client can point at the exact place a script fails, the way the runner's
report does, and iterate on the fix without running a shell.

The answer of a tool is the text of it, and the same answer as data:

```json
{"content":[{"type":"text","text":"{\"ok\":false,\"error\":\"...\"}"}],
 "structuredContent":{"ok":false,"error":"..."},
 "isError":false}
```

The text is what the model reads, and the structured content is what the
client reads: an editor that shows the line of a refusal does not have to
read the text and parse it.

## Reference comparison (`v1` & `diff`)

The tree answers a script one way and the AutoHotkey v1 another, and the
difference is the bug to find. The tools `v1` and `diff` run the same script
under the two and give the two answers side by side, so a client finds the
difference without a shell and without the window of the v1.

The binary of the v1 is the one of the install of the v1.1.37.02:

```text
C:\Program Files\AutoHotkey\v1.1.37.02\AutoHotkeyU64.exe
```

The path comes from the variable `AHK_V1` when it is there, and this is the
place of the install when it is not. The script is written in a temporary
file with the directive `#ErrorStdOut` in front of it, so the errors of the
v1 go to the output of the process and not to a dialog of the machine that
waits for a mouse that nobody moves. The run has ten seconds; a v1 that is
still running when the time is over is killed, and the answer says `hung`.

The v1 runs a copy of the script, and the includes of the file are not beside
the copy: the tree resolves them, and the v1 gets the same script the tree
answered. The two sides of a `diff` are therefore the same script, and a
difference between them is a difference of the two implementations and not of
the harness.

The `v1` tool answers with the whole output, the errors alone (the lines
that carry the `==>` of the v1, with the line of the script in them), the
code of the end and whether the v1 hung. The `diff` tool answers with the
error of the tree and the error of the v1, side by side:

```json
{"tree":{"error":"This global variable has not been assigned a value.","line":1,"dialect":"v2"},
 "v1":{"error":"probe.ahk (1) : ==> Call to nonexistent function.","dialect":"v1","code":2,"hung":false}}
```

A client that reports the two answers one under the other shows the
difference that a client of the tree alone cannot see.

## JSON-RPC methods & error codes

`initialize`, `tools/list`, `tools/call`, `prompts/list`, `prompts/get`,
`resources/list`, `resources/read`, and `ping`. A notification (no `id`) gets no
answer; a method nobody implements gets a JSON-RPC error.

| Code | When |
|---|---|
| `-32700` | the line is not JSON |
| `-32600` | the line is JSON and it is not a request: it is not an object, or it has no method |
| `-32601` | the method is not one this server implements |
| `-32602` | the call has no name, or an argument that cannot be used: a dialect the tree does not speak, a call without a `source`, an `args` that is not an array of strings, or one of the three parameters that were taken away (`path`, `auto_ok`, `timeout`) |

A tool nobody implements is not a protocol error: the request was well
formed, and the answer of the tool says which tool is missing, with
`isError` set.

The version of the protocol is negotiated: the client names the version it
wants in the `initialize`, and the server answers with the same one when it
speaks it -- `2025-06-18`, `2025-03-26` and `2024-11-05` -- and with its own
otherwise. The `initialize` carries the instructions of the server, so that a
client knows what the tools are for.

The server keeps no state between requests, with one exception that the tree
itself has: the modules of a script live in a registry of the process, and
the server takes its turn for the load of a script and for the run of it, so
that two calls at the same time do not see the modules of each other.

## Tracing, DBGp debugging, and `AHK_REFERENCE_MCP`

- **`h1` and `h2` dialects**: both `check`, `run`, `surface`, and `diff` accept `dialect: "h1"` and `"h2"` alongside `v1`, `v2`, `v2.1`, `ks`, and `ks20`.
- **Per-run structured tracing (`trace` and `trace_capacity`)**: passing `"trace": true` (and optional `"trace_capacity": 65536`) to MCP `run` activates an in-memory trace recorder with zero cost when omitted. The report includes `"trace"` (`line`, `call_enter`, `call_leave`, `throw`, and `win32` events for `DllCall` with `api`, `args`, `ret`, `lastError`, `durationUs`) and `"profile"` (`hotspots` and inclusive `callHotspots`).
- **Native DBGp client (`--debug=<host>:<port>` / `/Debug=<host>:<port>`)**: running `ahk.exe --debug=127.0.0.1:<port> script.ahk` connects back to a DBGp IDE/server (including [`danalec/ahk-mcp`](https://github.com/danalec/ahk-mcp) via `ahk-mcp.exe`), pauses before line 1, and supports `breakpoint_set`/`remove`/`update`/`list` (line and exception), `run`, `step_into`, `step_over`, `step_out`, async `break`, `stop`, `detach`, `stack_get`, `context_get`, `property_get`, and `property_set` while printing script console stdout.
- **Peer delegation via `AHK_REFERENCE_MCP`**: setting `AHK_REFERENCE_MCP` to the path of `ahk-mcp.exe` delegates `v1` and `diff` reference execution over stdio MCP (`initialize` -> `tools/call` `run`). This routes external GPL-2.0 reference binaries (`v1`, `v2`, `v2.1`, `h1`/`h-v1`, `h2`/`h-v2`) through `ahk-mcp.exe`'s isolated Win32 desktop and IAT dialog shield instead of spawning modal dialogs on the interactive desktop, while preserving the Apache-2.0 clean-room boundary between `ahk`, `ahk-mcp`, and user-supplied upstream runtimes.

## Companion project: [`ahk-mcp`](https://github.com/danalec/ahk-mcp)

Need to instrument, profile, or compare against **unmodified upstream AutoHotkey** (`v1.1`, `v2.0`, `v2.1-alpha`, `AutoHotkey_H v1/v2`, x64/x86)? The companion project **[`danalec/ahk-mcp`](https://github.com/danalec/ahk-mcp)** (Apache-2.0, zero bundled AutoHotkey source or binaries) adds deep Windows runtime instrumentation alongside Rust `ahk`:

- **Zero-popup & memory-only GUI debugging** (`gui_render`) for unmodified upstream AutoHotkey executables alongside Rust `ahk`.
- **Deep live instrumentation** — interactive DBGp debugging (`eval`, `call`, conditional/hit-count breakpoints, live attach), inline prologue flight recorder & QPC profiler, Win32/COM/`DllCall` boundary tracing, `DR0`–`DR3` hardware watchpoints, VEH crash telemetry, `key_history`/hook virtualization (`block_hooks`, `toggle_hooks`, `reclaim_hooks`, `KeyManager.ahk`), and optional floating VST-Patchbay monitor (`ahk-mcp-monitor.exe`).
- **Context-efficient aggregation & Security 3-Lite** — `--tool-profile compact` (9 core tools out of 46 built-ins + BM25 `tool_search`/`tool_call`), `ArtifactStore` (`artifact_query`), parallel DAG orchestration (`pipeline_run`), and elastic RAM Job/Low-Integrity sandboxing.
- **Dual-server differential parity** — connect `ahk --mcp` to `ahk-mcp` via `AHK_REFERENCE_MCP` (or aggregate `ahk --mcp` inside `ahk-mcp`) to run scripts side-by-side through `diff` and validate parity against official upstream runtimes.

## Security 3-Lite controls, `ArtifactStore`, `prompts` & `resources`

- **`#Include` confinement (`includes.rs`)**: `mcp.rs` locks the process-wide `IncludePolicy` once at startup (default `ConfineTo(cwd)`). Controlled via:
  - `AHK_MCP_NO_INCLUDE=1` (`DenyAll`)
  - `AHK_MCP_INCLUDE_ROOT=<dir>` (`ConfineTo(<dir>)`)
  - `AHK_MCP_ALLOW_ANY_INCLUDE=1` (`AllowAll`)
- **Elastic RAM & subprocess isolation (`sandbox.rs`)**:
  - `AHK_MCP_MEM_LIMIT`: `auto` (70% available physical RAM with 4 GiB headroom and 2 GiB floor / 80% total physical cap), `<N>%`, `<N>[K|M|G]`, or `unlimited`/`none`/`off`/`0`.
  - `AHK_MCP_ISOLATE=1`: executes MCP `run` inside a fresh child `current_exe() --mcp` with stripped secret env vars (`is_sensitive_env_name`) and, on Windows, an isolated Win32 desktop + Job Object (`DEFAULT_ACTIVE_PROCESS_LIMIT = 32`, UI restrictions, elastic RAM limit).
- **Bounded JSON-RPC frames & `ArtifactStore` spilling**:
  - `read_line_bounded` caps incoming MCP stdio/TCP lines at `AHK_MCP_MAX_LINE_BYTES` (default `DEFAULT_MAX_LINE_BYTES` = 16 MiB).
  - Tool outputs from `check`, `run`, `surface`, `v1`, and `diff` exceeding `AHK_MCP_MAX_INLINE_BYTES` (default 16 KiB) are pretty-formatted and spilled automatically into an in-memory LRU `ArtifactStore` (`AHK_MCP_MAX_ARTIFACT_BYTES`, default 32 MiB; set `AHK_MCP_NO_SPILL=1` to disable) returning `{spilled: true, artifactId: "art-XXXX", preview, ...}`. Callers navigate spilled outputs with `artifact_query(id, mode="stats"|"slice"|"search")` or opt in to larger inline payloads up to 256 KiB via `inline: true`.
- **MCP `prompts` & `resources`**:
  - `prompts/list` / `prompts/get`: `debug-script` (`symptom`, `dialect?`), `check-parity` (`feature`, `dialect?`), and `port-v1-to-v2` (`goal`, `source?`).
  - `resources/list` / `resources/read`: `ahk://guide/optimal-usage` (`text/markdown` playbook) and `ahk://security/policy` (`application/json` reporting active `#Include` confinement, dialog/GUI posture, timeout, isolation mode, and frame/inline/artifact limits).
- **Hardened `--serve` TCP mode & authentication (`serve.rs`)**:
  - Refuses to start without a token. Reads the secret from `AHK_MCP_TOKEN` or `AHK_MCP_TOKEN_FILE` (`AHK_MCP_TOKEN_FILE` is preferred to keep secrets out of env/CLI), and calls `std::env::remove_var("AHK_MCP_TOKEN")` at startup before spawning listener/script threads so executed AHK scripts cannot read it via `EnvGet`.
  - Refuses non-loopback bind addresses unless `AHK_MCP_ALLOW_REMOTE=1` (loopback allows `127.0.0.1`, `::1`, `localhost`).
  - **First-line token handshake**: before any JSON-RPC `initialize` or `tools/call` message, the client must send a single line `{"token":"<secret>"}` (5 s read timeout, 64 KiB max handshake line). The server compares using constant-time bytewise XOR (`the_token_is_the_one`):
    - On match: replies `{"ok":true}` and clears the handshake timeout for MCP JSON-RPC traffic.
    - On mismatch: sleeps 250 ms (`backoff`), replies `{"ok":false,"error":"the token of the connection is not the token of the server"}`, and closes the socket.
  - **Transport note**: `--serve` speaks plain newline-delimited JSON-RPC over TCP (no built-in TLS); when binding remotely with `AHK_MCP_ALLOW_REMOTE=1`, wrap traffic in an SSH tunnel, WireGuard, or Tailscale.

## Memory-only GUI & zero-popup debugging (`--headless-gui`, `--render-gui`)

- **Default in `--mcp` and `--debug`**:
  - Under `--debug=<host>:<port>`, Rust `ahk` defaults to `TheGuiRender::MemoryOnly` (`AHK_HEADLESS_GUI=1` unless `--render-gui` is passed) and never displays native error popups (`the_gui_error` is suppressed when debugging, when `/ErrorStdOut` is active, or when dialogs/GUIs are headless).
  - Under `--mcp`, `mcp.rs` wraps every `run` with `TheFlagOfGuiRender::headless(...)` (memory-only by default; set `AHK_MCP_RENDER_GUI=1` to render on screen).
- **CLI overrides & `ahk-box` behavior**:
  - `--headless-gui` / `AHK_HEADLESS_GUI=1`: keeps `Gui`, `controls`, and `ToolTip` state in memory and skips `ShowWindow` / `SetWindowPos(..., SWP_SHOWWINDOW)` calls in `ahk-box`. Reading/mutating control values (`ctrl.Value`, `ControlGetText`, etc.) continues to work without flashing windows.
  - `--render-gui`: explicitly renders GUIs even during a `--debug` session.
  - When `the_dialogs_answer_themselves()` is active (`--auto-ok` / `--mcp`), `MsgBox`, `InputBox`, and `FileSelect` return immediately in memory without creating dialog windows.

