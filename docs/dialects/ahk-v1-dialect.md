# The v1 dialect beside the v2: the gate, the phases, and what stays out

> The plan. The authority is the binary of the **AutoHotkey v1.1.37.02** and
> the documentation of the v1 — measured. The tree speaks
> **v2.0.33**; this document is about putting the **v1** beside it,
> without touching the v2.

---

## 0. What this plan is, and what it inverts

The tree is the v2.0.33. This plan proposes a **second dialect** , with the v1
locked behind a *gate* , and the v2 as the default.

This inverts a line written in `docs/ahk-x11-comparison.md` :

> | Do not port | Why |
> |---|---|
> | The legacy v1 syntax | Our dialect is v2.0.33, and that is the competitive advantage |

The reason stays valid for the **v2** : the v2 is the main dialect and the
competitive advantage. The change is that the v1 becomes an **option** — for
the scripts that already exist and that nobody will rewrite.

**The comparison is under review** — the wave rewrites that
document, and the numbers of its sections change with it. The decision is
written in both places: the comparison says that the line is true of the v2
and only of the v2, and points to this plan; this plan says the same and
points to the comparison. Two other rows of
the same table are also inverted — for the dialect of the v1, and only for it:

| Row of the comparison | For the v2 | For the v1 |
|---|---|---|
| The "output var" convention (`StringLen, out, in`) | the return value, and the `&` when a write is needed | the convention is the one of the measured v1, and the table of the built-ins gains the column of the shape of the parameter (§3.2) |
| `#NoEnv` as the default | the environment is explicit, `EnvGet` is there | the `#NoEnv` exists and turns the substitution off (§3) |

### The coordination with the wave

Another session works in this tree at the same time, and its work is **other**
: closing the gaps of the port into the **v2** — the clipboard, the sound, the
`NumGet` and the `NumPut` , the files, the date — and building the command
`ahk --surface` , which prints the state of each v2 name. It is rewriting
`docs/ahk-x11-comparison.md` at the same time.

The two plans are **orthogonal** : the wave ports *capabilities* into the v2;
this plan adds a *dialect* beside the v2, without touching any capability. Two
things are agreed:

1. **The `--surface` belongs to the wave, and this plan uses it.** The phases
   F1 and F5 need the state of each name — and the command already exists (
   `crates/ahk/src/surface.rs` , `ahk --surface` ). This plan
   **extends it with a parameter** ; it does not make a second command.
2. **The comparison is rewritten, and the plan does not depend on the number of the sections.**
   The plan quotes the text; the working notes of the tree point to the plan.

The extension that F1 needs is small. The `surface::entries()` of the tree reads
the v2 table that is embedded and asks the tree, name by name —
`builtins::find` and `builtins::refusal_of` for the commands and the
functions, `variables::carries` and `variables::refusal_of` for the variables,
and `classes::carries` for the methods. With a dialect, each one of those
questions comes to carry the dialect, and `entries()` comes to be
`entries_for(dialect)` . The vocabulary stays as it is — `Value` ,
`Refusal(reason)` , `Pending(reason)` ; it is the sentence of the summary that
swaps the "of v2" for the name of the dialect.

And the `Pending` is what F1 needs: the pending table of the v2 is **empty** —
the port carries the whole v2 — and the one of the v1 will be the first that
is not. That is where the names of the v1 that the v2 does not have come in,
and the `Pending` is the right answer for each one of them. The first one of
them is the `SetBatchLines` (§5).

### The authority

| Source | What it is | Where |
|---|---|---|
| `AutoHotkeyU64.exe` (v1.1.37.02) | the truth: the messages, the shapes, the names | downloaded from `autohotkey.com/download/1.1/`; portable, nothing installed |
| `autohotkey.com/docs/v1/` | the list of the commands and the functions, and the grammar |same |
| `docs/ahk-x11-comparison.md` | the names that changed from the v1 to the v2 (the section "The names that changed from the v1 to the v2") | in the repository, under review |
| `AutoHotkey.chm` (in the zip of the v1.1) | the offline documentation | in the zip |
| `AutoHotkey64.exe` (v2.0.33) | the truth of the **v2**: the messages of the run that are not on the console | a local AutoHotkey v2.0.33 binary; the package of scoop (`2.0.30`) is a junction without files, and the shims are dead |
| the source of the v1 (`script.cpp` and `script_expression.cpp`) | the mechanism of the dialect, when the measurement says what happens and the source says why | `raw.githubusercontent.com/Lexikos/AutoHotkey_L/master/source/`; it is GPL, so it is read and never copied, and it stays out of the repository |

