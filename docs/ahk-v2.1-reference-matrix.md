# The matrix of the v2.1 against the official binary

> **Historical baseline (`2.1-alpha.39`).** The measurements below preserve the
> empirical matrix run against `AutoHotkey64.exe 2.1-alpha.39`. Since then,
> `--dialect=v2.1` has been updated and audited against **`v2.1-alpha.40`**
> ([`docs/capabilities-v2.1.md`](capabilities-v2.1.md),
> [`docs/reports/v2-v21-parity-tracking.md`](reports/v2-v21-parity-tracking.md),
> `crates/ahk/reference/audit/v2.1.tsv`: 836/836 symbols audited, 0 bugs).

The tables of [ahk-v2.1-dialect.md](dialects/ahk-v2.1-dialect.md) were written from the
documentation and the source of the alpha branch, and from the answers of the
tree. This document is the same matrix measured against the **official binary**
of the v2.1, case by case, so the claim "carried" is a measurement and not a
reading.

## How it was measured

- **The reference**: `AutoHotkey64.exe` of **2.1-alpha.39**, the last alpha of
  <https://www.autohotkey.com/download/2.1/> (the zip of 2026-11-13, sha256
  `992a6c08879fc8d7ea49754ee30ddfd752bceebedbad1d82f07709261b0de00a`, the one
  the publisher writes). It answers `2.1-alpha.39` to `A_AhkVersion`.
- **The tree**: `target/release/ahk.exe`, the dialect `v2.1`.
- **The instrument**: `scripts/probe-v2.1-reference.py`, which reads the cases
  of `scripts/probe-v2.1.py` and runs each one on both sides.

Nothing of the run touches the desktop, and that is a part of the method:

- every `MsgBox` of a case becomes a `FileAppend` to the standard output, so no
  dialog is shown;
- an `OnError` handler stands in for the dialog of an error of the v2, and it
  writes the class and the message to the standard output;
- `#NoTrayIcon` keeps the tray out of the way;
- the cases that make a window -- a `Gui`, a `Menu`, an `Edit`, a `ListVars`,
  an `Error.Show` -- and the two `#Warn` cases, whose warning may be a dialog,
  are **not run**; `A_AhkVersion` is not compared, because the tree answers its
  own version.

**The column of the v2 is not in this document.** The reference is a v2.1
binary: in the compatibility mode of `#Requires AutoHotkey 2.0` it keeps the
syntax of the v2.1, so the v2 column of the instrument needs the real binary of
the v2.0.33, and that one is not on this machine.

## The result

Of the cases that were run, **97 answer the same** and **26 differ**. A
`LOADERR` is a refusal of the load, a `THROW` is the class and the message of an
error that the `OnError` handler caught, and a `FAIL` is the refusal of the tree.

**Twenty of the 26 differ in the label of the instrument alone.** The tree
refuses these scripts at the load with the message of the reference, on the line
of the operator, and runs nothing: the report of the tree carries the message,
the line and the column, `steps` is empty and nothing is written to the output.
The instrument names a refusal that the reference writes on its standard error
`LOADERR` and a report of the tree that is not `ok` `FAIL`, so the two answers
are not the same text. They are the rows of the first table.

The family that was the largest group of the differences is carried: the
alpha.39 **refuses `is unset` and `= unset` at the load** -- "This operator's
right operand must not be unset." -- and so does the tree, for every operator,
for every spelling of the keyword, for a group around it, for the operand on the
left ("This operator's left operand must not be unset.") and for the compound
assignments. `crates/ahk/tests/v21_matrix.rs` pins it, row by row.

### The differences that are the label of the instrument alone

