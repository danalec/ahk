//! The resources of the AHK_H that the phase H7 carries, against a fake
//! desktop: the five functions of the resource library of the fork, and the
//! two gates.
//!
//! The semantics are the ones of the `LIB\*.AHK` resources of the two release
//! binaries (`RESEXIST.AHK`, `RESGET.AHK`, `RESPUT.AHK`, `RESPUTFILE.AHK` and
//! `RESDELETE.AHK`), read out of the binaries without running them: the
//! h1 build carries the library of the v1, and the h2 build the library of
//! the v2. The answers the libraries leave open are named in the comments of
//! `crates/ahk/src/h.rs`; the live probe of a release binary was not made,
//! because the binaries are the ones of a desktop with a window.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, TheNameOfAResource, TheResourceOfAFile, Timers,
    Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// A desktop whose modules carry the resources of the test.
#[derive(Debug)]
struct Fake {
    /// The resources of the modules: the path, the name, the kind and the
    /// bytes of each.
    resources: Vec<(String, TheNameOfAResource, TheNameOfAResource, Vec<u8>)>,
    /// The paths the machine cannot load as a module.
    not_modules: Vec<String>,
    /// The files of the test, with the bytes of each.
    files: Vec<(String, Vec<u8>)>,
    /// The calls of the resources, in the order they came.
    calls: Vec<String>,
    /// Whether a file can be opened for the update of its resources.
    opens: bool,
    /// What the call that ends an update answers.
    ends: bool,
}

impl Fake {
    /// A desktop that opens every file for the update and ends every update.
    fn new() -> Self {
        Self {
            resources: Vec::new(),
            not_modules: Vec::new(),
            files: Vec::new(),
            calls: Vec::new(),
            opens: true,
            ends: true,
        }
    }

    /// A module with one resource of the name `LIB` and the kind `10`, whose
    /// bytes are the four of `"AB"` in UTF-16.
    fn with_a_resource(mut self) -> Self {
        self.resources.push((
            "m.exe".to_string(),
            TheNameOfAResource::Text("LIB".to_string()),
            TheNameOfAResource::Id(10),
            vec![0x41, 0x00, 0x42, 0x00],
        ));
        self
    }
}

/// The name of a resource the way a call of the test records it.
fn the_text_of(name: &TheNameOfAResource) -> String {
    match name {
        TheNameOfAResource::Text(text) => text.clone(),
        TheNameOfAResource::Id(id) => id.to_string(),
    }
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}

