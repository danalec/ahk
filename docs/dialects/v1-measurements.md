# AutoHotkey v1 dialect: measurements on v1.1.37.02

> ← [AutoHotkey v1 dialect plan](ahk-v1-dialect.md) | Next: [Implementation phases](v1-phases.md)

## 1. What was measured on the v1.1.37.02

Everything that follows was measured on the binary, with `/ErrorStdOut` (the
v1 opens a dialog when a script fails; with the option, the reason comes out
on stdout and the process ends).

### 1.1 The rules of the syntax

| Rule | v1.1.37.02 measured | v2.0.33 (the tree) |
|---|---|---|
| Legacy command | `FileAppend, hello, C:\...\out.txt` writes "hello" | `FileAppend "hello", "..."` — the comma after the name is a syntax error (`parser.rs:462-499`) |
| Parameter of a command | `StringLen, n, x` → `n` = 5: the parameter is the **name of a variable** | the parameter is an expression |
| Text parameter | `StringLen, n, %x%` → `n` = 0 (the `%…%` form is the *legacy* substitution) | there is none |
| Expression parameter | `StringLen, n, (x)` → refused: *"The following variable name contains an illegal character: "(x)""* — the `(…)` form exists only in the parameters that are expressions | the whole expression |
| Assignment | `x = 5` assigns (and `y := 7` as well) | `:=` assigns; `=` compares |
| Comparison | `"ABC" = "abc"` → **true**; `"ABC" == "abc"` → false | the same as the v1: `=` does not distinguish the case and `==` does (`runtime.rs:2798-2809`, measured on the binary of v2.0.19: `"ABC" = "abc"` is 1 and `"ABC" == "abc"` is 0) |
| `if` | `if (x > 1)` with **one** statement and `else` — without braces | `if` with an expression and a block `{ }` |
| *Labels* | `MyLabel:` and `goto MyLabel2` work | they do not exist |
| Hotstring | it is a **statement**: `::btw::by the way`, or `::btw::` followed by the lines and the `return` | `Hotstring(":btw:", Callback)` — a command |
| Hotkey | `Hotkey, ^a, MyCallback` — the target is a *label* | `Hotkey("^a", Callback)` — the target is the object of a function |
| Threads | `#MaxThreads 10`, `#MaxThreadsBuffer 100`, `Thread, Priority, 1` — all exist | the directives of the v1 are refused (`runtime.rs:2131-2132`) |
| Directives | `#NoEnv`, `#Persistent`, `#SingleInstance Force` exist | the set is the one of the v2 (19) |
| Objects | `o := {}`, `o.x := 5`, `Object()` — exist | `Map`, `Array`, `Buffer`, `Func`, `Gui`, `Menu`, `Hotkey` — nine classes, and the v1 has none |
| Errors | unknown function: *"Call to nonexistent function. Specifically: X"*; unknown command: *"This line does not contain a recognized action. Specifically: X"* | *"Call to nonexistent function."* |

### 1.2 The variables of the v1

`A_AhkVersion` is `1.1.37.02` . The v1 has variables that the v2 does not
have, and values that the v2 does not share:

| Variable | v1.1.37.02 | v2.0.33 |
|---|---|---|
| `A_SendMode` | `Event` | `Input` |
| `A_StoreCapsLockMode` | `On` | `1` |
| `A_ControlDelay` | `20` | `20` — a setting of the tree |
| `A_WinDelay` | `100` | `100` — a setting of the tree |
| `A_DetectHiddenWindows` / `A_DetectHiddenText` | `Off` / `On` | `0` / `1` — settings of the tree |
| `A_TitleMatchMode` / `A_TitleMatchModeSpeed` | they exist | `2` / `Fast` — settings of the tree |
| `A_RegView` / `A_Cursor` | they exist | `Default` / `Arrow` — settings of the tree |
| `A_FormatFloat` / `A_FormatInteger` | `0.6` / `D` | do not exist |
| `A_IsAdmin`, `A_IsCompiled`, `A_IsCritical`, `A_IsPaused`, `A_IsSuspended` | they exist | they exist, with the same names |
| `A_IconFile`, `A_IconHidden`, `A_IconNumber`, `A_IconTip` | they exist | they exist, with the same names |
| `A_ToolTipDelay`, `A_ToolTipTimeout` | **do not exist** | do not exist |
| `A_LineFile`, `A_LineNumber`, `A_LoopFile*`, `A_LoopReg*`, `A_LoopReadLine` | they exist | they exist, with the same names |
| `A_KeyDelay`, `A_MouseDelay`, `A_Now`, `A_NowUTC`, `A_WDay`, `A_YWeek`, `A_MMM`, `A_MMMM` | the same | the same |
| `A_CoordModeCaret`, `A_CoordModeMenu`, `A_FileEncoding` | they exist | they exist, with the same names |
| `A_Clipboard` | the text of the clipboard | the text of the clipboard — the same name |

The names of the variables of v2 are the ones of its documentation --
`A_IsAdmin`, `A_AppData`, `A_ScreenWidth` -- and the table of the tree
carries them **without** the prefix. That is the convention of the table,
and not the spelling of the dialect: `variables::spelled` drops the `A_`
when the script writes a name, and the table holds what is left.

**The spelling of the dialect is the prefix, for every one of them.**
The documentation of the v2 lists **116** built-in variables and every
one of them has the prefix -- `A_IsAdmin`, `A_AppData`, `A_ScreenWidth`,
`A_Clipboard` -- and there is no variable named `Clipboard` at all
(`autohotkey.com/docs/v2/Variables.htm`).

Measured on the binary of the v2.0.33 on the same day (`A_AhkVersion`
answers `2.0.33`): `x := A_IsAdmin` answers `0`, and `x := IsAdmin`
answers *"Warning: This global variable appears to never be assigned a
value. Specifically: IsAdmin"*. The clipboard is `A_Clipboard`, like the
clipboard of the v1: `x := A_Clipboard` answers the text of the clipboard,
and `x := Clipboard` answers *"Warning: This global variable appears to
never be assigned a value. Specifically: Clipboard"*.

**And the tree asks for the prefix, as the dialect does.** Its reading
path wants the name the dialect spells, so it answers to `A_IsAdmin` and
not to `IsAdmin`, and to `A_Clipboard` and not to `Clipboard`. A name
without the prefix is a variable of the script, and the tree says that it
has no value; the dialect warns about the same name and answers an empty
value. A script of the v2 that uses the spelling of the dialect works on
both. For the table of the v1 this matters: the names of the surface are
the **spelled** ones, `A_Clipboard` and not `Clipboard`.

The variables of the v1 are **137** names, and they were counted on the
binary: 134 answer `1` to `IsSet` and three do not answer at
all — `A_Is64bitOS` , `A_IsUnicode` and `A_PtrSize` . They are variables
all the same, and the reason the question does not answer is a detail of the
v1 that the probing has to know: **the parameter of the `IsSet` of the v1 is
an output variable** , and these three are built-in variables that cannot be
written. The binary says *"Parameter #1 invalid"* and opens a dialog — a
*runtime* error, which `/ErrorStdOut` does not cover. A direct read answers
them: `x := A_Is64bitOS` is `1` , `x := A_IsUnicode` is `1` and
`x := A_PtrSize` is `8` . A probe that asks `IsSet` and nothing else calls
the three of them "not variables" , and that would be wrong.

### 1.3 The surface: what is measured, and how

Two pieces of news, one good and one bad.

**The bad one: the v2 extraction does not repeat.** The surface of the v2 was
read **from inside the binary** : the tables of names and of handlers. In the
v1 **the names of the commands are not plain text in the executable** — a
search for `WinActivate` , `SendMode` , `MouseMove` , `Click` , `MsgBox` and
`Hotkey` by ASCII bytes (and by case) finds nothing; `SetTimer` and
`BlockInput` appear only inside the help messages. The table of commands of
the v1 is obfuscated in the binary.

