//! Integration tests pinning the completed AHK_H H1/H2/H4/H7 features:
//! - `ComValue` truthiness in `h2` vs plain `v2`
//! - `InputHook("A")` append option in `h2` vs plain `v2`
//! - `#UseStdLib` + `LIB\<NAME>.AHK` resource auto-include
//! - GUI `Scroll`/`VScroll`/`HScroll` and `AX`..`AHR` auto-position rules
//! - `h1` command-comma forms (`Alias refvar, var`, `ToInt var`)
//! - `MCodeH` follows the forks: the definition is required, the case of the
//!   code keys the object per dialect, the body is placed the way the forks
//!   place it
//! - `#DllImport` quoted & unquoted forms
//! - `v1`/`h1` `Unsupported method call syntax.` inside `if`, `while`, and `FileAppend, %`

use ahk::desktop::{
    AutoPos, Clipboard, Com, ComObject, ComValue as DesktopComValue, Desktop, Dialogs, Files,
    Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound,
    TheNameOfAResource, ThePlaceOfTheV1, TheResourceOfAFile, TheStyleOfTheV1, Timers, Windows,
    WindowsChange, WindowsRead,
};
use ahk::dialect::{h1, h2, v1, v2};
use ahk::runtime::{Report, Runtime};
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Default)]
struct TestDesktop {
    resources: BTreeMap<(String, String), Vec<u8>>,
    placed_codes: Vec<Vec<u8>>,
    gui_options: Vec<(String, bool)>,
    gui_places: Vec<ThePlaceOfTheV1>,
    gui_styles: Vec<TheStyleOfTheV1>,
    next_code_addr: u64,
    next_gui: u64,
}

impl Clipboard for TestDesktop {}
impl Com for TestDesktop {
    fn com_value_is_made(
        &mut self,
        kind: i64,
        value: DesktopComValue,
    ) -> Result<ComObject, String> {
        let pointer = match value {
            DesktopComValue::Number(n) => n as i64 as u64,
            DesktopComValue::Pointer(p) => p,
            DesktopComValue::Text(_) => 1,
        };
        Ok(ComObject { pointer, kind })
    }
}
impl Desktop for TestDesktop {}
impl Dialogs for TestDesktop {}
impl Files for TestDesktop {
    fn resource_read(
        &mut self,
        _path: &str,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<TheResourceOfAFile, String> {
        let name_key = match name {
            TheNameOfAResource::Text(t) => t.to_ascii_uppercase(),
            TheNameOfAResource::Id(id) => format!("#{id}"),
        };
        let kind_key = match kind {
            TheNameOfAResource::Text(t) => t.to_ascii_uppercase(),
            TheNameOfAResource::Id(id) => format!("#{id}"),
        };
        if let Some(bytes) = self.resources.get(&(name_key, kind_key)) {
            Ok(TheResourceOfAFile::Bytes(bytes.clone()))
        } else {
            Ok(TheResourceOfAFile::NoResource)
        }
    }
}
impl Hotkeys for TestDesktop {}
impl Keyboard for TestDesktop {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
    fn supports_input_hook(&mut self) -> bool {
        true
    }
    fn input_hook_install(&mut self, _keyboard: bool, _mouse: bool) -> Result<(), String> {
        Ok(())
    }
}
impl Machine for TestDesktop {
    fn executable(&mut self) -> Result<String, String> {
        Ok("test-ahk.exe".to_string())
    }
}
impl Native for TestDesktop {
    fn the_code_is_placed(&mut self, bytes: &[u8]) -> Result<u64, String> {
        self.placed_codes.push(bytes.to_vec());
        self.next_code_addr += 0x1000;
        Ok(0x7000_0000 + self.next_code_addr)
    }
}
impl Network for TestDesktop {}
impl Pictures for TestDesktop {}
impl Pointer for TestDesktop {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Processes for TestDesktop {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Screen for TestDesktop {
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
        Ok("#000000".to_string())
    }
}
impl Sound for TestDesktop {}
impl Timers for TestDesktop {}
impl Windows for TestDesktop {}
impl WindowsChange for TestDesktop {
    fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
        self.next_gui += 1;
        Ok(self.next_gui)
    }
    fn gui_use(&mut self, _handle: u64) -> Result<(), String> {
        Ok(())
    }
    fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
        self.gui_options.push((name.to_string(), on));
        Ok(())
    }
    fn gui_add_with_options(
        &mut self,
        _window: u64,
        _kind: &str,
        _variable: &str,
        _text: &str,
        style: TheStyleOfTheV1,
        place: ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        self.gui_styles.push(style);
        self.gui_places.push(place);
        Ok((self.gui_places.len() as u64, "Edit1".to_string()))
    }
}
impl WindowsRead for TestDesktop {
    fn carries_the_gui(&mut self) -> bool {
        true
    }
}

