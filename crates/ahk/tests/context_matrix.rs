//! Regression suite covering root-cause parity clusters discovered by
//! `scripts/bug-hunt/context_matrix.py` across AutoHotkey v2.0.33 and v2.1-alpha.40.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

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

fn run_with(dialect: &'static dyn ahk::dialect::Dialect, source: &str) -> Report {
    let statements = ahk::parse_with(source, dialect).expect("script should parse");
    let mut desktop = Fake;
    Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements)
}

fn out_v2(source: &str) -> Vec<String> {
    let report = run_with(dialect::v2(), source);
    assert!(report.ok, "{source}: {:?}", report.error);
    report.output
}

fn out_v21(source: &str) -> Vec<String> {
    let report = run_with(dialect::v2_1(), source);
    assert!(report.ok, "{source}: {:?}", report.error);
    report.output
}

#[test]
fn builtin_metadata_variadic_and_v21_arities_match_oracle() {
    let probe = concat!(
        "for fn in [ComCall, DllCall, Format, Max, Min, NumPut, ObjBindMethod]\n",
        "    MsgBox fn.Name \"|\" fn.MinParams \"|\" fn.MaxParams \"|\" fn.IsVariadic \"|\" fn.IsBuiltIn\n",
    );
    let expected = vec![
        "ComCall|2|2|1|1",
        "DllCall|1|1|1|1",
        "Format|1|1|1|1",
        "Max|1|1|1|1",
        "Min|1|1|1|1",
        "NumPut|3|3|1|1",
        "ObjBindMethod|1|1|1|1",
    ];
    assert_eq!(out_v2(probe), expected);
    assert_eq!(out_v21(probe), expected);

    let v21_arities = concat!(
        "for fn in [ControlGetPos, ControlMove, ListViewGetContent, MenuSelect, MouseClickDrag, Throw, WinGetAlwaysOnTop, WinGetEnabled]\n",
        "    MsgBox fn.Name \"|\" fn.MinParams \"|\" fn.MaxParams \"|\" fn.IsVariadic \"|\" fn.IsBuiltIn\n",
    );
    assert_eq!(
        out_v21(v21_arities),
        vec![
            "ControlGetPos|5|9|0|1",
            "ControlMove|5|9|0|1",
            "ListViewGetContent|2|6|0|1",
            "MenuSelect|3|11|0|1",
            "MouseClickDrag|5|7|0|1",
            "Throw|0|0|1|1",
            "WinGetAlwaysOnTop|0|4|0|1",
            "WinGetEnabled|0|4|0|1",
        ]
    );
}