**The archive `../archived/ahk-python` is not a reference.** It is not an
implementation of the v1: its own note says
*"The dialect is the one of AutoHotkey v2. `:=` assigns, `=` compares"* (
`archived/ahk-python`, lines 38-41 ), and its 9 commits are all of
the same batch — the first one was already v2. It is the record of the *ahk*
dialect before the port, not of the v1.

### What the gate has to resolve

1. The **surface** : the names, the arities and the shapes of the parameters.
   The two dialects do not have the same names,
   **nor the same kind for the same name** (see §1.4).
2. The **grammar** : the legacy command with commas ( `Msg, texto` ), the `=`
   that assigns, the *labels* , the one-statement `if (x)` , the hotstring as
   a **statement** and not as a command.
3. The **semantics** : the `=` of the v1 compares without distinguishing case,
   the `%nome%` is the *environment variable* , the variables are global by
   default, and the v1 has *threads* — the v1.1 runs each hotkey in its own
   thread, and the v2 has no threads.

---

## 1. What was measured on the v1.1.37.02

The full empirical measurements against AutoHotkey v1.1.37.02 (lexical rules, expressions vs. legacy commands, control flow, GUI/menu/hook behaviour, error semantics, and the counted v1 surface) live in [dialects/v1-measurements.md](v1-measurements.md).

## 2. The gate: three shapes, and the one that is chosen

### (a) Compile-time feature — `--features v1`

One binary per dialect. Zero runtime cost, and the v1 does not even enter the
binary of the v2. In exchange: changing dialect means recompiling, the server
of the lab needs both builds, and the box has to keep them.

### (b) Runtime flag — `--dialect=v1` ← **the recommended one**

One binary, the two dialects. The dialect is a **value** that the parser and
the runtime consult; the v2 is the default and the path of the v1 stays inert
for a v2 script. The box and the MCP change dialect without recompiling.

It costs: a predicate in the parser and another in the runtime, and the two
tables in the binary.

### (c) Separate crate — `ahk-v1`

The surface of the v1 stays isolated. In exchange: the runtime, the
interpreter, the classes and the `Desktop` duplicated and kept in parallel —
twice the work forever, and the tree stops having *one* table and *one*
dialect.

### Why (b)

Three reasons, in the order of weight:

1. **The dialect is a property of the script, not of the binary.** The lab
   runs v1 and v2 scripts on the same day; with (a) they would be two binaries
   to keep on the box.
2. **The surface is already data.** `builtins.rs` is a table; `variables.rs`
   is a table; the classes are a list. A second dialect is, above all,
   **a second set of rows** — and the table is exactly what the architecture
   of the tree already asks for.
3. **The runtime cost is a predicate.** The `Dialect` is an
   `&'static dyn Dialect` ; the parser asks it once per statement and the
   runtime once per operation that depends on the dialect.

(b) has a cost that (a) does not have:
**the two grammars are always compiled** . It is the price of the legacy
grammar (the `Cmd, a, b` statement and the hotstring-statement `::btw::` ),
which is the most expensive piece of the plan and which would be paid anyway.

---

## 3. The shape of the code

### 3.1 The trait

```
/// The dialect that the runtime speaks.
///
/// The v2 is the dialect of the Serialize: the `V2` is the one that the
/// runner uses by default, and the `V1` is only chosen when the script
/// asks for it.
pub trait Dialect {
    /// The name of the dialect, for the report.
    fn name(&self) -> &'static str;
    /// The names that the dialect carries.
    fn builtins(&self) -> &'static [Builtin];
    /// The variables that the dialect carries.
    fn variables(&self) -> &'static [Variable];
    /// The class types that the dialect carries.
    fn classes(&self) -> &'static [&'static str];

    /// The legacy command: `Msg, text`.
    fn legacy_commands(&self) -> bool;
    /// The `=` assigns (and does not compare).
    fn assign_with_equal(&self) -> bool;
    /// The `=` compares without a distinction of case.
    fn equal_is_case_insensitive(&self) -> bool;
    /// The `%name%` is the environment variable.
    fn percent_is_environment(&self) -> bool;
    /// The variables of a function are local by default.
    fn scope_is_local(&self) -> bool;
    /// The hotstring is a statement: `::btw::`.
    fn hotstrings_are_statements(&self) -> bool;
}
```

The `Runtime` comes to carry `dialect: &'static dyn Dialect` (beside the
`desktop` ), and the `Parser` receives it in the constructor. The `ahk-cli`
gains `--dialect=v1|v2` , with the v2 by default.

