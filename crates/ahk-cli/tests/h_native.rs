// SPDX-License-Identifier: AGPL-3.0-only
//! The native calls of the AHK_H against the machine of the runner.
//!
//! The tests of the crate (`crates/ahk/tests/h_native.rs`) run the family
//! of the phase H4 against a machine of the test; these ask the machine
//! itself. On Windows they call the functions the pages call, run the code
//! of the pages, and ask a dll of the machine for a class of the COM; on
//! Linux they call the C library.
//!
//! The binaries of the releases of the fork run on this host, and what they
//! answer is measured: the numbers here are the ones the prototypes of the
//! functions give, the bytes of the codes give, and the fork gives for the
//! same call.

mod json_doc;

use json_doc::Json;
use std::io::Write;
use std::process::{Command, Stdio};

/// The runner, as it was built.
const RUNNER: &str = env!("CARGO_BIN_EXE_ahk");

/// Run a script under a gate and answer the report and the text of it.
///
/// The script has its time: a script that watches a message stays until
/// it exits, and a test that forgot the `ExitApp` must not stay with it.
fn run(gate: &str, source: &str) -> (Json, String) {
    let mut child = Command::new(RUNNER)
        .arg("--auto-ok")
        .arg("--timeout=30")
        .arg(format!("--dialect={gate}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    child
        .stdin
        .take()
        .expect("the runner reads a script")
        .write_all(source.as_bytes())
        .expect("the script goes in");
    let output = child.wait_with_output().expect("the runner finishes");
    let text = String::from_utf8(output.stdout).expect("the report is utf-8");
    let report = Json::parse(text.trim());
    (report, text)
}

/// What the script wrote with its one `FileAppend`, or the panic with the
/// report when the script did not come to its end.
fn the_text_of(gate: &str, source: &str) -> String {
    let (report, text) = run(gate, source);
    assert!(
        report.boolean("ok"),
        "{gate} did not finish: {:?}",
        report.text("error")
    );
    let lines = report.array("output");
    assert_eq!(lines.len(), 1, "{gate} wrote {lines_len} times: {text}", lines_len = lines.len());
    lines[0]
        .as_str()
        .unwrap_or_else(|| panic!("{gate} wrote something that is not a text"))
        .to_string()
}

/// The report of a script that was refused, and the text of the report.
fn the_refusal_of(gate: &str, source: &str) -> String {
    let (report, text) = run(gate, source);
    assert!(!report.boolean("ok"), "{gate} was not refused: {text}");
    report.text("error").to_string()
}

#[cfg(target_os = "windows")]
mod the_machine_of_windows {
    use super::*;

    /// The calls of the page of `DynaCall`, the arithmetic of `MulDiv`,
    /// the order of the parameters, the text of the C library, the
    /// parameter that is an address, and the class of the object.
    #[test]
    fn dynacall_calls_the_functions_of_the_machine() {
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                // The v1-H refuses the call of the name that holds the
                // object at the load, so the h1 calls it through the
                // parenthesis after the point.
                "TrueSleep := DynaCall(\"kernel32\\Sleep\", \"ui\", 100)\n",
                "TrueSleep.(1)\n",
                "mul := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "out := \"sleep ok`n\"\n",
                "out .= mul.(6, 7, 2) \" \" mul.(6, 7, 2, 9) \" \" mul.6 \" \" mul[6] \"`n\"\n",
                "md := DynaCall(\"kernel32\\MulDiv\", [\"i=iii\", 3], 30, 1)\n",
                "out .= md.(2) \" \" md.(3,60,1) \" \" md.() \" \" md.(, 5) \" \" md[7] \"`n\"\n",
                "sq := DynaCall(\"msvcrt\\sqrt\", \"d=d\")\n",
                "out .= sq.(9) \"`n\"\n",
                "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")\n",
                "h := h.()\n",
                "code := 0\n",
                "getexit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\n",
                "r := getexit.(h, code)\n",
                "out .= r \" \" code \"`n\"\n",
                "out .= IsObject(mul)\n",
                "FileAppend, %out%, *\n",
            ),
        );
        assert_eq!(
            of_the_v1,
            "sleep ok\n21 21 -1 -1\n15 20 -1 -1 4\n3.000000\n1 259\n1",
            "the h1 wrote"
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "TrueSleep := DynaCall(\"kernel32\\Sleep\", \"ui\", 100)\n",
                "TrueSleep(1)\n",
                "Mul := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "out := \"sleep ok`n\"\n",
                "out .= Mul(6, 7, 2) \" \" Mul(6, 7, 2, 9) \" \" Mul.6 \" \" Mul[6] \"`n\"\n",
                "MD := DynaCall(\"kernel32\\MulDiv\", [\"i=iii\", 3], 30, 1)\n",
                "out .= MD(2) \" \" MD(3,60,1) \" \" MD() \" \" MD(, 5) \" \" MD[7] \"`n\"\n",
                "SquareRoot := DynaCall(\"msvcrt\\sqrt\", \"d=d\")\n",
                "out .= SquareRoot(9) \"`n\"\n",
                "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")()\n",
                "code := 0\n",
                "GetExit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\n",
                "r := GetExit(h, code)\n",
                "out .= r \" \" code \"`n\"\n",
                "out .= Type(Mul)\n",
                "FileAppend(out, \"*\")\n",
            ),
        );
        assert_eq!(
            of_the_v2,
            "sleep ok\n21 21 -1 -1\n15 20 -1 -1 4\n3.0\n1 259\nDynaCall",
            "the h2 wrote"
        );
    }

    /// The `MCodeH` of the page: `mov ah, cl; mov al, ch; ret` changes the
    /// places of the two bytes of the answer.
    #[test]
    fn mcodeh_runs_the_code_of_the_page() {
        for (gate, script) in [
            (
                "h1",
                concat!(
                    "bswap := MCodeH(\"8AE18AC5C3\", \"h==h\")\n",
                    "FileAppend, % bswap.(0x41) \" \" bswap.(0x1234), *\n",
                ),
            ),
            (
                "h2",
                concat!(
                    "bswap := MCodeH(\"8AE18AC5C3\", \"h==h\")\n",
                    "FileAppend(bswap(0x41) \" \" bswap(0x1234), \"*\")\n",
                ),
            ),
        ] {
            assert_eq!(the_text_of(gate, script), "16640 13330", "{gate} wrote");
        }
    }

    /// The names of the `WinApi` are functions, and a name that is not in
    /// the table is nothing. `WinApi("Function", arguments...)` is no form
    /// of the fork and is not carried: the names are called directly.
    #[test]
    fn the_winapi_names_call_the_machine() {
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                // The v1 reads a call that follows a text in a parameter of
                // a command as a call all the same, but a comparison in
                // parenthesis is an expression: the numbers are read into
                // variables first.
                "tick := GetTickCount()\n",
                "cmd := GetCommandLine()\n",
                "lib := LoadLibrary(\"kernel32.dll\")\n",
                "out := IsWindowVisible(0) \" \" Sleep_(5) \" \" MulDiv(3, 4, 2)\n",
                "out .= \" \" MulDiv() \" \" FindWindowA() \" \" (tick > 0) \" \" (StrLen(cmd) > 0) \" \" (lib > 0)\n",
                "FileAppend, %out%, *\n",
            ),
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "out := IsWindowVisible(0) \" \" Sleep_(5) \" \" MulDiv(3, 4, 2)\n",
                "out .= \" \" MulDiv() \" \" FindWindowA() \" \" (GetTickCount() > 0)\n",
                "out .= \" \" (StrLen(GetCommandLine()) > 0) \" \" (LoadLibrary(\"kernel32.dll\") > 0)\n",
                "FileAppend(out, \"*\")\n",
            ),
        );
        // `IsWindowVisible(0)` is 0, `Sleep_` answers 0, the `MulDiv`
        // answers 6 and -1 for a denominator of zero, `FindWindowA` with
        // the empty texts finds no window, and the tick, the text of the
        // command line and the handle of the library are there.
        assert_eq!(of_the_v1, "0 0 6 -1 0 1 1 1", "the h1 wrote");
        assert_eq!(of_the_v2, "0 0 6 -1 0 1 1 1", "the h2 wrote");
        // The form that is not carried is no name of the dialect.
        let refusal = the_refusal_of("h2", "x := WinApi(\"MulDiv\", 3, 4, 2)\nFileAppend(x, \"*\")\n");
        assert!(
            refusal.contains("This global variable has not been assigned a value."),
            "the h2 refused with {refusal:?}"
        );
    }

    /// The name of a method of the object is the type of the answer of the
    /// call under the h1, and the first argument of the call under the h2; a
    /// property and an item are not calls: the fork reads the first
    /// parameter of a call as the type of the answer
    /// (`source/script2.cpp:13928-13939`).
    #[test]
    fn the_name_of_a_method_is_the_type_of_the_answer() {
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "out := f.6 \" \" f[6] \" \" f.(6, 7, 2) \" \" f.Int(6, 7, 2)\n",
                "FileAppend, %out%, *\n",
            ),
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "out := f.6 \" \" f[6] \" \" f(6, 7, 2) \" \" f.Int(6, 7, 2)\n",
                "FileAppend(out, \"*\")\n",
            ),
        );
        // `f.6` and `f[6]` are `MulDiv(6, 0, 0)` = -1. Under the h1 the call
        // of the value and the call of the method `Int` are
        // `MulDiv(6, 7, 2)` = 21; under the h2 the name is the first
        // argument, and `f.Int(6, 7, 2)` is `MulDiv(0, 6, 7)` = 0.
        assert_eq!(of_the_v1, "-1 -1 21 21", "the h1 wrote");
        assert_eq!(of_the_v2, "-1 -1 21 0", "the h2 wrote");
        // A name that is no type is refused under the h1; under the h2 it is
        // the first argument of the call.
        let refusal = the_refusal_of(
            "h1",
            concat!(
                "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "x := f.NewText(6, 7, 2)\n",
                "FileAppend, %x%, *\n",
            ),
        );
        assert!(
            refusal.contains("Invalid return type."),
            "the h1 refused with {refusal:?}"
        );
    }

    /// The parameter that writes a variable is written through the method
    /// call as well: under the h1 the name of the method is the type of the
    /// answer and the arguments of the call are the rest. Under the h2 the
    /// name is the first argument, the handle is no handle, the call fails
    /// and the variable takes the low half of the handle its room started
    /// with -- measured on the binary of the v2-H: `0` and `4294967295`.
    #[test]
    fn the_method_call_writes_the_parameter_that_is_an_address() {
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")\n",
                "h := h.()\n",
                "code := 0\n",
                "getexit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\n",
                "r := getexit.Int(h, code)\n",
                "FileAppend, %r% %code%, *\n",
            ),
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")()\n",
                "code := 0\n",
                "GetExit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\n",
                "r := GetExit.Int(h, code)\n",
                "FileAppend(r \" \" code, \"*\")\n",
            ),
        );
        assert_eq!(of_the_v1, "1 259", "the h1 wrote");
        assert_eq!(of_the_v2, "0 4294967295", "the h2 wrote");
    }

    /// The keys of one pair of brackets are the arguments of one call, and
    /// the parameter that is an address writes the variable the script gives
    /// in its place: measured on both binaries, `getexit[h, code]` answers
    /// `1` and `code` is `259`.
    #[test]
    fn the_index_writes_the_parameter_that_is_an_address() {
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")\n",
                "h := h.()\n",
                "code := 0\n",
                "getexit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\n",
                "r := getexit[h, code]\n",
                "FileAppend, %r% %code%, *\n",
            ),
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "h := DynaCall(\"kernel32\\GetCurrentProcess\", \"t\")()\n",
                "code := 0\n",
                "GetExit := DynaCall(\"kernel32\\GetExitCodeProcess\", \"i=tui*\")\n",
                "r := GetExit[h, code]\n",
                "FileAppend(r \" \" code, \"*\")\n",
            ),
        );
        assert_eq!(of_the_v1, "1 259", "the h1 wrote");
        assert_eq!(of_the_v2, "1 259", "the h2 wrote");
    }

    /// The examples of the page of `#DllImport`: the message the script
    /// sends to its own window, the `RGB_TO_BGR` in the two halves, and a
    /// function with defaults.
    #[test]
    fn the_dll_import_of_the_page_runs() {
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                "#DllImport, SendMsg,user32\\SendMessage,PTR,0,UInt,0x999,PTR,111,PTR,222,PTR\n",
                "OnMessage(0x999,\"Ox999\")\n",
                "SendMsg(A_ScriptHwnd)\n",
                "out := \"first \" seen \"`n\"\n",
                "seen := \"\"\n",
                "SendMsg(A_ScriptHwnd,,1,2)\n",
                "out .= \"second \" seen \"`n\"\n",
                "#DllImport,RGB_TO_BGR,8B4C24040FB6C18BD1C1E01081E200FF00000BC2C1E9100BC1C3:0FB6C18BD1C1E910C1E01081E200FF00000BC20BC1C3,UInt,,CDecl UInt\n",
                "out .= \"rgb \" format(\"0x{1:X}\",RGB_TO_BGR(0xAABBCC)) \"`n\"\n",
                "#DllImport Triple, kernel32\\MulDiv, Int, 1, Int, 3, Int, 1\n",
                "out .= \"triple \" Triple(7) \" \" Triple() \" \" Triple(, 8) \"`n\"\n",
                "FileAppend, %out%, *\n",
                "ExitApp\n",
                "Ox999(w:=0,l:=0,m:=0,h:=0){\n",
                "    global seen\n",
                "    seen := w \"|\" l \"|\" m \"|\" (h = A_ScriptHwnd)\n",
                "    return 1\n",
                "}\n",
            ),
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "#DllImport SendMsg, user32\\SendMessage, t=tui66, 0, 0x999, 111, 222\n",
                "OnMessage(0x999, Ox999)\n",
                "SendMsg(A_ScriptHwnd)\n",
                "out := \"first \" seen \"`n\"\n",
                "seen := \"\"\n",
                "SendMsg(A_ScriptHwnd,,1,2)\n",
                "out .= \"second \" seen \"`n\"\n",
                "#DllImport RGB_TO_BGR, 8B4C24040FB6C18BD1C1E01081E200FF00000BC2C1E9100BC1C3:0FB6C18BD1C1E910C1E01081E200FF00000BC20BC1C3, ui==ui\n",
                "out .= \"rgb \" Format(\"0x{1:X}\", RGB_TO_BGR(0xAABBCC)) \"`n\"\n",
                "#DllImport Triple, kernel32\\MulDiv, iii, 1, 3, 1\n",
                "out .= \"triple \" Triple(7) \" \" Triple() \" \" Triple(, 8) \"`n\"\n",
                "FileAppend(out, \"*\")\n",
                "ExitApp\n",
                "Ox999(w:=0,l:=0,m:=0,h:=0){\n",
                "    global seen\n",
                "    seen := w \"|\" l \"|\" m \"|\" (h = A_ScriptHwnd)\n",
                "    return 1\n",
                "}\n",
            ),
        );
        // `2457` is `0x999`, the number of the message.
        let expected = "first 111|222|2457|1\nsecond 1|2|2457|1\nrgb 0xCCBBAA\ntriple 21 3 8\n";
        assert_eq!(of_the_v1, expected, "the h1 wrote");
        assert_eq!(of_the_v2, expected, "the h2 wrote");
    }

    /// A parameter of an import that is an address writes the variable of
    /// the caller under the two gates.
    #[test]
    fn an_import_writes_the_variable_of_a_parameter_that_is_an_address() {
        // The handle of the process is `-1` in a `Ptr`: the default of the
        // page carries a sign, and the `Int` of a call of the machine is
        // four bytes that the callee reads as another number.
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                "#DllImport GetExit, kernel32\\GetExitCodeProcess, Ptr, -1, UInt*, 0\n",
                "code := 0\n",
                "r := GetExit(, code)\n",
                "FileAppend, % r \" \" code, *\n",
            ),
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "#DllImport GetExit, kernel32\\GetExitCodeProcess, i=tui*, -1, 0\n",
                "code := 0\n",
                // The v2 gives the reference of the variable, the way it
                // gives it to every function that writes a parameter. The
                // default of a pointer parameter is the text as it was
                // written, so the handle of the process is given here.
                "r := GetExit(-1, &code)\n",
                "FileAppend(r \" \" code, \"*\")\n",
            ),
        );
        assert_eq!(of_the_v1, "1 259", "the h1 wrote");
        assert_eq!(of_the_v2, "1 259", "the h2 wrote");
        // Without the reference the v2 refuses the call as it refuses it
        // for every function of a parameter by reference.
        let refusal = the_refusal_of(
            "h2",
            concat!(
                "#DllImport GetExit, kernel32\\GetExitCodeProcess, i=tui*, -1, 0\n",
                "code := 0\n",
                "r := GetExit(-1, code)\n",
                "FileAppend(r, \"*\")\n",
            ),
        );
        assert!(
            refusal.contains("requires a variable reference"),
            "the h2 refused with {refusal:?}"
        );
    }

    /// `ComObjDll` makes the object of a class that a dll serves: the
    /// shell of the machine is served by `shell32.dll`, and the object of
    /// it is the one the registered class gives. An error answers the
    /// empty text.
    #[test]
    fn comobjdll_makes_the_object_of_a_dll() {
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                "lib := LoadLibrary(\"shell32.dll\")\n",
                "sh := ComObjDll(lib, \"Shell.Application\")\n",
                "sh2 := ComObjDll(lib, \"{13709620-C279-11CE-A49E-444553540000}\")\n",
                "made := ComObjCreate(\"Shell.Application\")\n",
                "one := sh.NameSpace(\"C:\\\")\n",
                "out := (lib > 0) \" \" IsObject(sh) \" \" IsObject(sh2)\n",
                "out .= \" \" (one.Self.Path = \"C:\\\") \" \" (one.Title != \"\") \" \" (one.Title = made.NameSpace(\"C:\\\").Title)\n",
                "out .= \" \" (sh2.NameSpace(\"C:\\\").Title = one.Title)\n",
                "p := ComObjDll(lib, \"Shell.Application\", \"{D8F015C0-C278-11CE-A49E-444553540000}\")\n",
                "out .= \" \" (p > 0) \" \" IsObject(p)\n",
                "out .= \" \" (ComObjDll(lib, \"No.Such.Class\") = \"\") \" \" (ComObjDll(0, \"Shell.Application\") = \"\")\n",
                "out .= \" \" (ComObjDll(LoadLibrary(\"kernel32.dll\"), \"Shell.Application\") = \"\") \" \" (ComObjDll(lib, \"\", \"\") = \"\")\n",
                "FileAppend, %out%, *\n",
            ),
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "lib := LoadLibrary(\"shell32.dll\")\n",
                "sh := ComObjDll(lib, \"Shell.Application\")\n",
                "sh2 := ComObjDll(lib, \"{13709620-C279-11CE-A49E-444553540000}\")\n",
                "made := ComObject(\"Shell.Application\")\n",
                "one := sh.NameSpace('C:\\')\n",
                "out := (lib > 0) \" \" IsObject(sh) \" \" IsObject(sh2)\n",
                "out .= \" \" (one.Self.Path = 'C:\\') \" \" (one.Title != \"\") \" \" (one.Title = made.NameSpace('C:\\').Title)\n",
                "out .= \" \" (sh2.NameSpace('C:\\').Title = one.Title)\n",
                "p := ComObjDll(lib, \"Shell.Application\", \"{D8F015C0-C278-11CE-A49E-444553540000}\")\n",
                "out .= \" \" (p > 0) \" \" IsObject(p)\n",
                "out .= \" \" (ComObjDll(lib, \"No.Such.Class\") = \"\") \" \" (ComObjDll(0, \"Shell.Application\") = \"\")\n",
                "out .= \" \" (ComObjDll(LoadLibrary(\"kernel32.dll\"), \"Shell.Application\") = \"\") \" \" (ComObjDll(lib, \"\", \"\") = \"\")\n",
                "FileAppend(out, \"*\")\n",
            ),
        );
        // The handle is above zero, the two objects and the registered one
        // agree, and the pointer of the interface the script names is above
        // zero and is no object: the fork answers the pointer as an integer
        // when the third parameter names an interface
        // (`source/script_com.cpp:116-122`). Every refusal is the empty
        // text.
        assert_eq!(of_the_v1, "1 1 1 1 1 1 1 1 0 1 1 1 1", "the h1 wrote");
        assert_eq!(of_the_v2, "1 1 1 1 1 1 1 1 0 1 1 1 1", "the h2 wrote");
    }

    /// The target that names a library the machine does not carry is refused
    /// when the object is made, and the question does not load the library.
    ///
    /// Measured on both binaries of the fork: `nosuchlib\NoSuchFunction` and
    /// `kernel32\NoSuchFunction` are refused at the creation, and so is a
    /// library that is on disk and not in the process (`imagehlp.dll`),
    /// while a `DllCall` of the same function loads it and runs.
    #[test]
    fn the_target_that_names_a_library_the_machine_does_not_carry_is_refused() {
        for target in [
            "nosuchlib\\NoSuchFunction",
            "kernel32\\NoSuchFunction",
            "imagehlp.dll\\ImagehlpApiVersion",
        ] {
            let of_the_v1 = the_text_of(
                "h1",
                &format!(
                    concat!(
                        "out := \"\"\n",
                        "try\n{{\n",
                        "f := DynaCall(\"{target}\", \"i\")\n",
                        "out := \"made\"\n",
                        "}}\ncatch e\n{{\n",
                        "out := e.What . \"|\" . e.Message . \"|\" . e.Extra\n",
                        "}}\n",
                        "FileAppend, %out%, *\n"
                    ),
                    target = target
                ),
            );
            assert_eq!(of_the_v1, "DynaCall|-4|", "the h1 refused {target}");

            let of_the_v2 = the_text_of(
                "h2",
                &format!(
                    concat!(
                        "out := \"\"\n",
                        "try {{\n",
                        "f := DynaCall(\"{target}\", \"i\")\n",
                        "out := \"made\"\n",
                        "}} catch as e {{\n",
                        "out := e.What \"|\" e.Message \"|\" e.Extra\n",
                        "}}\n",
                        "FileAppend(out, \"*\")\n"
                    ),
                    target = target
                ),
            );
            assert_eq!(
                of_the_v2,
                "DynaCall|Call to nonexistent function.|",
                "the h2 refused {target}"
            );
        }

        // The function the machine carries makes an object, and the `DllCall`
        // of the library that the question did not load loads it and runs.
        let of_the_v1 = the_text_of(
            "h1",
            concat!(
                "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "v := DllCall(\"imagehlp.dll\\ImagehlpApiVersion\", \"Ptr\")\n",
                "out := IsObject(f) \" \" (v > 0)\n",
                "FileAppend, %out%, *\n",
            ),
        );
        let of_the_v2 = the_text_of(
            "h2",
            concat!(
                "f := DynaCall(\"kernel32\\MulDiv\", \"iii\")\n",
                "v := DllCall(\"imagehlp.dll\\ImagehlpApiVersion\", \"Ptr\")\n",
                "out := IsObject(f) \" \" (v > 0)\n",
                "FileAppend(out, \"*\")\n",
            ),
        );
        assert_eq!(of_the_v1, "1 1", "the h1 wrote");
        assert_eq!(of_the_v2, "1 1", "the h2 wrote");
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "freebsd"))]
mod the_c_library {
    use super::*;