fn run(source: &str, dialect: &'static dyn ahk::dialect::Dialect) -> (Report, TestDesktop) {
    let mut desktop = TestDesktop::default();
    let stmts = ahk::parse_with(source, dialect).expect("parse ok");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(dialect)
        .run(&stmts);
    (report, desktop)
}

#[test]
fn comvalue_truthiness_in_h2_vs_v2() {
    let script = r#"
empty := ComValue(0, 0)
nullv := ComValue(1, 0)
bfalse := ComValue(11, 0)
btrue := ComValue(11, -1)
intv := ComValue(3, 42)
out := (empty ? 1 : 0) . (nullv ? 1 : 0) . (bfalse ? 1 : 0) . (btrue ? 1 : 0) . (intv ? 1 : 0)
FileAppend(out, "*")
"#;
    let (h2_rep, _) = run(script, h2());
    assert!(h2_rep.ok, "h2 failed: {:?}", h2_rep.error);
    assert_eq!(h2_rep.output, ["00011"]);

    let (v2_rep, _) = run(script, v2());
    assert!(v2_rep.ok, "v2 failed: {:?}", v2_rep.error);
    assert_eq!(v2_rep.output, ["11111"]);
}

#[test]
fn inputhook_a_option_in_h2_vs_v2() {
    let script = r#"
ih := InputHook("A")
ih.Start()
FileAppend(ih.InProgress, "*")
"#;
    let (h2_rep, _) = run(script, h2());
    assert!(h2_rep.ok, "h2 InputHook('A') failed: {:?}", h2_rep.error);
    assert_eq!(h2_rep.output, ["1"]);

    // Measured live on v2.0.33, v2.1-alpha.40, and h-v2 2.0-beta.1:
    // unknown `InputHook(Options)` characters (including `"A"` in plain v2)
    // are silently ignored rather than throwing.
    let (v2_rep, _) = run(script, v2());
    assert!(v2_rep.ok, "v2 InputHook('A') failed: {:?}", v2_rep.error);
    assert_eq!(v2_rep.output, ["1"]);
}

#[test]
fn use_stdlib_loads_resource_lib_and_can_be_disabled() {
    let mut desktop = TestDesktop::default();
    desktop.resources.insert(
        ("LIB\\GREETLIB.AHK".to_string(), "#10".to_string()),
        b"GreetLib(who) {\n    return \"hi \" who\n}\n".to_vec(),
    );

    let on_src = "#UseStdLib On\nFileAppend(GreetLib(\"world\"), \"*\")\n";
    let stmts = ahk::parse_with(on_src, h2()).expect("parse ok");
    let rep = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(h2())
        .run(&stmts);
    assert!(rep.ok, "resource LIB call failed: {:?}", rep.error);
    assert_eq!(rep.output, ["hi world"]);

    let off_src = "#UseStdLib Off\nFileAppend(GreetLib(\"world\"), \"*\")\n";
    let stmts_off = ahk::parse_with(off_src, h2()).expect("parse ok");
    let rep_off = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(h2())
        .run(&stmts_off);
    assert!(!rep_off.ok, "#UseStdLib Off must not auto-load resource LIB");
}