### 3.2 The table of the built-ins gains the shape of the parameters

The v1 has three kinds of parameter: **variable** (the name of a variable of
the script), **output variable** (the `n` of `StringLen, n, x` ) and
**expression** . The v2 has two: value and reference. One column solves the
two:

```
/// The shape of a parameter.
pub enum Parameter {
    /// An expression: the value reaches the handler.
    Value,
    /// The name of a variable of the script: the handler receives the reference.
    Variable,
    /// The name of a variable of the script where the handler writes.
    Output,
}
```

The row of the tree is `Builtin { name, kind, min, max, variant, handler }` — the
`variant` is the flavor of the handler ( `Ceil` and `Floor` are the same
handler with two flavors). The new column goes beside it:
`parameters: &[Parameter]` . The current `reference_parameters` —
`builtins.rs:457` — comes to be read from that column. The table of the v1
fills the column with the shape that the measured v1 has.

### 3.3 What does **not** change

The `Desktop` and its ten traits, the `ahk-box` , the report, the guard rails,
the `File` class, the `DllCall` , the raven, the box.
**The v1 runs on the same engine** — it is what makes the plan possible
instead of it being a rewrite.

### 3.4 The reference tables

They come to be per dialect, in `crates/ahk/reference/` :

```
ahk-v1.1.37.02.surface.tsv      # the names of the v1, with the kind and the arity
ahk-v1.1.37.02.pending.tsv      # the names of the v1 that the tree does not carry
ahk-v2.0.33.surface.tsv         # what is already there
ahk-v2.0.33.pending.tsv
```

And the parity test ( `tests/surface.rs` ) comes to run
**against the chosen dialect** : for the v2 it is what it is; for the v1
it is the same mechanics with the other table.

---

## 4. The phases

The phase-by-phase implementation record (from the dialect gate through legacy commands, GUI, menus, hooks, numbers, and parity probes) lives in [dialects/v1-phases.md](v1-phases.md).

The surface of the v1 has **474** entries: **474** answer with a value,
**0** are refused and none is pending. The surface of the v2 moved with
the `ObjBindMethod`: **843** entries, **843** values, **0** refusals and
no pending.

## 5. The risks

| Risk | Severity | What is done |
|---|---|---|
| **The threads of the v1.** The v1 runs each hotkey in its own thread, with `#MaxThreads` and `#MaxThreadsBuffer`; the v2 is cooperative and has guard rails. | **High** | **Decided: the v1 runs in the cooperative model of the tree**, and the criterion is the one of the rest of the tree — *the dialect decides the names; what each name does is the runtime's, and it is the same in the two dialects*. `Thread` and `Critical` are **commands of the v1** (measured on the binary of v1.1.37.02) and
the v2 has them as commands too: the surface of the v1 carries the two and **refuses them with the reason** that the v2 uses — *"this runtime runs one script in one thread, and it cannot start another."* for `Thread`, and *"this runtime runs one script in one thread, and it cannot make it critical."* for `Critical`. The `SetBatchLines`, which the v1 has and the tree does not, goes to the **pending table**. A real thread model is another project, and this is not it. |
| **The `=` of the v1.** Assignment and comparison with the same token. | High | The parser decides by the position (the statement starts with `=` → assigns; inside an expression → compares). Measured: `"ABC" = "abc"` is true. |
| **`%nome%` is the environment variable in the v1.** | Medium | The tree interpolates the variable of the script. With the v1 dialect it becomes the environment one, and the `#NoEnv` turns the substitution off. It is a change of *sense* of a rule that the tree already has. |
| **The surface does not come out of the binary.** The names of the v1 are obfuscated. | Medium | The list comes from the documentation and is verified by the binary, on the box — §1.3. |
| **Two tables to maintain.** | Medium | The parity test per dialect and the `--surface` make the drift visible. |
| **The wave and the plan on the same `--surface`.** The wave built the command; this plan extends it. | Medium | The extension is a parameter and four questions that come to carry the dialect. There is no second command, and the working notes of the tree say which piece is whose. |
| **Two grammars in the same parser.** | Medium | The legacy grammar stays behind the predicate of the dialect; the v2 does not see it. |
| **The license of the AHK_X11.** GPL-2.0. | Low | It is already written in the comparison (the license note): the *behaviour* may be ported, the code may not. This plan only uses the list of names and the measured behaviour. |
| **The `v1` and the `v2` diverging over time.** | Low | The gate is the dialect, not the version: a new table of the v1 (1.1.37.03) is one more row. |

---

## 6. What stays out