#[test]
fn method_and_prototype_metadata_match_oracle() {
    let common = concat!(
        "m1 := File.Prototype.GetMethod(\"Read\")\n",
        "m2 := Array.Prototype.GetMethod(\"Push\")\n",
        "m3 := Array.Prototype.GetMethod(\"InsertAt\")\n",
        "m4 := Array.Prototype.GetMethod(\"__New\")\n",
        "m5 := Func.Prototype.GetMethod(\"Bind\")\n",
        "m6 := Map.Prototype.GetMethod(\"Set\")\n",
        "m7 := Class.GetMethod(\"Call\")\n",
        "m8 := Class.Prototype.GetMethod(\"__Init\")\n",
        "m9 := Enumerator.Prototype.GetMethod(\"Call\")\n",
        "m10 := Gui.Prototype.GetMethod(\"Add\")\n",
        "m11 := Gui.ListView.Prototype.GetMethod(\"Modify\")\n",
        "m12 := InputHook.Prototype.GetMethod(\"KeyOpt\")\n",
        "for m in [m1, m2, m3, m4, m5, m6, m7, m8, m9, m10, m11, m12]\n",
        "    MsgBox m.MinParams \"|\" m.MaxParams \"|\" m.IsVariadic \"|\" m.IsBuiltIn\n",
        "MsgBox Class.Prototype.HasProp(\"Base\") \"|\" Object.Prototype.HasProp(\"Base\")",
        " \"|\" ClipboardAll.Prototype.HasProp(\"Ptr\") \"|\" ClipboardAll.Prototype.HasProp(\"Size\")",
        " \"|\" ComValue.Prototype.HasProp(\"Ptr\") \"|\" ComValue.Prototype.HasMethod(\"Ptr\")\n",
    );
    assert_eq!(
        out_v2(common),
        vec![
            "1|2|0|1",
            "1|1|1|1",
            "2|2|1|1",
            "1|1|1|1",
            "1|1|1|1",
            "1|1|1|1",
            "1|1|1|1",
            "1|1|0|1",
            "1|1|1|1",
            "2|4|0|1",
            "2|3|1|1",
            "3|3|0|1",
            "1|1|1|1|1|0",
        ]
    );
    assert_eq!(
        out_v21(common),
        vec![
            "1|2|0|1",
            "1|1|1|1",
            "2|2|1|1",
            "1|1|1|1",
            "1|1|1|1",
            "1|1|1|1",
            "0|2|1|1",
            "1|1|0|1",
            "1|1|1|1",
            "2|4|0|1",
            "2|3|1|1",
            "3|3|0|1",
            "1|1|1|1|1|0",
        ]
    );

    let v21_only = concat!(
        "e := Error.Prototype.GetMethod(\"Show\")\n",
        "g := Gui.Prototype.GetMethod(\"OnMessage\")\n",
        "ed := Gui.Edit.Prototype.GetMethod(\"SetCue\")\n",
        "cb := Gui.ComboBox.Prototype.GetMethod(\"SetCue\")\n",
        "op := Object.Prototype.GetMethod(\"Props\")\n",
        "for m in [e, g, ed, cb, op]\n",
        "    MsgBox m.MinParams \"|\" m.MaxParams \"|\" m.IsVariadic \"|\" m.IsBuiltIn\n",
        "MsgBox Gui.Prototype.HasProp(\"FontHandle\") \"|\" Gui.Prototype.HasMethod(\"OnMessage\")\n",
    );
    assert_eq!(
        out_v21(v21_only),
        vec!["1|3|0|1", "3|4|0|1", "2|3|0|1", "2|2|0|1", "1|1|0|1", "1|1"]
    );
}

#[test]
fn class_metadata_varref_and_any_base_match_oracle() {
    let src = "MsgBox Type(Any) \"|\" Any.Prototype.__Class \"|\" ObjGetBase(Any).__Class \"|\" (ObjGetBase(Any) == Class.Prototype)";
    assert_eq!(out_v2(src), vec!["Class|Any|Class|1"]);
    assert_eq!(out_v21(src), vec!["Class|Any|Class|1"]);
    assert_eq!(out_v21("MsgBox VarRef.Prototype.__Class"), vec!["VarRef"]);
}

#[test]
fn ver_compare_prerelease_numeric_identifiers() {
    let src = concat!(
        "MsgBox (VerCompare(\"2.1-alpha.40\", \"2.1-alpha.9\") > 0)",
        " \"|\" VerCompare(\"2.0\", \"2.0.0\")",
        " \"|\" (VerCompare(\"2.1-alpha.1\", \"2.1-beta\") < 0)",
        " \"|\" (VerCompare(\"2.1-alpha\", \"2.1-alpha.1\") < 0)\n",
    );
    assert_eq!(out_v2(src), vec!["1|0|1|1"]);
    assert_eq!(out_v21(src), vec!["1|0|1|1"]);
}

