# Language guide: errors, directives, hotkeys, cheat sheets and gaps

> ← [Language guide overview](../language-guide.md) | Previous: [functions, classes, objects and references](functions-and-classes.md)

## Errors

### try, catch and finally

`try` runs a body, `catch` handles a failure, and `finally` runs either way.

```ahk
; try and catch
try {
  x := 1 / 0
}
catch as e {
  FileAppend e.__Class ": " e.Message, "*"
}
```

```json
["ZeroDivisionError: Divide by zero."]
```

**v2:** the catch is followed by `as name`, or by a class and `as name`, or
by a class alone, or by nothing. The catch runs when the failure is of the
class named, or of a class derived from it:

```ahk
; the catch of a class catches its derived classes too
try
  throw TypeError("t")
catch Error as e
  FileAppend "base caught: " e.__Class, "*"
```

```json
["base caught: TypeError"]
```

```ahk
; finally runs whether the body succeeded or not
try
  FileAppend "body", "*"
finally
  FileAppend " finally", "*"
```

```json
["body"," finally"]
```

A bare `catch e`, with a name and no `as`, is **not** accepted by this
runtime: it is refused with "the class of a catch is not a class of this
runtime: e". Write `catch as e`. See [Known gaps](#known-gaps).

**v1:** the `try` and the `catch` of the v1 are the v1's:

```ahk
; v1: try and catch, with the braces on their own lines
try
{
  FileAppend, body, *
}
catch
{
  FileAppend, caught, *
}
```

```json
["body"]
```

**v1:** `catch as e` is not a form of the v1, and it is refused with
"Unexpected \"Catch\"". A catch names nothing and the caught value is not
carried into the body.

### throw

`throw` raises a value. The value is usually an error object, and it may be
any value.

```ahk
; an error carries a message, a What and an Extra
try
  throw Error("m", "w", "x")
catch Error as e
  FileAppend e.Message "|" e.What "|" e.Extra, "*"
```

```json
["m|w|x"]
```

### The error classes

The errors of v2 are a tree of classes, and every one of them is made the
way `Error` is: `ClassName(Message, What, Extra)`. These are the classes
this runtime carries, with the base each one derives from:

| Class | Base |
|---|---|
| `Error` | none: it is the root |
| `MemoryError` | `Error` |
| `OSError` | `Error` |
| `TargetError` | `Error` |
| `TimeoutError` | `Error` |
| `TypeError` | `Error` |
| `UnsetError` | `Error` |
| `MemberError` | `UnsetError` |
| `PropertyError` | `MemberError` |
| `MethodError` | `MemberError` |
| `UnsetItemError` | `UnsetError` |
| `ValueError` | `Error` |
| `IndexError` | `ValueError` |
| `ZeroDivisionError` | `Error` |

```ahk
; a class is derived from its base, and a catch of the base catches it
e := PropertyError()
f := IndexError()
FileAppend (e is MemberError) . " " . (f is ValueError) . " " . (e is Error), "*"
```

```json
["1 1 1"]
```

Note that `TimeoutError` derives from `Error` here and not from
`TargetError`. In the reference dialect `TimeoutError` is a kind of
`TargetError`, so a script that catches `TargetError` and expects to catch a
`TimeoutError` too will not catch it; catch `TimeoutError` or `Error`.

A message that is not given is the name of the class. The properties of an
error are `Message`, `What`, `Extra`, `File`, `Line` and `Stack`; the stack
is not carried by this runtime.

**v1:** there is no tree of error classes. A failure of the run is a failure
of the script, and many operations that fail in v2 are a blank value in v1
instead:

| v2 | v1 |
|---|---|
| an unset variable fails | an unset variable is blank |
| a division by zero fails | it is blank |
| an index that is not there fails | it is blank |
| a member that is not there fails | it is blank |
| a bad number in an operation fails | the operation is blank |
| a whole number is exact | the whole number is clamped |

