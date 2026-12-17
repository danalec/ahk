# The REPL and the Window Spy

The product of the AHK_X11 has three pieces: the compiled script, the window
spy and the REPL. The tree carries the first two, and the third one is the
open item of the product
([`docs/pending.md`](../pending.md) §2.3).

This document is the plan of the REPL and the improvement of the spy. The
plan of the REPL was written by the `pi` harness, reading the tree; the plan
of the spy was written against the spy of the AHK_X11
(`src/window-spy.ahk` of the reference, GPL-2.0: the behaviour is read, the
code is not).

## The state

**The REPL is not carried.** There is no `crates/ahk/src/repl.rs`, and the
CLI has no `--repl`. The `--check` of the tree parses a script and never
runs it, and that is the cheaper alternative that the tree carries.

**The Window Spy is carried.** `ahk --spy` prefers the native Apache-2.0
Window Spy GUI (Win32 UIA + dark/light `--theme` + live `--events` log on
Windows; GTK + AT-SPI2 on Linux) when a display session is available, and also
provides `--text` streaming (`crates/ahk-cli/src/spy.rs`) and `--once [--json]`
snapshots.

## What shapes the plan of the REPL

1. **A `Runtime` can survive a batch, but not as it is.** `run_and_stay`
   exists (`crates/ahk/src/runtime.rs`), but `finish_the_run` consumes the
   `OnExit` callbacks and forgets the mirrors of the memory of the machine,
   and the budget of the run starts at the birth of the runtime. The
   statements of the script are replaced per batch.
2. **Feeding the accumulated statements again is safe for some collectors
   and not for others.** The functions and the classes are a map (a
   redefinition overwrites), the super-globals are *replaced* (they need the
   accumulated list), the hotkeys register every definition that they get
   (twice, if they are fed twice), and the labels are a stack.
3. **An incomplete entry is classifiable.** Measured with `--check`: the
   refusals of an entry that is not finished are `Missing "}"`, `Missing ")"`,
   `Missing """` and `Missing operand.`; every other refusal is a real one.
4. **The value of an entry needs one accessor.** `evaluate` is private and
   the node of an expression does not keep its value.
5. **The pipeline of the load has one copy.** The includes, the function
   libraries, the modules, the parse and the dialect are in
   `ahk_cli::load` (`crates/ahk-cli/src/load.rs`), and the runner and the
   MCP server both load a script with it: a script that the runner runs is
   a script that the MCP runs. The REPL is the third consumer of that one
   copy, and not a fourth.
6. **The gates of the tree.** The clippy is `-D warnings` on every target,
   and the crate `ahk` is built for `thumbv7em-none-eabihf` and for
   `x86_64-unknown-none`: the REPL is `alloc`-only and adds no dependency.
7. **There is no handling of `Ctrl+C` in the tree**, and the binary of
   Windows is a GUI program that attaches the console of the parent.
8. **The reference** (`src/runner.cr` and the `README.md` of the AHK_X11):
   the REPL starts after the auto-execute section of a persistent script, or
   directly with `--repl`; one line per entry; **each line in its own
   thread** (so the `ErrorLevel` is always zero on the next line); the
   errors go to the standard error; `Ctrl+C` or the end of the file ends it;
   there is no echo of the value (the v1 has no expressions).

## The decisions

| | The AHK_X11 | The plan | Why |
|---|---|---|---|
| the echo of a bare expression (`1 + 1` → `2`) | no | **yes** | the v2 has statements that are expressions, and a console that swallows them is not a console. It is one field in the execution, and the path of the run does not change |
| a thread per line | yes | **one thread, and it is written down** | the tree has one thread ([`docs/pending.md`](../pending.md) §2.7), and the `A_ErrorLevel` and the settings stay across the entries until the stack of frames lands |
| the entries of more than one line | not carried | **the prompt continues on a `Missing …`** | the v2 is a language of blocks: without it, an `if`, a `Loop` and the definition of a function cannot be typed |
| the line editing and the history | plain lines | **none** | `rustyline` is a new dependency, and the tree adds none |
| `Ctrl+C` | the exit that is written down | **the end of the file and the `ExitApp` are the clean exits** | `Ctrl+C` is a hard kill, and it leaves the file of the process behind, as every run of the tree does |
| `ahk --repl script.ahk` | yes | **the last piece** | it needs the reader thread, so that the hotkeys and the timers run while the prompt waits |

## The work, in order

### A — the language piece

`crates/ahk/src/repl.rs` (new) and one entry point in
`crates/ahk/src/runtime.rs`.

- `Runtime::run_the_entry(&mut self, entry: &[Node]) -> Report`: the entry is
  appended to the statements of the script; the **entry** is fed to the
  collectors of the functions, of the classes and of the hotkeys, and the
  **accumulated** list to the super-globals and to the scope of the labels
  (which is replaced, and not stacked); the budget (`started_ms`,
  `steps_taken`) and the flag of the exit are reset; only the entry runs.
- `finish_the_run` is split into "the report of the outcome" and "the end of
  the run" (the callbacks and the forget of the memory): the entry uses the
  first one, and a new `the_session_ends` runs the callbacks once.
- A field for the value of the last statement that is an expression, a
  function that tells an incomplete entry from a refused one, and the text
  that the console prints (the value, the echo, the error with the line).