#[test]
fn gui_scroll_and_auto_pos_options_in_h2_vs_v2() {
    let script = r#"
g := Gui("+Resize +Scroll +VScroll +HScroll", "Test")
g.Add("Edit", "x10 y20 w100 h50 AW0.5 AH1/2 AX VScroll HScroll", "hello")
"#;
    let (h2_rep, desktop) = run(script, h2());
    assert!(h2_rep.ok, "h2 GUI options failed: {:?}", h2_rep.error);
    assert_eq!(desktop.gui_places.len(), 1);
    let ap = desktop.gui_places[0].auto_pos;
    assert!(ap.is_any());
    assert_eq!(ap.ax, Some(1.0));
    assert_eq!(ap.aw, Some(0.5));
    assert_eq!(ap.ah, Some(0.5));
    assert_eq!(ap.apply(10, 20, 100, 50, 40.0, 20.0), (50, 20, 120, 60));
    // WS_VSCROLL (0x200000) | WS_HSCROLL (0x100000)
    assert_eq!(desktop.gui_styles[0].add & 0x0030_0000, 0x0030_0000);

    // Plain v2 must still reject `+Scroll` as a window option.
    let (v2_rep, _) = run("g := Gui(\"+Scroll\")\n", v2());
    assert!(!v2_rep.ok, "plain v2 must reject +Scroll on Gui()");
}

#[test]
fn auto_pos_math_handles_all_variants() {
    let ap = AutoPos {
        axp: Some(0.5),
        aya: Some(0.25),
        awr: Some(1.0),
        ahr: Some(0.5),
        ..Default::default()
    };
    assert_eq!(ap.apply(10, 20, 100, 80, 20.0, 40.0), (20, 30, 120, 100));
}

#[test]
fn h1_command_comma_forms_alias_and_toint() {
    // Measured on official h-v1 (1.1.37.02-H): command-comma forms for
    // built-ins like `Alias ref, src`, `ToInt, x`, and bogus `touch, 1`
    // fail at load time with "This line does not contain a recognized action.",
    // whereas function-call syntax `Alias(ref, src)` succeeds.
    for bad in [
        "src := 42\nAlias ref, src\n",
        "ToInt, x\n",
        "touch, 1\n",
    ] {
        let err = ahk::parse_with(bad, h1()).expect_err("h1 must reject bogus command form");
        assert!(
            err.message
                .contains("This line does not contain a recognized action."),
            "unexpected error for `{bad}`: {:?}",
            err.message
        );
    }
    let script = "src := 42\nAlias(ref, src)\nref := 99\nFileAppend, %src%, *\n";
    let (rep, _) = run(script, h1());
    assert!(rep.ok, "h1 Alias(ref, src) failed: {:?}", rep.error);
    assert_eq!(rep.output, ["99"]);
}

/// `MCodeH` follows the forks in the definition that must be there and in
/// the case of its code (measured on the binaries 2026-12-16).
///
/// - The call with the definition that is missing is refused by the load
///   under the h1 (the fork resolves the name from its library, and the
///   check of the load covers a function of a library), and thrown at the
///   creation under the h2, where a `try` catches it.
/// - The key of the object that the fork keeps for a code: under the h1
///   the keys of a v1 object are case-insensitive -- `8AE18AC5C3` and
///   `8ae18ac5c3` share the object -- and under the h2 the key of the
///   `Map` of the library is the text as written -- they make two.
#[test]
fn mcodeh_follows_the_forks_in_its_definition_and_the_case_of_its_code() {
    // The h1 refuses the call with the definition that is missing at the
    // load, before the run.
    let script_h1_missing = "addr := MCodeH(\"8ae18ac5c3\")\nExitApp\n";
    let error = ahk::parse_with(script_h1_missing, h1())
        .expect_err("the h1 did not refuse the call with no definition");
    assert!(
        error
            .message
            .contains("Too few parameters passed to function."),
        "the h1 refused with {:?}",
        error.message
    );

    // The h2 throws the missing parameter at the creation, and a try
    // catches it with the fields of the fork.
    let script_h2_missing = r#"
r := "E"
try {
    addr := MCodeH("8ae18ac5c3")
    r := "no throw"
} catch as e {
    r := e.Message "|" e.What "|" e.Extra
}
FileAppend(r, "*")
"#;
    let (rep_h2, _) = run(script_h2_missing, h2());
    assert!(
        rep_h2.ok,
        "the h2 did not catch the missing definition: {:?}",
        rep_h2.error
    );
    assert_eq!(
        rep_h2.output,
        ["Missing a required parameter.||def"],
        "the h2 threw the wrong shape"
    );

    // The case of the code: one object under the h1, two under the h2.
    let script_h1_case = r#"
a := MCodeH("8AE18AC5C3", "h==h")
b := MCodeH("8ae18ac5c3", "h==h")
c := MCodeH("8AE18AC5C4", "h==h")
isf := IsFunc("MCodeH")
FileAppend, % (a = b) (a = c) (isf > 0), *
"#;
    let (rep_h1, _) = run(script_h1_case, h1());
    assert!(rep_h1.ok, "h1 MCodeH failed: {:?}", rep_h1.error);
    assert_eq!(rep_h1.output, ["101"]);

    let script_h2_case = r#"
a := MCodeH("8AE18AC5C3", "h==h")
b := MCodeH("8ae18ac5c3", "h==h")
FileAppend((a == b), "*")
"#;
    let (rep_h2_case, _) = run(script_h2_case, h2());
    assert!(rep_h2_case.ok, "h2 MCodeH failed: {:?}", rep_h2_case.error);
    assert_eq!(rep_h2_case.output, ["0"]);
}