A failure that the v1 does report stops the script, the way it does in v2.

### OnError

`OnError(Callback)` registers a function that handles a failure the script
did not catch. The callback takes the failure and the mode of the handler.

**v1:** `OnError` takes the **name** of the function, which is the form the
v1 scripts write -- `OnError("Handler")`. The object form works in both
dialects, and a v1 script that writes it as a command, `OnError, Handler`, is
a line that holds no action. The callback of the v1 takes the failure alone:
a function of two parameters is refused with "Parameter #1 invalid.".

```ahk
; the handler of the v1 is named, and it is registered by name
OnError("Handler")
x := 1 / 0
FileAppend, still here, *

Handler(err) {
    return 0
}
```

```json
["still here"]
```

### The report of a failure

The runner reports a failure the script did not catch in the `error` and
`error_line` of the report, and the process exits 1. A parse failure exits 2
and the report is a reduced payload.

```ahk
; a failure that nothing catches
x := [1][5]
```

```json
{"ok":false,"error":"Invalid index.","error_line":2}
```

## Directives

A directive is a name that begins with a hash at the start of a line, and
the rest of the line is its argument. A directive that the dialect does not
know is not a directive at all: the line holds no action and is refused.

```ahk
; two directives, and a statement
#Requires AutoHotkey v2.0
#Warn
FileAppend "ok", "*"
```

```json
["ok"]
```

```json
{"ok":false,"error":"This line does not contain a recognized action.\n     Specifically: #NotADirective","error_line":1}
```