**The good one: the direct probing is cheap and it is the truth.** In the v1,
an unknown function is a **load** error, not a runtime error — the `try` /
`catch` does not catch it. The question is then one per process:

```
x := StrLen("abc")     # it exists: the file receives "3"
x := Upper("abc")      # it does not exist: "Call to nonexistent function."
```

And the **kind** of each name comes out of three questions that the v1 asks
in three different ways (measured on the binary of v1.1.37.02):

| Question | What answers |
|---|---|
| `Name, arg` | is it a **command**? — *"This line does not contain a recognized action"* says it is not |
| `x := Name()` | is it a **function**? — *"Call to nonexistent function"* says it is not |
| `x := IsSet(Name)` | is it a **variable** of the runtime? — 1 says it is, and 0 says it is not (a name that is made up gives 0) |

It is with these three questions that F1 fills the column of the kind of the
table of the v1. And it is for that reason that a probe by name is more than
a yes or no: the same name answers differently according to its shape.

**The whole surface of the v1 was measured: 421 names, in 22
seconds, on the workstation.** The box is not needed and was never needed: the
v1 is a Windows binary, and the probing never runs anything — the two
first questions are inside a dead branch, and the resolution of a name in the
v1 is static, so the answer is a *load* error and `/ErrorStdOut` prints it on
stdout. A `Click` that got out of hand would click wherever the mouse is, and
nothing got out of hand: nothing ran.

The three questions have to be read by the error that answers them, and there
are more of those errors than the first probe expected. The rules that came
out of the measurement:

| Question | The answer that says no | The answer that says yes |
|---|---|---|
| `Name, 0` | *"This line does not contain a recognized action"* | the script loads, or the error is a complaint about a parameter (*"Parameter #2 required"* , *"requires at least 2 parameters"*) |
| `x := Name()` | *"Call to nonexistent function"* | *"Too few parameters passed to function"* — the name resolved, the arity was wrong |
| `x := IsSet(Name)` | the value `0` | the value `1` |

Two things that the first probe got wrong, and that the table of the v1 does
not carry:

- **A name that is not a command is not always a name that the v1 does not
  know.** The statements of the language — `Catch` , `Break` , `Return` ,
  `Gosub` , `For` , `Switch` , `Until` — answer with their own message
  (*"CATCH with no matching TRY"* , *"Break/Continue must be enclosed by a
  Loop."*) , and a rule that only looked for *"does not contain a recognized
  action"* called all of them commands. The rule that separates them is the
  complaint about a **parameter** : a command says that its parameter is
  wrong, a statement says what it wants instead.
- **A statement that takes a body swallows the next line.** `Loop, 0`
  inside the dead branch takes the marker as its body, the body never runs,
  and the script ends without an error and without the marker. That silence
  is the signature of a statement (`Loop` , `While` , `IfEqual` , `IfExist` ,
  `IfWinActive` , `IfWinExist` ).

The probing has one more use: the `--surface` of the wave prints the state of
each **v2** name; the same mechanics, with the table of the v1 inside it,
prints the one of the v1 — and the probing is what fills that table.

### 1.4 The names: most of them match, the kind does not

Measured on the two binaries:

- **In the v1 and not in the v2** : `Asc` , `IsSet` , `Object` , `MenuGetName`
  , `Exception` .
- **In the v2 and not in the v1** : `StrUpper` , `StrLower` —
  *the v1.1.37.02 has no case function at all* : neither `Upper` , nor
  `StrUpper` , nor `Lower` , nor `StrLower*. ` Number `, ` Transform `, `
  StringReplace ` and ` ComValue
  ` are not of the v1.1 either (the first two are of v1.0 or of the v2). `
  HasProp ` and ` HasMethod ` are not either — and the v1 has no ` ObjHasProp`
  either (measured on the binary of v1.1.37.02:
  *"Call to nonexistent function. Specifically: ObjHasProp(o, "a")"* ).
- `SetBatchLines` is the other way round: it is a name of the v1 that the v2
  does not have (measured: `SetBatchLines, 10` runs, and
  `SetBatchLines(10)` gives *"Call to nonexistent function"*).
- **The same name, another kind** — and this is where the gate hurts:

| Name | in the v1.1.37.02 | in the v2.0.33 |
|---|---|---|
| `StrSplit` | **function** | **command** |
| `FileExist` | **function** | **command** |
| `FileRead` | **command** (with an output variable) | **command** |
| `GetKeyState` | **command and function** | **command** |
| `StrReplace` | **function** (parameters in a different order) | **function** |
| `Clipboard` | **variable** (the text of the clipboard, since v1.1.35) | **does not exist** either |
| `A_Clipboard` | **variable** (the text; the alias of the `Clipboard`) | **variable** (the text) — the same name |
| `ClipboardAll` | **variable** (an object with all the formats) | does not exist |
| `Length` of the array | **method**: `a.Length()` | **property**: `a.Length` |

The clipboard is not a difference of names: the two dialects spell the text
`A_Clipboard` , and what the v1 has and the v2 does not is `ClipboardAll` ,
the object with all the formats. The name `Clipboard` is not a command and
not a function of the v1 — measured on the v1: `Clipboard, 0, hello` →
*"This line does not contain a recognized action. Specifically: Clipboard, 0, hello"*
, and `Clipboard()` → *"Call to nonexistent function"* ; measured on the
v2.0.33: `x := Clipboard` answers *"Warning: This global variable appears
to never be assigned a value. Specifically: Clipboard"*. It is a **variable**
of the v1 all the same, since v1.1.35: the documentation of the v1 says that
the `Clipboard` is the built-in variable of the clipboard and that the
`A_Clipboard` is its alias, and the binary agrees — the `global Clipboard` is
refused with *"Built-in variables must not be declared. Specifically:
Clipboard"* , and so is the `global A_Clipboard`. The two variables of the v1
were confirmed with the `IsSet` of the v1: `IsSet(A_Clipboard)`
and `IsSet(ClipboardAll)` give 1, and an invented name gives 0.

One table per dialect, with the column of the kind, is what solves this.

### 1.5 The classes: the v1 has no runtime classes

The v2 has eleven classes in the surface — `Map` , `Array` , `Buffer` , `File`
, `Func` , `Gui` (with `Gui.Control` , `Gui.ListView` , `Gui.Menu` and
`Gui.StatusBar` ) and `Hotkey` — and they are **runtime types** : the script
does not extend them, and the methods are the ones the runtime answers.

The v1 has none of those types. What it has are **objects** , and measured on
the binary, their `.__Class` is **empty** : the `File` of
`FileOpen` , the object of `Object()` , the literal `{a: 1}` and the object of
the variable `ClipboardAll` all give an empty `.__Class` . The `Object` of the
v1 is a **function** ( `Object()` runs), and the base object has no class
name. The array of the v1 is also an object: `a := [1, 2, 3]` gives
`a.Length()` = 3 (a **method** ) and an empty `a.__Class` .

The v1 has classes, but they are **of the script** : `class` , `new` , `this`
and `__Init` exist — measured: `class Probe { __Init() { this.x := 1 } }` ,
`new Probe` , and `o.x` is 1 — and there the `.__Class` is the name of the
class ("Probe"). What the v1 does not have is a class *surface* behind a name:
the `Map` and the `Array` of the v2 are objects with methods; in the v1 they
are objects with keys.

### 1.6 The surface of the v1, counted

The whole surface of the v1 was measured and it is **421
names** : the 284 pages of the documentation of the v1 (the CHM of the zip) and
the 137 built-in variables of the page of the variables. The kind of each one
is the answer of the binary, and the table is in
`crates/ahk/reference/ahk-v1.1.37.02.surface.tsv` :

| Kind | Names | What they are |
|---|---|---|
| command | 166 | the names a script writes without parentheses — `Send` , `MsgBox` , `StringLen` |
| function | 50 | the names a script writes with parentheses — `StrLen` , `Format` , `DllCall` |
| command and function | 1 | `GetKeyState` , the only one that is both |
| variable | 137 | the built-in variables, `A_Clipboard` and the rest |
| directive | 29 | the `#NoEnv` and the rest |
| — | 38 | **not names** : the statements of the language and the topics of the docs |

**The 38 are not a failure of the measurement.** Each one carries the message
of the binary that says what it is, and they are of two kinds:

- **The statements of the language** (23): `Break` , `Catch` , `Continue` ,
  `Else` , `Finally` , `For` , `Gosub` , `Goto` , `IfBetween` , `IfEqual` ,
  `IfExist` , `IfExpression` , `IfIn` , `IfIs` , `IfWinActive` , `IfWinExist` ,
  `Loop` , `Return` , `Switch` , `Throw` , `Try` , `Until` , `While` . They
  are the grammar of the v1, and the table of the v2 does not carry them
  either — the grammar is F2's business, not the surface's.
- **The topics of the documentation** (14): `Block` , `Enumerator` , `File` ,
  `GetKey` , `GuiControls` , `ListView` , `LoopFile` , `LoopParse` ,
  `LoopReadFile` , `LoopReg` , `Math` , `SetExpression` ,
  `SetNumScrollCapsLockState` , `TreeView` . They are pages, not names.

**A page that carries two names is a blind spot of the list.** The `Run` and
the `RunWait` are documented together, in the same page of the CHM, and the
list of the names took one of them and left the other out. The `RunWait` was
measured on the binary -- it is a command of the v1, with the
shape of the `Run` -- and the table carries it.

And the last one is a **directive that the docs still carry and that the binary
removed** : `#AllowSameLineComments` . The page of the CHM says *" [v1.1.09+]:
This directive was removed"* , and the binary says *"This line does not contain
a recognized action"* . The list of the docs is a **candidate** ; the binary is
the authority. (`#DllLoad` is the other way round: it is a directive of the
**v2** — *"New Directives"* , in the page of the changes — and the
v1.1.37.02 does not have it.)

**Against the v2** , the numbers are these:

| | The v1.1.37.02 | The v2.0.33 |
|---|---|---|
| the names of the surface | 383 | 833 entries, 785 names |
| of which the v2 has the name | 266 | — |
| only in this one | **117** | 214 (without the methods) |
| the same name, another kind | **21** | — |

The **117** are 48 commands, 13 functions, 27 variables and the 29 directives.
The **21** whose kind the v2 does not have are the ones the gate hurts the
most:

| Name | in the v1.1.37.02 | in the v2.0.33 |
|---|---|---|
| `Click` | command | **function** |
| `FileExist` | **function** | command |
| `FormatTime` | command | **function** |
| `GetKeyState` | **command and function** | command |
| `Gui` | command | method (of `Gui.Control`) |
| `Hotstring` | **function** | command |
| `Input` | command | method (of `Hotkey`) |
| `IsByRef` | **function** | method (of `Func`) |
| `IsLabel` | **function** | command |
| `LoadPicture` | **function** | command |
| `OnError` | **function** | command |
| `OnMessage` | **function** | command |
| `Random` | command | **function** |
| `RegDelete` , `RegRead` , `RegWrite` | command | **function** |
| `SetFormat` | command | method (of `Gui.Control`) |
| `Sort` , `SplitPath` | command | **function** |
| `StrSplit` | **function** | command |

**The v1.1 is a hybrid, and the rule of the hybrid is the name.** The old name
is a **command** and the new name is a **function** , and the two live in the
same dialect:

| The old name | The new name |
|---|---|
| `StringLen` (command) | `StrLen` (function) |
| `StringMid` (command) | `SubStr` (function) |
| `StringGetPos` (command) | `InStr` (function) |
| `StringReplace` (command) | `StrReplace` (function) |
| `StringSplit` (command) | `StrSplit` (function) |
| `StringTrimLeft` (command) | `Trim` (function) |
| `SetFormat` (command) | `Format` (function) |

**The arity is measured too, and it comes out of the same binary.** The count
of the parameters is what the binary complains about, and the complaint is a
different one for each case: *"requires at least N parameters"* and *"Too few
parameters passed to function"* say that the count is short, *"requires at
most N parameters"* and *"Too many parameters passed to function"* say that it
is long, and every other answer — a value that is not accepted, a name
that is not a variable, a label that does not exist — says that the
count was fine. A scan of the count gives the two bounds: `StrLen` is 1..1 ,
`InStr` is 2..5 , `SubStr` is 2..3 , `RegExReplace` is 2..6 , `FileRead` is
2..any , `MsgBox` is 0..any.

**The commands have no upper bound, and that is a fact of the v1.** The
parameters that a command does not need are ignored: `MsgBox, a, b, c, d, e`
loads. The table carries 255 for those, the way the table of the v2 carries
it for a function that takes any number of them.

This is what a dialect that is a **hybrid** looks like from the inside: the
v1.1 kept the command of the v1.0 and put the function of the v2 beside it.
The tree carries the names of the v2; the table of the v1 has to carry
**both** . And the tree has no row for a name that is a command *and* a
function — the table of the v2 already carries a name twice when it is
two things (`SendMode` is a command **and** a variable of the v2) , and the
table of the v1 follows that rule.

---

### 1.7 The errors of the v1, and how they are told apart

The v1 tells an error in two ways, and the tree has to tell them the same way.
Measured on the two binaries.

**A load-time error comes on stderr.** The script does not parse, the binary
writes the complaint on stderr with the exit code 2, and the line of the
failure is in it: `* (2) : ==> Missing ")"`. Nothing of the script runs.

**A runtime error is caught by `OnError`.** The v1 registers a callback —
`OnError("AhkErrorHandler")` , with the name of the function in quotes; the
old form, a label, is refused. The callback is called only for an error that
would otherwise show the dialog, and **it cannot be called for a load-time
error**: `OnError` cannot run before the script has loaded.

The callback receives **the thrown value**. When the value is an object, it
carries `Message` , `What` , `Extra` , `File` and `Line` , and the `Line` is
the line of the script that failed. The handler written *after* the script
gives the exact line, because the functions of a v1 script are hoisted:
measured, `ComObjCreate("NoSuch.ProgID.1.2")` on the line 2 reaches the
handler with `line=2`.

When the value is **not** an object — a thrown string — it carries no message
and no line: the value itself is the error, and the tree has nothing else to
say about it.

**The v1 is lenient, and the tree must be too.** These are not errors in the
v1, they are blank results: a variable that was never assigned, an index out
of range, a property that does not exist, and a division by zero. The
documentation says it of the last one: *"Division by zero yields a blank
result"*. Measured: `x / 0` in the v1 gives no error at all, while the same
line in the v2 throws *"Divide by zero."*.

**The v2, for the comparison.** The v2 has no handler that can be registered
before the script runs: the only way to take a runtime error is a `try`
around it. The object that is caught carries `Message` , `Line` and `Stack`
(the `What` is empty), and it has no methods — `e.GetClass()` opens the
error dialog itself. A load-time error of the v2 also comes on stderr, with
the exit code 2.

**The tool that measured this** is `ahk_error` , in the lab server
of the box : it runs the script under the real binary and returns what
it says, without waiting for the window to be read.

### 1.8 The windows, the sound and the waits of the v1

These were measured on the binary of v1.1.37.02, with the
machine of the measurement being Windows. Every rule here is a rule of the
v1 that the tree keeps.

**The enumeration of the windows.** The list that the `WinGet, out, List`
and the `WinGet, out, Count` give is the list of the windows that the
script sees, and the `DetectHiddenWindows` is what says it:

- with it off, the list is the windows that are visible and that the
  compositor did not cloak -- the windows without a title included, which
  the tree left out before;
- with it on, the list is every window of the machine -- the hidden ones,
  the ones without a title and the cloaked ones included.

The cloaked window is the one of another virtual desktop: the machine says
that it is visible and the user does not see it. The call that tells it
apart is the `DwmGetWindowAttribute` with the `DWMWA_CLOAKED`, and it is of
Windows Vista, so the tree resolves it at the run and the floor of the tree
-- Windows XP SP3 -- keeps working.

**The criteria of the titles.** The `ahk_class`, the `ahk_exe`, the `ahk_id`
and the `ahk_pid` name a window, and the grammar of them is the one of the
v2: the name of the criterion begins at the start of the text or after a
space, one space is consumed and the extra spaces are a part of what came
before, the value may have spaces and ends at the next criterion, the last
criterion of a kind is the one that counts, the class is compared with the
case and the executable without it, and a value that is not a number names
no window.

**The title that is the `A` alone is the window that has the focus.** The
rule is the macro of the v1 (source `window.h:30-31` of v1.1.37.02): the
title has to be the `A` and nothing else, and nothing else may be asked
for -- a text or an exclusion makes the `A` a plain title. Measured on the
binary of v1.1.37.02: the `WinExist("A")` answers the handle of the window
that has the focus (`0x2080564`), and the `WinExist("A", "zzz")` answers
`0x0`. The v2 has the same rule: measured on the binary of v2.0.33, the
`WinExist("A")` answers the identifier of that window (`34080100`).

**The last window that the script found.** The v1 keeps one window, and the
`WinGet, out, IDLast` without a title answers it. A window that a script
finds becomes the last one, and a window that is not found leaves it where
it was. The `WinExist` of a title that is not there answers `0x0`, and the
`WinGet, out, IDLast` of a script that found nothing answers the empty
text.

**The list of the windows is a pseudo-array.** The `WinGet, out, List`
writes the number of the windows in the variable of the caller and the
identifiers in the variables whose name begins with it, and the identifier
is in hexadecimal.

**The window under the pointer.** The `MouseGetPos` of the v1 writes four
answers: the place of the pointer, the window of the top level that is
under it, and the control that is under it. The third is the handle of
the window, and the fourth is the name of the control (`Button1`), or its
handle when the mode of the command asks for it (the bit 2). The bit 1
of the mode asks for the window of the machine alone, without the search
of the control. The search of the control is the one of the Window Spy:
the visible children of the window that hold the point, and the one whose
centre is the closest to the point wins when they overlap. Measured on
the binary of v1.1.37.02 (source/script2.cpp, `Line::MouseGetPos`).

**The waits.** The timeout is the third parameter of the `WinWait` of the
v1, and zero is half a second: `WinWait, title, , 0` waits half a
second, and `WinWait, title` with no timeout waits forever. The exclusions
are the titles of the windows that do not answer the wait, and
the `ErrorLevel` is zero when a window was found and one when the time ran
out. The title that is not written is the title of no window at all, and
the wait that talks about the absence of a window answers at once: measured
on the binary of v1.1.37.02, the `WinWaitClose` with no title answers at
once and leaves the `ErrorLevel` at zero.

**The sound.** The `SoundGet` of the v1 is `SoundGet, OutputVar, Component,
Control, Device`, and the component and the control have their defaults --
the `Master` and the `Volume`. The mixer of the machine is read by the
topology of the device, and the microphone is a part of the device that
plays, and not the master of the device that records. The failures have the phrases of
the v1: *"Can't Open Specified Mixer"* (the device that does not exist),
*"Can't Get Current Setting"* (the device that has no control),
*"Can't Change Setting"* (when the write failed), *"Component Doesn't
Support This Control Type"* and *"Mixer Doesn't Support This Component Type"*.

**O `Gui, Add`.** O v1 lê as opções do controle no terceiro parâmetro e o
texto no quarto: `Gui, Add, Button, , Ola` é um botão que diz "Ola", e
`Gui, Add, Button, Ola` é um botão cujas opções são "Ola" e que não tem
texto. O controle é nomeado pelo `ClassNN` dele ou pelo texto dele, e não
só pelo `ClassNN`.

**The tool that measured this** is under `egm-review/`: the comparisons
are `compare_the_hidden_windows.py`, `compare_the_criteria_of_the_v1.py`,
`compare_the_last_window_of_the_v1.py`, `compare_the_count_of_the_windows.py`,
`compare_the_timeout_of_the_wait.py`, `compare_the_exclusion_of_the_wait.py`,
`compare_the_sound_of_the_v1.py` and `compare_the_families_of_the_v1.py`.

### 1.9 The lines that continue, the sections and the lists

These four rules were measured on the binary of v1.1.37.02 and read in the
source of the v1 (`refs/AutoHotkey-v1.0`, the official `master`); the probes
came from the list of "borderline sketchy things" of `autohotkey-oofs`. **All
four are carried**, and `crates/ahk/tests/v1.rs` pins them.

**The line that continues the line of a command** (`script.cpp`, the switch of
the first character of the line, and `CONTINUATION_LINE_SYMBOLS` of
`script.h`). The starters are `< > = / | ^ , : . + - * & ! ? ~` and the words
`and` and `or`; `::`, `++` and `--` are not among them; a `.` and a `?` want a
space or a tab after them, or an `=`; a line that ends with a colon is not one
unless it begins with a comma; and a line that carries `::` is a hotkey or a
hotstring unless the two colons are inside a quoted text. The line is trimmed
at both ends, **a space is written before it unless it begins with a comma**,
and the blank lines and the lines that carry only a comment between the two are
skipped. A comma of a line that continues is a delimiter like any other: the
`FileAppend, A` and `, B` and `, C` are three parameters.

**The section that a line joins** (`script.cpp`, the merge of the section). The
lines of the section are appended to the line above **with no separator** --
the `msgb` and a section whose lines join into `ox % A_UserName` make the
command `msgbox` --, the trailing whitespace of the line above is gone, the
leading whitespace of a line of the section goes away only with the option
`LTrim` (the v1 does not take the indentation of the first line away), the
lines are joined with the string of the option `Join`, **every comma of the
body becomes an escaped comma** unless the option `,` says otherwise, every
percent sign is escaped with the option `%`, and the escape character is
doubled with the option `` ` ``. The option that the v1 does not know is
ignored. A section inside a text that is not closed is merged as text as well:
the quote that closes the text may be inside the section.

**The list in parentheses** (`script_expression.cpp`, the `SYM_COMMA` of the
evaluation of the postfix array). The value of `(1, 2)` is **1**: the comma
discards the operand that was popped and keeps the leftmost one. **An item that
comes after the first may be an assignment** (`script.cpp`, the conversion of
the infix array): after a comma that separates statements, a `VAR =` becomes a
`VAR :=`, and the scan cascades to the right while the pattern repeats, so
`x := (a = 1, b = 2, c = b + 1)` leaves `a` empty, `b` at 2, `c` at 3 and `x`
at 0. The first item is never converted, a property, an index and a built-in
variable that the script may not write are not a `VAR`, and the comma that
separates the parameters of a function is not one of these commas.

**The comma that an escape carries.** Measured on the binary of v1.1.37.02:
in the text of a parameter of a command it is a literal -- the `FileAppend,
a`,b, *` writes `a,b` -- and in an expression it is a comma: the `(1`, 2)` is
1, the `f(1`, 2)` passes two arguments and the `{a: 1`, b: 2}` is an object
of two properties. The lexer makes a comma token of it whose column is the
column of the escape, and the parser does not cut a parameter of a command at
such a comma. The lines of a section carry these escapes, so a pure JSON text
in a section is an object.

**The modes of the parameters of the `MsgBox`** (`script.cpp`, the handling of
the `MsgBox`, and `util.cpp`, `IsPureNumeric`). With one delimiter or less, or
with a first parameter that is not a pure number, **every comma of the first
parameter is literal**: the `MsgBox, A, B` shows `A, B`. With three parameters
the parameters are the **options, the title and the text**, and with four whose
fourth is neither blank nor a number nor a deref that is followed by nothing
but a number -- and with more, unless the third is an expression -- the
parameters from the fourth on are a part of the third.

**Which fourth parameter is a timeout at all.** Measured on the binary of
v1.1.37.02. The source of the v1 that is cloned in `refs/AutoHotkey-v1.0` keeps
every fourth parameter that begins with a deref, and **the binary is
stricter**: a parameter that begins with a deref is the timeout only when what
comes after **that one** deref is a pure number or nothing but whitespace.
`%t%`, `%t% `, `%t% 1`, `%t%+1`, `%t% 0x10`, `%t% .5` and `%t% 1.5` are the
timeout; `%t% s`, `%t%%t%`, `%t% %t%`, `%t% 1 abc`, `%t% 1 2`, `%t% -1`,
`%t% 1e3`, `1%t%` and `x %t%` are a part of the text.

**The timeout of the fourth parameter** (`window.cpp`, `MsgBox`, and
`MsgBoxTimeout` of `application.cpp`). Measured on the binary of v1.1.37.02:
the fourth parameter is the time the box waits for the person, in seconds. The
number is read the way `ATOF` reads it -- a hexadecimal number is a whole
number, and the number at the front of a text is the number --, a time longer
than 2147483 seconds is that number, a negative time is a tenth of a second,
and the machine arms a timer of whole milliseconds, so a time shorter than a
millisecond is no timer at all. The box closes by itself when the time runs
out and it answers `Timeout`; the `ErrorLevel` is not touched. The v1 arms the
timer on the box from the window of the script (`SetTimer` on the dialog that
the enumeration finds, `FindOurTopDialog`), and the tree does the same: the
announcement of the dialog carries the time in its `lParam`, and the procedure
of the window of the messages arms the timer of the box. A host that asks for
the dialogs to answer themselves (`--auto-ok`) answers `OK` at once: no time
passes, so the box does not time out.

**The `IfMsgBox` reads the button of the last box** (`script.h`,
`ConvertMsgBoxResult`, and `script.cpp`, the `ACT_IFMSGBOX`). Measured on the
binary of v1.1.37.02: the condition holds when the button that was pressed is
the one that is named, a box that closed by itself is the `Timeout`, the case
of the letters does not matter and the spaces around the name are not a part of
it. A name that is not a button is the number zero, and so is a box that was
never shown, so the two hold together.

**The line that begins with a bracket that closes nothing.** Measured on the
binary of v1.1.37.02: a line whose first token is `)` or `]` -- and that does
not close a section -- is refused at the load with "This line does not contain
a recognized action." and the line itself, without its comment and without the
whitespace around it. The `)` alone, the `) x`, the `),`, the `))`, the `) + 1`
and the `] x` are refused, and so is the line that is inside a block, after a
label, after a hotkey and after a directive. A bracket that is not the first
token of its line is the "Unexpected" of the v1.

**The list that the end of the line does not close.** Measured on the binary of
v1.1.37.02: the line that comes after a line whose bracket is not closed is a
line of its own, unless it begins with a continuation line of the v1 -- the
`x := (1,` and the `, 2)` are one line, and the `x := (1` and the `+ 2)` are one
line. The line that holds no action is then the refusal, even when it comes
after the line of the bracket: the `x := (1,` and the `2)` is refused with the
`2)`, and the `x := (1` and the `)` with the `)`. The bracket that no line
closes is the "Missing" of the v1 when the lines that come after it are
actions.

**The name of a command ends at the first delimiter that is not escaped.**
Measured on the binary of v1.1.37.02: the escape that comes right after the name
of a command is a part of the name, so the `` FileAppend`, hi, * `` is the name
`` FileAppend`, `` and the `` FileAppend` , hi `` is the name `` FileAppend`  ``
-- both are lines that hold no action. The comma that follows the name of the
`` FileAppend, a`, b, * `` is not escaped, so the command writes `a, b`. A
section that comes right after the name of a command is appended to it with no
separator, so the `FileAppend` and the section `(,` / `hi` / `)` is the name
`FileAppendhi`, and the `FileAppend` and the section `( LTrim Join` / `, hi` /
`)` is the name `` FileAppend`, hi ``; a section with no content leaves the name
alone.

**The refusal of a line that holds no action names the lines that continue
it.** Measured on the binary of v1.1.37.02: the `zzz` and the `, yyy` are the
`zzz, yyy`, the `zzz` and the `+ yyy` are the `zzz + yyy`, the `zzz` and the
`, yyy` and the `, www` are the `zzz, yyy, www`, and the `zzz` and an action are
the `zzz`. A continuation line that begins with the delimiter is joined without
a space, and the whitespace at the start of it is not a part of the text.

**The escape character of the line.** Measured on the binary of v1.1.37.02:
the `#EscapeChar` changes the character that escapes, and the escape of a line
holds for every text of that line -- the parameter of a command, the value of a
legacy assignment, the delimiter of the `Loop, Parse`, the string of the option
`Join` and the lines of a section. With a `#EscapeChar \`: the
`FileAppend, a\b, *` writes `a` and a backspace, the `` FileAppend, a`b, * ``
writes the backtick, the `FileAppend, a\\b, *` writes `a\b`, the
`FileAppend, a\%b, *` writes `a%b`, the `FileAppend, a\, b, *` writes `a, b`
-- the comma that the escape carries does not separate the parameters --, the
`x = a\b` leaves `x` at `a` and a backspace, the `( Join\t` joins with a tab,
and the body of a section is read line by line: the `a\b`, the `c\d` and the
`e\f` of three lines write `a` and a backspace, `cd`, `e` and a formfeed. The
escape that carries a character that is not an escape of the v1 is the
character itself. The texts of the legacy `if` are read the same way: the
`if x = a\%b` compares with "a%b", the `if x contains a\%b` and the
`if x in a\%b` ask about "a%b" and the `if x between 1\2 and 20` asks about
"12" -- and the list of the `in` and of the `contains` is cut at every comma,
whatever the escape carries: the `if x in a\,b` is the two items `a\` and `b`.

The option of a section that doubles the escape is the backtick, and it doubles
the escape character of the line: with a `#EscapeChar ^` the body `a^^b` of a
section that carries the option writes `a^^b`, and with a `#EscapeChar \` the
body `a\b` of a section that carries the option writes `a\b`. An option that is
the escape character of the line is not that option, and the v1 ignores it:
the section that carries the option `\` writes the backspace of `a\b`. The
option that doubles the escape does not protect the string of the option
`Join`: the `` ( ` Join\, `` joins with a comma that separates the parameters.