impl Files for Fake {
    fn resource_exists(
        &mut self,
        path: &str,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<bool, String> {
        self.calls.push(format!(
            "exists {path} {} {} {language:?}",
            the_text_of(name),
            the_text_of(kind)
        ));
        if self.not_modules.iter().any(|module| module == path) {
            return Ok(false);
        }
        Ok(self
            .resources
            .iter()
            .any(|(module, other, of_kind, _)| module == path && other == name && of_kind == kind))
    }

    fn resource_read(
        &mut self,
        path: &str,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<TheResourceOfAFile, String> {
        self.calls.push(format!(
            "read {path} {} {} {language:?}",
            the_text_of(name),
            the_text_of(kind)
        ));
        if self.not_modules.iter().any(|module| module == path) {
            return Ok(TheResourceOfAFile::NoFile);
        }
        match self
            .resources
            .iter()
            .find(|(module, other, of_kind, _)| module == path && other == name && of_kind == kind)
        {
            Some((_, _, _, bytes)) => Ok(TheResourceOfAFile::Bytes(bytes.clone())),
            None => Ok(TheResourceOfAFile::NoResource),
        }
    }

    fn resource_write(
        &mut self,
        path: &str,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: u16,
        data: Option<&[u8]>,
    ) -> Result<bool, String> {
        let what = match data {
            Some(bytes) => format!("{} bytes", bytes.len()),
            None => "delete".to_string(),
        };
        self.calls.push(format!(
            "write {path} {} {} {language} {what}",
            the_text_of(name),
            the_text_of(kind)
        ));
        if !self.opens {
            return Ok(false);
        }
        self.resources
            .retain(|(module, other, of_kind, _)| !(module == path && other == name && of_kind == kind));
        if let Some(bytes) = data {
            self.resources.push((
                path.to_string(),
                name.clone(),
                kind.clone(),
                bytes.to_vec(),
            ));
        }
        Ok(self.ends)
    }

    fn resource_discard(&mut self, path: &str) -> Result<bool, String> {
        self.calls.push(format!("discard {path}"));
        if !self.opens {
            return Ok(false);
        }
        Ok(self.ends)
    }

    fn open_file(&mut self, path: &str, _mode: &str) -> Result<i64, String> {
        match self.files.iter().position(|(file, _)| file == path) {
            Some(index) => Ok(index as i64 + 1),
            None => Err(format!("the file {path} is not there")),
        }
    }

    fn file_size(&mut self, handle: i64) -> Result<i64, String> {
        self.files
            .get(handle as usize - 1)
            .map(|(_, bytes)| bytes.len() as i64)
            .ok_or_else(|| "the handle is not one of the files".to_string())
    }

    fn close_file(&mut self, _handle: i64) -> Result<(), String> {
        Ok(())
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.files
            .iter()
            .find(|(file, _)| file == path)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| format!("the file {path} is not there"))
    }

    fn append_file(
        &mut self,
        _path: &str,
        _bytes: &[u8],
        _mark: &[u8],
    ) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Hotkeys for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Machine for Fake {}
impl Native for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}

impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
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

impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

/// Run a script of the dialect against the desktop, and answer the report
/// with the desktop.
fn run(source: &str, dialect: &'static dyn Dialect, desktop: &mut Fake) -> Option<Report> {
    let statements = ahk::parse_with(source, dialect).ok()?;
    Some(
        Runtime::new(desktop, Duration::from_secs(10))
            .with_dialect(dialect)
            .run(&statements),
    )
}

/// The output line of the report.
fn line(report: &Report, index: usize) -> String {
    report.output[index].clone()
}

#[test]
fn the_name_and_the_kind_are_the_ones_of_the_library_of_the_fork() {
    // `name+0=""` of the v1 tells the identifier of a resource from the
    // name of one: the whole of the text is the number, or none of it is.
    let source = "\
x := ResExist(\"m.exe\", \"LIB\", \"RCDATA\", 1033)\n\
FileAppend, %x%, *\n\
x := ResExist(\"m.exe\", \"LIB\")\n\
FileAppend, %x%, *\n\
x := ResExist(\"m.exe\", \"10\")\n\
FileAppend, %x%, *\n\
x := ResExist(\"m.exe\", \"0x1F\", 10, 0)\n\
FileAppend, %x%, *\n\
x := ResExist(\"m.exe\", \"12abc\")\n\
FileAppend, %x%, *\n\
x := ResExist(\"m.exe\", \"1e3\")\n\
FileAppend, %x%, *\n\
x := ResExist(\"m.exe\", \" 12 \")\n\
FileAppend, %x%, *\n\
x := ResExist(\"m.exe\", \"\")\n\
FileAppend, %x%, *\n";
    let mut desktop = Fake::new().with_a_resource();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResExist loads");
    assert!(report.ok, "{:?}", report.error);
    // The resource of the module is of the kind `10`, which the script names
    // with nothing; the text `RCDATA` is another kind.
    assert_eq!(line(&report, 0), "0");
    assert_eq!(line(&report, 1), "1");
    for index in 2..8 {
        assert_eq!(line(&report, index), "0", "the row {index}");
    }
    assert_eq!(
        desktop.calls,
        [
            "exists m.exe LIB RCDATA Some(1033)",
            "exists m.exe LIB 10 None",
            "exists m.exe 10 10 None",
            "exists m.exe 31 10 Some(0)",
            "exists m.exe 12abc 10 None",
            "exists m.exe 1e3 10 None",
            "exists m.exe 12 10 None",
            "exists m.exe  10 None",
        ]
    );
}

#[test]
fn an_identifier_that_is_no_identifier_is_refused() {
    // The fork hands the machine a number that is no identifier as a
    // pointer to a text, and the machine reads a memory that is not there.
    let source = "x := ResExist(\"m.exe\", 70000)\nFileAppend, %x%, *\n";
    let mut desktop = Fake::new();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResExist loads");
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_deref()
            .is_some_and(|error| error.contains("65535")),
        "{:?}",
        report.error
    );
    assert!(desktop.calls.is_empty());
}

