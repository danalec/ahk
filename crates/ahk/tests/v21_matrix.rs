//! The cases of `docs/ahk-v2.1-reference-matrix.md` that the tree carries.
//!
//! Every expectation of this file was measured on the official binary of
//! 2.1-alpha.39 (`AutoHotkey64.exe --headless`, `/ErrorStdOut`) and on the
//! tree, with the instrument of `scripts/probe-v2.1-reference.py`. The row of
//! the matrix that a test pins is named in the comment of the test.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop that does nothing.
#[derive(Debug, Default)]
struct Fake;

impl Desktop for Fake {}
impl Pictures for Fake {}
impl Network for Fake {}
impl Sound for Fake {}
impl Machine for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {}
impl Clipboard for Fake {}
impl Timers for Fake {}
impl Hotkeys for Fake {}
impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Screen for Fake {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".into())
    }
}

impl Windows for Fake {}
impl WindowsRead for Fake {}
impl WindowsChange for Fake {}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}

impl Native for Fake {
    /// A call that answers the zero of its type: the answer of the call is
    /// not the matter of the row, the answer of the `Void` type is.
    fn call_native(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        Ok(ahk::dll::NativeResult {
            kind: call.returns,
            value: ahk::dll::NativeValue::Integer(0),
        })
    }
}
impl Com for Fake {}

/// The dialect of the matrix: the v2.1.
const V2_1: fn() -> &'static dyn ahk::dialect::Dialect = dialect::v2_1;

/// A script of the v2.1, and the report of it.
fn run(source: &str) -> Report {
    let dialect = V2_1();
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

/// The refusal of the load: the message and the line of it.
fn the_refusal(source: &str) -> (String, u32) {
    let error = ahk::parse_with(source, V2_1()).expect_err("the load is refused");
    (error.message, error.line)
}

/// The first line of the message of a refusal.
fn the_words(message: &str) -> &str {
    message.lines().next().unwrap_or_default()
}

/// The output of a script that ran.
fn the_output(source: &str) -> Vec<String> {
    let report = run(source);
    assert!(report.ok, "{source}: {:?}", report.error);
    report.output
}

/// The output of a script run under v2.0.
fn the_v20_output(source: &str) -> Vec<String> {
    let dialect = dialect::v2();
    let statements = ahk::parse_with(source, dialect).expect("the script loads");
    let mut desktop = Fake;
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements);
    assert!(report.ok, "{source}: {:?}", report.error);
    report.output
}

// ---------------------------------------------------------------------------
// The `unset` operand of an operator: the largest family of the matrix.
// ---------------------------------------------------------------------------

/// The twelve rows of the matrix whose scripts carry `is unset` or `= unset`:
/// optional chain `?.`, optional chain `?[`, optional chain `?(`, postfix
/// `(x?)`, `x is unset`, `x is unset (has value)`, `x = unset`,
/// `ObjCreateWithDataPtr`, `return unset`, `no-value return`,
/// `arrow tail unset` and `compat mode return`.
#[test]
fn the_unset_operand_of_an_operator_is_refused_at_the_load() {
    for source in [
        "x := unset\nMsgBox (x?.a is unset)",
        "x := unset\nMsgBox (x?[1] is unset)",
        "F(a?) {\n    return a\n}\nMsgBox (F()?.z is unset)",
        "x := unset\nMsgBox ((x?) is unset)",
        "x := unset\nMsgBox (x is unset)",
        "x := 5\nMsgBox (x is unset)",
        "x := unset\nMsgBox (x = unset)",
        "n := Int32(42)\np := ObjCreateWithDataPtr(Int32, n.Ptr)\nMsgBox (ObjGetDataPtr(p) = n.Ptr) \",\" (ObjGetDataPtr({}) is unset)",
        "F() {\n    return unset\n}\nMsgBox (F() is unset)",
        "F() {\n}\nMsgBox (F() is unset)",
        "F() {\n}\nG() => F()\nMsgBox (G() is unset)",
        "#Requires AutoHotkey 2.0\nF(x) {\n    if x\n        return 5\n}\nMsgBox (F(0) is unset)",
    ] {
        let (message, _) = the_refusal(source);
        assert_eq!(
            the_words(&message),
            "This operator's right operand must not be unset.",
            "{source}"
        );
    }
}

/// The line of the refusal is the line of the operator.
#[test]
fn the_refusal_of_the_unset_operand_names_the_line_of_the_operator() {
    let (_, line) = the_refusal("x := unset\n\n\nMsgBox (x is unset)");
    assert_eq!(line, 4);
    // A function that is never called is refused all the same: the refusal
    // is one of the load.
    let (message, line) = the_refusal("F() {\n    return (1 is unset)\n}\nMsgBox \"ok\"");
    assert_eq!(
        the_words(&message),
        "This operator's right operand must not be unset."
    );
    assert_eq!(line, 2);
}

/// Every operator refuses the `unset` on its right, whatever its spelling.
#[test]
fn every_operator_refuses_the_unset_on_its_right() {
    for operator in [
        "is", "=", "==", "!=", "!==", "<", ">", "<=", ">=", "+", "-", "*", "/", "//", "**", "&",
        "|", "^", "<<", ">>", "~=", "!~=", ".",
    ] {
        let source = format!("x := 1\nMsgBox (x {operator} unset)");
        let (message, _) = the_refusal(&source);
        assert_eq!(
            the_words(&message),
            "This operator's right operand must not be unset.",
            "{operator}"
        );
        // The spelling of the keyword is not the matter either.
        for keyword in ["Unset", "UNSET"] {
            let source = format!("x := 1\nMsgBox (x {operator} {keyword})");
            let (message, _) = the_refusal(&source);
            assert_eq!(
                the_words(&message),
                "This operator's right operand must not be unset.",
                "{operator} {keyword}"
            );
        }
        // A group around the keyword is the keyword.
        let source = format!("x := 1\nMsgBox (x {operator} (unset))");
        let (message, _) = the_refusal(&source);
        assert_eq!(
            the_words(&message),
            "This operator's right operand must not be unset.",
            "{operator} (unset)"
        );
    }
}

/// The `unset` on the left of an operator has words of its own, and the
/// short-circuit operators name the left one for the operand on the right.
#[test]
fn the_unset_on_the_left_is_refused_with_the_words_of_the_left() {
    for operator in ["is", "=", "==", "<", "+", ".", "&&", "||"] {
        let source = format!("x := 1\nMsgBox (unset {operator} x)");
        let (message, _) = the_refusal(&source);
        assert_eq!(
            the_words(&message),
            "This operator's left operand must not be unset.",
            "{operator}"
        );
    }
    // The left operand is read before the right one.
    let (message, _) = the_refusal("MsgBox (unset is unset)");
    assert_eq!(
        the_words(&message),
        "This operator's left operand must not be unset."
    );
    // The `&&` and `||` name the left operand for `unset` on the right;
    // in alpha.40 `??` permits `unset` on both sides (`x ?? unset ?? 1`, `(x ?? unset)?`).
    for operator in ["&&", "||"] {
        let source = format!("x := 1\nMsgBox (x {operator} unset)");
        let (message, _) = the_refusal(&source);
        assert_eq!(
            the_words(&message),
            "This operator's left operand must not be unset.",
            "{operator}"
        );
    }
    assert_eq!(
        the_output("x := unset\nMsgBox (x ?? 1) \"|\" (x ?? unset ?? 2)"),
        vec!["1|2"]
    );
}

/// An operator that takes one operand refuses it the way the right one is
/// refused, and the compound assignments of an operator refuse it too.
#[test]
fn an_operator_of_one_operand_and_a_compound_assignment_refuse_the_unset() {
    for source in [
        "MsgBox (!unset)",
        "MsgBox (-unset)",
        "MsgBox (not unset)",
        "MsgBox (~unset)",
        "x := 1\nx += unset",
        "x := 1\nx -= unset",
        "x := \"a\"\nx .= unset",
    ] {
        let (message, _) = the_refusal(source);
        assert_eq!(
            the_words(&message),
            "This operator's right operand must not be unset.",
            "{source}"
        );
    }
}

/// The `unset` that is not the operand of an operator is read as before.
#[test]
fn the_unset_that_is_no_operand_is_read_as_before() {
    assert_eq!(the_output("x := 5\nx := unset\nMsgBox IsSet(x)"), vec!["0"]);
    assert_eq!(the_output("x := 1\nx ??= unset\nMsgBox IsSet(x)"), vec!["1"]);
    assert_eq!(the_output("a := [unset]\nMsgBox a.Length"), vec!["1"]);
    assert_eq!(the_output("MsgBox IsSet(unset)"), vec!["0"]);
    assert_eq!(the_output("MsgBox Type(unset)"), vec!["unset"]);
    assert_eq!(
        the_output("F() {\n    return unset\n}\nF()\nMsgBox \"done\""),
        vec!["done"]
    );
    assert_eq!(
        the_output("F(a := unset) {\n    return IsSet(a)\n}\nMsgBox F()"),
        vec!["0"]
    );
}

/// The v2.0.33 of the tree keeps the "Syntax error." of the `is` of the
/// absent value: the refusal of the alpha.39 is the v2.1's.
#[test]
fn the_v2_keeps_the_syntax_error_of_the_is_of_the_absent_value() {
    let error = ahk::parse("y := x is unset").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.");
}

// ---------------------------------------------------------------------------
// The object literal whose property holds no value.
// ---------------------------------------------------------------------------