- The warnings are computed over the entry, without the kind that says that
  a name is read and never written, for the names that the runtime already
  holds. That is measured, and not assumed.

**The proof:** `crates/ahk/tests/repl.rs` on the fake desktop — the state
stays across the entries; a function that is defined in one entry runs in
the next; a redefinition overwrites; a hotkey that is typed once registers
once; the `OnExit` runs once at the end of the session; an entry that loops
for ever is stopped and the session lives; the four messages of a `Missing`
are an incomplete entry and the other refusals are refusals; the echo is
there. Then `cargo test -p ahk --no-default-features --target
thumbv7em-none-eabihf`.

### B — the console

`crates/ahk-cli/src/repl.rs` (new) and `crates/ahk-cli/src/main.rs`.

- The pipeline of the load is already out of `main`: it lives in
  `ahk_cli::load`, and `main` and the `--mcp` share that one copy of it. The
  REPL is the third consumer of it, and it asks it for the load of a script
  the way the runner does. `main` gets the `--repl` and the lines of the
  help.
- A loop that blocks like the one of the MCP, the prompt `ahk> `, the
  `--json` that answers one report per entry per line, the `--dialect=` and
  the `--timeout=N` per entry (sixty seconds by default, zero for none), the
  file of the process of the session, and the end of the file or the
  `ExitApp` that ends the session and runs the callbacks.

**The proof:** `crates/ahk-cli/tests/repl.rs` through `CARGO_BIN_EXE_ahk` —
the state across the entries; an error does not end the session; the end of
the file exits with zero; the `ExitApp 3` exits with three; the shape of the
`--json`; a session of the v1 with a label that is typed before the `Gosub`
that uses it. The cases of `runner.rs` stay green after the extraction, and
a run in a real terminal of Windows and on the box closes it.

### C — the pump while the prompt waits

A thread reads the lines and posts them on a channel; the runtime stays on
its own thread (it is not `Send`); the prompt waits on the channel with a
timeout and pumps between the waits, sharing the body of the run that stays
alive, so that the timers, the hotkeys and the events of the window fire
while nothing is typed. The `--repl script.ahk` runs the file and then the
prompt.

**The proof:** a reader that is scripted on the fake desktop — the output of
a timer appears between the entries; a script with a hotkey and the REPL
fires while the prompt waits.

### D — the paperwork

`docs/pending.md` (§2.3 and the table of the head), `docs/ahk-x11-comparison.md`
(§0, §4.1, §5.2, §5.5 and §6), `docs/runner-and-report.md`, and the
contracts `crates/ahk/EGM.md`, `crates/ahk-cli/src/EGM.md` and
`crates/EGM.md`.

**The proof:** `python scripts/gen-surface-docs.py --check`, `python
scripts/check-surface-docs.py`, `python scripts/take-the-today-out.py
--check`, `python scripts/sweep-the-version.py --check` and the clippy.

## The plan of the spy

The spy of the reference is a window with six fields: the title, the class
and the process of the window; the place of the pointer (the screen and the
window) and the colour of the pixel under it; the control under the pointer
with its class, its text and its place; the place of the active window; the
text of the status bar; the visible text and all the text. The freeze
(`Win+A`) holds the display still.

The spy of the tree is one line of text, and the pieces that the reference
has and the tree has not are the ones that the tree can answer with what it
carries:

| # | The piece | What it takes | The proof |
|---|---|---|---|
| S1 | the control under the pointer: its class, its text, its place and its size | the tree of the accessibility of the session (`the_nodes_under`, `window_controls` and `role_name` of `crates/ahk-box/src/atspi.rs`) answers the control that is under the pointer, and the class of the control is the role of the node | a window of `zenity` on the box with a control under the pointer: the spy prints the class of the control, its text and its place |
| S2 | the place of the pointer inside the window, and the colour of the pixel under it | the tree reads the screen with `grim` (`PixelGet`) and knows the place of the window | the colour of the pixel under the pointer is the colour that `PixelGet` answers at the same place |
| S3 | the texts of the window: the visible text and all the text | `window_text` of the accessibility bus answers the texts of the controls of the window | the texts that the spy prints are the texts of the controls of the window |
| S4 | the place of the active window | the geometry of a window is one of the three gaps that are only of the X11 backend (`window_geometry`), and the box would need the same | the gap is closed first, and the spy prints the place and the size of the active window |
| S5 | the freeze | the spy of the tree reads no key; the freeze would need the reader of the keys, and the tree has no line editing either | the decision is the same as the one of the REPL: no new dependency, and the freeze is a key that the terminal sends |

The keys that are down are not in the reference, and the tree prints them:
that is a piece that the tree has and the reference does not, and it stays.

## The caveats

- The `A_ErrorLevel` and the settings stay across the entries, which is not
  what the reference does; the stack of frames of
  [`docs/pending.md`](../pending.md) §2.7 is what resolves it.
- The error and the `A_LineNumber` are of the entry, and not of the session.
- A `MsgBox` at the prompt opens the real dialog, as it does in a script.
- The directives of the load that are typed at the prompt (`#Requires`,
  `#SingleInstance`, `#Include`) are honoured as the fragment of a script
  would be, and the `#Include` is resolved against the working directory,
  the way the MCP resolves it when the client sends no path.
- A consumer appeared on the way: an `eval` tool of `ahk --mcp` that holds
  a session across the calls. It is outside this plan.