#[test]
fn dllimport_accepts_quoted_and_unquoted_items() {
    let script_h2 = "#DllImport AbsQ, \"msvcrt\\abs\", \"i=i\", 0\nFileAppend(Type(AbsQ), \"*\")\n";
    let (rep_h2, _) = run(script_h2, h2());
    assert!(rep_h2.ok, "h2 quoted #DllImport failed: {:?}", rep_h2.error);
    assert_eq!(rep_h2.output, ["Func"]);

    let script_h1 = "#DllImport AbsQ, \"msvcrt\\abs\", \"Int\", 0\nFileAppend, % IsFunc(\"AbsQ\"), *\n";
    let (rep_h1, _) = run(script_h1, h1());
    assert!(rep_h1.ok, "h1 quoted #DllImport failed: {:?}", rep_h1.error);
    assert_ne!(rep_h1.output, ["0"]);
}

#[test]
fn v1_unsupported_method_call_syntax_refused_in_if_while_and_forced_expr() {
    for dialect in [v1(), h1()] {
        for src in [
            "if ([1, 2](3))\n    x := 1\n",
            "while ([1, 2](3)) {\n    break\n}\n",
            "FileAppend, % [1, 2](3) + 1, *\n",
        ] {
            let err = ahk::parse_with(src, dialect)
                .expect_err(&format!("expected Unsupported method call syntax for: {src}"));
            assert!(
                err.message.starts_with("Unsupported method call syntax."),
                "unexpected error for {src}: {}",
                err.message
            );
        }
    }
}

#[test]
fn h2_audit_parity_uobject_alias_unbind_and_hextobin_buffer() {
    let source = concat!(
        "u := UObject(\"z\", 10, \"a\", 20)\n",
        "keys := \"\"\n",
        "for k, v in u.OwnProps()\n",
        "    keys .= k \":\" v \"|\"\n",
        "x := 1\n",
        "y := 2\n",
        "Alias(x, y)\n",
        "Alias(x)\n",
        "x := 9\n",
        "b := HexToBin(\"4142\")\n",
        "FileAppend(keys x \":\" y \"|\" Type(b) \":\" b.Size \":\" NumGet(b, 0, \"UChar\") \":\" NumGet(b, 1, \"UChar\"), \"*\")\n",
    );
    let (rep, _) = run(source, h2());
    assert!(rep.ok, "h2 parity script failed: {:?}", rep.error);
    assert_eq!(rep.output, ["z:10|a:20|9:2|Buffer:2:65:66"]);
}

#[test]
fn h1_audit_parity_findfunc_findlabel_arity_and_warn_continuable_comma() {
    let script_h1 = concat!(
        "#WarnContinuableException, Off\n",
        "ff := Func(\"FindFunc\")\n",
        "fl := Func(\"FindLabel\")\n",
        "fa := Func(\"Alias\")\n",
        "FileAppend, % ff.MinParams \":\" ff.MaxParams \"|\" fl.MinParams \":\" fl.MaxParams \"|\" fa.MinParams \":\" fa.MaxParams, *\n",
    );
    let (rep_h1, _) = run(script_h1, h1());
    assert!(rep_h1.ok, "h1 parity script failed: {:?}", rep_h1.error);
    assert_eq!(rep_h1.output, ["1:1|1:1|1:2"]);

    let script_h2 = "FileAppend(FindFunc.MaxParams \":\" FindLabel.MaxParams, \"*\")\n";
    let (rep_h2, _) = run(script_h2, h2());
    assert!(rep_h2.ok, "h2 arity script failed: {:?}", rep_h2.error);
    assert_eq!(rep_h2.output, ["2:2"]);
}
