# The v2.1: the mechanisms beside the v2.0.34

The `--dialect=v2.1` is the v2.0.34 with the mechanisms of the AutoHotkey
v2.1 beside it. The names do not move -- the surface is the 843 of the v2 --
and only the grammar and the runtime rules that the v2.1 adds are gated.
This document is the guide to that gate, and the record of what the
official v2.1 documentation says beside what the tree carries.

The official v2.1 is an **alpha**: the initial baseline matrix was read from
**2.1-alpha.39** out of the `alpha` branch of
[AutoHotkey/AutoHotkeyDocs](https://github.com/AutoHotkey/AutoHotkeyDocs/tree/alpha)
and [AutoHotkey/AutoHotkey](https://github.com/AutoHotkey/AutoHotkey/tree/alpha),
and measured with `scripts/probe-v2.1-reference.py` in
[ahk-v2.1-reference-matrix.md](../ahk-v2.1-reference-matrix.md) (69 same / 54
differ in that first pass). Since then, `--dialect=v2.1` has been aligned and
audited symbol-by-symbol against **`2.1-alpha.40`** (all **836** audit symbols
verified or host-only, `0` bugs, `0` unreviewed in
`crates/ahk/reference/audit/v2.1.tsv`; host matrix in
[`docs/capabilities-v2.1.md`](../capabilities-v2.1.md)). Where historical notes
below refer to the earlier `alpha.39` pass, see the parity tracking and
reference matrix pages for the current closure.

One thing the reader must know up front: **the v2.1 the tree speaks is not
only the upstream's.** Some of the gated mechanisms come from the test
suite of KeySharp, which states that it speaks the v2.1-alpha.37, and the
upstream parser does not carry them. The two are told apart below, in
[The mechanisms the tree carries](#the-mechanisms-the-tree-carries) and
[Where the tree's v2.1 is KeySharp's](#where-the-trees-v21-is-keysharps-not-upstreams),
each with its source.

- [The gate](#the-gate)
- [Where the official documentation lives](#where-the-official-documentation-lives)
- [The boundary: what the v2.0 already has](#the-boundary-what-the-v20-already-has)
- [The mechanisms the tree carries](#the-mechanisms-the-tree-carries)
- [What the official v2.1 adds and the tree does not carry yet](#what-the-official-v21-adds-and-the-tree-does-not-carry-yet)
- [Where the tree's v2.1 is KeySharp's, not upstream's](#where-the-trees-v21-is-keysharps-not-upstreams)
- [The measurements](#the-measurements)
- [Where this rests](#where-this-rests)

---

## The gate

| Command | What it carries |
|---|---|
| `ahk` / `ahk --dialect=v2` | the v2.0.34 -- the default |
| `ahk --dialect=v2.1` | the v2.0.34 and the mechanisms of the v2.1 |
| `ahk --dialect=ks` | the mechanisms of the v2.1 and the extensions of KeySharp |
| `ahk --dialect=ks20` | the extensions of KeySharp without the mechanisms of the v2.1 |

The two switches are apart from each other: `extended` gates the
mechanisms, `keysharp` gates the names, and `ks20` is the proof -- the
names of KeySharp are there, and `z ??= 5` is refused with a syntax error
exactly as in the v2. The dialect is one struct, `V2`, with the two flags
(`crates/ahk/src/dialect.rs`).

**The `#Requires` line selects the gate when no `--dialect` flag is passed,
checks the gate at load, and behind the gate selects the mode.** The version
the comparison reads is the dialect's own: 2.0.34 for the v2, 2.1.0 for the
v2.1 and the ks, 1.1.37.02 for the v1. A requirement whose version 2.0.x also
meets sets the v2.0 compatibility mode in the v2.1, the way the official v2.1
reads it at load. Measured:

| The line | v2 (`--dialect=v2`) | v2.1 / ks (or auto-detected) |
|---|---|---|
| `#Requires AutoHotkey v2.1` | refused: `This script requires AutoHotkey v2.1.` | met |
| `#Requires AutoHotkey v2.1-alpha.18 64-bit` | refused | met (on 64-bit) |
| `#Requires AutoHotkey >=2.1-alpha.14 <2.2` | refused | met |
| `#Requires AutoHotkey v2.0.32` | met | met (2.1.0 is later, same major) |
| `#Requires v2` | met | met -- every v2-family dialect answers to the name `v2` |
| `#Requires v2.1` | refused | met -- selects v2.1 when no `--dialect` flag is given |

The forms and the operators of the line are in the language guide,
[`#Requires`: the gate and the check](../language-guide.md#requires-the-gate-and-the-check).

**What the gate does not change.** The surface keeps the table of the
v2.0.34 and adds the names the v2.1 gives the gate: `ahk --surface
--dialect=v2.1 --json` answers 877 entries -- the 843 of the v2 plus the
names the gate adds: the functions `Throw`, `Props`, `DefineProp`, `ATan2`,
`WinGetAlwaysOnTop`, `WinGetEnabled`, `ObjCreateWithDataPtr`,
`ObjGetDataPtr`, `ObjGetDataSize` and `ObjSetDataPtr`, the variables
`A_HotIf`, `A_KeybdHookInstalled` and `A_MouseHookInstalled`, the methods
`Object.Props`, `Error.Show`, `Gui.OnMessage`, `Gui.Control.OnMessage`,
`Gui.Edit.SetCue`, `Gui.ComboBox.SetCue` and
`Gui.FontHandle`, and the classes `Module`, `Struct`, `PropRef`, `VarRef`
and the ten numeric struct types -- while the plain v2 still answers 843.
None of the added entries is reported as pending. The `dialect`
field of the report names them all `v2`.
`A_AhkVersion` answers the version of the dialect that runs: `2.0.34` in
the v2, and `2.1.0` behind the gate -- the same number the `#Requires`
comparison reads. The runner, the report, the guard rails
and the desktop are the same.

## Where the official documentation lives

The v2.1 documentation is not on the website beside the v2's -- it is the
`alpha` branch of the documentation repository. The pages this document
rests on:

| The page | What it holds |
|---|---|
| `docs/v2.1-changes.htm` | the overview: high impact, compatibility mode, low impact, backward-compatible additions |
| `docs/ChangeLog.htm` | the alpha releases, alpha.1 to alpha.39, with the version tags of each change |
| `docs/Language.htm` | the unset expression: what may be unset, and where |
| `docs/Variables.htm` | the operator table: `var?`, `??`, `??=`, `!~=`, `&` |
| `docs/Functions.htm` | the unset parameter, the mandatory after the optional, the function definition expression, the default return |
| `docs/Objects.htm`, `docs/lib/Class.htm` | the parameterized property, the `Class.Call` of the dynamic class |
| `docs/Structs.htm` | the typed property, the struct class, the numeric types, the pointer and the array |
| `docs/Modules.htm`, `docs/lib/_Module.htm`, `docs/lib/_Import.htm` | the module, the import, the search path |
| `docs/lib/_Requires.htm` | the compatibility mode |
| `docs/lib/IsSet.htm`, `docs/lib/Type.htm`, `docs/lib/Props.htm`, `docs/lib/PropRef.htm` | the names the v2.1 changes or adds |
| `docs/lib/Until.htm`, `docs/lib/While.htm` | the `Until` of a `Loop` and a `For` -- not of a `while` |
| `source/defines.h`, `source/script.cpp`, `source/script_expression.cpp` (the interpreter repo) | the parser and the evaluator, where the documentation is quiet |

## The boundary: what the v2.0 already has

These are not v2.1 additions, and the tree carries them in the default
dialect -- measured on the v2 the same day:

| The form | The v2 answers |
|---|---|
| the `unset` keyword, `x := unset` | the variable loses its value (`IsSet(x)` is 0) |
| `var?` -- the maybe of a variable | `F(x?)` passes the value or omits the parameter |
| `x ?? 5` -- the or-maybe of a variable | 5 when `x` has no value |
| `f(a?)`, `f(a := unset)` -- the unset parameter | `IsSet(a)` is 0 when the caller omits it |
| `[unset]` -- the unset element of an array literal | `a.Length` is 1 |
| `o.Prop[args]` -- the parameterized property | the get and the set with parameters |
| `Loop { } Until cond`, `for ... Until cond` | the condition is read after each turn, even a turn `Continue` cut short |
| `IsSet(var)`, `IsSetRef(&var)` | the question of the variable |

The v2.1 delta is what comes next: the maybe of a **property or a call**,
the **chain**, the `??` of **any expression**, the `??=`, the **return**
of unset, and the rest.

## The mechanisms the tree carries

Each one is refused in the v2.0.34 and read behind the gate. The examples
are the measured answers of the runner (`scripts/probe-v2.1.py`).

### The optional chain: `?.`, `?[`, `?(`

The `?` glued to the access asks whether the left side has a value; when
it has none, the whole chain is the absent value, and the steps after it
are not read. Official: `var?` extended to a property, a method or a call
in alpha.2, the chain in alpha.2, the short-circuit of most operators in
alpha.29, the chain on the left of an assignment in alpha.29, the
short-circuit from a property-name substitution in alpha.34.

```ahk
x := unset
MsgBox (x?.a is unset)      ; 1 -- the v2 refuses the ?. at the load
MsgBox (x?[1] is unset)     ; 1
F(a?) {
    return a
}
MsgBox (F()?.z is unset)    ; 1 -- the call answers the absent value
MsgBox ((x?) is unset)      ; 1 -- the postfix ? on a value
```

The rules the tree keeps, measured:

- **Only the access the mark follows is lenient.** `h.Prop?.Inner` is the
  absent value when `Prop` returns unset; `h.Missing.Inner?.Value` is the
  `PropertyError` of the access *before* the mark.
- **The chain does not cross a parenthesis.** `(h?.Prop)?.Inner` is an
  `UnsetError`: the group has no value, and the access after it is not the
  one the mark tolerates. A new chain may start inside, as
  `(w ?? x?.y)?.z`.
- **The absent value propagates through the operators, and the other
  operand is not read.** `x?.v + Bump()` with `x` unset answers the absent
  value and does not call `Bump()`; the unary and the ternary are the same.
- **A write through the chain is skipped when the left has no value**, the
  value expression included; when it has one, the write lands:
  `o?.a.b := 7` writes 7.
- **The `%name?%`** marks a built name as one that may be absent:
  `o.%n?%` with `n` unset reads nothing and evaluates no parameter. In
  alpha.34 the same mark short-circuits `a.%b?% ?? c`: the access is skipped
  before the object is asked for a name, so `__Get` is not called and `c` is
  the answer. A plain read of the marked name is the absent value, not a
  failure.
- **A final `?` omits the parameter**: `F((x?.y)?)` passes nothing when
  the chain is absent.

The **implicit maybe of the `??`** is carried behind the gate: upstream
reads `x.y ?? z` as `(x.y?) ?? z`, permitting the property to be absent,
and so does the tree -- `o.missing ?? "d"` answers `d`, and `o.a ??= 5`
initializes the missing property. The chain left and the call left of the
`??` work too.

### The or-maybe of an expression: `??`

The v2.0.34 takes only a variable (or a built name) on the left of the
`??`; the v2.1 takes any unset expression (alpha.2). Measured: `F() ?? "none"`
with `F` returning unset answers `none`; `(1 + 1) ?? 9` answers 2. The
official rule of the left side: if it is a property, a method or a call
that is not part of a chain, the effect is the same as if the maybe was
used -- the tree carries the call and the chain, not the bare property
(above).

### The maybe-assign: `??=`

`x ??= y` is the shorthand of `x := x ?? y` (alpha.2): `y` is evaluated
and written only when `x` has no value. The lexer is where the difference
lives -- the v2.0.34 reads the two signs `??` and `=` and refuses the line
at the load. Measured:

```ahk
z := unset
z ??= 5        ; z is 5
z ??= 7        ; z stays 5
a := [unset]
a[1] ??= 9     ; the item is 9
```

The targets carried: the variable, the array/map item and the missing
property. `o.a ??= 5` initializes a property that is not there, and on a
property that is there it keeps the value.

### The absent value returned: `return unset`

A function may return the absent value (alpha.2), and the caller asks
about it with `IsSet` or handles it with `??`. Measured: `F() { return unset }`
and `F() is unset` is 1 behind the gate; the v2 refuses the `return unset`
at the load. The object literal keeps the absent property,
`{prop: unset}` -- `ObjOwnPropCount` is 1 behind the gate and 0 in the v2
-- which is the KeySharp reading, not the upstream's (below).

The default return of the v2.1 mode is carried: a function that reaches
its closing brace answers unset, whether or not it names a return value,
and the arrow tail `G() => F()` passes that unset to its caller. The v2 and
the `#Requires AutoHotkey 2.0` compatibility mode still answer `""`.

### The `IsSet` of an expression

Upstream alpha.22 lets `IsSet` take any unset expression, and alpha.37
makes it imply a final `?` when none is used. Measured behind the gate:

```ahk
o := {}
MsgBox IsSet(o.missing)    ; 0 -- the v2 throws the PropertyError
x := unset
MsgBox IsSet(x?.a)         ; 0
MsgBox IsSet(F())          ; the call is asked, not a variable
```

The holder is still read: `IsSet(h.Missing.Inner)` is the `PropertyError`
of `h.Missing`, because the expression that holds the member is evaluated.

### The source, the warning and the window search

Three low-impact changes of the official page are carried behind the gate:

- **`#Warn UTF8` (alpha.13).** The name of the warning type is known only
  in the v2.1: `#Warn UTF8` is refused in the v2 with
  `Parameter #1 invalid.` and the source of the line. The runner decodes a
  script file as text with `from_utf8_lossy`, which puts U+FFFD in the place
  of a byte that is not valid UTF-8; behind the gate, that character in a
  line of the source gives a warning in `report.warnings`, named for its
  line. The warning is on by default in the v2.1, and the mode that the
  script writes for it applies: `#Warn UTF8, Off` gives no warning. Measured
  in `crates/ahk/tests/language.rs` with a text built from an invalid byte.
- **`ahk_class` without a case (alpha.18).** Outside the RegEx mode, the
  class criterion is compared without a case behind the gate: with a fake
  window whose class is `Notepad`, `WinExist("ahk_class NOTEPAD")` answers
  its id in the v2.1 and zero in the v2. In the RegEx mode the tree keeps
  its literal comparison, so the case of the value still matters. Measured
  for both dialects in `crates/ahk/tests/v1_windows.rs`.
- **`ahk_opt` (alpha.25).** The criterion overrides the title-match mode
  for one search: its values `1`, `2`, `3` and `RegEx` are read behind the
  gate and applied to the title and to the class of that search, while the
  settings of the script stay as they were after it. With the mode 3 set,
  `WinExist("Untitled ahk_opt 2")` finds a window titled
  `Untitled - Notepad` in the v2.1 and finds none in the v2, which reads
  the whole text as a title. The speed values and the hidden-window
  options of the official criterion are not carried by the language crate:
  the speed changes nothing in a text match, and hidden windows are the
  desktop's matter. Measured in both
  `crates/ahk/tests/language.rs` and `crates/ahk/tests/v1_windows.rs`.

### The forms of the KeySharp corpus

These are carried behind the gate, and they are **KeySharp's v2.1, not
the upstream's** -- the evidence is in
[the section below](#where-the-trees-v21-is-keysharps-not-upstreams):

- **The `Until` of a `while`.** `while true { x++ } Until (A_Index == 5)`
  leaves `x` at six; the body runs before the condition is read on every
  turn. The v2.0.34 refuses the word with `Unexpected "Until"`.
- **`x is unset`.** The `is` answers 1 when the left has no value, and the
  left is not read as a value of its own. The v2 refuses it at the load.
- **`x = unset`, `x != unset`.** The comparison asks whether the other
  side has a value; a name that has none is the answer, not a failure.
- **`{prop: unset}` keeps the property** (above).

## What the official v2.1 adds and the tree does not carry yet

The official additions the gate does not read, with the alpha that added
each and the refusal the runner gives. The list is the diff of the
`v2.1-changes.htm` page against the tree; the names the KeySharp
extensions already carry are marked **ks**.

### The syntax and the core

| The addition | Alpha | The tree answers |
|---|---|---|
| `a !~= b` -- the not-RegExMatch | 21 | carried behind the gate: the lexer knows the token and the runtime answers the negation of `~=` |
| the mandatory parameter to the right of the optional, `F(a?, b)` | 18 | carried behind the gate; the v2 keeps `Parameter default required.` and an omitted optional parameter holds the absent value in the v2.1 |
| `#Warn UTF8` -- undecodable bytes of a script file | 13 | carried behind the gate: the name is known in the v2.1 and refused in the v2; a byte of the source decoded to U+FFFD warns in `report.warnings` |
| `ahk_class` without a case outside the RegEx mode | 18 | carried behind the gate: a fake window of class `Notepad` answers `WinExist("ahk_class NOTEPAD")` in the v2.1 and zero in the v2 |
| `ahk_opt` -- the settings of one window search | 25 | carried behind the gate for the title-match mode: the values `1`, `2`, `3` and `RegEx` override the settings of the script for that search only |
| the function definition expression -- `SetTimer(tick() { ... }, 1000)`, the anonymous `() { ... }`, the immediate call | 3 | carried behind the gate: the named form `(f() { return 5 })()` answers 5 and `f` is a function of the run; the anonymous `(() { return 7 })()` answers 7, each nameless definition under a name the tree gives it, and it may be an argument of a call; the fat-arrow `(() => 7)()` is a lambda of v2 |
| the load-time validation of `unset`, `?` and `??` | 2+ | partial -- the chain and the `??` are checked, the rest is not |
| the length limit of a parameter default string removed | -- | measured: the tree keeps the whole text a script writes in a default, and a default of five thousand characters answers its length in both dialects |

### The compatibility mode and the default return

The `#Requires` of the official v2.1 (alpha.29, refined in alpha.34) sets
a **mode** per module and per function: a requirement that no 2.0.x can
meet turns the v2.1 mode on, and the mode decides the default return and
the absent-item behavior. The tree's `#Requires` checks the version and,
behind the gate, reads the same version a second time for the mode: a
requirement that 2.0.x also meets sets the v2.0 semantics of the return,
the optional parameter and the built-ins:

| The behavior of the v2.1 mode | Alpha | The tree answers |
|---|---|---|
| the function that reaches its brace returns unset (when any `return expr` is present) | 28/29 | carried behind the gate: a function with a return of a value answers unset when it reaches its brace; one that never names a return value answers the blank, as in the v2; `#Requires AutoHotkey 2.0` in the v2.1 selects the v2.0 answer again |
| the blank-unset: `""` in v2.0 mode, unset in v2.1 mode, of the functions with no documented return | 29 | carried behind the gate: `F() { }` answers unset in the v2.1 mode and `""` in the v2 or in the compatibility mode |
| the blank-unset of the built-ins: `Array.Delete`/`Pop`/`RemoveAt`, `Object.DeleteProp`, `GuiFromHwnd`/`GuiCtrlFromHwnd` | 29 | carried behind the gate for the built-ins the tree models, and the `Delete`/`DeleteProp` of every class type shares the answer; the ones whose mechanism the tree refuses (`InputHook` handlers, `MenuFromHandle`, `Gui.__Item`/`FocusedCtrl`/`MenuBar`) keep the v2 answer |
| a blank-unset that reaches a caller in the v2.0 mode becomes `""` | 29 | carried behind the gate: an explicit `return unset`, a method return and a built-in with no documented answer reach the caller as the empty text when `#Requires AutoHotkey 2.0` selects the mode; the mode of this tree is the mode of the whole run, so the two directions of the reference are not separable |
| the arrow tail call propagates the blank-unset | 29 | carried behind the gate: `G() => F()` answers unset when `F` has no return value |
| `Array.__Item`/`Get`, `Map.__Item`/`Delete`/`Get`, `Gui.__Item`, `Object.GetMethod`/`GetOwnPropDesc` return unset instead of throwing | 29 | carried behind the gate in v2.1 mode (while v2 and `#Requires AutoHotkey 2.0` compatibility mode still throw `Invalid index.`, `Item has no value.`, `MethodError`, `PropertyError`, and `Control not found.`) |
| `Type(unset)` answers `"unset"`; `Type()` with no parameter | 22 | carried behind the gate: `Type()` answers `"unset"`; the v2 keeps the arity failure, and so does the v2.1 in the compatibility mode |
| `#Requires` inside a function or `#Include` does not set the global mode | 34 | carried behind the gate: the mode is read only from directives at the top of the main module; a nested one is never scanned, and the runner writes the lines of the ones it took from includes into a comment the runtime reads, so an included file cannot set the mode either |

### The objects

| The addition | Alpha | The tree answers |
|---|---|---|
| `Props(Value)` | 18 | carried behind the gate as a function, with the handler of the KeySharp extension; the v2 refuses the name at run time |
| `Any.Prototype.Props()` | 18 | carried behind the gate as `Object.Props`: every object of the tree is an `Object`, and the member gate is open for the v2.1 |
| the virtual reference: `&x.y` calls `x.__Ref('y')`; `PropRef`; `VarRef`/`ComValueRef.__Value`; the `&` of an assignable built-in | 10 | carried behind the gate: `&obj.prop` and `&obj[i]` make a `PropRef`, `obj.__Ref(name)` makes one explicitly, `__Value` and `%ref%` read and write the named place, and the v2 still refuses the reference of a property at the load |
| the `DefineProp` function (the method is carried) | 22 | carried behind the gate; the function takes the target, the name and the descriptor |
| `Class.Call(Name, BaseClass, Args*)` -- the dynamic class, the prototype based on a native type | 3 | carried behind the gate: `Class(Struct)`, `Class(Map)`, and named dynamic classes construct classes at runtime and work with `DefineProp(C.Prototype, ...)` |
| `Enumerable: false` hides a property from `Props` and the debugger | 34 | carried behind the gate: the descriptor carries the flag, and `Props` skips the property |

### The structs

The typed property is carried behind the gate: the `struct` word is soft
(`struct := 5` still assigns in the v2), the fields are `name : Type` with
an optional `:= initializer`, several per line, and the class defaults to
extending `Struct`. The layout, the constructor, the field reads and writes,
and the address of an instance all work: `struct POINT { x : Int32, y : Int32 }`
then `POINT(1, 2)` answers a struct whose `x` is 1 and whose `y` is 2.

| The piece | Alpha | The state |
|---|---|---|
| the `struct` definition, the typed field | 22 | carried behind the gate: the layout, the constructor, the field reads and writes, and the address of an instance |
| the numeric struct classes `Int8`..`Int64`, `UInt8`..`UInt32`, `IntPtr`, `Float32`, `Float64` | 23 | carried as **ks** names (the typed numbers of KeySharp), not as the struct classes of the v2.1 |
| `Struct.Ptr` -- the pointer class; the boxed pointer of `StructClass.At(addr)` | 22 | carried behind the gate: `Struct.Ptr(Address)` is a struct whose bytes are the ones at that address |
| `Struct.Array`, `Int32[10]` -- the structured array | 23 | carried behind the gate: a buffer of instances laid out one after the other; an item is a view into it, read and written by its one-based position |
| `#StructPack`, the `pack` of `DefineProp` | 19 | carried behind the gate: `#StructPack` caps the alignment of the fields of the struct, and a typed descriptor `{Type: T, Pack: N, Offset: ...}` on a struct class prototype adds a field whose own pack caps its alignment. The values are 0, 1, 2, 4 and 8; any other is refused. `Int8, Int32` laid out with pack one is five bytes. |
| the union block | 34 | carried behind the gate: `union { a : T, b : U }` places its typed members at the same offset; the block takes the largest size and alignment of them, capped by `#StructPack` |
| the type specifier expression | 30 | carried behind the gate for the fields of a struct: `Type[Count]` makes an array of instances inside the struct's memory, `Type[n]` and `Type[n+1]` read the count from the script when the layout is first needed (numbers, names and the four arithmetic operators), and `is Type[Count]` compares the element class and the count |
| the open structure (the layout closes on the first instance) | 38 | carried by the design: the tree computes a layout from the definitions the run has, when it is first needed; a field may name a struct declared further down in the script |
| `__Value` -- the virtual reference of the boxed value | 23 | carried for a numeric struct (read and write) and for a `Struct.Ptr` box: `p.__Value` answers the address it holds, and writing through it rebinds the box to a new address |
| `ObjCreateWithDataPtr`; `ObjGetDataPtr` returns unset | 36/38 | carried behind the gate: the function makes a view of a struct class at an address, and `ObjGetDataPtr` answers unset for an object that borrows no address (the ks still answers "Operation failed.") |
| `Struct.Prototype.__New(fieldValues*)` | 37 | carried behind the gate: one value for every field, written in order (a struct field takes the bytes of the value); no values leaves the initial bytes, another count is refused with `Invalid number of parameters.`; a `__new` written on the struct class replaces the default one |

The corpus of the upstream struct tests is under `scripts/v21-corpus/`.

### The modules

| The addition | Alpha | The tree answers |
|---|---|---|
| `#Module`, `#Import`, the module namespace and body | 11 | carried: the runner finds and reads the files and hands the source to the runtime, which binds the functions and the variables of the module under `Name.Func` and `Name.Var` |
| the implicit `AHK` module; the built-in reachable as `AHK.MsgBox` | 11 | carried behind the gate: `AHK.MsgBox(...)` is a direct call of the built-in, and `f := AHK.StrLen` holds the function |
| the `Module` class; the alias; the wildcard and the `as` | 11+ | carried behind the gate: `#Import Mod` binds a `Module` object whose members find the functions and variables of the module, and calls of them pass no `this`; `as Alias` binds the namespace under another name; `{ * }` imports every name and `{ name as alias }` imports one |
| the re-export (`#Import Export`) | 17 | carried behind the gate: `#Import Export X {*}` binds the names of X in the namespace of the importing module, so a module that imports that one reaches `Mid.F()` and `Mid.x`; a list re-exports just the names it names, and the names are recorded in the runtime |
| the file import (`#Import "file:mod"`) | 24 | carried behind the gate: the runner reads the file and binds it under the name after the last colon, even when the file declares another name with `#Module`; measured by a CLI test |
| the execution on the first reference | 21 | carried behind the gate: the first read of a variable or the first call of a function of a module runs the statements at the top of its file once; the assignments declare the variables of the module |
| the search path (`ModuleName`, `ModuleName\__Init.ahk`, `ModuleName.ahk`) | 35 | carried by the runner (`crates/ahk-cli/src/modules.rs`): each directory of the search path is tried in that order |
| `&MyMod.MyVar` (`Module.__Ref`) | 33 | carried for a variable of a module the runner read: the reference is a `VarRef` to the qualified name |
| `#Include <A_B>` checks `A_B` before `A_B.ahk`, never `A.ahk` | 35 | carried by the runner: `find_library` tries the name as written and then the one with `.ahk`, and never splits at the underscore; measured by two tests of the library search |

### The names

The v2.1 dialect reads the table of the v2.0.34, so a name the table does
not have is a name the gate does not have. The official v2.1 adds:

| The name | Kind | The state |
|---|---|---|
| `ATan2` | function | carried behind the gate; the handler is the one of the ks table |
| `WinGetAlwaysOnTop`, `WinGetEnabled` | function | carried behind the gate, with the same handlers |
| `A_HotIf`, `A_KeybdHookInstalled`, `A_MouseHookInstalled` | variable | carried behind the gate: `A_HotIf` answers the object of the condition that `HotIf` set -- the `Func` itself, measured on the alpha.39, and the empty text when there is none --, and `A_KeybdHookInstalled` / `A_MouseHookInstalled` report live keyboard/mouse hook installation state (`InstallKeybdHook`, `InstallMouseHook`, `InputHook`, hook hotkeys) |
| `Throw` as a function | function | carried behind the gate: the value can be held in a variable and passed, and the word at the head of a line is still the statement; the v2 refuses the name at the load |
| `Error.Show` | method | carried behind the gate: with no dialog, the text of the error goes to the report the way the text of a `MsgBox` does |
| `Gui.Edit.SetCue`, `Gui.ComboBox.SetCue` | method | carried behind the gate: the name calls `gui_set_cue` of the desktop; the Windows desktop finds the control by its ClassNN and sends `EM_SETCUEBANNER` (0x1501) to an Edit or `CB_SETCUEBANNER` (0x1703) to a ComboBox (`source/script_gui.cpp:979-987`), refusing a name it cannot find and a control with no banner; the alpha registers the name on the class of the Edit and on the class of the ComboBox and on no other control, and a desktop that makes no window accepts the text |
| `Gui.OnMessage` | method | carried behind the gate: the name calls `gui_on_message` of the desktop; the Windows desktop keeps a handler for each window and message number and installs `SetWindowSubclass` on the window (`source/script_gui.cpp:2709`); the handler runs synchronously with (wParam, lParam, msg, hwnd) while the thread pumps the messages, and a false `on` or an empty name takes it away; a desktop with no window accepts the registration |
| `Gui.Control.OnMessage` | method | carried behind the gate: the name calls `gui_control_on_message` of the desktop; the Windows desktop finds the control by its ClassNN and installs `SetWindowSubclass` on the window of the control (`source/script_gui.cpp:616,818`); the handler runs with the four parameters of the reference, and a false `on` or an empty name takes it away; a desktop with no window accepts the registration |
| `Gui.FontHandle` | property | carried behind the gate: the name calls `gui_font_handle` of the desktop, which the Windows backend answers with the font handle the tree keeps for the window (the stock font of the machine, or the font written on the window), and a desktop with no window answers with the nought handle |
| `Menu.Show` parameter `Wait` (#3), `Menu.Add` option `RTL` | parameter/option | carried behind the gate: the options reach `menu_show_wait` and `menu_add_rtl` of the desktop, which a desktop with no popup ignores |
| `HotIf` returns the previous `A_HotIf`; `Menu.ToggleCheck`/`ToggleEnable` return the new state | return | carried behind the gate: `HotIf(Condition)` is callable as a function and answers the object that `A_HotIf` had before -- the `Func` of the condition that was in force, and the empty text when there was none --, and the two toggles answer the state they set |
| the case-insensitive name of a menu item | behavior | carried: the item lookup of the machine is `eq_ignore_ascii_case`, so `Menu.Add("Ä")` and `Menu.Add("ä")` are different items and two canonically equivalent sequences are not equal, which the Windows test of `windows_menu.rs` proves |
| the case-insensitive choice of an item of a list box, a drop-down list or a tab | behavior | carried: `List.Choose`, the `Text`/`Value` of a list box and of a tab, and `Tab.UseTab` read the items of the control from the desktop and compare them; the v2.1 folds only ASCII, and the v2 folds the locale, so `"ä"` chooses `"Ä"` in the v2 and the exact item in the v2.1 (proven by the fake desktop and by the machine's list box and tab) |
| `ImageSearch`/`PixelSearch` X/Y omission | parameter | carried behind the gate: the v2.1 rows allow five arguments and pass empty references for the first two outputs; measured for both searches |
| `DllCall` `CDecl` omission | parameter | carried behind the gate: the type list may leave `CDecl` out, and a written `CDecl` no longer selects the C convention -- both spellings make the native call with the default convention; measured against the call the desktop records, and the v2 still selects C |
| `void` return type (`DllCall`, `ComCall`, `CallbackCreate`) | return type | carried behind the gate: `Void` is read only as the answer of a native call, where the call still goes and the script gets the blank-unset answer of the reference (`source/lib/DllCall.cpp`, `DLL_ARG_VOID`); `NativeType` gets no `Void` variant, so the desktop reads an integer answer the language throws away; the callback type array already answers nought for a last element of `Void`, while the v2 refuses the spelling |
| `FileCreateShortcut` `ShortcutKey` modifiers | parameter | carried behind the gate: the v2.1 row reads the leading `^`, `!` and `+`, gives a bare key Ctrl+Alt as the alpha source does, and passes the canonical combination to `create_shortcut` of the desktop; measured for both dialects |
| `TraySetIcon` updates the main window | behavior | carried behind the gate: the v2.1 row asks `main_window_set_icon` of the desktop with the file and number the icon carries, before the tray takes it; the Windows backend reads both sizes with `ExtractIconExW` and sends `WM_SETICON` with `ICON_SMALL` and `ICON_BIG` to the window of the script (`source/script.cpp:960-969` of the alpha); a desktop with no window accepts the call, and the v2 never asks; measured for both dialects |
| `Edit` `Filename` (function parameter and control option) | parameter/option | carried behind the gate: `Edit("path")` passes the path to the desktop's editor-open facility, or the script of the run when it is left out; `Gui.Add("Edit", "Filename(path)")` (also `Filename=path`) reads the file through the desktop's file facilities and puts its text in the control's `Value`, and records the path on the control; both measured, while the v2 keeps its zero-parameter `Edit` and ignores the control option |
| `RegExReplace` callback replacement | parameter | carried behind the gate: the v2.1 row takes a function value as the third argument, calls it once per match with the `RegExMatchInfo` object and uses the answer as the replacement; text replacement and the other parameters are unchanged |
| `NumGet`/`NumPut` numeric struct classes | parameter | carried behind the gate: the v2.1 accepts `Int8`..`Float64` as the type name, with the v2 names unchanged |
| `RegExReplace` keeps a null in the replacement | behavior | carried behind the gate: the v2.1 expands the whole replacement text, while the v1 and the v2 end it at the first null, the way a zero-terminated text does; measured with `Chr(0)` in both dialects |
| `WinTitle` with two `ahk_id` criteria | behavior | carried behind the gate: the criteria note the second `ahk_id` and the v2.1 then names no window, while the v1 and the v2 let the last one count; measured with a fake desktop that would otherwise find the window |
| `ListVars` shows the unset variables | behavior | carried behind the gate: the runtime keeps the names a script left without a value, and the v2.1 writes `name: unset` for them in the listing; the v2 leaves those names out and writes `name[value]` for every variable that has a value; measured for both dialects |
| `CallbackCreate` type array | parameter | carried behind the gate: the v2.1 row accepts an array of type names, records it with the callback in the pool and reads the numeric types when the machine calls the address; the last element is the return type, and a numeric third argument keeps the v2 meaning |
| the cue banner of an Edit and of a ComboBox | behavior | carried behind the gate on the Windows backend: the `SetCue` of the control writes the banner through the message of its class, and a Windows integration test reads it back with `EM_GETCUEBANNER` and `CB_GETCUEBANNER`; the v2 has no `SetCue` to call |
| the handler of a message of a window of the script | behavior | carried behind the gate on the Windows backend: an integration test registers a handler with `Gui.OnMessage`, sends the message with `DllCall("user32\SendMessageW", ...)`, and sees the function of the script run synchronously with the four parameters of the reference; a message with no handler, and a handler taken away, run nothing |
| the handler of a message of a control of the script | behavior | carried behind the gate on the Windows backend: the subclass goes on the window of the control, which the ClassNN names, and the window of the script keeps its own handlers; a desktop with no control accepts the registration |
| a `Void` answer is blank-unset | behavior | carried behind the gate: a real `DllCall` of `GetSystemMetrics` with `Void` as its answer leaves the variable unset, and a `CallbackCreate` whose last type is `Void` gives the machine nought where the v2 gives the integer the function answered; measured for both dialects |
| an unset native argument is nullptr | behavior | carried behind the gate: a real `DllCall` of `GetModuleHandleW` with an unset variable as `Str` and as `Ptr*` asks for the module of the program and answers a handle, while the v2 refuses the argument before the call; measured for both dialects |
| the scope of a `#Requires` that sets the mode | behavior | carried behind the gate: a requirement inside a function body, or inside an included file, leaves the v2.1 answer of a function in force, while the same line at the top of the main module turns the v2.0 answer back on; measured in both dialects |

The official change list writes the `Edit` item as an optional `Filename`
parameter of the `Edit` function, which opens that file with the editor
(`source/script.cpp`, `lib/functions.h`); that parameter is carried here.
The tree also carries a `Filename` option of an Edit control, which reads
the file into the control instead of opening an editor.

### The rest of the official page

- **High impact:** the modeless menus (the tray menu and `Menu.Show` no
  longer stall the thread), and the **DPI awareness default of
  per-monitor v2** with the automatic `DPIResize`. Both are the desktop's
  matter, not the language crate's; the Windows backend is the place they
  land ([windows-backend.md](../windows-backend.md)).
- **Low impact:** `MouseGetPos` throws `OSError` when the position cannot
  be determined; `RegExReplace` no longer truncates at the first null (carried behind the gate);
  `ListVars` shows the unset vars (carried behind the gate); `#Warn` with no parameter resets every
  warning to the default mode (carried; the v2.1 keeps `LocalSameAsGlobal` off);
  `GuiFromHwnd` of an unknown handle answers unset in the v2.1 (carried behind the gate);
  deleting an empty array item answers unset in the v2.1 (carried behind the gate);
  `DllCall` and `ComCall` take an unset `Str`/`Ptr` argument as null in the v2.1 (carried behind the gate);
  an item key that is not a number or a text throws `TypeError` in the v2.1 (carried behind the gate);
  an import inside a function binds the module in that scope in the v2.1 (carried behind the gate);
  a structured array gives the address of its first item where a pointer is expected in the v2.1 (carried behind the gate);
  a script class may extend `Struct.Ptr` and hold an address in the v2.1 (carried behind the gate);
  `GetOwnPropDesc` reports `Type` and `Pack` of a typed descriptor in the v2.1 (carried behind the gate);
  the prototype of a struct class is read-only in the v2.1 (carried behind the gate);
  cloning an object with typed properties throws `TypeError` in the v2.1 (carried behind the gate);
  `MouseGetPos` throws `OSError` when the position cannot be determined (carried behind the gate);
  the UTF-8 decoding warning (carried as `#Warn UTF8` behind the gate);
  a `WinTitle` with two `ahk_id` values yields no match (carried behind the gate);
  the ASCII-only case insensitivity of the `Tab` and the `Menu`; the class
  property setter accepts an unset `value` (the tree does too); `ahk_class`
  case-insensitive outside the RegEx mode and `ahk_opt` (both carried behind
  the gate).
- **The keyboard:** the dead-key handling, the `InputHook` `H` option,
  `{Blind>^}` and the left/right modifiers of the remap, the wheel remap,
  the hotstring that avoids retyping the identical leading part. The
  desktop's matter.
- **The debugger and the optimizations:** the DBGp improvements, the
  `Pause`/`RunWait`/`ProcessWaitClose` that sleep instead of polling. Not
  the language crate's matter.

**The state of the tree (below); the rest are not measured.**

| The bucket | The state |
|---|---|
| **High impact** | the modeless menus and the DPI awareness default are the desktop's matter: they land in the Windows backend ([windows-backend.md](../windows-backend.md)) |
| **Low impact** | every one of them is carried behind the gate, and each of them says so in its own line |
| **The keyboard** | the dead-key handling, the `H` option of the `InputHook` and the remaps are the desktop's matter |
| **The debugger and the optimizations** | the `Pause`/`RunWait`/`ProcessWaitClose` that sleep instead of polling are not the language crate's matter |

## Where the tree's v2.1 is KeySharp's, not upstream's

The tree measured these on the test suite of KeySharp (the frozen corpus
under `egm-review/keysharp-audit/corpus/scripts/`) and gated them with the
v2.1. The upstream documentation and the upstream source say otherwise;
the evidence is beside each. They are carried because the `ks` dialect
needs them and the gate is shared -- a script that wants the exact
upstream v2.1 must know that these four forms are not it.

| The form | The tree | The upstream | The evidence |
|---|---|---|---|
| `while ... Until` | carried behind the gate | **refused** -- the `Until` attaches to a `Loop` or a `For`, not a `while` | `source/defines.h`: `ACT_IS_LOOP_EXCLUDING_WHILE(ActionType)` is `ActionType >= ACT_LOOP && ActionType <= ACT_FOR`; `source/script.cpp`: `case ACT_UNTIL: expected = ACT_IS_LOOP_EXCLUDING_WHILE(parent_act);`; `Until.htm`: "Applies a condition to the continuation of a Loop or For-loop" |
| `x is unset` | carried behind the gate | **refused** -- the right of the `is` must be a class; an unset right operand aborts | `source/script_expression.cpp`: the right `SYM_MISSING` is permitted only by `??`, `,`, `?` and `:=`; the `SYM_IS` evaluation wants an object with a prototype, else the `Class` type mismatch |
| `x = unset`, `x != unset` | carried behind the gate | **refused** -- the same gate of the unset right operand | the same `SYM_MISSING` check |
| `{prop: unset}` keeps the property | kept behind the gate (count 1); the v2 drops it (count 0) | **ignored** -- the unset property of a literal is not defined | `Language.htm`, the unset expression contexts: "On the right-hand side of : in an object literal, where unset properties are ignored" |

One seam of the tree itself, measured in **both** dialects, that a script
of the official v2.1 would not expect:

- **`o.a := unset` keeps the property** (the count stays 1, and the read
  throws `UnsetError`), and **`m["k"] := unset` keeps the key** (`Has` is
  1). Upstream deletes the value property and the map element
  (`Language.htm`: "unsetting a map element or value property deletes it
  from the object"). The tree keeps the place with the absent value in it.

Two earlier notes in this table were probe mistakes and are now guarded by
tests: a setter does accept an unset `value` (the probe named its instance
`c`, which collided with the class `C` and was refused at the load as an
output variable), and the `unset` keyword is not a name that raises a
`VarUnset` warning.

## The measurements

The instrument is `scripts/probe-v2.1.py`:

```sh
python scripts/probe-v2.1.py --ahk target/debug/ahk.exe
```

Each case is a script of its own, because a load error of one case must
not hide the answers of the others; the runner reads it on stdin and the
line beside each case is the output of the run or the first line of the
refusal. The answers quoted in this document were measured on the debug build of the day (built 10:03, before the
struct-parsing commit `be870d6f` of 10:06 -- the struct row above cites
the commit, not the build). Two cautions of the day:

- The **release build of 08:42 was stale**: it hung on `x := 5` then
  `MsgBox (x is unset)`, which the debug build answers 0. Rebuild before
  measuring with the release.
- The debug build is slow under load; a case that answers TIMEOUT is a
  case to re-run with a bigger budget, not a refusal of the language. The
  `Loop ... Until` cases answer 32 with `--timeout=6`.
- The instrument passes `--auto-ok`: a headless run of a script that shows
  a message box answers the dialog with OK instead of waiting for a click.
  The text still goes to the report. The flag sets `AHK_MSGBOX_OK`, which
  the Windows backend reads when it would call `MessageBoxW`.

The summary of the gate (the full table is the instrument's output):

| The case | v2 | v2.1 |
|---|---|---|
| `z := unset`, `z ??= 5` | `Syntax error.` | 5 |
| `x?.a`, `x?[1]`, `F()?.z`, `(x?)` | `Syntax error.` | the absent value |
| `o.%n?%` with `n` unset | `Missing ending "%"` | the absent value |
| `F() ?? "none"`, `F` returning unset | `Syntax error.` | `none` |
| `o.missing ?? "d"` | `Syntax error.` | `d` behind the gate: the final member or item lookup carries an implicit maybe and answers the right side |
| `o.a ??= 5`, `a` missing | `Syntax error.` | 5 behind the gate: the coalescing assignment initializes the missing property |
| `return unset` | `Syntax error.` | the absent value |
| `IsSet(o.missing)` | `PropertyError` | 0 |
| `x is unset`, `x = unset` | `Syntax error.` / `UnsetError` | 1 |
| `while true { x++ } Until (A_Index == 5)` | `Unexpected "Until"` | 6 |
| `Loop { x *= 2 } Until x > y` | 32 | 32 (the v2.0 already has it) |
| `{prop: unset}` count | 0 | 1 |
| `F() { }` returns | `""` | unset behind the gate; `""` in the v2.0 compatibility mode |
| `Type(x?)` | `String` | `String` (upstream: `"unset"`) |
| `!~=`, `F(a?, b)`, the function definition expression | refused | `!~=`, `F(a?, b)`, the named and anonymous definition expressions and the immediate call are all carried behind the gate |
| `f := Throw`, `Type(f)` | refused: reserved word | `Func` (the function form) |
| `#Module`, `#Import`, `#StructPack` | -- | the module directives load files; `#StructPack` caps the alignment of a struct; both behind the gate |
| `struct POINT { x : Int32 }` then `POINT()` | -- | the layout, the field access and the construction are carried behind the gate |
| `ATan2`, `WinGetEnabled`, `A_HotIf` | not a name | carried behind the gate (with `WinGetAlwaysOnTop`, `A_KeybdHookInstalled` and `A_MouseHookInstalled`) |
| `A_AhkVersion` | `2.0.34` | `2.1.0` |

## Where this rests

| What | Where |
|---|---|
| the gate: the `V2` struct, the `extended` and `keysharp` flags, the trait methods of the mechanisms | `crates/ahk/src/dialect.rs` (`the_chain_may_be_skipped`, `the_lexer_knows_the_null_assignment`, `the_absent_value_may_be_the_class_of_the_is`, `an_expression_may_be_the_left_of_the_maybe`, `a_while_may_carry_an_until`) |
| the `??=` token | `crates/ahk/src/lexer.rs` |
| the chain, the `%name?%`, the struct definition | `crates/ahk/src/parser.rs`, `ast.rs` |
| the absent value: the propagation, the skipped write, the `IsSet` of an expression, the comparison with unset | `crates/ahk/src/runtime.rs` |
| the version of the dialect (the `#Requires` reads it, and `A_AhkVersion` answers it) | `dialect.rs` (`version`) |
| the cases of the mechanisms | `crates/ahk/tests/language.rs` (the tests that run in `ahk::dialect::v2_1()`) |
| the KeySharp corpus the forms were measured on | `egm-review/keysharp-audit/corpus/scripts/` (`op-null-assign.ahk`, `assign-unset.ahk`, `flow-until.ahk`, `class-ownprops.ahk`) |
| the names of the extensions (the ks) | `crates/ahk/src/extensions.rs`, `crates/ahk/reference/ahk-ks.surface.tsv` |
| the instrument of the measurements | `scripts/probe-v2.1.py` |
| the upstream struct corpus | `scripts/v21-corpus/` |
| the guide of the language, the gate and the `#Requires` | [language-guide.md](../language-guide.md) |
| the extensions of KeySharp | [ahk-ks-dialect.md](ahk-ks-dialect.md) |
| the gate between the v1 and the v2 | [dialects.md](dialects.md) |
