# Language guide: operators, statements, control flow and loops

> ← [Language guide overview](../language-guide.md) | Previous: [basics, lexical structure, types and variables](basics.md) | Next: [functions, classes, objects and references](functions-and-classes.md)

## Operators

### Arithmetic

| Operator | Means | Example | Answer |
|---|---|---|---|
| `+` | add | `1 + 2` | `3` |
| `-` | subtract | `5 - 2` | `3` |
| `*` | multiply | `3 * 4` | `12` |
| `/` | divide | `7 / 2` | `3.5` |
| `//` | whole divide | `7 // 2` | `3` |
| `**` | power | `2 ** 10` | `1024` |
| `**` | power | `2 ** 10` | `1024` |
| `-x` | negate | `-3` | `-3` |
| `+x` | unary plus | `+3` | `3` |

There is no remainder **operator**: `%` is the deref of a name. The remainder
is the function `Mod`:

```ahk
; the remainder is a function, and the power binds tighter than the minus
FileAppend Mod(7, 3) . " " . (2 ** 10) . " " . (-2 ** 2), "*"
```

```json
["1 1024 -4"]
```

A script that writes the remainder operator is refused:

```ahk
; `%` is the deref of a name, not a remainder
FileAppend (7 % 3), "*"
```

```json
{"ok":false,"error":"Missing ending \"%\"\n     Specifically: % 3), \"*\")","error_line":2}
```

`-2 ** 2` is `-4`: the power binds tighter than the unary minus.

A division by zero is a failure in v2, and a blank in v1.

```ahk
try
  x := 1 / 0
catch as e
  FileAppend e.__Class ": " e.Message, "*"
```

```json
["ZeroDivisionError: Divide by zero."]
```

```ahk
; v1: a division by zero is blank
x := 1 / 0
FileAppend, [%x%], *
```

```json
["[]"]
```

**v1:** the sum of a text and a number is a concatenation. `"5" + 1` is `51`,
and so is `5 + "1"`.

```ahk
; v1: the plus of a written text concatenates
FileAppend, % ("5" + 1), *
```

```json
["51"]
```

**v2:** the same expression refuses a text on the left of the `+` that is
not a number: "Expected a Number but got a String.".

### Concatenation

Two values side by side are one value. The space between them is what makes
it so, and the dot does the same thing with an explicit operator.

```ahk
; side by side, and with the dot
FileAppend ("a" 1 + 2) . " " . (1 + 2 "d") . " " . (5 . 6), "*"
```

```json
["a3 3d 56"]
```

The precedence is why `"a" 1 + 2` is `a3` and `1 + 2 "d"` is `3d`: the
concatenation binds looser than the addition, so the addition is done first
on each side, and then the pieces are joined.

**v2:** a pair of values with no space between them is refused with "Missing
space or operator before this."
**v1:** the space is not needed.

### Comparison

| Operator | Means |
|---|---|
| `=` | equal, without regard to the case |
| `==` | equal, with regard to the case |
| `!=` | not equal, with regard to the case |
| `!==` | not equal, including the type |
| `<`, `>`, `<=`, `>=` | the order of two numbers |
| `~=` | the left text matches the right pattern |
| `is` | the left value is of the right class |
| `in`, `contains` | reserved for a future of v2; they do not work yet |

```ahk
; v2: the equality with the case, the without, and a case-insensitive difference
FileAppend ("abc" = "ABC") . " " . ("abc" == "ABC") . " " . ("abc" != "ABC"), "*"
```

```json
["1 0 0"]
```

The pattern of `~=` is exact, and the one option the engine carries is
`(?i)`, which takes the case away:

```ahk
FileAppend "A" ~= "(?i)a", "*"
```

```json
["1"]
```

`is` compares a value with a class, and every object is an `Object`:

```ahk
; a value is of the class of its prototype chain
class Alpha {
}
class Beta extends Alpha {
}
b := Beta()
FileAppend (b is Beta) " " (b is Alpha) " " (b is Object) " " (3 is Object), "*"
```

```json
["1 1 1 0"]
```