- **The threads of the v1** (above): the v1 runs in the cooperative model. The
  names that the v1 has about threads are carried and **refused with the
  reason of the runtime** — `Thread` and `Critical` — and the `SetBatchLines`,
  which the tree does not have, stays **pending**. The directives
  `#MaxThreads` and `#MaxThreadsBuffer` are refused with the same reason.
- **The classes of the v2** ( `Map` , `Array` , `Buffer` , `Func` , `Gui` ,
  `Menu` , `Hotkey` ) do not exist in the v1 — and the v1 does not gain new
  classes.
- **The `Gui`, the `Menu` and the `TrayTip`** : in the v1 they are commands
  and system menus; the tree refuses them (the v2 also refuses the `Gui` ).
- **The Windows registry** ( `RegRead` , `RegWrite` , `RegDelete` ): refused
  with the reason, as in the v2.
- **The COM** ( `ComObj` , `ComValue` ): refused.
- * *The `Control* `**: refused — the box has no accessibility layer (see `
  docs/wayland-toplevel-enumeration.md`).
- * *The * environment variables * as a mechanism* *: the `#NoEnv` is
  accepted, and the substitution is the one of the v1.

---

## 7. How the parity is measured

The mechanics already exist on both sides:

- `crates/ahk/tests/surface.rs` reads the table of the surface and asks the
  tree, name by name, whether it carries it. With the gate, the same question
  runs for the two dialects.
- The **command** also already exists: the wave built the
  `ahk --surface` ( `crates/ahk/src/surface.rs` ), which prints one line per
  name and the summary at the end. The gate does not create a second command —
  it gives it a parameter:

```
ahk --surface --dialect=v1

WinActivate command refusal: this is a name of Windows, and this desktop is not Windows.
MsgBox command value
StringLen function pending: this runtime does not carry that name yet.
...
the surface of v1 has <n> entries: <v> answer with a value, <r> are refused, <p> are pending.
```

The shape is the one of the tree: the name, the kind, and the state — `value` ,
`refusal: ...` or `pending: ...` , with the reason when there is one. The
three lines are the format: a name refused with the reason, a name that
answers, and a name that the dialect does not yet carry. The numbers of the
summary are what matters — and the middle one is what says what is missing.
The surface of the v1 has been counted (§1.6): **383 names of the
surface** , of which 266 the v2 has as well, 117 are only of the v1 and 21
are the same name with another kind. The summary of the v1 will say the same
thing the one of the v2 says, with the number of the dialect in it.

The baseline is the one of the v2, at the commit `feb0d5a`:

```
the surface of v2 has 725 entries: 502 answer with a value, 223 are refused, 0 are pending.
```

The tree moved after that baseline: the prefix of the built-in variables was
closed (`c391430`), and the surface is 833 entries with **833**
values and **15** refusals.

The 15 refusals are almost all names of Windows — and the refusal is the
right answer for them. The rule of the plan is on the other side: no name that
the v1 does and that the box can do should be in the refusal for lack of
implementation.

The JSON, for the CI, is a piece of F5: the command of the tree prints the text.

The second number:
**how many names of the surface of the v1 are really implemented** . The
honest rule is the same as the one of the comparison with the X11 —
*no name that the v1 does and that the box can do should be in the refusal for lack of implementation*
.

---

## 8. The summary

| | |
|---|---|
| **The gate** | one value: `--dialect=v1`, the v2 by default |
| **The shape** | the `Dialect` is a trait; the tables are data; the parser and the runtime ask |
| **The phases** | F0 the gate · F1 the surface · F2 the grammar · F3 the semantics · F4 the box · F5 the verification |
| **The expensive phase** | F2, the legacy grammar |
| **What does not change** | the v2, the `Desktop`, the box, the report, the guard rails |
| **The classes of the v1** | none: the v1 has objects and script classes, not runtime types |
| **The divergence that stays written** | the v1 runs in the cooperative model: no threads |
| **The state of the v1** | done: the surface is carried whole, the `#Warn` of the v1 is carried with all of its types -- the line that never runs, the local that has the name of a global inside a class, the local that is only read, and the environment variable that is there -- and the harness finds no difference of behaviour that is not the machine. The number of the warnings of the v1 is the number do binario: a leitura que e o valor de uma atribuicao e' avisada duas vezes, e a arvore avisa duas vezes |
| **The authority** | the binary of the v1.1.37.02 and the documentation of the v1 |
| **The dependency** | the `--surface` of the wave, with one dialect more |
| **The coordination** | the wave ports capabilities into the v2; this plan adds the dialect beside it |
