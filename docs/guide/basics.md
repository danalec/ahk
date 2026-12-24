# Language guide: basics, lexical structure, types and variables

> ← [Language guide overview](../language-guide.md) | Next: [operators, statements, control flow and loops](expressions-and-control.md)

## The dialects

When no `--dialect` flag is passed, the runner inspects the script's
`#Requires` directives and selects the matching dialect automatically (`v1`,
`v2`, `v2.1`, `ks`, or `ks20`), defaulting to `v2` when no version is named.
When `--dialect=...` is passed, the flag overrules the script, and `#Requires`
is checked against the forced dialect ([below](#requires-the-gate-and-the-check)).

| Command | The dialect |
|---|---|
| `ahk` | the dialect named by `#Requires`, or v2 (v2.0.34) by default |
| `ahk --dialect=v2` | v2, spelled out |
| `ahk --dialect=v1` | v1 -- the v1.1.37.02 |
| `ahk --dialect=v2.1` | the v2 with the mechanisms of the v2.1 |
| `ahk --dialect=ks` | the v2.1 mechanisms and the extensions of KeySharp |
| `ahk --dialect=ks20` | the extensions of KeySharp on the v2 as it is |

The case of the value does not matter. A value that is not one of the five
names is refused before the script is read, on standard error, with exit
code 2:

```
the dialect bogus is not one this tree speaks: the tree speaks v1, v2, v2.1, ks and ks20.
```

```ahk
; this is a v2 script: the names, the operators and the literals are v2's
name := "world"
FileAppend "hello, " name, "*"
```

```json
["hello, world"]
```

```ahk
; the same script in the v1 dialect: a command, commas, a text
name = world
FileAppend, hello %name%, *
```

```json
["hello world"]
```

### `#Requires`: the gate and the check

A script says what it needs on a line of its own. Without `--dialect=...`,
the runner selects the dialect that satisfies the script's `#Requires`
directives (`v1`, `v2`, `v2.1`, `ks`, or `ks20`), and then checks every
`#Requires` line against that dialect at load time. With `--dialect=...`, the
flag overrules the script and `#Requires` confirms that the forced dialect
meets the requirement:

```ahk
#Requires AutoHotkey v2.1
MsgBox "the gate is v2.1 or ks"
```

Running that script with `ahk` automatically selects `v2.1`. Forcing
`ahk --dialect=v2` refuses it at load time:

```json
{"ok":false,"error":"This script requires AutoHotkey v2.1.\n\nCurrent interpreter: AutoHotkey v2.0.34 64-bit","error_line":1}
```

The refusal comes when the script loads, before the script runs. The forms
the line takes:

| The line | What it asks | Met by |
|---|---|---|
| `#Requires v2` | the dialect named `v2` | v2, v2.1, ks and ks20 -- they all answer to the name `v2` |
| `#Requires v2.1` | the v2.1 dialect | v2.1 and ks only |
| `#Requires v1` | the dialect named `v1` | v1 only |
| `#Requires AutoHotkey` | the interpreter, any version | every dialect |
| `#Requires AutoHotkey v2.0.34` | version 2.0.34 or later of the same major | v2 (2.0.34) and v2.1/ks (2.1.0) |
| `#Requires AutoHotkey v2.1` | version 2.1 or later of the same major | v2.1 and ks only |
| `#Requires AutoHotkey v2.1-alpha.18 64-bit` | version 2.1 pre-release or later on 64-bit | v2.1 and ks (64-bit) only |
| `#Requires AutoHotkey >=2.1-alpha.14 <2.2` | version range within 2.1 | v2.1 and ks only |
| `#Requires AutoHotkey >=2.0` | at least 2.0, whatever the major version | v2 and v2.1/ks, not the v1 |

The version may carry an operator before it -- `>=`, `>`, `<`, `<=`, `=`,
`<>` -- or a `+` before or after it, which is the same as no operator: the
version and every later one of the same major. Multiple version constraints
and build specifiers (`64-bit`, `32-bit`, `Unicode`, `ANSI`, `U64`, `U32`,
`A32`) may appear in any order after `AutoHotkey`, and inline `;` comments
are ignored. An empty argument is refused with `Parameter #1 required`. The
version of the dialect is what the comparison reads: 2.0.34 for the v2,
2.1.0 for the v2.1 and the ks, 1.1.37.02 for the v1. `A_AhkVersion` answers
the version of the dialect that runs -- the same number (see
[Known gaps](errors-directives-hotkeys.md#known-gaps)).

A requirement that is met is a step of the report, `op: "requires"`, with
the detail `this runtime is the v2 dialect, and it meets AutoHotkey v2.1`.
The mainline binary reads the first word as the name of the interpreter:
`#Requires v2` runs here and is refused there, and `#Requires AutoHotkey
v2` is the line that runs in both.

### The v2.1 and the KeySharp modes

The two switches are apart from each other, and each changes one thing:

- **The mechanisms of the v2.1** (`--dialect=v2.1`, and `ks` with them):
  the grammar and the runtime of the v2.0.34 plus the optional chain
  (`a?.b`, `a?[i]`, `a?(x)`), the maybe-assign `??=`, the `??` with any
  expression on its left, the `return unset`, the `IsSet` of an
  expression, and the absent-value forms the KeySharp corpus measures
  (`x is unset`, `x = unset`, the `Until` of a `while`). The names do not
  move: the surface is the 843 of the v2. What the official v2.1 adds
  beyond these -- the modules, the structs, the `!~=`, the compatibility
  mode of `#Requires`, the new names -- is in
  [ahk-v2.1-dialect.md](../dialects/ahk-v2.1-dialect.md), with the state of each.
- **The extensions of KeySharp** (`ks` and `ks20`): 136 rows beside the
  table of the v2 -- the typed numbers, the `Struct` of the memory view,
  the `ScriptProcess`, the collection methods, the `Thread` and the
  hotkey settings, the machine names (`Mail`, `GetKeyboardLayout`,
  `WinFromPoint`, `ATan2`, `WinGetEnabled`, `A_HotIf` and the rest). The
  whole surface is 1019 entries. The document of them is
  [ahk-ks-dialect.md](../dialects/ahk-ks-dialect.md).

`ks20` is the proof that the switches are orthogonal: the names of
KeySharp are there, and the mechanisms of the v2.1 are not -- `z ??= 5`
is refused in `ks20` exactly as in the v2.

### The v1 beside the v2

The v1 dialect is not an interpretation of the v2 grammar. It is a dialect
of its own: the parser reads a line of the v1 as a command with positions
separated by commas, the parameters are texts and not expressions, and the
assignment writes a text. The two grammars do not meet, so a script is one
or the other.

**How one parser serves them all.** The lexer is handed the dialect, and it
reads the tokens the dialect knows: `<>` is an operator for v1 and an
illegal character for v2, the single quote begins a text for v2 and a
symbol for v1, and the backtick escape table is the dialect's. The parser
asks the dialect, construct by construct, whether a line is a command or a
call, whether an `if` may carry a legacy comparison, whether a hotkey is a
label. The runtime asks the dialect about values: whether a text that is a
number is false, whether `"5" + 1` concatenates, whether a member that is
not there is refused or answered with an empty text. `crates/ahk/src/dialect.rs`
is the trait that holds every one of those questions, and each method
carries a doc comment saying what the dialect answers and why.

**What is shared, and what is not.**

| | v2 (default) | v1 (`--dialect=v1`) |
|---|---|---|
| Names | the v2 table | the v1 table |
| A statement | an expression, a call, or a call without parentheses | a command with comma-separated positions |
| Assignment | `:=`, `+=`, `++` | `=`, `:=`, `+=`, `++` |
| Strings | `"..."` or `'...'`, backtick escapes, `""` escapes a quote | `"..."`, `""` escapes a quote inside a command position |
| Members | refused when they are not there | answered with an empty text |
| Failures | an error stops the script | many failures are a blank value instead |
| Classes | class definitions and runtime class types | class definitions only; no `Map`/`Array`/`Buffer` |

The name tables are the difference in bulk. v2 carries 242 commands and 103
functions; the class types are `Map`, `Array`, `Buffer`, `File`, `Func`,
`Gui`, `Menu`, `Hotkey`, `Enumerator`, the error classes and the rest. The
v1 carries its own commands and functions, its own 141 built-in variables,
and no class type at all. The whole surface, measured with
`ahk --surface --dialect=<name> --json`, is 843 entries for the v2 and the
v2.1, 408 for the v1, and 1019 for the ks and the ks20. See
`docs/ahk-v2-reference.md` and `docs/ahk-v1-reference.md`, and the subtree
of the surface under `docs/surface/`.

**A note on what "v1" means here.** It is AutoHotkey v1.1.37.02 as measured
on the reference binary, not the archived Python implementation this tree
was ported from. The archive speaks a dialect of its own; it is not the v1,
and nothing here follows it.

## Lexical structure

### Comments

A comment begins with a semicolon and runs to the end of the line. There is
no block comment.

```ahk
; a comment on a line of its own
x := 1   ; and one after a statement
FileAppend x, "*"
```

```json
["1"]
```

A `/* */` block is not a comment. The line is refused:

```ahk
/*
block
*/
FileAppend "never", "*"
```

```json
{"ok":false,"error":"This line does not contain a recognized action.\n     Specifically: /*","error_line":1}
```

The semicolon only begins a comment outside a text. Inside quotes it is
part of the text.

**v2:** in an expression, `x := 1;c` is refused: the text after the semicolon
is not a symbol of the dialect.
**v1:** the same line is refused with "The leftmost character above is
illegal in an expression.", and the refusal names the symbol that begins at
the semicolon.

The text of a command position of the v1 is free text, so a semicolon there
still begins a comment.

### Whitespace and the end of a line

A newline ends a statement. Spaces and tabs separate tokens, and the
distinction between "a space came before this token" and "it did not" is
kept by the lexer, because the dot and the increment depend on it: `x . y`
joins two values, `x.y` reaches into one; `x++` is an increment and `x ++` is
a call of `x` with no arguments.

**v2:** `x ++` is a call statement, so the space matters.
**v1:** there is no call without parentheses, so `x ++` is the increment of
`x`.

A trailing `\r` is whitespace, so a script saved with CRLF line endings
reads the same as one with LF.

### Line continuation

**v2:** a line that ends with an operator continues on the next line, and so
does a line that ends inside a pair of brackets or after a comma.

```ahk
; a line that ends with an operator continues
x := 1 +
     2
FileAppend x, "*"
```

```json
["3"]
```

```ahk
; a line that ends inside an array literal continues
a := [1,
      2,
      3]
FileAppend a.Length, "*"
```

```json
["3"]
```

**v1:** the rule is inverted. The line that *begins* with an operator is
merged with the one before it, and a line that ends with an operator does
not continue. `x := 1 +` and a `2` on the next line are two lines, and the
second is refused with "This line does not contain a recognized action."

```ahk
; v1: the bracket does not continue the line either
x := (1 +
     2)
FileAppend, %x%, *
```

```json
{"ok":false,"error":"Missing \")\"","error_line":3}
```

### Continuation sections

A continuation section is a block of lines that belong to a text or to the
statement above it. It opens with a line that holds a `(` and a list of
options, and it closes with a line whose first non-blank character is `)`.
The lines between are the content.

**v2:** the section may follow a text -- the lines become part of the text,
with the newlines kept -- or it may follow any line that has code, and the
tokens of the section are the tokens of that line. The options are `Join`,
`LTrim`, `LTrim0`, `RTrim0`, `Comments` and the backtick, which turns every
escape in the section into a literal character.

```ahk
; a section that continues a text: the lines are the text, newlines and all
t := "
(
  a
  b
)"
FileAppend t, "*"
```

```json
["a\nb"]
```

```ahk
; the section continues the line above it, and the name is separated by a space
t := "x
(
  a
  b
)y"
FileAppend t, "*"
```

```json
["xa\nby"]
```

An option the dialect does not know is refused with the option named:

```json
{"ok":false,"error":"Invalid option.\n     Specifically: Join"}
```

The section is a thing of the v2. The v1 reads the line differently, and a
`(` that opens one is a bracket of an expression, so the construct does not
carry over. Write the v1 equivalent with `%name%` and concatenation, or
with an expression between brackets.

### Escapes

**v2:** the backtick introduces an escape, both inside a text and outside
one.

| Escape | Means |
|---|---|
| `` `n `` | a linefeed |
| `` `r `` | a carriage return |
| `` `t `` | a tab |
| `` `b `` | a backspace |
| `` `f `` | a form feed |
| `` `v `` | a vertical tab |
| `` `a `` | a bell |
| `` `0 `` | a null character |
| `` `s `` | a space |
| `` `` `` `` | a literal backtick |
| `` `" `` | a literal double quote |
| `` `; `` | a literal semicolon |

An escape for a character that is not in the table is the character itself.
A backtick that is not in a name and not in a text is refused:
`unexpected character '`'`.

**v1:** the escape table is the same but for two entries: `` `a `` is a bell
(it is the same in both here) and `` `s `` is the letter `s`, because the
v1 has no `` `s ``. The escape may also appear inside a name, and it is
expanded before the name is looked at: `x := a`c` writes the name `ac`, and
`x := a`b` writes the name `a` followed by a backspace, which is not a legal
name of a variable.

### Texts

**v2:** a text is between double quotes or between single quotes. The source
keeps the quote that was written, which matters for `Goto`: a label looked
for as `'done'` is a label whose name carries the quotes.

```ahk
; both quote characters make a text
a := "double"
b := 'single'
FileAppend a " " b, "*"
```

```json
["double single"]
```

A quote inside a text of the same kind is escaped with the backtick:

```ahk
; a quote inside a text of the same kind, and one that is not
a := "he said `"hi`""
b := 'it`'s'
FileAppend a " / " b, "*"
```

```json
["he said \"hi\" / it's"]
```

A text does not continue on the next line. A quote that is not closed on the
line it opens is refused. The lines after it are a continuation section
only when the line that comes next opens one, with a `(` and its options.

**v1:** the quote escapes itself: `"a""b"` is the text `a"b`.

```ahk
; v1: the quote escapes itself
x := "a""b"
FileAppend, %x%, *
```

```json
["a\"b"]
```

The same line in v2 is refused, because the two texts have no space between
them:

```json
{"ok":false,"error":"Missing space or operator before this.\n     Specifically: \"b\"","error_line":1}
```

**v2:** `x := "a""b"` needs the space. **v1:** it does not, and the two
quotes are one escape.

**v1:** the single quote is not a delimiter of a text. It begins a symbol,
and the symbol is refused where an expression wants an operand with "The
leftmost character above is illegal in an expression."

**v1:** a quote that is not closed inside a command position is not an
error, because the position is free text. `FileAppend, "abc, *` writes the
text `"abc`. In an expression it is refused with "Missing close-quote",
and the refusal names the text that was read.

**v2:** a quote that is not closed is a failure of the lexer, and the script
does not load.

### Numbers

**v2:** a number is a whole number or a float. A whole number is written in
decimal, or in hexadecimal with a leading `0x`; a leading zero does not make
it octal, so `010` is ten. A float has a point and may have an exponent. A
number may begin with a point, `.5`, but only where a value is expected and
not right after a value: `x.5` is the member `5` of `x`.

```ahk
; the number literals of v2: hex, a leading zero, an exponent, a float
FileAppend 0x10 . " " . 007 . " " . 010 . " " . 1e2 . " " . (1.5 + 1), "*"
```

```json
["16 7 10 100.0 2.5"]
```

A whole number that does not fit in sixty-four bits becomes a float:

```ahk
FileAppend 9223372036854775808, "*"
```

```json
["9223372036854776000"]
```

`0b101` and `1_000` are not v2 numbers: the first is refused as "This
variable name starts with a number, which is not allowed", and the second
the same, because a name may not begin with a digit.

**v1:** a number is a "pure number": it keeps the text that was written, and
that text is what the value answers when it is read as a text. `x := 0x10`
makes `x` the text `0x10`, and `StrLen(x)` is four. A whole number that does
not fit is the largest one that does.

```ahk
; v1: the number keeps its text, and an overflow is clamped
x := 0x10
StringLen, n, x
FileAppend, %x% has %n% letters, *
y := 100000000000000000000
FileAppend, |%y%, *
```

```json
["0x10 has 4 letters","|9223372036854775807"]
```

The scientific notation of the v1 needs a point: `1.0e4` is a number and
`1e2` is a name. The number that a number literal becomes when it is used as
a number is the number, so `x := 0x10` and `x + 0` is 16.

**v1:** a name may begin with a number, and the number alone may be the name
of a variable: `0 := 9` writes the variable "0".

### Names

A name begins with a letter or an underscore, and continues with letters,
digits and underscores. The byte order mark is a letter of a name, and a
name may begin with it. Names are not case sensitive, and the built-in
names are matched the same way: `abs` and `Abs` are one name.

**v1:** the name of a variable may also carry `#`, `$` and `@`, at any
position, and a name may begin with a digit.

**v2:** there are no such marks in a name, and a name that begins with a
digit is refused.

### Keywords

The words the language gives a meaning to are reserved:

```
if else switch case return exitapp while until loop try catch finally throw
for break continue goto true false and or not is in contains as class static
global local super
```

**v2:** a reserved word may not be the name of a variable, and the refusal
says which kind of word it is: a word that begins a statement says that it
may not be the name of a variable, an operator and `not`/`true`/`false`/
`super` are a syntax error, and `in` and `contains` are reserved for a
future of v2 and say so.

**v2:** `elseif` is not a word. A branch of an `if` is written with two
words, `else if`.

**v1:** the words may be the name of a variable. `while := 5` writes the
variable "while", and `x := while` reads it. Only the operators (`and`,
`or`, `not`), the values (`true`, `false`) and `if` keep their meaning.

```ahk
; v2: a reserved word is not a variable name
while := 5
```

```json
{"ok":false,"error":"The following reserved word must not be used as a variable name:\n\"while\"","error_line":2}
```

```ahk
; v1: the words may be the name of a variable
while := 5
x := while
FileAppend, %x%, *
```

```json
["5"]
```

## Values and types

A value is an integer, a float, a text, an object, a reference, or the one
value that means "no value at all". There is no separate boolean type:
`true` and `false` are the integers 1 and 0.

```ahk
; every value has a Type, and a class
FileAppend Type(5) " " Type(1.5) " " Type("s") " " Type([1]) " " Type({}), "*"
```

```json
["Integer Float String Array Object"]
```

| Kind | Written as | `Type()` | `__Class` |
|---|---|---|---|
| Integer | `42`, `0x10` | `Integer` | `Integer` |
| Float | `1.5`, `1e2` | `Float` | `Float` |
| String | `"abc"` | `String` | `String` |
| Object | `{}`, `[1]`, `Map()`, an instance of a class | `Object`, `Array`, `Map`, the class name | the same |
| Reference | `&x`, `IsSetRef` | `VarRef` | `VarRef` |
| A class | `Map`, `Thing` | `Class` | `Class` |
| No value | `unset` | -- | -- |

`Type` of an object is its class. `Type(Map())` is `Map`, `Type([1])` is
`Array`, `Type({})` is `Object`, `Type(Abs)` is `Func`, and `Type(Thing())`
is `Thing`.

**v2:** every value carries `__Class`, and writing it on a value that is not
an object is refused with "Property is read-only.".

**v1:** only an object has `__Class`, and a value that is not an object has
none.

### Integers and floats

An integer and a float are two different values and they stay different: a
division that comes out whole is still a float. `7 // 2` is the whole
division and gives `3`; `7 / 2` gives `3.5`; `4 / 2` gives `2.0`.

```ahk
; a division that comes out whole is still a float
FileAppend (7 / 2) . " " . (7 // 2) . " " . (4 / 2), "*"
```

```json
["3.5 3 2.0"]
```

Only two values that are both numbers compare with `<`, `>`, `<=`, `>=`. A
text and a number do compare, because the text is read as a number first:

```ahk
FileAppend 5 < "6", "*"
```

```json
["1"]
```

But two texts do not:

```json
{"ok":false,"error":"Expected a Number but got a String."}
```

**v1:** the comparison of two texts is a text comparison, and `<` works on
texts.

### Texts and coercion

A number turns into a text when a text is wanted, and a text turns into a
number when a number is wanted. That is what makes the arithmetic of the v2
strict: an operation that wants a number refuses a text that is not one.

```ahk
FileAppend "the answer is " 42, "*"
```

```json
["the answer is 42"]
```

A text and a number on either side of `=` compare by value and without
regard to the case. `==` compares with regard to the case.

```ahk
; the equality without and with the case, and a text against a number
FileAppend ("abc" = "ABC") . " " . ("abc" == "ABC") . " " . ("5" = 5), "*"
```

```json
["1 0 1"]
```

**v1:** the case of a comparison is a setting. `=` is always without regard
to the case, `==` follows `StringCaseSense`, and `<>` is the "not equal" of
the v1.

### Truthiness

A value is true unless it is empty or zero.

| Value | True? |
|---|---|
| `0` | no |
| any other number, including `-1` and `0.0` | yes |
| `""` | no |
| any other text | yes |
| an object, a reference | yes |

**v2:** `"0"` is false, because a text that is the number zero is the number
zero. `"00"` and `"0.0"` are true: the text is kept as it was written.

```ahk
; only the exact text "0" is false in v2
FileAppend ("00" ? 1 : 0) " " ("0" ? 1 : 0) " " ("" ? 1 : 0) " " ("0.0" ? 1 : 0), "*"
```

```json
["1 0 0 1"]
```

**v1:** the text of a condition is a number when the syntax of the v1
accepts it, and the condition is false when that number is zero. The text
that was written between quotes is a string, and a string is true when it is
not empty.

```ahk
; v1: "00" is a number, so it is false
if ("00")
  FileAppend, truthy, *
else
  FileAppend, falsy, *
```

```json
["falsy"]
```

### Objects are not texts

**v2:** reading an object as a text is not allowed, and the refusal names
the class. `FileAppend {}` fails with "Expected a String but got an Object.".

**v1:** the text of an object is the empty text. `Object()` is a blank text,
and `Object() . "a"` is "a".

## Variables

A variable is a name and a value. A name that was never given a value has no
value, and reading it is a failure in v2 and an empty text in v1.

```ahk
; v2: reading a variable that has no value fails
FileAppend nothere, "*"
```

```json
{"ok":false,"error":"This global variable has not been assigned a value.","error_line":2}
```

**v1:** the same read is the empty text, and the script goes on.

```ahk
; v1: a variable that has no value is blank
FileAppend, [%nothere%], *
```

```json
["[]"]
```

### Assignment

Assignment is `:=`. The compound forms are `+= -= *= /= //= &= |= ^= <<= >>=
>>>=` and the concatenation `.=`. The increments are `++` and `--`, before
or after the name.

```ahk
; assignment and its compound forms
x := 5
x += 2
x *= 3
x .= "!" 
FileAppend x, "*"
```

```json
["21!"]
```

One statement may assign several names, separated by commas:

```ahk
x := 1, y := 2
FileAppend x "," y, "*"
```

```json
["1,2"]
```

**v1:** `=` assigns too, and it assigns a **text**: `x = 5` makes `x` the
text `5`, and `x = 5 + 5` makes it the text `5 + 5`. `:=` assigns an
expression.

```ahk
; v1: the equals sign assigns a text, the colon-equals an expression
a = 5
b = 5 + 5
c := 5 + 5
FileAppend, %a%|%b%|%c%, *
```

```json
["5|5 + 5|10"]
```

### Global, local and static

At the top level of a script, a name is a global. Inside a function the name
is a local, and it is a new variable: the function does not see the globals
unless it is told to.

`global` names one or more globals for the function, or, alone, makes every
name in the function a global. `static` makes a variable that keeps its
value between the calls.

```ahk
; a static keeps its value between the calls
Counter() {
  static n := 0
  n += 1
  return n
}
Counter()
Counter()
FileAppend Counter(), "*"
```

```json
["3"]
```

```ahk
; a global inside a function reaches the variable of the script
set_it() {
  global g
  g := 42
}
set_it()
FileAppend g, "*"
```

```json
["42"]
```

**v2:** a function that only *reads* a name sees the global, and a write
makes a local. The rule is not "the name is local because the function
mentions it"; the read of a name that is not a local of the function looks
in the script. Writing to it needs the declaration.

```ahk
; the function reads the global the script wrote...
g := 7
read_it() {
  return g
}
FileAppend read_it(), "*"
```

```json
["7"]
```

**v2:** a nested function writes into the local of the function that holds
it, when that local is declared. The `Local C, S` of the function around it
names the variable, and the arrow function inside it writes into it: the
write of the nested function is the write of the variable of the function
around it.

```ahk
; the arrow function writes into the local of the function that holds it
outer() {
  Local C, S
  set(M) => M = 1 ? (C := 10, S := 20) : (C := 0, S := 0)
  set(1)
  return C + S
}
FileAppend outer(), "*"
```

```json
["30"]
```

The warning of the unassigned variable does not name the local either: the
function around it declares it, and the nested function writes into it.

**v1:** every function has its own scope. The function does not see the
scope of the script, nor the scopes around the call, and only a `global`
declaration makes a name of the script visible in it.

```ahk
; v1: a function does not see the variable of the script
g = 7
r := ReadIt()
FileAppend, [%r%], *
ReadIt()
{
  return g
}
```

```json
["[]"]
```

```ahk
; v1: the global declaration is what makes the name visible
g = 7
r := ReadIt()
FileAppend, [%r%], *
ReadIt()
{
  global g
  return g
}
```

```json
["[7]"]
```

A v1 definition is `f(a)` with the brace on the line that comes next, or
`f(a) {` with the brace on the line of the parenthesis and nothing after it.
The v1 decides with the rest of the line: `f(a) { return a }` is a **call**
of `f`, and it is refused with "Call to nonexistent function.".

**The declarations in v2.**

| Form | Means |
|---|---|
| `global` | every name of the function is a global |
| `global x, y` | `x` and `y` are the globals of the script |
| `local` | no name of the function reaches the script |
| `local x` | `x` is a local, whatever the script holds |
| `static` | every name of the function that is assigned is static |
| `static x := 1` | `x` keeps its value between the calls |

**v1:** a bare `local` is a declaration of no name inside a function, and a
bare `local` or `static` is only accepted as the first statement of the
body. At the top level of the script the bare `global` is refused with "This
line does not contain a recognized action.", because the script is not a
function.

**v2:** the bare `global` at the top level is accepted.

### Writing a name the script builds

The `%name%` form in an expression reads the variable whose name is the
value of `name`.

```ahk
; a name built by the script
which := "target"
target := 99
FileAppend %which%, "*"
```

```json
["99"]
```

A write of such a name is `%name% := value`.

**v2:** the write inside a function is refused unless the name is a local of
the function or the script has the declaration: "This dynamic assignment
requires a \"global\" declaration.".

**v1:** the write inside a function is refused with "This dynamic variable is
blank. If this variable was not intended to be dynamic, remove the % symbols
from it.", whatever the variable of that name is.

### The built-in variables

The dialect carries a set of variables that the runtime answers: `A_Index`,
`A_LineNumber`, `A_Now`, `A_ScreenWidth`, `A_Clipboard`, the loop variables
(`A_LoopFileName`, `A_LoopReadLine`, `A_LoopField`, ...) and the rest. The
full list with the state of each name is in `docs/ahk-v2-reference.md` for
v2 and `docs/ahk-v1-reference.md` for v1.

```ahk
FileAppend A_LineNumber, "*"
```

```json
["1"]
```

**v2:** a built-in variable that the dialect marks as read-only is refused
when a script writes it, and the refusal names the name as the script spelled
it. A built-in that the dialect lets a script write is kept in the table of
the script.

**v1:** no built-in variable of the v1 may be written, and the refusal is
"Not allowed as an output variable." with the name. The concatenation is the
one exception: `A_X .= "y"` is accepted and the built-in keeps the value it
had.

**v1:** the `%name%` of a parameter looks at the environment when the script
has no variable of that name, and `#NoEnv` turns the lookup off.

**v2:** the `%name%` never looks at the environment.

`ErrorLevel` is the variable the v1 commands write. It is not a variable of
v2.

```ahk
; v1: a command that failed leaves the code in ErrorLevel
FileDelete, no_such_file_xyz.txt
FileAppend, ErrorLevel is %ErrorLevel%, *
```

```json
["ErrorLevel is 1"]
```

---

← [Language guide overview](../language-guide.md) | Next: [operators, statements, control flow and loops](expressions-and-control.md)