| The case | The answer of the reference | The answer of the tree |
|---|---|---|
| optional chain ?. (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| optional chain ?[ (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| optional chain ?( (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| postfix (x?) (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| x is unset (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| x is unset (has value) (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| x = unset (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| ObjCreateWithDataPtr (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| return unset (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| no-value return (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| arrow tail unset (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| compat mode return (v2.1) | `LOADERR This operator's right operand must not be unset.` | `FAIL This operator's right operand must not be unset.` |
| while + Until (v2.1) | `LOADERR Unexpected "Until"` | `FAIL Unexpected "Until"` |
| search without outputs (v2.1) | `LOADERR Too few parameters passed to function.` | `FAIL Too few parameters passed to function.` |
| reference of item (v2.1) | `LOADERR "&" requires a variable.` | `FAIL "&" requires a variable.` |
| Ptr subclass (v2.1) | `LOADERR Invalid base class.` | `FAIL Invalid base class.` |
| import in function (v2.1) | `LOADERR Module not found` | `FAIL Module not found` |
| #Import (v2.1) | `LOADERR Module not found` | `FAIL Module not found` |
| #Import Export keyword (v2.1) | `LOADERR Module not found` | `FAIL Module not found` |
| #Import file:mod (v2.1) | `LOADERR Module not found` | `FAIL Module not found` |

### The differences that are left

| The case | The answer of the reference | The answer of the tree |
|---|---|---|
| implicit AHK module (v2.1) | `LOADERR Warning: This global variable appears to never be assigned a value.` | `hi4` |
| Struct.Array and Int32[] (v2.1) | `THROW Error: Too few parameters passed to function.` | `THROW PropertyError: This value of type "Integer" has no property named "__Value".` |
| array as pointer (v2.1) | `THROW PropertyError: This value of type "Class" has no property named "__Value".` | `THROW PropertyError: This value of type "Integer" has no property named "__Value".` |
| CallbackCreate Void answer (v2.1) | `THROW ValueError: Invalid callback function.` | `0` |
| callback type array (v2.1) | `THROW ValueError: Parameter #3 of CallbackCreate is invalid.` | `1` |
| #Requires v2.1 (v2.1) | `LOADERR This script requires AutoHotkey v2.1.` | `met` |

The rows `implicit AHK module`, `Struct.Array and Int32[]`, `array as
pointer` and `#Requires v2.1` stay as they are: each one was put to the owner
with its options and the answer that came back (by timeout, and the owner may
change it) was to leave it. The two rows of `CallbackCreate` are an artifact
of the headless build.

**`#Requires v2.1`, measured on all the sides.** The reference refuses it
because the alpha.39 is a pre-release -- `This script requires AutoHotkey
v2.1.` and `Current interpreter: AutoHotkey v2.1-alpha.39 64-bit` -- and the
tree answers `A_AhkVersion` 2.1.0, so the directive is met. Everything above
the version of the tree is already refused the way the reference refuses it:
`#Requires AutoHotkey v2.2` and `#Requires AutoHotkey v3.0` answer `This
script requires AutoHotkey v2.2.` and `This script requires AutoHotkey v3.0.`
with the line of the interpreter under them, and `#Requires AutoHotkey v2.1`
in the dialect of the v2 is refused by the tree as the v2.0.33 refuses it.

A script that names a pre-release is met by the tree and by the alpha.39 --
`#Requires AutoHotkey v2.1-alpha.39`, `v2.1-alpha` and `v2.1-alpha.1` load in
both, and the v2.0.33 refuses them -- and the ordering of the pre-releases
holds on both sides: `v2.1-alpha.40` is refused by the alpha.39 (it is older)
and met by the tree (2.1.0), `v2.2-alpha.1` is refused by both, and
`v2.0-alpha.1` is met by both.

Four rows that were in this table are carried now: `HotIf previous`,
`shortcut key modifiers`, `unset native argument` and
`blank-unset v2.0 translation`. The measurements that carried them are in the
section that follows.

## What the tree carries, and the test that pins it

Every row of the 54 that the earlier measurement found different is either in
the table above or in this one. The test file is
`crates/ahk/tests/v21_matrix.rs` unless the row names another one, and every
expectation was measured on the binary of the alpha.39 and on the tree.

| The rows of the matrix | The test that pins them |
|---|---|
| the twelve rows whose script carries `is unset` or `= unset`: optional chain `?.`, optional chain `?[`, optional chain `?(`, postfix `(x?)`, `x is unset`, `x is unset (has value)`, `x = unset`, `ObjCreateWithDataPtr`, `return unset`, `no-value return`, `arrow tail unset`, `compat mode return` | `the_unset_operand_of_an_operator_is_refused_at_the_load`, `the_refusal_of_the_unset_operand_names_the_line_of_the_operator`, `every_operator_refuses_the_unset_on_its_right`, `the_unset_on_the_left_is_refused_with_the_words_of_the_left`, `an_operator_of_one_operand_and_a_compound_assignment_refuse_the_unset` |
| object literal unset prop, chain does not cross () | `an_object_literal_leaves_out_a_property_whose_value_is_unset` |
| v2.1 mode of a return, #Requires in a function | `a_function_that_answers_no_value_answers_the_blank_text` |
| blank-unset delete, blank-unset Pop, blank-unset RemoveAt, blank-unset DeleteProp | `an_operation_that_answers_an_item_without_a_value_answers_the_blank_text` |
| blank-unset handle | `a_handle_that_is_not_there_answers_the_blank_text` |
| DllCall Void answer | `a_dll_call_that_answers_nothing_answers_the_blank_text` |
| Array.Get absent, Get answers unset | `the_get_of_an_array_refuses_an_index_that_is_not_there` |
| Map.Get absent | `the_get_of_a_map_refuses_a_key_that_is_not_there` |
| ??= on array item | `an_item_that_holds_no_value_is_refused_when_it_is_read` |
| bad item key | `the_key_of_an_array_item_that_is_not_a_number_is_an_index_error` |
| reference of item | `the_reference_of_an_item_is_refused_at_the_load` |
| Ptr subclass | `a_type_of_a_struct_is_not_a_base_class` |
| while + Until | `a_while_does_not_take_an_until` |
| search without outputs | `a_search_without_its_outputs_is_refused_at_the_load` |
| box __Value | `the_type_that_is_named_takes_the_article_of_its_first_letter` |
| typed descriptor | `a_typed_property_is_not_added_to_an_object_that_is_not_a_struct` |
| type specifier | `the_item_of_an_array_of_a_struct_is_the_number_it_holds` |
| Struct.Prototype.__New | `a_field_whose_type_is_a_struct_is_not_assigned` |
| struct prototype read-only | `the_prototype_of_a_struct_takes_a_property_the_script_adds` |
| Class(BaseClass) | `the_instance_of_a_class_made_from_a_base_has_no_name` |
| #Module directive, #Module, #Import, #Import Export keyword, #Import file:mod, import in function | `the_module_directives_are_known_to_the_v2_1_and_say_what_is_not_carried` (`crates/ahk/tests/language.rs`) |
| Module class | `a_module_value_and_its_aliases_answer_their_names_in_the_v2_1` (`crates/ahk/tests/language.rs`) |
| Clone typed properties | `cloning_an_object_with_typed_properties_throws_in_the_v2_1` (`crates/ahk/tests/language.rs`) |
| HotIf previous | `the_callback_of_a_hotif_takes_exactly_one_parameter`; `hotif_answers_the_previous_condition_in_the_v2_1` (`crates/ahk/tests/language.rs`) |
| shortcut key modifiers | `a_shortcut_whose_path_is_relative_is_made_in_the_working_directory`, `a_shortcut_whose_path_is_absolute_is_made_there` (`crates/ahk-box/tests/windows_shortcut.rs`) |
| unset native argument, blank-unset v2.0 translation | `the_value_of_a_call_that_answered_no_value_is_not_read`, `a_loop_reads_the_value_of_a_call_that_answered_no_value`; `an_unset_native_argument_is_not_read_in_the_v2_1` (`crates/ahk/tests/builtins.rs`); `a_return_of_unset_is_not_translated_in_the_v2_0_mode` (`crates/ahk/tests/language.rs`) |

The rows that are carried are 49 of the 54; the 5 that are not are the rows of
the table of the differences that are left, without `implicit AHK module`, which
the earlier measurement counted as the same and this one does not.

### The four rows that the measurement of the binary carried

- **`HotIf previous`**: the callback of a `HotIf` takes exactly one parameter.
  Measured on the alpha.39: a function that takes none answers
  `ValueError: Invalid callback function.`, one that takes one is taken, one
  that takes two is refused, `a?`, `a := 1`, `a*`, `a, b*` and `a, b := 2` are
  taken, a static method `C.M(a)` is refused while `C.M()` is taken, a closure
  `(a) => 1` is taken and `() => 1` is refused. The refusal depends on the
  arity on the same binary and in the same mode, so it is not an artifact of
  the headless build. The tree refuses the same functions with the same class
  and message; the answer of a `HotIf` that was taken is still the name of the
  previous condition. The rule is not of the v2.1 alone: measured on the
  binary of v2.0.33 and on the fork of the v2-H, `HotIf(F)` is refused for
  `F()` and for `F(a, b)` and taken for `F(a)`, `F(a, b := 2)` and
  `F(a, b*)`, so every dialect of the v2 family refuses them. `Hotkey`
  follows the same rule on the three binaries -- the tree refused a callback
  with a default and one with a variadic tail and took one that takes no
  parameter, and it does the opposite now -- and the action of a `Hotstring`
  is not asked to take a parameter at all (`Hotstring("::btw", F)` is taken
  for `F()` and for `F(a, b)`).
- **`shortcut key modifiers`**: `FileCreateShortcut` wrote nothing at all in
  the tree -- every call failed with
  `the shell refused to save the shortcut with the number -2147024809
  (0x80070057)`, even a call with no hotkey -- because the shell refuses a
  relative path for `IPersistFile::Save`. The tree joins the working directory
  to a relative path now, and an absolute path was never refused. The two
  tests of `crates/ahk-box/tests/windows_shortcut.rs` pin both.
- **`unset native argument`** and **`blank-unset v2.0 translation`**: the value
  of a call that answered `unset` is not a value. Measured on the alpha.39, it
  may be read by `IsSet` -- which answers zero --, by the `??` and the `??=`,
  which take the right side, and by the mark of the chain `?.`, which skips the
  access that follows it; every other use is the `UnsetError`
  "No value was returned.": an assignment, an item or a property of a literal,
  an argument of a function, of a method, of a built-in and of a native call, a
  `return`, a condition, a branch of a ternary, a default of a parameter and a
  `for`. The tolerance is the one of the call that the mechanism reads itself:
  `IsSet(G())` and `G() ?? 1` are the failure for a function `G` that answers
  the value of `F()`. A call that is a statement is not read at all. The
  compatibility mode of `#Requires AutoHotkey 2.0` does not translate
  `return unset` into the blank text -- `IsSet(F())` answers zero in both modes
  -- while a return of no value (a body that reaches its closing brace, a bare
  `return`) still answers the blank text in both modes. The rule is the same in
  the compiled path of a loop -- `Loop`, `while` and `for` -- where the tree
  reads the body of the loop through its own registers.

### What the measurement carried beside the rows

Two divergences that are not rows of the table were carried after the table
was measured, each one pinned by its own test:

- **`A_HotIf` holds the function of the condition.** Measured on the
  alpha.39: after `HotIf(F)`, `Type(A_HotIf)` is `Func`, `.Name` is the name
  of the function and reading it as a text is
  `TypeError: Expected a String but got a Func.`; `HotIf(F2)` answers the
  condition that was in force as the same `Func`, and the empty text when
  there was none; the refusal of a parameter that is not a condition is a
  `ValueError`, in the v2.1 and in the v2. The tree answered the text of the
  name. `crates/ahk/tests/hotif_value.rs` pins it.
- **A `Run` whose target names no program fails.** Measured on the binaries
  of v1.1.37.02, of v2.0.33 and of v2.1-alpha.39: `Run nothere arg1`,
  `Run nothere`, `Run nothere.exe arg1`,
  `Run C:\no such dir\app.exe arg1` and `Run Z:\no-such-program.exe arg1 arg2`
  all answer "Failed attempt to launch program or document:" with the action
  and the params between angle brackets. The tree fell back to `cmd /c`,
  which started a console and answered its pid; it now asks the shell only
  for a file that is there or for an address, and fails otherwise.
  `crates/ahk/tests/run_target.rs` and `crates/ahk-box/tests/windows_run_target.rs`
  pin it.

## The cases that answer the same

??= token (v2.1), ??= keeps a value (v2.1), ??= on array item (v2.1), ??= on present prop (v2.1), ??= on missing prop (v2.1), ?? expression left (v2.1), ?? chain left (v2.1), ?? prop left (implicit maybe) (v2.1), %name?% dynamic (v2.1), a.%b?% ?? c short-circuit (v2.1), chain does not cross () (v2.1), short-circuit operator (v2.1), chain write skipped (v2.1), chain write present (v2.1), final ? omits param (v2.1), Loop + Until (v2.1), for + Until (v2.1), !~= operator (v2.1), Throw as a function (v2.1), Props as a function (v2.1), Props as a method (v2.1), DefineProp and Enumerable: false (v2.1), #Module directive (v2.1), names beside the ks (v2.1), v2.1 mode of a return (v2.1), Type with no parameter (v2.1), required after optional (v2.1), Get answers unset (v2.1), function definition expression (v2.1), Struct.Ptr (v2.1), StructPack (v2.1), union block (v2.1), type specifier (v2.1), open structure (v2.1), Module class (v2.1), box __Value (v2.1), DefineProp pack (v2.1), array count by name (v2.1), array count expression (v2.1), HotIf previous (v2.1), DllCall without CDecl (v2.1), DllCall Void answer (v2.1), shortcut key modifiers (v2.1), TraySetIcon main window (v2.1), TraySetIcon window icon number (v2.1), regex callback replacement (v2.1), regex null replacement (v2.1), two ahk_id criteria (v2.1), data pointer functions (v2.1), NumGet class type (v2.1), MouseGetPos failure (v2.1), Clone typed properties (v2.1), struct prototype read-only (v2.1), typed descriptor (v2.1), unset native argument (v2.1), blank-unset delete (v2.1), virtual reference (v2.1), bad item key (v2.1), blank-unset handle (v2.1), blank-unset Pop (v2.1), blank-unset RemoveAt (v2.1), blank-unset DeleteProp (v2.1), blank-unset v2.0 translation (v2.1), Struct.Prototype.__New (v2.1), struct __new (v2.1), ahk_class case (v2.1), ahk_opt mode (v2.1), mandatory after optional (v2.1), function def expr (named) (v2.1), function def expr (anon) (v2.1), object literal unset prop (v2.1), array literal unset elem (v2.1), prop := unset then read (v2.1), map item := unset (v2.1), setter value unset (v2.1), IsSet(member expr) (v2.1), IsSet(chain) (v2.1), Type(x?) (v2.1), Type() omitted (v2.1), assign unset to var (v2.1), Map.Get absent (v2.1), Array.Get absent (v2.1), #Module (v2.1), struct definition (v2.1), Props function (v2.1), o.Props method (v2.1), PropRef class (v2.1), &prop (virtual ref) (v2.1), DefineProp function (v2.1), Class(BaseClass) (v2.1), ATan2 (v2.1), WinGetEnabled (v2.1), A_HotIf (v2.1), A_KeybdHookInstalled (v2.1), #Requires v2.0 in v2.1 (v2.1), #Requires in a function (v2.1), F(a?) is v2.0 (v2.1)

## The cases that were not run

Error.Show, Gui v2.1 members, Gui.FontHandle is the window font, GuiControl.SetCue banner, GuiControl.OnMessage handler, ASCII-only list Text, ASCII-only UseTab, Gui.OnMessage handler, Menu RTL and Wait, Edit Filename, Edit Filename function, bare #Warn, #Warn UTF8, ListVars unset, A_AhkVersion

## What this means for the document of the dialect

The table of "the mechanisms the tree carries" of `ahk-v2.1-dialect.md` was
written from the documentation and the source of the alpha and from the answers
of the tree. Against the binary of the alpha.39, 49 of the 54 rows that the
earlier measurement found different are now carried in behaviour, each one with
its test in the table above. The 5 that are left are not a reading of the alpha
that the binary does not confirm: they are work that is not done, and each one
has its measurement in the table of the differences that are left.

- **`Struct.Array and Int32[]`** and **`array as pointer`**: the reference
  answers `Too few parameters passed to function.` where the tree throws a
  `PropertyError` on an `Integer`, and it names a `Class` where the tree names an
  `Integer` -- the type `Int32[]` is a class in the reference and a number in the
  tree. Measured on the alpha.39, the expression `Int32[n]` is a `Class` --
  `Type` answers `Class` and `__Class` answers `Class`, it has no `Size` and no
  `Length`, its `Ptr` throws `Type mismatch.`, `a[1]` is a `Class` as well,
  `a[0]` and `Int32[0]` answer
  `ValueError: Parameter #1 of Struct.__Item is invalid.`, `a[1] := 7` answers
  `Error: Too few parameters passed to function.`, `a = Int32[3]` is one and
  `a is Int32[3]` is zero, `ObjGetDataSize(a)` is zero and `ObjGetDataPtr(a)`
  answers `UnsetError: No value was returned.` -- while the call `Int32[3]()`
  makes the instance, whose type name is `Int32[3]`, `Size` is 12, `Length` is
  3 and whose items are Integers, and a field `y : Int32[3]` holds instances of
  that name where the tree says `Structarray`. Carrying the two rows asks for
  the type of the alpha as an object of its own, which the tree does not have.
- **the two rows of `CallbackCreate`**: the reference refuses *every* type name
  in the headless build -- `Int`, `Int64`, `Str`, `Ptr`, `Float`, `Double`,
  `Short`, `Char`, `UChar`, `UShort`, `UInt`, `UInt64`, `int`, `INT`, `IntPtr`,
  `UPtr`, `Void`, `Int32`, `Float64`, `Int8`, `Int16`, `UInt32` and the class
  object `[Int32]` all answer `ValueError: Invalid callback function.` -- while
  a plain `CallbackCreate(F)` works and its callback is callable
  (`DllCall(p, "Int", 5)` answers 5). A rule that refuses `Int` is not a rule,
  so these two rows are an artifact of the build and are not carried.
- **`#Requires v2.1`**: the reference refuses it because the alpha.39 is a
  pre-release, and carrying the refusal would refuse every script of the v2.1 in
  the tree.

The four rows `HotIf previous`, `shortcut key modifiers`,
`unset native argument` and `blank-unset v2.0 translation` are carried; the
measurements that carried them are in the section above.

`implicit AHK module` is a difference that the earlier measurement did not have:
headless, the reference reads `AHK` as a global that was never assigned, and the
tree has its documented implicit module. It is left as it is.

The instrument names a refusal of the load `LOADERR` when the reference writes it
on its standard error, and `FAIL` when the report of the tree is not `ok`; so the
twenty rows that the tree carries are still counted as different. Making the two
names one is a change of `scripts/probe-v2.1-reference.py`.

The cases that were not run (the windows, the two `#Warn` and `A_AhkVersion`)
need a desktop that can be taken for a few seconds, or a way of answering the
dialogs that does not exist yet for the reference.