The refusal of a parameter names the text with its escapes read: the
`` FileAppend, a, *, x`y `` names "xy", and with a `#EscapeChar \` the
`FileAppend, a, *, x\y` names "xy", the `x\\y` names `x\y`, the `` x`y ``
names the backtick and the `x\%y` names `x%y`. The percent sign that the escape
carries does not open the name of a variable: the `FileAppend, a\%b%c, *` is
refused with "a%b%c", and the `StringLen, out, a\%b` is refused with the name
"a%b".

**The text of the refusal of a section that is not closed.** Measured on the
binary of v1.1.37.02: the v1 names the text that the merge makes -- the line
above without its comment and without the whitespace that ends it, and the
lines of the section the way the v1 reads them: the commas are escaped with
the escape character of the line, the trailing whitespace goes away unless the
option `RTrim0` keeps it, the leading one goes away with `LTrim`, the comments
go away with `Comments`, and the lines are joined with the string of the option
`Join`. The `FileAppend,` and the section `(`, `a, b` that is not closed is
refused with "Missing \")\"" and the text `` FileAppend,a`, b ``; with a
`#EscapeChar \` the comma is escaped with the backslash; with the option `,`
the comma is not escaped; with the option `%` the percent sign is escaped; and
a body that carries an escaped comma is named with the two escapes that the
escaping of the comma makes. A section that is not closed after a directive is
refused the same way, with the line of the directive.

**The item of a list that is not there.** Measured on the binary of
v1.1.37.02: the v1 reads a list that holds the item that is not there -- the
`(1,,2)`, the `(,1)`, the `(1,)` and the `()` load -- and the value of the list
is blank. The items that come before the item that is not there run, and
nothing that comes after it in the line runs: the `(1, F(),, G())` runs `F()`
and not `G()`, and when the item that is not there is the first one of the
list, the item that follows it runs and the line stops there -- the
`(, F(), G())` runs `F()` alone and the `(,, F())` runs nothing. The call that
holds it is not made -- the `f((1,,2))` does not run `f`, and the `StrLen(())`
does not count -- and the command of the v1 runs with a blank parameter and
goes on with the parameters that come after it. The line that follows is a new
one. The list that holds nothing poisons the value that holds it: the line
goes on, and the value of what holds the list is blank. A continuation line
that begins with a comma inside the list of the arguments of a call is a part
of the list: the `f(1,` and the `, 2)` are the `f(1,, 2)`, which is refused
with "Blank parameter", and the `f(1,` and the `2)` are two lines.

**The text that the refusal of a call names.** Measured on the binary of
v1.1.37.02: it is the statement -- the lines that continue it are a part of it
(the `foo(1)` and the `, something` are the `foo(1), something`, and the
`foo(1)` and the `+ 2` are the `foo(1) + 2`), and the comment of the line is
not (the `foo(1) ; comment` is the `foo(1)`). A line that begins with a comma
is a line that holds no action: the `, something` is refused with "This line
does not contain a recognized action." and the text of the line.

**The place of the write of a name that the script builds.** Measured on the
binary of v1.1.37.02: the v1 decides with the table of the variables of the
function, and the table is made when the script loads. A name that the function
holds -- a parameter, a name it declares `local` or `static`, a name it names
anywhere in its body, even in a line that never runs, or any name when the body
is in the force-local mode -- is written in the scope of the function and the
global of the script keeps its value; a name that the function does not hold is
written in the scope of the script, and it is made there when it is not there
yet. A name that the function declares `global`, and any name when the body
assumes the scope of the script, is written in the scope of the script, and a
parameter and a static still win over the bare `global`. The body names a name
when it reads or writes it: the text of a parameter of a command that is the
name of a variable counts -- the `StringLen, n, x5`, the `StringReplace, out,
x5, a` and the `IfInString, x5, b` --, the call of a function of that name does
not -- the `x5()` --, and the text of an expression does not -- the `"%x5%"`.
The read of a name that the script builds follows the scope of the function and
never falls back to the script.

**The brace that closes nothing waits for the rest of the load.** Measured on
the binary of v1.1.37.02: the v1 does not refuse the line at once. It skips
the brace, reads the rest of the line as a statement of its own, and defers
the `Unexpected "}"` behind every other refusal of the load. The refusal of
the rest of the line comes first, and it names the rest of the line alone --
the `} x`, the `} 1 + 2` and the `} )` are refused with "This line does not
contain a recognized action." and the `x`, the `1 + 2` and the `)` --, then
comes the refusal of the lines that follow -- the `}` and the `)` is the `)`,
the `}` and the `x := (1` is the `Missing ")"`, and the `x := 1` and the
`y := 2 }` and the `)` is the `)` of the third line --, and only then the
brace. The rest of the line is a statement: the `} f()` is "Call to
nonexistent function." with the `f()`, and the `} lbl:` is the
`Unexpected "}"`. When nothing else refuses, the brace is the refusal and
nothing of the script runs -- the `}`, the `x := 1` and the `}`, the
`} x := 1`, the `}` and the `}` and the `}` of a function --, and the first
brace of the script is the one that is named. The lines that come before the
brace keep their own refusal: the `zzz` and the `}` and the `x := 1` is the
`zzz`. The hook of the dialect is
`the_stray_brace_waits_for_the_rest_of_the_load`, and
`crates/ahk/tests/v1_lote2.rs` pins it.

**The section that follows a directive joins the directive.** Measured on the
binary of v1.1.37.02: the section attaches to the line that comes right before
it -- the directive, and not the command --, and the merged line is read again
as a line of its own. A merged line that is still a directive is a directive:
the `#MaxThreadsPerHotkey 1` and the section `(` / `2` / `)` is the
`#MaxThreadsPerHotkey 12`, and it loads. A merged line that is not a directive
is a line that holds no action: the `#NoEnv` and the section `(` / `a, b` /
`)` is refused with `` #NoEnva`, b ``, the `#MaxThreadsPerHotkey` and the
section `(` / `1` / `)` with `#MaxThreadsPerHotkey1`, the `#Include` and the
section `(` / `body` / `)` with `#Includebody`, and a body that is an action
is refused as well. The text of the merge is the one the tree already makes
for the line of a command: the lines of the body are trimmed, the commas of
the body are escaped with the escape character of the line (with a
`#EscapeChar \` the comma is escaped with the backslash), the lines are joined
with a linefeed unless the option `Join` says otherwise, the comment lines and
the blank lines between the directive and the section are of no account, and
the text that follows the parenthesis that closes the section is a part of the
merged line. An empty body leaves the directive alone, and the command of the
line above runs. The refusal of the merged line comes after the refusals of
the lines that come before it -- the `zzz` and the `#NoEnv` and the section is
the `zzz` --, so the parser makes it and not the lexer: the lexer reads the
merged line when the dialect asks it to (`the_directive_is_read_by_the_parser`)
and the parser refuses the name that the dialect does not carry, naming the
merged line. `crates/ahk/tests/v1_lote2.rs` pins it.

**The label that a `gosub` names is checked when the script loads.** Measured
on the binary of v1.1.37.02: the v1 refuses a `gosub` whose target is not a
label of the script **at the load** -- "Target label does not exist." with the
name after it --, so nothing of the script runs, not even the lines before it,
and a `try` around the `gosub` does not take it. The name of a function, the
name of a method of a class and a name that no label has are all refused, and
the order of the declaration changes nothing. The refusal comes after the
refusals of the lines of the script -- the `gosub f` and the `f() {` and the
`zzz` is the `zzz` --, and the jump into a block that does not enclose it is
refused the same way: "A Goto/Gosub must not jump into a block that doesn't
enclose it." A `gosub` may leave a function, where a `goto` may not: the
`f() { gosub lbl }` with a label `lbl:` at the top of the script loads. A
hotkey is a label, and a label `f:` beside a function `f()` makes the `gosub`
run the label. The label that a substitution builds is not checked at the
load: the `gosub %x%` is refused when it runs, with the same message and the
name after it, and the lines before it ran; a name that is empty is refused
with the message alone. The rules are in `crates/ahk/src/v1/labels.rs`
(`the_refusal_of_a_gosub`), and the message of the run comes from
`the_message_of_a_label_that_is_not_there` of `crates/ahk/src/runtime.rs`,
which the v2 does not change; `crates/ahk/tests/v1_lote2.rs` pins it.

**The failure of a command at run time throws inside a `try`.** Measured on
the binary of v1.1.37.02: inside a `try` the v1 throws an error that a `catch`
takes -- the `What` is the command, the `Message` is the value of the failure
and the `Extra` is empty --, and outside a `try` it only sets the
`ErrorLevel`. The `DllCall` of a function that is not in the library is `-4`,
of a library that is not there is `-3` and of a type that is not a type is
`-2`; the `FileOpen` of a file that is not there is "Failed to open file.";
and the `FileRead`, the `SoundPlay` and the `Drive` of something that is not
there are `1`. The rule is `the_exception_of_a_command` of
`crates/ahk/src/v1/mod.rs`, and `crates/ahk/tests/v1_lote2.rs` pins the five
commands inside a `try` and outside one.

The `FileAppend`, the `FileDelete`, the `Run` and the `RunWait` throw the same
way, and `crates/ahk/tests/v1_rest.rs` pins them. Measured on the binary of
v1.1.37.02: the `FileAppend` that could not write -- into a folder that is
not there, and with no file at all -- and the `FileDelete` of a file that is
not there throw with the `Message` `1`, the `Extra` empty and the `Line` of
the command, and the `ErrorLevel` is not set at all, so it is zero after the
`catch`; outside a `try` the `ErrorLevel` is one. The `FileDelete` of a
pattern whose folder cannot be read does not throw and does not stop the
script -- the `ErrorLevel` is zero, inside a `try` as well. The `Run` and the
`RunWait` that could not start the program throw with the `Message` "Failed
attempt to launch program or document:" and the action and the params between
angle brackets on the lines under it -- the `Action: <nothere.exe>` and the
`Params: <>` -- and with the reason of the machine in the `Extra`; outside a
`try` the same text stops the script, with the reason after "Specifically:";
and the options that say "useerrorlevel" make the failure a value: nothing is
thrown, the script goes on and the `ErrorLevel` is the word `ERROR`. The
action is the target up to the quote that closes it when the target begins
with a quote, and up to the end of the first word that holds a point when it
does not.

**The `` `0 `` of the v1 is the digit `0`.** Measured on the binary of
v1.1.37.02: the `FileAppend, a`0b, *` writes `a0b`, the `(1 `0)` is the text
`10`, and the fourth parameter of the `MsgBox` -- the time the box waits --
reads the digit, so the `` `0 `` answers what the `0` that is written
answers. Only the v2 reads the `` `0 `` as the character NUL.
`crates/ahk/tests/v1_rest.rs` pins it.

**The state of each one of these.**

- The **options** of the `MsgBox` of the v1: the first parameter is a text of
  the command and the box of the tree reads a number, so the box always shows
  the OK button. Measured on the binary of v1.1.37.02: `MsgBox, 4, T, hello`
  shows the `&Yes` and the `&No` buttons, and the tree shows `OK`.
- The **poison of the item of a list that is not there** is carried, and
  `crates/ahk/tests/v1_poison.rs` pins it: the operand that comes after a
  list that holds nothing runs and the line stops there -- the `() + F()`
  runs `F()`, and so do the `() * F()`, the `() . F()`, the `() = F()`, the
  `(() + F())`, the `() + F() + ()`, the `() . f.Method()` and the
  `() + f.Method()` --, the `&&` and the `||` of a hole on the left answer
  the truth of the right side and the line goes on (`() && 0` is `0`,
  `() && 1` is `1`, `() || 0` is `0`), and the `?:` runs the `then` and the
  line goes on (`() ? F() : 1` runs `F()`). The flag of a line of a function
  that holds a hole does not differ. The line that holds a hole **collapses**
  as well, and `crates/ahk/tests/v1_rest2.rs` pins it: the statements that
  come before the poisoned one run, the poisoned one writes nothing, nothing
  that comes after the comma runs, and the value of the poisoned expression
  goes to the first target -- the `&&`, the `?:` and a plain list run nothing,
  and the `||` and the `+` run the operand that follows. The collapse is
  carried for a line with one hole and two targets that are plain names of
  variables. The call whose argument is a hole is carried as well, and
  `crates/ahk/tests/v1_call_hole.rs` pins it: a call through a value and a
  method call -- the `g.Call(1,,2)` and the `f.Method(())` -- never answer an
  error of arity, and the call is made when every parameter without a default
  has a value; when it is not made the answer is the empty text and the line
  goes on, the parameters before the hole are bound, the ones from the hole
  on take their default, and the array of the rest takes every item from its
  place. An argument that poisons the line makes the call not be made and
  nothing after it in the line runs; in a method and in a `g.Call` the
  arguments that follow still run, and in a call that is written they do not
  -- the `K((), F())` runs `F()` and the `K((1,,2), F())` runs nothing. What
  is left of it: the item that is absent in the array of the rest (the `for`
  skips it and the `Length()` counts it in the v1, and the tree writes the
  empty text), the collapse of a line whose operand is syntactically absent
  -- the `y := 5, x := 1 +` gives `y` at 10 in the v1 --, and the calls that
  were not measured: through a value that is not `.Call`, a built-in through
  `.Call`, and a spread beside an argument that poisons the line.
- The **order of a refusal of the load and of a line that holds no action** is
  carried, and `crates/ahk/tests/v1_order.rs` pins it: the v1 reports the
  first by the order of the lines, so the lexer no longer refuses an unknown
  directive of the v1 while it reads the lines -- the parser refuses it, and
  a `)` line, a `zzz` line, a merged directive line and a text that is not
  closed that come before it win. The text the refusal names is the line as
  it was written, without its comment, with the lines that continue it and
  with the text of a section. The v2 and the v2.1 keep refusing the unknown
  directive while the lines are read. What is left of it: a refusal of the
  *reading* on a line that comes after an unknown directive now passes in
  front -- the `#NoSuchDirective` and the `#Warn, Bogus`, whose text was
  already wrong --, and the `#NoSuchDirective` before an `#Include` of a
  file that is not there, which the runner reports as the include.