/// `object literal unset prop` and `chain does not cross ()`: a property
/// whose value is `unset` is not made, so the count is one less and the read
/// of it is the `PropertyError` of a property that is not there.
#[test]
fn an_object_literal_leaves_out_a_property_whose_value_is_unset() {
    assert_eq!(
        the_output("o := {prop: unset}\nMsgBox ObjOwnPropCount(o) \"|\" HasProp(o, \"prop\")"),
        vec!["0|0"]
    );
    assert_eq!(
        the_output("o := {a: 1, prop: unset, b: 2}\nMsgBox ObjOwnPropCount(o)"),
        vec!["2"]
    );
    assert_eq!(
        the_output(concat!(
            "o := {prop: unset}\n",
            "try {\n",
            "    v := o.prop\n",
            "    MsgBox \"read ok\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["PropertyError|This value of type \"Object\" has no property named \"prop\"."]
    );
    // The chain that does not cross the group reads the property that is not
    // there.
    assert_eq!(
        the_output(concat!(
            "h := {Prop: unset}\n",
            "try {\n",
            "    v := (h?.Prop)?.Inner\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox Type(e)\n",
            "}\n",
        )),
        vec!["PropertyError"]
    );
}

// ---------------------------------------------------------------------------
// The blank answer of a function that answers no value.
// ---------------------------------------------------------------------------

/// `v2.1 mode of a return` and `#Requires in a function`: the v2.1 answers
/// the blank text of a body that reaches its closing brace, the way the
/// v2.0 mode does.
#[test]
fn a_function_that_answers_no_value_answers_the_blank_text() {
    for source in [
        "F() {\n}\nr := F()\nMsgBox IsSet(r) \"|\" Type(r) \"|\" r",
        "F() {\n    return\n}\nr := F()\nMsgBox IsSet(r) \"|\" Type(r) \"|\" r",
        "F() {\n}\nG() => F()\nr := G()\nMsgBox IsSet(r) \"|\" Type(r) \"|\" r",
        "F(x) {\n    if x\n        return 1\n}\nr := F(0)\nMsgBox IsSet(r) \"|\" Type(r) \"|\" r",
    ] {
        assert_eq!(the_output(source), vec!["1|String|"], "{source}");
    }
    // The blank is the empty text.
    assert_eq!(
        the_output("F() {\n}\nr := F()\nMsgBox (r = \"\") \"|\" StrLen(r)"),
        vec!["1|0"]
    );
    // The `#Requires` of a function leaves the blank answer of the rest of
    // the script.
    assert_eq!(
        the_output(concat!(
            "F() {\n",
            "    #Requires AutoHotkey 2.0\n",
            "}\n",
            "F()\n",
            "G(x) {\n",
            "    if x\n",
            "        return 5\n",
            "}\n",
            "MsgBox Type(G(0))\n",
        )),
        vec!["String"]
    );
}

// ---------------------------------------------------------------------------
// The operations that answer an item whose value is not there.
// ---------------------------------------------------------------------------

/// `blank-unset delete`, `blank-unset Pop`, `blank-unset RemoveAt` and
/// `blank-unset DeleteProp`: the answer of an item that holds no value is the
/// blank text, and not the absent value.
#[test]
fn an_operation_that_answers_an_item_without_a_value_answers_the_blank_text() {
    for (source, expected) in [
        (
            "a := [1, unset]\nb := a.Delete(2)\nMsgBox IsSet(b) \"|\" Type(b) \"|\" b \"|\" a.Length",
            "1|String||2",
        ),
        (
            "a := [unset]\nr := a.Pop()\nMsgBox IsSet(r) \"|\" Type(r) \"|\" r \"|\" a.Length",
            "1|String||0",
        ),
        (
            "a := [unset]\nr := a.RemoveAt(1)\nMsgBox IsSet(r) \"|\" Type(r) \"|\" r \"|\" a.Length",
            "1|String||0",
        ),
        (
            "o := {}\nr := o.DeleteProp(\"missing\")\nMsgBox IsSet(r) \"|\" Type(r) \"|\" r",
            "1|String|",
        ),
    ] {
        assert_eq!(the_output(source), vec![expected], "{source}");
    }
    // An item that holds a value answers it.
    assert_eq!(
        the_output("a := [1, 2]\nb := a.Delete(2)\nMsgBox IsSet(b) \"|\" Type(b) \"|\" b"),
        vec!["1|Integer|2"]
    );
}

/// `blank-unset handle`: the window that is not there answers the blank text.
#[test]
fn a_handle_that_is_not_there_answers_the_blank_text() {
    assert_eq!(
        the_output("r := GuiFromHwnd(999999)\nMsgBox IsSet(r) \"|\" Type(r) \"|\" r"),
        vec!["1|String|"]
    );
}

/// `DllCall Void answer`: a call that answers nothing answers the blank text.
#[test]
fn a_dll_call_that_answers_nothing_answers_the_blank_text() {
    assert_eq!(
        the_output(concat!(
            "z := DllCall(\"user32\\GetSystemMetrics\", \"Int\", 0, \"Void\")\n",
            "MsgBox IsSet(z) \"|\" Type(z) \"|\" z\n",
        )),
        vec!["1|String|"]
    );
}

// ---------------------------------------------------------------------------
// The item that is not there, and the item that holds no value.
// ---------------------------------------------------------------------------

/// `Get answers unset` and `Array.Get absent`: the index of an array that is
/// not there is an `IndexError`, whatever the key and whatever the default.
#[test]
fn the_get_of_an_array_refuses_an_index_that_is_not_there() {
    for source in [
        "a := [1, 2]\ntry {\n    v := a.Get(9)\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "a := [1, 2]\ntry {\n    v := a.Get(0)\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "a := [1, 2]\ntry {\n    v := a.Get(\"x\")\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "a := [1, 2]\ntry {\n    v := a.Get(9, 5)\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
    ] {
        assert_eq!(the_output(source), vec!["IndexError|Invalid index."], "{source}");
    }
    // The index that is there answers the item.
    assert_eq!(the_output("a := [1, 2]\nMsgBox a.Get(1)"), vec!["1"]);
}

/// `Map.Get absent`: the key that is not there is an `UnsetItemError`, and a
/// default answers it.
#[test]
fn the_get_of_a_map_refuses_a_key_that_is_not_there() {
    assert_eq!(
        the_output(concat!(
            "m := Map()\n",
            "try {\n",
            "    v := m.Get(\"k\")\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["UnsetItemError|Item has no value."]
    );
    assert_eq!(the_output("m := Map()\nMsgBox m.Get(\"k\", 5)"), vec!["5"]);
    assert_eq!(the_output("m := Map(\"k\", 1)\nMsgBox m.Get(\"k\")"), vec!["1"]);
}

/// `??= on array item`: an item that holds no value is an `UnsetItemError`
/// when it is read -- by the index, by the `Get` and by the `??=` -- and a
/// property that holds no value is not an item.
#[test]
fn an_item_that_holds_no_value_is_refused_when_it_is_read() {
    for source in [
        "a := [unset]\ntry {\n    a[1] ??= 9\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "a := [unset]\ntry {\n    v := a[1]\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "a := [unset]\ntry {\n    v := a.Get(1)\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "m := Map(\"k\", unset)\ntry {\n    v := m[\"k\"]\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "m := Map(\"k\", unset)\ntry {\n    v := m.Get(\"k\")\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "m := Map(\"k\", unset)\ntry {\n    m[\"k\"] ??= 9\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "m := Map(\"k\", 1)\ntry {\n    v := m[\"z\"]\n    MsgBox \"no throw\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
    ] {
        assert_eq!(
            the_output(source),
            vec!["UnsetItemError|Item has no value."],
            "{source}"
        );
    }
    // A property is not an item: the `??=` writes it.
    assert_eq!(the_output("o := {a: unset}\no.a ??= 9\nMsgBox o.a"), vec!["9"]);
    // An item that holds a value is read.
    assert_eq!(the_output("a := [1]\na[1] ??= 9\nMsgBox a[1]"), vec!["1"]);
}

/// `bad item key`: the key of an array item that is not a number is an
/// `IndexError`, the way the index that is not there is.
#[test]
fn the_key_of_an_array_item_that_is_not_a_number_is_an_index_error() {
    assert_eq!(
        the_output(concat!(
            "a := [1, 2]\n",
            "b := {}\n",
            "try {\n",
            "    v := a[b]\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["IndexError|Invalid index."]
    );
}

// ---------------------------------------------------------------------------
// The refusals of the load.
// ---------------------------------------------------------------------------

/// `reference of item`: the `&` of an item is refused at the load, and the
/// `&` of a property is still the virtual reference of the v2.1.
#[test]
fn the_reference_of_an_item_is_refused_at_the_load() {
    let (message, line) = the_refusal("a := [3, 4]\nr := &a[2]\n%r% := 9\nMsgBox a[2]");
    assert_eq!(the_words(&message), "\"&\" requires a variable.");
    assert_eq!(line, 2);
    let (message, _) = the_refusal("m := Map(\"k\", 3)\nr := &m[\"k\"]\n%r% := 9\nMsgBox m[\"k\"]");
    assert_eq!(the_words(&message), "\"&\" requires a variable.");
    // The property and the variable are the references the v2.1 takes.
    assert_eq!(
        the_output("o := {a: 3}\nr := &o.a\n%r% := 9\nMsgBox o.a"),
        vec!["9"]
    );
    assert_eq!(the_output("a := 3\nr := &a\n%r% := 9\nMsgBox a"), vec!["9"]);
}

/// `Ptr subclass`: a type of a struct is not a base class.
#[test]
fn a_type_of_a_struct_is_not_a_base_class() {
    for base in [
        "Struct",
        "Struct.Ptr",
        "Int8",
        "Int16",
        "Int32",
        "Int64",
        "UInt8",
        "UInt16",
        "UInt32",
        "Float32",
        "Float64",
    ] {
        let source = format!("class MyPtr extends {base} {{\n}}\nMsgBox 1");
        let (message, _) = the_refusal(&source);
        assert_eq!(the_words(&message), "Invalid base class.", "{base}");
    }
    // A struct of the script is not a base class either.
    let (message, _) = the_refusal("struct S {\n    a : Int32\n}\nclass A extends S {\n}\nMsgBox 1");
    assert_eq!(the_words(&message), "Invalid base class.");
    // A class of the script is one, and a class of the runtime is one too:
    // the type of a class value is "Class" on both sides.
    assert_eq!(
        the_output("class B {\n}\nclass A extends B {\n}\nMsgBox Type(A)"),
        vec!["Class"]
    );
    assert_eq!(
        the_output("class A extends Buffer {\n}\nMsgBox Type(A)"),
        vec!["Class"]
    );
}

/// `while + Until`: the `Until` of a `while` is refused at the load, and the
/// `Until` of a `Loop` and of a `for` is read.
#[test]
fn a_while_does_not_take_an_until() {
    let (message, line) = the_refusal("x := 1\nwhile true\n{\n    x++\n}\nUntil (A_Index == 5)\nMsgBox x");
    assert_eq!(the_words(&message), "Unexpected \"Until\"");
    assert_eq!(line, 6);
    let (message, _) = the_refusal("x := 1\nwhile true\n    x++\nUntil (x == 5)\nMsgBox x");
    assert_eq!(the_words(&message), "Unexpected \"Until\"");
    assert_eq!(
        the_output("x := 1\ny := 20\nLoop\n{\n    x *= 2\n}\nUntil x > y\nMsgBox x"),
        vec!["32"]
    );
    assert_eq!(
        the_output("x := 0\nfor v in [1, 2, 3]\n{\n    x++\n}\nUntil v = 2\nMsgBox x"),
        vec!["2"]
    );
}

/// `search without outputs`: the arity of a command is checked at the load.
#[test]
fn a_search_without_its_outputs_is_refused_at_the_load() {
    for source in [
        "z := ImageSearch(0, 0, 10, 10, \"the.png\")\nMsgBox z",
        "z := ImageSearch(&x, 0, 0, 10, 10, \"the.png\")\nMsgBox z",
        "z := PixelSearch(0, 0, 10, 10, 0xFF0000)\nMsgBox z",
    ] {
        let (message, _) = the_refusal(source);
        assert_eq!(
            the_words(&message),
            "Too few parameters passed to function.",
            "{source}"
        );
    }
}

// ---------------------------------------------------------------------------
// The words and the classes of the failures.
// ---------------------------------------------------------------------------

/// `box __Value`: the type that is named takes the article of its first
/// letter.
#[test]
fn the_type_that_is_named_takes_the_article_of_its_first_letter() {
    assert_eq!(
        the_output(concat!(
            "n := Int32(42)\n",
            "m := Int32(9)\n",
            "p := Struct.Ptr(n.Ptr)\n",
            "try {\n",
            "    p.__Value := m.Ptr\n",
            "    MsgBox \"written\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["TypeError|Expected a Struct but got an Integer."]
    );
}

/// `typed descriptor`: a typed property is not added to an object that is
/// not a struct.
#[test]
fn a_typed_property_is_not_added_to_an_object_that_is_not_a_struct() {
    for descriptor in ["{Type: Int32, Pack: 1}", "{Type: Int32}"] {
        let source = format!(
            "o := {{}}\ntry {{\n    o.DefineProp(\"x\", {descriptor})\n    MsgBox \"added\"\n}} catch as e {{\n    MsgBox e.__Class \"|\" e.Message\n}}\n"
        );
        assert_eq!(
            the_output(&source),
            vec!["Error|Cannot add typed property."],
            "{descriptor}"
        );
    }
}

// ---------------------------------------------------------------------------
// The structs.
// ---------------------------------------------------------------------------

/// `type specifier`: the item of an array of a struct is the number it
/// holds, and not a box of it.
#[test]
fn the_item_of_an_array_of_a_struct_is_the_number_it_holds() {
    assert_eq!(
        the_output(concat!(
            "struct X {\n",
            "    y : Int32[10]\n",
            "}\n",
            "z := X()\n",
            "z.y[3] := 7\n",
            "MsgBox z.Size \"|\" z.y.Size \"|\" Type(z.y[3]) \"|\" z.y[3]\n",
        )),
        vec!["40|40|Integer|7"]
    );
    assert_eq!(
        the_output(concat!(
            "struct X {\n",
            "    y : Int32[10]\n",
            "}\n",
            "z := X()\n",
            "z.y[3] := 7\n",
            "try {\n",
            "    MsgBox z.y[3].__Value\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["PropertyError|This value of type \"Integer\" has no property named \"__Value\"."]
    );
}

/// `Struct.Prototype.__New`: a field whose type is a struct is not assigned.
#[test]
fn a_field_whose_type_is_a_struct_is_not_assigned() {
    for source in [
        concat!(
            "struct INNER {\n",
            "    a : Int32\n",
            "}\n",
            "struct OUTER {\n",
            "    inner : INNER, tail : Int32\n",
            "}\n",
            "try {\n",
            "    o := OUTER(INNER(7), 9)\n",
            "    MsgBox o.inner.a \",\" o.tail\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        ),
        concat!(
            "struct INNER {\n",
            "    a : Int32\n",
            "}\n",
            "struct OUTER {\n",
            "    inner : INNER, tail : Int32\n",
            "}\n",
            "o := OUTER()\n",
            "try {\n",
            "    o.inner := INNER(7)\n",
            "    MsgBox \"assigned\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        ),
    ] {
        assert_eq!(
            the_output(source),
            vec!["Error|Assignment to struct is not supported."],
            "{source}"
        );
    }
    // A field whose type is a struct takes no argument at all.
    assert_eq!(
        the_output(concat!(
            "struct INNER {\n",
            "    a : Int32\n",
            "}\n",
            "struct OUTER {\n",
            "    inner : INNER, tail : Int32\n",
            "}\n",
            "o := OUTER()\n",
            "MsgBox o.Size \"|\" Type(o.inner)\n",
        )),
        vec!["8|INNER"]
    );
}

/// `struct prototype read-only`: the prototype of a struct takes a property
/// the script adds to it.
#[test]
fn the_prototype_of_a_struct_takes_a_property_the_script_adds() {
    assert_eq!(
        the_output(concat!(
            "struct P {\n",
            "    x : Int32\n",
            "}\n",
            "try {\n",
            "    P.Prototype.newName := 5\n",
            "    MsgBox \"written|\" P.Prototype.newName\n",
            "} catch as e {\n",
            "    MsgBox e.Message\n",
            "}\n",
        )),
        vec!["written|5"]
    );
}

// ---------------------------------------------------------------------------
// The class of a base.
// ---------------------------------------------------------------------------

/// `Class(BaseClass)`: the instance of a class made from a base has no name
/// of its own.
#[test]
fn the_instance_of_a_class_made_from_a_base_has_no_name() {
    assert_eq!(the_output("C := Class(Map)\nMsgBox Type(C())"), vec![""]);
    assert_eq!(the_output("C := Class(Object)\nMsgBox Type(C())"), vec![""]);
    assert_eq!(
        the_output("C := Class(Object)\no := C()\nMsgBox o.__Class \"|\" (o is Object)"),
        vec!["|1"]
    );
    // The class itself is a class.
    assert_eq!(
        the_output("C := Class(Map)\nMsgBox Type(C) \"|\" C.__Class"),
        vec!["Class|Class"]
    );
}

// ---------------------------------------------------------------------------
// The callback of a `HotIf`.
// ---------------------------------------------------------------------------

/// `HotIf previous`: the callback of a `HotIf` of the v2.1 takes exactly one
/// parameter, and a function that takes none or two is refused with the
/// words of the reference.
#[test]
fn the_callback_of_a_hotif_takes_exactly_one_parameter() {
    // The script of the row of the matrix: the two functions take no
    // parameter, and the first `HotIf` is the failure.
    assert_eq!(
        the_output(concat!(
            "F1() {\n    return 1\n}\n",
            "F2() {\n    return 2\n}\n",
            "try {\n",
            "    HotIf(F1)\n",
            "    before := A_HotIf\n",
            "    previous := HotIf(F2)\n",
            "    MsgBox (previous = before)\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["ValueError|Invalid callback function."]
    );
    // A function that takes one parameter is the callback that is taken.
    assert_eq!(
        the_output(concat!(
            "F1(a) {\n    return 1\n}\n",
            "try {\n",
            "    HotIf(F1)\n",
            "    MsgBox \"set\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["set"]
    );
    // A function that takes two is refused the way the one that takes none
    // is.
    assert_eq!(
        the_output(concat!(
            "F1(a, b) {\n    return 1\n}\n",
            "try {\n",
            "    HotIf(F1)\n",
            "    MsgBox \"set\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["ValueError|Invalid callback function."]
    );
}

// ---------------------------------------------------------------------------
// The value of a call that answered no value.
// ---------------------------------------------------------------------------

/// `unset native argument` and `blank-unset v2.0 translation`: the value of
/// a call that answered `unset` is not a value. `IsSet` reads it and the
/// `??` takes it; every other use is the `UnsetError` of the reference, and
/// the v2.0 compatibility mode does not translate it into the blank text.
#[test]
fn the_value_of_a_call_that_answered_no_value_is_not_read() {
    // The row `unset native argument`.
    assert_eq!(
        the_output(concat!(
            "F() {\n    return unset\n}\n",
            "try {\n",
            "    MsgBox DllCall(\"msvcrt\\strlen\", \"Str\", F())\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["UnsetError|No value was returned."]
    );
    // The row `blank-unset v2.0 translation`.
    assert_eq!(
        the_output(concat!(
            "#Requires AutoHotkey 2.0\n",
            "F() {\n    return unset\n}\n",
            "try {\n",
            "    r := F()\n",
            "    MsgBox IsSet(r)\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        )),
        vec!["UnsetError|No value was returned."]
    );
    // The mode of the v2.0 keeps the absent value of the return.
    assert_eq!(
        the_output("#Requires AutoHotkey 2.0\nF() {\n    return unset\n}\nMsgBox IsSet(F())"),
        vec!["0"]
    );
    // Every use that is not `IsSet` and not the `??` is the failure.
    for source in [
        // the assignment of a variable
        "F() {\n    return unset\n}\ntry {\n    r := F()\n    MsgBox \"assigned\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the argument of a function
        "F() {\n    return unset\n}\nG(a) {\n    return a\n}\ntry {\n    G(F())\n    MsgBox \"called\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the argument of a built-in
        "F() {\n    return unset\n}\ntry {\n    MsgBox Type(F())\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the item of an array literal
        "F() {\n    return unset\n}\ntry {\n    a := [F()]\n    MsgBox a.Length\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the value of a property of an object literal
        "F() {\n    return unset\n}\ntry {\n    o := {p: F()}\n    MsgBox ObjOwnPropCount(o)\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the answer of a function
        "F() {\n    return unset\n}\nG() {\n    return F()\n}\ntry {\n    MsgBox IsSet(G())\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the condition of an `if`
        "F() {\n    return unset\n}\ntry {\n    if (F())\n        MsgBox \"yes\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the branch of a ternary
        "F() {\n    return unset\n}\ntry {\n    MsgBox (1 ? F() : 2)\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
    ] {
        assert_eq!(
            the_output(source),
            vec!["UnsetError|No value was returned."],
            "{source}"
        );
    }
    // `IsSet` reads it and answers zero, and the `??` takes the right side.
    assert_eq!(
        the_output("F() {\n    return unset\n}\nMsgBox IsSet(F())"),
        vec!["0"]
    );
    assert_eq!(
        the_output("F() {\n    return unset\n}\nMsgBox (F() ?? 7)"),
        vec!["7"]
    );
    // The value of a call that is not used is not read at all.
    assert_eq!(
        the_output("F() {\n    return unset\n}\nF()\nMsgBox \"done\""),
        vec!["done"]
    );
    // A built-in that answers no value answers the same value.
    assert_eq!(the_output("MsgBox IsSet(ObjGetDataPtr({}))"), vec!["0"]);
    // The body that reaches its closing brace still answers the blank text.
    assert_eq!(
        the_output("F() {\n}\nr := F()\nMsgBox IsSet(r) \"|\" Type(r)"),
        vec!["1|String"]
    );
    // The mechanisms that read the absent value tolerate the answer of the
    // call they read and no other one: `IsSet(G())` and `G() ?? 7` are the
    // failure for a function `G` that answers the value of `F()`.
    for source in [
        "F() {\n    return unset\n}\nG() {\n    return F()\n}\ntry {\n    MsgBox IsSet(G())\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "F() {\n    return unset\n}\nG() {\n    return F()\n}\ntry {\n    MsgBox (G() ?? 7)\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "F() {\n    return unset\n}\nG() {\n    return F()\n}\nv := 0\ntry {\n    v := G() ?? 7\n    MsgBox v\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // The mark of the chain follows the call: `G()?.Missing` is the
        // failure, and `F()?.Missing` is a skipped access.
        "F() {\n    return unset\n}\nG() {\n    return F()\n}\ntry {\n    x := G()?.Missing\n    MsgBox \"in\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
    ] {
        assert_eq!(
            the_output(source),
            vec!["UnsetError|No value was returned."],
            "{source}"
        );
    }
    // The mark tolerates the answer of the call it follows.
    assert_eq!(
        the_output("F() {\n    return unset\n}\nMsgBox IsSet(F()?.Missing)"),
        vec!["0"]
    );
    // The member and the item of the value are read: the failure.
    for source in [
        "F() {\n    return unset\n}\ntry {\n    x := F().Missing\n    MsgBox \"in\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "F() {\n    return unset\n}\ntry {\n    x := F()[1]\n    MsgBox \"in\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        "F() {\n    return unset\n}\ntry {\n    MsgBox IsSet(F().Missing)\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
    ] {
        assert_eq!(
            the_output(source),
            vec!["UnsetError|No value was returned."],
            "{source}"
        );
    }
}

/// The same rule inside a loop, where the tree reads the body of the loop
/// through its compiled path: the value of a call that answered `unset` is
/// not a value there either. Measured on the binary of v2.1-alpha.39.
#[test]
fn a_loop_reads_the_value_of_a_call_that_answered_no_value() {
    for source in [
        // the assignment of a counted loop
        "F() {\n    return unset\n}\ntry {\n    Loop 3 {\n        r := F()\n    }\n    MsgBox \"done\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the assignment of a `while`
        "F() {\n    return unset\n}\ni := 0\ntry {\n    while (i < 3) {\n        r := F()\n        i++\n    }\n    MsgBox \"done\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the assignment of a `for`
        "F() {\n    return unset\n}\ntry {\n    for k in [1, 2] {\n        r := F()\n    }\n    MsgBox \"done\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
        // the argument of a function
        "F() {\n    return unset\n}\nG(a) {\n    return a\n}\ntry {\n    Loop 3 {\n        G(F())\n    }\n    MsgBox \"done\"\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}",
    ] {
        assert_eq!(
            the_output(source),
            vec!["UnsetError|No value was returned."],
            "{source}"
        );
    }
    // A call that is a statement of a loop is not read at all.
    assert_eq!(
        the_output("F() {\n    return unset\n}\nLoop 3 {\n    F()\n}\nMsgBox \"done\""),
        vec!["done"]
    );
    // `IsSet` reads the answer of the call it is given, in a loop as well.
    assert_eq!(
        the_output("F() {\n    return unset\n}\nLoop 3 {\n    MsgBox IsSet(F())\n}"),
        vec!["0", "0", "0"]
    );
}

#[test]
fn obj_get_data_ptr_returns_backing_pointer_for_owned_struct() {
    let source = concat!(
        "class Point {\n",
        "    x : Int32\n",
        "    y : Int32\n",
        "}\n",
        "pt := Point()\n",
        "pt.x := 111\n",
        "pt.y := -222\n",
        "ptr := ObjGetDataPtr(pt)\n",
        "NumPut(\"Int\", 333, ptr, 0)\n",
        "MsgBox IsSet(ptr) \"|\" ObjGetDataSize(pt) \"|\" pt.x \"|\" pt.y\n",
    );
    assert_eq!(the_output(source), vec!["1|8|333|-222"]);
}

#[test]
fn postfix_maybe_before_delimiters_omits_param() {
    let source = concat!(
        "F(a?) => IsSet(a)\n",
        "x := unset\n",
        "MsgBox F((x?.y)?) \"|\" F(x?)\n",
    );
    assert_eq!(the_output(source), vec!["0|0"]);
}

#[test]
fn inline_module_sections_and_imported_function_lazy_init() {
    let source = concat!(
        "#Module M1\n",
        "x := 10\n",
        "inited := 42\n",
        "f(v) => v + x\n",
        "get_inited() => inited\n",
        "#Module __Main\n",
        "#Import M1\n",
        "#Import M1 {get_inited}\n",
        "fn_ref := get_inited\n",
        "MsgBox M1.x \"|\" M1.f(5) \"|\" fn_ref()\n",
    );
    assert_eq!(the_output(source), vec!["10|15|42"]);
}

#[test]
fn struct_array_class_and_pt_ptr_casing() {
    let source = concat!(
        "struct PT {\n",
        "    x : Int32, y : Int32\n",
        "}\n",
        "T := PT[2]\n",
        "arr := T()\n",
        "arr[1].x := 10\n",
        "arr[1].y := 20\n",
        "arr[2].x := 30\n",
        "arr[2].y := 40\n",
        "ptr := PT.Ptr()\n",
        "ptr.Value := ObjGetDataPtr(arr)\n",
        "MsgBox Type(T) \"|\" Type(arr) \"|\" ObjGetDataSize(arr) \"|\" arr.Length \"|\" (arr is T) \"|\" (arr is Struct.Array) \"|\" arr[1].x \",\" arr[2].y \"|\" Type(ptr)\n",
    );
    assert_eq!(
        the_output(source),
        vec!["Class|PT[2]|16|2|1|1|10,40|PT.Ptr"]
    );
}

#[test]
fn true_v21_mode_blank_return_ternary_and_dll_void() {
    let v21_source = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "f() {\n",
        "}\n",
        "g(c) => c ? f()? : 42\n",
        "void_res := \"ok\"\n",
        "try {\n",
        "    x := DllCall(\"user32\\GetSystemMetrics\", \"Int\", 0, \"Void\")\n",
        "} catch as e {\n",
        "    void_res := e.__Class\n",
        "}\n",
        "MsgBox Type(f()?) \"|\" (f()? ?? \"U\") \"|\" (g(1)? ?? \"U\") \"|\" (g(0)? ?? \"U\") \"|\" void_res\n",
    );
    assert_eq!(the_output(v21_source), vec!["unset|U|U|42|UnsetError"]);

    // Without `#Requires AutoHotkey >=2.1-alpha`, v2.1 runs in v2.0 compat mode.
    let compat_source = concat!(
        "f() {\n",
        "}\n",
        "z := DllCall(\"user32\\GetSystemMetrics\", \"Int\", 0, \"Void\")\n",
        "MsgBox Type(f()?) \"|\" (f()? ?? \"U\") \"|\" IsSet(z) \"|\" Type(z)\n",
    );
    assert_eq!(the_output(compat_source), vec!["String||1|String"]);
}

#[test]
fn true_v21_mode_array_map_and_object_unset_semantics() {
    let source = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "a := [1, unset, 3]\n",
        "m := Map(\"a\", 10)\n",
        "o := {p: 1}\n",
        "MsgBox (a[2] ?? \"U\") \"|\" (m[\"no\"] ?? \"U\") \"|\" (a.Get(2) ?? \"U\") \"|\" (m.Get(\"no\") ?? \"U\") \"|\" (m.Delete(\"no\") ?? \"U\") \"|\" (a.Delete(2) ?? \"U\") \"|\" ([unset].Pop() ?? \"U\") \"|\" ([unset].RemoveAt(1) ?? \"U\") \"|\" ({}.DeleteProp(\"x\") ?? \"U\") \"|\" (GuiFromHwnd(999999) ?? \"U\")\n",
        "MsgBox (o.GetMethod(\"nope\") ?? \"U\") \"|\" (o.GetOwnPropDesc(\"nope\") ?? \"U\") \"|\" (ObjGetBase(Any.Prototype) ?? \"U\")\n",
        "a2 := [1, unset, 3]\n",
        "m2 := Map(\"a\", 10)\n",
        "MsgBox a2.Get(2, 99) \"|\" m2.Get(\"no\", 88) \"|\" IsSet(a2[2]) \"|\" IsSet(m2[\"no\"]) \"|\" IsSet(a2.Get(2)) \"|\" IsSet(m2.Get(\"no\"))\n",
        "a2[2] ??= 9\n",
        "m2[\"no\"] ??= 9\n",
        "MsgBox a2[2] \"|\" m2[\"no\"]\n",
    );
    assert_eq!(
        the_output(source),
        vec![
            "U|U|U|U|U|U|U|U|U|U",
            "U|U|U",
            "99|88|0|0|0|0",
            "9|9",
        ]
    );

    // Direct calls raise UnsetError, OOB raises IndexError, direct item reads raise UnsetItemError.
    let err_source = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "a := [1, unset, 3]\n",
        "m := Map()\n",
        "o := {}\n",
        "r := \"\"\n",
        "for name, fn in Map(\n",
        "    \"idx\", () => a[2],\n",
        "    \"oob\", () => a[99] ?? \"U\",\n",
        "    \"oobget\", () => a.Get(99, 5) ?? \"U\",\n",
        "    \"aget\", () => a.Get(2),\n",
        "    \"mget\", () => m.Get(\"no\"),\n",
        "    \"mgetm\", () => o.GetMethod(\"no\"),\n",
        "    \"prop\", () => o.GetOwnPropDesc(\"no\"),\n",
        "    \"base\", () => ObjGetBase(Any.Prototype),\n",
        ") {\n",
        "    try {\n",
        "        fn()\n",
        "    } catch as e {\n",
        "        r .= name \":\" e.__Class \"|\"\n",
        "    }\n",
        "}\n",
        "MsgBox r\n",
    );
    assert_eq!(
        the_output(err_source),
        vec!["aget:UnsetError|base:UnsetError|idx:UnsetItemError|mget:UnsetError|mgetm:UnsetError|oob:IndexError|oobget:IndexError|prop:UnsetError|"]
    );
}

#[test]
fn com_value_ref_works_in_v2_and_v21() {
    for is_v21 in [false, true] {
        let directive = if is_v21 {
            "#Requires AutoHotkey >=2.1-alpha\n"
        } else {
            "#Requires AutoHotkey v2.0\n"
        };
        let source = format!(
            concat!(
                "{directive}",
                "buf := Buffer(4, 0)\n",
                "NumPut(\"Int\", 42, buf.Ptr)\n",
                "cv := ComValue(0x4003, buf.Ptr)\n",
                "out := Type(cv) \"|\" (cv is ComValue) \"|\" (cv is ComValueRef) \"|\" (cv.Ptr == buf.Ptr) \"|\" cv[] \"|\" cv.__Value\n",
                "cv[] := 99\n",
                "out .= \"|\" cv.__Value \"|\" NumGet(buf, 0, \"Int\")\n",
                "cv.__Value := -7\n",
                "cv2 := ComValueRef(0x4003, buf.Ptr)\n",
                "out .= \"|\" cv[] \"|\" NumGet(buf, 0, \"Int\") \"|\" Type(cv2) \"|\" cv2[]\n",
                "MsgBox out\n",
            ),
            directive = directive
        );
        let out = if is_v21 {
            the_output(&source)
        } else {
            the_v20_output(&source)
        };
        assert_eq!(out, vec!["ComValueRef|1|1|1|42|42|99|99|-7|-7|ComValueRef|-7"]);
    }
}

#[test]
fn var_ref_value_property_matches_v21_and_is_absent_in_v20() {
    let v21 = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "x := 10\n",
        "r := &x\n",
        "p := r.HasProp(\"__Value\") \"|\" HasProp(r, \"__Value\") \"|\" r.__Value\n",
        "r.__Value := 99\n",
        "p .= \"|\" x \"|\" r.__Value\n",
        "u := unset\n",
        "ru := &u\n",
        "try {\n",
        "    v := ru.__Value\n",
        "    p .= \"|no-throw\"\n",
        "} catch as e {\n",
        "    p .= \"|\" e.__Class \":\" e.Message\n",
        "}\n",
        "MsgBox p\n",
    );
    assert_eq!(
        the_output(v21),
        vec!["1|1|10|99|99|UnsetError:No value was returned."]
    );

    let v20 = concat!(
        "#Requires AutoHotkey v2.0\n",
        "x := 10\n",
        "r := &x\n",
        "p := r.HasProp(\"__Value\") \"|\" HasProp(r, \"__Value\")\n",
        "try {\n",
        "    v := r.__Value\n",
        "    p .= \"|no-throw\"\n",
        "} catch as e {\n",
        "    p .= \"|\" e.__Class\n",
        "}\n",
        "MsgBox p\n",
    );
    assert_eq!(the_v20_output(v20), vec!["0|0|PropertyError"]);
}

#[test]
fn struct_array_calling_and_arity_match_v21() {
    let source = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "a1 := Int32.Array()\n",
        "a2 := Struct.Array()\n",
        "a3 := Int32[3]()\n",
        "a4 := Struct.Array(Int32, 2)()\n",
        "res := Type(a1) \"|\" Type(a2) \"|\" Type(Int32.Array) \"|\" a3.Length \"|\" a3.Size \"|\" a4.Length \"|\" a4.Size\n",
        "for name, fn in Map(\n",
        "    \"i3\", () => Int32.Array(3),\n",
        "    \"si\", () => Struct.Array(Int32),\n",
        "    \"ia\", () => Int32[3](1),\n",
        ") {\n",
        "    try {\n",
        "        fn()\n",
        "        res .= \"|\" name \":ok\"\n",
        "    } catch as e {\n",
        "        res .= \"|\" name \":\" e.Message\n",
        "    }\n",
        "}\n",
        "MsgBox res\n",
    );
    assert_eq!(
        the_output(source),
        vec!["Struct.Array|Struct.Array|Class|3|12|2|8|i3:Invalid number of parameters.|ia:Invalid number of parameters.|si:Invalid number of parameters."]
    );
}

#[test]
fn prototype_and_class_static_reflection_matches_v21_and_v20() {
    let v21 = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "checks := [\n",
        "    OSError.Prototype.HasOwnProp(\"__New\"),\n",
        "    Error.Prototype.HasOwnProp(\"Show\"),\n",
        "    Error.Prototype.HasMethod(\"Show\"),\n",
        "    ValueError.Prototype.HasProp(\"Show\"),\n",
        "    Gui.Prototype.HasProp(\"FontHandle\"),\n",
        "    Gui.Prototype.HasOwnProp(\"FontHandle\"),\n",
        "    Gui.Prototype.HasProp(\"OnMessage\"),\n",
        "    Gui.Prototype.HasMethod(\"OnMessage\"),\n",
        "    Gui.Control.Prototype.HasOwnProp(\"OnMessage\"),\n",
        "    Gui.Control.Prototype.HasMethod(\"OnMessage\"),\n",
        "    Gui.Edit.Prototype.HasOwnProp(\"SetCue\"),\n",
        "    Gui.Edit.Prototype.HasMethod(\"SetCue\"),\n",
        "    Gui.ComboBox.Prototype.HasOwnProp(\"SetCue\"),\n",
        "    Gui.ComboBox.Prototype.HasMethod(\"SetCue\"),\n",
        "    Object.Prototype.HasOwnProp(\"__Ref\"),\n",
        "    Object.Prototype.HasMethod(\"__Ref\"),\n",
        "    Module.Prototype.HasOwnProp(\"__Ref\"),\n",
        "    Module.Prototype.HasMethod(\"__Ref\"),\n",
        "    ObjHasOwnProp(PropRef.Prototype, \"__Value\"),\n",
        "    ObjHasOwnProp(Struct.Prototype, \"Ptr\"),\n",
        "    ObjHasOwnProp(Struct.Prototype, \"Size\"),\n",
        "    ObjHasOwnProp(Struct.Prototype, \"__New\"),\n",
        "    ObjHasOwnProp(Struct.Prototype, \"__Ref\"),\n",
        "    ObjHasOwnProp(Int32.Prototype, \"__Value\"),\n",
        "    Int32.Prototype.HasProp(\"Ptr\"),\n",
        "    Struct.HasOwnProp(\"At\"),\n",
        "    Struct.HasOwnProp(\"Array\"),\n",
        "    Struct.HasOwnProp(\"Ptr\"),\n",
        "    Struct.HasOwnProp(\"__Item\"),\n",
        "    Int32.HasProp(\"At\"),\n",
        "    Int32.HasProp(\"Array\"),\n",
        "    Int32.HasProp(\"Ptr\"),\n",
        "    Int32.HasProp(\"__Item\"),\n",
        "    Struct.HasMethod(\"At\"),\n",
        "    Int32.HasMethod(\"At\"),\n",
        "]\n",
        "bits := \"\"\n",
        "for v in checks\n",
        "    bits .= v\n",
        "b := Buffer(4, 0)\n",
        "NumPut(\"Int\", 123, b.Ptr)\n",
        "fn := Int32.At\n",
        "view := fn(Int32, b.Ptr)\n",
        "MsgBox bits \"|\" Struct.At.Name \"|\" Int32.At.Name \"|\" Struct.GetMethod(\"At\").MinParams \"|\" Int32.GetMethod(\"At\").Name \"|\" view.__Value\n",
    );
    assert_eq!(
        the_output(v21),
        vec!["11111111111111111111111111111111111|Struct.At|Struct.At|2|Struct.At|123"]
    );

    let v20 = concat!(
        "#Requires AutoHotkey v2.0\n",
        "checks := [\n",
        "    OSError.Prototype.HasOwnProp(\"__New\"),\n",
        "    Error.Prototype.HasProp(\"Show\"),\n",
        "    Gui.Prototype.HasProp(\"FontHandle\"),\n",
        "    Gui.Prototype.HasProp(\"OnMessage\"),\n",
        "    Gui.Control.Prototype.HasProp(\"OnMessage\"),\n",
        "    Gui.Edit.Prototype.HasProp(\"SetCue\"),\n",
        "    Gui.ComboBox.Prototype.HasProp(\"SetCue\"),\n",
        "    Object.Prototype.HasProp(\"__Ref\"),\n",
        "]\n",
        "bits := \"\"\n",
        "for v in checks\n",
        "    bits .= v\n",
        "MsgBox bits\n",
    );
    assert_eq!(the_v20_output(v20), vec!["10000000"]);
}

#[test]
fn primitive_methods_and_base_property_match_v20_and_v21() {
    let body = concat!(
        "x := 1\n",
        "MsgBox (1).HasProp(\"__Class\") \"|\" (1).HasProp(\"__Value\") \"|\" (1).HasBase(Integer.Prototype) \"|\" (1).HasBase(Number.Prototype) \"|\" (1).HasBase(Primitive.Prototype) \"|\" (1).HasBase(Any.Prototype) \"|\" (1).HasBase(Object.Prototype)\n",
        "MsgBox (1.5).HasBase(Float.Prototype) \"|\" (1.5).HasBase(Number.Prototype) \"|\" (\"a\").HasBase(String.Prototype) \"|\" (\"a\").HasBase(Primitive.Prototype) \"|\" (&x).HasBase(VarRef.Prototype) \"|\" (&x).HasBase(Any.Prototype)\n",
        "MsgBox (\"a\").HasMethod(\"HasProp\") \"|\" (\"a\").HasMethod(\"Nope\") \"|\" HasMethod(1, \"HasProp\") \"|\" HasBase(1, Integer.Prototype) \"|\" (1).GetMethod(\"HasProp\").Name \"|\" GetMethod(1, \"HasBase\").Name\n",
        "MsgBox (1).base.__Class \"|\" (1.5).base.__Class \"|\" (\"a\").base.__Class \"|\" (&x).base.__Class\n",
        "MsgBox (1).HasMethod(\"Props\") \"|\" (\"a\").HasProp(\"Props\")\n",
    );
    let v20 = format!("#Requires AutoHotkey v2.0\n{body}");
    assert_eq!(
        the_v20_output(&v20),
        vec![
            "1|0|1|1|1|1|0",
            "1|1|1|1|1|1",
            "1|0|1|1|HasProp|HasBase",
            "Integer|Float|String|VarRef",
            "0|0",
        ]
    );

    let v21 = format!("#Requires AutoHotkey >=2.1-alpha\n{body}");
    assert_eq!(
        the_output(&v21),
        vec![
            "1|0|1|1|1|1|0",
            "1|1|1|1|1|1",
            "1|0|1|1|HasProp|HasBase",
            "Integer|Float|String|VarRef",
            "1|1",
        ]
    );
}

#[test]
fn class_hierarchy_own_props_and_prototype_obj_own_props_match_v20_and_v21() {
    let body = concat!(
        "Join(e) {\n",
        "    s := \"\"\n",
        "    for k in e\n",
        "        s .= (s != \"\" ? \",\" : \"\") k\n",
        "    return s\n",
        "}\n",
        "MsgBox ClipboardAll.HasBase(Buffer) \"|\" BoundFunc.HasBase(Func) \"|\" (StrLen.Bind(\"a\") is Func) \"|\" MenuBar.HasBase(Menu) \"|\" (MenuBar() is Menu) \"|\" ComObject.HasBase(ComValue) \"|\" ComValue.HasBase(Any) \"|\" ComValueRef.HasBase(ComValue)\n",
        "MsgBox Number.HasOwnProp(\"Call\") \"|\" Integer.HasOwnProp(\"Call\") \"|\" Float.HasOwnProp(\"Call\") \"|\" String.HasOwnProp(\"Call\") \"|\" MenuBar.HasOwnProp(\"Call\") \"|\" ComValueRef.HasOwnProp(\"Call\")\n",
        "MsgBox Join(ObjOwnProps(Any.Prototype)) \"|\" Join(ObjOwnProps(ComValue.Prototype)) \"|\" Join(ObjOwnProps(ComValueRef.Prototype)) \"|\" Join(ObjOwnProps(ComObject.Prototype)) \"|\" Join(ObjOwnProps(ComObjArray.Prototype)) \"|\" Join(ObjOwnProps(VarRef.Prototype))\n",
        "r := \"\"\n",
        "for name, fn in Map(\"any\", () => Any.Prototype.OwnProps(), \"map\", () => Map.Prototype.Clone(), \"obj\", () => Object.Prototype.Clone()) {\n",
        "    try {\n",
        "        fn()\n",
        "        r .= name \":ok|\"\n",
        "    } catch as e {\n",
        "        r .= name \":\" e.__Class \":\" e.Message \"|\"\n",
        "    }\n",
        "}\n",
        "MsgBox r\n",
    );
    let v20 = format!("#Requires AutoHotkey v2.0\n{body}");
    assert_eq!(
        the_v20_output(&v20),
        vec![
            "1|1|1|1|1|1|1|1",
            "1|1|1|1|1|0",
            "__Class,__Init,Base,GetMethod,HasBase,HasMethod,HasProp|__Class,Ptr|__Class,__Item|__Class|__Class,__Enum,__Item,Clone,MaxIndex,MinIndex|__Class",
            "any:MethodError:This value of type \"Prototype\" has no method named \"OwnProps\".|map:TypeError:Expected a Map but got a Prototype.|obj:TypeError:Type mismatch.|",
        ]
    );

    let v21 = format!("#Requires AutoHotkey >=2.1-alpha\n{body}");
    assert_eq!(
        the_output(&v21),
        vec![
            "1|1|1|1|1|1|1|1",
            "1|1|1|1|1|0",
            "__Class,__Init,Base,GetMethod,HasBase,HasMethod,HasProp,Props|__Class,Ptr|__Class,__Item,__Value|__Class|__Class,__Enum,__Item,Clone,MaxIndex,MinIndex|__Class,__Value",
            "any:MethodError:This value of type \"Prototype\" has no method named \"OwnProps\".|map:TypeError:Expected a Map but got a Prototype.|obj:TypeError:Type mismatch.|",
        ]
    );
}

#[test]
fn builtin_func_byref_optional_and_boundfunc_variadic_match_v20_and_v21() {
    let body = concat!(
        "MsgBox StrLen.IsByRef(1) \"|\" RegExMatch.IsByRef(3) \"|\" RegExMatch.IsOptional(3) \"|\" RegExReplace.IsByRef(4) \"|\" StrReplace.IsByRef(5) \"|\" Run.IsByRef(4) \"|\" RunWait.IsByRef(4) \"|\" ControlGetPos.IsOptional(1) \"|\" ImageSearch.IsByRef(1) \"|\" PixelSearch.IsOptional(2) \"|\" VarSetStrCapacity.IsByRef(1) \"|\" IsSetRef.IsByRef(1)\n",
        "MsgBox StrLen.Bind(\"abc\").IsVariadic\n",
    );
    let v20 = format!("#Requires AutoHotkey v2.0\n{body}");
    assert_eq!(the_v20_output(&v20), vec!["0|1|1|1|1|1|1|1|1|0|1|1", "1"]);

    let v21 = format!("#Requires AutoHotkey >=2.1-alpha\n{body}");
    assert_eq!(the_output(&v21), vec!["0|1|1|1|1|1|0|1|1|1|1|1", "1"]);
}

#[test]
fn tapkey_wave3_v21_hooks_send_hotif_keywait_boundfunc_and_static_hotkey() {
    use core::cell::RefCell;

    #[derive(Default)]
    struct Wave3Desktop {
        fired: RefCell<Vec<String>>,
        ready_to_fire: RefCell<bool>,
        registered: RefCell<Vec<(String, bool)>>,
        phys_caps_down: RefCell<bool>,
        log_caps_down: RefCell<bool>,
        always_capslock: RefCell<Option<bool>>,
        prior: RefCell<String>,
        kb_installed: RefCell<bool>,
        mouse_installed: RefCell<bool>,
        actions: RefCell<Vec<String>>,
        wait_checks: RefCell<usize>,
    }

    impl Desktop for Wave3Desktop {}
    impl Pictures for Wave3Desktop {}
    impl Network for Wave3Desktop {}
    impl Sound for Wave3Desktop {}
    impl Machine for Wave3Desktop {}
    impl Dialogs for Wave3Desktop {}
    impl Files for Wave3Desktop {}
    impl Clipboard for Wave3Desktop {}
    impl Timers for Wave3Desktop {}
    impl Screen for Wave3Desktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Windows for Wave3Desktop {}
    impl WindowsRead for Wave3Desktop {}
    impl WindowsChange for Wave3Desktop {}
    impl Processes for Wave3Desktop {
        fn run(&mut self, _c: &str, _w: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for Wave3Desktop {}
    impl Com for Wave3Desktop {}

    impl Keyboard for Wave3Desktop {
        fn type_text(&mut self, text: &str) -> Result<String, String> {
            self.actions.borrow_mut().push(format!("text:{text}"));
            Ok(String::new())
        }
        fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
            self.actions
                .borrow_mut()
                .push(format!("key:{}:{name}", modifiers.join("+")));
            Ok(String::new())
        }
        fn key_down(&mut self, name: &str) -> Result<String, String> {
            self.actions.borrow_mut().push(format!("down:{name}"));
            Ok(String::new())
        }
        fn key_up(&mut self, name: &str) -> Result<String, String> {
            self.actions.borrow_mut().push(format!("up:{name}"));
            Ok(String::new())
        }
        fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
            if name.eq_ignore_ascii_case("capslock") {
                Ok(*self.log_caps_down.borrow())
            } else {
                Ok(false)
            }
        }
        fn key_is_down_physical(&mut self, name: &str) -> Result<bool, String> {
            let mut n = self.wait_checks.borrow_mut();
            *n += 1;
            if *n >= 2 {
                *self.phys_caps_down.borrow_mut() = false;
            }
            if name.eq_ignore_ascii_case("capslock") {
                Ok(*self.phys_caps_down.borrow())
            } else {
                Ok(false)
            }
        }
        fn lock_light(&mut self, _name: &str) -> Result<Option<bool>, String> {
            Ok(Some(false))
        }
        fn set_lock_light(&mut self, _name: &str, _on: bool) -> Result<bool, String> {
            Ok(false)
        }
        fn set_lock_always(&mut self, lock: &str, mode: Option<bool>) -> Result<(), String> {
            if lock.eq_ignore_ascii_case("capslock") {
                *self.always_capslock.borrow_mut() = mode;
            }
            Ok(())
        }
    }

    impl Pointer for Wave3Desktop {
        fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
            self.actions
                .borrow_mut()
                .push(format!("click:{x}:{y}:{button}:{count}"));
            Ok(String::new())
        }
        fn mouse_down(
            &mut self,
            _x: Option<i64>,
            _y: Option<i64>,
            button: &str,
        ) -> Result<String, String> {
            self.actions.borrow_mut().push(format!("mdown:{button}"));
            Ok(String::new())
        }
        fn mouse_up(
            &mut self,
            _x: Option<i64>,
            _y: Option<i64>,
            button: &str,
        ) -> Result<String, String> {
            self.actions.borrow_mut().push(format!("mup:{button}"));
            *self.ready_to_fire.borrow_mut() = true;
            Ok(String::new())
        }
        fn mouse_wheel(
            &mut self,
            _x: Option<i64>,
            _y: Option<i64>,
            wheel: &str,
            count: u32,
        ) -> Result<String, String> {
            self.actions
                .borrow_mut()
                .push(format!("wheel:{wheel}:{count}"));
            Ok(String::new())
        }
    }

    impl Hotkeys for Wave3Desktop {
        fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
            self.registered.borrow_mut().push((name.to_string(), false));
            Ok(name.to_string())
        }
        fn register_hotkey_ex(&mut self, name: &str, force_hook: bool) -> Result<String, String> {
            self.registered
                .borrow_mut()
                .push((name.to_string(), force_hook));
            Ok(name.to_string())
        }
        fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
            Ok(name.to_string())
        }
        fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
            if !*self.ready_to_fire.borrow() {
                return Ok(None);
            }
            let mut q = self.fired.borrow_mut();
            if q.is_empty() {
                Ok(None)
            } else {
                Ok(Some(q.remove(0)))
            }
        }
        fn install_keybd_hook(&mut self, install: bool, _force: bool) -> Result<(), String> {
            *self.kb_installed.borrow_mut() = install;
            Ok(())
        }
        fn install_mouse_hook(&mut self, install: bool, _force: bool) -> Result<(), String> {
            *self.mouse_installed.borrow_mut() = install;
            Ok(())
        }
        fn prior_key(&self) -> Option<String> {
            Some(self.prior.borrow().clone())
        }
    }

    let mut desktop = Wave3Desktop::default();
    *desktop.phys_caps_down.borrow_mut() = true;
    *desktop.log_caps_down.borrow_mut() = false;
    *desktop.prior.borrow_mut() = "CapsLock".to_string();
    // Queue multiple firings of `F1` (first variant false -> second fires),
    // `F2` (errors on body without killing hotkeys!), `F3` (static + ThisHotkey twice),
    // and `a` (BoundFunc).
    *desktop.fired.borrow_mut() = vec![
        "F1".into(),
        "F2".into(),
        "F3".into(),
        "F3".into(),
        "a".into(),
        "b".into(),
    ];

    let source = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "InstallKeybdHook\n",
        "InstallMouseHook\n",
        "SetCapsLockState(\"AlwaysOff\")\n",
        "mode := 2\n",
        "out := \"\"\n",
        "#HotIf mode == 1\n",
        "F1::{\n",
        "    global out\n",
        "    out .= \"m1;\"\n",
        "}\n",
        "#HotIf mode == 2\n",
        "F1::{\n",
        "    global out\n",
        "    out .= \"m2;\"\n",
        "}\n",
        "#HotIf\n",
        "F2::throw Error(\"boom\")\n",
        "F3::{\n",
        "    global out\n",
        "    static count := 0\n",
        "    count += 1\n",
        "    out .= ThisHotkey \":\" count \";\"\n",
        "}\n",
        "BoundTarget(val) {\n",
        "    global out\n",
        "    out .= \"bound:\" val \";\"\n",
        "}\n",
        "BoundWithKey(val, hk) {\n",
        "    global out\n",
        "    out .= \"hk:\" val \":\" hk \";\"\n",
        "}\n",
        "Hotkey(\"a\", BoundTarget.Bind(7))\n",
        "HotIf(\"mode == 2\")\n",
        "Hotkey(\"b\", BoundWithKey.Bind(9))\n",
        "HotIf()\n",
        "capsP := GetKeyState(\"CapsLock\", \"P\")\n",
        "kw := KeyWait(\"CapsLock\", \"T0.5\")\n",
        "prior := A_PriorKey\n",
        "Send(\"!{WheelUp}+{Insert}{RButton}{Click 2}\")\n",
        "loop 50 {\n",
        "    if InStr(out, \"hk:9:b;\")\n",
        "        break\n",
        "    Sleep(10)\n",
        "}\n",
        "ExitApp()\n",
    );

    let statements = ahk::parse_with(source, V2_1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(V2_1())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);

    assert!(*desktop.kb_installed.borrow());
    assert!(*desktop.mouse_installed.borrow());
    assert_eq!(*desktop.always_capslock.borrow(), Some(false));
    assert_eq!(report.variables.get("capsp").map(|v| v.to_text()), Some("1".into()));
    assert_eq!(report.variables.get("kw").map(|v| v.to_text()), Some("1".into()));
    assert_eq!(
        report.variables.get("prior").map(|v| v.to_text()),
        Some("CapsLock".into())
    );
    assert_eq!(
        report.variables.get("out").map(|v| v.to_text()),
        Some("m2;F3:1;F3:2;bound:7;hk:9:b;".into())
    );
    assert!(
        desktop
            .registered
            .borrow()
            .iter()
            .any(|(n, force)| n == "F1" && *force),
        "#HotIf hotkey F1 must request hook routing"
    );
    assert_eq!(
        desktop.actions.borrow().as_slice(),
        &[
            "down:alt",
            "wheel:wheelup:1",
            "up:alt",
            "key:shift:Insert",
            "mdown:right",
            "mup:right",
            "mdown:left",
            "mup:left",
            "mdown:left",
            "mup:left",
        ]
    );
}

#[test]
fn track1_v2_and_v21_clipboardall_com_error_and_gui_onmessage_parity() {
    use ahk::desktop::{ComObject, ComValue as DComValue};

    #[derive(Default)]
    struct Track1Desktop;

    impl Desktop for Track1Desktop {}
    impl Pictures for Track1Desktop {}
    impl Network for Track1Desktop {}
    impl Sound for Track1Desktop {}
    impl Machine for Track1Desktop {}
    impl Dialogs for Track1Desktop {}
    impl Files for Track1Desktop {}
    impl Clipboard for Track1Desktop {}
    impl Timers for Track1Desktop {}
    impl Screen for Track1Desktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Windows for Track1Desktop {}
    impl WindowsRead for Track1Desktop {
        fn carries_the_gui(&mut self) -> bool {
            true
        }
    }
    impl WindowsChange for Track1Desktop {
        fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
            Ok(1)
        }
        fn gui_on_message(
            &mut self,
            _handle: u64,
            _message: i64,
            _callback: &str,
            _on: bool,
        ) -> Result<(), String> {
            Ok(())
        }
    }
    impl Processes for Track1Desktop {
        fn run(&mut self, _c: &str, _w: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for Track1Desktop {}
    impl Keyboard for Track1Desktop {
        fn type_text(&mut self, _t: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _n: &str, _m: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for Track1Desktop {
        fn click(&mut self, _x: i64, _y: i64, _b: &str, _c: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Hotkeys for Track1Desktop {}
    impl Com for Track1Desktop {
        fn com_value_is_made(&mut self, kind: i64, value: DComValue) -> Result<ComObject, String> {
            let pointer = match value {
                DComValue::Number(n) => n as u64,
                DComValue::Pointer(p) => p,
                DComValue::Text(_) => 1,
            };
            Ok(ComObject { pointer, kind })
        }
        fn com_object_is_connected(
            &mut self,
            object: &ComObject,
            _prefix: &str,
        ) -> Result<(), String> {
            assert_ne!(
                object.pointer, 1,
                "ComObjConnect must reject non-interface ComValue before backend"
            );
            Ok(())
        }
    }

    let source = concat!(
        "buf := Buffer(8, 0)\n",
        "NumPut(\"UInt\", 0x11223344, \"UInt\", 0x55667788, buf, 0)\n",
        "ca := ClipboardAll(buf)\n",
        "ca2 := ClipboardAll(ca)\n",
        "ng := NumGet(ca, 0, \"UInt\")\n",
        "ngp := NumGet(ca2.Ptr, 4, \"UInt\")\n",
        "try ComObjConnect(ComValue(3, 1), \"On\")\n",
        "catch Any as e1\n",
        "    connErr := Type(e1) \":\" e1.Message\n",
        "try ComCall(1, ComValue(3, 100000), \"UInt\")\n",
        "catch Any as e2\n",
        "    callErr := Type(e2) \":\" e2.Message\n",
        "try ComObjActive(\"{00000000-0000-0000-0000-000000000000}\")\n",
        "catch Any as e3\n",
        "    hrCls := Type(e3)\n",
        "g := Gui()\n",
        "hasOn := g.HasMethod(\"OnMessage\")\n",
        "try onRes := g.OnMessage(0x5000, \"Handler\")\n",
        "catch Any as e4\n",
        "    onRes := Type(e4)\n",
        "try onResCb := g.OnMessage(0x5000, (*) => 1)\n",
        "catch Any as e5\n",
        "    onResCb := Type(e5)\n",
    );

    // Check v2.0 behavior
    let mut d2 = Track1Desktop;
    let s2 = ahk::parse_with(source, ahk::dialect::v2()).expect("v2 parses");
    let r2 = Runtime::new(&mut d2, Duration::from_secs(5))
        .with_dialect(ahk::dialect::v2())
        .run(&s2);
    assert!(r2.ok, "{:?}", r2.error);
    assert_eq!(r2.variables.get("ng").map(|v| v.to_text()), Some("287454020".into()));
    assert_eq!(r2.variables.get("ngp").map(|v| v.to_text()), Some("1432778632".into()));
    assert_eq!(
        r2.variables.get("connerr").map(|v| v.to_text()),
        Some("ValueError:Parameter #1 of ComObjConnect is invalid.".into())
    );
    assert_eq!(
        r2.variables.get("callerr").map(|v| v.to_text()),
        Some("ValueError:Parameter #2 of ComCall is invalid.".into())
    );
    assert_eq!(r2.variables.get("hrcls").map(|v| v.to_text()), Some("Error".into()));
    assert_eq!(r2.variables.get("hason").map(|v| v.to_text()), Some("0".into()));
    assert_eq!(r2.variables.get("onres").map(|v| v.to_text()), Some("MethodError".into()));
    assert_eq!(r2.variables.get("onrescb").map(|v| v.to_text()), Some("MethodError".into()));

    // Check v2.1 behavior
    let mut d21 = Track1Desktop;
    let s21 = ahk::parse_with(source, V2_1()).expect("v2.1 parses");
    let r21 = Runtime::new(&mut d21, Duration::from_secs(5))
        .with_dialect(V2_1())
        .run(&s21);
    assert!(r21.ok, "{:?}", r21.error);
    assert_eq!(r21.variables.get("ng").map(|v| v.to_text()), Some("287454020".into()));
    assert_eq!(r21.variables.get("ngp").map(|v| v.to_text()), Some("1432778632".into()));
    assert_eq!(r21.variables.get("hrcls").map(|v| v.to_text()), Some("Error".into()));
    assert_eq!(r21.variables.get("hason").map(|v| v.to_text()), Some("1".into()));
    assert_eq!(r21.variables.get("onres").map(|v| v.to_text()), Some("ValueError".into()));
    assert_eq!(r21.variables.get("onrescb").map(|v| v.to_text()), Some(String::new()));
}

#[test]
fn track3_v2_and_v21_hotkey_hotstring_hotif_inputhook_and_sound_parity() {
    use ahk::desktop::{
        Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
        Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
    };

    #[derive(Default)]
    struct Track3Desktop;

    impl Desktop for Track3Desktop {}
    impl Pictures for Track3Desktop {}
    impl Network for Track3Desktop {}
    impl Machine for Track3Desktop {}
    impl Dialogs for Track3Desktop {}
    impl Files for Track3Desktop {}
    impl Clipboard for Track3Desktop {}
    impl Timers for Track3Desktop {}
    impl Screen for Track3Desktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Windows for Track3Desktop {}
    impl WindowsRead for Track3Desktop {}
    impl WindowsChange for Track3Desktop {}
    impl Processes for Track3Desktop {
        fn run(&mut self, _c: &str, _w: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for Track3Desktop {}
    impl Keyboard for Track3Desktop {
        fn supports_input_hook(&mut self) -> bool {
            true
        }
        fn type_text(&mut self, _t: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _n: &str, _m: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for Track3Desktop {
        fn click(&mut self, _x: i64, _y: i64, _b: &str, _c: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Hotkeys for Track3Desktop {
        fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
            Ok(name.to_string())
        }
        fn register_hotkey_ex(
            &mut self,
            name: &str,
            _conditional: bool,
        ) -> Result<String, String> {
            Ok(name.to_string())
        }
        fn unregister_hotkey(&mut self, _name: &str) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Com for Track3Desktop {}
    impl Sound for Track3Desktop {
        fn sound_device_names(&mut self) -> Result<(String, String), String> {
            Ok(("Speakers".into(), "Microphone".into()))
        }
        fn sound_device_named(&mut self, _device: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn sound_interface_of_the_device(&mut self, device: &str, _iid: &str) -> Result<u64, String> {
            if !device.is_empty() {
                return Err("Device not found".into());
            }
            Ok(0)
        }
    }

    let source = concat!(
        "Cb(hk) {\n}\n",
        "Hotkey(\"^F24\", Cb, \"S\")\n",
        "Hotkey(\"^F24\", \"Off\")\n",
        "Hotkey(\"^F24\", \"On\")\n",
        "Hotkey(\"^F24\", \"Toggle\")\n",
        "Hotkey(\"^F24\", , \"Off\")\n",
        "try Hotkey(\"^F23\", \"Off\")\n",
        "catch Any as ehk\n",
        "    hkErr := ehk.Message\n",
        "ecOld := Hotstring(\"EndChars\", \"abc\")\n",
        "ecLen := StrLen(ecOld)\n",
        "ecNew := Hotstring(\"EndChars\", ecOld)\n",
        "mrOld := Hotstring(\"MouseReset\", 0)\n",
        "mrNew := Hotstring(\"MouseReset\", mrOld)\n",
        "rs := Hotstring(\"Reset\")\n",
        "CritFn(name) {\n    return 1\n}\n",
        "HotIf(CritFn)\n",
        "prevHi := HotIfWinActive(\"ahk_class Never999\")\n",
        "prevKind := Type(prevHi)\n",
        "ih := InputHook()\n",
        "ihEnd := ih.EndReason\n",
        "try SoundGetName(, \"NoSuchDev999\")\n",
        "catch Any as es1\n",
        "    s1 := es1.Message\n",
        "try SoundGetInterface(\"{00000000-0000-0000-0000-000000000000}\", , \"NoSuchDev999\")\n",
        "catch Any as es2\n",
        "    s2 := es2.Message\n",
        "try SoundSetMute(\"bad\", , \"NoSuchDev999\")\n",
        "catch Any as es3\n",
        "    s3 := es3.Message\n",
    );

    for (dialect, expected_prev) in [(ahk::dialect::v2(), "String"), (V2_1(), "Func")] {
        let mut desktop = Track3Desktop;
        let statements = ahk::parse_with(source, dialect).expect("track3 script parses");
        let report = Runtime::new(&mut desktop, Duration::from_secs(5))
            .with_dialect(dialect)
            .run(&statements);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.variables.get("hkerr").map(|v| v.to_text()), Some("Nonexistent hotkey.".into()));
        assert_eq!(report.variables.get("eclen").map(|v| v.to_text()), Some("20".into()));
        assert_eq!(report.variables.get("ecnew").map(|v| v.to_text()), Some("abc".into()));
        assert_eq!(report.variables.get("mrold").map(|v| v.to_text()), Some("1".into()));
        assert_eq!(report.variables.get("mrnew").map(|v| v.to_text()), Some("0".into()));
        assert_eq!(report.variables.get("rs").map(|v| v.to_text()), Some(String::new()));
        assert_eq!(report.variables.get("prevkind").map(|v| v.to_text()), Some(expected_prev.into()));
        assert_eq!(report.variables.get("ihend").map(|v| v.to_text()), Some("Stopped".into()));
        assert_eq!(report.variables.get("s1").map(|v| v.to_text()), Some("Device not found".into()));
        assert_eq!(report.variables.get("s2").map(|v| v.to_text()), Some("Device not found".into()));
        assert_eq!(
            report.variables.get("s3").map(|v| v.to_text()),
            Some("Parameter #1 of SoundSetMute is invalid.".into())
        );
    }
}

#[test]
fn track4_v2_and_v21_win_and_control_parity() {
    use ahk::desktop::{
        Clipboard, Com, ControlAnswer, ControlEdit, ControlFlag, Desktop, Dialogs, Files, Hotkeys,
        Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers,
        WindowInfo, Windows, WindowsChange, WindowsRead,
    };

    #[derive(Default)]
    struct Track4Desktop {
        title: String,
        pasted: String,
        last_control_arg: String,
        last_win_title: String,
        opacity: Option<i64>,
    }

    impl Desktop for Track4Desktop {}
    impl Pictures for Track4Desktop {}
    impl Network for Track4Desktop {}
    impl Sound for Track4Desktop {}
    impl Machine for Track4Desktop {}
    impl Dialogs for Track4Desktop {}
    impl Files for Track4Desktop {}
    impl Clipboard for Track4Desktop {}
    impl Timers for Track4Desktop {}
    impl Screen for Track4Desktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
        fn gui_paste(&mut self, _number: u64, text: &str) -> Result<(), String> {
            self.pasted = text.to_string();
            Ok(())
        }
        fn gui_opacity(&mut self, setting: Option<i64>) -> Result<Option<i64>, String> {
            if let Some(a) = setting {
                self.opacity = Some(a);
            }
            Ok(self.opacity)
        }
    }
    impl Processes for Track4Desktop {
        fn run(&mut self, _c: &str, _w: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
        fn process_name(&mut self, pid: Option<&str>) -> Result<Option<String>, String> {
            Ok(pid.map(|p| format!("proc_{p}.exe")))
        }
    }
    impl Native for Track4Desktop {}
    impl Keyboard for Track4Desktop {
        fn type_text(&mut self, _t: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _n: &str, _m: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for Track4Desktop {
        fn click(&mut self, _x: i64, _y: i64, _b: &str, _c: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Hotkeys for Track4Desktop {}
    impl Com for Track4Desktop {}
    impl Windows for Track4Desktop {}
    impl WindowsRead for Track4Desktop {
        fn carries_the_gui(&mut self) -> bool {
            true
        }
        fn gui_is_open(&mut self) -> bool {
            true
        }
        fn gui_handle(&mut self, number: u64) -> Result<i64, String> {
            Ok(if number == 1 { 9001 } else { 0 })
        }
        fn gui_number_named(&mut self, name: &str) -> Result<i64, String> {
            if name == "9001" || name.eq_ignore_ascii_case("Edit1") {
                Ok(1)
            } else {
                Err(format!("there is no control named {name}"))
            }
        }
        fn gui_status_text(&mut self) -> Result<String, String> {
            Ok("sb_ready".into())
        }
        fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
            Ok(vec![WindowInfo {
                id: 7777,
                title: self.title.clone(),
                class: "AutoHotkeyGUI".into(),
                active: false,
                exe: "ahk.exe".into(),
                pid: 4242,
                text: "hello".into(),
            }])
        }
        fn window_pid(&mut self, title: &str) -> Result<Option<i64>, String> {
            self.last_win_title = title.to_string();
            Ok((title == "ahk_id 7777").then_some(4242))
        }
        fn control_text(&mut self, control: &str, title: &str) -> Result<ControlAnswer, String> {
            self.last_control_arg = control.to_string();
            self.last_win_title = title.to_string();
            Ok(ControlAnswer::Found("edited".into()))
        }
        fn control_visible(&mut self, control: &str, title: &str) -> Result<ControlFlag, String> {
            self.last_control_arg = control.to_string();
            self.last_win_title = title.to_string();
            Ok(ControlFlag::Yes)
        }
        fn always_on_top(&mut self, _win: &WindowInfo) -> Result<Option<bool>, String> {
            Ok(Some(false))
        }
        fn window_enabled(&mut self, _win: &WindowInfo) -> Result<Option<bool>, String> {
            Ok(Some(true))
        }
    }
    impl WindowsChange for Track4Desktop {
        fn gui_open(&mut self, title: &str) -> Result<u64, String> {
            self.title = title.to_string();
            Ok(7777)
        }
        fn gui_add(&mut self, _handle: u64, _kind: &str, _text: &str) -> Result<(u64, String), String> {
            Ok((1, "Edit1".into()))
        }
        fn gui_title(&mut self, _hwnd: u64, title: Option<&str>) -> Result<String, String> {
            if let Some(t) = title {
                self.title = t.to_string();
            }
            Ok(self.title.clone())
        }
        fn control_set_text(&mut self, control: &str, title: &str, _text: &str) -> Result<ControlEdit, String> {
            self.last_control_arg = control.to_string();
            self.last_win_title = title.to_string();
            Ok(ControlEdit::Done)
        }
        fn set_window_region(
            &mut self,
            _window: &WindowInfo,
            _region: &ahk::desktop::WindowRegion,
        ) -> Result<(), String> {
            Ok(())
        }
        fn gui_option(&mut self, _opt: &str, _on: bool) -> Result<(), String> {
            Ok(())
        }
        fn post_a_message(&mut self, _win: i64, _msg: i64, _w: i64, _l: i64) -> Result<(), String> {
            Ok(())
        }
    }

    let source = concat!(
        "g := Gui(, \"ProbeT4\")\n",
        "ed := g.Add(\"Edit\", \"w100\", \"init\")\n",
        "spec := \"ahk_id \" g.Hwnd\n",
        "pid := WinGetPID(spec)\n",
        "pname := WinGetProcessName(spec)\n",
        "WinSetTransparent(180, spec)\n",
        "WinRedraw(spec)\n",
        "WinSetRegion(\"0-0 w100 h80\", spec)\n",
        "WinSetRegion(, spec)\n",
        "sb := StatusBarGetText(1, spec)\n",
        "WinSetTitle(\"RenamedT4\", spec)\n",
        "ttl := WinGetTitle(spec)\n",
        "ch := ControlGetHwnd(ed, spec)\n",
        "ControlSetText(\"next\", ed, spec)\n",
        "ct := ControlGetText(ed, spec)\n",
        "cv := ControlGetVisible(ed, spec)\n",
        "EditPaste(\"!\", ed)\n",
        "pm := PostMessage(0, 0, 0, ed, spec)\n",
        "pmt := Type(pm)\n",
        "try aot := WinGetAlwaysOnTop(spec)\n",
        "catch Any as e1\n",
        "    aot := Type(e1)\n",
        "try ena := WinGetEnabled(spec)\n",
        "catch Any as e2\n",
        "    ena := Type(e2)\n",
    );

    for (dialect, exp_aot, exp_ena) in [
        (ahk::dialect::v2(), "UnsetError", "UnsetError"),
        (V2_1(), "0", "1"),
    ] {
        let mut desktop = Track4Desktop::default();
        let statements = ahk::parse_with(source, dialect).expect("track4 script parses");
        let report = Runtime::new(&mut desktop, Duration::from_secs(5))
            .with_dialect(dialect)
            .run(&statements);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.variables.get("pid").map(|v| v.to_text()), Some("4242".into()));
        assert_eq!(report.variables.get("pname").map(|v| v.to_text()), Some("proc_4242.exe".into()));
        assert_eq!(desktop.opacity, Some(180));
        assert_eq!(report.variables.get("sb").map(|v| v.to_text()), Some("sb_ready".into()));
        assert_eq!(report.variables.get("ttl").map(|v| v.to_text()), Some("RenamedT4".into()));
        assert_eq!(report.variables.get("ch").map(|v| v.to_text()), Some("9001".into()));
        assert_eq!(report.variables.get("ct").map(|v| v.to_text()), Some("edited".into()));
        assert_eq!(report.variables.get("cv").map(|v| v.to_text()), Some("1".into()));
        assert_eq!(desktop.pasted, "!");
        assert_eq!(desktop.last_control_arg, "9001");
        assert_eq!(desktop.last_win_title, "ahk_id 7777");
        assert_eq!(report.variables.get("pmt").map(|v| v.to_text()), Some("String".into()));
        assert_eq!(report.variables.get("pm").map(|v| v.to_text()), Some(String::new()));
        assert_eq!(report.variables.get("aot").map(|v| v.to_text()), Some(exp_aot.into()));
        assert_eq!(report.variables.get("ena").map(|v| v.to_text()), Some(exp_ena.into()));
    }
}

#[test]
fn track5_v2_and_v21_gui_and_menu_parity() {
    use ahk::desktop::{
        Clipboard, Com, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
        Pointer, Processes, Screen, Sound, Timers, TitleMatch, WindowGeometry, Windows,
        WindowsChange, WindowsRead,
    };
    use ahk::Runtime;
    use std::time::Duration;

    #[derive(Default)]
    struct Track5Desktop {
        controls: u64,
        ddl_text: String,
        lv_opts: String,
        flashed: Option<bool>,
        title: String,
    }

    impl Desktop for Track5Desktop {}
    impl Pictures for Track5Desktop {}
    impl Network for Track5Desktop {}
    impl Sound for Track5Desktop {}
    impl Machine for Track5Desktop {}
    impl Dialogs for Track5Desktop {}
    impl Files for Track5Desktop {}
    impl Clipboard for Track5Desktop {}
    impl Timers for Track5Desktop {}
    impl Screen for Track5Desktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Processes for Track5Desktop {
        fn run(&mut self, _c: &str, _w: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for Track5Desktop {}
    impl Keyboard for Track5Desktop {
        fn type_text(&mut self, _t: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _n: &str, _m: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for Track5Desktop {
        fn click(&mut self, _x: i64, _y: i64, _b: &str, _c: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Hotkeys for Track5Desktop {}
    impl Com for Track5Desktop {}
    impl Windows for Track5Desktop {}
    impl WindowsRead for Track5Desktop {
        fn carries_the_gui(&mut self) -> bool {
            true
        }
        fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
            Ok(Vec::new())
        }
        fn window_geometry(
            &mut self,
            _title: &str,
            _mode: TitleMatch,
        ) -> Result<Option<WindowGeometry>, String> {
            Ok(None)
        }
        fn menu_handle(&mut self, menu: u64) -> Result<i64, String> {
            Ok(50_000 + menu as i64)
        }
        fn gui_handle(&mut self, number: u64) -> Result<i64, String> {
            Ok(80_000 + number as i64)
        }
        fn gui_window_geometry(
            &mut self,
            handle: u64,
            client: bool,
        ) -> Result<Option<WindowGeometry>, String> {
            if handle == 0 {
                return Ok(None);
            }
            if client {
                Ok(Some(WindowGeometry {
                    x: 128,
                    y: 171,
                    width: 220,
                    height: 130,
                }))
            } else {
                Ok(Some(WindowGeometry {
                    x: 120,
                    y: 140,
                    width: 236,
                    height: 169,
                }))
            }
        }
    }
    impl WindowsChange for Track5Desktop {
        fn menu_create(&mut self) -> Result<u64, String> {
            Ok(11)
        }
        fn menu_add(&mut self, _menu: u64, _name: &str, _callback: &str) -> Result<(), String> {
            Ok(())
        }
        fn gui_open(&mut self, title: &str) -> Result<u64, String> {
            self.title = title.to_string();
            Ok(70_001)
        }
        fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
            self.controls += 1;
            if kind.eq_ignore_ascii_case("ddl") {
                self.ddl_text = text.to_string();
            }
            Ok((self.controls, format!("{kind}{}", self.controls)))
        }
        fn gui_add_with_options(
            &mut self,
            handle: u64,
            kind: &str,
            _name: &str,
            text: &str,
            _style: ahk::desktop::TheStyleOfTheV1,
            _place: ahk::desktop::ThePlaceOfTheV1,
        ) -> Result<(u64, String), String> {
            self.gui_add(handle, kind, text)
        }
        fn gui_list_add_with_options(
            &mut self,
            _number: u64,
            options: &str,
            _cells: &[String],
        ) -> Result<i64, String> {
            self.lv_opts = options.to_string();
            Ok(1)
        }
        fn gui_window_is_shown(
            &mut self,
            _h: u64,
            _x: Option<i64>,
            _y: Option<i64>,
            _w: Option<i64>,
            _ht: Option<i64>,
            _hide: bool,
            _m: &str,
            _c: (bool, bool),
        ) -> Result<(), String> {
            Ok(())
        }
        fn gui_flash(&mut self, _handle: u64, blink: bool) -> Result<(), String> {
            self.flashed = Some(blink);
            Ok(())
        }
        fn gui_hide(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn gui_destroy(&mut self, _handle: u64) -> Result<(), String> {
            Ok(())
        }
    }

    let source = concat!(
        "g := Gui(, \"T5\")\n",
        "e := g.Add(\"Edit\", \"w100\", \"hi\")\n",
        "dd := g.Add(\"DDL\", \"w100\", [\"a\", \"b\", \"c\"])\n",
        "lv := g.Add(\"ListView\", \"w120 h60\", [\"C1\", \"C2\"])\n",
        "lv.Add(\"Select\", \"Alpha\", \"1\")\n",
        "sv := g.Show(\"Hide\")\n",
        "hv := g.Hide()\n",
        "g.Flash(0)\n",
        "g.GetPos(&gx, &gy, &gw, &gh)\n",
        "g.GetClientPos(&cx, &cy, &cw, &ch)\n",
        "pos := gx \",\" gy \",\" gw \",\" gh \"|\" cx \",\" cy \",\" cw \",\" ch\n",
        "one := \"\"\n",
        "for c in g\n",
        "    one .= c.Type \",\"\n",
        "two := \"\"\n",
        "for k, v in g\n",
        "    two .= (k == v.Hwnd ? 1 : 0) \":\" v.Type \",\"\n",
        "gfh1 := GuiFromHwnd(g.Hwnd) == g\n",
        "gfh2 := GuiFromHwnd(e.Hwnd, true) == g\n",
        "cfh := GuiCtrlFromHwnd(e.Hwnd) == e\n",
        "m := Menu()\n",
        "m.Add(\"Item\", (*) => 0)\n",
        "mfh := MenuFromHandle(m.Handle) == m\n",
        "try {\n",
        "    MsgBox(\"hi\", \"t\", \"BadOpt999\")\n",
        "    mb := \"NOERR\"\n",
        "} catch ValueError as err {\n",
        "    mb := err.Message\n",
        "}\n",
        "try {\n",
        "    MenuSelect(\"ahk_class NeverMatch999\", , \"File\")\n",
        "    ms := \"NOERR\"\n",
        "} catch TargetError as err {\n",
        "    ms := Type(err)\n",
        "}\n",
        "dv := g.Destroy()\n",
    );

    for dialect in [ahk::dialect::v2(), V2_1()] {
        let mut desktop = Track5Desktop::default();
        let statements = ahk::parse_with(source, dialect).expect("track5 script parses");
        let report = Runtime::new(&mut desktop, Duration::from_secs(5))
            .with_dialect(dialect)
            .run(&statements);
        assert!(report.ok, "{:?}", report.error);
        // Measured on the official v2.0.33 and v2.1-alpha.40 (ahk-mcp,
        // 2026-12-20): `Show`, `Hide` and `Destroy` answer the empty string.
        for name in ["sv", "hv", "dv"] {
            assert_eq!(
                report.variables.get(name).map(|value| value.to_text()),
                Some("".into()),
                "{name}"
            );
        }
        assert_eq!(desktop.ddl_text, "a|b|c");
        assert_eq!(desktop.lv_opts, "Select");
        assert_eq!(desktop.flashed, Some(false));
        assert_eq!(
            report.variables.get("pos").map(|v| v.to_text()),
            Some("120,140,236,169|128,171,220,130".into())
        );
        assert_eq!(
            report.variables.get("one").map(|v| v.to_text()),
            Some("Edit,DDL,ListView,".into())
        );
        assert_eq!(
            report.variables.get("two").map(|v| v.to_text()),
            Some("1:Edit,1:DDL,1:ListView,".into())
        );
        assert_eq!(report.variables.get("gfh1").map(|v| v.to_text()), Some("1".into()));
        assert_eq!(report.variables.get("gfh2").map(|v| v.to_text()), Some("1".into()));
        assert_eq!(report.variables.get("cfh").map(|v| v.to_text()), Some("1".into()));
        assert_eq!(report.variables.get("mfh").map(|v| v.to_text()), Some("1".into()));
        assert_eq!(
            report.variables.get("mb").map(|v| v.to_text()),
            Some("Invalid option.".into())
        );
        assert_eq!(
            report.variables.get("ms").map(|v| v.to_text()),
            Some("TargetError".into())
        );
    }
}

#[test]
fn propref_byref_builtin_and_prototype_parity() {
    let source = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "class Holder {\n",
        "    val := 100\n",
        "    p {\n",
        "        get => this.val\n",
        "        set => this.val := value * 2\n",
        "    }\n",
        "}\n",
        "bump(&r) {\n",
        "    r := r + 5\n",
        "}\n",
        "add_in_place(&r) {\n",
        "    r += 10\n",
        "    return Type(&r) \":\" IsSet(r)\n",
        "}\n",
        "h := Holder()\n",
        "pr := PropRef(h, \"p\")\n",
        "v1 := %pr%\n",
        "%pr% := 20\n",
        "v2 := h.val\n",
        "bump(pr)\n",
        "v3 := h.val\n",
        "meta := add_in_place(pr)\n",
        "v4 := h.val\n",
        "box := {c: 0}\n",
        "rep := StrReplace(\"ababa\", \"a\", \"x\", , PropRef(box, \"c\"))\n",
        "MsgBox v1 \"|\" v2 \"|\" v3 \"|\" v4 \"|\" meta \"|\" rep \":\" box.c\n",
        "MsgBox (pr is VarRef) \"|\" (pr is Object) \"|\" PropRef.Prototype.Base.__Class \"|\" HasProp(pr, \"__Value\") \"|\" ObjHasOwnProp(PropRef.Prototype, \"__Value\")\n",
    );
    assert_eq!(
        the_output(source),
        vec!["100|40|90|200|PropRef:1|xbxbx:3", "0|0|Any|1|1"]
    );
}

#[test]
fn module_builtin_emits_no_unassigned_warning_in_v21() {
    let source = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "#Module M1\n",
        "x := 1\n",
        "#Module __Main\n",
        "#Import M1\n",
        "MsgBox Type(M1) \"|\" (M1 is Module)\n",
    );
    let mut desktop = Fake;
    let statements = ahk::parse_with(source, V2_1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(V2_1())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert!(
        report.warnings.is_empty(),
        "unexpected warnings for built-in Module in v2.1: {:?}",
        report.warnings
    );
    assert_eq!(report.output, vec!["Module|1"]);
}

#[test]
fn direct_hwnd_and_gui_object_bypass_detect_hidden_windows() {
    use ahk::desktop::{
        Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
        Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
    };

    #[derive(Default)]
    struct HiddenWinDesktop;
    impl Desktop for HiddenWinDesktop {}
    impl Pictures for HiddenWinDesktop {}
    impl Network for HiddenWinDesktop {}
    impl Sound for HiddenWinDesktop {}
    impl Machine for HiddenWinDesktop {}
    impl Dialogs for HiddenWinDesktop {}
    impl Files for HiddenWinDesktop {}
    impl Clipboard for HiddenWinDesktop {}
    impl Timers for HiddenWinDesktop {}
    impl Screen for HiddenWinDesktop {
        fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _f: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok("#000000".into())
        }
    }
    impl Processes for HiddenWinDesktop {
        fn run(&mut self, _c: &str, _w: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for HiddenWinDesktop {}
    impl Keyboard for HiddenWinDesktop {
        fn type_text(&mut self, _t: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn press_key(&mut self, _n: &str, _m: &[String]) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Pointer for HiddenWinDesktop {
        fn click(&mut self, _x: i64, _y: i64, _b: &str, _c: u32) -> Result<String, String> {
            Ok(String::new())
        }
    }
    impl Hotkeys for HiddenWinDesktop {}
    impl Com for HiddenWinDesktop {}
    impl Windows for HiddenWinDesktop {}
    impl WindowsChange for HiddenWinDesktop {}
    impl WindowsRead for HiddenWinDesktop {
        fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
            // Simulate DetectHiddenWindows(false): hidden window 7777 is omitted
            // from the visible top-level window listing.
            Ok(Vec::new())
        }
        fn window_by_id(&mut self, id: i64) -> Option<ahk::desktop::WindowInfo> {
            if id == 7777 {
                Some(ahk::desktop::WindowInfo {
                    id: 7777,
                    title: "HiddenGui".to_string(),
                    class: "AutoHotkeyGUI".to_string(),
                    ..Default::default()
                })
            } else {
                None
            }
        }
        fn always_on_top(&mut self, _window: &ahk::desktop::WindowInfo) -> Result<Option<bool>, String> {
            Ok(Some(false))
        }
        fn window_enabled(&mut self, window: &ahk::desktop::WindowInfo) -> Result<Option<bool>, String> {
            Ok(Some(window.id == 7777))
        }
    }

    let source = concat!(
        "g := {Hwnd: 7777}\n",
        "e_obj := WinExist(g)\n",
        "e_int := WinExist(7777)\n",
        "e_str := WinExist(\"ahk_id 7777\")\n",
        "t_obj := WinGetTitle(g)\n",
        "t_int := WinGetTitle(7777)\n",
        "aot := WinGetAlwaysOnTop(g)\n",
        "en := WinGetEnabled(g)\n",
        "MsgBox e_obj \"|\" e_int \"|\" e_str \"|\" t_obj \"|\" t_int \"|\" aot \"|\" en\n",
    );
    let mut desktop = HiddenWinDesktop;
    let statements = ahk::parse_with(source, V2_1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(V2_1())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7777|7777|0|HiddenGui|HiddenGui|0|1"]);
}

/// Measured on official AutoHotkey v2.1-alpha.40:
/// - Unknown/unset struct field types (e.g. `NoSuchType`, `u8`) throw `UnsetError`
///   rather than silently returning `ObjGetDataSize == 0`.
/// - Non-struct classes (`class Plain {}`, `Array`) throw `ValueError: Parameter #3 invalid.`.
/// - Variable aliases holding a struct class (`MyT := Int32`) resolve cleanly.
/// - Top-level `#StructPack 1`/`2` packs subsequent structs, bare `#StructPack` and
///   `#StructPack 0` reset to natural alignment, and in-body `#StructPack` is scoped.
#[test]
fn v21_struct_field_validation_aliases_and_top_level_structpack() {
    let source = concat!(
        "MyT := Int32\n",
        "struct AliasS {\n",
        "    a : MyT\n",
        "}\n",
        "as_inst := AliasS()\n",
        "as_inst.a := 7\n",
        "#StructPack 1\n",
        "struct Packed1 {\n",
        "    a : UInt8\n",
        "    b : Int32\n",
        "}\n",
        "#StructPack 2\n",
        "struct Packed2 {\n",
        "    a : UInt8\n",
        "    b : Int32\n",
        "}\n",
        "#StructPack\n",
        "struct NaturalS {\n",
        "    a : UInt8\n",
        "    b : Int32\n",
        "}\n",
        "struct ScopedS {\n",
        "    #StructPack 1\n",
        "    a : UInt8\n",
        "    b : Int32\n",
        "}\n",
        "struct AfterScoped {\n",
        "    a : UInt8\n",
        "    b : Int32\n",
        "}\n",
        "class Plain {\n",
        "}\n",
        "struct BadNonStruct {\n",
        "    a : Plain\n",
        "}\n",
        "struct BadUnknown {\n",
        "    a : NoSuchType\n",
        "}\n",
        "e1 := \"\"\n",
        "try BadNonStruct()\n",
        "catch as e\n",
        "    e1 := Type(e) \":\" e.Message\n",
        "e2 := \"\"\n",
        "try BadUnknown()\n",
        "catch as e\n",
        "    e2 := Type(e) \":\" e.Message\n",
        "MsgBox ObjGetDataSize(as_inst) \":\" as_inst.a \"|\" ObjGetDataSize(Packed1()) \"|\" ObjGetDataSize(Packed2()) \"|\" ObjGetDataSize(NaturalS()) \"|\" ObjGetDataSize(ScopedS()) \"|\" ObjGetDataSize(AfterScoped()) \"|\" e1 \"|\" e2\n",
    );
    assert_eq!(
        the_output(source),
        vec![
            "4:7|5|6|8|5|8|ValueError:Parameter #3 invalid.|UnsetError:This local variable has not been assigned a value."
        ]
    );
}

/// Measured on AutoHotkey v2.1-alpha.40:
/// - `Pt.Ptr` inherits from `Struct.Ptr` (`p is Struct.Ptr == 1`, `Pt.Ptr.Base == Struct.Ptr == 1`,
///   `p is Struct == 1`, `p is Pt == 0`).
/// - `IsSetRef(propref)` rejects `PropRef` with
///   `TypeError: Parameter #1 of IsSetRef requires a VarRef, but received a PropRef.`.
#[test]
fn v21_struct_ptr_inheritance_and_issetref_propref_typeerror() {
    let source = concat!(
        "struct Pt {\n",
        "    x : Int32\n",
        "    y : Int32\n",
        "}\n",
        "p := Pt.Ptr()\n",
        "err := \"\"\n",
        "o := {k: 1}\n",
        "pr := &o.k\n",
        "try IsSetRef(pr)\n",
        "catch Any as e\n",
        "    err := Type(e) \":\" e.Message\n",
        "MsgBox (p is Pt.Ptr) \"|\" (p is Struct.Ptr) \"|\" (p is Struct) \"|\" (p is Any) \"|\" (p is Pt) \"|\" (Pt.Ptr.Base == Struct.Ptr) \"|\" err\n",
    );
    assert_eq!(
        the_output(source),
        vec![
            "1|1|1|1|0|1|TypeError:Parameter #1 of IsSetRef requires a VarRef, but received a PropRef."
        ]
    );
}