#[test]
fn the_bytes_of_a_resource_go_into_the_variable_under_the_h1() {
    // The variable takes the bytes with a capacity of two bytes more, and
    // the answer is the size of the resource. A module the machine cannot
    // load answers 0, and a module without the resource answers the empty
    // text and leaves the variable alone.
    let source = "\
data := \"old\"\n\
sz := ResGet(data, \"m.exe\", \"LIB\")\n\
FileAppend, % sz \"|\" data, *\n\
data := \"old\"\n\
sz := ResGet(data, \"none.exe\", \"LIB\")\n\
FileAppend, % sz \"|\" data, *\n\
data := \"old\"\n\
sz := ResGet(data, \"m.exe\", \"OTHER\")\n\
FileAppend, % sz \"|\" data, *\n";
    let mut desktop = Fake::new().with_a_resource();
    desktop.not_modules.push("none.exe".to_string());
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResGet loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "4|AB");
    assert_eq!(line(&report, 1), "0|old");
    assert_eq!(line(&report, 2), "|old");
    assert_eq!(
        desktop.calls,
        [
            "read m.exe LIB 10 None",
            "read none.exe LIB 10 None",
            "read m.exe OTHER 10 None",
        ]
    );
}

#[test]
fn the_bytes_of_a_resource_are_the_buffer_under_the_h2() {
    // The answer is the `Buffer` of the bytes. A module the machine cannot
    // load answers 0, and a module without the resource is the failure of
    // the variable of the library that has no value.
    let source = "\
buf := ResGet(\"m.exe\", \"LIB\")\n\
FileAppend(BinToHex(buf), \"*\")\n\
x := ResGet(\"none.exe\", \"LIB\")\n\
FileAppend(x, \"*\")\n";
    let mut desktop = Fake::new().with_a_resource();
    desktop.not_modules.push("none.exe".to_string());
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("ResGet loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "41004200");
    assert_eq!(line(&report, 1), "0");
    let source = "x := ResGet(\"m.exe\", \"OTHER\")\n";
    let mut desktop = Fake::new().with_a_resource();
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("ResGet loads");
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_deref()
            .is_some_and(|error| error.contains("This variable has not been assigned a value.")),
        "{:?}",
        report.error
    );
}

#[test]
fn the_resource_takes_the_bytes_of_a_put() {
    // The bytes are the ones of the buffer, of the variable or of the text
    // the script named, and the language is 1033 when the script names none.
    let source = "\
HexToBin(buf, \"41004200\")\n\
x := ResPut(buf, 4, \"m.exe\", \"MYRES\")\n\
FileAppend, %x%, *\n\
x := ResPut(\"AB\", 4, \"m.exe\", \"TXT\", 10, 1036)\n\
FileAppend, %x%, *\n";
    let mut desktop = Fake::new();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResPut loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(line(&report, 1), "1");
    assert_eq!(
        desktop.calls,
        [
            "write m.exe MYRES 10 1033 4 bytes",
            "write m.exe TXT 10 1036 4 bytes",
        ]
    );
    assert_eq!(
        desktop.resources,
        [
            (
                "m.exe".to_string(),
                TheNameOfAResource::Text("MYRES".to_string()),
                TheNameOfAResource::Id(10),
                vec![0x41, 0x00, 0x42, 0x00],
            ),
            (
                "m.exe".to_string(),
                TheNameOfAResource::Text("TXT".to_string()),
                TheNameOfAResource::Id(10),
                vec![0x41, 0x00, 0x42, 0x00],
            ),
        ]
    );
    // A size that is more than the bytes is a failure, and the resource is
    // not written.
    let source = "x := ResPut(\"AB\", 8, \"m.exe\", \"MYRES\")\n";
    let mut desktop = Fake::new();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResPut loads");
    assert!(!report.ok);
    assert!(desktop.resources.is_empty());
}

