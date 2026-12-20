//! The memory module of the AHK_H that the phase H7 carries, against a fake
//! desktop: the parameters of the seven names under the two gates, and the
//! `ResourceLoadLibrary` of the h1.
//!
//! What is measured here is what the handler does with the parameters and
//! with the answer: the semantics of the binaries of the v1-H (1.1.37.02)
//! and of the v2-H (2.0-beta.1) were read through the MCP server of the
//! headless builds, and the loader of the Windows is proved against a real
//! system dll in `crates/ahk-box/src/windows/memory.rs`.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network,
    Pictures, Pointer, Processes, Screen, Sound, TheNameOfAResource, Timers, Windows, WindowsChange,
    WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::runtime::{Report, Runtime};
use std::time::Duration;

/// The call that the script made to the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Call {
    /// The image of a module, and the handle it answers.
    Load(Vec<u8>, i64),
    /// The address of an export: the module, the name and the ordinal.
    Address(i64, String, Option<u16>),
    /// The release of a module.
    Free(i64),
    /// A resource: the module, the name, the kind and the language.
    Resource(i64, TheNameOfAResource, TheNameOfAResource, Option<u16>),
    /// The size of a resource.
    Size(i64, i64, u32),
    /// The address of the bytes of a resource.
    Bytes(i64, i64, i64),
    /// A string of the table of the strings.
    String(i64, u32, Option<u16>),
}

/// A desktop whose memory module answers what the test says it answers.
#[derive(Debug, Default)]
struct Fake {
    /// The calls, in the order they came.
    calls: Vec<Call>,
    /// The handle that the load of a module answers.
    handle: i64,
    /// The address that the lookup of an export answers.
    address: i64,
    /// The handle of a resource that the lookup answers.
    resource: i64,
    /// The size of a resource.
    size: u32,
    /// The address of the bytes of a resource.
    bytes: i64,
    /// The string of the table of the strings.
    text: String,
    /// Whether the machine refuses to load a module at all.
    refuses: bool,
}

impl Fake {
    /// A desktop whose module answers the handle and the address.
    fn answering() -> Self {
        Fake {
            handle: 4096,
            address: 8192,
            resource: 12288,
            size: 932,
            bytes: 16384,
            text: String::from("Agent Activation Runtime"),
            ..Self::default()
        }
    }
}

