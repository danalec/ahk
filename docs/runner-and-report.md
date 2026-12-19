# The runner, and the report

`ahk` is the CLI runner that parses, checks, compiles, and executes AutoHotkey scripts across every dialect (`v2`, `v1`, `v2.1`, `ks`, `ks20`, `h1`, and `h2`). You can pass a `.ahk` file path or stream source on standard input — either way, `ahk` runs against the desktop backend (or in-memory `--headless-gui`) and prints a single structured JSON report on standard output.

This guide covers the runner itself: CLI flags, stdin/stdout contracts, the JSON report schema, `#Include` resolution, the pid file, guard rails, timeouts, and `--surface` checks. For the language guide see [language-guide.md](language-guide.md); for built-in names see [ahk-v2-reference.md](ahk-v2-reference.md) and [ahk-v1-reference.md](ahk-v1-reference.md); for the host layer see [the desktop backend](design/desktop-backend.md); and for AI-agent integration see [mcp.md](mcp.md).

- [The command](#the-command)
- [The flags](#the-flags)
- [Standard input and standard output](#standard-input-and-standard-output)
- [The report](#the-report)
- [A step, and an error](#a-step-and-an-error)
- [The notes](#the-notes)
- [The exit codes](#the-exit-codes)
- [The surface command](#the-surface-command)
- [The includes](#the-includes)
- [The pid file and the emergency stop](#the-pid-file-and-the-emergency-stop)
- [The guard rails](#the-guard-rails)
- [The timeout](#the-timeout)
- [The run that stays alive](#the-run-that-stays-alive)

## The command

Pass a script file path or pipe source code on standard input:

```sh
echo 'MsgBox "hello from the box"' | ahk
ahk script.ahk arg1 arg2
```

On Windows, a local debug build lives at `target\debug\ahk.exe`:

```pwsh
'MsgBox "hello from the box"' | target\debug\ahk.exe
```

The report of that run is one line of JSON:

```json
{"elapsed_ms":0,"error":null,"error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":true,"output":["hello from the box"],"steps":[{"detail":"hello from the box","elapsed_ms":0,"line":1,"ok":true,"op":"MsgBox"}],"variables":{"a_linenumber":1},"warnings":[]}
```

The keys of the object come out in alphabetical order — `elapsed_ms`, `error`, `error_line`, `exit_code`, `notes`, `ok`, `output`, `steps`, `variables`, `warnings` — so tools should read fields by key name rather than key position.

## The flags

Runner flags must come **before** the script path (order among flags does not matter, and `--` or a script path ends flag parsing). Space-separated option forms (`--dialect v1`, `--timeout 30`, `-o out.exe`, `--theme dark`, `--mcp-config claude`) work alongside `=` forms. Everything **after** the script path belongs to the script via `A_Args` and is never interpreted as a runner flag: `ahk probe.ahk --auto-ok` passes `--auto-ok` to `probe.ahk` in `A_Args`, whereas `ahk --auto-ok probe.ahk` auto-answers dialogs in the runner. Unknown flags are rejected with exit code `2` only when required flag values are invalid (such as `--dialect=`, `--out` without `--compile`, or unsupported `/CP<n>`).

| Flag | What it does |
| --- | --- |
| `--dialect=v1\|v2\|v2.1\|ks\|ks20\|h1\|h2` | Select the AutoHotkey dialect (`v2` / `v2.0.34` by default; overrides `#Requires` inside the script; also accepts `--dialect <name>`). |
| `--timeout=N` | Max runtime in seconds (decimal; `60` by default for stdin, `0` / unlimited for file scripts). `0` removes the time budget. |
| `--wait` | Keep the process alive after top-level statements finish, as if the script called `Persistent`. |
| `--auto-ok` | Auto-answer dialogs in memory (`MsgBox` answers `"OK"`, `InputBox` returns its default text, `FileSelect` returns empty) so no window blocks waiting for a click. Dialog text is still recorded in `output` and `dialogs`. |
| `--headless-gui` | Keep `Gui` windows, controls, and `ToolTip`s in memory (`MemoryOnly`) without showing native windows or modal error popups (also selectable via `AHK_HEADLESS_GUI=1`; default under `--mcp` and `--debug`). |
| `--render-gui` | Render `Gui` windows and `ToolTip`s normally during a `--debug` session (overrides `--headless-gui` and `AHK_HEADLESS_GUI`). |
| `--check` / `/Validate` (`/v`) | Parse and resolve `#Requires` / `#Include` without executing the script. |
| `--compile` | Bundle the runner and the script (with `#Include`s, resolved dialect, and modules) into a standalone executable (`script.exe` on Windows, `script.bin` for extensionless Unix scripts). |
| `-o PATH` / `--out=PATH` | Set a custom output executable path for `--compile` (refused if passed without `--compile`). |
| `*` / `--` | Read the script explicitly from standard input (`*`), or mark the end of runner flags before the script path (`--`). |
| `/restart` (`/r`), `/force` (`/f`), `/CP65001`, `/ErrorStdOut[=UTF-8]` | Standard AutoHotkey switches accepted (`#SingleInstance` / restart semantics, UTF-8 code page, and plain error routing). |
| `--spy` | Launch the Apache-2.0 Window Spy (`--gui`, `--text`, `--once [--json]`, `--theme=auto\|dark\|light`, `--events`): standalone UIA inspector (`tools/spy.ahk`) on Windows and GTK/X11/Wayland + AT-SPI2 GUI on Linux when available, or text streaming. |
| `--debug[=addr]` | Connect as a clean-room DBGp client to `host:port` (`127.0.0.1:9000` by default; alias `/Debug[=addr]`). |
| `--trace[=PATH]` | Capture structured execution trace (head+tail ring + diagnostics summary) and optionally write trace JSON to `PATH`. |
| `--trace-cap=N` | Maximum trace events retained (default `65536`; implies `--trace`). |
| `--trace-head=N` | Startup events pinned before tail ring rotation (default `cap/4`; implies `--trace`). |
| `--trace-filter=SPEC` | Event mask (`all`, `line`, `call`, `dll`, `timer`, `gui`, `throw`, `err`, `-line`; implies `--trace`). |
| `--mcp` | Run the built-in MCP server over JSON-RPC 2.0 stdio (`check`, `run`, `surface`, `v1`, `diff`, `artifact_query`, plus `prompts` & `resources`). See [mcp.md](mcp.md). |
| `--mcp-config[=client]` | Print a ready-to-paste MCP config snippet (`claude`, `cursor`, `antigravity`, `vscode`, `codex`, `json`, `toml`, or `all`; add `--json` for raw JSON). |
| `--serve[=addr]` | Serve the MCP protocol over TCP (`127.0.0.1:7739` by default). Requires `AHK_MCP_TOKEN` or `AHK_MCP_TOKEN_FILE` and a constant-time first-line token handshake. |
| `--surface` | Print the built-in surface table for the active `--dialect` instead of running a script. |
| `--json` | With `--surface` or `--mcp-config`, print structured JSON instead of text/snippets. |
| `--behavior` | With `--surface`, run per-name probes (`--behaviour` alias accepted) and report behavioral status alongside state. |
| `--associate` / `--unassociate` | Register or remove the `.ahk` file association on Windows. |
| `--install-gnome-bridge` | Install the optional GNOME Shell Wayland D-Bus bridge extension (Linux only). |
| `--help` / `-h` | Print CLI usage and exit `0`. |

**The dialogs answer themselves in the runtime.** The flag of the runner is
the force of the process -- the variable `AHK_MSGBOX_OK` of the environment
-- and the MCP server answers the dialogs by itself: the posture of the
machine is the server's (`AHK_MCP_DIALOGS`), and no call can turn it. The
check is in the runtime and not in the backend of the machine, so one flag
reaches every desktop of every host, and the v1 command (`MsgBox, hello`)
and the v2 call (`MsgBox "hello"`) are the same builtin.

**What is not there under the flag.** The box is not shown, so there is no
wait, and the announcement of the dialog does not happen: that announcement
is the message that lets a handler of `OnMessage` run while the box waits,
and a script that themes its box with a handler sees nothing in a run that
answers itself.

`--dialect=` is matched case-insensitively (`--dialect=V1` selects `v1`). Any value outside `v1`, `v2`, `v2.1`, `ks`, `ks20`, `h1`, and `h2` is printed to standard error and exits `2` before reading a script:

```
the dialect whatever is not one this tree speaks: the tree speaks v1, v2, v2.1, ks, ks20, h1 and h2.
```

`--surface` is answered before the script is read, so a run that asks for
the surface does not wait for a script that is not coming. `--json` is
only read when `--surface` is there; on its own it does nothing.

**The compiled script.** `--compile` writes an executable that is the
runner with a compiled payload at the end (carrying the resolved source,
dialect, and embedded modules plus a footer marker). On Unix, extensionless
scripts default to `<script>.bin` so `--compile` never overwrites the source
script; pass `-o PATH` or `--out=PATH` to choose a custom output location.
On startup, the compiled runner reads the payload in-memory and resolves
`A_ScriptDir` from the running executable path:

```
ahk --compile script.ahk
ahk --compile -o my-tool.exe script.ahk
script.exe
```

**The window spy.** `--spy` prefers the standalone Apache-2.0 Window Spy GUI (Windows UIA inspector `tools/spy.ahk` + non-blocking Event Log on Windows; GTK + X11/Wayland + AT-SPI2 on Linux) when a desktop display is available, and falls back to `--text` streaming (one line per change: pointer coordinates, window title/class, and held keys) or single-shot JSON via `--spy --once --json`:

```
967,1883 FolderView [SysListView32] |
```

When invoked with `"trace": true` (and optional `"trace_capacity"`) through `ahk --mcp` `run`, the JSON report also carries `"trace"` (`line`, `call_enter`, `call_leave`, `throw`, and `win32` events for `DllCall`) and `"profile"` (`hotspots` and `callHotspots`).

## Standard input and standard output

Three things come out of the runner, and they go to three places.

| Stream | What goes there |
| --- | --- |
| Standard input | The source of the script, in UTF-8. |
| Standard output | The report, as one line of JSON. With `--surface`, the surface of the dialect instead. |
| Standard error | The reason of a run whose script cannot be read, and the reason of a dialect the tree does not speak. |

The report is JSON on standard output in every case but one: when the
source cannot be read from standard input at all, the runner writes
`cannot read the script: <reason>` on standard error and exits 2 without
a report. Everything else -- a script that does not parse, a script that
fails, a script that trips a guard rail -- has a report.

A parse error leaves a report that is not the report of a run. It has
`ok`, `error`, `error_line`, `column`, `steps`, `output` and `notes`, and
it has none of `elapsed_ms`, `exit_code`, `variables` or `warnings`,
because no runtime was made.

```sh
echo 'MsgBox "unterminated' | ahk
```

```json
{"column":8,"error":"Missing \"\"\"\n     Specifically: MsgBox \"unterminated","error_line":1,"notes":[],"ok":false,"output":[],"steps":[]}
```

An include that cannot be resolved leaves the same reduced report, with
the `error_line` of the directive that asked for it: the failure happens
before the script has a run, and the official names the same line.

## The report

The report of a run is an object with these fields.

| Field | Type | What it is |
| --- | --- | --- |
| `ok` | boolean | Whether the script finished without a failure. |
| `steps` | array of step | What every completed statement did, in order. |
| `output` | array of string | What the script wrote to its output -- the text of every `MsgBox`, and the write of `FileAppend` to `*`. |
| `console` | string | The text that the script wrote to the console of the machine. The console of the official is a text, and the writes of it are appended to that text: the `FileAppend("a`n", "*")` and the `FileAppend("b", "*")` leave the `a\nb` there, and the line break of the first write is not a blank line between them. The `output` above is the list of the writes, and this is the console. |
| `warnings` | array of warning | The warnings of the script: `{"line": N, "message": "..."}`. |
| `notes` | array of string | The places where the machine was not what the script assumed. |
| `error` | string or null | The message of the failure that stopped the script. |
| `error_line` | number or null | The line of that failure. |
| `exit_code` | number or null | The code that `ExitApp` asked for. |
| `elapsed_ms` | number | How long the run took, in milliseconds. |
| `variables` | object | The variables of the script at the end, by name, in the lower case. |
| `dialogs` | array of dialog | The boxes that answered themselves, in the order they came: `{"line": N, "options": N, "buttons": ["..."], "icon": N, "default": N, "timeout": N or null, "answer": "...", "title": "...", "text": "..."}`. |
| `threads` | array of thread | The threads the script made, in the order they were made; empty for a run that made none. The main thread is not in it. |

A report of a run that failed, with the step that ran before the failure:

```pwsh
@'
MsgBox "one"
c := PixelGetColor(10, 10)
MsgBox "two"
'@ | target\debug\ahk.exe
```

```json
{"elapsed_ms":62,"error":"grim failed: sh: line 0: grim: not found\n","error_line":2,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":["one"],"steps":[{"detail":"one","elapsed_ms":0,"line":1,"ok":true,"op":"MsgBox"}],"variables":{"a_linenumber":2},"warnings":[]}
```

The third statement never ran, so it has neither a step nor a place in
`output`: `output` is `["one"]` and not `["one", "two"]`.

### `exit_code` is not the exit code of the process

`exit_code` is the number the script asked `ExitApp` for. The runner
still exits 0 when the script finished, whatever the number was.

```pwsh
'ExitApp 3' | target\debug\ahk.exe
```

```json
{"elapsed_ms":0,"error":null,"error_line":null,"exit_code":3,"notes":["no uid on this platform; the session environment is unknown"],"ok":true,"output":[],"steps":[],"variables":{"a_linenumber":1},"warnings":[]}
```

The exit code of the process is 0. A client that wants the number the
script asked for reads `exit_code`, and one that wants to know whether
the run was good reads `ok`.

### `variables`

Every variable of the script that has a value at the end, with its name
in the lower case. The built-in variable `A_LineNumber` is there in
almost every run, because the runtime keeps it as its own name.

The value is written the way the dialect writes it: a number as a
number, a text as a string, and an object as its serialised shape. A
variable that holds an object of the script is not a flat name and value,
so the report of a script that makes objects is deeper than the report
of a script that does not.

### `dialogs`

A box that answers itself opens no window, and the report says what it
would have shown: the `line`, the `options` (the `uType` of the box of the
machine), the `buttons` of the set, the `icon`, the `default` button, the
`timeout` the box waits for a person (`null` when it has none), the `title`,
the `text`, and the `answer` -- the button the box pressed. The text of the
box still goes to the `output` of the script, as it always did.

The button is the one of a click that `AHK_MSGBOX_ANSWER` names: the names
of the tree (`OK`, `Cancel`, `Yes`, `No`, `Abort`, `Retry`, `Ignore`,
`TryAgain`, `Continue`, `Timeout`) and the `ID` names of the builds of the
hub (`IDOK` and the others), without regard to the case, and a name that is
not a button of the set is not a click. Nobody clicking a box that has a
time is the `Timeout` -- that is what the machine does when the time runs
out -- and a box that has no time answers the button it would have focused,
which is the default button of the options.

### `threads` -- the report of a run with threads (the decision D4)

A run that makes threads has more than one script in it, and the decision
D4 of [the plan of the AHK_H](dialects/ahk-h-dialect.md) says whose report the
runner writes: **the report of a run with threads is the report of the main
thread, plus a `threads` array.**

The fields of the report do not change. `ok`, `steps`, `output`, `console`,
`warnings`, `notes`, `error`, `error_line`, `exit_code`, `elapsed_ms`,
`variables` and `dialogs` are the ones of the thread the script runs on --
the main thread -- exactly as they are. The `threads` array carries what
the other threads did, one object per thread the script made, in the order
the threads were made:

| Field | Type | What it is |
| --- | --- | --- |
| `id` | number | The number that names the thread. The main thread is 0 and is not in the array; the threads the script made count from 1. |
| `title` | string | The title the thread was given, and the default title when none was given. |
| `alive` | boolean | Whether the thread still runs when the run ends. |
| `output` | array of string | What that thread wrote to its output, in order. |
| `error` | string or null | The message of the failure that stopped that thread, and `null` when it did not fail. |

The steps, the variables and the notes of a thread are **not** in the
array: the five fields above are what a client needs to know what each
thread did, and the report of a run stays the report of one script. A
thread that failed does not make the run fail: the failure of the main
thread is the `ok` of the report, and the failure of another thread is the
`error` of its object.

**The runner writes the field in every report, and a script that makes no
thread writes the empty array.** A script of the tree does make a thread now:
`AhkThread` under the h1 and `NewThread` under the h2 start a thread of the
machine in the process of the run, with its own globals, its own `A_Args`, its
own title and its own settings, and the object the fork hands over controls it
(the section H5 of [the plan](dialects/ahk-h-dialect.md)). The `alive` field is read
before the threads are asked to stop, the `output` is what the thread wrote, and
the `id` counts from 1 in the run. No ask, no start and no wait at the end of a
run can hang: the runner gives each of them 5 s, 5 s and 2 s and goes on or
refuses. `"threads":[]` is the shape of a run that made no thread.

## A step, and an error

Every statement that *completes* produces one step. A statement that
fails does not: it stops the script and is reported once, in `error` and
`error_line`.

That is the rule a client has to know: **the failure is not in `steps`.**
Every step that is in the array has `ok: true`, because a step that would
have had `ok: false` was never pushed. A client that looks for the
failure in the array will not find it.

A step is an object with five fields.

| Field | Type | What it is |
| --- | --- | --- |
| `line` | number | The line of the script the statement is on. |
| `op` | string | What the statement is: `MsgBox`, `Assign`, `FunctionDef`, `Sleep`, `DllCall`. |
| `detail` | string | What the statement did, in the words of the handler that ran it. |
| `ok` | boolean | True. Every step in the array is one that completed. |
| `elapsed_ms` | number | How long the statement took. |

The `detail` of a step is the answer of the handler, and it is a sentence
of the runtime and not a format: `MsgBox "hello"` has the detail
`hello`, an assignment has `x = 5`, and a `Sleep` of 3000 has `3000`.

The `op` of a statement is the kind of the statement and not the name of
the function it calls, so a line that defines a function has the `op`
`FunctionDef` and a line that calls one has the `op` of the call.

A failure that happens outside a statement -- a `Goto` to a label that is
not there, a hotkey whose registration the machine refused -- still has
its `error_line`. The registration of a hotkey that the machine cannot
watch is checked before the first statement runs, so `error_line` is 0
and there are no steps at all:

```pwsh
@'
Hotkey "#j", F
F() {
}
'@ | target\debug\ahk.exe
```

```json
{"elapsed_ms":0,"error":"the hotkeys of this box watch a Linux device; this is not Linux","error_line":0,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[{"detail":"F is defined","elapsed_ms":0,"line":2,"ok":true,"op":"FunctionDef"}],"variables":{"a_linenumber":1},"warnings":[]}
```

**A value that the script throws and nobody catches is the failure of the
run.** The `error` is the text of the thrown value: for an error of the
machine -- `throw Error("boom")` -- it is the message of the error
(`boom`), and for a value that is not an error -- `throw "a text"` -- the
runtime says `Unhandled exception.` and names the value under
`Specifically:`. Measured on the binary of v2.0.19: the
dialog it shows for an uncaught error shows the message of the error, and
the report carries the same text, so a tool that reads the report learns
what the script threw.

## The notes

The notes are the places where the machine was not what the script
assumed: the environment that was found, the device that had to be
waited for, the position that the kernel would not answer for. They are
not failures, and a run with notes can be `ok`.

The runtime writes its own notes as it runs, and the runner adds the
notes of the box at the end: the notes of the runtime come first, and
the notes of the box after them.

On a host that is not Linux the box has one note of its own, and it is
in every report:

```
no uid on this platform; the session environment is unknown
```

That note is the honest answer to "did the runner find the graphical
session of the user": it cannot look, because there is no user id to look
under. A run on the Linux box that had to find the Wayland socket says
which one it found instead:

```
WAYLAND_DISPLAY=wayland-1 (XDG_RUNTIME_DIR=/run/user/1000)
```

A note that the runtime writes is the place where the machine answered
something that is not what it should be. The pointer, for one:

```
the kernel did not say where the pointer is (<reason>); this is the position the runtime put it at
```

The report of a run that asks `MouseGetPos` on a host without `grim`
carries both notes:

```pwsh
'p := MouseGetPos()' | target\debug\ahk.exe
```

```json
{"elapsed_ms":120,"error":null,"error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown","the kernel did not say where the pointer is (grim failed: sh: line 0: grim: not found\n); this is the position the runtime put it at"],"ok":true,"output":[],"steps":[{"detail":"p = ","elapsed_ms":120,"line":1,"ok":true,"op":"Assign"}],"variables":{"a_linenumber":1,"p":""},"warnings":[]}
```

## The exit codes

| Code | When |
| --- | --- |
| 0 | The script finished. `ok` is true in the report. |
| 1 | The script failed. `error` is in the report, and `ok` is false. |
| 2 | The script did not parse, an include could not be resolved, the source could not be read, or the dialect is not one the tree speaks. |

The exit code is 0 for a script that asked `ExitApp 3`: the number the
script asked for is in `exit_code`, and the code of the process says
whether the run was good.

The exit code goes out through the return of `main` and not through a
call that ends the process at once, because the destructor that removes
the pid file has to run. A run that the runtime kills with a signal has
no code of its own and no report.

## The surface command

`--surface` does not run a script: it prints the table of the names of
the dialect, with the state of each one in this tree. "What is missing"
becomes a number and not an opinion.

```sh
ahk --surface
```

The text is a line for every name, and a summary at the end:

```
Any class value
Array class value
BoundFunc class value
Buffer class value
Class class value
...
Abs function value
...
BlockInput command value
CallbackCreate command value
...
ClipboardAll.Size method value
the surface of v2 has 843 entries: 843 answer with a value, 0 are refused, 0 are pending.
```

A line is `name kind state`, and a name that is not answered with a
value carries the reason after it. A method carries the class of it, and
the kind of a name is `command`, `function`, `variable`, `method`,
`class` or `directive`.

The three states are:

| State | What it means |
| --- | --- |
| `value` | The tree answers the name with a value. |
| `refusal: <reason>` | The tree carries the name and refuses it, with the reason of the handler. |
| `pending: <reason>` | The tree does not carry the name at all. The pending table says why. |

**The state is not the behaviour.** A name can answer with a value and its
call can still fail -- the audit of the dialect found ten such names, the
`RegExMatch` that cannot write its output variables and the `Sort` that
refuses its options among them. `--behavior` runs a probe of the names that
have one and prints the answer of the call beside the state:

```sh
ahk --surface --behavior
```

```
Format function value	behaviour=value
RegExMatch function value	behaviour=error: the matches of the pattern are not carried into a variable yet.
Sort function value	behaviour=error: the options of the sort are not carried yet.
```

The probe is a small script of the dialect that calls the name the way a
script does, run against a desktop that does nothing. A name whose probe is
not written yet carries no `behaviour=`, and the table of the probes is
`crates/ahk/src/behavior.rs`. The JSON of `--json --behavior` carries the
same answer in a `behavior` member of the row. A class-qualified name is
probed under its class: `Array.Length` and `File.Length` are two probes.

Of the 190 refusals of the v2, 169 are one reason --
`this is a name of Windows, and this desktop is not Windows.` -- and the
rest are the names a runtime that is a script and not a desktop cannot
answer: the registry, the tray icon, the window of the script, the
listing of the variables.

```pwsh
target\debug\ahk.exe --surface --json
```

The JSON is for the CI, and it carries the numbers of the summary and
the state of every name:

```json
{"dialect":"v2","total":843,"values":843,"refusals":0,"pending":0,"entries":[{"kind":"class","name":"Any","state":"value"},{"kind":"function","name":"Abs","state":"value"},{"class":"Map","kind":"method","name":"Clear","state":"value"},{"kind":"command","name":"ControlSendText","reason":"this is a name of Windows, and this desktop is not Windows.","state":"refusal"}]}
```

(The `entries` array above is cut to four of its 843 members, and the
four are not adjacent in the real output.)

A row of the JSON is an object with `name`, `kind` and `state`, with
`class` when the name is a method, and with `reason` when the state is
`refusal` or `pending`.

The v1 has a surface of its own:

```pwsh
target\debug\ahk.exe --surface --json --dialect=v1
```

```json
{"dialect":"v1","total":474,"values":474,"refusals":0,"pending":0,"entries":[...]}
```

Neither dialect has a pending name: both tables are empty, and the whole
surface of each one is carried. [v2-capability-report.md](v2-capability-report.md) groups the
same numbers by the area a name belongs to, and [ahk-v2-reference.md](ahk-v2-reference.md) and
[ahk-v1-reference.md](ahk-v1-reference.md) list the names themselves.

## The includes

`#Include` is resolved by the runner and not by the language: the language
crate does no I/O, and the runner is the one that has a disk to read from.
Before the script is parsed, every directive that asks for a file is
replaced by the text of the file it names.

- **The directives are the ones of the lexer, and not the lines that begin
  with a hash.** An `#Include` that is inside a comment is not a directive
  at all: the script that has one loads, and the file is not read.
- **The path is relative to the file that asks for it,** and not to the
  working directory of the run. An include inside an included file is
  resolved from the folder of that file.
- **The `..` of a path is resolved by the text of the path.** The common
  idiom `#Include %A_LineFile%\..\Other.ahk` names the folder that holds the
  file that asks for it, even though `A_LineFile` is a file: Windows
  resolves the `..` that way, and the tree resolves the components of the
  path itself, so the idiom works on every host. The backslash of the
  script is a separator on every host too.
- **The path may be between double quotes or be the rest of the line.**
  `#Include "lib.ahk"` and `#Include lib.ahk` are the same line.
- **An include that is already in the tree is not put in twice.** The
  second time the file is read it is skipped. The path is canonicalised
  before it is compared, so two spellings of the same file are one file.
- **`#IncludeAgain` puts the file in every time it is asked for,** even
  when the file is already in the tree. That is the difference between the
  two lines, and the two are matched by their whole name: `#Include` is a
  prefix of `#IncludeAgain` and it is not the same line.
- **The nesting of the includes is bounded.** A file that includes itself,
  or a group of files that include one another, is refused with the reason
  rather than making the runner recurse until the stack is gone.
- **A line that is not an include is copied as it is,** with its own line
  ending. The lines of the script that the report names are the lines of
  the source after the includes went in, so a line inside an included file
  is the line of the included file as it stands in the whole.
- **The directives of the file are not copied:** the line of the include
  is replaced by the text and the `#Include` itself is gone.

A file of two functions, `lib.ahk`:

```ahk
greet(name) {
    return "hello " name
}
```

and a script that includes it:

```ahk
#Include "lib.ahk"
MsgBox greet("world")
```

```json
{"elapsed_ms":0,"error":null,"error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":true,"output":["hello world"],"steps":[{"detail":"greet is defined","elapsed_ms":0,"line":1,"ok":true,"op":"FunctionDef"},{"detail":"hello world","elapsed_ms":0,"line":5,"ok":true,"op":"MsgBox"}],"variables":{"a_linenumber":2},"warnings":[]}
```

The `MsgBox` is on the fifth line: four lines of the included file, and
then the line of the script.

An include that cannot be found is not a run: the report is the reduced
one, and the runner exits 2.

```pwsh
'#Include "nope.ahk"
MsgBox "x"' | target\debug\ahk.exe
```

```json
{"column":0,"error":"#Include file \"nope.ahk\" cannot be opened.","error_line":1,"notes":[],"ok":false,"output":[],"steps":[]}
```

The words of the refusal are the ones of the official, and the line of the
report is the line of the directive that asked for the file. A library that
is not there has its own words: `Script library not found.` and the line of
the directive after it, and the words of the v1 are `Function library not
found.`.

A line of `#Include` with nothing after it is refused before the disk is
touched, with `Parameter #1 required` and the line of the directive after it
(`ERR_PARAM1_REQUIRED` of the upstream); a line whose parameter is empty is
refused with `Parameter #1 invalid.`.

## The pid file and the emergency stop

A script that types forever has to be stoppable from outside, and the
only thing that can stop it is the process. The runner writes its pid to
a file, and a tool that wants to stop the run reads the file and kills
the pid.

The file is written after the script parses and before the first
statement runs, and it is removed when the run ends. Its place is the
first of these that the host has:

| Order | Where the file goes |
| --- | --- |
| 1 | `$XDG_CACHE_HOME/ahk/run.pid` |
| 2 | `$HOME/.cache/ahk/run.pid` |
| 3 | `$USERPROFILE/.cache/ahk/run.pid` |
| 4 | `<the temporary directory>/ahk/run.pid` |

The working directory is never the place, whatever the host has: the file
has to be where the stop looks for it, and the working directory changes
from one call to the next.

The content is the pid and a newline.

Three things about the file are worth knowing.

- **It is written only after the script parses.** A script that does not
  parse leaves no file at all, because no runtime was made.
- **The write is not checked.** A run whose pid file could not be written
  is not stoppable by this route, and the report says nothing about it.
- **The file can be stale.** A process killed by a signal never runs the
  destructor that removes it, and the runner installs no signal handler.
  The file can then hold the pid of a process that is gone, and pids are
  reused. A stop that trusts the file kills whatever took the pid; a stop
  that checks the command line of the pid first, as the lab server's stop
  tool does, reports the stale file and kills nothing.
- **The slot is for one runner.** Two runs on the same host write the
  same file, and the first one to end deletes the second one's file.

The other bounds are `--timeout` and `MAX_STEPS`, and they are below.

## The guard rails

A script that does not finish is stopped, and the stopping is a failure
of the run: `ok` is false, `error` says which bound was hit, and
`error_line` is the line of the statement that tripped it.

| Rail | Limit | The message |
| --- | --- | --- |
| `MAX_STEPS` | 20 000 statements | `the script ran more than 20000 statements` |
| `MAX_DEPTH` | 1 000 nested calls | `Function recursion limit exceeded.` |
| The stack | 128 MB of thread, 64 MB of budget | The depth rail says it first. |
| `Sleep` | 60 000 ms | The pause is clamped; it is not a failure. |
| The timeout | `--timeout=N`, 60 s by default | `the script ran for more than Ns` |

The rails are the constants of `ahk::runtime::Runtime`, and a host that
embeds the runtime can change the stack budget with `with_stack_budget`.
The other numbers are not a setting.

### The steps

`MAX_STEPS` counts the statements that *begin*, so the statement that
would have been the 20 001st is the one reported. A `Loop` without a
count counts each of its turns as a statement, because the body of it may
be empty and the step count is the bound that still moves.

```pwsh
@'
Loop {
  i := 1
}
'@ | target\debug\ahk.exe
```

The run of that script stops with `the script ran more than 20000
statements` on line 2, and the report is 9 999 steps long: the array
stops where the rail stopped the body, because the array is what
completed.

A script that types is not a script that runs away: a thousand
characters are a thousand statements, and a script that clears a field
of a thousand characters is doing its job. The rails are for the runaway,
and the timeout is the bound for the slow one.

### The iterations

The `While` loop of the v1 has **no** iteration guard: the v1 counts three
hundred thousand turns and the tree counts them too. The loop is bounded
by the step count and by the timeout.

**Measured on the binary of AutoHotkey v1.1.37.02**: the
`while count < 300000` of a script counts the three hundred thousand, and
the tree stopped it at a thousand (`the loop ran more than 1000 times`).

```pwsh
'count := 0
while count < 300000
    count := count + 1' | target\debug\ahk.exe
```

```json
{"elapsed_ms":0,"error":null,"error_line":null,"exit_code":null,"notes":[],"ok":true,"output":[],"steps":[],"variables":{"count":300000},"warnings":[]}
```

### The recursion

`MAX_DEPTH` is the nested calls, and the message is the one the release
gives for the same bounding: *"Function recursion limit exceeded."* --
the words of the source of the v2.0.34
(`source/AutoHotkey.cpp:346`, the handler of the stack overflow).

The **place** of the bounding is not the same, and it is worth saying
why. The v2 has no depth counter at all: it stops when the stack of the
thread runs out, and the exception that comes out of it is the one the
message above belongs to. The number of nested calls that reaches is
therefore a property of the build -- of the size of the frame of the
reference and of the stack the thread was given -- and not a number of
the language. Measured, with a script that recurses `F(k)
{ return F(k - 1) }`:

| What | The deepest nesting that answers | The first that fails |
|---|---|---|
| the binary of the v2.0.19 | 1 365 | 1 366 |
| the binary of the v2.0.31 | 1 148 | 1 149 |
| the binary of the v2.0.34 | 1 095 | 1 096 |
| the tree | **999** | 1 000 |

The tree has a counter of its own (`MAX_DEPTH`, 1 000, in
`crates/ahk/src/runtime.rs:1768`), and it stops there -- a little before
the reference does, and with the same words. The rail is deliberate:
the frames of the tree are heavier than the ones of the v2, and a host
with a small stack would run out of it before the depth says so.

```ahk
F(k) {
  return F(k + 1)
}
F(1)
```

```json
{"elapsed_ms":27,"error":"Function recursion limit exceeded.","error_line":2,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[{"detail":"F is defined","elapsed_ms":0,"line":1,"ok":true,"op":"FunctionDef"}],"variables":{"a_linenumber":2},"warnings":[]}
```

The stack is the other bound of a recursion, and it is behind the depth.
The frames of the tree are heavier than the ones of v2 -- about 50 KB of
stack per call in a debug build and about 5 KB in a release build -- so
the runner gives the thread that runs the script 128 MB of stack and
declares a budget of 64 MB. A run whose stack budget is gone stops the
same way the depth stops it, and the report is made instead of the
process dying: before that budget was there, the runner died with a stack
overflow and no report at all.

### The pause

`Sleep` is clamped and not refused: a pause that asks for more than
60 000 ms gets 60 000 ms, and the step says `60000`.

```pwsh
'Sleep 99999' | target\debug\ahk.exe --timeout=120
```

```json
{"elapsed_ms":60000,"error":null,"error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":true,"output":[],"steps":[{"detail":"60000","elapsed_ms":60000,"line":1,"ok":true,"op":"Sleep"}],"variables":{"a_linenumber":1},"warnings":[]}
```

The clamp is in the built-in, so a call and a statement both take it.

## The timeout

`--timeout=N` is how long the script may run, in seconds, as a decimal
number. It is 60 seconds when the flag is not there. A value that is not
a number is not read, and the default is used.

The timeout is checked **before every statement**, and that is the one
thing to know about it:

- **The check is between two statements, so a statement can overshoot
  it.** A `Sleep 3000` under `--timeout=1` runs its three seconds and
  finishes; the check that follows it is the one that would fail.
- **`error_line` is null.** The timeout stops the script between two
  statements, so it knows no line, and the report says so.

A script that runs for longer than the timeout stops when the next
statement begins. This script is a loop that sleeps 50 ms a turn, under a
timeout of one second:

```ahk
i := 0
while true {
  i := i + 1
  Sleep 50
}
```

```pwsh
@'
i := 0
while true {
  i := i + 1
  Sleep 50
}
'@ | target\debug\ahk.exe --timeout=1
```

The nineteen turns that completed are in `steps`, and the twentieth is
not, because the check before it is the one that failed:

```json
{"elapsed_ms":1007,"error":"the script ran for more than 1s","error_line":null,"exit_code":null,"notes":["no uid on this platform; the session environment is unknown"],"ok":false,"output":[],"steps":[{"detail":"i = 0","elapsed_ms":0,"line":1,"ok":true,"op":"Assign"},{"detail":"i = 1","elapsed_ms":0,"line":3,"ok":true,"op":"Assign"},{"detail":"50","elapsed_ms":50,"line":4,"ok":true,"op":"Sleep"}],"variables":{"a_index":21,"a_linenumber":3,"i":20},"warnings":[]}
```

(The `steps` array above is cut to its first three members; the real run
has 41.)

The `elapsed_ms` of the run is 1007 and not 1000: the check happens at the
start of a statement, so the run overshoots the timeout by the statement
it had already started.

The number in the message is the timeout as a number of seconds, with a
fraction when the flag had one: `--timeout=2.5` says `2.5s`.

The timeout is measured by the same clock as `A_TickCount` and as the
`elapsed_ms` of the report. A host that embeds the runtime hands its own
clock in, and the timeout is measured by that one.

## The run that stays alive

A script of this tree ends with its statements, the way a program ends:
the run is one script from its first line to its last. There are two ways
to ask for a run that goes on after them, and they are the two ways of the
reference.

- **The script asks for it.** The `Persistent` of v2.0.34 is the ask:
  the run goes on with the events of the machine -- the timers that are
  due, the events of the COM and the hotkeys that fired -- until the
  script asks to stop (`ExitApp`), until it asks to run again (`Reload`),
  or until the budget of the run is over. The answer of the `Persistent`
  is the value that the script had before the call: the zero of a script
  that never asked, and the one after it. Measured on the binary of
  v2.0.19, it answers the Integer **0**.
- **The runner asks for it.** The `--wait` flag makes the run a resident
  one, and the rails of the tree stop stopping it.

The wait between the events is the wait of the machine: the desktop that
watches the keyboard knows when a key was pressed without the runtime
asking it every few milliseconds. A desktop that has no wait of this kind
refuses it, and the runtime waits with its own clock -- and says so once,
in a note, because a run that waits a thousand times does not say it a
thousand times:

```json
{"notes":["the run waits with the clock of the runtime: this desktop cannot wait for an event"]}
```

A run with no budget of time is the daemon of the runner: `--timeout=0`
takes the budget away, and the way out of it is the pid file and the stop
that reads it (see [The pid file and the emergency
stop](#the-pid-file-and-the-emergency-stop)).

```ahk
count := 0
Persistent
SetTimer("tick", 100)
tick() {
  global count
  count += 1
  if count >= 3
    ExitApp
}
```

```pwsh
@'
count := 0
Persistent
SetTimer("tick", 100)
tick() {
  global count
  count += 1
  if count >= 3
    ExitApp
}
'@ | target\debug\ahk.exe --timeout=20
```

The run goes on after the three first statements: the timer runs three
times, and the third one ends the run with the `ExitApp` of the script.
The `count` of the report is 3, and the `elapsed_ms` is the time of the
three turns of the timer.

---

The names of the dialect, and the state of each of them, are listed in
[ahk-v2-reference.md](ahk-v2-reference.md) and [ahk-v1-reference.md](ahk-v1-reference.md). What the runner can do
to the machine -- the keyboard, the pointer, the screen, the windows and
the rest -- is [the desktop backend](design/desktop-backend.md).