- The **name of a variable in a parameter that wants a number** is carried,
  and `crates/ahk/tests/v1_names.rs` pins the seven sub-cases (3a-3g).
  Measured on the binary of v1.1.37.02: the name that carries an escaped
  backtick -- the ```` Sleep, a``b ```` -- is refused with "The leftmost
  character above is illegal in an expression." and the symbol that follows
  the escape; the name of 253 characters loads and the name of 254 is
  refused with "Variable name too long." and the name, in an expression, in
  a parameter, in a call, in an index, in a `local` and in a `%name%`, and
  a line that begins with such a name holds no action and names the whole
  line; the percent sign that opens no name in a forced expression -- the
  `FileAppend, % a%b, *`, the `% %%` and the `` % a`b%c `` -- and in a
  parameter that wants a number opens a name; an output parameter, and an
  input one of the `Sort` and of the `If*`, may not begin with the percent
  sign and a space -- the `` StringLen, % a`b, out `` is refused with
  "Unexpected %"; the operand that holds a point and a percent sign -- the
  `Sleep, a.b%c` -- is `Ambiguous or invalid use of "."` with the text from
  the first point to the end of the operand; and the legacy assignment
  `` x = % a`b `` is read as a forced expression -- the `x = % 1+1` is `2`,
  the `x = % f()` runs `f()`, the `x = % "ab"` is `ab`. The order of the
  checks is the one of the binary: **the length of the name comes before the
  illegal character**, and the percent sign and the point come before the
  length. A name of 254 characters is refused in the name of a function, in
  the parameter of a function and in the name of a hotkey as well -- "Function
  name too long.", "Variable name too long." and a line that holds no action
  -- and 253 loads. An expression whose operand is not there after an operator
  that wants a number -- the `x = % "a"+` -- is the empty text, as every
  other expression that holds an operand that is not there. What is left of
  it: the `x := "a"++` and the `x := a["a"+]`, which the v1 loads with the
  empty text and the tree refuses, and the `x := "a" .`, which the v1 refuses
  with `Ambiguous or invalid use of "."` and the tree loads.
- The **failure of the other commands at run time** is carried, and
  `crates/ahk/tests/v1_poison.rs` pins it. Measured on the binary of
  v1.1.37.02: the `FileInstall`, the `FileCreateDir`, the `FileCopyDir`, the
  `FileMoveDir`, the `FileRemoveDir`, the `FileCopy` and the `FileMove`
  throw inside a `try` -- the `What` is the command, the `Message` is `1` or
  the number of the files that failed, the `Extra` is empty and the
  `ErrorLevel` is not written at all --, and the `FileSetAttrib` and the
  `FileSetTime` throw when there is no file of the loop and answer the
  `ErrorLevel` `0` when the name names nothing. The `FileRecycle` throws the
  same way -- the file that is not there, and the folder of a pattern that
  cannot be read -- and answers the `ErrorLevel` `0` when the pattern matches
  nothing; a `FileRead` that throws does not write the `ErrorLevel`; and the
  first parameter of a `FileSetAttrib` may not be blank, which the v1 refuses
  at the load. `crates/ahk/tests/v1_rest2.rs` pins them.
- The **patterns that the `RegExMatch` takes and the tree does not**: the
  message of a compile error is the one of PCRE -- `Compile error <code> at
  offset <offset>: <text>`, the offset in the units of UTF-16 -- and the
  tree refuses what the official refuses. What is left is the other way
  round: the Unicode properties (`\p{L}`), the verbs of PCRE (`(*ACCEPT)`),
  the calls, the conditions and the callouts (`(?1)`, `(?C1)`), and a range
  that ends in a class (`[a-\d]`). A repetition of a width of zero
  (`(?=a)*`) compiles and runs away in the matcher. The property `\p{Any}`
  and its negation `\P{Any}`, and the verbs `(*SKIP)` and `(*SKIP:name)`,
  are carried: `crates/ahk/tests/v1_rest.rs` pins them. Measured on the
  binary of v1.1.37.02 the `\p{Any}` holds the newline that the `.` refuses
  and a code point outside the BMP, and the `\P{Any}` holds nothing; the
  `(*SKIP)` answers what the `(*PRUNE)` answers on every template that tells
  them apart, and the `(*SKIP:name)` and the `(*SKIP:)` do nothing. The
  `(*COMMIT)` and the `(*THEN)`/`(*THEN:name)` are carried as well, and
  `crates/ahk/tests/v1_regex_rest.rs` pins them: the `(*COMMIT)` ends the
  search when what follows it does not match -- filtered by the first
  character that the compiler of PCRE finds, so `(*COMMIT)b` in `aab` still
  answers the position 3 -- and it keeps the alternatives that come after the
  verb; the `(*THEN)` answers what the pattern without it answers while no
  choice was made before it, and goes on with the next alternative of the
  group that comes after it. A range that ends in a class -- `[a-\p{Any}]` --
  holds every character. A lookbehind whose length is not fixed is refused
  with `Compile error 25`, and the offset is the parenthesis that closes the
  branch of the top level that offends; the calls that are deferred answer
  the error 15 or the error 25 the way the v1 answers them. The classes
  follow the ASCII tables of the v1: `\w` and `[:word:]` are ASCII, `\s` is
  the space and the tab, the line feed, the form feed and the carriage return
  (without the vertical tab), `[:space:]` is the ASCII `isspace`, `\v` is
  the five line breaks and U+0085, U+2028 and U+2029, and `\b` and `\B`
  follow the ASCII `\w`. `crates/ahk/tests/v1_regex_rest2.rs` pins them. The
  `(*UCP)` and the Unicode properties stay refused: they ask for the tables
  of the general categories and of the scripts, which the engine does not
  carry -- measured, the `(*UCP)\d` holds U+0663 and the `\d` does not, the
  `\p{L}` does not hold U+0345, U+05B0, U+0E31 or U+2160 while
  `char::is_alphabetic` holds them, and the `\p{Z}` holds U+180E and does
  not hold the tab. What is left: the caseless outside the ASCII (the v1
  uses the `UCD_OTHERCASE` of an old Unicode and the tree folds only the
  ASCII), the `ov` of a character outside the BMP, the convention of the
  newline (`(?m)^b` in `a\nb` answers 0 in the v1 and 3 in the tree), and a
  few corners measured and not carried -- the `\k<name>` that is nowhere
  (error 15 of the pre-scan), the `[\b]` that is a backspace, the `\h`, and
  `(?<=(?:a){65535})c` that the v1 refuses with the error 20.

### 1.10 The hotkeys that click themselves

The seventh item of the list of "borderline sketchy things" of `autohotkey-oofs`
says that a script can click its own hotkeys: a `SendInput, a` that the script
sends itself fires the `~a` of the same script, which sends `bb`, which fires
the `~b`, and so on.

**Measured on the binary of v1.1.37.02: it does not happen, and the tree does
what the v1 does.** The probe is the chain of the list, bounded to ten firings,
and every firing would be written to a file beside the script:

| The way the first key is sent | v1.1.37.02 | The tree |
|---|---|---|
| `SendInput, a` in the auto-execute section | no firing | no firing |
| `SendInput, a` half a second later, by a timer | no firing | no firing |
| `#UseHook` and `SendInput, a` | no firing | no firing |
| `Send, a` | no firing | no firing |
| `SendEvent, a` | no firing | no firing |
| `SendPlay, a` | no firing, and the key did not reach the window either | no firing |