**The `#Requires` directive** checks the dialect of the run against the
requirement of the script; it does not select it. The forms, the versions
of the dialects and the refusals are in
[`#Requires`: the gate and the check](basics.md#requires-the-gate-and-the-check).
The official v2.1 adds `#Module`, `#Import` and `#StructPack` to the set;
this runtime does not carry them yet, and a line that holds one is refused
the way an unknown directive is.

**v2:** the nineteen directives are `#ClipboardTimeout`, `#DllLoad`,
`#ErrorStdOut`, `#HotIf`, `#HotIfTimeout`, `#Hotstring`, `#Include`,
`#IncludeAgain`, `#InputLevel`, `#MaxThreads`, `#MaxThreadsBuffer`,
`#MaxThreadsPerHotkey`, `#NoTrayIcon`, `#Requires`, `#SingleInstance`,
`#SuspendExempt`, `#UseHook`, `#Warn` and `#WinActivateForce`.

**v1:** the v1 carries the v2's directives and fifteen of its own:
`#CommentFlag`, `#EscapeChar`, `#HotkeyInterval`, `#HotkeyModifierTimeout`,
`#If`, `#IfTimeout`, `#IfWinActive`, `#InstallKeybdHook`,
`#InstallMouseHook`, `#KeyHistory`, `#MaxHotkeysPerInterval`, `#MaxMem`,
`#MenuMaskKey`, `#NoEnv` and `#Persistent`. The full list is in
`docs/ahk-v1-reference.md`, under "The directives".

**v1:** `#NoEnv` turns off the environment lookup of the `%name%` form.
**v1:** `#Persistent` keeps the script running to serve hotkeys.

**v2:** the `#HotIf` directive is carried, and the hotkeys it guards work on
every backend: `evdev` + `uinput` on Linux, `RegisterHotKey` + the low-level
hooks on Windows, Carbon `RegisterEventHotKey` + `CGEventTap` on macOS, and
`XGrabKey` + XInput2 on FreeBSD.

**The `#Warn` directive** asks for warnings, and the warnings go into the
`warnings` of the report. The types and the modes are the dialect's:

| | v2 | v1 |
|---|---|---|
| Types | `VarUnset`, `LocalSameAsGlobal`, `Unreachable` | `UseUnsetLocal`, `UseUnsetGlobal`, `UseEnv`, `LocalSameAsGlobal`, `ClassOverwrite`, `Unreachable` |
| Modes | `MsgBox`, `StdOut`, `Off` | `MsgBox`, `StdOut`, `OutputDebug`, `Off` |
| Default | on | off |

## Hotkeys and hotstrings

**v2:** a hotkey is registered with a call, and its action is a function of
the script. A hotstring the same.

```ahk
; a hotkey and a hotstring of v2
Hotkey "^a", MyAction
Hotstring ":btw:", Expand

MyAction(ThisHotkey) {
  FileAppend "fired", "*"
}

Expand(ThisHotstring) {
  Send "by the way"
}
```

**v2:** the name of a hotkey that is a line of its own is the text of the
line, and the marker of it is the pair of colons that ends the name. The
characters of the name are not the characters of an expression: the backtick
of the name is the escape of the character that follows it, the same way it
is in a text, and the quote of the name is the key of the quote.

```ahk
; the grave key and the apostrophe key, with CapsLock
CapsLock & `;::MyAction
CapsLock & '::MyAction
```

**Measured on the binary of the v2.0.33**: the name is the text that comes
before the first pair of colons of the line, and it has to be the name of a
hotkey: the line `parts1 := SplitByMultiChar(text1, "::")` is a statement,
and the quote of it opens a text.

**v1:** a hotkey is a line of its own, and the action is a label or the
statement that the line carries. A hotstring is a statement:
`::btw::by the way`, or a body of lines that ends in `return`.

```ahk
; a hotkey of v1, with its label
^a::
  FileAppend, fired, *
return
```

```ahk
; v1: a hotstring is a statement of the script
::btw::by the way
```

```json
{"ok":false,"error":"the hotkeys of this box watch a Linux device; this is not Linux"}
```

**v1:** the section of the script that runs ends at the first hotkey or the
first hotstring. The v1 runs the code that comes before it, and each hotkey
is registered when the section reaches it.

**v2:** there is no such section. The script runs to the end, and a hotkey
registered with `Hotkey` lives as long as the script.

On a machine that is not Linux the hotkeys cannot be registered, and every
dialect says so:

```json
{"ok":false,"error":"the hotkeys are not carried by this runtime.","error_line":1}
```

```json
{"ok":false,"error":"the hotkeys of this box watch a Linux device; this is not Linux"}
```

The keys are written with the usual modifiers: `^` ctrl, `+` shift, `!` alt,
`#` super. `Send "^a"` sends the chord, `Send "+{Tab}"` sends shift and tab,
and `Send "{Raw}text"` sends the text as it is.

## Cheat sheets

### v2 to v1

| v2 | v1 |
|---|---|
| `x := 5` | `x = 5` (a text) or `x := 5` |
| `FileAppend "hi", "*"` | `FileAppend, hi, *` |
| `FileAppend %x%, "*"` | `FileAppend, %x%, *` |
| `Abs 5` | `Abs(5)` in an expression; a function is not a command |
| `StringLen, n` -- no such name | `StringLen, n, text` |
| `StrLen(text)` | `StrLen(text)`; there is no command |
| `if (x > 1)` with the body on the next line | the same |
| `if x = 1` compares the number | `if x = 1` compares the **text** |
| `Loop 3` | `Loop, 3` or `Loop 3` |
| `while` / `Loop` with a `break` | `While` / `Loop` with `Until` |
| `for v in a` walks the values | `for k in a` walks the keys |
| `a.Length` | `a.Length()` |
| `a.Push(v)` | `a.Insert(v)` |
| `a.RemoveAt(i)` | `a.Remove(i)` |
| `o["a"]` needs an `__Item` | `o["a"]` is the property `a` |
| `o.nothing` fails | `o.nothing` is blank |
| `Map("a", 1)` | an object, `o := {a: 1}` |
| `Point(1, 2)` | `new Point(1, 2)` |
| `super.Method()` | `base.Method()` |
| `static M() { ... }` | not allowed |
| `get => expr` | `get { return expr }` |
| `&x` | `ByRef` on the parameter, the name at the call |
| `catch as e` | `catch` |
| `try` / `catch` / `finally` | `try` / `catch` |
| `#HotIf` | `#If` |
| `Hotkey "^a", Fn` | `^a::` and a label |
| `Hotstring(":btw:", ...)` | `::btw::by the way` |
| `"a" 1` needs the space | `"a" 1` does not |
| `` `s `` is a space | `` `s `` is the letter `s` |
| `0x10` is 16 | `0x10` is the text `0x10` |

### v1 to v2

| v1 | v2 |
|---|---|
| `x = 5` | `x := 5` |
| `FileAppend, %x%, *` | `FileAppend x, "*"` |
| `FileAppend, % x + 1, *` | `FileAppend x + 1, "*"` |
| `StringLen, n, text` | `n := StrLen(text)` |
| `MouseGetPos, x, y` | `MouseGetPos &x, &y` |
| `SplitPath, p, n, d, e` | `SplitPath p, &n, &d, &e` |
| `Abs := 5` | refused: a function may not be an output variable |
| `goto Label` | `goto Label` (unchanged) |
| `Gosub Label` | the v2 has no `Gosub`: a function, called by its name |
| `Loop, Read, file` | `Loop Read file` |
| `Loop, Parse, var, "`,"` | `for part in StrSplit(var, ",")` |
| `Until cond` | `Until cond` -- the `Loop` and the `For` take it |
| `a := []` then `a[5] := 7` | `a.Push(v)` for each place |
| `o := Object()` | `o := {}` |
| `o.b := 1` | `o.b := 1` (unchanged) |
| `new C()` | `C()` |
| `this.__Init()` | `__New` |
| `C.Say()` where `Say` is a method | refused: a class has no method of its own |
| `base.M()` | `super.M()` |
| `Clipboard` | `A_Clipboard` |
| `ErrorLevel` | a return value, or a `try`/`catch` |
| `IfInString, x, t` | `InStr(x, t)` |
| `SetFormat, Float, 0.2` | `Format("{:.2f}", x)` |
| `StringCaseSense, On` | `==` where the case matters, `=` where it does not |
| `Send, ^a` | `Send "^a"` |
| `^a::` and a label | `Hotkey "^a", Fn` |
| `::btw::text` | `Hotstring(":btw:", "text")` |
| `#NoEnv` | nothing: v2 never looks at the environment |
| `#Persistent` | nothing: v2 keeps a hotkey alive |

## Known gaps

These are places where the behaviour of this runtime differs from the
reference binary of the dialect it claims to speak, or where a name that the
language has is not carried. They are recorded here because they surprise a
script that was written for the reference dialect, and because a guide that
is quiet about them would be wrong.

- **`is` answers for a value that is not an object too.** The v2 binary
  answers 0 for `3 is Object` and 1 for `3 is Integer`, and this runtime does
  the same: the classes of the kinds of a value are `Integer`, `Float`,
  `String`, `Number` and `Primitive`, and the chain of them goes from the
  `Integer` and the `Float` to the `Number`, from the `Number` and the
  `String` to the `Primitive`, and from the `Primitive` to the `Any`. The
  class of an object is the class of it, and `b is Beta` answers 1.
- **`IsSet(x)` asks about the value, not the name.** The reference binary
  carries the name `IsSet` and this tree carries it too, but the two ask
  different questions: the v2 asks whether the **value** it is given is a
  variable that has one, and the v1 asks about the **name** -- `IsSet(x)`
  asks whether `x` has a value. `IsSetRef(&x)` asks the same question of
  the v2 with a reference, and answers 1 for a variable that has a value
  and 0 for one that has not.
- **`??=` is not an operator of the v2.0.33.** `q ??= 5` is refused with a
  syntax error on the `??` in the v2 and the ks20. Write `q := q ?? 5`, or
  guard with `IsSetRef`. The v2.1 and the ks carry the operator
  ([ahk-v2.1-dialect.md](../dialects/ahk-v2.1-dialect.md)).
- **A bare `catch e` is not accepted by the v2.** Measured on the binaries of
  v2.0.33 and of v2.1-alpha.39, `catch e` is refused with "Invalid class."
  and "Specifically: e", the way this runtime refuses it; the v1 accepts it
  in the reference and here. Write `catch as e` (or a class and `as e`) in
  the v2.
- **`TimeoutError` does not derive from `TargetError`.** The reference
  dialect makes `TimeoutError` a kind of `TargetError`. This runtime derives
  it from `Error` directly, so `catch TargetError` does not catch a
  `TimeoutError` made by `TimeoutError(...)`. The other classes of the tree
  derive as the dialect says; the table is in the section on errors.
- **`A_ScriptName` is `*`.** The script of the runner arrives on the
  standard input and has no file, so the name of the script is the name of
  the standard input.
- **The v2 has no `Gosub`.** A v2 line that begins with `Gosub` reads `Gosub`
  as a variable that has no value, the way the binaries of v2.0.33 and of
  v2.1-alpha.39 read it. The v1 carries it: `Gosub Name` and `Gosub, Name`
  run the label and come back at its `return`.
- **`break N` and `continue N` are not carried.** `continue 2` is refused
  with "Unexpected \"2\"".
- **The `Until` of a `while` is behind the v2.1 gate.** The v2 carries the
  `Until` of a `Loop` and a `For`, as the v2 documentation does; a `while`
  that carries one is refused with "Unexpected \"Until\"" in the v2.0.33,
  and read behind `--dialect=v2.1`. The form is the KeySharp corpus's, not
  the upstream v2.1's -- the upstream parser attaches `Until` to a loop
  excluding the `while` ([ahk-v2.1-dialect.md](../dialects/ahk-v2.1-dialect.md)).
- **The v2.1 mechanisms are carried behind the gate.** The gate carries the
  optional chain, the `??=`, the `??` of an expression, the `return unset`,
  the `IsSet` of an expression, the `!~=`, the modules, the runtime of the
  structs, the `Props`, the virtual references, the compatibility mode of
  `#Requires` and the new names of the official v2.1. The table of each one,
  with the measurement behind it, is in
  [ahk-v2.1-dialect.md](../dialects/ahk-v2.1-dialect.md).
- **`in` and `contains` are reserved and do nothing.** The lexer reserves
  them for a future of v2, and an expression that uses them is refused with
  "Unexpected reserved word.".
- **There is no case-sense setting in v2.** The v1 sets the case of the
  comparison with `StringCaseSense`. The v2 has no such name: the operator
  itself says which comparison it is, `=` without the case and `==` with it.
- **A text and a text do not compare with `<` or `>`.** The reference v2
  compares two texts. This runtime wants two numbers, and refuses with
  "Expected a Number but got a String.". `StrCompare` is the way to compare
  two texts.
- **`StrCompare` does not take the case option.** `StrCompare(a, b,
  "CaseSense")` is refused with "Parameter #3 of StrCompare is invalid.".
- **The hotkeys need a Linux desktop.** On any other machine a hotkey or a
  hotstring fails the script with the reason, in every dialect, so the
  examples of the hotkey section cannot be run here.
- **The `%name%` of a v1 expression reads nothing.** In a **command
  position** the `%name%` substitution works as documented, and the
  substitution or the forced expression is the form a v1 script uses in
  practice. Inside an expression of `:=` the same form is accepted and
  leaves an empty text, even when the variable has a value: `a = 5` then
  `y := %a%` leaves `y` blank. Write `y := a` instead.

---

← [Language guide overview](../language-guide.md) | Previous: [functions, classes, objects and references](functions-and-classes.md)