    /// The C library of the machine, under the name of its file.
    ///
    /// WHY the name of the file and not `libc`: on a Linux a name without
    /// `.so` and without a slash is a library of Windows for the tree (the
    /// raven answers it), as it is for `DllCall`. The names are the ones
    /// the tests of the native loader of the box use on each machine.
    #[cfg(target_os = "linux")]
    const THE_C_LIBRARY: &str = "libc.so.6";
    #[cfg(target_os = "macos")]
    const THE_C_LIBRARY: &str = "libSystem.B.dylib";
    #[cfg(target_os = "freebsd")]
    const THE_C_LIBRARY: &str = "libc.so.7";

    /// The C library of the machine is a library like another: the page
    /// lets the name of the file of a library out, and the tree loads it
    /// by that name. The letter `a` of the definition is the `AStr` of
    /// `DllCall` (the text in UTF-8), and the letter `s` is its `Str` (the
    /// text in UTF-16): a `strlen` of the machine counts one byte of a
    /// `Str` and every byte of an `AStr`, under the two gates as in
    /// `DllCall`.
    #[test]
    fn dynacall_calls_the_c_library() {
        let of_the_v1 = the_text_of(
            "h1",
            &concat!(
                "len := DynaCall(\"{lib}\\strlen\", \"i=a\")\n",
                "wide := DynaCall(\"{lib}\\strlen\", \"i=s\")\n",
                "out := len.(\"hello\") \" \" len.(\"\") \" \" len.(\"abcdefgh\") \" \" wide.(\"hello\")\n",
                "out .= \" \" DllCall(\"{lib}\\strlen\", \"Str\", \"hello\", \"Int\")\n",
                "#DllImport ThePid, {lib}\\getpid, Int\n",
                "out .= \" \" (ThePid() > 0) \" \" (ThePid() = DllCall(\"{lib}\\getpid\"))\n",
                "FileAppend, %out%, *\n",
            )
            .replace("{lib}", THE_C_LIBRARY),
        );
        let of_the_v2 = the_text_of(
            "h2",
            &concat!(
                "Len := DynaCall(\"{lib}\\strlen\", \"i=a\")\n",
                "Wide := DynaCall(\"{lib}\\strlen\", \"i=s\")\n",
                "out := Len(\"hello\") \" \" Len(\"\") \" \" Len(\"abcdefgh\") \" \" Wide(\"hello\")\n",
                "out .= \" \" DllCall(\"{lib}\\strlen\", \"Str\", \"hello\", \"Int\")\n",
                "#DllImport ThePid, {lib}\\getpid, i=\n",
                "out .= \" \" (ThePid() > 0) \" \" (ThePid() = DllCall(\"{lib}\\getpid\"))\n",
                "FileAppend(out, \"*\")\n",
            )
            .replace("{lib}", THE_C_LIBRARY),
        );
        assert_eq!(of_the_v1, "5 0 8 1 1 1 1", "the h1 wrote");
        assert_eq!(of_the_v2, "5 0 8 1 1 1 1", "the h2 wrote");
    }
}