#[test]
fn obj_bind_method_invokes_defineprop_call_across_contexts() {
    let src = concat!(
        "obj := {v: 5}\n",
        "obj.DefineProp(\"Inc\", {call: (this, d := 1) => this.v + d})\n",
        "bf := ObjBindMethod(obj, \"Inc\", 4)\n",
        "cl := () => bf()\n",
        "acc := 0\n",
        "Loop 2\n",
        "    acc := bf()\n",
        "MsgBox bf() \"|\" cl() \"|\" acc\n",
    );
    assert_eq!(out_v2(src), vec!["9|9|9"]);
    assert_eq!(out_v21(src), vec!["9|9|9"]);
}

#[test]
fn error_shapes_and_boundfunc_omitted_required_param() {
    let src = concat!(
        "try\n    NumGet(Buffer(2), 0, \"Int\")\ncatch as e1\n    MsgBox e1.__Class \"|\" e1.What\n",
        "Loop 2 {\n    try\n        NumGet(Buffer(2), 0, \"Int\")\n    catch as e2\n        r := e2.__Class \"|\" e2.What\n}\n",
        "MsgBox r\n",
        "try\n    SubStr.Bind(\"abcdef\", , 2)()\ncatch as e3\n    MsgBox e3.__Class\n",
    );
    let expected = vec!["ValueError|NumGet", "ValueError|NumGet", "Error"];
    assert_eq!(out_v2(src), expected);
    assert_eq!(out_v21(src), expected);

    let cb = "try\n    CallbackCreate(\"not_a_func\")\ncatch as e\n    MsgBox e.__Class \"|\" e.What\n";
    assert_eq!(out_v2(cb), vec!["TypeError|CallbackCreate"]);
    assert_eq!(out_v21(cb), vec!["TypeError|CallbackCreate"]);
}

#[test]
fn v21_compat_vs_strict_unset_and_varref_and_fat_arrow() {
    let compat = concat!(
        "_RetUnset() => unset\n",
        "a := [unset]\n",
        "s1 := IsSet(a.Pop())\n",
        "a2 := [unset]\n",
        "c1 := a2.Pop() ?? \"U\"\n",
        "a3 := [unset]\n",
        "v1 := a3.Pop()\n",
        "o := {p: 1}\n",
        "s2 := IsSet(o.DeleteProp(\"missing\"))\n",
        "v2 := o.DeleteProp(\"missing\")\n",
        "s3 := IsSet(ObjGetBase(Any.Prototype))\n",
        "v3 := ObjGetBase(Any.Prototype)\n",
        "err := \"none\"\n",
        "try\n    _x := _RetUnset()\ncatch as e\n    err := e.__Class\n",
        "MsgBox s1 \"|\" c1 \"|\" Type(v1) \"|\" s2 \"|\" Type(v2) \"|\" s3 \"|\" Type(v3) \"|\" err\n",
    );
    assert_eq!(out_v21(compat), vec!["0|U|String|0|String|0|String|UnsetError"]);

    let strict = concat!(
        "#Requires AutoHotkey >=2.1-alpha\n",
        "VoidFn() {\n}\n",
        "UnsetFn() {\n    return unset\n}\n",
        "fnVoid := () => VoidFn()\n",
        "fnVoid()\n",
        "isVoid := IsSet(fnVoid())\n",
        "eUnset := \"none\"\n",
        "try {\n    fnUnset := () => UnsetFn()\n    fnUnset()\n} catch as e\n    eUnset := e.__Class\n",
        "m := \"keep\"\n",
        "ok := RegExMatch(\"abc\", \"\\d+\", &m)\n",
        "mRead := \"noerr\"\n",
        "try {\n    _z := m\n} catch as e\n    mRead := e.__Class\n",
        "keep2 := \"orig\"\n",
        "try\n    RegExMatch(\"abc\", \"[bad\", &keep2)\ncatch\n{\n}\n",
        "MsgBox isVoid \"|\" eUnset \"|\" ok \"|\" IsSet(m) \"|\" mRead \"|\" IsSet(keep2)\n",
    );
    assert_eq!(out_v21(strict), vec!["0|UnsetError|0|0|UnsetError|0"]);
}