See [Known gaps](errors-directives-hotkeys.md#known-gaps) for the values that are not objects.

**v1:** `<>` is the not-equal of the v1, and the v2 does not know it.
**v1:** `<` and `>` compare two texts when both sides are texts.

### Logic

`and`/`&&`, `or`/`||`, `not`/`!`, and the or-maybe `??`.

**v2:** `&&` and `||` answer the operand and not a truth: `1 && 2` is `2`,
and `0 or 5` is `5`.

```ahk
; the logical operators answer the operand
FileAppend (1 && 2) . " " . (0 or 5) . " " . (not 0), "*"
```

```json
["2 5 1"]
```

**v1:** `&&` and `||` answer one and zero.

```ahk
; v1: the logic answers a number
FileAppend, % ("a" && "b") "|" (1 || 0), *
```

```json
["1|1"]
```

`??` answers the left side when the variable has a value, and the right side
when it does not:

```ahk
; the or-maybe of a global that was never assigned
F() {
  global q
  return q ?? 7
}
FileAppend F(), "*"
```

```json
["7"]
```

`??` is guarded by v2's unset rule: the left side must be a name.

### Bitwise and shifting

`|`, `^`, `&`, `<<`, `>>`, `>>>`, `~`, and the compound forms of each. The
`&` in front of a value is the reference: `&x` is a pointer to the variable
`x` and not the bit-and of anything.

```ahk
; the bitwise operators and a shift
FileAppend (6 & 3) . " " . (6 | 3) . " " . (1 << 4), "*"
```

```json
["2 7 16"]
```

### Assignment operators

`:=`, `+=`, `-=`, `*=`, `/=`, `//=`, `|=`, `^=`, `&=`, `<<=`, `>>=`, `>>>=`,
`.=`, and `++`/`--`.

### Increment

`x++` and `x--` are postfix, and `++x` and `--x` are prefix. The difference
is the value the expression leaves: the postfix form leaves the value the
variable had, and the prefix form leaves the new one.

```ahk
x := 5
FileAppend x++ . " " . x . " " . (++x), "*"
```

```json
["5 6 7"]
```

**v2:** `x ++`, with a space, is a call of `x` and not an increment.
**v1:** the space does not matter. `5--3` is five minus three in v2 and an
increment in v1, where `++` and `--` after a number are the increment of the
variable of that name.

**v2:** the increment of a literal is refused at the load.
**v1:** the increment of a literal is accepted, and the value of the
expression is the empty text.

### Precedence

From the loosest to the tightest. The numbers are the ones in
`ahk::precedence`, which is the table of the v2 documentation.

| Precedence | Operators |
|---|---|
| 1 | `,` |
| 2 | `:=` `+=` `-=` `*=` `/=` `//=` `|=` `^=` `&=` `<<=` `>>=` `>>>=` `.=` |
| 3 | `? :` |
| 4 | `??` |
| 5 | `or` `\|\|` |
| 6 | `and` `&&` |
| 7 | `not` |
| 8 | `is` `in` `contains` |
| 9 | `=` `==` `!=` `!==` |
| 10 | `<` `>` `<=` `>=` |
| 11 | `~=` |
| 12 | `,` the concatenation of a space, and `.` |
| 13 | `\|` |
| 14 | `^` |
| 15 | `&` |
| 16 | `<<` `>>` `>>>` |
| 17 | `+` `-` |
| 18 | `*` `/` `//` |
| 19 | `-x` `+x` `!x` `~x` `&x` |
| 20 | `**` |
| 21 | `++` `--` |

The power binds tighter than the unary minus, which is why `-2 ** 2` is `-4`.
The concatenation binds tighter than the comparison and looser than the
addition, which is why `"a" 1 + 2` is `a3`.

## Statements

A v2 statement is a line. The forms are:

| Form | Example |
|---|---|
| an assignment | `x := 1` |
| an expression | `1 + 1` |
| a call, with parentheses | `Abs(-3)` |
| a call, without parentheses | `Abs 5` |
| a member call, without parentheses | `obj.Method 1, 2` |
| a block | `{ ... }` |
| a control-flow word | `if`, `loop`, `while`, `for`, `switch`, `try`, `return`, `break`, `continue`, `throw`, `goto`, `exitapp` |
| a function definition | `Name(a) { ... }` |
| a class definition | `class Name { ... }` |
| a declaration | `global x`, `static y := 1` |
| a directive | `#Warn` |

### The command-call form

A name at the start of a line, with no parentheses, is a call statement whose
parameters are the rest of the line, separated by commas. Every function may
be written that way: a built-in and a function of the script alike.

```ahk
; FileAppend and Abs as call statements
FileAppend "hello", "*"
Abs 5
FileAppend "done", "*"
```

```json
["hello","done"]
```

The parameters may be expressions, and a comma separates them. The space
before the first parameter is what tells the parser that this is a call and
not the bare name of a variable:

```ahk
; the space is the operator, and a member call works the same way
class Point {
  __New(x, y) {
    this.x := x
    this.y := y
  }
  Show(gap) {
    return this.x gap this.y
  }
}
p := Point(1, 2)
p.Show ":"
FileAppend "done", "*"
```

```json
["done"]
```

**v2:** there is no "command" as a kind of name. The parser decides by the
syntax, and the v2 documentation says that every function may be written
this way.

### The legacy command form

The v1 has commands, and a command is a name, a comma, and the positions of
the command. A position is **arguments of the command**, not expressions:
most of them are free text, and the ones that name a variable to write are
names.

```ahk
; v1: a command with its positions, the first one a text
FileAppend, hello world, *
```

```json
["hello world"]
```

```ahk
; v1: the second position is the name of the variable to write
text = hello world
StringLen, n, text
FileAppend, %text% is %n% letters, *
```

```json
["hello world is 11 letters"]
```

The positions come in three shapes, and the reference table says which shape
each one has:

| Shape | Means | Example |
|---|---|---|
| Value | an expression, or the text of the position | `FileAppend, %x%, *` |
| Output | the name of a variable the command writes | `StringLen, n, text` writes `n` |
| Variable | the name of a variable the command reads or writes | `VarSetCapacity(y, 100)` empties `y` |

**The `%name%` substitution.** A position is text, and `%name%` inside it is
the value of that variable. A position that begins with `%` and a space is an
**expression**: `FileAppend, % x + 1, *` writes the value of the expression.

A position that begins with `%` and a space is an **expression**:

```ahk
; v1: the percent-substitution in a position, and a forced expression
x = 5
FileAppend, x is %x%, *
FileAppend, % "x+1 is " (x + 1), *
```

```json
["x is 5","x+1 is 6"]
```

**v1:** the command must be a command of the v1. `StrLen "abc"` is a line
that holds no action, and the load refuses it with the text of the line,
because `StrLen` is a function of the v1 and not a command.

**v1:** the command's number of positions is checked when the script loads,
and the complaint is "X requires at least N parameter(s)." or "Parameter #N
required".

**v2:** a call is checked when it runs, and the complaint names the function
when the script writes the call, and does not when the call goes through a
value.

### Blocks

A block is a brace, statements, and a brace that closes it. The brace is on
the line of the construct that takes the block, and a statement after the
closing brace is not part of the block.

```ahk
; a block
if (1) {
  x := 1
  y := 2
}
FileAppend x "," y, "*"
```

```json
["1,2"]
```

**v2:** content on the line of the opening brace is refused: `if (1) { return
2 }` fails with "Unexpected \"If\"".
**v1:** the same line is refused with "Unexpected \"{\"".

### The semicolon and the comma in a list

A statement may be a list of items separated by commas, and the items run in
order:

```ahk
; a comma at the start of a line continues the list of the line above
a := 1, b := 2, c := a + b
FileAppend c, "*"
```

```json
["3"]
```

## Control flow

### if and else

`if` takes a condition, and the body is a statement or a block. `else` takes
the other side, and `else if` chains them.

```ahk
; if, else if and else
n := 2
if (n = 1)
  FileAppend "one", "*"
else if (n = 2)
  FileAppend "two", "*"
else
  FileAppend "many", "*"
```

```json
["two"]
```

The condition is an expression. The parentheses may be left out, and the
last word of the condition may be the operand:

```ahk
x := 1
if x
  FileAppend "true", "*"
```

```json
["true"]
```

**v1:** the `if` is a command and its forms are its own:

| v1 form | Means |
|---|---|
| `if (expr)` | the expression is the condition |
| `if Var = Text` | the legacy comparison: the value of `Var` against the **text** that follows |
| `IfInString, var, text` | the value contains the text |
| `IfNotInString, var, text` | it does not |
| `IfWinActive` | a window is active |
| `IfMsgBox` | the last message box answered a button |
| `IfEqual`, `IfGreater`, ... | the legacy comparisons |

```ahk
; v1: the legacy comparison is against the text, not the expression
x = 5
if x = 1 + 1
  FileAppend, compared-with-text-1+1, *
else
  FileAppend, not-equal, *
```

```json
["not-equal"]
```

```ahk
; v1: the contains commands, with the body on the next line
x = abc
IfInString, x, b
  FileAppend, has-b, *
```

```json
["has-b"]
```

**v1:** the `if` of the v1 parses the text that follows the condition and
does not run it. `if (1) FileDelete, marker.txt` on one line does not delete
anything; the body is the line that comes next.

**v1:** the v1 does not report a failure of the condition. `if 1/0` is false
and the body does not run. **v2:** the failure of a condition is reported.

**v1:** `else` is a command of its own, and it takes no parameter. It is the
other side of the `if` that comes before it.

### The ternary

`cond ? a : b` is an expression. It evaluates one side only.

```ahk
n := 0
FileAppend (n ? "yes" : "no"), "*"
```

```json
["no"]
```

### switch

`switch` compares the value of the subject with each `case`, and runs the
body of the first that matches. `default` takes the rest. A case may list
several values with commas, and a case with no body shares the body of the
next one.

```ahk
; switch with a default
n := 5
switch n {
case 1:
  FileAppend "one", "*"
case 2, 3:
  FileAppend "two or three", "*"
default:
  FileAppend "something else", "*"
}
```

```json
["something else"]
```

**v2:** the cases are compared without regard to the case, and a case may be
an expression or a range.

**v1:** `switch` is a command with its own grammar, and `case` and `default`
are names there.

### goto and labels

**v2:** `goto` names a label, and a label is a name followed by a colon at the
start of a line. A goto must not jump into a block that does not enclose it.

```ahk
; a label and a goto
goto Done
FileAppend "never", "*"
Done:
FileAppend "done", "*"
```

```json
["done"]
```

**v1:** the labels are how a hotkey and a timer name their action, and
`goto` reaches them the same way.

**v1:** `Gosub` is carried: `Gosub Name` and `Gosub, Name` run the label and
come back at its `return`, and a label that is not there is refused at the
load with "Target label does not exist." The v2 has no `Gosub` -- the line
reads `Gosub` as a variable that has no value -- so a function called by its
name does the job there.

### exitapp

`ExitApp` ends the script with a code, and the code goes into the `exit_code`
of the report:

```ahk
; the code of the end of the script goes into the report
FileAppend "stopping", "*"
ExitApp 3
```

```json
{"ok":true,"output":["stopping"],"exit_code":3}
```

**v1:** `ExitApp, code` is a command.

### return, break and continue

`return` ends the call and answers a value. `break` leaves the loop.
`continue` goes to the next turn of the loop.

```ahk
; break and continue
Loop 5 {
  if (A_Index = 2)
    continue
  if (A_Index = 4)
    break
  FileAppend A_Index, "*"
}
```

```json
["1","3"]
```

`return` outside a function ends the script, and so does `return` with no
value at the top level.

## Loops

### The counted loop

`Loop N` runs the body N times, and `A_Index` counts the turns from one.

```ahk
; a counted loop
Loop 3
    FileAppend A_Index, "*"
```

```json
["1","2","3"]
```

**v2:** the count is an expression.
**v1:** the count is a number and not an expression: `loop n` is skipped
unless `n` is a number, and so are `loop 1+1` and `loop 2.7`.

### The conditional loop

`while cond` runs the body while the condition is true.

```ahk
; a while loop
i := 0
while (i < 3) {
  i += 1
  FileAppend i, "*"
}
```

```json
["1","2","3"]
```

**v2:** the `Loop` and the `For` take an `Until` clause, checked after each
turn, even a turn that `Continue` cut short:

```ahk
; v2: the Until of a Loop, checked at the end of the turn
x := 1
y := 20
Loop
{
  x *= 2
}
Until x > y
FileAppend x, "*"
```

```json
["32"]
```

A `while` that carries an `Until` is refused in the v2.0.33 with
"Unexpected \"Until\"".

**v2.1:** the `while` takes the `Until` too -- the body runs before the
condition is read on every turn, and `while true { x++ } Until (A_Index == 5)`
leaves `x` at six. This form comes from the KeySharp corpus
(`flow-until.ahk`); the official `Until` page documents the `Loop` and the
`For` only, and the upstream v2.1 parser attaches `Until` to a loop
excluding the `while`. See [ahk-v2.1-dialect.md](../dialects/ahk-v2.1-dialect.md).

**v1:** `until cond` is the condition of the loop whose body comes before it,
and it is checked at the end of each turn:

```ahk
; v1: until is the condition of the loop, checked at the end of the turn
i = 0
Loop
{
  i += 1
}
Until i >= 3
FileAppend, %i%, *
```

```json
["3"]
```

A v1 `until` that no loop takes is refused with "UNTIL with no matching
LOOP".

### The for loop

`for value in source` walks the values of an enumerable. `for key, value in
source` walks the key and the value together.

```ahk
; for over an array, and over a map with its keys
a := [10, 20]
for v in a
    FileAppend v, "*"
m := Map("a", 1, "b", 2)
FileAppend "|", "*"
for k, v in m
    FileAppend k "=" v " ", "*"
```

```json
["10","20","|","a=1 ","b=2 "]
```

`A_Index` counts the turns of a `for` loop too.

```ahk
; the index of a for loop
for v in [7, 8]
    FileAppend A_Index ":" v " ", "*"
```

```json
["1:7 ","2:8 "]
```

**v2:** the source must be enumerable. A source that is not is refused with
"Value not enumerable." on the line of the loop.

**v1:** the `for` of the v1 walks the **keys** of an array and nothing else:
`for i in [10, 20]` gives `i` the values 1 and 2. The source that is not an
array walks nothing and does not fail. The v1 also names the word that is
missing: "This \"For\" is missing its \"in\".".

```ahk
; v1: the for variable takes the key, not the value
a := [10, 20]
for i in a
  FileAppend, %i%, *
```

```json
["1","2"]
```

### Loop Files

`Loop Files` walks the files of a folder. The loop variables of v2 carry the
parts of each name.

```ahk
; the loop variables of a file loop
FileAppend Type(A_LoopFileName), "*"
```

```json
["String"]
```

**v1:** the flavours of the v1 loop are `Loop Files`, `Loop, Read, file`,
`Loop, Parse, var, delimiters` and `Loop, Reg`. The loop variables of the v1
are `A_LoopFileName`, `A_LoopFileFullPath`, `A_LoopReadLine`, `A_LoopField`
and the rest of the family.

### The guard rails

A loop cannot run forever. The runtime stops a script that does not finish:
20 000 statements, 1 000 turns of a `while` body, 1 000 nested calls. A loop
that trips a limit reports it as an error on the line of the statement:

```ahk
; a loop that never ends trips the statement limit
Loop {
  x := 1
}
```

```json
{"ok":false,"error":"the script ran more than 20000 statements","error_line":3}
```

---

← [Language guide overview](../language-guide.md) | Previous: [basics, lexical structure, types and variables](basics.md) | Next: [functions, classes, objects and references](functions-and-classes.md)