The keys that the probe sends are real, and they land in the window that has the
focus: the measurement gave the focus to a window of its own and refused to run
when that window was not the one of the focus, so nothing was written into the
window that a person works on. The harness of the measurement is
`scripts/measure-the-chain-of-the-hotkeys.ps1`, and it is not part of the gates:
it takes the focus of the desktop for a few seconds.

### 1.11 The `throw` of the v1, and the `What` of an error

**The `throw` without a value is a new exception.** Measured on the binary of
v1.1.37.02: the `What` is "Throw", the `Message` is "An exception was thrown.",
the `Extra` is empty, the `Line` is the line of the `throw` and the `File` is
the file of the script -- in the auto-execute section, in a function that
catches it, in a function whose caller catches it, and in a function whose
caller's function catches it. It does not throw again what a catch took: the v2
does, and the tree did that in the v1.

**The `What` of an error is the name of the thing that failed, and never the
name of the function it is in.** Measured on the binary of v1.1.37.02: the
`What` is the `FileAppend`, the `RegExMatch`, the `DllCall`, the `FileOpen`, the
`SoundPlay`, the `FileRead`, the `Drive` or the `Throw`, and a value that
carries none keeps none -- the `throw` of a string or of an object leaves the
`What` empty, and a value that is thrown again keeps its own. The v2 puts the
name of the thing that threw in the `What` of an error that carries none, and
the tree did that in the v1 too.

---

← [AutoHotkey v1 dialect plan](ahk-v1-dialect.md) | Next: [Implementation phases](v1-phases.md)
