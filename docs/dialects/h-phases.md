# AutoHotkey_H dialect: phases H0–H8

> ← [AutoHotkey_H dialect overview](ahk-h-dialect.md)

## The phases

Each phase: the names it carries, the seam it touches, the measurement
that closes it. A phase lands only with its probe, its parity rows and
the `no_std` build green.

### H0 — the gate, the contract, the harness

No behaviour. The two dialect flags, the empty extension tables, the
generated `ahk-h.surface.tsv` with every name **pending**, the parity
test wired, the two differential engines wired, this document indexed
in `docs/README.md`.

*Exit:* `ahk --surface --dialect=h1 --json` and `…=h2` print the
contract; `cargo test --workspace` green with the pending rows; the
harness runs one trivial case (`MsgBox`/`FileAppend "*"`) in all three
engines and reports MATCH.

### H1 — the pure names (~45, both dialects)

The names that need no new mechanism:

- arithmetic/conversion: `Cast`, `Swap`, `Between`, `ToChar`, `ToUChar`,
  `ToShort`, `ToUShort`, `ToInt`, `ToUInt`, `HIBYTE`, `LOBYTE`,
  `HIWORD`, `LOWORD`, `MAKEWORD`, `MAKELONG`, `MAKEWPARAM`,
  `MAKELPARAM`, `MAKELRESULT`, `MAKELANGID`, `MAKELCID`;
- binary/text: `BinToHex`, `HexToBin`, `StrBuf` (h2) / `StrPutVar`
  (h1), `IsBOM`;
- files/env: `FileReplace`, `DirGetParent`, `GetEnv`, `ErrorMessage`;
- objects: `ObjByRef`, the `JSON` class (`Parse`/`Stringify`);
- variables: `Null`/`NULL`, `A_AhkDir`, `A_DllPath`, `A_DllDir`,
  `A_IsDll`;
- the small desktop additions: `WinGetPIDList`, `GetProcessParameter`,
  `OnMessage` with the HWND parameter (h2).

*Seams:* a new `crates/ahk/src/h/` module (the table + the pure
handlers), `builtins.rs` dispatch through
`the_builtin_of_the_extension`, `variables.rs` through
`carries_the_variable_of_the_extension`, `classes/` for `JSON`,
`desktop/mod.rs` + both backends for the three machine questions
(`env_all`, `process_command_line`, `process_working_dir`,
`window_pid_list`, the per-HWND message watch).

*Measurement:* the probe against both binaries — `Cast("float",1.4,"int")`,
`Swap` on an array and a buffer, `Between("blur","blue","red")`,
`JSON.Stringify({a:1,b:[2,3],c:Map(...)})`, `IsBOM(FileRead(...,"RAW"))`,
`BinToHex(StrPtr("123"),6)`. `ErrorMessage` and `GetProcessParameter`
are Windows-shaped: the reason off-Windows.

### H2 — the mechanisms of the objects, the syntax and the GUI

- **Objects (h2):** `DefineDefault` + `#DefineDefaultObjectValue` /
  `…ArrayValue` / `…MapValue`, `UMap`/`UArray`/`UObject`, `Map(obj)`,
  `#MapCaseSense`. The insertion-ordered collections are a flag on the
  existing Map/Array/Object storage, not a second collection.
- **Syntax:** the `macro` keyword (h2 — the caller's scope, parameters
  local, globals/statics refused, and a read inside an expression answers
  the global of the name, which the fourteen probes `x-macro-*` measure);
  `Send {N}` mid-send sleep (both);
  `ahk_parent` in the window criteria (both — `desktop/criteria.rs`);
  `&"String"` (h1); InputHook option `A` (h2); the ComValue
  truthiness of `VT_BOOL`/`VT_EMPTY`/`VT_NULL` (h2); the hotstring
  end-character send (h2); `ListVars` statics shown apart (h1).
- **Directives:** `#TargetWindowError`, `#TargetControlError` (h2),
  `#WindowClassMain`, `#WindowClassGui` (both),
  `#WarnContinuableException` (h1), the `#NoEnv` default (h1).
  **The two directives of the targets are carried under the h2**:
  measured on the binary of the v2-H, both flags are on until a directive
  turns one off, `On` and `1` turn it on -- the case of the word does not
  matter -- and any other word, a second word and no word at all turn it
  off; the flag of the window governs every failure of a window, the one
  of a command of a control included, and the flag of the control governs
  the failure of a control; and a command that finds no target while its
  flag is off answers the empty text and leaves the variables of its
  parameters alone. The fork reads the directives of the body of a
  function when it loads the script, and the tree reads them when the
  function runs.
- **GUI:** the auto-position/auto-size options (`AX`…`AHR`, decimals
  and fractions, the never-shrink rule, the previous-control rules)
  and `Scroll`/`VScroll`/`HScroll`.
- **The v1 commands in h2:** `Progress`, `SplashImage`,
  `SplashTextOn/Off`, `EnvUpdate` — the handlers of the v1 dialect,
  reachable from the h2 table.

*Seams:* `parser.rs` (macro, `&"literal"`, the directives),
`classes/map.rs`/`array.rs`/`mod.rs` (the default value, the order
flag, the case-sense default), `keys.rs` + the send path (the `{N}`
sleep), `desktop/criteria.rs` (`ahk_parent`), `classes/inputhook.rs`,
`classes/comvalue.rs`, `hotkeys.rs` (hotstrings), the GUI option
parser + the resize path of both backends, `v1/commands.rs` reused.

*Measurement:* the resize probe (a Gui shown `w200 h100`, a control
`ax1/2 aw0.5`, the window resized +100px → the control +50/+50, never
below the initial size), the macro scope probe and the fourteen probes
`x-macro-*` of the reads, the `Send {N}` timing
probe, the `ahk_parent` probe with two windows of one class.

### H3 — `Struct`, `sizeof`, and the handles

- **`Struct(Definition, Memory, Init)`** — the definition-string
  grammar: the Windows type table (the `StructTypes` page of the CHM,
  re-derived), fields separated by `,` or `;`, the carried default
  type, arrays `T[n]`, pointers `*T`, nested unnamed `struct`/`union`,
  C comments, the `A_PtrSize`-sized types; the layout with alignment
  over the buffer mirrors; the methods `Clone`, `CountOf`, `Encoding`,
  `GetAddress`, `GetCapacity`, `IsPointer`, `Offset`, `SetCapacity`,
  `Size`; the evaluation order Structure → Array → Pointer → field.
- **`sizeof(Definition, offset)`** — the same layout engine, the
  padded total.
- **The handles:** `Alias` (a variable becomes a reference to another,
  across threads included), `GetVar` (the handle of a variable,
  `ResolveAlias`), `FindFunc`/`FindLabel` (opaque tokens),
  `A_ScriptStruct`/`A_GlobalStruct` (opaque, D2). `Struct` over a
  handle of this tree reads the fields the tree exposes; over a raw
  address of the fork's internals it refuses with the reason.

*Seams:* a new `crates/ahk/src/h/struct_def.rs` beside `structs.rs`
(the v2.1 classes stay as they are), `memory.rs` for the blocks,
`classes/varref.rs` + the runtime's variable table for `Alias`/
`GetVar`, the parser's function/label tables for the tokens.

*Measurement:* `POINT:="Int x,y"`, `pt:=Struct(POINT)`, `sizeof(pt)`
= 8; the union probe of the CHM; the nested/pointer/array probes;
`Alias(refvar,var)` both directions; the 1-byte-only union that used
to crash the fork (its changelog) answers a size, not a division by
zero.

**State.** `Struct` and `sizeof` are carried under both
gates, and the handles are (below). `crates/ahk/src/h/` holds four modules
— `struct_def.rs` (the definition string, pure), `struct_types.rs`
(the Windows table), `struct_object.rs` (the instances), `handles.rs`
(what the pointer names answer) — and
`crates/ahk/tests/h_struct.rs` runs the examples of the page
`Struct.htm` under the two gates, 41 tests: every `FileAppend` of a
script is compared with what the page says.

An instance is a **view over a buffer**: the memory, the place where the
view begins, and its type. A field that is a structure, an item of an
array and the target of a pointer are views of their own over the same
memory, so a write through one is read through every other, through
the `Buffer` the script gave, and — under the h1 — through the variable
whose capacity the script asked for (`VarSetCapacity(pointMem,8)` and
`Struct("x,y",&pointMem)` share one block).

**The readings of the page that are the tree's** — the places where the
page leaves the answer open, or where the tree has to choose. None of
them is measured on a binary of the fork; when a binary runs, these are
the first to probe:

1. **The methods behind a pointer.** With no item number a method asks
   the pointer itself — the one the view was reached through:
   `str.name.GetCapacity()` is the capacity of `name`. With a number it
   asks the item the number reads, the way `s.1.1` does:
   `s.1.SetCapacity(2,8)` of `Struct("**UInt")` gives memory to
   `s.1.2`. The exception is the first item behind a pointer when it is
   no pointer: it has no memory of its own and names the memory the
   pointer holds — `int.1.SetCapacity(1,4)` of `Struct("*UInt")`,
   `pt.1.SetCapacity(1,8)` of `Struct("*_POINT")` and
   `pt.a.SetCapacity(1,100)` of `MyStruct *a` are read that way. The
   examples of the page work on a machine of 4 and of 8 bytes under
   this reading.
2. **An item past what the memory holds** is made room for in the
   memory of a whole instance (`pt.SetCapacity(2,A_PtrSize)` on
   `Struct("*_POINT")`, and `s.1.SetCapacity(2,8)` behind a pointer:
   the block of the pointer is made bigger and its content copied) and
   is refused in a field or in an item: `s.a[3]` on
   `Struct("UInt a[2], UInt b")` is not `b`.
3. **A pointer to a type the script defined points at items of the
   type**: when `MyStruct:="UInt[3]"`, `pt.a.1` of `MyStruct *a` is a
   `UInt[3]` of its own.
4. **A block written with the braces alone overlays its members**, the
   way a union does: the bit fields of the page,
   `{ Byte int; struct { Byte a:1,...,h:1; } }`, make the bits the bits
   of `int` only under that reading. A block written with `struct` is
   laid out after the one before it.
5. **The marks of a continuation section of the v1** may stay around a
   definition the page writes on one line: `Struct(" ( { ... } )")`.
