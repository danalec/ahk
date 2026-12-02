# What is missing in the v1 and in the v2

> **Measured.** The state of the tree is the one, on top of
> the head of the branch `master`, with the runner built by
> `cargo build --release -p ahk-cli` (`target/release/ahk.exe`). The numbers
> come from the tree itself: `ahk --surface --dialect=v1` and
> `ahk --surface --dialect=v2`, and the comparisons are
> `egm-review/run_all_comparisons.py`, which runs the script in the binary of
> the dialect and in the tree, and puts the two answers side by side. The
> loads of the v1 are measured by `scripts/sweep-v1-loads.py`.

> **Current state.** The reference binary is **v2.0.33** (the version
> the v2 dialect targets). The committed differential harness
> (`scripts/differential.py`, default `--engines real,rust`) measures
> **119/119 MATCH, 0 gaps, 0 errors** against real v2.0.33; Keysharp is an
> optional third opinion, not the default. The **Windows backend** carries
> every one of the 392 methods of the desktop whose body in the trait
> refuses: the shortcut and the trash are behind the macro of the files, and
> the state of a joystick and the flag of the timers are carried now. The
> hook of the input is carried too: the low-level hook of the machine
> (`SetWindowsHookExW` with `WH_KEYBOARD_LL` and `WH_MOUSE_LL`).
> The **Linux backend**
> gained its own equivalents where Windows has none: the object model of the
> session is **D-Bus** (`DBusObject`, not COM), messaging/events are X11
> client-messages and the event queue, `read_memory` is `/proc/self/mem`, and
> the GUI/menus, lock lights, cursor, work area and wheel are carried. See
> [the desktop backend](desktop-backend.md) and the v2 quirks the tree does not
> reproduce in `egm-review/reports/v2-quirks.md`.

This report has two parts: the **names** (what the surface of each dialect
carries) and the **behaviour** (what the tree does with the scripts that the
binary accepts). The names are counted by the tree; the behaviour is measured
against the binaries — the v1.1.37.02 and the v2.0.33.

## The summary

| | The v2 | The v1 |
|---|---|---|
| The names of the surface | 843 | 474 |
| Answer with a value | 843 | 474 |
| Refused with a reason | 0 | 0 |
| Pending (not carried yet) | 0 | 0 |
| The refusals that are not the machine's | 0 | 0 |
| The behaviour that differs from the binary | 0 measured | 0 measured |

The two dialects are close to done. What is left is small and is written
down here with the evidence that says it is missing.

## 1. The names

### 1.1 No name of the surface is refused for lack of implementation

The `ObjBindMethod` was the last name of the surface of either dialect whose
refusal was not the machine's, and it is carried now: the tree binds the
method of an object, and the value of it is of the class `BoundFunc`. The
name of the method is not checked when the binding is made -- the
`ObjBindMethod(t, "Nope")` is made, and the call of it fails -- and the call
of the value calls the method with the object as its `this`.

No name of either surface refuses with *"this runtime does not carry that
name yet."* any more, and the pending table of the two dialects holds the
header that explains them and no name.
### 1.2 The refusals that are the right answer

Every refusal of the tree is the machine's, not the tree's. The table below is
measured on the tree itself: the state of every name of the
two surfaces, with the reason that the state carries.

| The reason | The v2 | The v1 |
|---|---|---|
| *this is a name of Windows, and this desktop is not Windows.* | 0 | 0 |
| *this desktop does not know the address of the network of the machine.* (`A_IPAddress1`) | 0 | 0 |
| *this name is about Windows, and this machine is not.* (`A_OSType`) | 0 | 0 |
| *this runtime runs one script in one thread, and it cannot start another.* (`Thread`) | 0 | 0 |
| **the total of the refusals of the surface** | **0** | **0** |

The ninety-seven refusals that the v1 carried are gone. They were the
ninety-four names of Windows -- the COM (`ComObjCreate`, `ComObjGet` and the
rest of them), the windows of Win32 and their controls (`WinGet`,
`ControlGetText`, `Menu`), the registry (`RegRead`), the drives (`Drive`),
the sound of Windows (`SoundGet`), the tray (`TrayTip`), the shortcut and
the recycle bin of Windows (`FileCreateShortcut`, `FileRecycle`), the process
of Windows (`Process`), the message loop (`OnMessage`, `PostMessage`) and
the GUI of Win32 (`Gui`, `Progress`, `StatusBarGetText`) -- and the three
that are about the machine (`A_IPAddress1`, `A_OSType` and `Thread`).

The reason they are gone is that the machine of the measurement is Windows:
the host is `MINGW64_NT-10.0-26300`, the CLI picks the `WindowsDesktop`, and
the tree talks to the real APIs. The names of Windows are carried as
adapters of the v2 runtime and of the desktop of the box, with the shape of
the v1: the `Output` parameter of the v1 becomes a reference, the answer of
the v2 is written into it, and the failure of the v1 is a note and not a
stop of the script.

Two of them are still refused at the run, and the refusal says why:

- the `RegisterCallback` is carried at the load and refuses at the run: the
  tree does not manufacture machine code, and a callback of the machine
  needs a callable address;
- the `Thread, Interrupt` wants a second thread, and this runtime runs one
  script in one thread.

The rule of the plan is the one of `docs/ahk-v1-dialect.md` §7: *no name that
the dialect does and that the box can do should be in the refusal for lack of
implementation*. The table above is that rule checked: no refusal is for lack
of implementation. The names that the box *can* do -- the windows of X11, the
sound of PulseAudio, the processes of the box, the folders of the box -- are
the ones of the v2 that the tree already carries, and the v1 names of the
same families are carried the same way. That is a work of features and
not a work of defects: no script of the v1 is refused for a reason that the
tree could answer.

The two dialects have no pending name: the tables
(`crates/ahk/reference/ahk-v2.0.33.pending.tsv` and
`ahk-v1.1.37.02.pending.tsv`) hold the header that explains them and no name.

### 1.3 What the numbers of the surface do not say

The surface counts the *names*. Some of the names answer and their call does
not — this is written out in `docs/v2-capability-report.md`:

- The classes of the windows (`Gui`, `Gui.Control`, `Gui.ListView`,
  `Gui.StatusBar`, `Menu`) answer on Windows; on the Linux box they are
  carried through the GTK helper of the window, so the call is made and
  drawn there too (see `docs/desktop-backend.md`).
- The `ComObject` and the `ComValue` are the COM of Windows; on the Linux
  box the object model of the session is D-Bus (`DBusObject`), and the
  parts with no D-Bus equivalent refuse with the reason.
- The `BoundFunc`, the `Closure` and the `RegExMatchInfo` are classes that the
  runtime makes and a script may not make: the call answers *"Invalid base."*.

## 2. The behaviour

### 2.1 The harness

`egm-review/run_all_comparisons.py` runs thirty-six scripts of comparison,
more than six hundred cases. The differences that are left:

| The script | The cases | The different | What they are |
|---|---|---|---|
| `compare_v1_values.py` | 33 | 6 | The environment: `GroupActivate` (3), `GroupClose`, `GroupDeactivate` and `KeyHistory` are names of Windows, and `MouseClickDrag` needs the `grim` of the box. |
| `compare_v1_if_else_corner.py` | 15 | 3 | **The probe, not the tree.** The v1 writes to the console without a newline and the tree's report has one line per write; the probe joins the lines of the tree with a space and the writes of the v1 with nothing. Joined the same way, the two are the same. |
| `compare_v1_messages.py` | 26 | 1 | The environment: the hotkey that is written twice opens a dialog in the v1, and the tree refuses it with the reason of the box. |

So the harness finds **no difference of behaviour** between the tree and the
binaries that is not the machine.

### 2.2 The holes of the v1

**The quote that a string begins with** — *closed*. The name of
the v1 is permissive: it holds the quote, and the check of the name refuses
it. The tree ended the name at the quote, and the script that the v1 refuses
at the load was accepted.

Measured on the binary of v1.1.37.02:

| The script | The v1 | The tree |
|---|---|---|
| `x := ""a""` | refused at the load: *"The following variable name contains an illegal character:\n\"a\"\"\""* | refused at the load, with the same words |
| `x := ""a,b"",c"` | refused at the load: *"The following variable name contains an illegal character:\n\"b\"\"\""* | refused at the load, with the same words |
| `x := """"` | the text is `"` | the text is `"` |

The way of the v1 that works is `x := """a""b"""`, and the tree agrees with
the v1 on it. The hole was only for the scripts that the v1 refuses.

The work was in the check of the name and not in the lexer: the v1 reads the
tail of a list as symbols, and the name of each one of them is checked, and
the tree swallowed the complaint because the tail of the v1 is a text. The
parser asks the dialect now (`the_names_of_a_tail_are_checked`), and the
refusal of the v1 is in the parser.

The holes that the probes found after that one:

| The script | The v1 | The tree |
|---|---|---|
| `FileAppend, %A_Index%, *` | `0` | `0` |
| `x := a.b%c` | refused at the load: *"Ambiguous or invalid use of \".\"\n     Specifically: .b%c"* | refused at the load, with the same words |
| `x := a."b"` | refused at the load: *"This character is not allowed here.\n     Specifically: \"b\""* | refused at the load, with the same words |

The first one is a name of the v1 that is a number outside a loop, and it was
closed: the substitution of the v1 did not ask the runtime for
the variables that it owns. The other two are the complaints of the v1 for the
point and for the quote of a member, and they were closed on the same day.

The `A_LineNumber` and the `A_ThisFunc` were closed on the same day: the tree
did not write the line of the statement that runs, and the name of the
function that runs was an empty text in the dialect of the v1 and a failure in
the dialect of the v2.

**The point of the operand and the text of a member** -- *closed*.
The v1 reads the operand of an expression -- the text that goes from its first
character to the first character that ends it, and the point does not end it --
and it refuses the operand that has a point and a percent sign after the point,
before it refuses anything else of it. The name of a member may not be a text
either.

The work was in the parser: the tree computes the operand of the v1 now, and
it asks the dialect for the two refusals
(`the_refusal_of_the_point_of_an_operand` and
`the_refusal_of_the_text_of_a_member`), and the refusals of the v1 are in
`crates/ahk/src/v1/parameters.rs`. The closing percent sign of a name has to
be in the operand of the one that opens it, and that was the work of the
parser too.

**The `Loop Files` of the v1** -- *closed*. The v1 has two forms
of the loop of the files: the `Loop, <pattern>, <mode>` whose mode is a number,
and the `Loop Files, <pattern>, <mode>` whose mode is a set of letters. The
tree carried the first one and not the second one: the pattern of the files
was the word "Files" and the mode was the pattern.