impl Clipboard for Fake {}
impl Com for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
impl Files for Fake {
    /// The bytes of the file are the name of it, so that the test sees what
    /// the machine was given.
    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        if path == "no-such-file.dll" {
            return Err(format!("the file {path} is not there"));
        }
        Ok(path.as_bytes().to_vec())
    }

    /// The resource of the module of the script is the name of it.
    fn resource_read(
        &mut self,
        _path: &str,
        name: &TheNameOfAResource,
        _kind: &TheNameOfAResource,
        _language: Option<u16>,
    ) -> Result<ahk::desktop::TheResourceOfAFile, String> {
        match name {
            TheNameOfAResource::Text(text) => {
                Ok(ahk::desktop::TheResourceOfAFile::Bytes(text.as_bytes().to_vec()))
            }
            TheNameOfAResource::Id(_) => Ok(ahk::desktop::TheResourceOfAFile::NoResource),
        }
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

impl Machine for Fake {
    fn memory_load_library(&mut self, image: &[u8]) -> Result<i64, String> {
        if self.refuses {
            return Err("this desktop cannot load a module into the memory of the machine".to_string());
        }
        self.calls.push(Call::Load(image.to_vec(), self.handle));
        Ok(self.handle)
    }

    fn memory_get_proc_address(
        &mut self,
        module: i64,
        name: &str,
        ordinal: Option<u16>,
    ) -> Result<i64, String> {
        self.calls
            .push(Call::Address(module, name.to_string(), ordinal));
        Ok(self.address)
    }

    fn memory_free_library(&mut self, module: i64) -> Result<(), String> {
        self.calls.push(Call::Free(module));
        Ok(())
    }

    fn memory_find_resource(
        &mut self,
        module: i64,
        name: &TheNameOfAResource,
        kind: &TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<i64, String> {
        self.calls.push(Call::Resource(
            module,
            name.clone(),
            kind.clone(),
            language,
        ));
        Ok(self.resource)
    }

    fn memory_size_of_resource(&mut self, module: i64, resource: i64) -> Result<u32, String> {
        self.calls.push(Call::Size(module, resource, self.size));
        Ok(self.size)
    }

    fn memory_load_resource(&mut self, module: i64, resource: i64) -> Result<i64, String> {
        self.calls
            .push(Call::Bytes(module, resource, self.bytes));
        Ok(self.bytes)
    }

    fn memory_load_string(
        &mut self,
        module: i64,
        id: u32,
        language: Option<u16>,
    ) -> Result<String, String> {
        self.calls.push(Call::String(module, id, language));
        Ok(self.text.clone())
    }

    /// The path of the runner, the module the script runs in.
    fn executable(&mut self) -> Result<String, String> {
        Ok(String::from("/opt/ahk/AutoHotkey.exe"))
    }
}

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

/// Run a script of the dialect against the desktop, and answer the report.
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

/// The script of the gate, with the answer of the call in the first line.
fn the_script_of(gate: &str, call: &str) -> String {
    if gate == "h1" {
        format!("FileAppend, % {call}, *\n")
    } else {
        format!("FileAppend({call}, \"*\")\n")
    }
}

#[test]
fn the_module_of_a_file_is_loaded_and_the_handle_is_answered() {
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let source = the_script_of(gate, "MemoryLoadLibrary(\"the.dll\")");
        let mut desktop = Fake::answering();
        let report = run(&source, dialect, &mut desktop).expect("the script loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "4096", "{gate}");
        // The machine was given the bytes of the file.
        assert_eq!(
            desktop.calls,
            vec![Call::Load(b"the.dll".to_vec(), 4096)],
            "{gate}"
        );
    }
}

#[test]
fn a_file_that_is_not_there_answers_zero_and_the_machine_is_not_asked() {
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let source = the_script_of(gate, "MemoryLoadLibrary(\"no-such-file.dll\")");
        let mut desktop = Fake::answering();
        let report = run(&source, dialect, &mut desktop).expect("the script loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "0", "{gate}");
        assert!(desktop.calls.is_empty(), "{gate}: the machine was asked");
    }
}

#[test]
fn the_empty_text_is_no_file_and_answers_zero() {
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let source = the_script_of(gate, "MemoryLoadLibrary(\"\")");
        let mut desktop = Fake::answering();
        let report = run(&source, dialect, &mut desktop).expect("the script loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "0", "{gate}");
        assert!(desktop.calls.is_empty(), "{gate}: the machine was asked");
    }
}

#[test]
fn a_machine_that_cannot_load_a_module_is_refused_with_its_reason() {
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let source = the_script_of(gate, "MemoryLoadLibrary(\"the.dll\")");
        let mut desktop = Fake::answering();
        desktop.refuses = true;
        let report = run(&source, dialect, &mut desktop).expect("the script loads");
        assert!(!report.ok, "{gate}: the call is refused");
        assert_eq!(
            report.error.as_deref(),
            Some("this desktop cannot load a module into the memory of the machine"),
            "{gate}"
        );
    }
}

#[test]
fn the_export_is_looked_for_by_its_name() {
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let source = the_script_of(gate, "MemoryGetProcAddress(4096, \"GetTickCount\")");
        let mut desktop = Fake::answering();
        let report = run(&source, dialect, &mut desktop).expect("the script loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "8192", "{gate}");
        assert_eq!(
            desktop.calls,
            vec![Call::Address(4096, String::from("GetTickCount"), None)],
            "{gate}"
        );
    }
}

#[test]
fn the_number_is_the_ordinal_of_the_export_under_the_h1_and_the_name_of_it_under_the_h2() {
    // Measured on the binaries of the fork: the h1 reads the ordinal
    // (`MemoryGetProcAddress(h, 1)` answers the address of the export), and
    // the h2 reads the number as the name of the export -- and no export has
    // that name, so the answer is zero.
    let source = the_script_of("h1", "MemoryGetProcAddress(4096, 1)");
    let mut desktop = Fake::answering();
    let report = run(&source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![Call::Address(4096, String::new(), Some(1))],
        "the h1"
    );

    let source = the_script_of("h2", "MemoryGetProcAddress(4096, 1)");
    let mut desktop = Fake::answering();
    let report = run(&source, ahk::dialect::h2(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![Call::Address(4096, String::from("1"), None)],
        "the h2"
    );
}

#[test]
fn the_module_is_released_and_the_answer_is_the_empty_text() {
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let source = the_script_of(gate, "MemoryFreeLibrary(4096)");
        let mut desktop = Fake::answering();
        let report = run(&source, dialect, &mut desktop).expect("the script loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "", "{gate}");
        assert_eq!(desktop.calls, vec![Call::Free(4096)], "{gate}");
    }
}

#[test]
fn the_resource_is_looked_for_by_its_name_and_its_kind() {
    for (gate, dialect) in [("h1", ahk::dialect::h1()), ("h2", ahk::dialect::h2())] {
        let source = the_script_of(gate, "MemoryFindResource(4096, 1, 16)");
        let mut desktop = Fake::answering();
        let report = run(&source, dialect, &mut desktop).expect("the script loads");
        assert!(report.ok, "{gate}: {:?}", report.error);
        assert_eq!(line(&report, 0), "12288", "{gate}");
        assert_eq!(
            desktop.calls,
            vec![Call::Resource(
                4096,
                TheNameOfAResource::Id(1),
                TheNameOfAResource::Id(16),
                None,
            )],
            "{gate}"
        );
    }
}

#[test]
fn the_name_of_a_resource_that_is_a_text_is_the_name_of_it() {
    let source = the_script_of("h1", "MemoryFindResource(4096, \"MUI\", 1)");
    let mut desktop = Fake::answering();
    let report = run(&source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![Call::Resource(
            4096,
            TheNameOfAResource::Text(String::from("MUI")),
            TheNameOfAResource::Id(1),
            None,
        )],
        "the h1"
    );
}

#[test]
fn a_resource_that_is_not_there_answers_the_empty_text() {
    // Measured on the binaries of the fork: the `MemoryFindResource` of a
    // resource that is not there answers the empty text, and not zero.
    let source = the_script_of("h1", "MemoryFindResource(4096, \"NOPE\", \"NOPE\")");
    let mut desktop = Fake::answering();
    desktop.resource = 0;
    let report = run(&source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "");
}

#[test]
fn the_size_and_the_bytes_of_a_resource_are_asked_of_the_machine() {
    let source = the_script_of("h1", "MemorySizeofResource(4096, 12288)");
    let mut desktop = Fake::answering();
    let report = run(&source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "932");
    assert_eq!(desktop.calls, vec![Call::Size(4096, 12288, 932)]);

    let source = the_script_of("h1", "MemoryLoadResource(4096, 12288)");
    let mut desktop = Fake::answering();
    let report = run(&source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "16384");
    assert_eq!(desktop.calls, vec![Call::Bytes(4096, 12288, 16384)]);
}

#[test]
fn the_string_of_an_identifier_is_asked_of_the_machine() {
    let source = the_script_of("h1", "MemoryLoadString(4096, 100)");
    let mut desktop = Fake::answering();
    let report = run(&source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Agent Activation Runtime");
    assert_eq!(desktop.calls, vec![Call::String(4096, 100, None)]);
}

#[test]
fn a_string_that_is_not_there_answers_the_empty_text() {
    let source = the_script_of("h1", "MemoryLoadString(4096, 96)");
    let mut desktop = Fake::answering();
    desktop.text = String::new();
    let report = run(&source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "");
}

#[test]
fn the_module_of_the_memory_of_the_fork_itself_is_not_one_of_this_tree() {
    // The `A_MemoryModule` of the fork is `g_hMemoryModule`, which its
    // `DllMain` sets when the fork itself runs inside a dll that a host
    // loaded from memory: a `MemoryLoadLibrary` of the script does not
    // change it, and it is zero in every other run. This tree is never such
    // a dll, and the answer is zero.
    let source = "FileAppend, % A_MemoryModule, *\n";
    let mut desktop = Fake::answering();
    let report = run(source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
}

#[test]
fn the_resource_of_the_script_is_loaded_under_the_h1_alone() {
    let source = the_script_of("h1", "ResourceLoadLibrary(\"THE.DLL\")");
    let mut desktop = Fake::answering();
    let report = run(&source, ahk::dialect::h1(), &mut desktop).expect("the script loads");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "4096");
    assert_eq!(
        desktop.calls,
        vec![Call::Load(b"THE.DLL".to_vec(), 4096)],
        "the resource of the script was read by the machine"
    );

    // The name is not a name of the h2: the call is refused.
    let source = the_script_of("h2", "ResourceLoadLibrary(\"THE.DLL\")");
    let mut desktop = Fake::answering();
    let report = run(&source, ahk::dialect::h2(), &mut desktop).expect("the script loads");
    assert!(!report.ok, "the name is a name of the h2");
    assert!(desktop.calls.is_empty(), "the machine was asked");
}