6. **A pointer that is 0** is a view of its type over no memory:
   `sizeof(pt.p)` and `pt.p.CountOf()` answer, and a read or a write
   through it is refused with the reason ("give it memory with
   SetCapacity") — the page says the memory has to be allocated first.
7. **The memory the script gives**: a `Buffer` (the v2), or the address
   of the memory of a variable of the script (the v1). An address of
   the machine that is not the memory of the script is refused with the
   reason: no raw pointer is read (the guardrail 4).
8. **After a resize** `Size()` keeps answering the size of the
   definition, and `CountOf()` its count — the page says so of
   `CountOf` ("will still return 2"); the memory that grew is reached
   by the item number, `pt[2].a[1]`.
9. **The object of the initialization is the third parameter**, and the
   second one as well where the page writes it there
   (`Struct("UInt[10]",[9,8,...])`, `Struct("LPTSTR name",,{...})`).
10. **`pt.Size` without the parentheses** answers the size when the
    structure has no field of that name.
11. **The widths of the Windows table** are re-derived from the headers
    (`HRESULT` is 4, `HFILE` is 4, `LRESULT` is the pointer); the page
    gives no width. Three names are a choice of the tree: `SIGNED`,
    `UNSIGNED` and `VOID` are one byte, so that `sizeof` answers.
12. **`MyFunc(POINT)`** names a static variable of a function; the
    table of the statics of the run is asked by the name of the
    function.
13. **The `StrPut` of the h2 takes no address** — that is the v2 of this
    tree — so the page's `StrPut("new string",s.string[""])`, which
    keeps the allocated memory, is carried under the h1 alone; under
    the h2 a text assigned to a pointer makes the memory the size of
    the text.
14. **`NumGet`, `NumPut`, `StrGet` and `StrPut` of the v1** read and
    write the blocks a `Struct` made inside the buffer, and no longer
    fall through to a raw read of 64 KiB of the machine when an address
    is not the memory of a variable (the `StrGet(s.str["",""])` of the
    page used to kill the runner that way).

Not carried from this phase: a `Struct` over a raw address of the machine
refuses with the reason (the reading 7 above), and nothing reads the
structures of the fork.

**The handles.** The decision D2 is taken as it was proposed for the names
that name a variable, a function or a label: `GetVar`, `FindFunc` and
`FindLabel` answer an object of the class `Handle` of this tree that names
a variable, a function or a label — and no address. `Alias` consumes the
handle of a variable; a `Struct` over any handle is told the reason, so the
examples of the pages that read `mCharContents` out of a `GetVar` pointer
answer the reason and do not crash. **`A_ScriptStruct` and `A_GlobalStruct`
are carried, and they answer a handle**: the fork answers the address of its
`g_script` and of its globals (`source/script.cpp`), the tree answers a
handle of the class `Handle` that names the script and its globals, and a
handle is not that address -- so the two rows are values of the contract with
that answer, under both gates, and they are the reading of the decision D2
and not a row to do. The exports of the phase H5
(`ahkgetvar`, `ahkFindFunc`, `ahkFindLabel`) are the next names that will
consume the handles. `crates/ahk/tests/h_names.rs` pins the example of the
page of the `Alias` under the two gates, the refusals, the places an alias
lives in, and the two names that answer nothing.

**The readings of the handles that are the tree's** — none of them is
measured on a binary of the fork:

1. **A handle is opaque.** `Type()` says `Handle` under the h2; a handle
   counts as true where the 0 of `FindFunc` and `FindLabel` counts as
   false; no arithmetic can be done with it, and a text that wants it
   refuses.
2. **The two parameters of `Alias`.** The first is a variable or its name;
   the second is a variable, the handle `GetVar` answered, a variable that
   holds one, or a name. A variable that holds no handle is *the variable*;
   one that holds a handle of a variable is read as the handle — the
   "pointer to the variable" of the page is the handle in this tree. Under
   the h2 the command form of the page of the v2-H, `Alias "MyVar", var`,
   is read as well.
3. **Where an alias lives.** The alias is written where a read of the name
   finds the name: the scope of a function, the statics of it, a scope a
   closure captured, or the scope of the script. There it is read and
   written through — by a plain `x := 1`, by a built-in that writes the
   variable, by the variable of a loop on every turn, by a static — and the
   loop gives the variable its value of before through the alias. A second
   `Alias` on the same name points it at another variable.
4. **An alias is kept after the call that made it**, and it names the
   variable by the place of its scope in the stack. So a kept reference —
   an alias, a handle — names the scope by the place it has as the scope of
   a function that is on the stack, which stays the same until that function
   returns: a call of a closure pushes the scopes it captured a second time,
   and that place goes away with the call. And an alias may not outlive the
   variable it names: a global and a static are not made aliases of a local,
   nor a local of an outer function of a local of a function inside it. A
   variable whose scope is on the stack only while a closure of it runs —
   the function that made the closure has returned — is refused by `Alias`
   and by `GetVar` alike, because its place changes with every call. A
   handle of a static names the function that owns the static, and reads it
   from any function.
5. **Refused with the reason:** a built-in variable, as the one that is
   made an alias and as the one it is made an alias of; a handle of a
   function, of a label, of the script or of its globals; a number, since
   no number is a variable of this tree; a variable made an alias of
   itself; a ring — the `Alias(a, b)` and then the `Alias(b, a)` would make
   the two read each other for ever; and what would outlive its variable,
   or has no place of its own (the reading 4).
6. **`ResolveAlias`.** With the 1 the handle is of the primary variable
   behind the aliases, and with the 0 of the variable itself. **The page
   does not say what the parameter is when it is left out; the tree takes
   0.**
7. **`FindFunc`** finds a function of the script and a built-in that is a
   function; a command is not found, and the 0 is the answer. The name is
   read without regard to the case.
8. **The answer of `Alias` is 1**; the page shows no return value.
9. **The comma form of the v1 is not carried** (`Alias refvar, var`): the
   function form is, and under the h1 its two parameters are read the way
   every command of the v1 reads an output variable — as the name of a
   variable.
10. `A_ScriptStruct` and `A_GlobalStruct` are rows of both gates — the
    h1 has them too — and they are **carried as values**: the fork
    answers the address of its `g_script` and of its globals, and the tree
    answers a handle of the class `Handle`, which is not that address. The
    two rows are the reading of the decision D2 and not rows to do.

### H4 — the native-call family

- **`DynaCall("dll\func", "definition", defaults…)`** — the callable
  object: the short-type mini-language of the fork (`i s a w h c f d t 6`,
  `u` before a type, `*`/`p` after it, `=` stdcall / `==` cdecl), the
  parameter-reorder array `["t=tuitt", 3]`, the defaults in the original
  order, the property-call syntax `Msg.NewText` and the method call whose
  name is the type of the answer (`Msg.Str("NewTitle")`, the reading 3 of
  the phase), `base`/`__Class` reserved.
- **`#DllImport Name, dll\func, Type, Default, …, Cdecl RetType`** —
  the directive that binds a script function to a native call at load
  time; the hex machine-code form `[32-bit hex]:[64-bit hex]`.
- **`WinApi`** — the unknown-name resolution against the signature
  table: `IsWindowVisible(hwnd)` as if built-in. (Carried with the table
  of the pages transcribed, not re-derived — the reading 9 of the phase.)
  The form `WinApi("Function", arguments…)` is not carried (the reading 10).
- **`MCodeH(hex, definition, defaults…)`** — the DynaCall object over
  machine code: executable memory through a new `Native` method
  (`the_code_is_placed`), the bytes written once, kept by the desktop
  (the reading 12 of the phase).
- **`ComObjDll(hModule, CLSID/ProgID, IID)`** — the unregistered COM
  dll: `DllGetClassObject` → `IClassFactory` → the object, through a
  new `Com` method; without IID the IDispatch wrapper, with IID the
  pointer of the interface as an integer.

*Seams:* `dll.rs` (the definition parser is shared by the three),
`parser.rs` (`#DllImport`), `builtins.rs` (the unknown-name hook of
WinApi), `desktop/mod.rs` `Native`/`Com` + both backends (the Windows
backend does the real work; the box refuses with the reason).

*Measurement:* `TrueSleep:=DynaCall("kernel32\Sleep","ui",100)`;
the `SendMessage` reorder probe of the CHM (suspend via `AHKCMD(65305)`);
`#DllImport RGB_TO_BGR` with the 32:64 hex of the CHM, called with
`0xAABBCC`; `MCodeH("8AE18AC5C3","h==h")`; `ComObjDll` over the v1
release dll with the `AutoHotkey.Script.UNICODE` GUID.

**Carried, under the two gates.** Everything of the family
goes through the marshalling of `DllCall` the tree has
(`crate::builtins::dll_call_with_the_kind`), and nothing of it is written
a second time. The object of `DynaCall` is an object of a class of its
own; its call builds the flat list of `DllCall` and goes through it. A
function of `#DllImport` and a name of the table of the `WinApi` are
functions of the script whose body is one `return DllCall(...)`: every
road to a call works for them — the name, the fast path, `Func()`, a
timer, the command form of the v1 — and the defaults, the check of the
number of the arguments and the write-back of the output are the ones of
every function. A name of the `WinApi` is written into the functions of
the script at its first call and is not looked for in the table again.
`crates/ahk/src/h/native.rs` holds the mini-language of the definitions
(`h/dynacall.rs` the object, `h/winapi.rs` the lookup).

The `Native` trait has one method more, `the_code_is_placed`: the
Windows backend commits a block (`VirtualAlloc`, read-write-execute),
keeps one block for one content, and frees the blocks with the state of
the desktop; the x11 and the lab refuse with the reason. The `Com` trait
has one method more, `com_object_of_the_dll`: the `DllGetClassObject` of
the module, the `IClassFactory` of the class, `CreateInstance`; the lab
and the x11 refuse with the reason.

Measured against the machine of the runner
(`crates/ahk-cli/tests/h_native.rs`), the examples of the pages under the
two gates: `TrueSleep(1000)`; `MulDiv(6,7,2)` answers 21 and the excess
argument changes nothing; the reorder `["i=iii", 3]` makes `md(2)` the
call `MulDiv(30,1,2)`, which answers 15; the parameter that is an address
writes 259 into the variable of the script; `#DllImport, SendMsg,…`
brings `111|222|2457` to the handler of `OnMessage`; `RGB_TO_BGR(0xAABBCC)`
answers `0xCCBBAA`; `MCodeH("8AE18AC5C3","h==h")(0x41)` answers 16640;
`ComObjDll(LoadLibrary("shell32.dll"),"Shell.Application")` answers the
object the registered class answers, by the `ProgID` and by the text of
the `CLSID`. `crates/ahk/tests/h_native.rs` runs the family against a
machine of the test under the two gates, on every platform: the load
decisions of the v1, the refusals, the calls the machine sees. On Linux
the CLI tests call the C library of the machine the same way
(`libc.so.6\strlen`, `libc.so.6\getpid`): a name of a library without
`.so` is a library of Windows for the tree, as it is for `DllCall`, and
the letter `a` of the definition is the `AStr` of `DllCall` — a `Str` is
in UTF-16 there, as it is on Windows, so a `strlen` of the machine counts
one byte of it.

**The readings of the phase** — the binaries of the releases of the fork
run on this host (the v1-H and the v2-H of `HotKeyIt/ahkdll`, beside the
official v1.1.37.02), and what they answer is measured here; the readings
that are still the tree's are named as such:

1. **A definition without `=` names parameters alone**, and the answer is
   an `Int`: the page calls "return type and `=`" optional together. So
   `DynaCall("kernel32\GetCurrentProcess", "t")` takes one pointer and
   answers an `Int`, and a function that takes nothing is called with the
   empty definition.
2. **The letters of a definition are read the way the code of the fork
   reads them, and the fork has two mini-languages.** The definition of a
   `DynaCall` (`source/script2.cpp:13311-13375`, `13589-13599`) is walked
   one letter at a time: a letter whose suffix holds an `=`, a space or a
   tab is not read, and neither are a `u` and a `*`; the letter that is read
   is unsigned when the letter before it is a `u` and writes the variable of
   the call when the letter after it is a `*`, a `p` or a `P`; the types are
   `i s t h c 6 f d a w`, and a letter that is none of them ends the walk,
   after which the fork refuses the definition when the letters it read are
   not the ones it counted. The letters of a row of the `WinApi`
   (`source/script.cpp:9684-9792`) are another language: `u` before a type,
   `i6` for an `Int64`, `x`, `y` and `z` for the `USHORT`, `SHORT` and
   `USHORT` of a Unicode build, and `*`/`p`/`P` after a type. **Three
   readings of the code differ from the page of `DynaCall`**, which says
   that a space between the parameters is ignored, that `i6` is an `Int64`
   and that `"ui=uips"` is `"ui=ui*s"`: the code refuses a definition that
   holds a space, reads `i6` as an `Int` and an `Int64`, and refuses
   `"ui=uips"`. The tree follows the code, and **the binaries answer the
   code**: the v1-H answers the empty text and `-2` for `"i i i"` and
   throws `-2` inside a `try`, and the v2-H throws `Invalid arg type.` for
   it and for `"ui=uips"` — **at the creation of the object**, whatever
   `try` is around it, and the dialog of the error is what waits when there
   is none; and
   `DynaCall("kernel32\MulDiv", "i6*")` called with `(6, 7)` answers `6`
   under the v1-H, which the page's reading — one `Int64` that writes, so
   `MulDiv(<the address>, 0, 0)` — does not give. The names of the table of
   the `WinApi` have no `*` and no `p` (the page says so): such a parameter
   is a `Ptr`.
3. **An argument that is not there keeps its place**: it gives nothing to
   its parameter, which takes its default, or the empty text for a text
   and zero otherwise. An argument beyond the last parameter is not
   passed. The `obj.X` of the page is `obj(X)` and `obj[k…]` is `obj(k…)`
   -- a property and an item are not calls, under either gate. **Under the
   h1 `obj.X(a…)` is the call whose answer is of the type `X`**: the fork
   reads the name of a method as the type of the answer
   (`source/script2.cpp:13928-13939`), a name that is no type is `Invalid
   return type.`, an empty name gives no type, and that is why the page
   says that `base` and `__Class` are not asked for with a dot. **The
   exception that a `catch` takes for that refusal has `:=` for its `What`**,
   `Invalid return type.` for its `Message`, an empty `Extra` and the line of
   the call for its `Line` -- measured on the binary of the v1-H, in the
   auto-execute section and in a function alike; the tree answered an empty
   `What`. A name that is an **address** (`f.IntP(6, 7, 2)`) is another case:
   the binary of the v1-H does not come back from it, and the tree refuses it
   with "the answer of a call that is an address is not carried". **Under the
   h2 the name is the first argument of the call**: measured on the binary
   of the v2-H, `f.Int(6, 7, 2)` is `MulDiv(0, 6, 7)` and `f.6(10, 20, 5)`
   is `MulDiv(6, 10, 20)`; the name of a method and the key of a property
   are numbers when the first parameter is one (`m.Int` is `MulDiv(0, ..)`),
   and **under the h2 alone** the keys of an index and the arguments of a
   call are not — a text in the place of a parameter that is a number is
   passed as the address of the text (`m["6"]` is `MulDiv(<the address>, ..)`),
   which the tree does not carry: it takes the number of the text the way the
   v2 `DllCall` does. **Under the h1 the keys of an index are read like the
   name**: measured on the binary of the v1-H, `m["6"]` is `MulDiv(6, 0, 0)`
   and `m["Int"]` is `MulDiv(0, 0, 0)`. A numeric name under the h1 is
   undefined in the fork: the token of
   the number carries no text, and the fork reads the type of the answer
   from what the token holds in that place — `f.6(7, 2)` answers
   `4294967295` and `f.0`, `f.9` and `f.10` hang — and the tree reads the
   text of the name. **The parameter that writes a variable is written
   through every road**: the call of the value, the method, the bound
   method and the index (`getexit[h, code]` answers `1` and `code` is
   `259` under both gates). Under the h2 the room of a parameter that
   writes one starts with the value of the argument of its place, and what
   the call leaves there goes into the variable of the argument that comes
   **after** it: `g.Int(12345, code)` answers `0` and `code` is `12345`, a
   literal or no argument in that place writes nothing, and a `&b` there is
   refused with `This value of type "VarRef" has no property named "Ptr".`
4. **A parameter of a `#DllImport` whose type has the asterisk writes the
   variable of the caller, and it is a parameter by reference**: under the
   h1 the variable of the call is the variable the call writes
   (`GetExit(-1, code)`), under the h2 the call gives the reference of it
   (`GetExit(-1, &code)`), the way it does to every function of the v2,
   and the call without the reference is refused with the words of the
   v2. The object of a `DynaCall` takes the plain variable under the two
   gates: it is no function of the script.
5. **A parameter of an import that writes no variable goes into
   `DllCall` as a value.** The `DllCall` of the v1 takes the bare name of
   a variable as the variable itself and refuses a text parameter that is
   a variable with no room of its own; `FindWindowA()` of the `WinApi`
   gives the empty text to its two parameters and must go.
6. **The defaults of a `#DllImport` carry a sign**: `-1` is minus one, the
   handle of the process of the script. The name of the function must be
   a name, and the directive is read with and without the comma after its
   name — the page writes both.
7. **The load refuses the call of a name that is not a function, under the
   h1 as under the v1.** Measured on the binary of the v1-H: the page of
   the `DynaCall` writes `TrueSleep := DynaCall("kernel32\Sleep","ui",100)`
   and then `TrueSleep(1000)`, and the binary refuses that call at the load
   with `Call to nonexistent function.` — at the top level, inside a
   function, and before a list of arguments that is not closed. The fork
   looks the name up in the functions and in the libraries and refuses it
   (`source/script.cpp:11565-11582`); a name of the table of the `WinApi`
   is a function. The v2-H calls the value that the name holds. The forms
   that call the object under the h1 are the parenthesis after the point
   (`TrueSleep.(1000)`), `%TrueSleep%(1000)`, the method (`f.Int(…)`,
   `f[key](…)`) and the bound method
   (`ObjBindMethod(f, "Int").Call(…)`). `expr(args)` is no call under the
   v1 — it is the implicit concatenation of the text of `expr` with the
   first argument (`StrLen("abc")(5)` is `"35"`, every argument is read,
   and `expr()` makes the whole expression the empty text) — and the
   parenthesis after an index is the call of the method whose name is the
   key (`f["Int"](6, 7, 2)` is `MulDiv(6, 7, 2)` under the v1-H, and
   `f[](6)` is the method whose name is the empty text); a key that is not
   the only one, a literal of an array and a literal of an object are
   refused at the load with `Unsupported method call syntax.`
   (`source/script.cpp:13320-13327`). The tree carries all of that.
8. **The command form of the v1 (`SendMsg A_ScriptHwnd`) is read for the
   functions of a `#DllImport` alone**; the official v1 refuses it for a
   function of the script (measured: `f , 3, 4` is "This line does not
   contain a recognized action.").
9. **The table of the `WinApi` is transcribed, not re-derived.** The plan
   said that the letters would be re-derived from the prototypes; the two
   CHM pages carry the same table, and its letters are what the fork's
   scripts were written against — a derivation would answer another
   definition for rows such as `LoadLibrary` (`st`: one `Str`, answering a
   `Ptr`). So the table of the pages is data in this tree:
   `crates/ahk/reference/winapi.tsv`, 7173 rows in 27 libraries, written
   by `scripts/gen-winapi-table.py` out of the two pages, which refuses
   to write when they disagree or when a page reads as no row at all. The
   letters keep the digits the pages write (`i6` is `Int64`), so a row
   whose letters hold one is no longer dropped. No prototype and no code
   came with it.
   The page says that **the last letter is the type of the answer**. Nine
   names carry the underscore the page gives them (`Sleep_`,
   `BlockInput_`, `GetKeyState_`, `PostMessage_`, `SendInput_`,
   `SendMessage_`, `SetTimer_`, `Send_`, `Shutdown_`), and the library is
   reached under the name without it. The lookup is exact and blind to
   the case; the omitted parameter of a name is the empty text for a text
   and zero otherwise; an argument beyond the last letter is not passed.
10. **`WinApi("Function", arguments…)` is not carried.** The page shows
    the functions called by their names — `OutputVar := Function(Arg1,
    Arg2, …)` — and the fork has no built-in and no library function named
    `WinApi` (`source/script.cpp:9618-9815` is the table of the names). The
    contract has a row for the name `WinApi`, and the tree answered the
    call of the function of the table the first argument names; that form
    is not the fork's, so the row is one of the four that are no names of
    the fork -- the tree refuses the name as the fork does. The names
    of the table are called directly, and that is carried.
11. **The object of a `DynaCall` is of a class the `Type()` of the h2
    spells `DynaCall`**, the word of the page; `base` and `__Class` are
    not calls. The library is not asked at the creation of the object:
    the first call binds it. A `#DllImport` whose target is code places
    the code at its first call and once.
12. **The blocks of the machine code live with the desktop**, not with
    the object: this tree has no finalizer, and a block that went with
    the object could go while a copy of the object still called it.
13. **`ComObjDll` answers the empty text for every failure**, as the page
    says: the reason of the desktop is neither thrown nor shown. The
    handle of the module is the number the `LoadLibrary` of the `WinApi`
    answers or the `MemoryLoadLibrary` of the phase H7 will answer. The
    third parameter is the text of an `IID`: the fork asks for the
    interface only when it is neither omitted nor empty, and then answers
    the pointer of it as an integer, the way `ComObjCreate(CLSID, IID)`
    does (`source/script_com.cpp:105-122`); an empty text counts as
    omitted. **Measured on the machine of Windows:**
    `ComObjDll(lib, "Shell.Application", "{D8F015C0-C278-11CE-A49E-444553540000}")`
    answers a pointer above zero and `IsObject` of it is 0, and the same
    call with an empty third parameter answers the object.

### H5 — the threads

The core of the fork, over the worker machinery that exists:

- **`NewThread(Script, Params, Title, Wait, Library)`** (h2),
  **`ThreadObj(Script, Params, Title)`** (h2),
  **`AhkThread(ScriptOrFile, Params, Title, ScriptIsFile, DllToUse)`**
  and **`AhkExported()`** (h1) — a worker that runs a **whole script**
  with its own globals, its own `A_Args`, its own title; `Wait` = the
  start handshake; `Library` (h2) and `DllToUse` (h1) refuse with the
  reason until H8 (there is no dll to load — the thread is in-process,
  which is what `NewThread` without `Library` does anyway).
- **The control object** — the methods `ahkFunction`,
  `ahkPostFunction`, `ahkExec`, `addScript`, `addFile` (h1),
  `ahkassign`, `ahkgetvar` (value and `.var` property syntax),
  `ahkLabel`, `ahkPause`, `ahkReady`, `ahkTerminate`, `ahkReload`
  (h1), `ahkdll`/`ahktextdll` (h1, restart the worker's script),
  `ahkExecuteLine`, `ahkFindFunc`, `ahkFindLabel`; the ThreadObj
  syntax `thread.var`, `.Call`, `.PostCall`, `.FuncPtr`, `.LabelPtr`,
  `.Exec`, `.AddScript`, `.ExitApp`. The calls cross as messages to
  the worker's queue — the `SendMessage`/`PostMessage` semantics of
  the fork become the wait/no-wait of the queue.
- **Sharing:** `CriticalSection` + `EnterCriticalSection` /
  `LeaveCriticalSection` / `TryEnterCriticalSection`;
  `CriticalObject(obj, lpCS)` with the `1`/`2` unwraps and the
  last-reference free; `#CriticalObjectSleepTime`,
  `#CriticalObjectTimeOut`; `ObjShare(obj)` ⇄ lresult — in this tree
  a marshalled proxy over the worker queue, not COM `LresultFromObject`
  (D6); `Alias`/`GetVar` across threads (H3).
- **Variables:** `A_ThreadID`, `A_MainThreadID`, `A_ArgsMap` (h2).
  **The first two of the three are carried**: measured on the binary of the
  v2-H, `A_ThreadID` is the identity of the thread the script runs on and
  `A_ArgsMap` is a `Map` with no pair in it (the run of the main thread takes
  no argument); the tree answers the id its machine gives -- the machine that
  cannot say is refused with the reason -- and an empty `Map`.
  `A_MainThreadID` is **carried under the h2**: on the
  main thread it is the same id as `A_ThreadID`, and inside a thread it is the id
  of the main thread of the process (`32824` where `A_ThreadID` answered
  `36848`), which is the id a worker has to reach.
  `A_ModuleHandle` is carried with the phase H7.
- **`CreateScript(Script, ScriptPath, Password)`** — the source spans
  of `Start:End` labels and `Func{}` out of the parser;
  **`DynaRun(Script, Name, Params, Exe)`** — a new runner process,
  the script on the pipe (`run_with_stdin`), object parameters
  through `ObjDump`/`ObjLoad` (H6) or refused until then.

*Seams:* `desktop/mod.rs` (the worker trait grows: start-a-script,
queue-a-call, read/write-a-variable, pause, terminate, the shared
global table), `classes/realthread.rs` as the model, a new
`classes/hthread.rs`, the runtime's callback queue, the parser's
source spans.

*Measurement:* the `CriticalObject` counter of the CHM — 4 threads ×
1 000 000 increments with manual lock = 4 000 000; the
`CriticalSection` turn-taking probe; `MyThread.ahkgetvar.variable`;
`ObjShare` calling a class method from the other thread; `DynaRun`
with `{a:"Hello"}` arriving in `A_Args`. The runner's report carries
the thread output per D4.

**Measured on the two binaries.** The two builds answer
differently, and the difference is the **release**: the library of the threads
lives in a resource of the release executable
(`F903E44B8A904483A1732BA84EA6191F` in the v1, `FC2328B39C194A4788051A3B01B1E7D5`
in the v2) that the headless builds do not carry, so on the headless build the
names of H5 are not functions of a script at all. On the **release of the
v1-H**, `AhkThread` and `AhkExported` **are** functions of a script and resolve
without `#Include`; what the v1 refuses at the load with "Call to
nonexistent function." is `NewThread` and `ThreadObj`. On the v2-H, release or
not, the six names (`AhkThread`, `AhkExported`, `NewThread`, `ThreadObj`,
`ObjShare`, `CriticalSection`) read as a variable that has no value, so the
library has to be included by hand. In the fork they are **library scripts**
(`Compiler\Lib\AhkExported.ahk`, `Compiler\Lib\AhkThread.ahk`,
`Compiler\v2\lib\NewThread.ahk`, `Compiler\v2\lib\ThreadObj.ahk`) and
**exports of the module**, which the library reaches with
`DynaCall(A_AhkPath "\ahkFunction", ...)`; the note of
`scripts/measure-ahk-h.py` that "the exports are callable as functions of
the script too" is what the v1 release answers and what the v2 does not. Measured through
`AhkExported()` on the v1-H: `ahkFunction("f","1","2")` answers `1|2`, a
function that is not there answers the empty text, a parameter that was
not given is an empty text (`"k","1"` on `k(a, b, c)` answers `1//`), an
empty text that was given is a parameter (`"1","","3"` answers `1//3`),
and a function of eleven parameters is not called (the empty text, and
"Too few parameters passed to function." in the thread);
`ahkPostFunction` answers the **empty text** through `AhkExported()`
(its wrapper reads the answer as a text, where the wrapper of
`AhkThread` reads it as a number); `ahkgetvar` reads a built-in variable
(`A_AhkVersion` → `1.1.37.02`), answers the empty text for a variable
that has no value, for a name that is not one of a variable and for the
pointer of a built-in variable, and answers an address otherwise;
`ahkassign` answers 0 -- for `1abc` too -- and -1 for a built-in
variable; `ahkLabel` runs the label at once with `0` and answers 1, and
answers 1 without running it with `1`; `ahkFindFunc` and `ahkFindLabel`
answer an address and 0 for a name that is not there; `addScript` with
`1` answers an address and the script reads the global it added;
`ahkExec` answers 1 and the script reads the global; `ahkPause("0")` and
`ahkPause("")` answer 0, and `ahkPause("1")` and `ahkPause("On")`
**suspend the thread of the script**, which never answers.

**Measured on the two releases.** The threads of the fork were
measured on `ahkdll-v1-release\x64w\AutoHotkey.exe` and
`ahkdll-v2-release\x64w\AutoHotkey.exe` -- the headless builds carry no thread
module, so the earlier note that "a thread of `#Persistent` answered the id 0
in the headless build" measured a build without the library at all.

- **v1-H**: `AhkThread` and `AhkExported` resolve as functions of a script
  without `#Include`; `NewThread` and `ThreadObj` are refused at the load with
  "Call to nonexistent function." The library declares four parameters, so the
  five of the help page are refused, and the third place is the title. The
  object of a thread carries **21 DynaCall members** -- `_ahkFunction`,
  `_ahkPostFunction`, `addFile`, `addScript`, `ahkassign`, `ahkdll`, `ahkExec`,
  `ahkExecuteLine`, `ahkFindFunc`, `ahkFindLabel`, `ahkFunction`, `ahkgetvar`,
  `ahkIsUnicode`, `ahkLabel`, `ahkPause`, `ahkPostFunction`, `ahkReady`,
  `ahkReload`, `ahkTerminate`, `ahktextdll` -- and `hThread`, which is a handle
  and not the id of the thread of the machine. `ahkReady` answers 1 while the
  thread is alive and 0 once it is dead. Two threads are two modules with no
  shared globals.
- **v2-H**: none of the six names is a function of a script ("Variable not
  found."), so the library has to be included by hand. The object carries **14
  DynaCall members** -- `_ahkFunction`, `_ahkPostFunction`, `addScript`,
  `ahkassign`, `ahkExec`, `ahkExecuteLine`, `ahkFindFunc`, `ahkFindLabel`,
  `ahkFunction`, `ahkgetvar`, `ahkLabel`, `ahkPause`, `ahkPostFunction`,
  `ahkReady` -- plus an `ahkterminate` bound function and `ThreadID`. The
  window of a thread is titled `<title> AutoHotkey v2.0-beta.1 - <ThreadID>`.
  `#Persistent` is not a directive of the v2-H, and `NewThread("")` runs the
  text `Persistent`.
- **The traps of the v2-H**: the `Wait` of `NewThread` prepends one line to the
  script of the thread and `ThreadObj` prepends three, so a script that starts
  with directives does not load in the thread and the caller waits for ever
  with the default `Wait`; `ahkassign` on a live thread hangs the caller; an
  export on an object whose thread never started is an access violation in the
  caller; a thread that ended answers `ahkReady` 0 and an empty `ahkgetvar`.
- **Not measured**: `ahkdll` and `ahktextdll` as calls of a script, `ahkReload`,
  the typed calls, `ObjShare` and the `CriticalSection` family. `A_ParentThread`
  is a **ComObject** inside a thread -- the fact D6 was waiting for.

**What is wired (the choice of the owner: the control object, and a state
of its own in the contract).** A row of the contract of kind `function` is
a value of the surface only when the dialect carries a built-in of that
name, and a built-in answers a **direct call** of the script -- which the
two binaries refuse. The tree therefore answers the names of H5 as the
**members of the control object**, and not as functions of a script:

- `AhkExported()` is one of the names the tree answers as a call, under the h1:
  it is the library script of the fork that hands over the object whose
  members are the exports of the executable. The members it answers are the
  ones that were measured -- `ahkFunction`, `ahkPostFunction`, `ahkgetvar`,
  `ahkassign`, `ahkLabel`, `ahkFindFunc`, `ahkFindLabel`, `addScript`,
  `ahkExec`, `ahkPause` and `ahkExecuteLine` -- and they are in
  `crates/ahk/src/h/control.rs`, over the engine of
  `crates/ahk/src/h/threads.rs`. `crates/ahk/tests/h_control.rs` pins each
  measured answer against a fake desktop.
- **The members that were not measured are absent**, each one with its
  reason written in `crates/ahk/src/h/control.rs`: `addFile` (measured to be
  a member of the object, and what it answers was not measured), `ahkdll`,
  `ahktextdll`, `ahkReload`, `ahkTerminate`, `ahkisunicode` and the typed
  calls `_ahkFunction` and `_ahkPostFunction`. `ahkReady` is absent for the
  same reason -- it is a member of the measured object (21 in the v1, 14 in
  the v2, answering 1 alive and 0 dead) and what the tree answers for it was
  not measured.
- `AhkThread`, `NewThread`, `ThreadObj`, `CriticalSection`,
  `CriticalObject`, `ObjShare`, `CreateScript` and (since phase E0 of H7)
  `DynaRun` are carried as values: they were **measured** on the two releases
  (§the measurement above), and the tree makes the object of a thread --
  `AhkThread` under the h1, `NewThread` and `ThreadObj` under the h2 -- so
  the `threads` array of D4 carries the threads a script made and
  `crates/ahk/tests/h_threads.rs` pins two of them.
- **The rows of the contract** of the names of H5 that the tree does not
  answer as a call are no longer pending. They carry the state
  `State::Exported` of `crates/ahk/src/surface.rs` -- *exported by the
  binary, not a function of a script* -- which is what the two binaries
  answer; it is not a refusal, because the machine does answer the name,
  and it is not a name to do. With phase E0 (`ResDllCreate`, `BinRun`,
  `DynaRun`) carried as values, `crates/ahk/tests/h_surface.rs` pins the
  numbers of the two gates: **197 values, 30 exported, 4 that are no names of
  the fork and 0 pending over the 231 rows**. The `Macro` under the h2 is a
  value now: the tree carries the keyword, and the reads of an expression
  answer the global of the name, the way the release answers them
  (`crates/ahk/tests/h2_macro_reads.rs`).
- **The answers the tree gives where the fork was not measured are the
  readings of the tree**, and they are written as such: the handle of a
  variable, of a function and of a label where the fork answers an address
  (the decision D2); the handle of a line where `addScript` and
  `ahkExecuteLine` answer an address; the first three parameters of
  `ahkExecuteLine`; whether the script is paused as the answer of
  `ahkPause`; a call of `ahkFunction` that is not made answering the empty
  text without the reason that the thread of the target shows; and a call of
  `ahkLabel` that waits being posted, which the tree runs at the next point
  of interruption.

**Where the measurement of H5 and the contract of H8 meet.** The section
[H8](#h8--the-embedding-the-go-ahead-is-given-this-is-round-one-the-measurement-and-the-contract)
reads the export tables of the two binaries and the signatures of the
sources of the fork; the measurement above is what the binaries answer
when the exports are called through the library. The two are not the same
in four places, and the tree follows the measurement:

| the export | what H8 reads in the sources | what H5 measured |
|---|---|---|
| `ahkFunction` | ten parameters at most, and **the first empty one ends the list** | an empty text that was given is a parameter (`"1","","3"` on `k(a, b, c)` answers `1//3`), and a parameter that was not given is an empty text |
| `ahkPostFunction` | −1 when the function is not there or the parameters are too few, 0 once the call was made | the **empty text** through `AhkExported()`, because the wrapper of the library reads the answer of the export as a text; a post of a function that is not there hangs the process of the fork, and the tree posts nothing |
| `ahkPause` | the v1-H answers the state after the call: the pointer 1 or 0 pauses or resumes, the empty text only reads it | `"0"` and `""` answer 0, and `"1"` and `"On"` **suspend the thread of the script**, which never answers: the answer of a pause is not measured, and the tree answers whether the script is paused |
| `ahkExecuteLine` | `UINT_PTR ahkExecuteLine(UINT_PTR line, unsigned int aMode, unsigned int wait)` | `ahkExecuteLine(0,0,0,0,0)` answers an address; a number where the pointer of a line is expected hangs the process, so the shape of the parameters of the export is not measured and the tree reads the first three |

And the exports the measured **exe** does not carry are the ones the
object of `AhkExported()` does not answer: `ahkdll`, `ahktextdll`,
`ahkReady`, `ahkReload` and `ahkTerminate` live in the `#ifdef _USRDLL`
block of `exports.h`, which the exe of the v1-H does not compile, and
`ahkReady` was measured to be **absent** from the object. `ahkIsUnicode`
is in the exe, and what it answers was not measured, so the control object
does not carry it either; the crate `ahk-dll` of H8 answers it as the
constant `1`.

**The report of a run with threads** is the decision D4, and it is written
in [`runner-and-report.md`](../runner-and-report.md): the report of the main
thread, plus a `threads` array. The runner writes the field in every
report, and a script that makes threads has them in the array.

### H6 — the archives and the crypto

- **The Zip family** (both): `ZipCreateFile`, `ZipAddFile`,
  `ZipAddFolder`, `ZipCloseFile`, `ZipCreateBuffer`, `ZipAddBuffer`,
  `ZipCloseBuffer`, `UnZip`, `UnZipBuffer`, `ZipInfo`, `ZipOptions`,
  `ZipRawMemory`, `UnZipRawMemory`, `ZipCompressionLevel()` (h1) /
  `A_ZipCompressionLevel` (h2). The file forms go through the `Files`
  trait; the buffer forms are pure. The codec is D3: an in-tree
  deflate (store + fixed/dynamic Huffman) or a feature-gated
  `no_std`-compatible crate — the decision before the phase starts.
- **`CryptAES`** (both) — carried: the cipher is the CryptoAPI of Windows,
  the same calls as `source/util.cpp` of both forks, so that a script
  reads back what a binary of the fork wrote. Under the h1 it is
  `CryptAES(AddressOrVar, Size, Password [, EncryptOrDecrypt, Algorithm])`
  and the memory of the script is ciphered in place; under the h2 it is
  `CryptAES(Buffer, Password [, …])` or
  `CryptAES(AddressOrText, Size, Password [, …])` and the answer is a new
  `Buffer`. The algorithm is not a name of a cipher but the length of the
  key in the flags of the derivation: 128 and 192 name their own AES,
  every other number is the AES of 256 with that number as the length --
  0 and 65536 are the length the cipher takes by itself, and 64, 129, 300
  and 512 are lengths no AES takes, which answer the empty text. A
  machine that has no such cipher (the box) refuses with its reason.
- **`ObjDump(obj, password)` / `ObjLoad(addrOrPath, password)`** — carried
  under both gates over the container of the fork: the plain container and
  the compressed one that goes around it. The format was measured on the
  binaries of the two forks (the v1-H 1.1.37.02 and the v2-H 2.0-beta.1), and
  the bytes that a binary of the fork writes are the bytes that the tree
  reads, and the bytes that the tree writes are the bytes that the fork
  reads. Under the h1 the container is an
  `__int64` with the size of the body and the body; under the h2 it is the
  tag that says what the thing is, the size, and the body. A pair carries
  the key with the negative tag and the value with the positive one: the
  magnitude of a number (a byte, a word, a dword, a qword), a text with its
  length and its NUL, an object with its size and its dump, and the place of
  an object the dump met already (the root is the place 0). Under the h1 the
  contents of the variable that holds the value decide the tag -- the text
  "1" is the number 1 -- and the number with a point is a text; under the h2
  the kind of the value is kept, and the number with a point is the tag 9
  and the number. The pairs of the h1 come in the order of the fork: the
  integer keys first (by their value), the string keys after (by
  `_tcsicmp`).
  The compressed container is a head of twenty bytes and a body: the
  signature `0x04034b50` (the four bytes of a local file of a zip), the four
  bytes `HashData` of `shlwapi` gives for the bytes that are stored, the
  size of the body, the size of the plain bytes and the size of the ciphered
  body (zero when there is no password). The body is a raw stream of deflate
  -- the plain bytes themselves when the stream is not shorter than they are
  -- and with a password it is the base64 of that stream (`CryptBinaryToStringA`,
  64 characters a line, a CRLF after every line) and the NUL that ends it,
  under `CryptAES` of the machine; the size the cipher answers is what the
  head holds at the place 16. The hash is not the tree's: both forks call
  `HashData` of `shlwapi` and the tree calls it too, so a desktop that cannot
  make the call refuses with the reason of the machine. Under the h1 every
  mode above 1 asks for the container and the password is ignored when the
  mode is 1 or below (the modes 1 and 3 ask for the capacity of the object
  and the address of its buffer, which the tree has not, and are refused);
  under the h2 any second parameter asks for it, and a number in that place
  is the text of the number. The second parameter of `ObjLoad` is the
  password whenever it is there and not empty, and not a size: a container
  whose hash is not the one of its body, whose password is not the one of
  the cipher, or whose body is not all there, answers the empty text under
  the h1 and raises `ObjLoad: Password mismatch.` under the h2. The fork of
  the h1 also writes that reason to the error stream and goes on with the
  script, which the error model of the v1 of the tree does not carry; the
  h2 fork corrupts its own heap on a wrong password and dies with "Out of
  memory.", where the tree answers the mismatch.
- **`SevenZip()`** — the 7z module. First answer: the reason (the
  embedded module is LGPL and is not carried); then, if D3 allows, a
  feature-gated binding to a system 7z or an in-tree LZMA. The method
  surface of the CHM (Add/Extract/ExtractMem/List/Hash/…) is the
  contract either way.

*Seams:* a new `crates/ahk/src/h/zip.rs` + `objdump.rs` (pure, `alloc`
only), the `Files` trait for the file forms, the feature gate of
`Cargo.toml` if D3 chooses a crate. The cipher is not a seam of its own:
it is one method of the `Machine` trait, `crypt_aes`, and the backend of
Windows answers it with the CryptoAPI.

*Measurement:* round-trip probes — `ZipCreateBuffer`/`ZipAddBuffer`/
`ZipCloseBuffer` → `UnZipBuffer` byte-identical; `ZipRawMemory` with
a password → `UnZipRawMemory` with the wrong password refused;
`ObjDump` of the CHM's `{key:"value",1:"test",2:10}` → `ObjLoad`
equal, and the bytes of the dump are the bytes of the binary of the fork;
the compressed container against the bytes the binaries wrote — the dump of
`{a:1, b:"two"}` with the mode 2 of the h1 is 48 bytes and is the container
of the v1-H byte for byte, the one of the h2 is 49, the one of `{}` is 25,
and with the password `secret` they are 68 under both gates — and a
container whose hash, password or bytes are not the ones of the head is
refused the way the fork refuses it (`crates/ahk/tests/h_objdump.rs`);
`CryptAES` against the vectors of the binaries of the v1-H and of
the v2-H (`crates/ahk-box/src/windows/machine.rs`).

### H7 — the memory module, the resources, the process from memory

The Windows-shaped module work; every name answers the reason on the
box until the Windows backend carries it:

- **MemoryModule:** `MemoryLoadLibrary`, `MemoryGetProcAddress` (name
  and ordinal), `MemoryFreeLibrary`, `MemoryFindResource`,
  `MemorySizeOfResource`, `MemoryLoadResource`, `MemoryLoadString`,
  `ResourceLoadLibrary` (h1). **Carried**: a PE loader in the Windows
  backend (map, relocate, resolve imports, TLS, exceptions registered and
  freed), written original from the PE format and not from MemoryModule's
  code. The sections take the protection of their flags, the way the
  loader of the fork marks them; the box refuses every name with its
  reason.
- **Resources:** `ResGet`, `ResExist`, `ResPut`, `ResPutFile`,
  `ResDelete`, `ResDllCreate` — `FindResource`/`LoadResource` and
  `BeginUpdateResource`/`UpdateResource`/`EndUpdateResource`.
  **All six are carried under both gates**, the first five over the `Files`
  trait (`resource_exists`, `resource_read`, `resource_write`,
  `resource_discard`) and the backend of Windows, and `ResDllCreate` via the
  clean-room `no_std` PE32+ `.rsrc` DLL builder (`crates/ahk/src/h/pe_write.rs`).
  The semantics of the first five are the ones of the `LIB\*.AHK` resources
  of the two release binaries, read out of the binaries without running them:
  a module of the process whose path is the full path of the executable, or
  one the call loads and frees again; a name or a kind that is a number is
  the identifier of the resource and a text is its name (the `name+0=""` of
  the library, measured on the binaries of the v1.1.37.02 and of the v1-H:
  the whole of the text is the number, `0x` opens the hexadecimal and the
  power of ten is no number); `ResGet` answers 0 for a module that cannot be
  loaded, the empty text under the h1 for a resource that is not there (the
  variable is left alone) and under the h2 the failure of a variable that has
  no value — "This variable has not been assigned a value.", measured on the
  binary of the v2-H; `ResPut` answers what the call that ends the update
  says, which throws the changes away when the resource could not be written
  (measured on the machine: that call answers 1 and leaves the file alone);
  `ResPutFile` swaps the name and the kind under the h2, the way the
  `LIB\RESPUTFILE.AHK` of the v2 release does.
- **The three library scripts of the process from memory (`ResDllCreate`,
  `BinRun`, `DynaRun`) — carried in phase E0 of
  [`docs/design/ahk2exe-design.md`](../design/ahk2exe-design.md).** In the fork itself they
  are `LIB` resources of the *release* exe (`source/resources/reslib/*.ahk`,
  packed by `MakeRelease.ps1`/`ReleasePack.ahk`) rather than C++ built-ins
  (`IsFunc("BinRun")`, `IsFunc("DynaRun")` and `IsFunc("ResDllCreate")`
  answer 0 in the headless v1-H build). The tree carries all three as
  built-in values under both `h1` and `h2` (`crates/ahk/src/h/pe_write.rs`,
  `crates/ahk/src/h/run.rs`, pinned by `crates/ahk/tests/h_run.rs` and
  `crates/ahk/tests/h_surface.rs`), closing the last 4 pending rows of the
  contract and moving `DynaRun` from `Exported` to `Value`:
  - **`ResDllCreate(Path)`** builds a valid clean-room 1024-byte PE32+
    resource-only DLL (`IMAGE_DOS_HEADER`, `PE\0\0`, COFF + PE32+ optional
    header, `.rsrc` section with empty `IMAGE_RESOURCE_DIRECTORY`), writes it
    through `Files::write_bytes`, and returns `1` on success (`0` on write
    failure).
  - **`BinRun(addrOrPath, params, scriptParams, hide, exeToUse)`** accepts a
    `Buffer`, a script memory address (including `&var` on a `Buffer`), or a
    file path under **both `h1` and `h2`** (`resolve_binary_data`), stages
    the image to a temporary executable file, and launches it via
    `Processes::run_binary` across `WindowsDesktop`, `LabDesktop` and
    `X11Desktop` (Unix backends refuse Windows PE images cleanly rather than
    attempting process hollowing).
  - **`DynaRun(Script, Name, Params, Exe)`** launches a child runner via
    `Processes::launch_with_stdin` (passing `--dialect=h1` or `--dialect=h2`
    to `Machine::executable` when no custom `Exe` is given) and returns its
    PID.
- **Variables:** `A_ModuleHandle`, `A_MemoryModule`, `A_IsMini` (h1).
  **All three are carried**: `A_ModuleHandle` under both gates is the
  handle of the module the script runs in — measured on the binaries of the
  v1-H and of the v2-H, an Integer that is the base of the image of the
  process — and `A_IsMini` and `A_MemoryModule` answer 0 under the h1:
  this tree has no Mini build, and `A_MemoryModule` is `g_hMemoryModule` of
  the fork, which its `DllMain` sets only when the fork itself runs inside
  a dll that a host loaded from memory.
  `A_DllPath` and `A_DllDir` answer the path of the module the script runs
  in and the directory of it, the way the binaries of the v1-H and of the
  v2-H answer them when the script does not run in a dll.
- **The resource library:** functions auto-included from `LIB\NAME.AHK`
  resources (of the exe and, for a dll script, of the host exe),
  compressed/encrypted resources decompressed on load (H6 codecs),
  **`#UseStdLib`** (h2: UserLib → resource LIB → WinApi on an unset
  name), the dynamic **`#include <lib:…>`** (h2), **`Lib.lnk`** and
  **`/Execute`** (h1, the runner).

*Seams:* `ahk-box/src/windows/` (the loader, the resource API), the
`Native`/`Files` traits, the include resolution of the parser, the
runner's argument handling.

*Measurement:* `MemoryLoadLibrary(A_AhkDir "\AutoHotkey.dll")` →
`MemoryGetProcAddress(…,"ahkdll")` → a script started through it (the
CHM's own example, against the release dll); `ResPut`/`ResGet`
round-trip on a copied exe — **measured in the suite of `ahk-box`**:
a resource is written into a copy of the executable of the test, read
back by name and by language, taken away again, and the call that ends
an update whose changes are thrown away answers 1 and leaves the file
byte for byte as it was; `ResDllCreate` + `MemoryLoadString`.

### H8 — the embedding (the go-ahead is given; this is round one: the measurement and the contract)

The fork's reason to exist is the dll/COM embedding; the tree's reason
is the interpreter. This phase is a **new crate** (an `ahk-dll` beside
`ahk-box`), not a change of the runner:

- the C ABI export surface of both forks (the tables of
  [the export model](ahk-h-dialect.md#the-export-model), the v1 instance model and the
  v2 ThreadID model), `AhkIsUnicode` = 1;
- the COM servers: `AutoHotkey.Script` (+ `.UNICODE`/`.X64`; the ANSI
  one is out — the tree is Unicode) and `AutoHotkey2.Application`,
  with the GUIDs of the fork so existing clients bind;
- the Mini build (a feature subset: no hotkeys/hooks/Gui/menus/
  InputHook, `A_IsMini` = 1);
- the compiled-script resources (`/Execute`, the Ahk2Exe-compatible
  resource layout) — only if the packaging asks for it.

**Round one measures and contracts, and runs nothing.** No
binary of the fork was executed and no export of the fork was called:
the names and the ordinals are read out of the export directory of the
file, and the signatures and the semantics out of the sources of the
fork. What can only be known by calling was listed as pending.

**Round two calls the exports.** The dll of the two releases is loaded by a
host that runs behind `scripts/h5-threads-probes/launcher.py` (a private
desktop, a job object, the watcher of the interactive desktop) and the
exports are called on an instance: 69 runs, 68 of them with no violation --
the one that is not clean is the probe where the fork dies of
`__fastfail`/`0xC0000409`, which no handler of the user mode reaches, and
Windows then puts two invisible windows of the crashed process on the
interactive desktop. What round one listed as pending is answered in
[what the crate answers](#what-the-crate-ahk-dll-answers-and-what-is-pending).

#### What was measured, and on what

| | the v1-H | the v2-H |
|---|---|---|
| the file | `ahk-headless/bin/h-v1/AutoHotkey.exe`, byte for byte the same as `ahk_H-v1-headless/bin/x64w/AutoHotkey.exe` | `ahk-headless/bin/h-v2/AutoHotkey.exe`, byte for byte the same as `ahk_H-v2-headless/bin/x64w/AutoHotkey.exe` |
| the sha256 | `f0808661f02c8f138fb2c7da5c609c9442a43b436d86299593c71b5291bab806` | `f551299b5d6e437d22a56ed30ce7f7d45fe219d8f5c45a7525777bfc96abedb0` |
| the machine | `IMAGE_FILE_MACHINE_AMD64` (`0x8664`), sixty-four bits | the same |
| the kind | an **exe**, not a dll | the same |
| the version resource | `FileDescription` = `AutoHotkey_H Unicode 64-bit`, `FileVersion` = `1.1.37.02`, `InternalName` = `AutoHotkey_H` | `FileDescription` = `AutoHotkey_H Unicode 64-bit`, `FileVersion` = `2.0-beta.1` |
| the export table | **91 names**, ordinals 1..91, fifteen addresses, all in `.text`, no forwarder, no ordinal without a name | **17 names**, ordinals 1..17, fifteen in `.text` and two data in `.data` |

The reader is `crates/ahk-dll/src/pe.rs`; the instrument is
`cargo run -p ahk-dll --bin ahk-dll-probe -- <image> [--needle <text or {GUID}>]…`,
which prints the machine, every export with its ordinal, the strings of
the version resource and the places a needle is found at;
`crates/ahk-dll/tests/fork_exports.rs` pins the tables to the files, and
skips when a binary is not on the machine.

**The binaries of the fork are rebuilt by another session of this
machine while a round runs** — both files were replaced once in the
middle of this measurement (the v1-H from 1414144 to 1415680 bytes, the
v2-H from 1586176 to 1587712). The names and the ordinals did not move
with the rebuild; the addresses did. The contract below is therefore
**names and ordinals**, and the addresses are the ones of the files
whose hash is in the table above.

#### The export table of the v1-H

Fifteen functions, and the linker pragmas of `exports.h` write most of
them in several casings: four extra spellings for the short names and
eight for the long ones, the name of the function among them. The
ninety-one names are ninety-one different texts.

| the function | the address | the ordinals of its names | the number of names |
|---|---|---|---|
| `addFile` | `0x182e0` | 1, 14, 16, 54, 56 | 5 |
| `addScript` | `0x18620` | 2, 15, 17, 55, 57 | 5 |
| `ahkassign` | `0x17bc0` | 3, 18, 35, 58, 75 | 5 |
| `ahkExec` | `0x18950` | 4, 19, 36, 59, 76 | 5 |
| `ahkExecuteLine` | `0x17d30` | 5, 20, 21, 37, 38, 60, 61, 77, 78 | 9 |
| `ahkFindFunc` | `0x177f0` | 6, 22, 24, 39, 41, 62, 64, 79, 81 | 9 |
| `ahkFindLabel` | `0x17820` | 7, 23, 25, 40, 42, 63, 65, 80, 82 | 9 |
| `ahkFunction` | `0x18c90` | 8, 26, 43, 66, 83 | 5 |
| `ahkgetvar` | `0x17890` | 9, 27, 28, 44, 45, 67, 68, 84, 85 | 9 |
| `ahkIsUnicode` | `0x176d0` | 10, 29, 30, 46, 47, 69, 70, 86, 87 | 9 |
| `ahkLabel` | `0x17dc0` | 11, 31, 48, 71, 88 | 5 |
| `ahkPause` | `0x176e0` | 12, 32, 49, 72, 89 | 5 |
| `ahkPostFunction` | `0x17e80` | 13, 33, 34, 50, 51, 73, 74, 90, 91 | 9 |
| `MinHookDisable` | `0x3aa40` | 52 | 1 |
| `MinHookEnable` | `0x3a830` | 53 | 1 |

The casings of one function are the same text in different cases, and
the table of every name with its ordinal is
`THE_FUNCTIONS_OF_THE_H1` of `crates/ahk-dll/src/contract.rs`:
`AHKGETVAR`, `AhkGetVar`, `AhkGetvar`, `AhkgetVar`, `Ahkgetvar`,
`ahkGetVar`, `ahkGetvar`, `ahkgetVar` and `ahkgetvar` are the nine names
of the address `0x17890`.

**What the exe does not carry.** The binary measured is an exe, and the
`#ifdef _USRDLL` block of `exports.h` is not in it: no `ahkdll`, no
`ahktextdll`, no `ahkReady`, no `ahkReload`, no `ahkTerminate` and no
COM. `ahkIsUnicode` **is** there, because its definition in
`exports.cpp` is outside the guard. The dll of the release
(`ahkdll-v1-release/x64w/AutoHotkey.dll`, 126 names) adds thirty-five
names to the ninety-one, and this is the difference, with the ordinals
of that dll:

| the function | the address in the dll | the ordinals of its names |
|---|---|---|
| `ahkdll` | `0xf250` | 4, 24, 47, 80, 103 |
| `ahktextdll` | `0xf320` | 18, 44, 45, 67, 68, 100, 101, 123, 124 |
| `ahkReady` | `0xf4a0` | 15, 41, 64, 97, 120, and `com_ahkReady` at 125 |
| `ahkReload` | `0xf460` | 16, 42, 65, 98, 121 |
| `ahkTerminate` | `0xedf0` | 17, 43, 66, 99, 122 |
| `com_ahkTerminate` | `0x11790` | 126 |
| `DllCanUnloadNow` | `0x111a0` | 69 |
| `DllGetClassObject` | `0x111c0` | 70 |
| `DllRegisterServer` | `0x113a0` | 71 |
| `DllUnregisterServer` | `0x115b0` | 72 |

`com_ahkReady` is at the address of `ahkReady`: the linker folded the
wrapper into the function it calls.

#### The export table of the v2-H

Seventeen names, one address each. **Every function takes the id of the
thread last** (`DWORD aThreadID = 0`): the id 0 addresses the thread of
the process that loaded the library, and an id that names no thread of
the table `g_ahkThreads` answers what the export answers when there is
nothing.

| the ordinal | the name | the address | the section |
|---|---|---|---|
| 1 | `MinHookDisable` | `0x63b80` | `.text` |
| 2 | `MinHookEnable` | `0x63c50` | `.text` |
| 3 | `NewThread` | `0x3a3d0` | `.text` |
| 4 | `addScript` | `0x3a570` | `.text` |
| 5 | `ahkExec` | `0x3b350` | `.text` |
| 6 | `ahkExecuteLine` | `0x3c600` | `.text` |
| 7 | `ahkFindFunc` | `0x3c850` | `.text` |
| 8 | `ahkFindLabel` | `0x3c9e0` | `.text` |
| 9 | `ahkFunction` | `0x3cc10` | `.text` |
| 10 | `ahkLabel` | `0x3d250` | `.text` |
| 11 | `ahkPause` | `0x3d470` | `.text` |
| 12 | `ahkPostFunction` | `0x3d800` | `.text` |
| 13 | `ahkReady` | `0x3dde0` | `.text` |
| 14 | `ahkassign` | `0x3df10` | `.text` |
| 15 | `ahkgetvar` | `0x3e1b0` | `.text` |
| 16 | `g_FirstThreadID` | `0x166738` | `.data` (a datum) |
| 17 | `g_ThreadExitApp` | `0x15f0e0` | `.data` (a datum) |

**The revision of the v2-H matters.** The measured binary is built from
an **older** revision of the fork than the sources under
`target/ahkh-src/v2`: the binary exports `ahkgetvar` and `ahkassign` in
the lower case, `ahkPause` takes a text (`LPTSTR aChangeTo, DWORD
aThreadID`), and the two data symbols are there; the newer sources
declare `ahkGetVar`, `ahkAssign`, `ahkPause(int aNewState, DWORD
aThreadID)`, the whole `IAhkApi` class and `ahkGetApi`, and have no
`g_ThreadExitApp`. The tables here follow **the binary**. The release of
the v2-H (`ahkdll-v2-release/x64w/AutoHotkey.dll` and `.exe`,
`2.0-beta3-H002`) exports the same seventeen names.

#### The COM classes and the GUIDs

| the fork | the ProgID | the GUID | where it was read |
|---|---|---|---|
| v1-H | `AutoHotkey.Script` (version-independent), `AutoHotkey.Script.1` | `{C00BCC8C-5A04-4392-870F-20AAE1B926B2}` | `ComServer.idl` (coclass `CoCOMServer`), `dllmain.cpp` (`g_szVerIndProgID`, `g_szProgID`); the sixteen bytes are in the `.rdata` and in the typelib of the release dll |
| v1-H | `AutoHotkey.Script.X64`, `AutoHotkey.Script.X64.1` | `{38D00012-DC83-4E17-9BAD-D9DD97902580}` | `ComServer.idl` (coclass `CoCOMServerOptional`, under `_WIN64`), `dllmain.cpp` |
| v1-H | `AutoHotkey.Script.UNICODE` (a build of 32 bits) | `{C58DCD96-1D6F-4F85-B555-02B7F21F5CAF}` | `ComServer.idl`; **not** in the binaries measured, which are of sixty-four bits |
| v1-H | `AutoHotkey.Script.ANSI` (a build of 32 bits) | `{974318D9-A5B2-4FE5-8AC4-33A0C9EBB8B5}` | `ComServer.idl`; out of the tree, which is Unicode |
| v1-H | the interface `ICOMServer` | `{04FFE41B-8FE9-4479-990A-B186EC73F49C}` | `ComServer.idl`; in the `.rdata` and the typelib of the release dll |
| v1-H | the library `AutoHotkey`, version 1.0 | `{A9863C65-8CD4-4069-893D-3B5A3DDFAE88}` | `ComServer.idl` |
| v2-H | `AutoHotkey2.Application` | `{1EB0A161-FE26-4C22-A15D-1B6C6F2677B9}` | `AutoHotkey2.idl` and `COMServer.rgs` of the revision the measured binary is built from; **the sixteen bytes are in the `.rdata` and in the `.rsrc` of the measured binary**, with the ASCII of the ProgID in the `.rsrc` |
| v2-H | the interface `ICOMServer` | `{FAB77E75-3E21-4171-A9E2-131179CEEF56}` | `AutoHotkey2.idl`; in the measured binary |
| v2-H | the library `AutoHotkey2`, version 1.0 | `{69E031FA-BB62-4F00-985F-400DE4A373C0}` | `AutoHotkey2.idl`; in the measured binary |
| v2-H (the newer sources) | `AutoHotkey2.Script` | `{934B0E6A-9B50-4248-884B-BE5A9BC66B39}` | `ahklib.idl` and `COMServer.cpp` under `target/ahkh-src/v2`; **not** in the measured binary |
| v2-H (the newer sources) | `IAutoHotkeyLib` | `{27151110-4186-487A-AFC8-EB5A0D8F684A}` | `ahklib.idl` |
| v2-H (the newer sources) | the library `ComLib` | `{BF08F948-5CFB-490D-9750-8C23E08183E0}` | `ahklib.idl` |

**What the binaries of the round carry.** The measured v1-H exe carries
**no COM at all**: no GUID of the four, and no ProgID string. The COM
server of the v1-H is an `InprocServer32` — it lives in the **dll**,
which is why only the dll exports `DllRegisterServer` and the other
three, and why the Mini dll has none of them. The measured v2-H exe
carries the three GUIDs of `AutoHotkey2.idl` and the ProgID: its server
is a `LocalServer32`, the exe itself, registered by the ATL registry
resource of `AutoHotkey2.rc` and not by an export. The release dll and
exe of the v2-H carry **no COM at all** (no `DllGetClassObject`, no
`DllInstall`, no GUID), although the version resource says
`OLESelfRegister`.

#### The contract of the C ABI

The signatures are the ones of `exports.h` of each fork; the exports of
the v1-H are `extern "C" __declspec(dllexport)` (cdecl), and the ones of
the v2-H are `extern "C" … __stdcall` in the newer sources and
`__declspec(dllexport)` in the revision measured — on x86-64 there is one
convention, and on thirty-two bits the two are not the same ABI.

**The v1-H: one script per loaded instance.**

| the export | the signature | what it answers |
|---|---|---|
| `ahkdll` (dll) | `UINT_PTR ahkdll(LPTSTR fileName, LPTSTR argv, LPTSTR args)` | starts a script of a file in a thread of its own; the handle of the thread, cut to thirty-two bits; 0 when the strings cannot be set |
| `ahktextdll` (dll) | `UINT_PTR ahktextdll(LPTSTR fileName, LPTSTR argv, LPTSTR args)` | the same over a text |
| `addFile` | `UINT_PTR addFile(LPTSTR fileName, int waitexecute = 0)` | 0 when the script is not ready or the file does not load; else the first line of what was added. `waitexecute` 1 runs the lines and waits, 2 posts them, 0 runs the static-init lines alone |
| `addScript` | `UINT_PTR addScript(LPTSTR script, int waitexecute = 0)` | the same over a text |
| `ahkExec` | `int ahkExec(LPTSTR script)` | 0 when the script is not ready or the text does not load; **1** (`OK` of the `ResultType` of the fork, where `FAIL` is 0) when the lines ran |
| `ahkFunction` | `LPTSTR ahkFunction(LPTSTR func, LPTSTR param1 … param10)` | NULL when the script is not ready; the empty text when the function is not there or the parameters are too few; else the text of what it answered. Ten parameters at most, and the first empty one ends the list |
| `ahkPostFunction` | `int ahkPostFunction(LPTSTR func, LPTSTR param1 … param10)` | −1 when the script is not ready, the function is not there or the parameters are too few; 0 once the call was made — a built-in function is called under a critical section, a function of the script is posted |
| `ahkExecuteLine` | `UINT_PTR ahkExecuteLine(UINT_PTR line, unsigned int aMode, unsigned int wait)` | 0 when the script is not ready; the first line of the script when `line` is NULL; else the line after the one given, a whole block skipped when the next line opens one. `aMode` asks for the execution, `wait` sends instead of posting |
| `ahkLabel` | `int ahkLabel(LPTSTR aLabelName, unsigned int nowait = 0)` | 0 when the script is not ready or the label is not there; 1 once the label was sent to (`nowait` 0) or posted for the main window |
| `ahkPause` | `int ahkPause(LPTSTR aChangeTo)` | 0 when the script is not ready; else the state after the call: the pointer 1 or 0 pauses or resumes, the empty text only reads the state, the text `1` or `On` pauses and any other text resumes |
| `ahkgetvar` | `LPTSTR ahkgetvar(LPTSTR name, unsigned int getVar = 0)` | NULL when the script is not ready; the empty text when the name is not a variable, when a built-in variable is asked for by address, or when the variable has no contents; with `getVar` not zero the decimal text of the **address of the `Var`**; else the contents as text. The main thread is suspended while another thread reads |
| `ahkassign` | `int ahkassign(LPTSTR name, LPTSTR value)` | −1 when the script is not ready, when the name is not a variable or when the variable is read-only; 0 when the value was written |
| `ahkFindFunc` | `UINT_PTR ahkFindFunc(LPTSTR funcname)` | 0 when the script is not ready or the function is not there; else the address of the `Func` |
| `ahkFindLabel` | `UINT_PTR ahkFindLabel(LPTSTR aLabelName)` | 0 when the script is not ready or the label is not there; else the address of the `Label` |
| `ahkReady` (dll) | `int ahkReady()` | 1 when the script is ready to execute, when it is reloading or when it is loading; 0 otherwise |
| `ahkReload` (dll) | `int ahkReload(int timeout = 0)` | ends the script and starts it again in a new thread; 0 |
| `ahkTerminate` (dll) | `BOOL ahkTerminate(int timeout = 0)` | asks the script to end and waits for the thread (0 waits for ever, a negative value is a time in milliseconds), destroys the script and kills the thread when it does not end; 0 |
| `ahkIsUnicode` | `int ahkIsUnicode()` | **1** in a build of Unicode, 0 in a build of ANSI. The tree is Unicode: the contract is `AhkIsUnicode` = 1 |
| `MinHookEnable` | `PHOOK_ENTRY MinHookEnable(LPVOID pTarget, LPVOID pDetour, LPVOID *ppOriginal = NULL)` | puts a detour of the MinHook library of the fork on a function of a process |
| `MinHookDisable` | `BOOL MinHookDisable(PHOOK_ENTRY pHook)` | takes it off |
| `DllCanUnloadNow` (dll) | `STDAPI DllCanUnloadNow()` | `S_OK` when no component is alive and no server is locked, `S_FALSE` otherwise |
| `DllGetClassObject` (dll) | `STDAPI DllGetClassObject(const CLSID& clsid, const IID& iid, void** ppv)` | the class factory; `CLASS_E_CLASSNOTAVAILABLE` for a class that is not one of the two |
| `DllRegisterServer` (dll) | `STDAPI DllRegisterServer()` | writes the keys of the two classes and registers the typelib |
| `DllUnregisterServer` (dll) | `STDAPI DllUnregisterServer()` | takes them away |

**The v2-H: one process, many threads, addressed by id.** Every export
takes `DWORD aThreadID` last. The fork switches the thread-local storage
of the caller to the one of the addressed thread for the length of the
call (`g_ahkThreads[i][5]` is the id and `[6]` the storage), and it
suspends the addressed thread while another thread reads or writes a
variable.

| the export | the signature | what it answers |
|---|---|---|
| `NewThread` | `unsigned int NewThread(LPCTSTR aScript, LPCTSTR aCmdLine = _T(""), LPCTSTR aTitle = _T("AutoHotkey"))` | starts a script in a thread of its own; the id of the thread, 0 when it did not start. It waits up to a second for the event `ahk<id>` of the new thread |
| `addScript` | `UINT_PTR addScript(LPTSTR script, int waitexecute = 0, DWORD aThreadID = 0)` | 0 when the addressed script is not ready or the text does not load; else the first line of what was added |
| `ahkExec` | `int ahkExec(LPTSTR script, DWORD aThreadID = 0)` | 0 when the addressed script is not ready or the text does not load; 1 (`OK`) when the lines ran |
| `ahkFunction` | `LPTSTR ahkFunction(LPTSTR func, LPTSTR param1 … param10, DWORD aThreadID = 0)` | NULL when the addressed script is not ready; the empty text when the function is not there or the parameters are too few; else the text of what it answered. **The fork writes through a null pointer when the id names no thread** (`exports.cpp`, `if (!curr_teb) { curr_teb->ThreadLocalStoragePointer = tls; … }`): the tree must not |
| `ahkPostFunction` | `int ahkPostFunction(LPTSTR func, LPTSTR param1 … param10, DWORD aThreadID = 0)` | −1 when the thread is unknown, the script is not ready, the function is not there or the parameters are too few; 0 once the call was posted. The same null pointer for an unknown thread |
| `ahkExecuteLine` | `UINT_PTR ahkExecuteLine(UINT_PTR line, unsigned int aMode, unsigned int wait, DWORD aThreadID = 0)` | 0 when the thread is unknown or the script is not ready; the first line of the script when `line` is NULL; else the line after the one given, a whole block skipped when the next line opens one |
| `ahkLabel` | `int ahkLabel(LPTSTR aLabelName, unsigned int nowait = 0, DWORD aThreadID = 0)` | 0 when the thread is unknown, the script is not ready or the label is not there; 1 once the label was sent to or posted for the window of the addressed thread |
| `ahkPause` | `int ahkPause(LPTSTR aChangeTo, DWORD aThreadID = 0)` | 0 when the thread is unknown or the script is not ready; else the state after the call: the pointer 1, the text `1` or the text `On` pauses, and **any other text — the empty one included — resumes**. It has no mode that only reads the state, which the v1-H has |
| `ahkgetvar` | `LPTSTR ahkgetvar(LPTSTR name, unsigned int getVar = 0, DWORD aThreadID = 0)` | the empty text when the thread is unknown; NULL when the script is not ready; with `getVar` not zero the decimal text of the address of the `Var` (the empty text for a virtual variable); else the contents as text, the empty text when the variable has none |
| `ahkassign` | `int ahkassign(LPTSTR name, LPTSTR value, DWORD aThreadID = 0)` | −1 when the thread is unknown, the script is not ready or the variable is not there; 0 when the value was written |
| `ahkFindFunc` | `UINT_PTR ahkFindFunc(LPTSTR funcname, DWORD aThreadID = 0)` | 0 when the thread is unknown, the script is not ready or the function is not there; else the address of the `Func` |
| `ahkFindLabel` | `UINT_PTR ahkFindLabel(LPTSTR aLabelName, DWORD aThreadID = 0)` | 0 when the thread is unknown, the script is not ready or the label is not there; else the address of the `Label` |
| `ahkReady` | `int ahkReady(DWORD aThreadID = 0)` | 1 when the addressed script is ready to execute; 0 when the id names no thread or the script is not ready |
| `g_FirstThreadID` | `extern DWORD g_FirstThreadID` | a datum: the id of the thread that loaded the library, 0 until it is set. `A_MainThreadID` reads it |
| `g_ThreadExitApp` | `extern FARPROC g_ThreadExitApp` | a datum: the address of `ThreadExitApp`. The `NewThread.ahk` of the fork queues it as an APC to end a thread of a script |
| `MinHookEnable`, `MinHookDisable` | as the v1-H | as the v1-H |

**The Mini build.** `A_IsMini` is a built-in variable of the **v1-H**
only (`script.cpp`: `A_(IsMini)`; `script2.cpp`: `BIV_IsMini` writes `1`
under `MINIDLL` and `0` otherwise). The Mini dll of the release
(`ahkdll-v1-release/x64w/AutoHotkeyMini.dll`) has **120 names**: the 126
of the dll minus the six of the COM server (`DllCanUnloadNow`,
`DllGetClassObject`, `DllRegisterServer`, `DllUnregisterServer`,
`com_ahkReady`, `com_ahkTerminate`) — the Mini build drops no export of
the C ABI. The guards of `MINIDLL` in `script.cpp` and `application.cpp`
leave out the tray icon, the menus, the hotkeys and hotstrings, the hooks
and the GUI, and with them the variables of those areas
(`A_ThisHotkey`, `A_PriorHotkey`, `A_EndChar`, `A_IsSuspended`,
`A_IconFile`, `A_IconHidden`, `A_IconNumber`, `A_ThisMenu`,
`A_ThisMenuItem`, `A_ThisMenuItemPos`, `A_Gui`, `A_GuiControl`,
`A_GuiControlEvent`, `A_DefaultGui`, `A_ScreenDPI`,
`A_TimeSincePriorHotkey`, `A_TimeSinceThisHotkey`). *The exact list of
the commands and functions the Mini build drops is not measured: it
needs a probe against the Mini dll, which this round may not run.*

#### What the crate `ahk-dll` answers, and what is pending

**Round two (the exports over an instance).** The crate depends on `ahk` and
answers the C ABI of the two forks over an **instance of a script** it runs
itself: a script (a text or a file) on a real thread of the machine, with a
runtime and a desktop of its own that is sealed — it reads the file of the
script and refuses every other call of the machine with the reason, so nothing
of an instance appears on a desktop. The exports act on the **last instance
started** (measured: a second `ahkdll` starts another instance and the exports
act on it).

The build has two shapes, because the two forks name the same exports with
two signatures and one library cannot carry both: **the default build is the
shape of the v1-H** (no id of a thread) and **the feature `v2-shape` is the
shape of the v2-H** (the id of the thread last). Read out of the built library
with the crate's own probe: **101 names** in the shape of the v1 and **13** in
the shape of the v2.

| the export (v1 shape; the casings of `exports.h` come with it) | what it answers |
|---|---|
| `ahkIsUnicode` | `1` |
| `ahkReady` | `1` when the instance is ready, else `0` |
| `ahkdll`, `ahktextdll` | the handle of the thread; `0` and the reason when the script does not load (the release hangs) |
| `ahkgetvar` | the contents; the empty text for a name that is not a variable and for a variable with no value; the value of a built-in; **NULL** with no instance |
| `ahkassign` | `0` when written; `-1` for a built-in; `-1` and the reason for a name that is not a variable; `-1` with no instance |
| `ahkFunction` | the text of the answer (`1\|2`, `1//`, `1//3`); the empty text for a function that is not there; the empty text and the reason for a function of more than ten parameters (the release hangs); **NULL** with no instance |
| `ahkPostFunction` | `0` once posted (the instance ran it); `-1` for a function that is not there |
| `ahkExec` | `1` when the lines ran; `0` and the reason when the text does not load (the release hangs) |
| `addScript`, `addFile` | the handle of the first line added; `0` and the reason when it does not load (the release hangs) |
| `ahkExecuteLine` | the handle of the first line for `0`, of the next line after one given; `0` and the reason for a number that is not a handle of a line (the release dies) |
| `ahkLabel` | `1` when the label is there (now or posted), `0` when not |
| `ahkPause` | the state after the call (the pointer 1 or 0 pauses or resumes, the empty text only reads) |
| `ahkReload`, `ahkTerminate` | `0`; the instance runs its script again or ends (a bounded wait) |
| `ahkLastReason` | the reason of the last refusal — **the one name that is not a name of the fork** |

The shape of the v2 exports the same names with `thread_id: u32` last, plus
`NewThread(script, command_line, title) -> u32`.

**The table of threads.** The ids count from 1 and `NewThread` answers the id
(`0` when the script does not load, measured); **id 0** addresses the first
instance; an id that names no thread and a thread that ended answer **the
same** (measured): `ahkReady` 0, `ahkgetvar` the empty text, `ahkassign` -1,
`ahkExec` 0, `ahkLabel` 0, `ahkPause` 0, `addScript` 0, `ahkExecuteLine` 0 —
and `ahkFunction` and `ahkPostFunction` fault in the caller of the release,
which the crate refuses with the reason. With no thread in the table at all,
**every** export of the release faults (`0xC0000005`); the crate answers the
"nothing" answers with the reason.

**What is carried in round three (H8 complete)**, and what stays out by
architectural rule in `crates/ahk-dll/src/contract.rs`:

- **carried — COM server** (`crates/ahk-dll/src/com.rs`): `DllCanUnloadNow`,
  `DllGetClassObject`, `DllRegisterServer`, `DllUnregisterServer`,
  `com_ahkReady`, `com_ahkTerminate`, vtable-backed `IClassFactory` and
  `IDispatch`/`ICOMServer` for all five Unicode CLSIDs (`AutoHotkey.Script`,
  `AutoHotkey.Script.X64`, `AutoHotkey.Script.UNICODE`,
  `AutoHotkey2.Application`, `AutoHotkey2.Script`), omitted under `--features mini`;
- **carried — the two data exports of the v2-H** (`g_FirstThreadID`,
  `g_ThreadExitApp`) under `--features v2-shape`;
- **carried — ordinal-pinned `.def` exports** (`crates/ahk-dll/build.rs`) and
  the **`mini` feature** (`A_IsMini = 1`, matching `AutoHotkeyMini.dll`);
- **excluded by rule — MinHook exports**: the tree does not patch the code of
  another process, and the MinHook of the fork stays out under the clean-room rule;
- **excluded by rule — `ahkFindFunc` / `ahkFindLabel` / `getVar` raw C++ pointers**:
  replaced by opaque handles per decision D2;
- **excluded by rule — `AutoHotkey.Script.ANSI`**: the tree is Unicode only.

**The limits of an instance, measured**: it cannot do I/O (the desktop is
sealed); the shape of the v2 cannot pause, post or assign on a live thread
(the release faults or hangs there), so those three exports are refusals; a
read or a write goes through the queue of the instance and waits at most
five seconds; and a script of the v2 has to ask to stay alive.

#### The risks of this round

1. **The binaries move.** They were rebuilt once during the measurement.
   The contract is names and ordinals, and the test pins them to the
   files; a rebuild that changes an ordinal fails the test, which is the
   point.
2. **The v2-H has two revisions in play.** The measured binary is the
   older one; the sources under `target/ahkh-src/v2` are the newer one,
   with other names (`ahkGetVar`, `ahkAssign`, `ahkGetApi`) and another
   COM class (`AutoHotkey2.Script`). A contract written against the
   newer sources does not describe the binary the tree is measured
   against, and a client of the newer revision binds other symbols.
3. **The v2-H's COM is a `LocalServer32`** — the exe is the server — and
   the release of the v2-H carries no COM at all. Which of the two a
   client meets depends on the build, and the ProgID of the newer
   revision is another one.
4. **The fork dereferences a null pointer** in `ahkFunction` and
   `ahkPostFunction` of the v2-H when the id of the thread names no
   thread. The tree answers the reason instead (carried).
5. **`ahkgetvar` with `getVar` answers the address of a `Var` of the
   fork's C++**, and `ahkFindFunc`/`ahkFindLabel` answer addresses of its
   `Func` and `Label`. The tree answers opaque handles (D2), so a client
   that reads `mCharContents` out of such a pointer must be told the
   reason and not crash (carried: the two names are not exported, and
   `getVar` answers the empty text and the reason).
6. **Round one measured nothing by calling; round two does.** The
   behaviour of the exports was measured on the dll of the two releases
   (69 runs behind the launcher, 68 of them clean): the answer of an export
   for a script that is ready, the text `ahkFunction` answers for each type
   of result, what an id that names no thread answers and what a thread that
   ended answers. What is still read out of the sources alone is the exact
   list of names the Mini build drops.

---

---

← [AutoHotkey_H dialect overview](ahk-h-dialect.md)