**The `#Warn` of the v1** -- *closed*. The v1 has a `#Warn` of
its own, and its types are not the ones of the v2: the "UseUnsetLocal", the
"UseUnsetGlobal", the "UseEnv", the "LocalSameAsGlobal", the "ClassOverwrite",
the "Unreachable" and the "All". The modes are the "MsgBox", the "StdOut", the
"OutputDebug" and the "Off". The words of the refusal are the ones of the v2 --
"Parameter #1 invalid." and the source of the line, "Parameter #2 invalid." and
the text that was written.

The local that has the name of a global one is warned about inside a class as
well: the v1 names the method "A.m" and the v2 names the method of the prototype
"A.Prototype.m". The local of the v1 is a name that the function uses: the name
that it only reads is a local of it too, and the v2 reads the scope of the script
when the name is only read.

The tree carries all of them: the variable of the script that is read and
never written, the variable of a function that is read and never written, the
environment variable that is accessed, the local that has the name of a global
and the class that is overwritten.

The difference that stays: none. The v1 warns twice for a read that is the
value of an assignment, and the tree warns twice as well.

The number of the warnings of the v1 is the number of the times that it
materializes the empty content of the variable, and that depends on the
operator: the value of an assignment is materialized twice, and the value of
an object and the value of a comparison too. The tree warns once per
materialization, and the number of the materializations is the one of the
binary -- `scripts/measure-v1-warnings.py` measures the two side by side.