/// A definition whose letter is no type: under the h1 the fork answers the
/// empty text and writes `-2` in `ErrorLevel` when the script is not in a
/// `try`, and throws when it is (`source/script2.cpp:13596-13599`,
/// `source/script.cpp:18761-18767`); under the h2 the refusal is thrown at
/// the creation, and the message tells the type of the answer -- which is
/// no type -- from the parameters: `Invalid return type.` for `"q=iii"` and
/// `Invalid arg type.` for `"iiq"`.
#[test]
fn the_letter_that_is_no_type_is_refused() {
    let text = the_text_of(
        "h1",
        concat!(
            "mul := DynaCall(\"kernel32\\MulDiv\", \"iiq\")\n",
            "FileAppend, % mul \"|\" ErrorLevel, *\n",
        ),
    );
    assert_eq!(text, "|-2", "the h1 wrote");
    for (definition, message) in [("\"iiq\"", "Invalid arg type."), ("\"q=iii\"", "Invalid return type.")] {
        let refusal = the_refusal_of(
            "h2",
            &format!(
                concat!(
                    "mul := DynaCall(\"kernel32\\MulDiv\", {})\n",
                    "FileAppend(mul \"|\" ErrorLevel, \"*\")\n",
                ),
                definition
            ),
        );
        assert_eq!(refusal, message, "{definition} was refused with under the h2");
    }
    // Inside a `try` the fork throws at the creation, and the `catch`
    // takes the error of the call: `What` and `Extra` are `DynaCall`.
    let text = the_text_of(
        "h2",
        concat!(
            "try {\n",
            "    mul := DynaCall(\"kernel32\\MulDiv\", \"iiq\")\n",
            "} catch as e {\n",
            "    FileAppend(e.Message \"|\" e.What \"|\" e.Extra, \"*\")\n",
            "}\n",
        ),
    );
    assert_eq!(text, "Invalid arg type.|DynaCall|DynaCall", "the h2 wrote");
}