#[test]
fn the_resource_takes_the_bytes_of_a_file() {
    // The name and the kind are not swapped under the h1, and they are
    // under the h2: the library of the v2 hands the machine the name of the
    // script as the type of the resource and the type as its name.
    let source = "x := ResPutFile(\"in.bin\", \"m.exe\", \"MYRES\")\nFileAppend, %x%, *\n";
    let mut desktop = Fake::new();
    desktop
        .files
        .push(("in.bin".to_string(), vec![1, 2, 3, 4]));
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResPutFile loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(desktop.calls, ["write m.exe MYRES 10 0 4 bytes"]);

    let source = "x := ResPutFile(\"in.bin\", \"m.exe\", \"MYRES\")\nFileAppend(x, \"*\")\n";
    let mut desktop = Fake::new();
    desktop
        .files
        .push(("in.bin".to_string(), vec![1, 2, 3, 4]));
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("ResPutFile loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(desktop.calls, ["write m.exe 10 MYRES 0 4 bytes"]);
}

#[test]
fn a_file_of_no_byte_ends_the_update_without_a_resource() {
    // With nothing to write the library ends the update with the changes
    // thrown away: under the h1 that answers what the call says, and under
    // the h2 it reads the variable `result`, which has no value.
    let source = "x := ResPutFile(\"empty.bin\", \"m.exe\", \"MYRES\")\nFileAppend, %x%, *\n";
    let mut desktop = Fake::new().with_a_resource();
    desktop.files.push(("empty.bin".to_string(), Vec::new()));
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResPutFile loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(desktop.calls, ["discard m.exe"]);
    // The resource that was there is still there.
    assert_eq!(desktop.resources.len(), 1);

    let source = "x := ResPutFile(\"empty.bin\", \"m.exe\", \"MYRES\")\n";
    let mut desktop = Fake::new();
    desktop.files.push(("empty.bin".to_string(), Vec::new()));
    let report = run(source, ahk::dialect::h2(), &mut desktop).expect("ResPutFile loads");
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_deref()
            .is_some_and(|error| error.contains("This variable has not been assigned a value.")),
        "{:?}",
        report.error
    );
    // A file that is not there is the failure of `FileGetSize`.
    let source = "x := ResPutFile(\"none.bin\", \"m.exe\", \"MYRES\")\n";
    let mut desktop = Fake::new();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResPutFile loads");
    assert!(!report.ok);
    assert!(desktop.calls.is_empty());
}

#[test]
fn the_resource_is_taken_away_by_a_delete() {
    // The answer is the one of the call that ends the update, and a file
    // that cannot be opened for the update answers 0.
    let source = "x := ResDelete(\"m.exe\", \"LIB\")\nFileAppend, %x%, *\n";
    let mut desktop = Fake::new().with_a_resource();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResDelete loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(desktop.calls, ["write m.exe LIB 10 1033 delete"]);
    assert!(desktop.resources.is_empty());

    let mut desktop = Fake::new().with_a_resource();
    desktop.opens = false;
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("ResDelete loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
    assert_eq!(desktop.resources.len(), 1);
}