**The property with a getter of the v1** -- *closed*. The v1 has
the property with a getter, and the body of the getter is a block of commands:
the `return` of it is the value of the property. The tree refused the property
altogether, and the refusal was "Not a valid property getter/setter.\n
Specifically: get {". The v1 refuses the expression after the arrow, the getter
that is on the same line as the name, the body of the getter that is on the
line of the member, the member that has no body -- that one is a method of the
property, and the refusal is "Missing \"{\"\n Specifically: p.get()" -- and
the member that is static.

**The property with a getter of the v1** -- *closed*. The v1 has
the property with a getter, and the body of the getter is a block of commands:
the `return` of it is the value of the property. The tree refused the property
altogether, and the refusal was "Not a valid property getter/setter.\n
Specifically: get {". The v1 refuses the expression after the arrow, the getter
that is on the same line as the name, the body of the getter that is on the
line of the member, the member that has no body -- that one is a method of the
property, and the refusal is "Missing \"{\"\n Specifically: p.get()" -- and
the member that is static.

**The `%var%` of a variable that has no value** — *closed*. The v1 refuses the
line that asks for a variable that is blank with the `%` signs, and the thread
of the script ends with the refusal: *"This dynamic variable is blank. If this
variable was not intended to be dynamic, remove the % symbols from it."* The
tree answered the empty text, and the script went on.

Measured on the binary of v1.1.37.02:

| The script | The v1 | The tree |
|---|---|---|
| `x := %A_Gui%` and the `A_Gui` is empty | the thread ends with the refusal | `x` is the empty text, and the script goes on |
| a GUI is used and then `y := %A_Gui%` | the same refusal | `y` is the empty text |

The `A_Gui` of the v1 is empty in the two cases -- the binary of the v1
answers the same refusal after the script used a GUI -- and the hole was the
rule and not the variable: the write of a name that is blank inside a
function was refused by the tree with the same words
(`the_message_of_the_dynamic_write_inside_a_function`), and the read was the
one that was not refused.

The rule is in the source of the v1 (`source/script.cpp:9090`): the name that
the script builds and that is blank is a refusal, and the check is the one
that builds the name -- so the read and the write are refused, and the words
are the ones of the write. The tree carried the blank name as a legal name
(it has no letter in it, and the rule of the letters does not see it), and
the check of the blank name is a rule of its own now
(`the_blank_dynamic_name_is_refused`), which the v2 does not have.

**The state of a lock of the v1** — *closed*. The `SetCapsLockState`, the
`SetNumLockState` and the `SetScrollLockState` of the v1 check the state that
they are given when the script loads, and the word that is not one of them is
refused with *"Parameter #1 invalid."* and the word that was written. The
tree checked it when the command ran, and it refused the command that the v1
accepts: the state that is not written is not a refusal -- the v1 does
nothing with it.

Measured on the binary of v1.1.37.02 (source/script.cpp:6389 and
source/script.h:1819, `ConvertOnOffAlways`): the words that the v1 takes
are the words of the switch and the two that force the lock (*"AlwaysOn"*
and *"AlwaysOff"*), and the state that is not written leaves the lock alone
(source/script2.cpp:10869, `SetToggleState`).

The sweep of the loads is the instrument of the measure, and the families of
the locks are not among its differences any more.

**The words of the `ControlSendRaw`** — *closed*. The v1 refuses the
`ControlSendRaw` whose text to send is not there with *"Parameter #2
required"*, and the tree refused it with the words of the v2:
*"\"ControlSendRaw\" requires at least 2 parameters."*. The rule is in the
source of the v1 (source/script.cpp:6564-6568 of v1.1.37.02): the
`ControlSend` and the `ControlSendRaw` are the same case, and the text
that goes into the control has to be there. The tree carried the rule for
the `ControlSend` and not for the `ControlSendRaw` (the commit
`e5586a72`).

**The line of the refusal of a command** — *closed*. The v1 refuses a
command naming the line of it -- the `GetKeyState` of the fourth line of
a script is refused with "(4)" -- and the tree named the line of the next
one, because the parser is already in it when it refuses the command.
The report of the tree said the line five where the v1 said four, in the
six refusals that the tree makes after the statement is read: the number
of the parameters, the parameter that may not be blank, the name of a
variable, the percent sign of a parameter, the value that is not one of
the words, and the `else` that has no `if` before it (the commit
`dd760f2d`).

**The `KeyWait` of the v1** — *closed*. The v1 waits for the key to come
up -- the "D" of the second parameter waits for it to go down -- and the
"T" of it is the timeout in seconds, and the `ErrorLevel` is one when
the wait ran out. The tree refused the command: *"this runtime does not
keep the keys that are down, so it cannot wait for one."*

The box knows the keys that are down -- the `GetKeyState` of the tree
already asks it -- and the wait asks the same question again and again,
letting the timers of the script run between the questions, the way the
wait of the v1 does. The name of the key is checked when the script
loads, as the v1 does it.

Measured on the binary of v1.1.37.02 and on the tree:

| The script | The v1 | The tree |
|---|---|---|
| `KeyWait, a` | 0 ms, the `ErrorLevel` is zero | 0 ms, the `ErrorLevel` is zero |
| `KeyWait, a, D, T1` | 1000 ms, the `ErrorLevel` is one | 1000 ms, the `ErrorLevel` is one |
| `KeyWait, a, T1` | 0 ms, the `ErrorLevel` is zero | 0 ms, the `ErrorLevel` is zero |
| `KeyWait, a, X` | 0 ms, the `ErrorLevel` is zero | 0 ms, the `ErrorLevel` is zero |

The "L" of the options asks for the logical state -- the state of the key
as the script sees it -- and the tree does not keep it apart from the
physical one, the same as the `GetKeyState` of the v1.

**The failure of three commands of the v1** — *closed*. The
`SplashTextOff` with no splash, the `URLDownloadToFile` of a url that is
not one and the `WinMenuSelectItem` of a window that is not there are
failures of the v1 that the script goes on from: the `ErrorLevel` is the
one, and the thread of the script is not over. The tree ended the script
in the three cases.

Measured on the binary of v1.1.37.02 and on the tree:

| The script | The v1 | The tree |
|---|---|---|
| `SplashTextOff` | the `ErrorLevel` is zero | the `ErrorLevel` is zero |
| `URLDownloadToFile, a, b` | the `ErrorLevel` is one | the `ErrorLevel` is one |
| `WinMenuSelectItem, Nowindow, Item1, Item2` | the `ErrorLevel` is one | the `ErrorLevel` is one |

The `SplashTextOff` takes away the window that the `SplashTextOn` made,
and the tree remembers it: with no splash the command does nothing at
all, the way the v1 does it.

**The form of the handle of a window** — *closed*. The v1 writes the handle
of a window as a hexadecimal text -- the `0x77c0f70` -- and the tree
wrote it as a number in decimal. The v2 writes the number, and the tree
agrees with it there.

Measured on the binary of v1.1.37.02 and on the tree:

| The script | The v1 | The tree (before) | The tree (now) |
|---|---|---|---|
| `Gui, +hwndH` and `SubStr(H, 1, 2) = "0x"` | yes | no | yes |
| the `MouseGetPos` and the window under the pointer | yes | no | yes |

The rule is in the source of the v1 (source/var.cpp of v1.1.37.02,
`Var::AssignHWND`): the handle is stored as a hexadecimal text, "for
backward compatibility, tradition, and the fact that operations involving
HWNDs tend not to be nearly as performance-critical as pure-math
expressions". The `HwndToString` of source/util.h writes the `0x` and
the number in base sixteen.

The tree had the two forms at once: the `GuiControlGet` of the handle
wrote the hexadecimal one, and the `+hwnd` of the `Gui` and of the
`Gui, Add` wrote the number. The places that carry it now are the
`+hwnd` of the `Gui` and of the `Gui, Add`, the third output of the
`MouseGetPos` and the fourth one when the mode asks for the handle of
the control.

**The differences that the sweep of the loads still finds.** The sweep
(`scripts/sweep-v1-loads.py`) runs every command of the table of the
reference -- the one that was measured on the binary of v1.1.37.02 -- with
zero to five parameters through the binary and through the tree, and it says
the ones whose complaint is not the same. It is the instrument of the
behaviour of the v1 that the names do not cover, and it finds no difference
at all: the 160 commands that it runs answer the same thing in the binary
and in the tree.

The parameters are the ones of that table too -- an `Output` is a variable
of the script and a `Value` is a text -- so that a line that is legal in
the binary is legal in the tree, and the difference that the sweep finds is
the difference of the behaviour and not the difference of a call that one
side refuses.

The commands that touch the machine are left out: they type, they press a
key, they move the mouse, they close a window, they write in the registry,
they wait for the user. The commands that write a file are not among them:
every case of the sweep runs in a folder of its own, so the file of one
case is not the file of the next.

What is left of the waits is not a difference of the sweep: the v1 waits
without an end, and the tree waits sixty seconds -- the wait is bounded so
that the runner of the tree can stop it.

The families of the locks were in the list and are not any more (the commit
`8030aac0`), the name dinâmico vazio was in it too (the commit
`76a2e1d3`), the words do `ControlSendRaw` (the commit `e5586a72`), the
`KeyWait` was the last one (the commit of the same name), the failure
of the three commands that go on was the last family (the commit of the
same shape), and the `WinWaitClose` with no title was the last one (the
commit `cbb0d339`).

### 2.3 The holes of the v2 that are known

**The nested classes of the GUI** — *closed*. The classes of the controls of
a window are nested classes of the class `Gui`, and a script reads them
as values: `Type(Gui.Control)` answers "Class" on the binary of v2.0.19
and on the binary of v2.0.33, alike.

The tree refused them all: `Type(Gui.Control)` was refused with
*"This value of type \"Class\" has no property named \"Control\"."* — and
so was every one of the twenty-five the binaries carry:

| The class | The binaries | The tree |
|---|---|---|
| `Gui.Control`, `Gui.List`, `Gui.ListBox`, `Gui.ListView`, `Gui.TreeView`, `Gui.StatusBar`, `Gui.Button`, `Gui.CheckBox`, `Gui.ComboBox`, `Gui.Custom`, `Gui.DDL`, `Gui.DateTime`, `Gui.Edit`, `Gui.GroupBox`, `Gui.Hotkey`, `Gui.Link`, `Gui.MonthCal`, `Gui.Pic`, `Gui.Progress`, `Gui.Radio`, `Gui.Slider`, `Gui.Tab`, `Gui.Text`, `Gui.UpDown`, `Gui.ActiveX` | a class | a class |

(`Gui.Menu` is not one of them: the binaries refuse the name too, and the
tree carries its methods in the table of the class.)

The classes are carried now: the class value of the `Gui` owns them, and
`Type(Gui.Control)` answers "Class". Each one has the base that the
binary gives it — the `Gui.ListBox`, the `Gui.ComboBox`, the `Gui.DDL`
and the `Gui.Tab` derive from the `Gui.List`, and the `Gui.List` and the
rest derive from the `Gui.Control` — and the prototype of each one owns
the members of it and the ones of its base. The call of one of them is
refused with *"Invalid base."*, the way the call of the `File` and of
the `Func` is refused.

The tables of their methods were read out of the binary,
and the tree was carrying the wrong ones: the row of the `Gui.ListView`
was the table of the `Gui.TreeView`, and the row of the `Gui.StatusBar`
was the table of the `Gui.ListView`. The `Gui.Control` carried the
`Add`, the `Choose` and the `Delete`, and they are the names of the
`Gui.List`; the `UseTab` and the `SetFormat` are the names of the
`Gui.Tab` and of the `Gui.DateTime`. The tables of the tree are the ones
of the binary now.

The gap was **the same in the two releases**: it was a hole of the tree
and not a change of the dialect. The move to the v2.0.33 is in
`docs/v2.0.33-changes.md`. The instruments of it are
`scripts/probe-classes.py` and `scripts/probe-gui-classes.py`.

**`ObjBindMethod`** — *closed*. The tree binds the method of an
object, and the value of it is of the class `BoundFunc`. The call of it calls
the method with the object as its `this`, and the name of the method is not
checked when the binding is made.

**The `A_LineNumber` and the `A_ThisFunc` of the v2** — *closed*.
The tree did not write the line of the statement that runs, and it refused the
two names with *"This global variable has not been assigned a value."*. The
runtime writes them now, and they are seen in a function.

**The warnings of the v2** — *closed, for the "Unreachable" and
the "VarUnset"*. The `#Warn` takes the type of the warning and the mode of it,
and the type that is not one of them is refused at the load with "Parameter #1
invalid." and the source of the line, and the mode that is not one of them
with "Parameter #2 invalid." and the text that was written. The warning of the
line that never runs is of the line that comes right after the statement that
leaves the level, and it is computed before the script runs. The warning of
the variable that is read and never written is given when the variable is
read, and before the failure of the run.

The tree has no dialog, and the warning goes to the report: the report has the
warnings of the script, and the mode of the "StdOut" writes them to the
standard output as well. The type that was left — the "LocalSameAsGlobal" —
is carried too: the local that has the name of a global one is warned about
when the script is read.

The warning of the variable that is read and never written is given when the
script is read, and not when the variable is read. The v2 measures it as the
binary measures it: the `if 0 { x := nope }` is warned about, and the name that
the scope writes is not warned about.

**The body of the getter of the v2** — *closed*. The body of the
getter and of the setter that is a block is a scope of its own: the `return` of
it is the value of the property, and the name that it writes is a local of it.
The tree refused the `return` with "Return's parameter should be blank except
inside a function.". The getter that is on the same line as the name and the
body of the getter that is on the line of the member are refused, and the
`this` of a class is not a variable that the warning of the "VarUnset" names.

**The second parameter of the `Loop Read` of the v2** — *closed*.
The v2 does not open the file of the second parameter when the loop begins:
the file that is not there is not made, and the one that has text keeps it.
The `FileAppend` of the body writes to it, and the tree does the same.

**The mode of the `Loop Files` of the v2** — *closed*. The mode
is a set of letters -- the "R" walks into the folders, the "D" and the "K"
give the folders, the "F" and the "V" give the files -- and the spaces and
the tabs between them are ignored. The letter that is not one of them is
refused when the loop runs, and the "A" is not one of them: the tree took it
and gave the files and the folders, and the v2 refuses it with a dialog.

### 2.4 What is not a hole

- The **names of Windows**: none of the names of the v1 and none of the
  names of the v2 is refused for it. The tree talks to the real APIs on a
  machine of Windows, and the refusal that is left is at the run and names
  the capability that the tree does not have.
- The **groups** (`GroupActivate`, `GroupClose`, `GroupDeactivate`), the
  **`KeyHistory`**, the **`MouseClickDrag`** (the `grim` of the box), the
  **`Send`** (the uinput of the box) and the **hotkey written twice** (the
  watcher of the box is a Linux device).
- The **encoding of a file**: the tree knows UTF-8 and UTF-16, and the v2
  knows the code page of the machine (the working notes of the tree).
- The **exclusions of the `WinGetTitle`**: the third and the fourth
  parameters of the command are the title and the text that the window may
  not have, and the tree refuses them with "the text of the window and the
  exclusions are not carried yet.". The desktop of the box has no text of a
  window, and the refusal is the same one of the v2. The sweep of the loads
  of the v1 (`scripts/sweep-v1-loads.py`) does not find it among the
  differences of the tree, which are the table of §2.2.

### 2.5 The windows, the sound and the waits, closed

The machine of the measurement is Windows, and that opened the families that
the box of a Wayland session cannot reach. What follows is what the binaries
say and what the tree says now. Every number of the tables was measured on
the binary of the dialect, and every comparison has a script under
`egm-review/`.

**The enumeration of the windows** — the rule is one for the two dialects,
and it was measured with the `DetectHiddenWindows`:

| The setting | The list is |
|---|---|
| Off | the windows that are visible and that the compositor did not cloak, the ones without a title included |
| On | every window of the machine, the hidden ones, the ones without a title and the cloaked ones included |

The tree had two holes: it left the windows without a title out of the list,
and the cloaked ones were not told apart from the visible ones. The
`IsWindowVisible` is not enough for the second, because a cloaked window
still says that it is visible: the `DwmGetWindowAttribute` with the
`DWMWA_CLOAKED` is the call that tells it apart, and it is of Windows Vista,
so the tree resolves it at the run and the floor of the tree -- Windows XP
SP3 -- keeps working. The comparison is
`egm-review/compare_the_hidden_windows.py`: with the setting off the two
binaries list the same windows, and with it on each one of them lists every
window of the machine -- the census of the machine at the same instant is
the same numero.

**The criteria of the titles** — the `ahk_class`, the `ahk_exe`, the
`ahk_id` and the `ahk_pid` name a window, and the grammar of them was
measured on the two binaries: the name of the criterion begins at the start
of the text or after a space, one space is consumed, the value may have
spaces, the last criterion of a kind is the one that counts, the class is
compared with the case and the executable without it, and a value that is
not a number names no window. The tree parses them once, in
`crates/ahk/src/desktop/criteria.rs`, and the two dialects ask the same
type. The comparisons are `egm-review/compare_the_criteria.py`,
`compare_the_criteria_of_the_v1.py` and `compare_the_edges_of_the_criteria.py`.

**The state of the last window of the v1** — the v1 keeps one window that a
script found, and the `WinGet, out, IDLast` without a title answers it. The
tree keeps it apart from the last window of the v2, and the transition is the
one of the v1: a window that is found becomes the last one, and a window
that is not found leaves it where it was. The comparison is
`egm-review/compare_the_last_window_of_the_v1.py`.

**The state of the last window of the v2** — the v2 keeps one window that a
script found as well, and the call that names no window asks about it: the
`WinGetTitle`, the `WinGetClass`, the `WinGetID` and the rest of the family
of the `WinGet*` answer about the window that the `WinExist` found last, and
a script that found no window at all is refused with *"Target window not
found."*. The tree kept no window at all, and it answered with the window
that was in the foreground of the machine. The rule is in the source of the
v2.0.33 (`window.cpp:490-494`): *"User passed no params, so use the window
most recently found by WinExist()."*, and the v1 asks the same way
(`script2.cpp:10911-10923` of v1.1.37.02: *"Use the \"last found\"
window."*). Only the `WinExist` puts the window there: the `WinGetTitle`
and the `WinGetClass` do not, and the tree remembered the window of the
`WinGetID` too, which the official does not do. The `WinGetID` and the
`WinGetIDLast` answer a number and not a text, as the official does. The
measurement is `scripts/measure-window-targets-2.0.33.py`, and it asks the
binary of the v2.0.33 and the tree the same question about the nineteen
names of the family.

**The two names of the family that are left** — with that instrument: the
call without a target is refused by the two engines in all of the nineteen
names, and after a `WinExist` that found a window the seventeen that read a
window answer the same. The two that are left are the `WinGetTransparent` —
the tree reads the window of the script, and not the window of another
program — and the `WinGetProcessPath`, whose process the desktop does not
carry the path of.

**The text of a window of another program** — the v2 reads the texts of the
child windows of the window that the call names (source `lib/win.cpp:2075` of
the v2.0.33: the `EnumChildWindows` of the target window), and the tree
read the window of the script and refused every other one. The desktop
answers now by the identifier of the window, and the desktop of a machine
that cannot separate the title bar of a program from its content refuses
with that reason.

**The list of the windows of the v1** — the `WinGet, out, List` is a
pseudo-array: the variable of the caller has the number of the windows and
the variables whose name begins with it have the identifiers, in
hexadecimal.

**The waits** — the timeout of the wait is the third parameter of the two
dialects, and the zero is not the same thing in the two of them: the v1 says
that the zero is the meio segundo, and the v2 returns logo. The timeout that
is not written is a wait that does not end, in the two dialects. The
exclusions are the titles of the windows that do not answer the wait, and
the tree asks the machine for them now. The comparisons are
`egm-review/compare_the_timeout_of_the_wait.py` and
`compare_the_exclusion_of_the_wait.py`.

**The sound of the v1** — the component and the control have their defaults
(the `Master` and the `Volume`), the mixer of the machine is read by the
topology of the device -- the microphone is a part of the playback device and
not the master of the recording one -- and the failures have the phrases of
the v1: *"Can't Open Specified Mixer"*, *"Can't Get Current Setting"*,
*"Can't Change Setting"*, *"Component Doesn't Support This Control Type"* and
*"Mixer Doesn't Support This Component Type"*. The comparison is
`egm-review/compare_the_sound_of_the_v1.py`: twenty-one cases and no
difference.

**The components of the sound of the v2** — the v2 does not take the
component named: the `SoundGetVolume("Master")` answers *"Component not
found"*, and the numeric one answers *"Component doesn't support this
control type"*. The comparison is
`egm-review/compare_the_components_of_the_v2.py`.

**The `Gui, Add` of the v1** — the v1 reads the options of the control in
the third parameter and the text in the fourth, and the tree read the
options as the text. The tree also names a control by its text, as the v1
does, and not only by the `ClassNN` of it.

**What the machine of the measurement does not let be measured.** The `Gui,
+New` of the v1 does not come back on this host: the window of the script
is made and the script stays there, waiting. The two cases of the family
that need a window are therefore not comparable here, and the comparison
`egm-review/compare_the_families_of_the_v1.py` says so: fourteen cases and
two differences, and the two are the `Gui, +New` that does not come back.
Everything else of the family -- the `Gui` that already exists, the `Menu`,
the `ComObj`, the `Progress` and the `SplashText` -- is the same, the
complaint of the load included: *"Parameter #2 invalid."*, *"Parameter #2
and beyond should be omitted in this case."* and *"\"Menu\" requires at
least 2 parameters."*.

## 3. The order of the work

1. **The quote that a string of the v1 begins with** (§2.2) — *closed*.
   The check of the name was the work: the v1 reads the tail of a
   list as symbols, and the tree swallowed the complaint.
2. **The point of the operand and the text of a member of the v1** (§2.2) —
   *closed*. The operand of the v1 was the work: it does not end
   at the point, and the tree ended the name at it.
3. **The `ObjBindMethod`** (§1.1) — *closed*. The tree binds
   the method of an object, and the value of it is of the class `BoundFunc`.
4. **The mode of the `Loop Files` of the v2** (§2.3) — *closed*.
   The mode is a set of letters, and the tree refuses the letter that the v2
   refuses.
5. **The second parameter of the `Loop Read` of the v2** (§2.3) — *closed*.
   The tree does what the v2 does: the file is not opened when
   the loop begins, and the `FileAppend` of the body writes to it.
6. **The `Loop Files` of the v1** (§2.2) — *closed*. The v1
   has two forms of the loop of the files, and the tree carried the one whose
   mode is a number and not the one whose mode is a set of letters.
7. **The warnings of the v2** (§2.3) — *closed*. The runtime
   has a warning channel now: the warnings go to the report, and the mode of
   the "StdOut" writes them to the standard output. The three types of the v2
   are carried.
8. **The `#Warn` of the v1** (§2.2) — *closed*. The directive
   of the v1 is carried, and its six types are: the variable of the script that
   is read and never written, the variable of a function that is read and
   never written, the environment variable that is accessed, the local that has
   the name of a global, the class that is overwritten and the line that never
   runs.
9. **The nested classes of the GUI** (§2.3) — *closed*. The classes of the
   controls of a window are members of the class `Gui` and classes of their
   own, and the tables of their members are the ones of the binary.
10. **The load of the v1 that checks the value of a parameter** (§2.2) —
   *closed*. The sweep of the loads -- the script
   `scripts/sweep-v1-loads.py`, which asks the binary of v1.1.37.02 and the
   tree the same line with zero to five parameters -- found the family that
   was not carried: the `ControlGetPos` and the `FileSetAttrib` want a
   parameter that may be left out, the mode of the `GroupClose` is the "A" or
   the "R", the first parameter of the `Thread` is an expression, and the
   command that the machine cannot do is not a failure of the script: the
   `FileSetAttrib`, the `FileCreateDir`, the `FileInstall`, the
   `SetWorkingDir`, the `IniRead`, the `IniWrite` and the `IniDelete` go on
   with the `ErrorLevel` of the machine. The only difference that is left is
   the exclusions of the `WinGetTitle`, and the refusal of it is the same one
   of the v2.
11. **The `%var%` of a variable that has no value** (§2.2) — *closed*. The v1
    refuses the line and ends the thread of the script; the tree answered the
    empty text. The check of the blank name is a rule of its own now, and the
    write of a name that is blank inside a function was refused before.

12. **The target of the family of the windows of the v2** (§2.5) — *closed*.
    The call that names no window asks about the window that the script
    found last, and the tree keeps one now: the `WinExist` puts it there,
    and the tree answers about it the way the v2 answers. The tree kept no
    window at all, and it answered with the window that was in the
    foreground of the machine.
13. **The names of the family that read a window of another program** (§2.5)
    — *closed*. The `WinGetTransparent` of a window of another program reads
    the attributes of the layered window (the source `lib/win.cpp:1859` of
    the v2.0.33), and a window that is not layered has no alpha at all: the
    answer of the official is the empty text. The `WinGetProcessPath` of it
    reads the path of the program with the `QueryFullProcessImageNameW` of
    the kernel32 -- which is of Windows Vista, and the tree resolves it at
    the run, the way the `DwmGetWindowAttribute` is resolved -- and it
    opens the process with the `PROCESS_QUERY_LIMITED_INFORMATION` of the
    official (the source `lib/process.cpp:193` of it). Measured with
    `scripts/measure-window-targets-2.0.33.py`: the nineteen names of the
    family agree with the binary of the official, the nineteen.
14. **The `FileAppend` to the console** — *closed*. The console of the
    official is a text, and the writes of it are appended to that text:
    the `FileAppend("a`n", "*")` and the `FileAppend("b", "*")` leave the
    `a\nb` there, and the line break of the first write is not a blank
    line between them. The report of the tree is a list of lines, and the
    list alone cannot say that a write ends with a line break: the report
    carries the text of the console beside the list, in the `console` of
    it. Measured on the binary of the v2.0.33 and of the v1.1.37.02: the
    console of the tree is the console of the official, write after write.
15. The line of the v1 that is a name that the script builds — *closed*.
    Measured on the binary of the v1.1.37.02: the `%A%`
    alone is refused with "This line does not contain a recognized
    action.\n     Specifically: %A%", and the text that is named is the
    line of the script -- the spaces that surround it are not a part of
    it. The v1 has no expression that is a statement of its own, and a
    name that the script builds is a name and not a value.
    The tree refuses the line now, and it names the line of the script:
    the text of the tokens cannot say that the line was `%A%\%B%`, and
    the text of the line is the text of the script. The v2 keeps the name
    as a statement of its own, and it may be written to.
    The probe is `scripts/measure-the-open-items.py`.
16. The refusal of the v2 that comes after the refusal of a line — *closed*.
    Measured on the binary of the v2.0.33: the script is
    loaded in two phases -- the lines of it are read and classified, and
    the expressions of them are parsed after -- and the refusal of the
    load is the one that is reported, whatever the order of the lines.
    The rule is measured in `scripts/measure-the-phases.py`: the refusal
    of the load wins over the refusal of an expression, and the first
    refusal of each phase is the one that is reported. The refusals of
    the load are these, and they are the ones that the probe paired with
    the refusal of an expression:
    - "Unexpected declaration." -- the declaration at the top level;
    - "Unexpected \"}\"" -- the brace that closes nothing;
    - "Missing \"}\"" -- the block that is not closed;
    - "Missing \")\"" -- the parenthesis that is not closed, in a line and
      in an expression alike;
    - "Unexpected \"Else\"" -- the else that has no if before it;
    - the text that is not closed -- the quote that no text closes;
    - the directive that is not one -- the line holds no action, and the
      hash of it is in the text that is named;
    - "Duplicate label." and "Duplicate hotkey.".
    Every other refusal is the refusal of an expression, and the first one
    of them is the one that is reported when the load has none.
    The tree parses the script in one pass, and the first refusal in the
    order of the lines was the one that it reported. The parser goes on
    after the refusal of an expression now: the statement that failed is
    skipped, the state of the parser is the one that it had before it --
    the depth of the blocks, the scope of the functions and the hotkeys are
    the things that the refusal of the load is decided by -- and the
    refusal of the load is the one that is reported. The text that is not
    closed is a refusal of the load, and the lexer keeps it and the parser
    refuses it.
    The statement that failed is not ended by its braces alone: the `else`
    and the `catch` and the `finally` that follow the body of a construct
    are a part of it, and the skip of the statement carries them.
    What is left of it: the refusals of the lexer that are of an
    expression -- the illegal character and the name that begins with a
    number -- stop the script at once, and the lexer has to keep them too.
    It is the item 20 below.
    The v1 has no such phase: the first refusal in the order of the lines
    is the one that the official of the v1 reports, in every case that was
    measured -- the declaration of the second line and the line that holds
    no action of the first one, and the call of a name that is not a
    function of the second one. The change is for the v2 alone.
17. The call of the v1 that carries a continuation section — *closed*.
    Measured on the binary of the v1.1.37.02: the call
    that carries a continuation section is named with the text of the
    section -- the `MyFunction("` and the text that the section holds --
    and the text of the section is the text of the lines of it.
    The tree named it with the text of the line only -- the `MyFunction("`
    -- because the section is a text that the line holds, and the text of
    the line did not carry it. The line of a text that holds a section is
    the line of the script with the section in it now, and the name of the
    call carries it.
    The probe is `scripts/measure-the-open-items.py`.
18. The section of the v1 whose lines begin with a hash — *closed*.
    Measured on the binary of the v1.1.37.02: the lines of a
    section are the text of the line, and the hash of them is a character of
    it and not the hash of a directive: the `x =` and a section whose lines
    begin with a hash is a script that loads, and the value of it is the text
    of the section.
    The tree refused the script with "This line does not contain a recognized
    action." and named the line of the section: the text of a line that a
    section joined is read again as code, and the hash that follows a newline
    of it was taken for the hash of a directive. The number of the line of the
    merged text does not go up now, and the hash of it is a character of the
    text.
19. The line of the v1 that begins with a comma — *closed*.
    Measured on the binary of the v1.1.37.02: the line that
    begins with a comma continues the statement of the line before it, and
    the text of the two is one: the `SystemCursors = 32512IDC_ARROW,` and
    the `,32516IDC_UPARROW,` that comes on the next line are one assignment,
    and the value of it is the text of the two.
    The tree refused the line that comes with "Function calls require a space
    or ""("".  Use comma only between parameters.": the continuation is
    carried by the commands of the v1 and by the declarations of it, and the
    legacy assignment of it did not carry it. The text of the legacy
    assignment goes on with the lines that begin with a comma now.
    With the items 17 and 18, the file of the upstream that carries all of
    them -- the "Continuation MIX 2025-06.ah1" -- is refused by the tree
    with the refusal of the official: "Call to nonexistent function." and
    the text of the section of the call.
20. The percent sign of the v2 that does not close a name — *closed*.
    Measured on the binary of the v2.0.33: the name that the
    percent sign opens ends at the percent sign that closes it, and the
    bracket that comes before it and closes nothing is the failure: the
    `MsgBox % "[" str1 "]")` is refused with "Unexpected ")" and the line,
    and not with the missing ending of the name. The bracket that opens and
    does not close is a failure too: the `x := % "a" {` is refused with
    "Missing "}"" and the line, and the `x := % "a" [1` with "Missing "]"" and
    the line. The bracket that closes itself is not a failure: the
    `x := % "a" (1)` is refused with "Missing ending "%"" and the text of the
    name.
    The tree refused the script with "Missing ending "%"" and the text of the
    percent sign: it read the percent sign as the beginning of a name that
    the script builds, and it did not look at the bracket that came after it.
    The tree looks at it now, and the bracket that closes nothing is the
    failure of the statement: the parenthesis that closes the call of the v2
    is not a part of the text that the refusal names.
    The brackets that the name holds are counted from the statement: the
    parenthesis that closes the call that holds the name is not a bracket
    that closes nothing, and the `Tray.Add(arg3, % arg3)` is refused with
    "Missing ending "%"" and the text of the name, and not with the
    parenthesis of the call.
    The two refusals of the lexer that are of an expression are fixed too:
    the illegal character and the name that begins with a number. The
    official refuses the `x := %a%`b` with "Illegal character in
    expression." and the `x := 12abc` with "This variable name starts with
    a number, which is not allowed:", and both are the refusals of an
    expression -- the `Static A := 1` and the `x := 12abc` are refused by
    the official with the declaration. The lexer kept them and refused the
    script at once, so the refusal of the load that comes before them was
    never read. The lexer keeps them now and the parser refuses them.
    The upstream is refused by the tree with the refusal of the official in
    the two dialects: the "Accumulated Errors 01.ah1" with "Unexpected
    declaration.", the "Continuation MIX 2025-06.ah1" with "Call to
    nonexistent function." and the text of the section of the call (the line
    282), and the "Continuation MIX 2025-06.ah2" with "Missing """ and the
    text of its hundred and seventy-fourth line.
    The probe is `scripts/measure-the-percent-sign.py`.
21. The percent sign of the value of a legacy assignment of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the value
    of the legacy assignment is a parameter of the v1, and the percent sign of
    it is checked when the script loads: the `x = 5 % 2` is refused with "This
    parameter contains a variable name missing its ending percent sign." and
    the text of the value.
    The tree loaded the script. The value of the legacy assignment is a
    parameter of the v1 now, and the percent sign of it is checked like the
    percent sign of the parameters of the commands. The value that is an
    expression of the v1 -- the one that begins with a percent sign and a
    space -- names the operand of the percent sign: the `x = % %` is refused
    with the operand "%".
22. The line of the refusal of the bracket that is not closed — *closed*.
    Measured on the binary of the v2.0.33: the line of the
    refusal is the line of the bracket that opens the one that is not closed,
    and not the line where the script ends: the `x := [` of one line and the
    `1` of the next are refused with the line of the first, and the text that
    the refusal names is the statement whole.
    The tree named the line where the script ended. The parser names the line
    of the bracket that opens the one that is not closed now.
23. The byte order mark in the text of the refusal of a directive — *closed*.
    Measured on the binary of the v2.0.33: the byte order mark
    names the encoding of the script, and it is not a part of the line that
    the refusal of the directive names: the `#Include <v2DynGui>` of a script
    that begins with the mark is refused with the directive and not with the
    mark.
    The tree named the mark with the directive: the ninety-nine files of the
    upstream that begin with the mark were refused with the mark and the
    directive, and the official refused them with the directive alone. The
    runner takes the mark away before it reads the directives of the script.
24. The line that the v1 refuses when it ends with a name that the script
    builds — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the line
    of the v1 that begins with the percent sign holds no action, and not only
    when the name that the script builds is the whole of it: the `%A% + 1` is
    refused with "This line does not contain a recognized action." and the
    text of the line, and the refusal of it comes before the check of the
    names.
    The tree loaded the `%A% + 1`, and the `%A%\%B%` of the
    "A_LoopRegSubKey_conversion.ah1" of the upstream was refused with the text
    of the second line of it: the tree read the percent sign that closes the
    name as an operator, and the line went on to the next one. The v1 refuses
    the line that begins with the percent sign, and the text of it is the text
    of the script.
    The line that writes to a name that the script builds is an action: the
    `%a% := 7` is a script that loads, and the refusal of the line that holds
    no action is the refusal of the line that is not an assignment.
25. The backslash of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the
    backslash is a letter of a name of the v1, and it is an illegal character
    in an expression.

    | The script | The v1 | The tree |
    |---|---|---|
    | `A\B := 1` | refused at the load: *"The following variable name contains an illegal character:\n\"A\\B\""* | the same |
    | `x := a\b` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: \b"* | the same |

    The tree read the backslash as a name of its own, and the name of it is
    not a legal name of a variable: the `A\B := 1` was refused with "This
    line does not contain a recognized action." and the `x := a\b` with "The
    following variable name contains an illegal character:" and the name "\".
    The lexer reads the backslash as a letter of a name now, and the name of
    the target of an assignment is the name of a variable: the `A\B := 1` is
    refused with the name "A\B", and the legacy assignment with it as well.
    The backslash that is not in a name is an illegal character in an
    expression, and the parser refuses it with the symbol that begins at it:
    the `x := a\b` is refused with "\b".

    The tree agrees with the official in the other places too: the
    `x := A\B`, the `x := a\b.c`, the `x := a[1\2]`, the `f\g() {`, the
    `x := 1, A\B` and the `x := %a\b%` are refused with the symbol that begins
    at the backslash, and the `A\B` alone on a line is a line that holds no
    action, and the `A\B:` is a label that the official loads.

    Two places where the official refuses the backslash and the tree does not
    are the gaps of other items, and the quote of the v1 is refused the same
    way in them: the condition of an `if` does not report the failure of it
    (`if (a\b = 1)`), and the name that the script builds as the target of
    an assignment is not the one of the official (`a\b% := 1`).

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-backslash.py`.
26. The failure of a character of the condition of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the v1
    reads the characters of the condition before it reads the condition as an
    expression, and the complaint of the characters is reported: the
    `if (a\b = 1)` is refused with "The leftmost character above is illegal
    in an expression." and the symbol that begins at the backslash, and the
    `if (a"b")` with "The following variable name contains an illegal
    character:" and the name "a"b"".

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (a\b = 1)` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: \b"* | the same |
    | `if (a"b")` | refused at the load: *"The following variable name contains an illegal character:\n\"a\"b\""* | the same |

    The tree swallowed the failure of the condition: the `if (a\b = 1)` and
    the `if (a"b")` were scripts that loaded, and the condition was false.
    The complaint of a character of the condition is reported now, and the
    complaint of the condition as an expression is not: the `if := 5` and the
    `if 1 := 5` are accepted, the condition is false, and the body of the
    construct does not run.

    The `while` is a construct of the same family, and the failure of its
    condition is reported the same way. The point of a member and the text of
    a member are complaints of their own -- the `if (a.)` is refused by the
    official with "Ambiguous or invalid use of "."." and the tree does not
    refuse it -- and they are gaps of their own: the tree refuses the
    `x := a.` with a "Syntax error." and not with the complaint of the
    official.

    The legacy condition of the v1 -- the `if x = 1` -- has a name of its own,
    and the name is the name of a variable: the `if a\b = 1` is refused with
    "The following variable name contains an illegal character:" and the name
    "a\b", and the `if a"b" = 1` with the name "a"b"". The form that is not a
    comparison is refused the same way: the `if a\b in c` is refused with the
    name "a\b". The complaint of the form comes first: the `if a\b between c,
    d` is refused with "BETWEEN requires the word AND.".
    The name of the legacy condition is the symbol that goes to the operator
    and not the token of it, and that is a gap of its own: the `if a;b = 1` is
    refused by the official with the name "a;b" and the tree does not refuse
    it.

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-backslash.py`.
27. The percent sign of the name of the target of an assignment of the v1 —
    *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the
    target of an assignment is a name that the script builds, and the
    percent sign of it has to be closed: the `a\b% := 1` is refused with
    "This parameter contains a variable name missing its ending percent
    sign." and the operand "a\b%", and the `a"b% := 1` with the operand
    "a"b%".

    | The script | The v1 | The tree |
    |---|---|---|
    | `a\b% := 1` | refused at the load: *"This parameter contains a variable name missing its ending percent sign.\n     Specifically: a\b%"* | the same |
    | `a"b% := 1` | refused at the load: *"This parameter contains a variable name missing its ending percent sign.\n     Specifically: a\"b%"* | the same |

    The tree read the percent sign as the operator of an expression, and the
    failure of the name was a "Syntax error." and the text of the rest of the
    line: the `a\b% := 1` was refused with "Syntax error." and the text
    ":= 1", and the `a"b% := 1` with the same.
    The name that the percent sign opens is closed by a percent sign of the
    same operand, and the operand that holds no percent sign that closes it
    is a name that is not closed: the tree refuses it with the complaint of
    the official and the operand of it.

    The complaint is the one of every name that the script builds, and the
    tree refused the `x := %a` with it before: the `a% := 1` is refused with
    the operand "a%", the `a%5 := 1` with the operand "a%5", and the legacy
    assignment `a\b% = 1` with the operand "a\b%". The name that closes is a
    name: the `a%b% := 1` is a script that loads.

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-backslash.py`.
28. The point of a member and the text of a member -- *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the point
    of a member that reaches into nothing is a complaint of its own, and the
    text of a member is a complaint of its own, and the v1 refuses them where
    they are -- in a condition and in an expression.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (a.)` | refused at the load: *"Ambiguous or invalid use of \".\"\n     Specifically: .)"* | the same |
    | `x := a.` | refused at the load: *"Ambiguous or invalid use of \".\"\n     Specifically: ."* | the same |
    | `if (a."b")` | refused at the load: *"This character is not allowed here.\n     Specifically: \"b\")"* | the same |

    The tree refused the `x := a.` with a "Syntax error." and the text of the
    rest of the line, and the `if (a.)` and the `if (a."b")` were scripts
    that loaded: the complaint of the condition was swallowed, and the point
    of a member and the text of a member are complaints of their own.
    The two complaints are refused now, and the complaint of the character of
    the condition is reported: the `if (a.)` and the `while (a.)` are refused
    with the complaint of the point, and the `if (a."b")` and the
    `while (a."b")` with the complaint of the text of the member.

    The text that is named is the rest of the line, from the point: the
    `x := a. + 1` is refused with the point and the operator that comes after
    it, the `x := a..b` with the two points, and the `x := a.b.` with the
    point that comes after the member. The dot that has a space before it is
    the operator of the concat of the v2, and the v1 loads it: the
    `x := a . b` is a script that loads.
    The member that is there is not a complaint: the `x := a.b` and the
    `if (a.b)` are scripts that load, and the member of a name that the
    script builds is refused the way it was before: the `x := a.b%c` with the
    point and the name that the script builds.
    The quote of the name is refused the way it was before: the `if (a"b")`
    is refused with "The following variable name contains an illegal
    character:" and the name "a"b"".

    The v2 does not have these two complaints: the `x := a.` is refused with
    a "Syntax error." and the `x := a."b"` with an "Illegal character in
    expression.", and the tree refuses them the same way.
    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-point-of-a-member.py`.
29. The name of the legacy condition -- *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the name
    of the legacy condition is the symbol that the script wrote and not the
    token of it, and the semicolon is a part of the symbol.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if a;b = 1` | refused at the load: *"The following variable name contains an illegal character:\n\"a;b\""* | the same |
    | `if a;b in c` | refused at the load: *"The following variable name contains an illegal character:\n\"a;b\""* | the same |

    The tree named the token of the condition and not the symbol, and the
    `if a;b = 1` was a script that loaded. The name of the legacy condition
    is the run of the characters that are glued to each other, and the space
    ends it: the `if a;b = 1` is refused with the name "a;b", the
    `if a;b;c = 1` with the name "a;b;c", and the `if 1;b = 1` with the name
    "1;b". The form that is not a comparison names the symbol as well: the
    `if a;b in c` is refused with the name "a;b".

    The space and the comma end the symbol, and the semicolon that has a
    space before it is the comment of the line: the `if a b = 1`, the
    `if a, b = 1` and the `if a ; b = 1` are scripts that load. The point
    ends the symbol too, and the `if a. = 1` is not the legacy form: it is
    refused with the complaint of the point.
    The quote and the backslash of the name are refused the way they were
    before: the `if a"b" = 1` with the name "a"b"" and the `if a\b = 1` with
    the name "a\b".

    The `if a;b,b = 1` is not the legacy form either -- the comma ends the
    symbol -- and the official refuses it with the complaint of the
    expression ("The leftmost character above is illegal in an expression."
    and the symbol that begins at the semicolon). That is the family of the
    item 26, and it is the item 30 below.
    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-point-of-a-member.py`.

30. The semicolon of the v1 in the line of an `if` -- *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the comma
    ends the symbol of the legacy condition, and the line is not the legacy
    condition any more -- it is an expression -- and the semicolon that is
    glued to the token that comes before it is an illegal character in an
    expression.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if a;b,b = 1` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: ;b"* | the same |
    | `if a;b` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: ;b"* | the same |
    | `if (1) x;y` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: ;y"* | the same |

    The tree loaded the three of them. The condition of the `if` of the v1 is
    the legacy condition when a name comes first, and the symbol of it is the
    name of a variable -- the `if a;b = 1` is refused with the name "a;b" (the
    item 29) -- and the line that is not the legacy form is read as an
    expression. The complaint of the character was swallowed in it, and the
    tail of the `if` was swallowed too: the tail is read as a text, and the
    text is not an expression.

    The rule is the one of the item 26 -- the complaint of a character of the
    condition is reported -- and the tail of the `if` of the v1 is read as an
    expression as well: the `if (1) x;y` is refused with the symbol that
    begins at the semicolon, and the `if (1) FileAppend, a;b, *` with the
    symbol ";b".

    The symbol that begins at the semicolon ends at the space and at the
    punctuation: the `if a;` and the `if a; b` are refused with the
    semicolon alone, and the `if a.b;c = 1` with ";c" -- the point ends the
    symbol of the legacy condition, and the line is an expression.

    The cases that the item 29 closed keep their answer -- the `if a;b = 1`,
    the `if a;b;c = 1` and the `if 1;b = 1` are refused with the name of the
    symbol -- and the space, the comma and the semicolon that has a space
    before it end the symbol: the `if a b = 1`, the `if a, b = 1` and the
    `if a ; b = 1` are scripts that load. The hash is not an illegal
    character of the v1: the `if a#b` and the `if (1) #x` are scripts that
    load.

    The v2 does not change: the `x := a;b` and the `if a;b` are refused with
    "Illegal character in expression." and the symbol ";b", and the tree
    refused them the same way before the change and refuses them the same way
    now.

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-semicolon.py`.

31. The backtick in the tail of the `if` of the v1 -- *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the tail
    of the `if` of the v1 is read as an expression, and the names of it are
    the names of variables -- the name of a parameter of the command of the
    tail is a name and it is checked -- and the escape that the name carries
    is expanded before the name is looked at.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (1) FileAppend, a`b, *` | refused at the load: *"The following variable name contains an illegal character:\n\"a<backspace>\""* | the same |
    | `if (1) MsgBox, a`b` | refused at the load: *"The following variable name contains an illegal character:\n\"a<backspace>\""* | the same |
    | `if (1) FileAppend, a"b, *` | refused at the load: *"The following variable name contains an illegal character:\n\"a\"b\""* | the same |
    | `if (1) FileAppend, a\b, *` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: \b"* | the same |
    | `if (1) FileAppend, a`n, *` | refused at the load: *"The following variable name contains an illegal character:\n\"a\n\""* | the same |
    | `if (1) FileAppend, a`%b, *` | a script that loads | a script that loads |

    The tree loaded the five first ones: the tail of the `if` was read as a
    text, and the names of it were not checked -- the complaint of the name of
    the `if (1) a`b` came from the condition, and the parameters of the
    command of the tail were texts and not names.

    The tail of the `if` of the v1 is read as an expression now, and the names
    of it are checked: the parser refuses the name that the escape made, the
    way it refuses the backslash of an expression, and the complaint of a
    character of the expression comes before the complaint of the name (the
    `if (1) FileAppend, a`b;c, *` is refused with the symbol that begins at
    the semicolon).

    The escapes that the name of the v1 carries are the ones of the binary:
    the escape that carries a space or a tab ends the name, the escape that
    carries a newline keeps the newline in the name (the `x := a`n` is the
    name "a\n", and it is refused with it), and the escape at the end of the
    line carries nothing and is dropped (the `if (1) a`b`` is the name
    "a<backspace>").

    The name that carries a percent sign is a text and not the name of a
    variable: the `x := a`%b` is the text "a%b" and it loads, and the name of
    a variable may not carry it (the `a`%b := 5` is refused with the name
    "a%b"). The null ends the name in the v1: the `x := a`0` loads.

    The v2 does not change: the `x := a`b` is refused with "Illegal character
    in expression." and the symbol "`b", and the tree refused it the same way
    before the change and refuses it the same way now.

    What is left of the family: the complaint of the name comes before the
    complaint of a character of the expression when the name is in the
    condition of the `if` (the `if (1) a`b;c, *` is refused with the name and
    the official refuses it with the semicolon), and the name of the call is
    the text of the script and not the name that the escape made (the
    `if (1) a`b(1)` is refused with "Call to nonexistent function." and the
    text "a`b(1)"). The quote of the name has the same complaint, and it is a
    gap of its own.

    No file of the upstream carries it -- the corpus is refused by the tree
    with the refusal of the official in the two dialects -- and the probe is
    `scripts/measure-the-backtick.py` (42 cases).

32. The order of the complaints of the v1, and the names that are not looked
    at — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the v1
    reads the name and the character that ends it, and the complaint of the
    character comes before the complaint of the name -- the character is the
    one that is glued to the name. The name of a call is the name that the
    escape made, and the percent sign that the escape carries does not open
    the name of a variable.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (1) a`b;c, *` | refused at the load: *"The leftmost character above is illegal in an expression.\n     Specifically: ;c"* | the same |
    | `if (1) a`b(1)` | refused at the load: *"Call to nonexistent function.\n     Specifically: a<backspace>(1)"* | the same |
    | `StringLen, out, a`%b` | refused at the load: *"The following variable name contains an illegal character:\n\"a%b\""* | the same |
    | `x := a`b` (the v2) | refused at the load: *"Illegal character in expression.\n     Specifically: <backspace>"* | the same |

    The tree refused the `if (1) a`b;c, *` with the complaint of the name,
    and the tree loaded the `StringLen, out, a`%b`. The order of the two
    complaints is the order of the checks of the parser: the tree looked at
    the name when it read it, and the character that ends it came after it.

    The character that ends the name is the one that is glued to it: the
    `x := a`b;c` is refused with the semicolon, and the `x := a`b + 1;c` and
    the `x := a`b ;c` with the name. The text of the complaint of a character
    has the escape expanded: the `x := 1;a`b` is refused with the symbol
    ";a<backspace>", and the `x := a`b` of the v2 with the character that the
    backtick carries.

    The name of a call is the name that the escape made: the `if (1) a`b(1)`
    is refused with "Call to nonexistent function." and the name
    "a<backspace>(1)", and the `if (1) a`b`c(1)` with the name
    "a<backspace>c(1)". The name of a call that carries a quote is the name
    as it was written -- the `if (1) a"b(1)` with the name "a"b"(1)" -- and
    the name of the call of a name that the script builds is not refused: the
    `if (1) %v%(1)` is a script that loads.

    The percent sign that the escape carries is a literal, and the name that
    carries it is not a legal name of a variable: the `StringLen, out, a`%b`
    is refused with the name "a%b", and the `Loop, Parse, a`%b, "|"` with the
    same name. The percent sign that is not carried by the escape opens the
    name of another variable: the `StringLen, out, a%b` is refused with "This
    parameter contains a variable name missing its ending percent sign." and
    the text "a%b", and the `StringLen, out, a%b%` is a script that loads.
    The name of a variable that the escape made is a text in an expression:
    the `x := a`%b` is a script that loads, and the name of a variable may
    not carry the percent sign (the `a`%b := 5` is refused with the name
    "a%b").

    The v2 does not change: the backtick of the v2 is the escape character,
    and the complaint of it names the character that it carries -- the `x :=
    a`b` is refused with "Illegal character in expression." and the character
    that the backtick carries, and the `if a`b` with the same complaint and
    not with the complaint of the body that is not there.

    The cases that the items 26, 29, 30 and 31 closed keep their answers (the
    `if a;b = 1` with the name "a;b", the `if a;b,b = 1` and the `if a;b` with
    the semicolon, the `if (a\b = 1)` with the backslash, the `if (a"b")` with
    the name "a"b"" and the `if (1) FileAppend, a`b, *` with the name
    "a<backspace>"), and the corpus of the upstream is refused by the tree
    with the refusal of the official in the two dialects.

    The probe is `scripts/measure-the-order-of-the-complaints.py` (54 cases).

33. The name that carries an escape and then a quote — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the name
    of the v1 carries the quote, and the escape that it carries does not end
    it: the `if (1) a`b"c, *` is refused by the official with "The following
    variable name contains an illegal character:" and the name
    "a<backspace>"c"".

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (1) a`b"c, *` | refused at the load: *"The following variable name contains an illegal character:\n\"a<backspace>\"c\""* | the same |
    | `if a`b"c` | refused at the load: *"The following variable name contains an illegal character:\n\"a<backspace>\"c\""* | the same |

    The name of the tree ended at the escape: the lexer did not carry the
    quote of a name whose escape made a character, and the name that the
    official names is the name with the escape expanded and the quote that
    comes after it. The order of the complaints is the one of the item 32: the
    quote is not a character that is illegal in an expression, and the
    complaint of the name is the one that is reported.

    The symbol of the v1 that carries a quote is read whole now, and the
    escapes of it are expanded: the quote that comes before the escape is a
    part of the name too -- the `if (1) a"b`c, *` is refused with the name
    "a"bc" -- the two quotes are a part of it -- the `if (1) a`b""c, *` with
    the name "a<backspace>""c" -- and the name of a call is the name that the
    escape made -- the `if (1) a`b"c(1)` is refused with "Call to nonexistent
    function." and the name "a<backspace>"c(1)".

    The name of a label of the v1 is the text that comes before the colon,
    and it may not carry the escape character: the `a`b:` is refused by the
    official with "This line does not contain a recognized action." and the
    text of the name, and the `a"b:` is a label that the official loads. The
    escape of the comment flag is the one that may be there: the `a`;b:` is a
    label that the official loads, and the `#CommentFlag @@` makes the `a`@b:`
    a label that is refused. The tree refuses the labels that carry an escape
    now, with the text of the name as the script wrote it, and the `a"b:` and
    the `a`;b:` are still labels that load.

    The corpus carries one of them -- the
    "@LBL,HK,HS,FUNC\2025\LabelNames 01.ah1" of the upstream has a label whose
    name begins with the escaped semicolon -- and the tree loads it as the
    official loads it.

    The cases that the items 26, 29, 30, 31 and 32 closed keep their answers
    -- the probe `scripts/measure-the-order-of-the-complaints.py` says the
    same for the fifty-four cases of it -- and the probe of this item is
    `scripts/measure-the-quote-and-the-percent-sign.py` (31 cases).

    The v2 does not change: the backtick of the v2 is the escape character,
    and the `x := a`b"c` is refused by the official v2 with "Missing """ and
    the tree with "Illegal character in expression." -- the tree refused it
    the same way before the change and refuses it the same way now.

34. The percent sign in the tail of the `if` of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the tail
    of the `if` of the v1 is read as an expression, and the percent sign that
    opens the name of a variable is refused in it: the `if (1) a%b` is refused
    by the official with "This parameter contains a variable name missing its
    ending percent sign." and the text "a%b".

    | The script | The v1 | The tree |
    |---|---|---|
    | `if (1) a%b` | refused at the load: *"This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"* | the same |
    | `if (1) a%b(1)` | refused at the load: *"This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"* | the same |

    The expression of a statement refuses the percent sign -- the `x := a%b`
    is refused with the same complaint -- and the tail of the `if` does not:
    the failure of the expression of the tail is the failure of a text that is
    a parameter of a command, and the tree swallows it.

    The complaint of the percent sign is reported in the tail of the `if` and
    in the condition of it now: the `if (1) FileAppend, a%b, *` is refused
    with the same complaint and the same text, the `if (1%b) x` and the
    `while (1%b) x` with the text "1%b", the legacy condition `if a%b = 1`
    with the text "a%b", and the name that the script builds and does not
    close -- the `if (1) %v` -- with the text "%v". The name that the script
    builds and closes is a script that loads: the `if (1) %v%` loads, and the
    `if (1) %%` is refused with "Empty variable reference (%%)." and the text
    "%%".

    The v2 does not change: the `if (1) a%b` is refused by the official v2
    with "Missing ending "%"" and the text "a%b", and the tree refuses it
    the same way, and it refused it the same way before the change.

    The probe of this item is
    `scripts/measure-the-quote-and-the-percent-sign.py` (31 cases).

35. The name that carries an escape and then a quote, in the v2 — *closed*.
    Measured on the binary of the v2.0.33: the text that is
    not closed is refused when the lines of the script are read, and the
    refusal of the load is the one that is reported: the `x := a`b"c` is
    refused with the refusal of the quote that is not closed and the line of
    the script, and not with the complaint of the backtick, which is a
    refusal of an expression.

    | The script | The v2 | The tree |
    |---|---|---|
    | `x := a`b"c` | refused at the load: *"Missing \"\"\"\n     Specifically: x := a`b\"c"* | the same |
    | `if a`b"c` | refused at the load: *"Missing \"\"\"\n     Specifically: if a`b\"c"* | the same |
    | `if a`b"c = 1` | refused at the load: *"Missing \"\"\"\n     Specifically: if a`b\"c = 1"* | the same |
    | `x := a"b | refused at the load: *"Missing \"\"\"\n     Specifically: x := a\"b"* | the same |
    | `x := a"b`c` | refused at the load: *"Missing \"\"\"\n     Specifically: x := a\"b`c"* | the same |

    The tree stopped the name at the escape and refused the expression: the
    complaint of the backtick came before the refusal of the load. The v2
    loads the script in two phases -- the lines of it are read and
    classified, and the expressions of them are parsed after -- and the
    refusal of the load is the one that is reported, whatever the order of
    the lines (the item 16). The text that is not closed is a refusal of the
    load, and the parser looks for it in the statement that it skips: the
    refusal of the load is the one that is reported, and the complaint of
    the expression of the same line comes after it.

    The neighbours keep their answers: the `x := a`b` is refused with
    "Illegal character in expression." and the character that the backtick
    carries, and the `x := a`b"c"` and the `x := a`b""c` with the same
    complaint: the quote of the first one is closed, and the two quotes of
    the second one are a text.

    The v1 does not change: the `x := a`b"c` is refused by the official v1
    with "The following variable name contains an illegal character:" and
    the name "a<backspace>\"c", and the tree refuses it the same way (the
    item 33).

    The probe of this item is
    `scripts/measure-the-name-and-the-line.py` (60 cases).
36. The text of the line that holds no action, in the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the text
    that the refusal names is the text of the script, and not the name that
    the escape made.

    | The script | The v1 | The tree |
    |---|---|---|
    | `a`b` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: a`b"* | the same |
    | `a`b"c` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: a`b\"c"* | the same |
    | `a"b`c` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: a\"b`c"* | the same |
    | `a`:b` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: a`:b"* | the same |

    The tree expanded the escape before naming the line, and the spaces of
    the script were not a part of the text: the `a  b` was the text "a b".
    The text that the refusal names is the text of the script: the escape
    is not expanded, and the spaces of the script are in it.

    The comment that ends the line is not a part of the text, and the escape
    that comes before the comment flag is not a part of it either: the
    `a`b ; comment` is the text "a`b", and the `a`;b` is the text "a;b".

    The text begins at the name of the command: the action of a hotkey is
    not at the start of the line, and the `a::b, c` is the text "b, c".

    The label twin keeps its answer: the `a`b"c:` is refused with the text
    "a`b\"c:" (the item 33), and the `a"b:` is a label that the official
    loads. The line that holds no action with a quote keeps it too: the
    `a"b` is the text "a\"b".

    The probe of this item is
    `scripts/measure-the-name-and-the-line.py` (60 cases).

37. The backslash of the v2 — *closed*.
    Measured on the binary of AutoHotkey v2.0.33: the
    backslash is not a letter of a name of the v2, and it is an illegal
    character in an expression: the `x := a\b` is refused with "Illegal
    character in expression." and the text that begins at it.

    | The script | The v2 | The tree |
    |---|---|---|
    | `x := a\b` | refused at the load: *"Illegal character in expression.\n     Specifically: \b"* | the same |
    | `A\B := 1` | refused at the load: *"This line does not contain a recognized action.\n     Specifically: A\B := 1"* | the same |

    The tree refused the `x := a\b` with an "Unexpected" that names the
    backslash, and the line of the script, and the `A\B := 1` with a
    "Syntax error." and the text that comes after the backslash. The v2 has
    its own rule, and the tree does
    not follow it yet: the backslash is the fourth character of the v2 that
    may not be in the script -- the hash, the semicolon and the backtick are
    the three others -- and the complaint of it names the text that begins
    at it.

    The line that begins with a name and that carries the backslash is a
    line that holds no action: the `A\B` and the `A\B := 1` are refused
    with "This line does not contain a recognized action." and the line of
    the script, and the `A.B\C := 1` too. The item that is the target of the
    assignment is an expression of the v2, and the complaint of the
    backslash is the one of the expression: the `A[1]\B := 1` is refused
    with "Illegal character in expression." and the text that begins at the
    backslash.

    The name that the script builds is refused the same way, and the
    complaint of the backslash comes before the one of the name that is not
    closed: the `x := %a\b%` is refused with "Illegal character in
    expression." and the "\b%".

    The condition of the `if` and of the `while` is an expression, and the
    text that is named ends at the bracket that closes it: the `if (a\b)`
    is refused with "Illegal character in expression." and the "\b)", and
    the `if (a\b = 1)` with the "\b = 1)".

    The parameter of a command is refused before the expression of it is
    read: the `MsgBox, a\b` is refused with "Function calls require a space
    or \"(\"".  Use comma only between parameters." and the line of the
    script, and the tree refused it the same way before the change and
    refuses it the same way now.

    The backslash of a text is a backslash: the `x := "a\b"` is a script
    that loads.

    The v1 does not change: the backslash is a letter of a name of the v1
    (the item 25), and the tree refuses the cases of it the way it did.

    The probe of this item is `scripts/measure-the-backslash.py` (69 cases).
38. The padding of the complaint of the `between` of the legacy `if` of the
    v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the word
    of the form is replaced by a comma and by the spaces that keep the length
    of the line, and the name that an escape made is shorter than the name
    that the script wrote.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if a`b between c, d` | refused at the load: *"BETWEEN requires the word AND.\n     Specifically: if a`b ,       c, d"* | the same |
    | `if x between` | refused at the load: *"BETWEEN requires the word AND.\n     Specifically: if x ,      "* | the same |

    The tree computed the width of the padding from the tokens of the line
    and not from the line of the script: the escape of the v1 made the name
    shorter, and the padding of the tree was one space short of the padding
    of the official. The text that is named is the line of the script, and
    the word of the form is replaced by a comma and by the six spaces that
    keep the length of the line.

    The bound that is not there is padded too: the `if x between` is
    refused with the six spaces that the word of the form takes, and the
    tree named the line of the condition with the comma alone.

    The spaces that come after the word are a part of the text, and the
    comment that ends the line is not: the `if x between 1 ; comment` is
    refused with the "1" and not with the comment, and the tab of the `if x
    between<TAB>1` is a part of the text.

    The other complaints of the v1 that name the text of the line are right
    -- the `in`, the `contains` and the `not in` -- and the `is` does not
    name the type of it: the `if x is 1` is refused by the official with
    "Parameter #2 invalid." and the "1", and the tree does not name the
    "1". That is a gap of its own, and it is closed in the item 39 below.

    The probe of this item is `scripts/measure-the-between.py` (22 cases).
39. The `is` of the legacy condition of the v1 — *closed*.
    Measured on the binary of AutoHotkey v1.1.37.02: the `is`
    of the legacy `if` of the v1 names the type that was written, and the tree
    named the words of the complaint alone.

    | The script | The v1 | The tree |
    |---|---|---|
    | `if x is 1` | refused at the load: *"Parameter #2 invalid.\n     Specifically: 1"* | the same |
    | `if x is Object` | refused at the load: *"Parameter #2 invalid.\n     Specifically: Object"* | the same |
    | `if x is not 1` | refused at the load: *"Parameter #2 invalid.\n     Specifically: 1"* | the same |
    | `if x is 1 or 2` | refused at the load: *"Parameter #2 invalid.\n     Specifically: 1 or 2"* | the same |
    | `if x is between 1 and 2` | refused at the load: *"Parameter #2 invalid.\n     Specifically: between 1 and 2"* | the same |
    | `if x is` | refused at the load: *"\"is\" requires at least 2 parameters.\n     Specifically: if x"* | the same |

    The type that the v1 does not know is refused with the words of the
    complaint and with the text of the type, and the text is the text of the
    script: the `if x is 1 or 2` is refused with the "1 or 2", and the
    `if x is between 1 and 2` with the "between 1 and 2" -- the word that
    comes after the `is` is a part of the text of the type, and the type is
    not one of the twelve types that the v1 knows. The name of a class of the
    v2 is not one of them: the `if x is Object` is refused with the "Object".

    The type that is not there wants a parameter, and the name of the form is
    the word of the form with the `not` that comes after it: the `if x is` is
    refused with "\"is\" requires at least 2 parameters." and the text of the
    condition up to the word, and the `if x is not` with the name "is not".
    The `not` that comes after the word is the negation of the form, and the
    text that is named is the type and not the `not`: the `if x is not 1` is
    refused with the "1".

    The name of the variable is looked at before the type of it: the
    `if a;b is 1` is refused with "The following variable name contains an
    illegal character:" and not with "Parameter #2 invalid.". The type that
    is not there is refused before the name: the `if a;b is` is refused with
    "\"is\" requires at least 2 parameters." and the "if a;b".

    The `not` that comes before the word of the form is a form of the v1 for
    the `in`, the `contains` and the `between`, and it is not one for the
    `is`: the `if x not is 1` is refused with "This line does not contain a
    recognized action." and the line of the condition with the word "not"
    replaced by a comma and by the spaces that keep the length of the line --
    the same padding that the complaint of the `between` has (the item 38).
    The tree took the `not` for the negation of the form, and it loaded the
    `if x not is Integer` that the official refuses.

    The type is a parameter of the form, and the escapes of it are made: the
    `if x is a`b` is refused with the "a<backspace>", and the `if x is a`;b`
    with the "a;b". The escape at the end of the line carries nothing: the
    `if x is Integer`` is a script that loads, and the type of it is the
    "Integer".

    The comment that ends the line is not a part of the text of the type: the
    `if x is 1 ; comment` is refused with the "1", and the `if x is 1;comment`
    with the "1;comment" -- the flag that is glued to the type is a part of
    it.

    The twelve types that the v1 knows are carried: the `if x is Integer` and
    the `if x is not Integer` are scripts that load, and the words of the type
    are words and not letters: the `if x is integer` loads too. The type that
    is a variable is carried as well: the `if x is %y%` loads, and the
    percent signs of it are checked at the load.

    The v2 has its own `is` -- the operator of an expression -- and the shape
    of the legacy condition is not one of its forms: the official refuses it
    with "Unexpected \"If\"", because the `if` of the v2 wants the condition
    between parentheses and a body. The tree refuses it too, and the two
    differences that were there -- the line of the refusal of the v2, which
    was the line that comes after the line of the `if`, and the `if x is`
    without a type, which was refused with the complaint of the expression of
    it -- are closed by the items 40 and 41 below.

    The probe of this item is `scripts/measure-the-is.py` (46 cases: forty of
    the v1 and six of the v2).

40. The line of the refusal of the `if` of the v2 — *closed*.
    Measured on the binary of the v2.0.33: the refusal of the
    `if` of the v2 names the line of the `if`, and the tree named the line
    that comes after it.

    | The script | The v2 | The tree |
    |---|---|---|
    | `if x is 1` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `if (x) y := 1` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `if x is` and a body | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `while 1` | refused at the load: *"Unexpected \"While\""* (line 1) | the same |
    | `for x in y` | refused at the load: *"Unexpected \"For\""* (line 1) | the same |
    | `loop 1` | refused at the load: *"Unexpected \"Loop\""* (line 1) | the same |
    | `try` | refused at the load: *"Unexpected \"Try\""* (line 1) | the same |
    | `z := 0` and `while 1` | refused at the load: *"Unexpected \"While\""* (line 2) | the same |

    The tree named the line that comes after the line of the construct: the
    `if x is 1` of the first line of a script was refused with
    "Unexpected \"If\"" and the line 2, and the `while 1` of the second line
    of a script with the line 3. The construct names itself, and the line of
    the refusal is the line of the construct.

    Every construct of the v2 is named this way: the `if`, the `while`, the
    `for`, the `loop` and the `try`. The `catch` named its own line already,
    and the `else` names it the same way now.

    The v1 does not change: the `if` of the v1 refuses the line that holds no
    action, and the answer of it is the one of the items 26 and 29 to 39.

    The probe of this item is `scripts/measure-the-if-of-the-v2.py` (24
    cases: fifteen of the v2 and nine of the v1).
41. The `if x is` of the v2 without a type — *closed*.
    Measured on the binary of the v2.0.33: the condition of a
    construct of the v2 that fails is the refusal of the load, and the
    construct names itself. The tree refused the `if x is` with the complaint
    of the expression of it ("Missing operand.").

    | The script | The v2 | The tree |
    |---|---|---|
    | `if x is` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `if x is 1` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |
    | `if x is Object` | refused at the load: *"Unexpected \"If\""* (line 1) | the same |

    The script of the v2 is loaded in two phases -- the lines of it are read
    and classified, and the expressions of them are parsed after -- and the
    refusal of the load is the one that is reported (the item 16). The
    condition of the `if` is read in the phase of the expressions, and the
    failure of it is the refusal of the load: the `if` names itself, and the
    line of the refusal is the line of the `if`.

    The rule is the same for the other conditions that fail at the end of the
    line: the `if 1 +`, the `if not`, the `if x and` and the `if x .` are
    refused with "Unexpected \"If\"" and the line of the `if`, and the
    `while 1 +` with "Unexpected \"While\"".

    The bracket of the condition keeps its own complaint, because it is
    refused when the lines of the script are read: the `if (` is refused with
    "Missing \")\"" and the line of the `if`, and the `if [1` with
    "Missing \"]\"".

    The `is` of the v2 with a type is an expression of the v2, and the script
    that has it runs: the `if x is Integer` is refused with
    "Unexpected \"If\"" because the body of the `if` is not there, and the
    `if x is Integer` with a body is a script that runs.

    The probe of this item is `scripts/measure-the-if-of-the-v2.py` (the same
    probe of the item 40).
42. The title of the window that has the focus and the criteria of it — *closed*.
    Measured on the tree: the tree died with a panic when the
    title of the window that has the focus carried a character of more than
    one byte -- the LRM of the title of this machine is one (source
    `crates/ahk/src/desktop/criteria.rs:232`): "end byte index 7 is not a
    char boundary; it is inside '\u{200e}' (bytes 5..8 of string)". The panic
    was measured with the title `<LRM>ab<LRM>`, whose eighth byte is inside
    the second LRM of it.

    | The title | The tree |
    |---|---|
    | `<LRM>ab<LRM>` | the title is the title, and no criterion is in it |

    The cut of the text of the criteria fell inside the character: the cut of
    the name of a criterion is the cut of seven bytes -- the `ahk_exe` and the
    `ahk_pid` are seven bytes long -- and it was not on the boundary of a
    character. The cut is on the boundary of a character now: the name of the
    criterion is not there when the cut falls inside a character, and the
    title is the title.

    The behaviour of the desktop does not change: the four names of the
    criteria are read as they were, and the criterion that is in a text that
    carries a character of more than one byte is found: the `<LRM>
    ahk_class Notepad` is the class "Notepad" and the title "<LRM>".

    The test of this item is `crates/ahk/tests/criteria.rs`.

The v1 is done: every name of its surface is carried, the pending table is
empty, and the `#Warn` of the v1 is carried with all of its types. The
behaviour is measured by the sweep of the loads, and what is left of it is
the table of §2.2. The number of
the warnings of the v1 is the number of the binary: the read of a variable
that has no value is warned about twice when the read is the value of an
assignment, and the tree warns twice as well
(`scripts/measure-v1-warnings.py`). The sweep of the loads
(`scripts/sweep-v1-loads.py`) says the same of the loads: the complaint of
the binary and the complaint of the tree are the same, with the
differences of the table of §2.2.

The v2 has no name that the tree refuses for lack of implementation either,
and the three types of its `#Warn` are carried. The warning of the variable
that is read and never written is given when the script is read, and the tree
gives it the way the binary gives it. The classes of the controls of a window
are carried as classes, and the tables of their members are the ones of the
binary.
