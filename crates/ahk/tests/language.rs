//! The language and the runtime, against a fake desktop.
//!
//! No SSH, no box, no ydotool: the desktop is a fake that records the
//! calls, so these tests are about what the language means, not about what
//! the desktop does. The desktop part is verified against the real box
//! separately.
//!
//! These are a port of the archived Python tests, and the two
//! implementations have to agree.

use ahk::desktop::WindowAnswer;
use ahk::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, PictureOptions, Pictures, Pointer, Processes, Screen, Sound, Timers, TitleMatch, WindowInfo, Windows, WindowsChange, WindowsRead};
use ahk::runtime::{Report, Runtime, Value};
use ahk::{Node, parse};
use std::time::Duration;

/// A desktop that records what it was asked to do.
#[derive(Debug, Default)]
struct Fake {
    calls: Vec<(String, String)>,
    pixels: Vec<((i64, i64), String)>,
    /// Where the pointer is.
    pointer: (i64, i64),
    /// The windows the fake knows about, and the one that is active.
    windows: Vec<String>,
    active: Option<String>,
    /// When it is set, the window questions cannot be answered.
    window_answer_unknown: bool,
    /// A listing of windows, when the case asks about a class or an option.
    listing: Vec<WindowInfo>,
    /// When it is set, the position of the pointer cannot be determined.
    mouse_fails: bool,
    /// When it is set, the read of a pixel answers the sentinel of a
    /// refused read (`CLR_INVALID`), and a copy of a pixel fails.
    refuse_the_pixel: bool,
}

impl Fake {
    fn types(&self) -> Vec<String> {
        self.calls
            .iter()
            .filter(|(kind, _)| kind == "type")
            .map(|(_, value)| value.clone())
            .collect()
    }
}

impl Desktop for Fake {}
impl Pictures for Fake {
    fn load_picture(
        &mut self,
        filename: &str,
        _options: &PictureOptions,
    ) -> Result<Option<u32>, String> {
        self.calls.push(("load-picture".into(), filename.into()));
        Ok(Some(1))
    }
}
impl Network for Fake {}
impl Sound for Fake {}
impl Machine for Fake {
    fn tray_set_icon(&mut self, name: &str) -> Result<(), String> {
        self.calls.push(("tray-icon".into(), name.into()));
        Ok(())
    }
    fn main_window_set_icon(&mut self, name: &str, number: i64) -> Result<(), String> {
        self.calls.push((
            "main-window-icon".into(),
            format!("{name}|{number}"),
        ));
        Ok(())
    }
}
impl Dialogs for Fake {}

impl Files for Fake {
    fn create_shortcut(
        &mut self,
        _target: &str,
        shortcut: &str,
        _working_directory: &str,
        _arguments: &str,
        _description: &str,
        _icon: &str,
        shortcut_key: &str,
        _icon_number: i64,
        _run_state: i64,
    ) -> Result<(), String> {
        self.calls
            .push(("create-shortcut".into(), format!("{shortcut}|{shortcut_key}")));
        Ok(())
    }
    fn list_files(
        &mut self,
        folder: &str,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.calls
            .push(("list_files".into(), format!("{folder}|{pattern}|{mode}")));
        // The pattern of v2 is the tail of the name: "*.txt" is every
        // name that ends with ".txt".
        let wanted = pattern.strip_prefix('*').unwrap_or(pattern);
        Ok(["/work/one.txt", "/work/two.txt", "/work/notes.log"]
            .into_iter()
            .filter(|file| wanted.is_empty() || file.ends_with(wanted))
            .map(|file| file.to_string())
            .collect())
    }
    fn working_directory(&mut self) -> Result<String, String> {
        self.calls.push(("working_directory".into(), String::new()));
        Ok("/work".to_string())
    }
    fn open_with_the_default_program(&mut self, path: &str) -> Result<(), String> {
        self.calls.push(("edit".into(), path.to_string()));
        Ok(())
    }
}

impl Clipboard for Fake {
    fn clipboard_read(&mut self) -> Result<String, String> {
        Ok(String::new())
    }
}

impl Timers for Fake {}

impl Hotkeys for Fake {}

impl Keyboard for Fake {
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        self.calls.push(("type".into(), text.into()));
        Ok(format!("typed {text:?}"))
    }
    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        let mut spelled = modifiers.join("+");
        if !spelled.is_empty() {
            spelled.push('+');
        }
        spelled.push_str(name);
        self.calls.push(("key".into(), spelled.clone()));
        Ok(format!("pressed {spelled}"))
    }
    fn key_down(&mut self, name: &str) -> Result<String, String> {
        self.calls.push(("key_down".into(), name.into()));
        Ok(format!("{name} is down"))
    }
    fn key_up(&mut self, name: &str) -> Result<String, String> {
        self.calls.push(("key_up".into(), name.into()));
        Ok(format!("{name} is up"))
    }
}

impl Pointer for Fake {
    fn mouse_down(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        self.calls.push(("mouse_down".into(), button.into()));
        Ok(format!("{button} is down"))
    }
    fn mouse_up(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        self.calls.push(("mouse_up".into(), button.into()));
        Ok(format!("{button} is up"))
    }
    fn mouse_wheel(
        &mut self,
        _x: Option<i64>,
        _y: Option<i64>,
        direction: &str,
        amount: u32,
    ) -> Result<String, String> {
        self.calls
            .push(("wheel".into(), format!("{direction},{amount}")));
        Ok(format!("the wheel went {direction}"))
    }
    fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
        self.calls
            .push(("click".into(), format!("{x},{y},{button},{count}")));
        Ok(format!("clicked ({x}, {y})"))
    }
    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        self.pointer = (x, y);
        self.calls.push(("move".into(), format!("{x},{y}")));
        Ok(format!("moved to ({x}, {y})"))
    }
    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        if self.mouse_fails {
            return Err("the position cannot be determined".to_string());
        }
        Ok(self.pointer)
    }
}

impl Screen for Fake {
    fn capture(
        &mut self,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        filename: &str,
    ) -> Result<String, String> {
        self.calls.push((
            "capture".into(),
            format!("{x},{y},{width},{height},{filename}"),
        ));
        Ok(format!("/tmp/{filename}"))
    }
    fn pixel(&mut self, x: i64, y: i64) -> Result<String, String> {
        self.calls.push(("pixel".into(), format!("{x},{y}")));
        Ok(self
            .pixels
            .iter()
            .find(|(at, _)| *at == (x, y))
            .map(|(_, colour)| colour.clone())
            .unwrap_or_else(|| "#000000".into()))
    }
    fn the_pixel_read(
        &mut self,
        x: i64,
        y: i64,
    ) -> Result<ahk::desktop::PixelRead, String> {
        if self.refuse_the_pixel {
            return Ok(ahk::desktop::PixelRead::Sentinel);
        }
        let colour = self.pixel(x, y)?;
        Ok(ahk::desktop::PixelRead::of_the_colour(&colour)
            .expect("the colour of the fake is #rrggbb"))
    }
    fn the_pixel_of_a_capture(&mut self, x: i64, y: i64) -> Result<String, String> {
        if self.refuse_the_pixel {
            return Err("(6) The handle is invalid.".into());
        }
        self.pixel(x, y)
    }
    fn pixel_search(
        &mut self,
        _x1: i64,
        _y1: i64,
        _x2: i64,
        _y2: i64,
        colour: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        Ok(self
            .pixels
            .iter()
            .find(|(_, value)| value == colour)
            .map(|(at, _)| *at))
    }
}

impl Windows for Fake {}
impl WindowsRead for Fake {
    fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        if self.listing.is_empty() {
            return Err("this desktop cannot list the windows".to_string());
        }
        Ok(self.listing.clone())
    }
    fn window_active(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        if self.window_answer_unknown {
            return Ok(WindowAnswer::Unknown("this desktop cannot tell".into()));
        }
        // The window that has the focus is a window that is there.
        if let Some(active) = &self.active
            && mode.matches(active, title)? {
                return Ok(WindowAnswer::Active);
            }
        for window in &self.windows {
            if mode.matches(window, title)? {
                return Ok(WindowAnswer::NotActive);
            }
        }
        // A window that is not there is not the active one.
        Ok(WindowAnswer::Absent)
    }
    fn window_exists(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        if self.window_answer_unknown {
            return Ok(WindowAnswer::Unknown("this desktop cannot list".into()));
        }
        if let Some(active) = &self.active
            && mode.matches(active, title)? {
                return Ok(WindowAnswer::Active);
            }
        for window in &self.windows {
            if mode.matches(window, title)? {
                return Ok(WindowAnswer::NotActive);
            }
        }
        // A window that is not there is not there.
        Ok(WindowAnswer::Absent)
    }
    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        Ok(self.active.clone())
    }
}
impl WindowsChange for Fake {
}

impl Processes for Fake {
    fn run(&mut self, command: &str, _window: &str) -> Result<(i32, String, String), String> {
        self.calls.push(("run".into(), command.into()));
        Ok((0, format!("ran {command}\n"), String::new()))
    }

    // The `Run` starts the program and goes on: the pid is the one of the
    // process the fake says it started.
    fn launch(&mut self, command: &str, _window: &str) -> Result<u32, String> {
        self.calls.push(("start".into(), command.into()));
        Ok(4242)
    }

    // The `RunWait` waits for the program.
    fn run_and_wait(
        &mut self,
        command: &str,
        _window: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.calls.push(("run".into(), command.into()));
        Ok((4242, 7, format!("ran {command}\n"), String::new()))
    }
}

impl Native for Fake {}
impl Com for Fake {}

fn run(source: &str) -> (Report, Fake) {
    // The run goes on a thread with a stack of its own: a debug build's
    // frames are heavy, and on a machine with a small test-thread stack
    // (macOS of sixty-four bits ARM) the shallow call of a closure would
    // otherwise reach the stack budget before it returns. The budget is
    // generous; the recursion that never ends still stops at the depth
    // counter, with the same reason.
    let source = source.to_string();
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let mut desktop = Fake::default();
            desktop.pixels.push(((10, 20), "#ff8800".into()));
            let statements = parse(&source).expect("parses");
            let report = Runtime::new(&mut desktop, Duration::from_secs(10))
                .with_stack_budget(8 * 1024 * 1024)
                .with_source(&source)
                .run(&statements);
            (report, desktop)
        })
        .expect("the test thread starts")
        .join()
        .expect("the test thread ends")
}

/// The same, with a timeout of its own.
fn run_with_timeout(source: &str, timeout: Duration) -> (Report, Fake) {
    let mut desktop = Fake::default();
    desktop.pixels.push(((10, 20), "#ff8800".into()));
    let statements = parse(source).expect("parses");
    let report = Runtime::new(&mut desktop, timeout)
        .with_source(source)
        .run(&statements);
    (report, desktop)
}

/// Run a script against a desktop the caller prepared.
fn run_on_in(source: &str, desktop: &mut Fake, dialect: &'static dyn ahk::dialect::Dialect) -> (Report, ()) {
    let statements = ahk::parse_with(source, dialect).expect("parses");
    let report = Runtime::new(desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .with_source(source)
        .run(&statements);
    (report, ())
}

/// The registry of the modules is global, and the tests of this file run in
/// parallel: the lock keeps the module test of one run from seeing the names
/// and the sources of another.
static THE_MODULES_OF_A_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn the_modules_of_a_test() -> std::sync::MutexGuard<'static, ()> {
    THE_MODULES_OF_A_TEST
        .lock()
        .unwrap_or_else(|held| held.into_inner())
}

/// The same, with the source of a module the runner read from disk.
fn run_in_with_module(
    source: &str,
    module: &str,
    module_source: &str,
    dialect: &'static dyn ahk::dialect::Dialect,
) -> (Report, Fake) {
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    ahk::modules::register(module);
    let mut desktop = Fake::default();
    let statements = ahk::parse_with(source, dialect).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .with_source(source)
        .with_module(module, module_source)
        .run(&statements);
    ahk::modules::clear();
    (report, desktop)
}

/// The same, with two modules the runner read from disk: a module may import
/// another one and pass its names on to the script.
fn run_in_with_modules(
    source: &str,
    modules: &[(&str, &str)],
    dialect: &'static dyn ahk::dialect::Dialect,
) -> (Report, Fake) {
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    for (name, _) in modules {
        ahk::modules::register(name);
    }
    let mut desktop = Fake::default();
    let statements = ahk::parse_with(source, dialect).expect("parses");
    let mut runtime = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .with_source(source);
    for (name, module_source) in modules {
        runtime = runtime.with_module(name, module_source);
    }
    let report = runtime.run(&statements);
    ahk::modules::clear();
    (report, desktop)
}

/// The same, with an alias a script imports a module under.
fn run_in_with_module_alias(
    source: &str,
    module: &str,
    module_source: &str,
    alias: &str,
    dialect: &'static dyn ahk::dialect::Dialect,
) -> (Report, Fake) {
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    ahk::modules::register(module);
    ahk::modules::register(alias);
    let mut desktop = Fake::default();
    let statements = ahk::parse_with(source, dialect).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .with_source(source)
        .with_module(module, module_source)
        .run(&statements);
    ahk::modules::clear();
    (report, desktop)
}

/// The same, but speaking the dialect the caller names.
fn run_in(source: &str, dialect: &'static dyn ahk::dialect::Dialect) -> (Report, Fake) {
    let mut desktop = Fake::default();
    let statements = ahk::parse_with(source, dialect).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .with_source(source)
        .run(&statements);
    (report, desktop)
}

/// The same, with a listing of windows for a search by class or by option.
fn run_in_listing(
    source: &str,
    windows: Vec<WindowInfo>,
    dialect: &'static dyn ahk::dialect::Dialect,
) -> (Report, Fake) {
    let mut desktop = Fake {
        listing: windows,
        ..Default::default()
    };
    let statements = ahk::parse_with(source, dialect).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(dialect)
        .with_source(source)
        .run(&statements);
    (report, desktop)
}

/// `ahk_opt` overrides the title-match settings of one window search.
///
/// Measured on the alpha changelog: alpha.25 adds the criterion. With the
/// mode 3, a partial title finds no window unless the criterion asks for
/// the mode 2 for that one search. The v2 reads the criterion as part of
/// the title, and finds none.
#[test]
fn ahk_opt_overrides_the_mode_of_one_window_search_behind_the_gate() {
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let script = concat!(
        "SetTitleMatchMode(3)\n",
        "found := WinExist(\"Untitled ahk_opt 2\")\n",
        "SetTitleMatchMode(2)\n",
    );
    let window = WindowInfo {
        id: 42,
        title: "Untitled - Notepad".into(),
        class: "Notepad".into(),
        ..Default::default()
    };
    let (report, _) = run_in_listing(script, vec![window.clone()], ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("found"), Some(&Value::Int(0)));
    let (report, _) = run_in_listing(script, vec![window], ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("found"), Some(&Value::Int(42)));
}

// -- #Requires ---------------------------------------------------------------
//
// Measured on the binaries of both dialects, and on the tree after the
// change: the line names the dialect the script needs -- `v1` or `v2` -- and
// nothing else. The dialects are names and not sub-versions, and the tree has
// no second name of its own to put in the line: the project is called `ahk`,
// and a name made up for the directive would be a name to keep in step with
// the first.
//
// The line still tells the two implementations apart, because mainline
// AutoHotkey reads the first word as the name of the interpreter: measured on
// the binary of v2.0.33, `#Requires v2` is refused with "This script requires
// v2. Current interpreter: AutoHotkey v2.0.33 64-bit.".
//
// The refusal comes when the script loads, and not when it runs: measured on
// the binary of the v2.0.33, the directive is read with the rest of the
// script, and a script that asks for a version the interpreter does not carry
// never runs. The words of the refusal are the ones of the upstream
// (`source/script.cpp:3931`), and the directive with no parameter is refused
// with "Parameter #1 required" (`source/script.h:155`).

/// The message of the refusal of a script that the tree does not load.
fn the_refusal_at_load(source: &str) -> String {
    parse(source)
        .expect_err("the script is refused when it loads")
        .message
}

/// The same, under a dialect the caller names.
fn the_refusal_at_load_in(source: &str, dialect: &'static dyn ahk::dialect::Dialect) -> String {
    ahk::parse_with(source, dialect)
        .expect_err("the script is refused when it loads")
        .message
}

#[test]
fn the_dialect_alone_is_the_requirement() {
    let (report, _) = run("#Requires v2\nFileAppend \"ok\", \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok"]);
}

#[test]
fn the_tree_answers_to_the_mainline_name_as_well() {
    // For a script that is meant to run in both: the mainline binary accepts
    // this line too.
    let (report, _) = run("#Requires AutoHotkey v2\nFileAppend \"ok\", \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok"]);
}

#[test]
fn the_mainline_name_alone_is_accepted() {
    // Measured on the binary of v2.0.33: the name without a dialect asks for
    // the interpreter and not for a dialect, and it runs.
    let (report, _) = run("#Requires AutoHotkey\nFileAppend \"ok\", \"*\"");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn the_other_dialect_is_refused() {
    // The refusal comes when the script loads, and the words are the ones of
    // the upstream.
    let error = the_refusal_at_load("#Requires v1");
    assert!(error.contains("This script requires v1."), "{error}");
    assert!(
        error.contains("Current interpreter: AutoHotkey v2.0.34 64-bit"),
        "{error}"
    );
}

#[test]
fn a_dialect_that_does_not_exist_is_refused() {
    let error = the_refusal_at_load("#Requires v3");
    assert!(error.contains("This script requires v3."), "{error}");
}

#[test]
fn the_invented_name_of_the_tree_is_not_a_name_of_the_tree() {
    // `RustAhk` was a candidate for the line and it is not the name of the
    // project. It is refused like any other word that is not the dialect.
    let error = the_refusal_at_load("#Requires RustAhk v2");
    assert!(
        error.contains("This script requires RustAhk v2."),
        "{error}"
    );
}

#[test]
fn an_empty_requires_says_the_parameter_is_required() {
    // Measured on the binary of the v2.0.33: the directive with no parameter
    // is refused at the load, with the words of the upstream
    // (`ERR_PARAM1_REQUIRED`).
    let error = the_refusal_at_load("#Requires");
    assert_eq!(error, "Parameter #1 required");
}

#[test]
fn a_requires_with_a_third_word_is_refused() {
    let error = the_refusal_at_load("#Requires AutoHotkey v2 extra");
    assert!(
        error.contains("This script requires AutoHotkey v2 extra."),
        "{error}"
    );
}

#[test]
fn the_comma_after_the_name_is_no_action_for_the_v2_family() {
    // Measured on 2026-12-20 through the isolated desktop of the oracle hub:
    // v2.0.33 and v2.1-alpha.40 refuse `#Requires, AutoHotkey v2.0` with
    // "This line does not contain a recognized action." and the text of the
    // line, because the comma is a part of the name of the directive for
    // them. AHK_H 2.0-beta.1 refuses it the same way.
    for dialect in [
        ahk::dialect::v2(),
        ahk::dialect::v2_1(),
        ahk::dialect::h2(),
    ] {
        let error = the_refusal_at_load_in("#Requires, AutoHotkey v2.0", dialect);
        assert!(
            error.contains("This line does not contain a recognized action."),
            "{}: {error}",
            dialect.the_name_to_parse_again()
        );
        assert!(
            error.contains("Specifically: #Requires, AutoHotkey v2.0"),
            "{}: {error}",
            dialect.the_name_to_parse_again()
        );
    }
    // Measured on the same round: v1.1.37.02 x64 and x86 and AHK_H
    // 1.1.37.02-H run `#Requires, AutoHotkey v1.1`.
    for dialect in [ahk::dialect::v1(), ahk::dialect::h1()] {
        let (report, _) = run_in(
            &format!("#Requires, AutoHotkey {}\nFileAppend, ok, *", "v1.1"),
            dialect,
        );
        assert!(
            report.ok,
            "{}: {:?}",
            dialect.the_name_to_parse_again(),
            report.error
        );
        assert_eq!(report.output, vec!["ok"]);
    }
}

#[test]
fn the_build_specifier_of_the_requirement_measured_on_the_binaries() {
    // Measured on 2026-12-20 through the isolated desktop of the oracle hub,
    // x64 and x86: the v2 family runs `64-bit` on its 64-bit build and
    // `32-bit` on its 32-bit build, and refuses `Unicode`, `ANSI`, `U64`,
    // `U32` and `A32` on every build -- v2.0.33 and v2.1-alpha.40 read only
    // the bitness of the interpreter, and `Unicode` is a word they cannot
    // read at all. The v1 family reads the encoding as well: v1.1.37.02 runs
    // `AutoHotkey Unicode` and refuses `AutoHotkey ANSI`.
    for requirement in [
        "#Requires AutoHotkey Unicode",
        "#Requires AutoHotkey ANSI",
        "#Requires AutoHotkey U64",
        "#Requires AutoHotkey U32",
        "#Requires AutoHotkey A32",
        "#Requires AutoHotkey v2.0 Unicode",
        "#Requires AutoHotkey v2.0 U64",
    ] {
        let error = the_refusal_at_load(requirement);
        assert!(
            error.starts_with("This script requires "),
            "{requirement} is met: {error}"
        );
    }
    // The pre-release of the v2.1 refuses the same word: measured on
    // v2.1-alpha.40, which refuses `AutoHotkey v2.1-alpha.16 Unicode` while
    // it runs `AutoHotkey v2.1-alpha.16 64-bit`.
    let error = the_refusal_at_load_in(
        "#Requires AutoHotkey v2.1-alpha.16 Unicode",
        ahk::dialect::v2_1(),
    );
    assert!(error.starts_with("This script requires "), "{error}");
    let (report, _) = run_in(
        "#Requires AutoHotkey v2.1-alpha.16 64-bit\nFileAppend \"ok\", \"*\"",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);

    // The bitness is the one of the interpreter that runs, as it is for the
    // binaries: the tree builds 64-bit here, so `64-bit` is met.
    if core::mem::size_of::<usize>() == 8 {
        for dialect in [
            ahk::dialect::v1(),
            ahk::dialect::h1(),
            ahk::dialect::v2(),
            ahk::dialect::v2_1(),
        ] {
            let (report, _) = run_in(
                "#Requires AutoHotkey 64-bit\nFileAppend \"ok\", \"*\"",
                dialect,
            );
            assert!(
                report.ok,
                "{}: {:?}",
                dialect.the_name_to_parse_again(),
                report.error
            );
        }
        // The AHK_H v2 reads no build specifier at all: measured on AHK_H
        // 2.0-beta.1, x64 and x86, where `64-bit` and `32-bit` are both
        // refused.
        for requirement in ["#Requires AutoHotkey 64-bit", "#Requires AutoHotkey 32-bit"] {
            let error = the_refusal_at_load_in(requirement, ahk::dialect::h2());
            assert!(error.starts_with("This script requires "), "{error}");
        }
    }

    // The v1 family reads the encoding, and only the one it carries.
    let (report, _) = run_in(
        "#Requires AutoHotkey Unicode\nFileAppend, ok, *",
        ahk::dialect::v1(),
    );
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn the_shorthand_of_the_tree_is_refused_by_the_binaries_and_kept_here() {
    // Measured on 2026-12-20: v2.1-alpha.40 refuses `#Requires v2.1` with
    // "This script requires v2.1." and v2.0.33 refuses `#Requires v2` with
    // "This script requires v2." -- the single word is the name of the
    // interpreter to them, and no version follows it. The tree keeps the
    // shorthand, because `#Requires ks` and `#Requires ks20` have no other
    // spelling; this test pins the divergence deliberately.
    for (source, dialect) in [
        ("#Requires v2.1\nFileAppend \"ok\", \"*\"", ahk::dialect::v2_1()),
        ("#Requires v2\nFileAppend \"ok\", \"*\"", ahk::dialect::v2()),
    ] {
        let (report, _) = run_in(source, dialect);
        assert!(
            report.ok,
            "{}: {:?}",
            dialect.the_name_to_parse_again(),
            report.error
        );
    }
}

#[test]
fn the_v1_dialect_is_met_under_the_v1_dialect() {
    let (report, _) = run_in("#Requires v1\nFileAppend, ok, *", ahk::dialect::v1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok"]);
}

#[test]
fn the_v2_dialect_is_refused_under_the_v1_dialect() {
    // The v1 has its own words: the upstream of the v1 names the encoding as
    // well (`source/script.cpp:3711`).
    let error = the_refusal_at_load_in("#Requires v2", ahk::dialect::v1());
    assert!(error.contains("This script requires v2."), "{error}");
    assert!(
        error.contains("Current interpreter: AutoHotkey v1.1.37.02 Unicode 64-bit"),
        "{error}"
    );
}

#[test]
fn the_version_of_the_interpreter_is_met() {
    // The line of mainline AutoHotkey names the version and not the dialect.
    // Measured on the binary of v2.0.19: all the forms below
    // are met by the 2.0.19, and a version that is written without the `v`
    // is the same version as the one with it.
    //
    // The release of the tree is the 2.0.34, and the forms below name it:
    // the comparison is numeric, and the numbers are the ones of the
    // dialect that runs.
    for requirement in [
        "#Requires AutoHotkey v2.0",
        "#Requires AutoHotkey v2.0.34",
        "#Requires AutoHotkey v2.0.34+",
        "#Requires AutoHotkey 2.0.34",
        "#Requires AutoHotkey >=2.0",
        "#Requires AutoHotkey >2.0",
        "#Requires AutoHotkey <2.1",
        "#Requires AutoHotkey <=2.0.34",
        "#Requires AutoHotkey =2.0.34",
    ] {
        let (report, _) = run(&format!("{requirement}\nFileAppend \"ok\", \"*\""));
        assert!(report.ok, "{requirement}: {:?}", report.error);
        assert_eq!(report.output, vec!["ok"]);
    }
}

#[test]
fn a_later_version_is_refused() {
    // The release of the tree is the 2.0.34, so the version that is later
    // than it is the 2.0.35.
    for requirement in [
        "#Requires AutoHotkey v2.0.35",
        "#Requires AutoHotkey v2.1",
        "#Requires AutoHotkey >=2.1",
        "#Requires AutoHotkey <>2.0.34",
        "#Requires AutoHotkey =2.0",
    ] {
        let error = the_refusal_at_load(requirement);
        assert!(
            error.starts_with("This script requires "),
            "{requirement} is met, and it is not a version of this tree: {error}"
        );
    }
}

#[test]
fn a_requirement_of_another_major_version_is_refused() {
    // Measured on the binary of v2.0.19: the v2 does not meet a
    // requirement of the v1, although 2.0.19 is the later version. The
    // dialects are not versions of one another.
    let error = the_refusal_at_load("#Requires AutoHotkey v1.1");
    assert!(
        error.contains("This script requires AutoHotkey v1.1."),
        "{error}"
    );
}

#[test]
fn a_pre_release_requirement_is_older_than_the_release() {
    // Measured on the binary of v2.0.33: the pre-release is
    // everything from the first dash on, and a version that carries it is
    // older than the same version without it -- the rule of `VerCompare`.
    // The interpreter is a release, so it meets a requirement of its own
    // pre-release and is greater than it, but it is not equal to it. A bare
    // trailing dash is a pre-release too.
    for requirement in [
        "#Requires AutoHotkey v2.0.34-alpha.1",
        "#Requires AutoHotkey v2.0.34-alpha",
        "#Requires AutoHotkey v2.0.34-beta.2",
        "#Requires AutoHotkey v2.0.34-rc1",
        "#Requires AutoHotkey v2.0.34-",
        "#Requires AutoHotkey 2.0.34-alpha.1",
        "#Requires AutoHotkey >=2.0.34-alpha.1",
        "#Requires AutoHotkey >2.0.34-alpha.1",
        "#Requires AutoHotkey v2.0.34-alpha.1+",
        "#Requires AutoHotkey v2.0-alpha.31",
        "#Requires AutoHotkey v2.0.34-alpha.1.2.3.4",
    ] {
        let (report, _) = run(&format!("{requirement}\nFileAppend \"ok\", \"*\""));
        assert!(report.ok, "{requirement}: {:?}", report.error);
        assert_eq!(report.output, vec!["ok"]);
    }
    // The release is not equal to its own pre-release, and a later version
    // is refused whatever pre-release it carries.
    for requirement in [
        "#Requires AutoHotkey =2.0.34-alpha.1",
        "#Requires AutoHotkey =2.0.34-",
        "#Requires AutoHotkey v2.1-alpha.10",
    ] {
        let error = the_refusal_at_load(requirement);
        assert!(
            error.starts_with("This script requires "),
            "{requirement} is met, and it is not a version of this tree: {error}"
        );
    }
}

#[test]
fn a_send_types_the_text() {
    let (report, desktop) = run("Send \"hello\"");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["hello"]);
}

#[test]
fn a_send_with_a_key_presses_it() {
    let (report, desktop) = run("Send \"a{Enter}b\"");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["a", "b"]);
    assert!(desktop.calls.contains(&("key".into(), "Enter".into())));
}

#[test]
fn an_assignment_sets_a_variable() {
    let (report, desktop) = run("x := 41 + 1\nSend \"%x%\"");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["42"]);
}

#[test]
fn a_concatenation_uses_the_dot() {
    let (report, desktop) = run("a := \"x\"\nb := a . \"y\"\nSend b");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["xy"]);
}

#[test]
fn an_if_takes_the_branch_that_holds() {
    let (report, desktop) =
        run("x := 5\nIf x > 3 {\n  Send \"big\"\n} Else {\n  Send \"small\"\n}");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["big"]);
}

#[test]
fn an_if_with_no_else_does_nothing_when_false() {
    let (report, desktop) = run("x := 1\nIf x > 3 {\n  Send \"big\"\n}");
    assert!(report.ok);
    assert!(desktop.types().is_empty());
}

#[test]
fn a_while_runs_until_the_condition_breaks() {
    let (report, desktop) = run("i := 0\nWhile i < 3 {\n  i := i + 1\n}\nSend \"%i%\"");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["3"]);
}

#[test]
fn a_loop_runs_its_body_n_times() {
    let (report, desktop) = run("Loop 3 {\n  Send \"x\"\n}");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["x", "x", "x"]);
}

#[test]
fn a_break_leaves_the_loop() {
    let (report, desktop) =
        run("i := 0\nLoop 10 {\n  i := i + 1\n  If i = 2 {\n    Break\n  }\n}\nSend \"%i%\"");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["2"]);
}

#[test]
fn a_continue_skips_the_rest_of_the_body() {
    let (report, desktop) =
        run("i := 0\nLoop 3 {\n  i := i + 1\n  If i < 3 {\n    Continue\n  }\n  Send \"%i%\"\n}");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["3"]);
}

#[test]
fn a_run_starts_the_program_and_goes_on() {
    // Measured on the binary of v2.0.33:
    // the `Run` answers an empty text at once, and says nothing of the
    // program; the `RunWait` is the one that waits and answers the code.
    let (report, desktop) = run("Run \"echo hello\"");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop
            .calls
            .iter()
            .any(|(call, argument)| call == "start" && argument == "echo hello"),
        "{:?}",
        desktop.calls
    );
    assert!(report.output.is_empty(), "{:?}", report.output);
}

#[test]
fn a_run_wait_carries_the_output() {
    let (report, _desktop) = run("RunWait \"echo hello\"");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        report
            .output
            .iter()
            .any(|line| line.contains("ran echo hello"))
    );
}

#[test]
fn a_run_answers_nothing_and_a_run_wait_answers_the_code() {
    // The script of the first case carried a stray quote after `Send(a)`,
    // and the parser took it for a text that was never closed. Measured on
    // the headless v2.0.33 (`scripts/ask-the-official.py`, `check`): the
    // official refuses it with `Missing """` and `Specifically: Send(a)"`,
    // which is the answer of the tree, so the quote is a typo of the case
    // and not a script the parser has to take.
    let (report, desktop) = run("a := Run(\"cmd\")\nSend(a)");
    assert!(report.ok, "{:?}", report.error);
    // The answer of the `Run` is the empty text, and the `Send` of a text
    // that is empty has no piece at all -- measured on the binary of
    // v2.0.19, and the rule the tree carries: the desktop is not asked to
    // type anything. The `Send ""` of the headless v2.0.33 runs and says
    // nothing (`scripts/ask-the-official.py`, `run`).
    assert_eq!(report.variables.get("a"), Some(&Value::Text("".into())));
    assert!(desktop.types().is_empty(), "{:?}", desktop.types());
    let (report, desktop) = run("a := RunWait(\"cmd\")\nSend(a)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["7"]);
}

#[test]
fn a_run_gives_the_pid_to_the_variable_and_goes_on() {
    let (report, desktop) = run("pid := 0\nRun(\"cmd\", , , &pid)\nSend(pid)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["4242"]);
}

#[test]
fn the_power_binds_tighter_than_the_unary_minus() {
    // Measured on the binary of v2.0.19: `-2 ** 2` is -4
    // there, and not 4.
    let (report, _desktop) = run("x := -2 ** 2");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(-4)));
}

#[test]
fn a_pixel_get_reads_the_colour() {
    // Measured on the isolated desktop of `ahk-mcp` against the v2.0.33 and
    // the v2.1-alpha.40: the colour is a String of the form `0xRRGGBB`,
    // the format `_stprintf(buf, _T("0x%06X"), bgr_to_rgb(color))` of
    // `script_autoit.cpp:174-206` of the v2.0.34. The official does not
    // make a variable named `pixel`.
    let (report, _desktop) = run("c := PixelGetColor(10, 20)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("c"),
        Some(&Value::Text("0xFF8800".into()))
    );
    assert_eq!(report.variables.get("pixel"), None);
}

#[test]
fn a_pixel_get_prints_the_sentinel_of_a_refused_read_as_white() {
    // Measured on the isolated desktop of `ahk-mcp` against the v2.0.33 and
    // the v2.1-alpha.40, where `GetPixel` answers `CLR_INVALID`
    // (`0xFFFFFFFF`): `PixelGetColor` returns the String `0xFFFFFF`, the
    // low three bytes of the sentinel (the `bgr_to_rgb` of the v2.0.34
    // keeps three bytes), and the `Slow` mode throws the failure of the
    // copy of the pixel, "(6) The handle is invalid.".
    let source = "c := PixelGetColor(10, 20)\nFileAppend \"c=\" c \" type=\" Type(c), \"*\"\n";
    let statements = parse(source).expect("parses");
    let mut desktop = Fake {
        refuse_the_pixel: true,
        ..Fake::default()
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_source(source)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output.concat(), "c=0xFFFFFF type=String");

    let source = "c := PixelGetColor(10, 20, \"Slow\")\n";
    let statements = parse(source).expect("parses");
    let mut desktop = Fake {
        refuse_the_pixel: true,
        ..Fake::default()
    };
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_source(source)
        .run(&statements);
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("(6) The handle is invalid."));
}

#[test]
fn a_screenshot_captures_the_region() {
    let (report, desktop) = run("Screenshot 0, 0, 100, 50, \"shot.png\"");
    assert!(report.ok);
    assert!(
        desktop
            .calls
            .contains(&("capture".into(), "0,0,100,50,shot.png".into()))
    );
}

#[test]
fn a_click_clicks_at_the_position() {
    let (report, desktop) = run("Click 40, 50");
    assert!(report.ok);
    assert!(
        desktop
            .calls
            .contains(&("click".into(), "40,50,left,1".into()))
    );
}

#[test]
fn a_msg_is_collected_as_output() {
    let (report, _desktop) = run("MsgBox \"the answer\"");
    assert_eq!(report.output, vec!["the answer"]);
}

#[test]
fn a_directive_that_is_already_the_case_is_accepted() {
    let (report, _desktop) = run("#NoTrayIcon\n#SingleInstance\n#ErrorStdOut\nMsgBox \"ok\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok"]);
}

#[test]
fn a_requires_that_is_met_is_accepted() {
    let (report, _desktop) = run("#Requires AutoHotkey v2\nMsgBox \"ok\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok"]);
}

#[test]
fn a_requires_for_the_dialect_of_the_run_is_accepted() {
    let (report, _desktop) = run("#Requires v2\nMsgBox \"ok\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok"]);
}

#[test]
fn a_requires_that_is_not_met_fails_the_script() {
    // The script does not even load: the refusal comes before the run.
    let error = the_refusal_at_load("#Requires AutoHotkey v1\nMsgBox \"ok\"");
    assert!(error.contains("requires"), "{error}");
}

#[test]
fn a_directive_this_runtime_does_not_carry_fails_with_the_reason() {
    // The `#MaxMem` is a directive of the v1, and the v2.0.33 refuses
    // it at the load with "This line does not contain a recognized
    // action." -- measured on the binary of v2.0.33. The
    // tree refuses it the same way.
    let error = parse("#MaxMem 100\nMsgBox \"ok\"").expect_err("the directive is refused");
    assert!(
        error.message.contains("recognized action"),
        "{:?}",
        error.message
    );
    assert_eq!(error.line, 1);
}

#[test]
fn a_directive_that_the_v2_accepts_and_the_tree_cannot_do_is_accepted() {
    // The `#UseHook` is a directive of the v2, and the v2.0.33 accepts
    // it -- measured on the binary of v2.0.33. The tree
    // has one hook, the one of the box, and the directive changes
    // nothing here.
    let (report, _desktop) = run("#UseHook\nMsgBox \"ok\"");
    assert!(report.ok, "{:?}", report.error);
}

/// The options of a hotstring are the ones of the v2.0.33.
///
/// Measured on the binary of the v2.0.33: an option of a hotstring that is
/// not one of them is refused at the load with "Invalid option." and the
/// text that is from it to the end of the options. The v2.0.31 ignored it.
#[test]
fn an_option_of_a_hotstring_that_the_v2_does_not_know_is_refused() {
    let error = parse("#Hotstring Y\n").expect_err("the option is refused");
    assert_eq!(error.message, "Invalid option.\n     Specifically: Y");
    assert_eq!(error.line, 1);
}

/// The text of the refusal names the option and the rest of it.
///
/// Measured on the binary of the v2.0.33: the `R` of the `RndChars` is an
/// option of a hotstring, and the `n` that follows it is not, so the refusal
/// names the text that is from the `n`.
#[test]
fn the_refusal_of_an_option_names_the_text_that_is_from_it() {
    let error = parse("#Hotstring RndChars\n").expect_err("the option is refused");
    assert_eq!(
        error.message,
        "Invalid option.\n     Specifically: ndChars"
    );
}

/// The end characters of the hotstrings are a word of their own.
///
/// Measured on the binary of the v2.0.33: the `EndChars` and the characters
/// that follow it are the end characters, and the `EndCharsX` is an option
/// that the v2 does not know.
#[test]
fn the_end_characters_of_the_hotstrings_are_not_an_option() {
    let (report, _desktop) = run("#Hotstring EndChars `,\nMsgBox \"ok\"");
    assert!(report.ok, "{:?}", report.error);
    let error = parse("#Hotstring EndCharsX `,\n").expect_err("the option is refused");
    assert_eq!(
        error.message,
        "Invalid option.\n     Specifically: EndCharsX `,"
    );
}

/// The options of a hotstring of the script are checked at the load.
///
/// Measured on the binary of the v2.0.33: the options of a hotstring are the
/// text that is between the first colon and the two colons of the trigger,
/// and an option that the v2 does not know is refused with "Invalid option."
#[test]
fn the_options_of_a_hotstring_of_the_script_are_checked_at_the_load() {
    let error = parse(":Y:btw::by the way\n").expect_err("the option is refused");
    assert_eq!(
        error.message,
        "Invalid option.\n     Specifically: Y:btw"
    );
    let (report, _desktop) = run(":C:btw::by the way\nMsgBox \"ok\"");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_loop_that_parses_a_text_runs_the_body_once_for_each_piece() {
    let (report, desktop) = run("Loop Parse \"a,b,c\", \",\" {\n  Send \"%A_LoopField%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["a", "b", "c"]);
}

#[test]
fn a_loop_that_parses_a_text_counts_the_pieces() {
    let (report, _desktop) = run("Loop Parse \"a,b\", \",\" {\n  Send \"%A_Index%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    let (report, _desktop) =
        run("Loop Parse \"a,b\", \",\" {\n  last := A_Index\n}\nSend \"%last%\"");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_loop_over_the_registry_fails_with_the_reason() {
    let (report, _desktop) = run("Loop Reg \"HKLM\\\\*\" {\n}");
    assert!(!report.ok);
    assert!(
        report.error.as_deref().unwrap_or("").contains("registry"),
        "{:?}",
        report.error
    );
}

#[test]
fn a_string_is_read_where_it_is_written() {
    // The name is the name of the scope that is writing the string, so
    // a string a function returns still knows its own parameter.
    let (report, desktop) =
        run("Greet(name) {\n  return \"hello %name%\"\n}\nSend Greet(\"world\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["hello world"]);
}

#[test]
fn a_property_can_be_in_a_string() {
    let (report, desktop) = run("class Point {\n  x := 3\n}\np := Point()\nSend \"%p.x%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["3"]);
}

#[test]
fn a_builtin_is_a_value() {
    let (report, desktop) = run("f := Abs\nSend \"%f.Name%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["Abs"]);
}

#[test]
fn a_function_in_a_variable_can_be_called() {
    let (report, desktop) = run("f := Abs\nSend f.Call(3)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["3"]);
}

#[test]
fn a_function_knows_how_many_parameters_it_wants() {
    let (report, desktop) = run("f := Abs\nSend \"%f.MinParams% %f.MaxParams%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1 1"]);
}

#[test]
fn a_builtin_is_a_builtin() {
    // `IsBuiltIn` is a property of v2, and not a method.
    let (report, desktop) = run("f := Abs\nSend f.IsBuiltIn");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1"]);
}

#[test]
fn the_is_built_in_of_a_function_is_not_a_method() {
    let (report, _) = run("f := Abs\nMsgBox f.IsBuiltIn()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Func\" has no method named \"IsBuiltIn\".")
    );
}

#[test]
fn an_object_knows_what_it_has() {
    let (report, desktop) = run(
        "class Point {\n  x := 3\n  Show() {\n    return \"x\"\n  }\n}\n\
         p := Point()\n\
         Send p.HasProp(\"x\") . \" \" . p.HasProp(\"y\") . \" \" . p.HasMethod(\"Show\")",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1 0 1"]);
}

#[test]
fn an_object_knows_the_class_it_is_of() {
    let (report, desktop) = run(
        "class Base {\n}\nclass Child extends Base {\n}\nclass Other {\n}\nc := Child()\n\
         Send c.HasBase(Base.Prototype) . \" \" . c.HasBase(Other.Prototype)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1 0"]);
}

#[test]
fn a_property_can_be_defined_and_taken_away() {
    let (report, desktop) = run(
        "class Box {\n}\nb := Box()\nb.DefineProp(\"x\", {Value: 7})\ny := b.x\n\
         z := b.DeleteProp(\"x\")\nSend \"%y% %z%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["7 7"]);
}

#[test]
fn an_object_that_is_called_is_asked_through_call() {
    // Measured on the binary of v2.0.19: the object is
    // asked through its `Call` method.
    let (report, desktop) = run("class Adder {\n  Call(a, b) {\n    return a + b\n  }\n}\n\
         add := Adder()\nSend add(2, 3)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["5"]);
}

#[test]
fn an_object_without_a_call_method_says_so() {
    let (report, _) = run("class Plain {\n}\n\
         p := Plain()\nMsgBox p(2, 3)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Plain\" has no method named \"Call\".")
    );
}

#[test]
fn a_method_that_is_not_there_is_asked_through_the_call_of_the_class() {
    // The `__Call` of v2 takes the name of the method and the
    // parameters of the call.
    let (report, desktop) = run(
        "class Adder {\n  __Call(name, params) {\n    return \"%name% %params.Length%\"\n  }\n}\n\
         add := Adder()\nSend add.Unknown(2, 3)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["Unknown 2"]);
}

#[test]
fn a_class_has_a_method_and_a_property() {
    let (report, desktop) = run(
        "class Point {\n  x := 3\n  Greet() {\n    return \"hello\"\n  }\n}\n\
         p := Point()\nSend p.Greet()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["hello"]);
}

#[test]
fn a_property_of_an_instance_can_be_read() {
    let (report, _desktop) = run("class Point {\n  x := 3\n}\np := Point()\nSend \"%p.x%\"");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_property_of_an_instance_can_be_written() {
    let (report, desktop) =
        run("class Point {\n  x := 3\n}\np := Point()\np.x := 7\nSend \"%p.x%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["7"]);
}

#[test]
fn a_method_sees_the_object_it_was_called_on() {
    let (report, desktop) = run(
        "class Point {\n  x := 3\n  Show() {\n    return \"x is %this.x%\"\n  }\n}\n\
         p := Point()\nSend p.Show()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["x is 3"]);
}

#[test]
fn a_class_can_extend_another_one() {
    let (report, desktop) = run("class Base {\n  Who() {\n    return \"base\"\n  }\n}\n\
         class Child extends Base {\n  Who() {\n    return \"child\"\n  }\n}\n\
         c := Child()\nSend c.Who()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["child"]);
}

#[test]
fn a_method_of_the_class_it_extends_is_there() {
    let (report, desktop) = run("class Base {\n  Who() {\n    return \"base\"\n  }\n}\n\
         class Child extends Base {\n}\nc := Child()\nSend c.Who()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["base"]);
}

#[test]
fn a_new_may_build_the_object() {
    let (report, desktop) = run(
        "class Point {\n  __New(x) {\n    this.x := x\n  }\n  x := 0\n}\n\
         p := Point(9)\nSend \"%p.x%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["9"]);
}

#[test]
fn a_get_is_asked_when_the_property_is_not_there() {
    let (report, desktop) = run(
        "class Box {\n  __Get(name, params) {\n    return \"asked for %name%\"\n  }\n}\n\
         b := Box()\nSend b.Whatever",
    );
    assert!(report.ok, "{:?}", report.error);
    // The name is the name the script wrote.
    assert_eq!(desktop.types(), vec!["asked for Whatever"]);
}

#[test]
fn a_set_is_told_when_the_property_is_written() {
    // Measured on v2.0.33: writing a nonexistent property inside `__Set` recurses
    // into `__Set`; storing own properties inside `__Set` uses `DefineProp`.
    let (report, desktop) = run(
        "class Box {\n  __Set(name, params, value) {\n    this.DefineProp(\"seen\", {value: name})\n    this.DefineProp(\"written\", {value: value})\n  }\n}\n\
         b := Box()\nb.thing := 1\nSend b.seen \" \" b.written",
    );
    assert!(report.ok, "{:?}", report.error);
    // The value that is written goes with the name.
    assert_eq!(desktop.types(), vec!["thing 1"]);
}

#[test]
fn a_get_takes_the_parameters_of_the_access() {
    // Measured on the binary of v2.0.19: the brackets of
    // the access are the parameters of the meta-function.
    let (report, desktop) = run(
        "class Box {\n  __Get(name, params) {\n    return \"%name% %params.Length%\"\n  }\n}\n\
         b := Box()\nSend b.Whatever[1]",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["Whatever 1"]);
}

#[test]
fn a_get_handles_the_whole_access() {
    // The answer of the meta-function is the answer of the access: the
    // brackets are its parameters and not an index of its answer.
    let (report, desktop) = run(
        "class Box {\n  __Get(name, params) {\n    return \"the answer\"\n  }\n}\n\
         b := Box()\nSend b.Whatever[1]",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["the answer"]);
}

#[test]
fn a_set_takes_the_value_that_is_written() {
    let (report, desktop) = run(
        "class Box {\n  __Set(name, params, value) {\n    this.DefineProp(\"written\", {value: value})\n  }\n}\n\
         b := Box()\nb.thing := 7\nSend b.written",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["7"]);
}

#[test]
fn a_function_is_a_value() {
    // The name of a function is the name the script wrote, and not the
    // name it is looked up by.
    let (report, desktop) = run("Add(a, b) {\n  return a + b\n}\nf := Add\nSend f.Name");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["Add"]);
}

#[test]
fn a_parameter_may_carry_a_default() {
    let (report, desktop) = run("Add(a, b := 2) {\n  return a + b\n}\nSend Add(1)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["3"]);
}

#[test]
fn a_method_called_with_too_few_arguments_fails_with_the_reason() {
    // Measured on the binary of v2.0.19.
    let (report, _desktop) =
        run("class Thing {\n  Method(a) {\n    return a\n  }\n}\nt := Thing()\nt.Method()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Missing a required parameter.")
    );
    assert_eq!(report.error_line, Some(7));
}

#[test]
fn a_method_called_with_too_many_arguments_fails_with_the_reason() {
    let (report, _desktop) =
        run("class Thing {\n  Method(a) {\n    return a\n  }\n}\nt := Thing()\nt.Method(1, 2)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Too many parameters passed to function.")
    );
    assert_eq!(report.error_line, Some(7));
}

#[test]
fn a_method_without_parameters_runs_when_none_are_given() {
    let (report, desktop) = run(
        "class Thing {\n  Method() {\n    return \"the answer\"\n  }\n}\nt := Thing()\nSend t.Method()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["the answer"]);
}

#[test]
fn a_method_takes_the_default_of_a_parameter_that_is_not_given() {
    let (report, desktop) = run(
        "class Thing {\n  Method(a := \"the default\") {\n    return a\n  }\n}\nt := Thing()\nSend t.Method()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["the default"]);
}

#[test]
fn a_parameter_may_take_the_rest_of_the_arguments() {
    let (report, desktop) = run("Add(a, rest*) {\n  return a + rest.Length\n}\nSend Add(1, 2, 3)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["3"]);
}

#[test]
fn a_call_with_too_few_arguments_fails_with_the_reason() {
    // The v2 checks the arity of a function of the script at the load.
    let error = parse("Add(a, b) {\n  return a + b\n}\nAdd(1)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: Add"
    );
    assert_eq!(error.line, 4);
}

#[test]
fn a_call_with_too_many_arguments_fails_with_the_reason() {
    // The v2 checks the arity of a function of the script at the load.
    let error = parse("Add(a) {\n  return a\n}\nAdd(1, 2)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: Add"
    );
    assert_eq!(error.line, 4);
}

#[test]
fn a_function_that_is_held_in_a_variable_can_be_called() {
    let (report, desktop) = run("Add(a, b) {\n  return a + b\n}\nf := Add\nSend f(2, 3)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["5"]);
}

#[test]
fn a_method_that_is_not_there_fails_with_the_reason() {
    let (report, _desktop) = run("class Point {\n}\np := Point()\np.Nothing()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Point\" has no method named \"Nothing\".")
    );
}

#[test]
fn a_variable_that_was_never_set_is_an_error() {
    let (report, _desktop) = run("x := nope");
    assert!(!report.ok);
    assert_eq!(report.error_line, Some(1));
}

#[test]
fn an_unknown_name_in_a_string_is_left_alone() {
    let (report, desktop) = run("Send \"%nope%\"");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["%nope%"]);
}

#[test]
fn a_division_by_zero_is_an_error() {
    let (report, _desktop) = run("x := 1 / 0");
    assert!(!report.ok);
}

#[test]
fn an_endless_loop_is_stopped() {
    let (report, _desktop) = run("Loop {\n}");
    assert!(!report.ok);
    assert!(report.error.as_deref().unwrap_or("").contains("more than"));
}

#[test]
fn a_while_body_runs_as_many_turns_as_the_script_asks_for() {
    // Measured on the binary of AutoHotkey v1.1.37.02: the v1 has no limit
    // of turns. The `while` of five thousand turns is a script of the v1,
    // and the tree runs it.
    let (report, _desktop) =
        run("count := 0\nwhile count < 5000 {\n  count := count + 1\n}\nMsgBox count");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5000"]);
}

#[test]
fn a_script_runs_at_most_the_statement_limit() {
    // The step count stops a runaway loop, which is why the message is about
    // statements and not about turns.
    let (report, _desktop) = run("Loop {\n}");
    assert!(!report.ok);
    let expected = format!(
        "the script ran more than {} statements",
        ahk::Runtime::MAX_STEPS
    );
    assert_eq!(report.error.as_deref(), Some(expected.as_str()));
    assert!(report.error_line.is_some());
}

#[test]
fn a_script_that_outlives_its_timeout_is_stopped() {
    let (report, _desktop) =
        run_with_timeout("Sleep 200\nMsgBox \"late\"", Duration::from_millis(50));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("the script ran for more than 0.05s")
    );
    // The timeout is not a statement: it stops the script between two of
    // them, so it does not know a line, and it says so by leaving it out.
    assert_eq!(report.error_line, None);
}

#[test]
fn every_step_is_reported() {
    let (report, _desktop) = run("Send \"a\"\nSend \"b\"");
    assert_eq!(report.steps.len(), 2);
    assert_eq!(report.steps[0].op, "Send");
    assert_eq!(report.steps[1].op, "Send");
    assert!(report.steps.iter().all(|step| step.ok && step.line > 0));
}

#[test]
fn the_statements_of_a_script_keep_their_order() {
    let statements = parse("x := 1\nSend \"a\"\nSleep 100").expect("parses");
    let names: Vec<&str> = statements.iter().map(ahk::runtime::op_name).collect();
    assert_eq!(names, vec!["Assign", "Send", "Sleep"]);
    assert!(matches!(statements[0], Node::Assign { .. }));
}

// -- the basic syntax -----------------------------------------------------------

#[test]
fn an_else_if_is_taken_when_the_first_one_is_false() {
    let (report, desktop) = run(
        "x := 2\nIf x = 1 {\n  Send \"one\"\n} Else If x = 2 {\n  Send \"two\"\n} Else {\n  Send \"other\"\n}",
    );
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["two"]);
}

#[test]
fn an_else_if_chain_takes_only_the_first_branch_that_holds() {
    let (report, desktop) = run(
        "x := 5\nIf x = 1 {\n  Send \"one\"\n} Else If x = 5 {\n  Send \"two\"\n} Else If x = 5 {\n  Send \"three\"\n} Else {\n  Send \"other\"\n}",
    );
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["two"]);
}

#[test]
fn a_switch_runs_the_case_that_matches() {
    let (report, desktop) = run(
        "x := 2\nSwitch x {\n  Case 1:\n    Send \"one\"\n  Case 2:\n    Send \"two\"\n  Default:\n    Send \"other\"\n}",
    );
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["two"]);
}

#[test]
fn a_switch_without_a_match_runs_the_default() {
    let (report, desktop) =
        run("x := 9\nSwitch x {\n  Case 1:\n    Send \"one\"\n  Default:\n    Send \"other\"\n}");
    assert!(report.ok);
    assert_eq!(desktop.types(), vec!["other"]);
}

#[test]
fn a_function_returns_a_value() {
    let (report, desktop) =
        run("Add(a, b) {\n  return a + b\n}\ntotal := Add(2, 3)\nSend \"%total%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["5"]);
}

#[test]
fn a_function_can_be_called_as_a_statement() {
    let (report, _desktop) = run("Greet(name) {\n  MsgBox \"hello %name%\"\n}\nGreet(\"world\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hello world"]);
}

#[test]
fn a_function_may_be_defined_after_the_call() {
    let (report, desktop) =
        run("text := Later()\nSend \"%text%\"\nLater() {\n  return \"here\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["here"]);
}

#[test]
fn a_return_leaves_the_function_at_once() {
    let (report, desktop) =
        run("text := First()\nSend \"%text%\"\nFirst() {\n  return \"one\"\n  Send \"never\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["one"]);
}

#[test]
fn a_variable_assigned_inside_a_function_is_local() {
    let (report, _desktop) =
        run("x := \"outside\"\nSet() {\n  x := \"inside\"\n}\nSet()\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["outside"]);
}

#[test]
fn exitapp_ends_the_script_and_carries_a_code() {
    let (report, desktop) = run("Send \"before\"\nExitApp 3\nSend \"after\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.exit_code, Some(3));
    assert_eq!(desktop.types(), vec!["before"]);
}

// -- the reference operator --------------------------------------------------------

#[test]
fn a_parameter_written_by_reference_is_an_alias_of_the_variable_of_the_caller() {
    // The ByRef marker of v2: the parameter and the variable of the
    // caller are the same thing.
    let (report, _desktop) = run("Swap(&a, &b) {\n  tmp := a\n  a := b\n  b := tmp\n}\n\
         a := \"one\"\nb := \"two\"\nSwap(&a, &b)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("two".into())));
    assert_eq!(report.variables.get("b"), Some(&Value::Text("one".into())));
}

#[test]
fn a_method_may_have_a_parameter_written_by_reference() {
    let (report, _desktop) = run(
        "class Counter {\n  Total(&value) {\n    value := value + 1\n  }\n}\n\
         c := Counter()\nn := 5\nc.Total(&n)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("n"), Some(&Value::Int(6)));
}

#[test]
fn a_parameter_written_by_reference_wants_a_reference() {
    let (report, _desktop) = run("Show(&x) {\n  out := x\n}\nShow(5)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #1 of Show requires a variable reference, but received an Integer.")
    );
}

#[test]
fn a_parameter_written_by_reference_that_the_call_leaves_out_is_a_local_one() {
    // The default of v2 is a value of its own: the parameter is a local
    // one when the call does not give it a reference.
    let (report, _desktop) = run("Show(&x := \"default\") {\n  return x\n}\nout := Show()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("default".into()))
    );
}

#[test]
fn a_reference_is_not_a_value() {
    let (report, _desktop) = run("x := 1\ny := &x\nout := \"v=\" . y");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a String but got a VarRef.")
    );
}

#[test]
fn a_plain_parameter_that_is_given_a_reference_holds_it() {
    // The reference is a value of its own, and the parameter that is
    // not written `&x` holds it.
    let (report, _desktop) = run("Show(x) {\n  out := \"in=\" . x\n}\ny := \"orig\"\nShow(&y)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a String but got a VarRef.")
    );
}

#[test]
fn a_plain_parameter_that_is_given_a_reference_writes_its_own_copy() {
    let (report, _desktop) = run("Show(x) {\n  x := \"written\"\n}\ny := \"orig\"\nShow(&y)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("y"), Some(&Value::Text("orig".into())));
}

#[test]
fn a_reference_where_the_built_in_wants_a_value_fails() {
    // The built-ins that write into a variable of the caller want a
    // reference in that place and nowhere else. Measured on the binary of
    // v2.0.19: the first parameter of the `SplitPath`
    // wants a text, and the reference is refused with the name of it.
    let (report, _desktop) = run("x := \"C:\\file.txt\"\nSplitPath &x, &dir");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #1 of SplitPath requires a String, but received a VarRef.")
    );
}

#[test]
fn the_reference_operator_wants_a_variable() {
    let error =
        parse("class Box {\n  Prop := 1\n}\nb := Box()\nr := &b.Prop").expect_err("refused at load");
    assert_eq!(error.message, "\"&\" requires a variable.");
}

#[test]
fn a_built_in_variable_cannot_have_its_reference_taken() {
    let (report, _desktop) = run("r := &A_ScreenWidth");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "This built-in variable cannot have its reference taken.\n     Specifically: A_ScreenWidth"
        )
    );
}

#[test]
fn hotifwinactive_without_a_title_takes_the_condition_away() {
    // Measured on the binary of v2.1-alpha.39: `HotIfWinActive()` and
    // `HotIfWinActive ""` run on -- the call without a title makes the
    // hotkeys below it unconditional. The tree refused it with the
    // message of the `HotIf` expression.
    let (report, _desktop) = run(concat!(
        "HotIfWinActive \"ahk_class XYZ_NotThere\"\n",
        "prev := HotIfWinActive()\n",
        "HotIfWinActive \"\"\n",
        "x := 1\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(1)));
}

#[test]
fn a_local_named_like_a_built_in_without_the_prefix_is_a_variable() {
    // The v2 spells every built-in variable with the prefix: `temp` is a
    // variable of the script and not the built-in `A_Temp`, so its
    // reference is taken the way the reference of any variable is. The
    // tree refused it with "This built-in variable cannot have its
    // reference taken" -- the bare name answered the table of the surface,
    // which carries the names without the prefix, and not the dialect.
    let (report, _desktop) = run(concat!(
        "f() {\n",
        "    temp := 42\n",
        "    r := &temp\n",
        "    return 1\n",
        "}\n",
        "x := f()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(1)));
    let (report, _desktop) = run("temp := 42\nr := &temp\n");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_function_cannot_have_its_reference_taken() {
    let (report, _desktop) = run("r := &Abs");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This Func cannot have its reference taken.\n     Specifically: Abs")
    );
}

// -- the focus check ------------------------------------------------------------

#[test]
fn a_loop_over_the_files_takes_the_pattern_of_v2() {
    // v2 takes the pattern first and the mode second, and the folder is
    // the one the script runs in.
    let (report, desktop) = run("Loop Files \"*.txt\" {\n  Send \"%A_LoopFileName%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["one.txt", "two.txt"]);
    assert!(
        desktop
            .calls
            .contains(&("working_directory".to_string(), String::new())),
        "{:?}",
        desktop.calls
    );
    assert!(
        desktop
            .calls
            .contains(&("list_files".to_string(), "/work|*.txt|".to_string())),
        "{:?}",
        desktop.calls
    );
}

#[test]
fn a_loop_over_the_files_writes_the_variables_of_v2() {
    let (report, _desktop) = run(concat!(
        "Loop Files \"*.txt\" {\n",
        "  name := A_LoopFileName\n",
        "  ext := A_LoopFileExt\n",
        "  dir := A_LoopFileDir\n",
        "  full := A_LoopFileFullPath\n",
        "  path := A_LoopFilePath\n",
        "}\n",
        "out := name . \"|\" . ext . \"|\" . dir . \"|\" . full . \"|\" . path\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binaries of v2.0.33 and v2.1-alpha.39: the
    // `A_LoopFilePath` of a turn is the path of the file of the turn --
    // relative to the folder the script runs in when the pattern of the loop
    // is relative -- with the extension of the file in it, and the
    // `A_LoopFileDir` is the folder of that path, which is the empty text
    // when the file is in the folder the script runs in.
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text(
            "two.txt|txt||/work/two.txt|two.txt".into()
        ))
    );
}

/// A desktop that knows the short names of the files of the fake.
///
/// The short names of the files are a thing of the desktop: one that knows
/// them answers the short path of a path, and this one answers it the way
/// the machine of Windows does -- every component of the path is the 8.3
/// name of it, and a component that already fits an 8.3 name stays as it is.
#[derive(Debug, Default)]
struct TheShortNames {
    /// The paths the desktop was asked the short path of, in order.
    asked: std::cell::RefCell<Vec<String>>,
}

impl Desktop for TheShortNames {}
impl Pictures for TheShortNames {}
impl Network for TheShortNames {}
impl Sound for TheShortNames {}
impl Machine for TheShortNames {}
impl Dialogs for TheShortNames {}
impl Clipboard for TheShortNames {}
impl Timers for TheShortNames {}
impl Hotkeys for TheShortNames {}
impl Windows for TheShortNames {}
impl WindowsRead for TheShortNames {}
impl WindowsChange for TheShortNames {}
impl Native for TheShortNames {}
impl Com for TheShortNames {}

impl Keyboard for TheShortNames {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }

    fn press_key(&mut self, _name: &str, _modifiers: &[String]) -> Result<String, String> {
        Err("this fake has no keyboard".into())
    }
}

impl Pointer for TheShortNames {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Err("this fake has no pointer".into())
    }
}

impl Screen for TheShortNames {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Err("this fake has no screen".into())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Err("this fake has no pixel".into())
    }
}

impl Processes for TheShortNames {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Err("this fake has no processes".into())
    }
}

impl Files for TheShortNames {
    fn list_files(
        &mut self,
        _folder: &str,
        _pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        Ok(vec![
            "/work/a long name of a file.txt".to_string(),
            "/work/another long one.txt".to_string(),
        ])
    }

    fn working_directory(&mut self) -> Result<String, String> {
        Ok("/work".to_string())
    }

    fn short_path_of(&mut self, path: &str) -> Result<String, String> {
        self.asked.borrow_mut().push(path.to_string());
        Ok(path
            .split('/')
            .map(the_short_name_of_a_component)
            .collect::<Vec<String>>()
            .join("/"))
    }
}

/// The short name of one component of a path, the way the machine of Windows
/// writes it: the first six letters of the name without its spaces, a "~1"
/// and the extension in capitals. A name that already fits an 8.3 name stays
/// as it is.
fn the_short_name_of_a_component(component: &str) -> String {
    if component.is_empty() {
        return component.to_string();
    }
    let (stem, extension) = match component.rfind('.') {
        Some(at) if at > 0 => (&component[..at], &component[at + 1..]),
        _ => (component, ""),
    };
    if stem.len() <= 8 && extension.len() <= 3 && !stem.contains(' ') && !extension.contains(' ') {
        return component.to_string();
    }
    let letters: String = stem
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .take(6)
        .collect::<String>()
        .to_uppercase();
    let mut answer = format!("{letters}~1");
    if !extension.is_empty() {
        answer.push('.');
        answer.push_str(&extension.to_uppercase());
    }
    answer
}

/// A script against the desktop that knows the short names of the files, and
/// the report of it with that desktop.
fn run_with_the_short_names(source: &str) -> (Report, TheShortNames) {
    let source = source.to_string();
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let mut desktop = TheShortNames::default();
            let statements = parse(&source).expect("parses");
            let report = Runtime::new(&mut desktop, Duration::from_secs(10))
                .with_stack_budget(8 * 1024 * 1024)
                .with_source(&source)
                .run(&statements);
            (report, desktop)
        })
        .expect("the thread of the test starts")
        .join()
        .expect("the thread of the test ends")
}

#[test]
fn the_short_names_of_the_files_are_the_short_name_and_the_short_path() {
    // Measured on the binaries of v2.0.33 and v2.1-alpha.39: in a turn of a
    // `Loop Files` the `A_LoopFileShortName` is the short name of the file --
    // the "ALONGN~1.TXT" of a file that is called "a long name of a file.txt"
    // -- and the `A_LoopFileShortPath` is the short form of the path of the
    // turn, which is the path that is relative to the folder the script runs
    // in. The tree asks the desktop for the short path of the file, and it
    // does not make up a name for it.
    let (report, desktop) = run_with_the_short_names(concat!(
        "out := \"\"\n",
        "Loop Files \"*.txt\" {\n",
        "  out .= A_LoopFileShortName \"|\" A_LoopFileShortPath \"`n\"\n",
        "}\n",
        "FileAppend(out, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output.concat(),
        "ALONGN~1.TXT|ALONGN~1.TXT\nANOTHE~1.TXT|ANOTHE~1.TXT\n"
    );
    assert_eq!(
        desktop.asked.into_inner(),
        vec![
            "/work/a long name of a file.txt".to_string(),
            "/work/another long one.txt".to_string(),
        ]
    );

    // A desktop that cannot say the short path of a path -- the short names
    // of the files are not a thing it can make, and the fake of this file has none
    // -- refuses the read of the two names in a turn with the reason, and the
    // tree does not make up a name for the file.
    let (report, _desktop) = run("Loop Files \"*.txt\" {\n  short := A_LoopFileShortName\n}\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "this desktop cannot tell the short names of the files: it cannot tell the short path of a path."
        )
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_loop_over_the_files_takes_the_comma_of_v1_too() {
    // v2 takes the comma after the kind of the loop, and does not need
    // it: both forms are the same loop.
    let (report, desktop) = run("Loop Files, \"*.txt\" {\n  Send \"%A_LoopFileName%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["one.txt", "two.txt"]);
}

#[test]
fn a_loop_over_the_files_takes_the_mode_of_v2() {
    let (report, desktop) = run("Loop Files \"*.txt\", \"R\" {\n  Send \"%A_LoopFileName%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop
            .calls
            .contains(&("list_files".to_string(), "/work|*.txt|R".to_string())),
        "{:?}",
        desktop.calls
    );
}

#[test]
fn a_loop_over_the_files_takes_no_more_than_two_parameters() {
    // Measured on the binary of v2.0.19: the command is
    // refused when the script loads, and the first parameter is named
    // with it.
    let error = parse("Loop Files \"*.txt\", \"R\", \"x\" {\n}\n").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"Loop Files\" accepts at most 2 parameters.\n     Specifically: Loop Files \"*.txt\""
    );
}

#[test]
fn a_recursion_that_never_ends_stops_with_the_reason() {
    // The release has no depth counter: it stops when the stack of the
    // thread runs out, with "Function recursion limit exceeded." -- the
    // words of the source of the v2.0.33 (`source/AutoHotkey.cpp:346`).
    // Measured, the binary of the v2.0.19 answers up to
    // 1 365 nested calls and the binary of the v2.0.33 up to 1 148. The
    // tree has a counter of its own (1 000) and stops before its own
    // stack is gone, saying the same thing.
    let (report, _desktop) = run("F(k) {\n  return F(k + 1)\n}\nF(1)");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Function recursion limit exceeded.")
    );
}

#[test]
fn two_values_side_by_side_are_one_value() {
    // The implicit concatenation of v2: measured on the binary of
    // v2.0.19, `"a" 1 + 2` is "a3" and `1 + 2 "d"` is
    // "3d": the concatenation binds like the dot, and the dot is looser
    // than the arithmetic.
    let (report, _desktop) = run("x := \"a\" 1 + 2\ny := \"a\" \"b\" \"c\"\nz := 1 + 2 \"d\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("a3".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("abc".into())));
    assert_eq!(report.variables.get("z"), Some(&Value::Text("3d".into())));
}

#[test]
fn the_assignment_operators_of_v2_are_there() {
    // The bitwise and the shift forms of v2 are `&=`, `|=`, `^=`,
    // `<<=`, `>>=` and `>>>=`.
    let (report, _desktop) = run(concat!(
        "a := 6\na |= 2\n",
        "\nb := 6\nb &= 2\n",
        "\nc := 6\nc ^= 2\n",
        "\nd := 6\nd <<= 2\n",
        "\ne := 6\ne >>= 1\n",
        "\nf := 6\nf >>>= 1\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Int(6)));
    assert_eq!(report.variables.get("b"), Some(&Value::Int(2)));
    assert_eq!(report.variables.get("c"), Some(&Value::Int(4)));
    assert_eq!(report.variables.get("d"), Some(&Value::Int(24)));
    assert_eq!(report.variables.get("e"), Some(&Value::Int(3)));
    assert_eq!(report.variables.get("f"), Some(&Value::Int(3)));
}

#[test]
fn the_match_operator_of_v2_is_the_tilde_one() {
    // v2 spells the match `~=`, and it answers the place of the match:
    // it is zero when the pattern is not there.
    let (report, _desktop) = run(concat!(
        "a := \"a1\" ~= \"\\d\"\n",
        "\nb := \"abc\" ~= \"\\d\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Int(2)));
    assert_eq!(report.variables.get("b"), Some(&Value::Int(0)));
}

#[test]
fn a_list_can_be_picked_by_its_position() {
    let (report, _desktop) = run("MouseGetPos &x, &y\nfound := [10, 20]\nfx := found[1]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(0)));
    assert_eq!(report.variables.get("y"), Some(&Value::Int(0)));
    assert_eq!(report.variables.get("fx"), Some(&Value::Int(10)));
}

#[test]
fn a_text_cannot_be_picked_by_its_position() {
    // Measured on the binary of v2.0.19: a text has no
    // item, and `SubStr` is the way to take a letter out of one.
    let (report, _desktop) = run("letter := \"hello\"[2]");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"String\" has no property named \"__Item\".")
    );
}

#[test]
fn a_letter_is_taken_out_of_a_text_with_substr() {
    let (report, _desktop) = run("letter := SubStr(\"hello\", 2, 1)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("letter"),
        Some(&Value::Text("e".into()))
    );
}

#[test]
fn a_position_that_is_not_there_is_an_error() {
    let (report, _desktop) = run("letter := \"hello\"[99]");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"String\" has no property named \"__Item\".")
    );
}

#[test]
fn a_modifier_before_a_key_is_a_modifier() {
    let (report, desktop) = run("Send \"^a\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("key".to_string(), "ctrl+a".to_string())]
    );
}

#[test]
fn a_modifier_on_its_own_is_text() {
    let (report, desktop) = run("Send \"^\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["^"]);
}

#[test]
fn a_modifier_in_braces_is_text() {
    let (report, desktop) = run("Send \"{+}\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["+"]);
}

#[test]
fn a_key_that_goes_down_stays_down() {
    let (report, desktop) = run("Send \"{a down}\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("key_down".to_string(), "a".to_string())]
    );
}

#[test]
fn a_key_that_comes_up_is_told_to() {
    let (report, desktop) = run("Send \"{a up}\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.calls, vec![("key_up".to_string(), "a".to_string())]);
}

#[test]
fn a_mouse_button_can_be_held_down() {
    let (report, desktop) = run("Send \"{RButton down}\"\nSend \"{RButton up}\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![
            ("mouse_down".to_string(), "right".to_string()),
            ("mouse_up".to_string(), "right".to_string())
        ]
    );
}

#[test]
fn a_click_can_have_a_count() {
    let (report, desktop) = run("Click 10, 20, 2");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "10,20,left,2".to_string())]
    );
}

#[test]
fn a_click_can_name_the_button_and_the_count() {
    // Measured on the binary of v2.0.19: the button of a
    // click is a value of the dialect, and not a word of the language:
    // the word `right` is a variable of the script.
    let (report, desktop) = run("right := \"right\"\nClick 10, 20, right, 3");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "10,20,right,3".to_string())]
    );
}

#[test]
fn a_number_alone_is_the_number_of_clicks() {
    // The place is two numbers, so a number on its own is the number of
    // clicks: `Click 2` is a double click where the pointer is.
    let (report, desktop) = run("Click 2");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "0,0,left,2".to_string())]
    );
}

#[test]
fn the_components_of_a_click_may_be_in_one_string() {
    let (report, desktop) = run("Click \"100 200 Right\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "100,200,right,1".to_string())]
    );
}

#[test]
fn a_click_that_would_hold_the_button_holds_it() {
    // Measured on the binary of v2.0.33: the `Click "Down"`
    // presses the button and the script goes on.
    let (report, desktop) = run("Click \"Down\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("mouse_down".to_string(), "left".to_string())]
    );
}

#[test]
fn a_mouse_button_can_be_held_at_a_place() {
    let (report, desktop) =
        run("MouseMove 100, 200\nSend \"{LButton down}\"\nSend \"{LButton up}\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.calls.len(), 3);
}

#[test]
fn mouse_get_pos_says_where_the_pointer_is() {
    // v2 writes the place of the pointer into the variables of the
    // caller.
    let (report, _desktop) = run("MouseMove 120, 340\nMouseGetPos &x, &y");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(120)));
    assert_eq!(report.variables.get("y"), Some(&Value::Int(340)));
}

#[test]
fn the_state_of_a_lock_of_the_v1_is_checked_when_the_script_loads() {
    // The settings of the v1 are the settings of the crate, and a script
    // of the v1 puts them back as the v1 wants them: the turn is the
    // one of the tests that read the mode of the matching of the titles.
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    // Measured on the binary of v1.1.37.02 (source/script.cpp:6389):
    // the v1 checks the state of the lock when the script loads, and the
    // word that is not one of them is refused with "Parameter #1
    // invalid." and the word that was written. The state that is not
    // written is not a refusal: the v1 does nothing with it.
    let refusal = the_refusal_at_load_in("SetCapsLockState, a\n", ahk::dialect::v1());
    assert_eq!(
        refusal,
        "Parameter #1 invalid.\n     Specifically: a"
    );
    let (report, _desktop) = run_in("SetCapsLockState\n", ahk::dialect::v1());
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn the_v1_refuses_the_name_that_the_script_builds_and_that_is_blank() {
    // The settings of the v1 are the settings of the crate, and a script
    // of the v1 puts them back as the v1 wants them: the turn is the
    // one of the tests that read the mode of the matching of the titles.
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    // Measured on the binary of v1.1.37.02 (source/script.cpp:9090):
    // the v1 refuses the name that the script builds and that has no
    // letter in it -- the `%a%` of a variable that has no value -- with
    // "This dynamic variable is blank. If this variable was not intended
    // to be dynamic, remove the % symbols from it.", and the thread of
    // the script ends with the refusal. The tree answered the empty text
    // and the script went on.
    let (report, _desktop) = run_in("a := \"\"\nx := %a%\n", ahk::dialect::v1());
    assert!(!report.ok, "the script went on: {:?}", report.error);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "This dynamic variable is blank. If this variable was not intended to be dynamic, remove the % symbols from it."
        )
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn the_mouse_get_pos_of_the_v1_asks_for_the_window_under_the_pointer() {
    // The settings of the v1 are the settings of the crate, and a script
    // of the v1 puts them back as the v1 wants them: the turn is the
    // one of the tests that read the mode of the matching of the titles.
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    // Measured on the binary of v1.1.37.02 (source/script2.cpp,
    // Line::MouseGetPos): the third output is the window of the top
    // level that is under the pointer, and the fourth is the control
    // that is under it. The tree answered the two of them with the
    // empty text, and a script of the v1 that compares the window with
    // the windows of it -- the Quick Picto Viewer does it before it
    // opens the menu of the right click -- left before the menu opened.
    //
    // The desktop of the test has no window under the pointer: the
    // answers are the empty text, and the command does not fail.
    let (report, _desktop) = run_in(
        "MouseMove, 120, 340\nMouseGetPos, x, y, w, c",
        ahk::dialect::v1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Text("120".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("340".into())));
    assert_eq!(report.variables.get("w"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("c"), Some(&Value::Text("".into())));
}

#[test]
fn a_pixel_search_finds_the_colour() {
    // Measured on the binary of v2.0.19: the command takes
    // seven parameters, the first two are references, and it answers one
    // when the colour is there.
    let (report, _desktop) = run("found := PixelSearch(&x, &y, 0, 0, 100, 100, \"#ff8800\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("found"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("x"), Some(&Value::Int(10)));
    assert_eq!(report.variables.get("y"), Some(&Value::Int(20)));
}

#[test]
fn a_pixel_search_that_finds_nothing_answers_zero() {
    let (report, _desktop) = run("found := PixelSearch(&x, &y, 0, 0, 100, 100, \"#ffffff\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("found"), Some(&Value::Int(0)));
    // The place of v2 is blank when the colour is not there.
    assert_eq!(report.variables.get("x"), Some(&Value::Text("".into())));
    assert_eq!(report.variables.get("y"), Some(&Value::Text("".into())));
}

#[test]
fn win_active_says_whether_the_window_is_active() {
    let mut desktop = Fake {
        active: Some("Steam".into()),
        ..Default::default()
    };
    let statements = parse("active := WinActive(\"Steam\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("active"), Some(&Value::Int(1)));
}

/// A window that is there but is not in front is not the active one.
#[test]
fn win_active_of_a_window_that_is_not_in_front_is_false() {
    let mut desktop = Fake {
        windows: vec!["Steam".into(), "Firefox".into()],
        active: Some("Steam".into()),
        ..Default::default()
    };
    let statements = parse("active := WinActive(\"Firefox\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("active"), Some(&Value::Int(0)));
}

/// A window that is not there is not the active one.
///
/// This is an answer and not a failure: the desktop said that the window
/// is not there, and that is the end of the question.
#[test]
fn win_active_of_a_window_that_is_not_there_is_false() {
    let mut desktop = Fake {
        windows: vec!["Steam".into()],
        active: Some("Steam".into()),
        ..Default::default()
    };
    let statements = parse("active := WinActive(\"Firefox\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("active"), Some(&Value::Int(0)));
}

/// The turn of the cases that change the mode of the titles.
///
/// The mode is a setting of the crate, and the cases of one file run in
/// threads: a case that reads the mode while another writes it would see the
/// mode of the other one.
static THE_TITLE_MODE_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The mode of the matching of the titles is a setting of the script,
/// and the desktop is told it.
#[test]
fn the_mode_of_the_matching_of_the_titles_is_the_one_of_the_script() {
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut desktop = Fake {
        windows: vec!["Steam Client".into()],
        ..Default::default()
    };
    let statements = parse(
        "SetTitleMatchMode(3)\nthere := WinExist(\"Steam\")\nSetTitleMatchMode(1)\nstarts := WinExist(\"Steam\")\nSetTitleMatchMode(2)\ninside := WinExist(\"Steam\")\nSetTitleMatchMode(\"RegEx\")\npattern := WinExist(\"Steam .*\")\nfolded := WinExist(\"i)steam .*\")\nSetTitleMatchMode(2)",
    )
    .expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    // The mode 3 wants the title to be the text, and it is not.
    assert_eq!(report.variables.get("there"), Some(&Value::Int(0)));
    // The mode 1 wants the title to start with the text, and it does.
    assert_eq!(report.variables.get("starts"), Some(&Value::Int(1)));
    // The mode 2 wants the title to have the text in it.
    assert_eq!(report.variables.get("inside"), Some(&Value::Int(1)));
    // The pattern is a regular expression, and the `i)` at the front of it
    // takes the case away.
    assert_eq!(report.variables.get("pattern"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("folded"), Some(&Value::Int(1)));
}

/// A window that is there is there.
#[test]
fn win_exist_says_that_a_window_that_is_there_is_there() {
    let mut desktop = Fake {
        windows: vec!["Steam".into()],
        active: Some("Steam".into()),
        ..Default::default()
    };
    let statements = parse("there := WinExist(\"Steam\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("there"), Some(&Value::Int(1)));
}

/// A window that is not there is not there.
#[test]
fn win_exist_of_a_window_that_is_not_there_is_false() {
    let mut desktop = Fake {
        windows: vec!["Steam".into()],
        active: Some("Steam".into()),
        ..Default::default()
    };
    let statements = parse("there := WinExist(\"Firefox\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("there"), Some(&Value::Int(0)));
}

/// The title of the window that has the focus.
#[test]
fn win_get_title_says_the_title_of_the_window_that_has_the_focus() {
    let mut desktop = Fake {
        windows: vec!["Steam".into(), "Firefox".into()],
        active: Some("Firefox".into()),
        ..Default::default()
    };
    let statements = parse("title := WinGetTitle()").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("title"),
        Some(&Value::Text("Firefox".into()))
    );
}

/// A desktop with no window in front has no title to give.
#[test]
fn win_get_title_without_a_window_in_front_is_empty() {
    let mut desktop = Fake::default();
    let statements = parse("title := WinGetTitle()").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("title"),
        Some(&Value::Text("".into()))
    );
}

#[test]
fn a_window_question_that_cannot_be_answered_fails_the_script() {
    let mut desktop = Fake {
        window_answer_unknown: true,
        ..Default::default()
    };
    let statements = parse("active := WinActive(\"Steam\")").expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10)).run(&statements);
    assert!(!report.ok);
    let error = report.error.unwrap_or_default();
    assert!(error.contains("cannot answer"), "{error}");
}

// -- the builtins ---------------------------------------------------------------

#[test]
fn the_numbers_have_their_functions() {
    let (report, _desktop) = run(
        "a := Abs(-3)\nb := Sqrt(16)\nc := Mod(7, 3)\nd := Floor(2.7)\ne := Ceil(2.1)\nf := Round(2.345, 2)\ng := Min(3, 1, 2)\nh := Max(3, 1, 2)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Int(3)));
    // AutoHotkey v2 always answers a float for a square root.
    assert_eq!(report.variables.get("b"), Some(&Value::Float(4.0)));
    assert_eq!(report.variables.get("c"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("d"), Some(&Value::Int(2)));
    assert_eq!(report.variables.get("e"), Some(&Value::Int(3)));
    // Measured on the binary of v2.0.19: the `Round` that
    // takes a number of decimals answers a String of exactly that many
    // digits, and not a Float.
    assert_eq!(report.variables.get("f"), Some(&Value::Text("2.35".into())));
    assert_eq!(report.variables.get("g"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("h"), Some(&Value::Int(3)));
}

#[test]
fn the_is_operator_says_whether_an_object_is_of_a_class() {
    let (report, _desktop) = run(
        "class Alpha {\n}\nclass Beta extends Alpha {\n}\nb := Beta()\n\
         a := b is Beta\nc := b is Alpha\nd := b is Object\ne := 3 is Object",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("c"), Some(&Value::Int(1)));
    // Every object is an Object: it is the root of the chain.
    assert_eq!(report.variables.get("d"), Some(&Value::Int(1)));
    // A number is not an object.
    assert_eq!(report.variables.get("e"), Some(&Value::Int(0)));
}

#[test]
fn a_class_is_a_class_and_an_object_and_not_an_instance_of_itself() {
    // Measured on the binary of v2.0.19: `C is Class` is 1,
    // `C is Object` is 1 and `C is C` is 0 -- a class is not an instance of
    // itself -- and a prototype is not an instance of its own class either.
    let (report, _desktop) = run("class Alpha {\n}\nm := Map\n\
         a := Alpha is Class\nb := Alpha is Object\nc := Alpha is Alpha\n\
         d := m is Class\ne := m is Object\nf := Alpha.Prototype is Alpha");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("b"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("c"), Some(&Value::Int(0)));
    // The class of a class type of the runtime is the same kind.
    assert_eq!(report.variables.get("d"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("e"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("f"), Some(&Value::Int(0)));
}

#[test]
fn the_is_operator_wants_a_class() {
    let (report, _desktop) = run("class Alpha {\n}\nb := Alpha()\na := b is \"Alpha\"");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a Class but got a String.")
    );
}

#[test]
fn a_class_has_a_prototype() {
    let (report, _desktop) = run("class Alpha {\n}\np := Alpha.Prototype\nt := Type(Alpha)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("t"),
        Some(&Value::Text("Class".into()))
    );
    match report.variables.get("p") {
        Some(Value::Object(object)) => assert_eq!(object.borrow().class, "prototype"),
        other => panic!("the prototype is {other:?}"),
    }
}

#[test]
fn the_text_has_its_functions() {
    let (report, _desktop) = run(
        "a := StrLen(\"hello\")\nb := SubStr(\"hello\", 2)\nc := StrReplace(\"hello\", \"l\", \"L\")\nd := InStr(\"hello\", \"ll\")\ne := StrUpper(\"hi\")\nf := Format(\"{1} of {2}\", 2, 3)\ng := Format(\"{1:.2}\", 2.345)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Int(5)));
    // AutoHotkey counts the positions from one.
    assert_eq!(report.variables.get("b"), Some(&Value::Text("ello".into())));
    assert_eq!(
        report.variables.get("c"),
        Some(&Value::Text("heLLo".into()))
    );
    assert_eq!(report.variables.get("d"), Some(&Value::Int(3)));
    assert_eq!(report.variables.get("e"), Some(&Value::Text("HI".into())));
    assert_eq!(
        report.variables.get("f"),
        Some(&Value::Text("2 of 3".into()))
    );
    // Measured on the binary of v2.0.19: the type of the
    // format is `s` when it is not written, and the precision of a String is
    // its length, so `{1:.2}` of 2.345 is the first two characters.
    assert_eq!(report.variables.get("g"), Some(&Value::Text("2.".into())));
}

#[test]
fn a_function_with_the_name_of_a_builtin_wins() {
    let (report, desktop) = run(
        "StrUpper(text) {\n  return \"mine\"\n}\nresult := StrUpper(\"hi\")\nSend \"%result%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["mine"]);
}

#[test]
fn a_builtin_variable_can_be_in_a_string() {
    // The built-in variables are names of the runtime, so a name in a
    // string finds them.
    let (report, desktop) = run("Send \"[%A_AhkVersion%]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["[2.0.34]"]);
}

#[test]
fn a_builtin_variable_of_the_date_is_answered_in_a_string() {
    // The clock of the host knows the date, and the name of the date is
    // answered with the fourteen digits of v2.
    let (report, desktop) = run("Send \"%A_Now%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types().len(), 1);
    assert_eq!(desktop.types()[0].len(), 14);
}

#[test]
fn an_item_of_a_map_may_be_written() {
    let (report, desktop) = run("m := Map()\nm[\"a\"] := 1\nv := m[\"a\"]\nSend \"%v%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1"]);
}

#[test]
fn an_item_of_an_array_may_be_written() {
    let (report, desktop) = run("a := Array(0)\na[1] := 5\nv := a[1]\nSend \"%v%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["5"]);
}

#[test]
fn an_item_of_an_array_that_is_not_there_may_not_be_written() {
    // An array grows with `Push` and with `InsertAt`, and not with an
    // assignment: the index has to be an item that is there.
    let (report, _desktop) = run("a := Array(0)\na[3] := 5");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Invalid index."));
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn an_item_of_a_class_of_the_script_may_not_be_written() {
    // v2.0.19 asks only the `__Item` property of the item, and the
    // meta-functions answer for the properties that are not there.
    // Measured on the binary of v2.0.19.
    let (report, _desktop) = run("class Box {\n}\nb := Box()\nb[\"a\"] := 1");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Box\" has no property named \"__Item\".")
    );
}

#[test]
fn a_built_in_may_be_written_as_a_call_statement() {
    // The parentheses may be left out when the answer is not needed, and
    // the name is at the start of the line. The answer is discarded.
    let (report, _desktop) = run("Abs 5");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_function_of_the_script_may_be_written_as_a_call_statement() {
    let (report, desktop) = run("Greet() {\n    Send \"hello\"\n}\nGreet");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["hello"]);
}

#[test]
fn a_name_that_is_neither_a_built_in_nor_a_function_is_a_variable_of_the_script() {
    // Measured on the binary of v2.0.19: the name of a call
    // statement is not refused at the load. It is a variable of the
    // script, and v2 reads it: a variable that has no value is a variable
    // that has no value.
    let (report, _desktop) = run("Nonsense 1");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    assert_eq!(report.error_line, Some(1));
}

#[test]
fn a_value_that_is_not_an_object_cannot_be_called() {
    // Measured on the binary of v2.0.19: a value that
    // cannot be called is refused with the kind of it, and the failure is
    // of the class `MethodError`.
    let (report, _desktop) = run("x := 5\nx");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Integer\" has no method named \"Call\".")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_built_in_variable_that_is_a_number_cannot_be_called_either() {
    // Measured on the binary of v2.0.19: the value of a
    // built-in variable is the value the call asks for.
    let (report, _desktop) = run("A_HotkeyInterval");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Integer\" has no method named \"Call\".")
    );
}

#[test]
fn the_object_literal_of_v2_makes_an_object() {
    let (report, desktop) = run("x := {a: 1, b: 2}\nSend \"%x.a%%x.b%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["12"]);
}

#[test]
fn the_empty_object_literal_is_an_object_of_nothing() {
    let (report, desktop) = run("x := {}\nSend \"%x.__Class%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["Object"]);
}

#[test]
fn the_names_of_the_properties_of_an_object_do_not_know_their_case() {
    let (report, desktop) = run("x := {a: 1}\nSend \"%x.A%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1"]);
}

#[test]
fn the_name_of_a_property_of_an_object_literal_must_be_a_name() {
    // Measured on the binary of v2.0.19: the script does
    // not load at all.
    let error = parse("x := {\"a b\": 1}").expect_err("does not parse");
    assert_eq!(error.message, "Invalid property name in object literal.");
    assert_eq!(error.line, 1);
}

// -- a body that has no head, and a chain of bases that closes -----------------
//
// Measured on the binaries of v2.0.33 and of v1.1.37.02. The
// two versions changed the answer of the first group: v2.0.19 let the line
// pass and ran nothing, and the changelog of v2.0.20 records the fix. The
// second group is the fix of v2.0.27, and the v1 runs the same script, so the
// rule is the dialect's.

#[test]
fn the_else_without_an_if_is_refused_by_the_v2() {
    let error = parse("else\n    FileAppend \"ran\", \"*\"\n").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Else\"");
}

#[test]
fn the_catch_without_a_try_is_refused_by_the_v2() {
    let error = parse("catch\n    FileAppend \"ran\", \"*\"\n").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Catch\"");
}

#[test]
fn the_finally_without_a_try_is_refused_by_the_v2() {
    let error = parse("finally\n    FileAppend \"ran\", \"*\"\n").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Finally\"");
}

#[test]
fn the_v1_says_what_the_body_was_missing() {
    // The v1 does not name the word it found: it says which head is absent.
    for (source, message) in [
        ("else\n    FileAppend, ran, *\n", "ELSE with no matching IF"),
        (
            "catch\n    FileAppend, ran, *\n",
            "CATCH with no matching TRY",
        ),
        (
            "finally\n    FileAppend, ran, *\n",
            "FINALLY with no matching TRY or CATCH",
        ),
    ] {
        let error = ahk::parse_with(source, ahk::dialect::v1()).expect_err("does not parse");
        assert_eq!(error.message, message);
    }
}

#[test]
fn the_console_of_the_report_is_the_text_of_the_writes() {
    // Measured on the binary of AutoHotkey v2.0.33: the console of the
    // official is a text, and the writes of it are appended to that text:
    // the `FileAppend("a`n", "*")` and the `FileAppend("b", "*")` leave
    // the "a\nb" there, and the line break of the first write is not a
    // blank line between them.
    let (report, _) = run("FileAppend \"a`n\", \"*\"\nFileAppend \"b\", \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.console, "a\nb");
    // The output of the report is the list of the writes, and the text of
    // the console is the console.
    assert_eq!(report.output, vec!["a\n", "b"]);
    // Measured on the binary of AutoHotkey v2.0.33: a write that ends
    // with a line break is a line and the empty line of it.
    let (report, _) = run("FileAppend \"a`n\", \"*\"");
    assert_eq!(report.console, "a\n");
    // Measured on the binary of AutoHotkey v2.0.33: a write that does
    // not end with a line break is not one.
    let (report, _) = run("FileAppend \"a\", \"*\"");
    assert_eq!(report.console, "a");
    // Measured on the binary of AutoHotkey v2.0.33: a write of nothing
    // leaves the console as it was.
    let (report, _) = run("FileAppend \"\", \"*\"");
    assert_eq!(report.console, "");
}

#[test]
fn the_bodies_that_have_a_head_still_run() {
    // The refusal is for the word on its own: the legitimate forms reach
    // their own head and are untouched by it.
    let (report, _) = run(
        "if (1)\n    FileAppend \"a\", \"*\"\nelse\n    FileAppend \"b\", \"*\"\n\
         try {\n    FileAppend \"t\", \"*\"\n} catch {\n    FileAppend \"c\", \"*\"\n}\
         finally {\n    FileAppend \"f\", \"*\"\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a", "t", "f"]);
}

#[test]
fn a_class_that_extends_itself_is_refused() {
    let error = parse("class A extends A\n{\n}\n").expect_err("does not parse");
    assert_eq!(error.message, "Invalid base class.\n     Specifically: A");
}

#[test]
fn the_reason_names_the_class_and_not_the_spelling_of_the_base() {
    let error = parse("class A extends a\n{\n}\n").expect_err("does not parse");
    assert_eq!(error.message, "Invalid base class.\n     Specifically: A");
}

#[test]
fn a_pair_that_is_each_others_base_is_refused() {
    let error =
        parse("class A extends B\n{\n}\nclass B extends A\n{\n}\n").expect_err("does not parse");
    assert_eq!(error.message, "Invalid base class.\n     Specifically: B");
}

#[test]
fn a_trio_that_closes_on_itself_is_refused() {
    let error =
        parse("class A extends B\n{\n}\nclass B extends C\n{\n}\nclass C extends A\n{\n}\n")
            .expect_err("does not parse");
    assert_eq!(error.message, "Invalid base class.\n     Specifically: C");
}

#[test]
fn a_chain_of_bases_that_does_not_close_is_a_class() {
    let (report, _) = run("class A\n{\n}\nclass B extends A\n{\n}\nFileAppend \"ran\", \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ran"]);
}

#[test]
fn the_v1_runs_a_class_that_extends_itself() {
    // Measured on the binary of v1.1.37.02: the class is its
    // own base and the script runs.
    let statements = ahk::parse_with(
        "class A extends A\n{\n}\nFileAppend, ran, *\n",
        ahk::dialect::v1(),
    )
    .expect("the v1 parses it");
    let mut desktop = Fake::default();
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v1())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ran"]);
}

#[test]
fn a_property_of_an_object_literal_needs_its_colon() {
    let error = parse("x := {a 1}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"propertyname:\" in object literal."
    );
    assert_eq!(error.line, 1);
}

/// The literal of an object of the v2 is a list of parameters, and the number
/// of them has to be even.
///
/// Measured on the binary of v2.0.19: the literal is a list of
/// parameters: the key of a property and its value are two, and a parameter
/// that is in blank is one. The `x := {, 1}` is an object of no property, and
/// the `x := {, b: 1}`, the `x := {, 1, 2}`, the `x := {b: 1, , c: 2}`, the
/// `x := {b: 1, c}` and the `x := {1, 2}` are refused with "Missing
/// "propertyname:" in object literal.".
#[test]
fn the_literal_of_an_object_of_the_v2_is_a_list_of_parameters() {
    let (report, _) = run("x := {, 1}\nFileAppend ObjOwnPropCount(x), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0".to_string()]);
    let error = parse("x := {, b: 1}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"propertyname:\" in object literal."
    );
    let error = parse("x := {, 1, 2}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"propertyname:\" in object literal."
    );
    let error = parse("x := {b: 1, , c: 2}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"propertyname:\" in object literal."
    );
    let error = parse("x := {b: 1, c}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"propertyname:\" in object literal."
    );
    let error = parse("x := {1, 2}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"propertyname:\" in object literal."
    );
}

/// The blank at the end of the literal of an object of the v2 is accepted.
///
/// Measured on the binary of v2.0.19: the `x := {a: 1,}` is
/// an object of one property, and the `x := {,}` and the `x := {a: 1,,}` are
/// objects of no property. The v1 refuses the comma at the end of the
/// literal with "Blank parameter".
#[test]
fn the_blank_at_the_end_of_the_literal_of_the_v2_is_accepted() {
    let (report, _) = run("x := {a: 1,}\nFileAppend ObjOwnPropCount(x), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1".to_string()]);
    let (report, _) = run("x := {,}\nFileAppend ObjOwnPropCount(x), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0".to_string()]);
    let (report, _) = run("x := {a: 1,,}\nFileAppend ObjOwnPropCount(x), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1".to_string()]);
}

/// The value of the literal of an object of the v2 that has no name is
/// evaluated, and it is dropped.
///
/// Measured on the binary of v2.0.19: the `x := {, f()}` calls
/// f, and the object of it has no property.
#[test]
fn the_value_of_the_literal_of_the_v2_that_has_no_name_is_evaluated_and_dropped() {
    let (report, _) = run(
        "n := 0\nf() {\n    global n\n    n := n + 1\n    return 0\n}\n\
         x := {, f()}\nFileAppend n, \"*\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1".to_string()]);
}

#[test]
fn the_name_of_a_property_of_an_object_literal_may_be_a_keyword() {
    let (report, desktop) = run("x := {class: 1}\nSend \"%x.class%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1"]);
}

#[test]
fn a_comma_at_the_end_of_a_list_is_allowed() {
    // Measured on the binary of v2.0.19: v2 takes a comma at
    // the end of the list of an array, of an object and of the arguments of
    // a call.
    let (report, _desktop) = run(
        "a := [1, 2,]\nx := {a: 1,}\ny := StrLen(\"ab\",)\nMsgBox \"%a.Length%\"\nMsgBox \"%x.a%\"\nMsgBox \"%y%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2", "1", "2"]);
}

#[test]
fn the_arrow_function_of_v2_is_a_function() {
    let (report, _desktop) = run("f := (a) => a + 1\nMsgBox f(1)");
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v2.0.19: the arrow
    // function of v2 is a function, and it takes the parameters it names.
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_arrow_function_without_parentheses_is_a_function() {
    let (report, _desktop) = run("f := a => a + 1\nMsgBox f(1)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_arrow_function_closes_over_the_scope_where_it_was_written() {
    let (report, _desktop) =
        run("Outer() {\n    n := 10\n    f := (a) => a + n\n    return f(1)\n}\nMsgBox Outer()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["11"]);
}

#[test]
fn the_function_that_is_written_inside_another_one_closes_over_it() {
    let (report, _desktop) = run(
        "Outer() {\n    n := 10\n    Inner() {\n        return n\n    }\n    return Inner()\n}\nMsgBox Outer()",
    );
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v2.0.19: a function that is
    // written inside another one sees the variables of the one around it.
    assert_eq!(report.output, vec!["10"]);
}

#[test]
fn the_function_that_is_written_inside_another_one_is_there_before_it_is_defined() {
    let (report, _desktop) = run(
        "Outer() {\n    return Inner()\n    Inner() {\n        return \"inner\"\n    }\n}\nMsgBox Outer()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["inner"]);
}

#[test]
fn the_closure_writes_the_variable_of_the_scope_it_closes_over() {
    let (report, _desktop) = run(
        "Outer() {\n    n := 10\n    Inner() {\n        n := 20\n    }\n    Inner()\n    return n\n}\nMsgBox Outer()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["20"]);
}

#[test]
fn the_assignment_of_v2_is_an_expression() {
    let (report, _desktop) = run("x := (y := 1)\nMsgBox x\nMsgBox y");
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v2.0.19: the assignment of
    // v2 is an expression, and its value is the value that was written.
    assert_eq!(report.output, vec!["1", "1"]);
}

#[test]
fn the_equal_sign_of_v1_is_not_the_assignment_of_v2() {
    // Measured on the binary of v2.0.19: the script does
    // not load at all.
    let error = parse("x = 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Syntax error. Did you mean to use \":=\"?\n     Specifically: x = 1"
    );
    assert_eq!(error.line, 1);
}

#[test]
fn a_parameter_name_that_is_a_number_is_refused() {
    // Measured on the binary of v2.0.19: the name that
    // begins with a number is refused the way the lexer refuses it.
    let error = parse("f(1) {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This variable name starts with a number, which is not allowed:\n\"1\""
    );
}

#[test]
fn a_parameter_name_that_is_a_text_is_refused() {
    // Measured on the binary of v2.0.19: the name that is
    // missing is named, and the line of the script says where it was.
    let error = parse("f(\"x\") {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing parameter name.\n     Specifically: f(\"x\") {"
    );
}

#[test]
fn a_parameter_name_that_is_a_reserved_word_is_refused() {
    // Measured on the binary of v2.0.19.
    let error = parse("f(if) {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "The following reserved word must not be used as a variable name:\n\"if\""
    );
}

#[test]
fn a_parameter_name_that_is_a_comma_is_refused() {
    // Measured on the binary of v2.0.19.
    let error = parse("f(a, b,) {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing parameter name.\n     Specifically: f(a, b,) {"
    );
    // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the list that
    // is written in more than one line is refused the same way, and the
    // official names the whole logical line -- `f( a, b, ) {` -- where the
    // tree names the line the bracket is on. The refusal is what is pinned.
    let error = parse("f(\n    a,\n    b,\n) {\n}").expect_err("does not parse");
    assert!(
        error.message.starts_with("Missing parameter name."),
        "{:?}",
        error.message
    );
    // Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the list of
    // the parameters of a property of a class is refused the same way, and
    // the official names `P.get(a, b,)`.
    let error = parse("class C {\n    static P[a, b,] {\n        get => a\n    }\n}\n")
        .expect_err("does not parse");
    assert!(
        error.message.starts_with("Missing parameter name."),
        "{:?}",
        error.message
    );
}

#[test]
fn a_class_name_that_is_a_reserved_word_is_refused() {
    // Measured on the binary of v2.0.19.
    let error = parse("class if {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "The following reserved word must not be used as a class name:\n\"if\""
    );
}

#[test]
fn a_class_name_that_is_a_number_is_refused() {
    // Measured on the binary of v2.0.19.
    let error = parse("class 1 {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This class name starts with a number, which is not allowed:\n\"1\""
    );
}

#[test]
fn a_block_that_is_not_closed_is_refused() {
    // Measured on the binary of v2.0.19: the brace that is
    // not closed is named, and the block that is empty names the
    // construct that opened it.
    let error = parse("f(a) {\n").expect_err("does not parse");
    assert_eq!(error.message, "Missing \"}\"\n     Specifically: f(a) {");
}

#[test]
fn a_class_that_is_not_closed_names_the_class() {
    // Measured on the binary of v2.0.19: the class that was
    // open is the one that is named with the brace that is not closed.
    let error = parse("class Foo {\n    x := 1\n").expect_err("does not parse");
    assert_eq!(error.message, "Missing \"}\"\n     Specifically: Foo");
}

#[test]
fn a_switch_that_is_not_closed_is_refused() {
    // Measured on the binary of v2.0.19: v2 looks for the
    // brace that closes the switch before it reads the cases. The switch
    // that has a statement in it names nothing.
    let error = parse("Switch 1 {\n    x := 1\n").expect_err("does not parse");
    assert_eq!(error.message, "Missing \"}\"");
    // Measured on the binary of v2.0.19: the switch that is
    // empty names the statement of it.
    let error = parse("Switch 1 {").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"}\"\n     Specifically: Switch 1 {"
    );
}

#[test]
fn a_case_needs_its_colon() {
    // Measured on the binary of v2.0.19: the colon of a case
    // is not optional, and the line of the script says where it was.
    let error = parse("Switch 1 {\n    case 1\n        x := 1\n}").expect_err("does not parse");
    assert_eq!(error.message, "Missing \":\"\n     Specifically: case 1");
}

#[test]
fn a_statement_that_is_not_a_case_is_refused() {
    let error = parse("Switch 1 {\n    x := 1\n}").expect_err("does not parse");
    assert_eq!(error.message, "Expected Case/Default.");
}

#[test]
fn a_bracket_that_is_not_closed_is_refused() {
    // Measured on the binary of v2.0.19.
    let error = parse("x := (1\n").expect_err("does not parse");
    assert_eq!(error.message, "Missing \")\"\n     Specifically: x := (1");
}

#[test]
fn a_token_that_is_not_wanted_is_refused() {
    // Measured on the binary of v2.0.19: the token is named,
    // and the line of the script says where it was.
    let error = parse("x := 1 )").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected \")\"\n     Specifically: x := 1 )"
    );
}

#[test]
fn the_static_variable_of_a_class_is_the_class_that_has_it() {
    // Measured on the binary of v2.0.19: a variable that
    // belongs to the class is the class that has it, and an instance does
    // not see it.
    let (report, _desktop) = run("class Thing {\n    static x := 1\n}\nMsgBox Thing.x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    let (report, _desktop) = run("class Thing {\n    static x := 1\n}\nt := Thing()\nMsgBox t.x");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Thing\" has no property named \"x\".")
    );
}

#[test]
fn the_class_of_v2_is_initialised_when_it_is_first_used() {
    // Measured on the binary of v2.0.19: the class is
    // initialised when it is first used, and the `__New` that is static is
    // the one that runs: once.
    let (report, _desktop) = run(
        "count := 0\nclass Thing {\n    static __New() {\n        global count\n        count := count + 1\n    }\n}\nt := Thing()\nu := Thing()\nMsgBox count",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_method_of_a_class_is_read_only() {
    // Measured on the binary of v2.0.19.
    let (report, _desktop) = run(
        "class Thing {\n    static Say() {\n        return \"said\"\n    }\n}\nThing.Say := () => 1",
    );
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Property is read-only."));
}

#[test]
fn the_concatenation_of_an_object_is_refused() {
    let (report, _desktop) = run("x := {}\nMsgBox \"a\" . x");
    assert!(!report.ok);
    // Measured on the binary of v2.0.19: the concatenation
    // wants a text or a number, and the message names the kind of the value
    // that arrived.
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a String but got an Object.")
    );
}

#[test]
fn the_concatenation_of_an_array_is_refused() {
    let (report, _desktop) = run("x := [1]\nMsgBox \"a\" . x");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a String but got an Array.")
    );
}

#[test]
fn the_concatenation_of_a_function_is_refused() {
    let (report, _desktop) = run("x := () => 1\nMsgBox \"a\" . x");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a String but got a Func.")
    );
}

#[test]
fn the_concatenation_of_a_number_is_a_text() {
    let (report, _desktop) = run("MsgBox \"a\" 1");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a1"]);
}

#[test]
fn the_maths_refuses_an_object() {
    let (report, _desktop) = run("x := {}\nMsgBox 1 + x");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a Number but got an Object.")
    );
}

#[test]
fn the_maths_refuses_an_array() {
    let (report, _desktop) = run("x := [1]\nMsgBox 1 + x");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a Number but got an Array.")
    );
}

#[test]
fn the_maths_refuses_a_text_that_is_not_a_number() {
    let (report, _desktop) = run("x := \"a\"\nMsgBox 1 + x");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a Number but got a String.")
    );
}

#[test]
fn the_parenthesis_may_open_an_argument_of_a_command() {
    let (report, _desktop) = run("MsgBox (1 + 2)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
}

#[test]
fn a_name_and_a_parenthesis_with_a_space_are_not_a_call() {
    // Measured on the binary of v2.0.19: the space before
    // the parenthesis tells a call from the concatenation of v2.
    let (report, _desktop) = run("x := 1\nMsgBox x (2)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["12"]);
}

#[test]
fn the_whole_number_of_the_bitwise_operations_is_a_number_first() {
    let (report, _desktop) = run("MsgBox 1 & \"2\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn a_number_with_a_point_is_not_a_whole_number() {
    let (report, _desktop) = run("MsgBox 1 & 1.5");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected an Integer but got a Float.")
    );
}

#[test]
fn the_hex_of_v2_is_a_whole_number() {
    let (report, desktop) = run("x := 0xE9\nSend \"%x%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["233"]);
}

#[test]
fn the_hex_of_v2_wraps_the_way_the_machine_does() {
    let (report, desktop) = run("x := 0xFFFFFFFFFFFFFFFF\nSend \"%x%\"");
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v2.0.19: the hex of v2 is
    // a number of the machine, and it wraps the way the machine does.
    assert_eq!(desktop.types(), vec!["-1"]);
}

#[test]
fn a_number_with_an_exponent_is_a_float() {
    let (report, desktop) = run("x := 1e3\nSend \"%x%\"");
    assert!(report.ok, "{:?}", report.error);
    // Measured on the binary of v2.0.19: the exponent makes
    // the number a float, and a float keeps its point.
    assert_eq!(desktop.types(), vec!["1000.0"]);
}

#[test]
fn a_number_with_a_point_is_a_float() {
    let (report, desktop) = run("x := 3.0\nSend \"%x%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["3.0"]);
}

#[test]
fn a_name_that_begins_with_a_number_does_not_parse() {
    // The check is a check of the load, the way v2 has it: the script
    // does not run at all.
    let error = parse("x := 12abc").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This variable name starts with a number, which is not allowed:\n\"12abc\""
    );
    assert_eq!(error.line, 1);
}

#[test]
fn an_item_may_be_written_with_an_operator() {
    let (report, desktop) =
        run("m := Map()\nm[\"a\"] := 1\nm[\"a\"] += 2\nv := m[\"a\"]\nSend \"%v%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["3"]);
}

// -- the array and the for loop ---------------------------------------------------

#[test]
fn an_array_literal_is_an_array() {
    let (report, desktop) = run("a := [\"x\", \"y\"]\nSend \"%a.Length%\"\nSend a[1]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["2", "x"]);
}

#[test]
fn an_empty_array_literal_is_an_array_of_nothing() {
    let (report, desktop) = run("a := []\nSend \"%a.Length%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["0"]);
}

#[test]
fn an_array_literal_holds_the_values_it_is_given() {
    let (report, desktop) = run("x := 2\na := [x + 1, \"n\" . x]\nSend a[1]\nSend a[2]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["3", "n2"]);
}

#[test]
fn a_for_walks_the_values_of_an_array() {
    let (report, desktop) = run("for v in [\"a\", \"b\"] {\n  Send v\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["a", "b"]);
}

#[test]
fn a_for_with_two_variables_walks_the_places_and_the_values() {
    let (report, desktop) = run("for i, v in [\"a\", \"b\"] {\n  Send \"%i%:%v%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1:a", "2:b"]);
}

#[test]
fn a_for_walks_the_keys_of_a_map() {
    // The enumerator of a map gives the key, and the value under it
    // when the loop wants two.
    let (report, desktop) = run("m := Map()\nm.Set(\"a\", 1)\nfor v in m {\n  Send v\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["a"]);
}

#[test]
fn a_for_with_two_variables_walks_the_keys_and_the_values_of_a_map() {
    let (report, desktop) =
        run("m := Map()\nm.Set(\"a\", 1)\nfor k, v in m {\n  Send \"%k%=%v%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["a=1"]);
}

#[test]
fn a_for_may_leave_the_key_out() {
    let (report, desktop) = run("m := Map()\nm.Set(\"a\", 1)\nfor , v in m {\n  Send v\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1"]);
}

#[test]
fn a_for_counts_its_turns() {
    let (report, desktop) = run("for v in [\"a\", \"b\"] {\n  Send \"%A_Index%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1", "2"]);
}

#[test]
fn a_break_leaves_a_for() {
    let (report, desktop) =
        run("for v in [\"a\", \"b\", \"c\"] {\n  If v = \"b\" {\n    Break\n  }\n  Send v\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["a"]);
}

#[test]
fn a_continue_skips_the_rest_of_a_for() {
    let (report, desktop) =
        run("for v in [\"a\", \"b\"] {\n  If v = \"a\" {\n    Continue\n  }\n  Send v\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["b"]);
}

#[test]
fn a_call_statement_may_take_an_array() {
    // The space is the reason: `f[1, 2]` is the item of the value `f`,
    // and `f [1, 2]` is a call whose argument is the array.
    let (report, _desktop) = run("f(a) {\n  return a.Length\n}\nf [1, 2]");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_for_gives_the_variables_back() {
    let (report, desktop) = run("v := \"before\"\nfor v in [\"a\"] {\n}\nSend v");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["before"]);
}

#[test]
fn a_for_leaves_no_variable_behind() {
    // A name that had no value before the loop has no value after it.
    let (report, _desktop) = run("for v in [\"a\"] {\n}\nSend v");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
}

#[test]
fn a_for_walks_what_a_class_of_the_script_enumerates() {
    // Measured on the binary of v2.0.19: the enumerator of
    // v2 is something that can be called, and a function of the script is
    // one: it writes the values into the variables of the loop.
    let (report, desktop) = run(
        "values := [\"a\", \"b\"]\nindex := 0\nNext(&v) {\n  global values, index\n  if index >= values.Length\n    return false\n  v := values[index + 1]\n  index += 1\n  return true\n}\nclass Bag {\n  __Enum(n) {\n    return Next\n  }\n}\nfor v in Bag() {\n  Send v\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["a", "b"]);
}

#[test]
fn an_enumerator_that_is_a_list_is_refused() {
    // Measured on the binary of v2.0.19: the enumerator of
    // v2 is something that can be called, and a list is not one.
    let (report, _desktop) =
        run("class Bag {\n  __Enum(n) {\n    return [\"a\", \"b\"]\n  }\n}\nfor v in Bag() {\n}");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Value not enumerable."));
}

#[test]
fn an_enumerator_that_is_a_number_is_refused() {
    // Measured on the binary of v2.0.19: a value that is
    // not an object at all is a mismatch of the type.
    let (report, _desktop) =
        run("class Bag {\n  __Enum(n) {\n    return 5\n  }\n}\nfor v in Bag() {\n}");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Type mismatch."));
}

#[test]
fn a_for_gives_the_variables_back_inside_a_function() {
    let (report, desktop) =
        run("f() {\n  v := \"before\"\n  for v in [\"a\"] {\n  }\n  return v\n}\nSend f()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["before"]);
}

#[test]
fn a_for_over_a_value_that_cannot_be_enumerated_fails_with_the_reason() {
    let (report, _desktop) = run("for v in 42 {\n}");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Value not enumerable."));
    assert_eq!(report.error_line, Some(1));
}

#[test]
fn a_for_over_an_object_without_an_enumerator_fails_with_the_reason() {
    let (report, _desktop) = run("class Box {\n}\nfor v in Box() {\n}");
    assert!(!report.ok);
    let error = report.error.unwrap_or_default();
    assert_eq!(error, "Value not enumerable.");
}

#[test]
fn a_for_walks_every_value_of_the_source() {
    // Measured on the binary of AutoHotkey v1.1.37.02: the v1 has no limit
    // of turns, and the `for` of the v1 is the walk of the keys of an
    // array: an array of a thousand names is a script of the v1.
    let (report, _desktop) = run(
        "a := []\nLoop 5000 {\n  a.Push(1)\n}\ncount := 0\nfor v in a {\n  count := count + 1\n}\nMsgBox count",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5000"]);
}

// -- the error handling --------------------------------------------------------

#[test]
fn a_try_catches_the_error_of_the_runtime() {
    let (report, _desktop) = run(concat!(
        "try {\n",
        "  MsgBox NoSuchVariable\n",
        "} catch {\n",
        "  MsgBox \"caught\"\n",
        "}\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["caught", "after"]);
}

#[test]
fn a_try_without_a_catch_swallows_the_failure_of_the_runtime() {
    // Measured on the binary of v2.0.33: the `try` of the v2 that has no
    // `catch` swallows the failure of the block, and the script goes on --
    // the `try FileDelete "a file that is not there"` of a script of the v2
    // leaves the script running, and the failure is not the error of the
    // run.
    let (report, _desktop) = run(concat!(
        "try\n",
        "  MsgBox NoSuchVariable\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["after"]);
}

#[test]
fn a_try_without_a_catch_does_not_swallow_a_value_that_was_thrown() {
    // Measured on the binary of v2.0.33: the `try` of the v2 that has no
    // `catch` swallows the failure of the runtime, and not the value that
    // the script threw: the `try throw "a value"` of a script of the v2
    // ends the script with "Unhandled exception.".
    let (report, _desktop) = run(concat!(
        "try\n",
        "  throw \"a value\"\n",
        "MsgBox \"after\"\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Unhandled exception.\n     Specifically: a value")
    );
}

#[test]
fn a_try_with_a_finally_and_no_catch_lets_the_failure_out() {
    // Measured on the binary of v2.0.33: the `try` of the v2 that has a
    // `finally` lets the failure out: the `finally` runs, and the script
    // ends with the failure.
    let (report, _desktop) = run(concat!(
        "try {\n",
        "  MsgBox NoSuchVariable\n",
        "} finally {\n",
        "  MsgBox \"the finally ran\"\n",
        "}\n",
        "MsgBox \"after\"\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    assert_eq!(report.output, vec!["the finally ran"]);
}

#[test]
fn a_variable_of_a_function_that_has_no_value_is_a_local_one() {
    // Measured on the binary of v2.0.19.
    let (report, _) =
        run("Helper()\n\nHelper() {\n    for answer in [\"a\"] {\n    }\n    MsgBox answer\n}");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This local variable has not been assigned a value.")
    );
}

#[test]
fn a_catch_binds_the_value_that_was_thrown() {
    let (report, _desktop) = run(concat!(
        "try {\n",
        "  MsgBox NoSuchVariable\n",
        "} catch as e {\n",
        "  MsgBox e.Message\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["This global variable has not been assigned a value."]
    );
}

#[test]
fn the_else_of_a_try_runs_when_nothing_was_thrown() {
    let (report, _desktop) = run(concat!(
        "try {\n",
        "  MsgBox \"in the try\"\n",
        "} catch {\n",
        "  MsgBox \"in the catch\"\n",
        "} else {\n",
        "  MsgBox \"in the else\"\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["in the try", "in the else"]);
}

#[test]
fn the_finally_of_a_try_always_runs() {
    let (report, _desktop) = run(concat!(
        "try {\n",
        "  MsgBox \"in the try\"\n",
        "} catch {\n",
        "  MsgBox \"in the catch\"\n",
        "} finally {\n",
        "  MsgBox \"in the finally\"\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["in the try", "in the finally"]);
}

#[test]
fn a_thrown_value_is_not_an_error_and_a_catch_of_error_does_not_take_it() {
    // Measured on the binary of v2.0.19: a catch without a
    // class takes the class `Error`, and a text that is thrown is not one.
    let (report, _desktop) = run(concat!(
        "try {\n",
        "  throw \"the error of the script\"\n",
        "} catch {\n",
        "  MsgBox \"in the catch\"\n",
        "}\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Unhandled exception.\n     Specifically: the error of the script")
    );
}

#[test]
fn a_catch_of_any_takes_a_thrown_value() {
    let (report, _desktop) = run(concat!(
        "try {\n",
        "  throw \"the error of the script\"\n",
        "} catch Any as e {\n",
        "  MsgBox e\n",
        "}\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the error of the script", "after"]);
}

#[test]
fn an_uncaught_throw_names_the_line_of_the_throw() {
    // Measured on the binary of v2.0.33: the report of a run that ends
    // with a value that was thrown names the line of the `throw` that
    // threw it.
    let (report, _desktop) = run(concat!(
        "x := 1\n",
        "MsgBox \"before\"\n",
        "throw \"the error of the script\"\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Unhandled exception.\n     Specifically: the error of the script")
    );
    assert_eq!(report.error_line, Some(3));
}

#[test]
fn the_message_of_an_uncaught_error_is_the_message_of_the_error() {
    // Measured on the binary of v2.0.19: the dialog of an
    // uncaught error shows the message of the error, and the report of the
    // runner carries the same text, so a tool that reads it learns what the
    // script threw instead of a generic line. A value that is not an error
    // keeps the generic line.
    let (report, _desktop) = run("f() {\n    throw Error(\"boom\")\n}\nf()");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("boom"));
    let (report, _desktop) = run("throw ValueError(\"bad value\")");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("bad value"));
    let (report, _desktop) = run("throw {a: 1}");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Unhandled exception."));
}

#[test]
fn a_throw_without_a_value_throws_again_what_the_catch_took() {
    let (report, _desktop) = run(concat!(
        "try {\n",
        "  throw \"the error of the script\"\n",
        "} catch Any as e {\n",
        "  throw\n",
        "}\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Unhandled exception.\n     Specifically: the error of the script")
    );
}

#[test]
fn the_error_of_the_runtime_that_nobody_catches_is_the_error_of_the_run() {
    let (report, _desktop) = run("MsgBox NoSuchVariable\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
}

#[test]
fn a_catch_of_a_class_that_the_tree_does_not_know_fails_with_the_reason() {
    // Measured on the binary of v2.0.33: an unknown `catch` class is refused
    // at load time with `Invalid class.`.
    let error = parse(concat!(
        "try {\n",
        "  MsgBox NoSuchVariable\n",
        "} catch NoSuchClass {\n",
        "  MsgBox \"caught\"\n",
        "}\n",
    ))
    .expect_err("refused at load");
    assert_eq!(error.message, "Invalid class.\n     Specifically: NoSuchClass");
}

#[test]
fn the_names_of_the_variables_are_the_names_of_the_dialect() {
    // Measured on the binary of v2.0.19: the dialect does
    // not know the case of the names.
    let (report, _) = run("x := 1\nMsgBox X\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_variable_written_in_another_case_is_the_same_variable() {
    let (report, _) = run("x := 1\nX := 2\nMsgBox x\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn a_parameter_read_in_another_case_is_the_same_parameter() {
    let (report, _) = run("f(p) {\n  return P\n}\nMsgBox f(\"the parameter\")\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the parameter"]);
}

#[test]
fn a_property_that_is_not_there_names_the_type_of_the_value() {
    // Measured on the binary of v2.0.19.
    let (report, _) = run("x := 5\nMsgBox x.nothing");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Integer\" has no property named \"nothing\".")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn a_method_that_is_not_there_names_the_type_of_the_value() {
    let (report, _) = run("x := 5\nMsgBox x.nothing()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Integer\" has no method named \"nothing\".")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn an_item_that_is_not_there_names_the_type_of_the_value() {
    let (report, _) = run("x := 5\nMsgBox x[1]");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Integer\" has no property named \"__Item\".")
    );
    assert_eq!(report.error_line, Some(2));
}

#[test]
fn the_refusal_of_a_text_names_the_type_of_the_value() {
    let (report, _) = run("x := \"abc\"\nMsgBox x.nothing");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"String\" has no property named \"nothing\".")
    );
}

#[test]
fn the_refusal_of_an_object_names_the_class_of_the_script() {
    let (report, _) = run("class Thing {\n}\nt := Thing()\nMsgBox t.nothing");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Thing\" has no property named \"nothing\".")
    );
}

#[test]
fn the_refusal_of_a_class_type_names_the_class() {
    let (report, _) = run("m := Map()\nMsgBox m.nothing");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Map\" has no property named \"nothing\".")
    );
}

#[test]
fn the_write_of_a_property_that_is_not_there_names_the_type() {
    // Measured on the binary of v2.0.19: the write is
    // refused the same way the read is.
    let (report, _) = run("x := 5\nx.nothing := 2");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Integer\" has no property named \"nothing\".")
    );
}

#[test]
fn the_write_of_an_item_that_is_not_there_names_the_type() {
    let (report, _) = run("x := 5\nx[1] := 2");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Integer\" has no property named \"__Item\".")
    );
}

#[test]
fn the_write_of_a_property_of_a_class_of_the_script_makes_the_property() {
    // Measured on the binary of v2.0.19: v2 does not refuse
    // the write of a property that the class does not declare, and the
    // property is there afterwards.
    let (report, _) = run("class Thing {\n}\nt := Thing()\nt.nothing := 2\nMsgBox t.nothing");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn a_method_of_the_script_is_a_value() {
    // Measured on the binary of v2.0.19: a method is
    // handed over as a function whose first parameter is `this`.
    let (report, _) = run(
        "class Thing {\n  Method() {\n    return \"the answer\"\n  }\n}\nt := Thing()\nf := t.Method\nMsgBox \"%f.Name% %f.MinParams% %f.MaxParams%\"",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Thing.Prototype.Method 1 1"]);
}

#[test]
fn a_name_that_is_a_statement_calls_the_method() {
    // Measured on the binary of v2.0.19: a name that is a
    // statement is a call, and the parentheses may be left out.
    let (report, _) =
        run("class Thing {\n  Method(a) {\n    return a\n  }\n}\nt := Thing()\nt.Method");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Missing a required parameter.")
    );
}

#[test]
fn a_name_that_is_a_statement_of_a_property_says_that_it_is_a_method() {
    // Measured on the binary of v2.0.19: `m.Count` is a
    // call of a method, and `Count` is a property.
    let (report, _) = run("m := Map()\nm.Count");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Map\" has no method named \"Count\".")
    );
}

#[test]
fn an_item_that_is_a_statement_is_read() {
    // Measured on the binary of v2.0.19: `m["a"]` reads the
    // item, and the value it leaves behind is not used.
    let (report, _) = run("m := Map()\nm[\"a\"]");
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Item has no value."));
}

#[test]
fn the_call_of_a_function_is_a_value() {
    // Measured on the binary of v2.0.19.
    let (report, _) = run("f := Abs.Call\nMsgBox f.Name");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Func.Prototype.Call"]);
}

#[test]
fn a_method_held_in_a_variable_is_called_with_the_object() {
    let (report, desktop) = run(
        "class Thing {\n  Method() {\n    return \"the answer\"\n  }\n}\nt := Thing()\nf := t.Method\nSend f(t)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["the answer"]);
}

#[test]
fn a_method_held_in_a_variable_without_the_object_fails() {
    let (report, _) = run(
        "class Thing {\n  Method() {\n    return \"the answer\"\n  }\n}\nt := Thing()\nf := t.Method\nSend f()",
    );
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Missing a required parameter.")
    );
}

#[test]
fn the_method_of_the_class_is_not_a_value() {
    // A class is a value of its own kind, and v2 does not hand its
    // methods over.
    let (report, _) = run("class Thing {\n  Method() {\n    return 1\n  }\n}\nMsgBox Thing.Method");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Class\" has no property named \"Method\".")
    );
}

#[test]
fn a_function_says_whether_it_is_built_in() {
    // `IsBuiltIn` and `IsVariadic` are properties of v2, and not
    // methods.
    let (report, _) = run("f := Abs\nMsgBox \"%f.IsBuiltIn%\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn an_error_carries_its_message() {
    // Measured on the binary of v2.0.19.
    let (report, _) =
        run("try {\n    throw Error(\"the message\")\n} catch as e {\n    MsgBox e.Message\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the message"]);
}

#[test]
fn an_error_carries_what_and_extra() {
    let (report, _) = run(
        "try {\n    throw Error(\"the message\", \"the what\", \"the extra\")\n} catch as e {\n    MsgBox \"%e.What% %e.Extra%\"\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the what the extra"]);
}

#[test]
fn an_error_thrown_in_a_function_names_it() {
    let (report, _) = run(
        "try {\n    Helper()\n} catch as e {\n    MsgBox e.What\n}\n\nHelper() {\n    throw Error(\"the message\")\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Helper"]);
}

#[test]
fn the_extra_of_a_missing_parameter_is_its_name() {
    let (report, _) = run(
        "class Thing {\n  Method(a) {\n    return a\n  }\n}\ntry {\n    t := Thing()\n    t.Method()\n} catch as e {\n    MsgBox e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a"]);
}

#[test]
fn the_extra_of_too_many_arguments_is_the_method() {
    let (report, _) = run(
        "class Thing {\n  Method(a) {\n    return a\n  }\n}\ntry {\n    t := Thing()\n    t.Method(1, 2)\n} catch as e {\n    MsgBox e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Thing.Prototype.Method"]);
}

#[test]
fn the_init_of_a_class_runs_when_the_instance_is_made() {
    // Measured on the binary of v2.0.19.
    let (report, _) = run(concat!(
        "class Thing {\n",
        "  __Init() {\n",
        "    MsgBox \"init\"\n",
        "  }\n",
        "}\n",
        "t := Thing()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["init"]);
}

#[test]
fn the_init_of_a_class_runs_before_the_new() {
    let (report, _) = run(concat!(
        "class Thing {\n",
        "  __New() {\n",
        "    MsgBox \"new\"\n",
        "  }\n",
        "  __Init() {\n",
        "    MsgBox \"init\"\n",
        "  }\n",
        "}\n",
        "t := Thing()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["init", "new"]);
}

#[test]
fn the_init_of_the_derived_replaces_the_one_of_the_base() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  __Init() {\n",
        "    MsgBox \"base init\"\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  __Init() {\n",
        "    MsgBox \"derived init\"\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["derived init"]);
}

#[test]
fn the_init_of_the_base_runs_when_the_derived_has_none() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  __Init() {\n",
        "    MsgBox \"base init\"\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "}\n",
        "d := Derived()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["base init"]);
}

#[test]
fn the_init_of_the_base_runs_when_the_derived_calls_super() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  __Init() {\n",
        "    MsgBox \"base init\"\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  __Init() {\n",
        "    MsgBox \"derived init\"\n",
        "    super.__Init()\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["derived init", "base init"]);
}

#[test]
fn the_variables_of_the_base_are_not_assigned_when_the_derived_has_an_init() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  value := \"the value of the base\"\n",
        "}\n",
        "class Derived extends Base {\n",
        "  __Init() {\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.value\n",
    ));
    assert!(!report.ok);
    assert!(
        report.error.as_deref().unwrap_or("").contains("value"),
        "{:?}",
        report.error
    );
}

#[test]
fn the_variables_of_the_base_are_assigned_when_the_derived_calls_super() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  value := \"the value of the base\"\n",
        "}\n",
        "class Derived extends Base {\n",
        "  __Init() {\n",
        "    super.__Init()\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.value\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the value of the base"]);
}

#[test]
fn the_init_of_a_class_runs_for_every_instance() {
    let (report, _) = run(concat!(
        "class Thing {\n",
        "  __Init() {\n",
        "    MsgBox \"init\"\n",
        "  }\n",
        "}\n",
        "a := Thing()\n",
        "b := Thing()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["init", "init"]);
}

#[test]
fn the_init_of_a_class_does_not_run_when_the_class_is_only_referenced() {
    let (report, _) = run(concat!(
        "class Thing {\n",
        "  __Init() {\n",
        "    MsgBox \"init\"\n",
        "  }\n",
        "}\n",
        "x := Thing\n",
        "MsgBox \"after the reference\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["after the reference"]);
}

#[test]
fn a_super_calls_the_method_of_the_base() {
    // Measured on the binary of v2.0.19.
    let (report, _) = run(concat!(
        "class Base {\n",
        "  m() {\n",
        "    return \"the base\"\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  m() {\n",
        "    return \"the derived and \" . super.m()\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.m()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the derived and the base"]);
}

#[test]
fn a_super_gives_the_base_the_same_this() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  m() {\n",
        "    return this.value\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  m() {\n",
        "    this.value := \"the value\"\n",
        "    return super.m()\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.m()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the value"]);
}

#[test]
fn a_super_in_a_grandchild_asks_the_middle() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  m() {\n",
        "    return \"the base\"\n",
        "  }\n",
        "}\n",
        "class Middle extends Base {\n",
        "  m() {\n",
        "    return \"the middle and \" . super.m()\n",
        "  }\n",
        "}\n",
        "class Derived extends Middle {\n",
        "  m() {\n",
        "    return \"the derived and \" . super.m()\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.m()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["the derived and the middle and the base"]
    );
}

#[test]
fn a_super_reads_the_property_of_the_base_through_its_getter() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  __Get(name, params) {\n",
        "    return \"the value of \" . name\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  m() {\n",
        "    return super.value\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.m()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the value of value"]);
}

#[test]
fn a_super_asks_the_base_for_the_item() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  __Item(key) {\n",
        "    return \"the item \" . key\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  m() {\n",
        "    return super[\"value\"]\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.m()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the item value"]);
}

#[test]
fn a_super_in_a_static_method_is_the_base_class_object() {
    // Measured on the binary of v2.0.33 and read in its
    // expression evaluator: in a static method `super` is the class that the
    // running class extends, so the static members of the base are reached
    // through it. In an instance method `super` stays the base prototype.
    let (report, _) = run(concat!(
        "class Base {\n",
        "  static Foo := 42\n",
        "}\n",
        "class Child extends Base {\n",
        "  static __New() {\n",
        "    FileAppend super.Foo, \"*\"\n",
        "  }\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42"]);
}

#[test]
fn a_super_in_a_static_method_writes_the_base_prototype() {
    // `super.Prototype` is the prototype of the base class: a member written
    // on it is read back from it. This is the mechanism the dark-theme
    // ListView libraries use to graft methods onto a built-in control class.
    let (report, _) = run(concat!(
        "class Base {\n",
        "}\n",
        "class Child extends Base {\n",
        "  static __New() {\n",
        "    super.Prototype.X := 5\n",
        "    FileAppend super.Prototype.X, \"*\"\n",
        "  }\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5"]);
}

#[test]
fn a_property_of_the_prototype_reaches_the_instances() {
    // Measured on the binary of v2.0.33: a member written on
    // the prototype is read on the instances of the class -- the lookup walks
    // the base chain. This is how the dark-theme libraries graft members onto
    // a built-in control class.
    let (report, _) = run(concat!(
        "class Base {\n",
        "}\n",
        "Base.Prototype.X := 5\n",
        "FileAppend Base().X, \"*\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5"]);
}

#[test]
fn a_function_grafted_onto_the_prototype_is_called_on_the_instances() {
    // Measured on the binary of v2.0.33: a function written on
    // the prototype is called as the method of the instances. This is the
    // mechanism the dark-theme ListView libraries use -- SetDarkMode grafted
    // onto Gui.ListView.Prototype and called on the control.
    let (report, _) = run(concat!(
        "class Base {\n",
        "}\n",
        "Base.Prototype.Hello := (*) => \"hi\"\n",
        "FileAppend Base().Hello(), \"*\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hi"]);
}

#[test]
fn a_struct_lays_out_its_fields_and_reads_them() {
    // Measured on the binary of v2.1-alpha.39: the fields are
    // laid out with the alignment of their types, the constructor takes them
    // in order, and the size is the whole of the layout.
    let (report, _) = run_in(
        concat!(
            "struct POINT {\n",
            "    x : Int32, y : Int32\n",
            "}\n",
            "p := POINT(10, 20)\n",
            "FileAppend p.x \",\" p.y \" size=\" p.Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["10,20 size=8"]);
}

#[test]
fn the_struct_pack_caps_the_alignment_of_its_fields_in_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: `#StructPack` caps the
    // alignment of the fields and of the whole struct. Nought keeps the
    // natural alignment.
    let (report, _) = run_in(
        concat!(
            "struct UNPACKED {\n",
            "    a : Int8, b : Int32\n",
            "}\n",
            "struct PACKED {\n",
            "    #StructPack 1\n",
            "    a : Int8, b : Int32\n",
            "}\n",
            "p := PACKED(7, 9)\n",
            "FileAppend UNPACKED().Size \",\" PACKED().Size \",\" p.a \",\" p.b, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["8,5,7,9"]);

    // The other pack values the binary accepts.
    let (report, _) = run_in(
        concat!(
            "struct TWO {\n",
            "    #StructPack 2\n",
            "    a : Int8, b : Int32\n",
            "}\n",
            "FileAppend TWO().Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["6"]);

    // A pack the binary does not accept is refused at the load.
    assert!(ahk::parse_with(
        "struct S {\n    #StructPack 3\n    a : Int8\n}\n",
        ahk::dialect::v2_1()
    )
    .is_err());
}

#[test]
fn the_struct_new_assigns_every_field_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: `Struct.Prototype.__New`
    // takes one value for every field, and a field whose type is a struct
    // is not assigned -- the write of the value of that field is refused.
    let (report, _) = run_in(
        concat!(
            "struct INNER {\n",
            "    a : Int32\n",
            "}\n",
            "struct OUTER {\n",
            "    inner : INNER, tail : Int32\n",
            "}\n",
            "o := OUTER(INNER(7), 9)\n",
            "FileAppend o.inner.a \",\" o.tail \",\" o.Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_ref()
            .is_some_and(|error| error.contains("Assignment to struct is not supported.")),
        "{:?}",
        report.error
    );

    // Any other count of values is refused by the default constructor.
    let (report, _) = run_in(
        concat!(
            "struct POINT {\n",
            "    x : Int32, y : Int32\n",
            "}\n",
            "p := POINT(10)\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_ref()
            .is_some_and(|error| error.contains("Invalid number of parameters.")),
        "{:?}",
        report.error
    );

    // No values at all leaves the fields at their initial bytes.
    let (report, _) = run_in(
        concat!(
            "struct POINT {\n",
            "    x : Int32, y : Int32\n",
            "}\n",
            "p := POINT()\n",
            "FileAppend p.x \",\" p.y, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0,0"]);
}

#[test]
fn a_struct_class_may_define_its_own_new_in_the_v2_1() {
    // Measured on the corpus of v2.1-alpha.39 (`Structs_04.ahk`): a
    // `__new` on the struct class replaces the default assignment of the
    // fields and runs with the new struct as `this`.
    let (report, _) = run_in(
        concat!(
            "struct S {\n",
            "    value : Int32\n",
            "    __new(v) {\n",
            "        this.value := v * 2\n",
            "    }\n",
            "}\n",
            "FileAppend S(5).value, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["10"]);
}

#[test]
fn a_struct_layout_closes_when_it_is_first_needed_in_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: the layout of a struct is
    // not sealed when the class is declared. The tree computes it from
    // the definitions the run has, so a field may name a struct that the
    // script declares further down.
    let (report, _) = run_in(
        concat!(
            "struct FIRST {\n",
            "    later : SECOND\n",
            "}\n",
            "struct SECOND {\n",
            "    a : Int32, b : Int32\n",
            "}\n",
            "FileAppend FIRST().Size \",\" FIRST().later.Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["8,8"]);
}

#[test]
fn a_type_specifier_makes_an_array_field_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: a typed field may be a type
    // specifier `Type[Count]`, an array of instances of the element class
    // inside the memory of the struct -- and the item of that array is a
    // number, so the `__Value` of an item is not a property of it.
    let (report, _) = run_in(
        concat!(
            "struct X {\n",
            "    y : Int32[10]\n",
            "}\n",
            "z := X()\n",
            "z.y[3] := 7\n",
            "FileAppend z.Size \",\" z.y.Size \",\" z.y[3].__Value \",\" (z.y is Int32[10]) \",\" (z.y is Int32[100]), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_ref()
            .is_some_and(|error| error.contains("has no property named \"__Value\"")),
        "{:?}",
        report.error
    );

    // The specifier of a struct class works too, and the comma of a line
    // keeps the count of each field apart.
    let (report, _) = run_in(
        concat!(
            "struct PAIR {\n",
            "    a : Int32, b : Int32\n",
            "}\n",
            "struct XX {\n",
            "    items : PAIR[2], tail : Int8\n",
            "}\n",
            "FileAppend XX().Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["20"]);
}

#[test]
fn a_type_specifier_may_take_its_count_from_a_name_in_the_v2_1() {
    // Measured on the corpus of v2.1-alpha.39 (`Structs_12.ahk`): the count
    // of a typed array may be a name, and the layout reads its value when
    // it is first needed.
    let (report, _) = run_in(
        concat!(
            "n := 3\n",
            "struct X {\n",
            "    y : Int32[n]\n",
            "}\n",
            "z := X()\n",
            "FileAppend z.Size \",\" z.y.Size \",\" z.y.Length, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["12,12,3"]);
}

#[test]
fn a_type_specifier_may_take_its_count_from_an_expression_in_the_v2_1() {
    // The corpus of v2.1-alpha.39 writes counts such as `UInt16[n]`, and
    // the type expression of a field may be arithmetic: `Int32[n+1]`.
    let (report, _) = run_in(
        concat!(
            "n := 2\n",
            "struct X {\n",
            "    y : Int32[n+1]\n",
            "}\n",
            "z := X()\n",
            "FileAppend z.Size \",\" z.y.Length, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["12,3"]);
}

#[test]
fn a_union_block_overlaps_its_members_in_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: the members of a union
    // block start at the same byte, and the block is as large as the
    // largest of them.
    let (report, _) = run_in(
        concat!(
            "struct PAIR {\n",
            "    a : Int32, b : Int32\n",
            "}\n",
            "struct BOTH {\n",
            "    tag : Int8\n",
            "    union {\n",
            "        i : Int32\n",
            "        pair : PAIR\n",
            "        pair2 : PAIR\n",
            "    }\n",
            "}\n",
            "o := BOTH()\n",
            "o.pair.a := 7\n",
            "o.i := 9\n",
            "FileAppend o.Size \",\" o.pair.a \",\" (o.pair.Ptr = o.pair2.Ptr), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["12,9,1"]);

    // A union alone takes the size and the alignment of its widest member.
    let (report, _) = run_in(
        concat!(
            "struct U {\n",
            "    union {\n",
            "        a : Int8\n",
            "        b : Int64\n",
            "    }\n",
            "}\n",
            "FileAppend U().Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["8"]);
}

#[test]
fn a_struct_field_is_written_into_its_memory() {
    let (report, _) = run_in(
        concat!(
            "struct POINT {\n",
            "    x : Int32, y : Int32\n",
            "}\n",
            "p := POINT()\n",
            "p.x := 7\n",
            "p.y := 9\n",
            "FileAppend p.x \",\" p.y, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7,9"]);
}

#[test]
fn a_struct_instance_has_an_address() {
    let (report, _) = run_in(
        concat!(
            "struct POINT {\n",
            "    x : Int32, y : Int32\n",
            "}\n",
            "p := POINT(10, 20)\n",
            "FileAppend (p.Ptr != 0), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_numeric_type_is_a_struct_of_one_value() {
    // Measured on the binary of v2.1-alpha.39: Int32(42) is a
    // boxed struct of size 4, and the class itself answers its size.
    let (report, _) = run_in(
        concat!(
            "n := Int32(42)\n",
            "FileAppend n.__Value \" size=\" n.Size \" \" Int32.Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42 size=4 4"]);
}

#[test]
fn a_nested_struct_field_borrows_the_memory_of_the_outer() {
    // A field that is another struct answers a view into the memory of the
    // outer struct, so a write through the view lands in the outer.
    let (report, _) = run_in(
        concat!(
            "struct INNER {\n",
            "    a : Int32\n",
            "}\n",
            "struct OUTER {\n",
            "    inner : INNER\n",
            "    b : Int32\n",
            "}\n",
            "o := OUTER()\n",
            "o.inner.a := 5\n",
            "o.b := 7\n",
            "FileAppend o.inner.a \",\" o.b \" size=\" o.Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5,7 size=8"]);
}

#[test]
fn a_struct_field_initializer_reads_the_size_of_the_struct() {
    // Measured on the binary of v2.1-alpha.39: `cbSize : UInt32 := this.Size`
    // initializes the field with the whole size of the struct.
    let (report, _) = run_in(
        concat!(
            "struct LVINSERTMARK {\n",
            "    cbSize : UInt32 := this.Size\n",
            "    dwFlags : UInt32\n",
            "    iItem : Int32\n",
            "}\n",
            "im := LVINSERTMARK()\n",
            "FileAppend im.cbSize \" size=\" im.Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["12 size=12"]);
}

#[test]
fn a_super_is_the_call_of_the_base() {
    // `super()` is `super.call()`.
    let (report, _) = run(concat!(
        "class Base {\n",
        "  Call(x) {\n",
        "    return \"called with \" . x\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  m() {\n",
        "    return super(\"the argument\")\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.m()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["called with the argument"]);
}

#[test]
fn a_super_in_a_static_method_asks_the_base() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  static m() {\n",
        "    return \"the base\"\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  static m() {\n",
        "    return super.m()\n",
        "  }\n",
        "}\n",
        "MsgBox Derived.m()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the base"]);
}

#[test]
fn a_base_that_has_not_the_method_refuses_with_the_name_of_the_class() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  m() {\n",
        "    return \"the base\"\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  n() {\n",
        "    return super.n()\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.n()\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Derived\" has no method named \"n\".")
    );
}

#[test]
fn a_class_without_a_base_refuses_with_its_own_name() {
    let (report, _) = run(concat!(
        "class Alone {\n",
        "  m() {\n",
        "    return super.m()\n",
        "  }\n",
        "}\n",
        "a := Alone()\n",
        "MsgBox a.m()\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Alone\" has no method named \"m\".")
    );
}

#[test]
fn a_base_that_has_not_the_property_refuses_with_the_name_of_the_class() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  m() {\n",
        "    return \"the base\"\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  n() {\n",
        "    return super.value\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.n()\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Derived\" has no property named \"value\".")
    );
}

#[test]
fn an_inherited_method_asks_the_base_of_the_class_that_defined_it() {
    let (report, _) = run(concat!(
        "class Base {\n",
        "  m() {\n",
        "    return super.n()\n",
        "  }\n",
        "  n() {\n",
        "    return \"the base\"\n",
        "  }\n",
        "}\n",
        "class Derived extends Base {\n",
        "  n() {\n",
        "    return \"the derived\"\n",
        "  }\n",
        "}\n",
        "d := Derived()\n",
        "MsgBox d.m()\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Derived\" has no method named \"n\".")
    );
}

#[test]
fn a_global_in_a_function_writes_the_global_of_the_script() {
    // Measured on the binary of v2.0.19.
    let (report, _) = run(concat!(
        "g := 0\n",
        "f() {\n",
        "  global g\n",
        "  g := 1\n",
        "  return g\n",
        "}\n",
        "MsgBox f() \", \" g\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1, 1"]);
}

#[test]
fn a_global_with_a_value_writes_the_global_of_the_script() {
    let (report, _) = run("global g := 1\nMsgBox g\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_local_in_a_function_is_local() {
    let (report, _) = run(concat!(
        "g := 1\n",
        "f() {\n",
        "  local l := 2\n",
        "  return l\n",
        "}\n",
        "MsgBox f() \", \" g\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2, 1"]);
}

#[test]
fn a_function_that_assumes_the_scope_of_the_script_writes_the_global() {
    // The bare `global` of the first line of a function is the mode of the
    // function.
    let (report, _) = run(concat!(
        "g := 0\n",
        "f() {\n",
        "  global\n",
        "  g := 1\n",
        "  return g\n",
        "}\n",
        "MsgBox f() \", \" g\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1, 1"]);
}

#[test]
fn a_local_in_a_function_that_assumes_the_scope_of_the_script_is_local() {
    let (report, _) = run(concat!(
        "g := 0\n",
        "f() {\n",
        "  global\n",
        "  local l := 2\n",
        "  g := 1\n",
        "  return l \" \" g\n",
        "}\n",
        "MsgBox f() \", \" g\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2 1, 1"]);
}

#[test]
fn a_declaration_inside_a_block_takes_effect_for_the_whole_function() {
    let (report, _) = run(concat!(
        "g := 0\n",
        "f() {\n",
        "  if 1 {\n",
        "    global g\n",
        "  }\n",
        "  g := 1\n",
        "  return g\n",
        "}\n",
        "MsgBox f() \", \" g\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1, 1"]);
}

#[test]
fn a_declaration_may_name_several_variables() {
    let (report, _) = run(concat!(
        "a := 0\n",
        "b := 0\n",
        "f() {\n",
        "  global a, b := 1\n",
        "  a := 2\n",
        "  return a \" \" b\n",
        "}\n",
        "MsgBox f() \", \" a \" \" b\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2 1, 2 1"]);
}

#[test]
fn the_call_of_the_call_method_of_a_value_names_that_method() {
    // Measured on the binary of v2.0.19: the failure of
    // the call of the `Call` method of a value carries the name of that
    // method in the `What`, and the name of the callee in the `Extra`.
    let (report, _desktop) = run(
        "try {\n    f := Abs\n    f.Call()\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Too few parameters passed to function. | Func.Prototype.Call | Abs"]
    );
}

#[test]
fn the_call_of_a_value_carries_no_name_of_a_method() {
    let (report, _desktop) = run(
        "try {\n    f := Abs\n    x := f()\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["Too few parameters passed to function. |  | Abs"]
    );
}

#[test]
fn every_value_carries_its_class() {
    // Measured on the binary of v2.0.19: every value
    // carries its class, and the `__Class` of it is the name of it.
    let (report, _desktop) = run(
        "whole := 5\nfrac := 5.5\ntext := \"text\"\nlist := [1]\nMsgBox whole.__Class \" \" frac.__Class \" \" text.__Class \" \" list.__Class",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Integer Float String Array"]);
}

#[test]
fn the_class_of_an_object_is_the_class_of_it() {
    // Measured on the binary of v2.0.19: the name of a class
    // is a name of the script, and the variable may not have it.
    let (report, _desktop) = run(
        "class Thing {\n}\ninstance := Thing()\nm := Map()\nMsgBox instance.__Class \" \" m.__Class \" \" Abs.__Class",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Thing Map Func"]);
}

#[test]
fn the_class_of_a_class_is_a_class() {
    let (report, _desktop) = run("class Thing {\n}\nMsgBox Thing.__Class \" \" Map.__Class");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Class Class"]);
}

#[test]
fn the_class_of_a_prototype_is_the_class_it_is_the_prototype_of() {
    let (report, _desktop) =
        run("class Thing {\n}\nMsgBox Thing.Prototype.__Class \" \" Map.Prototype.__Class");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Thing Map"]);
}

#[test]
fn the_class_of_a_value_that_is_not_an_object_cannot_be_written() {
    // Measured on the binary of v2.0.19: the property is
    // read-only, and the name of it goes in the `Extra`.
    let (report, _desktop) = run(
        "try {\n    x := 5\n    x.__Class := \"Map\"\n} catch Any as e {\n    MsgBox e.Message \" | \" e.What \" | \" e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Property is read-only. |  | __Class"]);
}

#[test]
fn the_class_of_an_object_can_be_written_and_it_shadows_the_class() {
    let (report, _desktop) = run("m := Map()\nm.__Class := \"X\"\nMsgBox m.__Class");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["X"]);
}

#[test]
fn the_member_of_the_answer_of_a_call_is_read() {
    // Measured on the binary of v2.0.19: the answer of a
    // call is a value, and the members of it are read the way the members
    // of any other value are.
    let (report, _desktop) = run("x := StrLen(\"abc\").__Class\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Integer"]);
}

#[test]
fn the_item_of_the_answer_of_a_call_is_read() {
    let (report, _desktop) = run("m := Map()\nm.Set(\"a\", 1)\nMsgBox m.Get(\"a\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_assignment_of_a_call_is_refused() {
    // Measured on the binary of v2.0.19: the assignment of
    // an expression is refused at the load, and the text of it is named.
    let error = parse("StrLen(\"abc\") := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: := 1"
    );
}

#[test]
fn the_operator_that_wants_a_number_may_not_follow_a_literal_text() {
    // Measured on the binary of v2.0.19: the script does not
    // load, and the text that is named is the operator and the rest of the
    // expression that holds it.
    let error = parse("x := \"a\" + 0").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected operator following literal string.\n     Specifically: + 0"
    );
    assert_eq!(error.line, 1);
}

#[test]
fn the_text_that_is_named_is_the_operator_and_the_rest_of_the_expression() {
    // Measured on the binary of v2.0.19: the expression that
    // holds the operator is the one of the statement, and the group is not
    // the end of it.
    let error = parse("x := (\"a\" + 0) + 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected operator following literal string.\n     Specifically: + 0) + 1"
    );
}

#[test]
fn the_command_of_v2_carries_the_parenthesis_that_closes_it() {
    // Measured on the binary of v2.0.19: the command is a call
    // whose parentheses are not written, and the text that is named carries
    // the one that closes it.
    let error = parse("StrLen \"a\" + 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected operator following literal string.\n     Specifically: + 1)"
    );
}

#[test]
fn the_concatenation_of_two_literal_texts_is_a_literal_text() {
    // Measured on the binary of v2.0.19: the concatenation of
    // two literal texts is a literal text, and the concatenation of a text
    // and a number is not.
    let error = parse("x := \"a\" \"b\" + 0").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected operator following literal string.\n     Specifically: + 0"
    );
}

#[test]
fn a_group_is_not_a_literal_text() {
    // Measured on the binary of v2.0.19: the value of a group
    // is not a constant, and v2 refuses it at the run and not at the load.
    let (report, _desktop) = run("x := (\"a\") + 0");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a Number but got a String.")
    );
}

#[test]
fn the_body_of_a_block_may_be_one_statement() {
    // Measured on the binary of v2.0.19: the body of a block
    // may be one statement, and the braces may be absent.
    let (report, _desktop) = run("if (1)\n    x := 1\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_body_of_a_block_without_braces_is_one_statement() {
    // Measured on the binary of v2.0.19: the body is the one
    // statement that follows, and the rest of the line is outside of it.
    let (report, _desktop) = run("if (0)\n    MsgBox \"a\"\nMsgBox \"b\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["b"]);
}

#[test]
fn the_body_of_an_if_may_not_be_on_the_line_of_the_if() {
    // Measured on the binary of v2.0.19: the `if` names its
    // own word.
    let error = parse("if (1) x := 1").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"If\"");
}

#[test]
fn the_body_of_an_else_may_be_on_the_line_of_the_else() {
    // Measured on the binary of v2.0.19: the `else` takes the
    // body on its line and on the next one.
    let (report, _desktop) = run("if (0)\n    x := 1\nelse x := 2\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn a_block_that_has_no_body_is_refused() {
    // Measured on the binary of v2.0.19: the `if` needs a
    // body, and it names its own word.
    let error = parse("if (1)").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"If\"");
}

#[test]
fn the_condition_of_an_if_is_not_there() {
    // Measured on the binary of v2.0.19: the `if` needs a
    // condition, and it says so in its own words.
    let error = parse("if\n    x := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"If\" requires at least 1 parameter.\n     Specifically: if"
    );
}

#[test]
fn the_class_needs_its_braces() {
    // Measured on the binary of v2.0.19: the class names the
    // line of it.
    let error = parse("class Thing\n    x := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"{\"\n     Specifically: class Thing"
    );
}

#[test]
fn a_method_needs_its_braces() {
    // Measured on the binary of v2.0.19: the method names the
    // line of it.
    let error = parse("class Thing {\n    M()\n        x := 1\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Not a valid method, class or property definition.\n     Specifically: M()"
    );
}

#[test]
fn the_base_of_an_object_is_another_object_and_not_a_name() {
    // Measured on the binary of v2.0.19: the base is an
    // object, and a name is refused with the reason.
    let (report, _desktop) = run("o := {}\nMsgBox HasBase(o, \"Object\")");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected an object but got a String.")
    );
}

#[test]
fn the_base_of_an_object_is_the_prototype_of_its_class() {
    // Measured on the binary of v2.0.19: the question is
    // whether the base of the object is the other object, and the chain of
    // the bases is walked.
    let (report, _desktop) = run(
        "m := Map()\nMsgBox HasBase(m, Map.Prototype) \" \" HasBase(m, Object.Prototype) \" \" HasBase(m, Array.Prototype)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 1 0"]);
}

#[test]
fn a_value_that_is_not_an_object_has_no_base() {
    let (report, _desktop) = run("MsgBox HasBase(5, Object.Prototype)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn a_class_has_no_base_of_itself() {
    let (report, _desktop) = run("MsgBox HasBase(Map, Map.Prototype)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn the_methods_of_the_base_object_are_the_methods_of_every_object() {
    // Measured on the binary of v2.0.19: the methods of the
    // base object are inherited.
    let (report, _desktop) =
        run("o := {}\nMsgBox HasMethod(o, \"OwnProps\") \" \" HasMethod(o, \"Nothing\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 0"]);
}

#[test]
fn the_question_with_no_name_asks_whether_the_value_is_a_class() {
    // Measured on the binary of v2.0.19: a class has the
    // methods of the base object, and an instance has the methods of its
    // class.
    let (report, _desktop) =
        run("m := Map()\nMsgBox HasMethod(Map) \" \" HasMethod(m) \" \" HasMethod({})");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 0 0"]);
}

#[test]
fn the_name_of_a_class_is_not_the_name_of_a_variable() {
    // Measured on the binary of v2.0.19: the name of a class
    // is a name of the script, and it may not be the output variable of an
    // assignment. The refusal is at the load.
    let error = parse("class Foo {\n}\nfoo := 5").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Class cannot be used as an output variable.\n     Specifically: Foo"
    );
}

#[test]
fn the_name_of_a_class_is_not_written_by_a_compound_assignment() {
    // Measured on the binary of v2.0.19: the compound
    // assignment says that the class cannot be assigned a value.
    let error = parse("class Foo {\n}\nfoo .= \"x\"").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Class cannot be assigned a value.\n     Specifically: Foo"
    );
}

#[test]
fn the_name_of_a_class_of_the_runtime_is_not_the_name_of_a_variable() {
    let error = parse("Map := 5").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Class cannot be used as an output variable.\n     Specifically: Map"
    );
}

#[test]
fn a_class_may_not_be_named_like_a_function() {
    // Measured on the binary of v2.0.19: a name may be
    // declared only once, and the message names the kind of the one that is
    // already there.
    let error = parse("f() {\n}\nclass f {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This class declaration conflicts with an existing Func.\n     Specifically: f"
    );
}

#[test]
fn a_function_may_not_be_named_like_a_class() {
    let error = parse("class f {\n}\nf() {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This function declaration conflicts with an existing Class.\n     Specifically: f"
    );
}

#[test]
fn a_name_may_be_declared_only_once() {
    let error = parse("class f {\n}\nclass f {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This class declaration conflicts with an existing Class.\n     Specifically: f"
    );
}

#[test]
fn a_local_that_is_declared_is_not_the_global() {
    // Measured on the binary of v2.0.19: `local g` and a
    // global `g` are two names, and the local is the one that the function
    // reads.
    let (report, _desktop) = run("g := \"G\"\nf() {\n    local g\n    return g\n}\nf()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This local variable has not been assigned a value.")
    );
}

#[test]
fn a_local_that_is_declared_may_hold_its_own_value() {
    let (report, _desktop) = run(concat!(
        "g := \"G\"\n",
        "f() {\n    local g\n    g := \"L\"\n    return g\n}\n",
        "MsgBox f()",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["L"]);
}

#[test]
fn a_local_may_not_hold_the_class_of_its_name() {
    // Measured on the binary of v2.0.19: the name of a class
    // is a name of the script, and a local that has that name may not hold
    // the class or an instance of it.
    let (report, _desktop) = run("class Foo {\n}\nf() {\n    foo := Foo()\n    return foo\n}\nf()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "This local variable has not been assigned a value. A global declaration inside the function may be required."
        )
    );
}

#[test]
fn a_local_that_is_declared_may_not_hold_the_class_of_its_name_either() {
    // Measured on the binary of v2.0.19: a local that is
    // declared says the same words without the hint.
    let (report, _desktop) =
        run("class Foo {\n}\nf() {\n    local foo\n    foo := Foo()\n    return foo\n}\nf()");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This local variable has not been assigned a value.")
    );
}

#[test]
fn every_object_has_the_property_of_the_class_of_it() {
    let (report, _desktop) =
        run("m := Map()\nMsgBox m.HasProp(\"__Class\") \" \" m.HasOwnProp(\"__Class\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 0"]);
}

#[test]
fn the_concat_of_a_variable_that_has_no_value_is_an_empty_text() {
    // Measured on the binary of v2.0.19: the concat reads a
    // variable that has no value as an empty text, and the write makes it.
    let (report, _desktop) = run("s .= \"x\"\nMsgBox s");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["x"]);
}

#[test]
fn the_concat_of_a_local_that_has_no_value_is_an_empty_text() {
    // Measured on the binary of v2.0.19: the same is true of
    // a local of a function.
    let (report, _desktop) = run("f() {\n    s .= \"x\"\n    return s\n}\nMsgBox f()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["x"]);
}

#[test]
fn the_add_of_a_variable_that_has_no_value_is_an_error() {
    // Measured on the binary of v2.0.19: the concat is the
    // one operator that reads a variable that has no value as an empty
    // text. The others want a value that is there.
    let (report, _desktop) = run("n += 2");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
}

#[test]
fn the_compound_assignment_of_a_property_that_is_not_there_is_an_error() {
    // Measured on the binary of v2.0.19: the compound
    // operators read the property before they write it, and a property that
    // is not there is an error that names it.
    let (report, _desktop) = run("o := {}\no.x .= \"y\"");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Object\" has no property named \"x\".")
    );
}

#[test]
fn the_compound_assignment_of_a_property_that_is_there_is_written() {
    let (report, _desktop) = run("o := {}\no.x := \"a\"\no.x .= \"b\"\nMsgBox o.x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ab"]);
}

#[test]
fn a_member_of_a_class_that_is_not_a_definition_names_the_line() {
    // Measured on the binary of v2.0.19: the member that is
    // not a definition is refused, and the line is named.
    let error = parse("class Thing {\n    x .= \"y\"\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Not a valid method, class or property definition.\n     Specifically: x .= \"y\""
    );
}

#[test]
fn a_member_of_a_class_that_is_not_a_name_names_the_line() {
    // Measured on the binary of v2.0.19: a member that is not
    // a name is not a valid definition either.
    let error = parse("class Thing {\n    1 + 2\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Not a valid method, class or property definition.\n     Specifically: 1 + 2"
    );
}

#[test]
fn a_member_of_a_class_that_is_a_name_alone_is_a_line_with_no_action() {
    // Measured on the binary of v2.0.19: a member that is a
    // name and nothing else is a line that has no action in it.
    let error = parse("class Thing {\n    x\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: x"
    );
}

#[test]
fn a_goto_goes_to_the_label_and_the_run_goes_on() {
    // Measured on the binary of v2.0.19: the `Goto` jumps to
    // the label and continues the run.
    let (report, _desktop) =
        run("if (true) {\n    Goto later\n    MsgBox \"skipped\"\n}\nlater:\nMsgBox \"done\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["done"]);
}

#[test]
fn a_goto_that_leaves_a_block_goes_on_outside_it() {
    let (report, _desktop) = run("if (true) {\n    Goto later\n}\nlater:\nMsgBox \"done\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["done"]);
}

#[test]
fn the_name_of_a_label_does_not_know_its_case() {
    let (report, _desktop) = run("if (true) {\n    Goto DONE\n}\ndone:\nMsgBox \"done\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["done"]);
}

#[test]
fn a_goto_to_a_label_that_is_not_there_fails_with_the_reason() {
    // Measured on the binary of v2.0.19: the load refuses the
    // goto whose label is not in the scope, and it names the label.
    let error = parse("if (true) {\n    Goto nowhere\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Label not found in current scope.\n     Specifically: nowhere"
    );
    assert_eq!(error.line, 2);
}

#[test]
fn a_goto_into_a_block_that_does_not_enclose_it_fails_with_the_reason() {
    // Measured on the binary of v2.0.19: the jump may go to
    // a label of the block it is in, or of a block around it, and to no
    // other.
    let (report, _desktop) = run("if (true) {\n    Goto inner\n}\nif (true) {\n    inner:\n}");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("A Goto must not jump into a block that doesn't enclose it.")
    );
}

#[test]
fn the_failure_of_a_goto_is_not_taken_by_a_catch() {
    // Measured on the binary of v2.0.19: the goto whose label
    // is not there is refused at the load, and a catch does not take it.
    let error = parse("try {\n    Goto nowhere\n} catch Any as e {\n    MsgBox \"caught\"\n}")
        .expect_err("does not parse");
    assert_eq!(
        error.message,
        "Label not found in current scope.\n     Specifically: nowhere"
    );
}

#[test]
fn a_label_of_a_function_is_not_a_label_of_the_script() {
    // Measured on the binary of v2.0.19: the label of a
    // function is not the label of the script, and the load says so.
    let error = parse("f() {\n    Goto inner\n}\nf()\ninner:\nMsgBox \"done\"")
        .expect_err("does not parse");
    assert_eq!(
        error.message,
        "Label not found in current scope.\n     Specifically: inner"
    );
    assert_eq!(error.line, 2);
}

#[test]
fn is_label_answers_whether_the_label_is_there() {
    // Measured on the binary of v2.0.19: the label is asked
    // in the scope that runs, and the answer is one or zero.
    let (report, _desktop) = run("later:\nMsgBox IsLabel(\"later\") \" \" IsLabel(\"nope\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 0"]);
}

#[test]
fn is_label_asks_the_scope_that_runs() {
    let (report, _desktop) = run("f() {\n    MsgBox IsLabel(\"later\")\n}\nf()\nlater:");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn is_label_of_an_empty_name_answers_zero() {
    let (report, _desktop) = run("MsgBox IsLabel(\"\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn a_line_that_ends_with_an_operator_continues_on_the_next_one() {
    // Measured on the binary of v2.0.19: the line that ends
    // with an operator continues on the next one.
    let (report, _desktop) = run("x :=\n1\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_empty_lines_of_a_continuation_are_not_a_part_of_it() {
    // Measured on the binary of v2.0.19: the empty lines
    // between the two are not a part of the continuation.
    let (report, _desktop) = run("x :=\n\n1\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_line_that_begins_with_an_operator_continues_the_one_before_it() {
    // Measured on the binary of v2.0.19: the line that begins
    // with an operator continues the line before it.
    let (report, _desktop) = run("x := 1\n+ 2\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
}

#[test]
fn the_group_may_be_written_in_more_than_one_line() {
    // Measured on the binary of v2.0.19: the group may be
    // written in more than one line.
    let (report, _desktop) = run("x := (1\n)\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_array_may_be_written_in_more_than_one_line() {
    let (report, _desktop) = run("x := [1\n, 2]\nMsgBox x.Length");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_arguments_of_a_call_may_be_written_in_more_than_one_line() {
    let (report, _desktop) = run("x := StrLen(\n\"ab\")\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_operand_that_is_not_there_is_refused() {
    // Measured on the binary of v2.0.19: the operator that
    // wants the operand names the failure.
    let error = parse("x :=").expect_err("does not parse");
    assert_eq!(error.message, "Missing operand.\n     Specifically: :=");
}

#[test]
fn the_operand_that_is_not_there_names_the_statement() {
    // Measured on the binary of v2.0.19: the brace that
    // closes a block is not an operand that is missing, and the statement
    // it is in is named with it.
    let error = parse("if (x) {\ny :=\n}").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"}\"\n     Specifically: y := }");
    assert_eq!(error.line, 2);
}

#[test]
fn an_operator_that_may_not_begin_a_value_is_refused() {
    let error = parse("x := *").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: *");
}

#[test]
fn an_operator_that_may_not_begin_a_value_names_the_rest_of_the_line() {
    // Measured on the binary of v2.0.19: the text that the
    // refusal names is the rest of the line.
    let error = parse("x := * 2").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: * 2");
}

#[test]
fn the_operator_that_wanted_the_operand_names_the_failure() {
    // Measured on the binary of v2.0.19: the operator that
    // wanted the operand names the failure, and the rest of the line is
    // named with it.
    let error = parse("x := 1 + * 2").expect_err("does not parse");
    assert_eq!(error.message, "Missing operand.\n     Specifically: + * 2");
    let error = parse("x := 1 +").expect_err("does not parse");
    assert_eq!(error.message, "Missing operand.\n     Specifically: +");
}

#[test]
fn the_operator_that_is_the_last_item_of_a_list_names_no_text() {
    // Measured on the binary of v2.0.19: the text of the
    // refusal is not there when the operator is the last item of the
    // arguments of a call or of the items of an array. The group is not a
    // list, and the text is there.
    let error = parse("x := f(*)").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.");
    let error = parse("x := [*]").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.");
    let error = parse("x := (*)").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: *)");
}

#[test]
fn the_dot_that_reaches_into_nothing_names_the_rest_of_the_line() {
    // Measured on the binary of v2.0.19: the dot that does not
    // reach into a value is a "Syntax error." and the rest of the line, from
    // the dot.
    let error = parse("x := a. b").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: . b");
    let error = parse("x := a.").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: .");
}

#[test]
fn a_brace_that_closes_a_block_is_not_an_operand() {
    let error = parse("x := )").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \")\"\n     Specifically: x := )");
}

#[test]
fn the_colon_of_the_ternary_needs_its_question() {
    let error = parse("x := :").expect_err("does not parse");
    assert_eq!(error.message, "A \":\" is missing its \"?\"");
}

#[test]
fn the_section_joins_the_line_that_has_code_above_it() {
    // Measured on the binary of v2.0.19: a section begins with
    // a parenthesis at the start of a line, and it continues the last line
    // that has code. A name that ends that line is separated from the
    // contents of the section by a space.
    let (report, _desktop) = run("x := 1\n(\n2\n)\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["12"]);
}

#[test]
fn the_section_joins_the_line_above_the_comments() {
    // Measured on the binary of v2.0.19: the blank lines and
    // the comments between the line and the section are of no account.
    let (report, _desktop) = run("x := 1\n; a comment\n\n(\n2\n)\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["12"]);
}

#[test]
fn the_section_that_is_inside_a_text_is_text() {
    // Measured on the binary of v2.0.19: the section that
    // begins inside a text keeps the quotes as literal characters, and the
    // newlines of the section are kept.
    let (report, _desktop) = run("x := \"\n(\na\nb\n)\"\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a\nb"]);
}

#[test]
fn the_lines_of_a_section_are_spaces_in_an_expression() {
    // Measured on the binary of v2.0.19: the newlines of a
    // section are spaces in an expression.
    let (report, _desktop) = run("x := 1\n(\n2\n3\n)\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["123"]);
}

#[test]
fn the_join_option_puts_the_lines_together() {
    // Measured on the binary of v2.0.19: the option `Join`
    // connects the lines without anything between them.
    let (report, _desktop) = run("x := \"\n( Join\na\nb\n)\"\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ab"]);
}

#[test]
fn the_ltrim_option_takes_the_indentation_away() {
    // Measured on the binary of v2.0.19: the option `LTrim`
    // removes the leading whitespace of every line.
    let (report, _desktop) = run("x := \"\n( LTrim\n  a\n  b\n)\"\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a\nb"]);
}

#[test]
fn the_indentation_of_the_first_line_goes_from_the_lines() {
    // Measured on the binary of v2.0.19: the leading
    // whitespace of the lines follows the indentation of the first one, and
    // a line that is indented less is left as it is.
    let (report, _desktop) = run("x := \"\n(\n  a\n b\n    c\n)\"\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a\n b\n  c"]);
}

#[test]
fn the_comments_option_takes_the_comments_away() {
    // Measured on the binary of v2.0.19: the option
    // `Comments` removes the comments of the lines.
    let (report, _desktop) = run("x := \"\n( Comments\na ; a comment\nb\n)\"\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a\nb"]);
}

#[test]
fn the_option_that_v2_does_not_know_is_refused() {
    // Measured on the binary of v2.0.19: the option that v2
    // does not know is named, and the script does not load.
    let error = parse("x := \"\n( Nope\na\n)\"").expect_err("does not parse");
    assert_eq!(error.message, "Invalid option.\n     Specifically: Nope");
    assert_eq!(error.line, 2);
}

#[test]
fn the_section_that_is_not_closed_is_refused() {
    // Measured on the binary of v2.0.19: the section that is
    // not closed is named, and the text it merged with the line above is
    // named with it.
    let error = parse("x := 1\n(\n2\n").expect_err("does not parse");
    assert_eq!(error.message, "Missing \")\"\n     Specifically: x := 1 2");
}

#[test]
fn a_line_that_begins_with_a_parenthesis_is_an_expression() {
    // Measured on the binary of v2.0.19: a line that begins
    // with a parenthesis is an expression, and the value it leaves behind is
    // not used.
    let (report, _desktop) = run("(2 + 3)\nMsgBox \"done\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["done"]);
}

#[test]
fn the_literal_at_the_start_of_a_statement_holds_no_action() {
    // Measured on the binary of v2.0.19: a literal at the
    // start of a statement is a line that holds no action, and the line is
    // named with it.
    let error = parse("2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: 2"
    );
    let error = parse("1 + 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: 1 + 2"
    );
}

#[test]
fn the_value_that_came_too_close_names_the_rest_of_the_line() {
    // Measured on the binary of v2.0.19: the value that came
    // too close is named, and the rest of the line is named with it.
    let error = parse("x := \"a\"\"b\"\"c\"").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing space or operator before this.\n     Specifically: \"b\"\"c\""
    );
}

#[test]
fn the_command_carries_the_parenthesis_that_closes_it() {
    // Measured on the binary of v2.0.19: the command of v2 is
    // a call whose parentheses are not written, and the text that names the
    // operator carries the one that closes it.
    let error = parse("MsgBox \"x\"2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing space or operator before this.\n     Specifically: 2)"
    );
}

#[test]
fn the_bracket_that_is_not_there_names_the_statement() {
    // Measured on the binary of v2.0.19: the bracket that is
    // not there is named with the statement that holds it, and the lines of
    // the statement are written in one.
    let error = parse("FileAppend \"[\" (\nabc").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \")\"\n     Specifically: FileAppend \"[\" ( abc"
    );
}

#[test]
fn the_escape_of_a_space_is_a_space() {
    // Measured on the binary of v2.0.19: `s is a space, and
    // it is allowed wherever `t is.
    let (report, _desktop) = run("MsgBox \"a`sb\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a b"]);
}

#[test]
fn the_increment_may_be_a_statement() {
    // Measured on the binary of v2.0.19: the increment may
    // be a statement of its own, and it writes to the value that is before
    // it.
    let (report, _desktop) = run("x := 1\nx++\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    let (report, _desktop) = run("x := 1\n++x\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_increment_writes_to_a_property_and_to_an_item() {
    // Measured on the binary of v2.0.19: the increment of a
    // property and of an item writes to them.
    let (report, _desktop) = run("x := {a: 1}\nx.a++\nMsgBox x.a");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    let (report, _desktop) = run("x := [1]\nx[1]++\nMsgBox x[1]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    let (report, _desktop) = run("x := Map()\nx[\"a\"] := 1\nx[\"a\"]++\nMsgBox x[\"a\"]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_postfix_answers_the_value_of_before() {
    // Measured on the binary of v2.0.19: the postfix
    // answers the value that was there, and the prefix answers the one that
    // is there.
    let (report, _desktop) = run("x := 1\ny := x++\nMsgBox y\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1", "2"]);
    let (report, _desktop) = run("x := 1\ny := ++x\nMsgBox y\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2", "2"]);
}

#[test]
fn the_increment_of_a_value_that_cannot_be_written_is_refused() {
    // Measured on the binary of v2.0.19: the increment of a
    // value that cannot be written is refused at the load, and the source
    // of the operator is named with it.
    let error = parse("x := StrLen(\"ab\")++").expect_err("does not parse");
    assert_eq!(error.message, "Invalid assignment.\n     Specifically: ++");
    let error = parse("x := ++2").expect_err("does not parse");
    assert_eq!(error.message, "Invalid assignment.\n     Specifically: ++2");
    let error = parse("++2").expect_err("does not parse");
    assert_eq!(error.message, "Invalid assignment.\n     Specifically: ++2");
}

#[test]
fn the_number_at_the_left_of_an_assignment_is_refused_at_the_parse() {
    // Measured on the binary of v2.0.19: the number that is
    // the left side of an assignment is refused at the parse, and the text
    // it names is the number.
    let error = parse("1 := 2").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: 1");
    let error = parse("1e3 := 2").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: 1e3");
    let error = parse("0x10 := 2").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: 0x10");
}

#[test]
fn the_number_that_carries_a_point_is_refused_by_the_assignment() {
    // Measured on the binary of v2.0.19: the number that
    // carries a point is not refused at the parse: the assignment is the one
    // that is refused, and the text it names is the operator and the value.
    let error = parse("1.5 := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: := 2"
    );
    let error = parse("2.0 := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: := 2"
    );
    let error = parse("1.5 := 2 + 3").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: := 2 + 3"
    );
}

#[test]
fn the_compound_assignment_refuses_the_number() {
    // Measured on the binary of v2.0.19: the compound
    // operators refuse the number that is their left side, and the text
    // they name is the operator and the value.
    let error = parse("1 += 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: += 2"
    );
    let error = parse("1e3 -= 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: -= 2"
    );
    let error = parse("1.5 *= 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: *= 2"
    );
}

#[test]
fn the_number_with_a_point_at_its_end_holds_no_action() {
    // Measured on the binary of v2.0.19: the point at the end
    // of the number is the dot of a member that is not there, and the line
    // holds no action.
    let error = parse("1. := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: 1. := 2"
    );
}

#[test]
fn the_array_at_the_start_of_a_statement_holds_no_action() {
    // Measured on the binary of v2.0.19: the array at the
    // start of a statement is a line that holds no action, and the line is
    // named with it.
    let error = parse("[1] := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: [1] := 2"
    );
    let error = parse("[1]").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: [1]"
    );
}

#[test]
fn a_static_keeps_its_value_between_the_calls() {
    // Measured on the binary of v2.0.19: the static of a
    // function is the same one in every call of it.
    let (report, _desktop) =
        run("F() {\nstatic count := 0\ncount++\nreturn count\n}\nMsgBox F()\nMsgBox F()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1", "2"]);
}

#[test]
fn the_value_of_a_static_declaration_runs_once() {
    // Measured on the binary of v2.0.19: the value of the
    // declaration runs the first time that declaration is reached.
    let (report, _desktop) =
        run("F() {\nstatic count := 5\ncount++\nreturn count\n}\nMsgBox F()\nMsgBox F()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["6", "7"]);
    // The declaration that the function does not reach on the first call
    // runs its value on the call that reaches it.
    let (report, _desktop) = run(
        "F(n) {\nif n = 0\nreturn \"none\"\nstatic count := 5\nreturn count\n}\nMsgBox F(0)\nMsgBox F(1)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["none", "5"]);
}

#[test]
fn a_static_belongs_to_the_function_that_declares_it() {
    // Measured on the binary of v2.0.19: two functions have
    // two statics, and the static of a recursion is the same one in every
    // turn of it.
    let (report, _desktop) = run(
        "F() {\nstatic count := 1\ncount++\nreturn count\n}\nG() {\nstatic count := 10\ncount++\nreturn count\n}\nMsgBox F()\nMsgBox F()\nMsgBox G()\nMsgBox G()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2", "3", "11", "12"]);
    let (report, _desktop) = run(
        "F(n) {\nstatic count := 0\ncount++\nif n = 0\nreturn count\nreturn F(n - 1)\n}\nMsgBox F(2)",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
}

#[test]
fn a_static_shadows_a_global_inside_the_function() {
    // Measured on the binary of v2.0.19: the static of a
    // function is not the global of the same name.
    let (report, _desktop) = run(
        "global count := 1\nF() {\nstatic count := 2\nreturn count\n}\nMsgBox F()\nMsgBox count",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2", "1"]);
}

#[test]
fn a_static_of_a_method_is_the_same_one_in_every_call() {
    // Measured on the binary of v2.0.19: the static of a
    // method belongs to the method, and not to the instance.
    let (report, _desktop) = run(
        "class C {\nCount() {\nstatic n := 0\nn++\nreturn n\n}\n}\nMsgBox C().Count()\nMsgBox C().Count()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1", "2"]);
}

#[test]
fn a_static_without_a_value_is_a_declaration() {
    // Measured on the binary of v2.0.19: the `static` with
    // no value declares the name, and the assignment that follows writes
    // it.
    let (report, _desktop) = run("F() {\nstatic count\ncount := 1\nreturn count\n}\nMsgBox F()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    // The bare `static` inside a function is accepted.
    let (report, _desktop) = run("F() {\nstatic\nreturn 1\n}\nMsgBox F()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_static_outside_a_function_is_refused() {
    // Measured on the binary of v2.0.19: the `static` at
    // the top level has no function to live in, and the whole declaration
    // is named with it.
    let error = parse("static count := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected declaration.\n     Specifically: static count := 1"
    );
}

#[test]
fn a_static_that_fights_with_a_parameter_is_refused() {
    // Measured on the binary of v2.0.19: the `static` may
    // not name a parameter of the function.
    let error = parse("F(count) {\nstatic count := 1\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This static variable declaration conflicts with an existing parameter.\n     Specifically: count"
    );
}

#[test]
fn a_number_may_begin_with_a_point() {
    // Measured on the binary of v2.0.19: the numbers of v2
    // may begin with a point, and `.5` is the number 0.5.
    let (report, _desktop) = run("x := .5\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0.5"]);
    let (report, _desktop) = run("x := .5e2\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["50.0"]);
    let (report, _desktop) = run("x := .5 + 1\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1.5"]);
    let (report, _desktop) = run("x := (.5)\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0.5"]);
    let (report, _desktop) = run("x := [.5, 1]\nMsgBox x[1]");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0.5"]);
    let (report, _desktop) = run("x := StrLen(.5)\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
    let (report, _desktop) = run("x := {a: .5}\nMsgBox x.a");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0.5"]);
}

#[test]
fn the_point_of_a_member_is_not_the_point_of_a_number() {
    // Measured on the binary of v2.0.19: the point that
    // follows a value is the dot of the member, and the number that begins
    // with a point is a number.
    let (report, _desktop) = run("x := 1.5\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1.5"]);
    let (report, _desktop) = run("x := {5: 1}\nMsgBox x.5");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_name_of_a_property_may_be_a_whole_number() {
    // Measured on the binary of v2.0.19: the name of a
    // property may be a whole number, and the number with a point is not a
    // name.
    let (report, _desktop) = run("x := {5: 1}\nMsgBox x.5");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    let (report, _desktop) = run("x := {0x10: 1}\nMsgBox x.0x10");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    let error = parse("x := {1.5: 1}").expect_err("does not parse");
    assert_eq!(error.message, "Invalid property name in object literal.");
}

#[test]
fn a_statement_that_begins_with_an_operator_is_a_line_that_holds_no_action() {
    // Measured on the binary of v2.0.19: a statement that
    // begins with an operator is a line that holds no action, and the text
    // that is named is the line itself.
    let error = parse("-1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: -1"
    );
    let error = parse("*x").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: *x"
    );
    let error = parse("&x").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: &x"
    );
    let error = parse("== 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: == 1"
    );
    // The statement that carries an assignment after the operator is
    // refused with the whole line.
    let error = parse("-x := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: -x := 2"
    );
    let error = parse("!x := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: !x := 2"
    );
}

#[test]
fn the_operators_that_want_a_word_of_their_own_are_named_apart() {
    // Measured on the binary of v2.0.19: the equal wants the
    // operator of an assignment, the assignment wants a name on its left,
    // the comma separates the parameters of a call, the question asks a
    // question that is not there, and the double colon is the separator of
    // a hotkey.
    let error = parse("= 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Syntax error. Did you mean to use \":=\"?\n     Specifically: = 1"
    );
    let error = parse(":= 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\":=\" requires that parameter #1 be non-blank."
    );
    let error = parse("+= 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: += 1"
    );
    let error = parse(", 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: , 1"
    );
    let error = parse("? 1").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: ? 1");
    let error = parse(":: 1").expect_err("does not parse");
    assert_eq!(error.message, "Invalid hotkey.\n     Specifically: :: 1");
}

#[test]
fn the_dot_is_the_member_of_a_value_that_is_not_there() {
    // Measured on the binary of v2.0.19: the dot with a name
    // after it is the member of a value that is not there, and the v2 names
    // the call that it wanted to make.
    let error = parse(".x").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: .x()");
    let error = parse(".x 1").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: .x(1)");
    let error = parse(".x := 2").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: .x := 2");
    // The dot alone is a line that holds no action.
    let error = parse(".").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: ."
    );
    // The dot in the place of an operand names the rest of the line.
    let error = parse("x := 1 + .").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: .");
    let error = parse("f(.)").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: .)");
}

#[test]
fn the_line_that_begins_with_an_operator_continues_the_one_before_it() {
    // Measured on the binary of v2.0.19: the line that begins
    // with an operator continues the one before it, and the variable is
    // read before it is assigned.
    let (report, _desktop) = run("x := 1\n-x");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    // The assignment that the continuation makes is the one of the
    // operator: `x := 5 - (x := 2)` leaves x with 3.
    let (report, _desktop) = run("x := 5\n-x := 2\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
}

#[test]
fn a_loop_of_a_kind_without_its_parameter_is_refused_at_the_load() {
    // Measured on the binary of v2.0.19: the command of a
    // kind checks its parameters when the script loads, and the parameter
    // that is not there is named.
    let error = parse("Loop Read {\n  x := 1\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 required\n     Specifically: Loop Read "
    );
    let error = parse("Loop Parse {\n  x := 1\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 required\n     Specifically: Loop Parse "
    );
    let error = parse("Loop Files {\n  x := 1\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 required\n     Specifically: Loop Files "
    );
    let error = parse("Loop Reg {\n  x := 1\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 required\n     Specifically: Loop Reg "
    );
    // The name of the kind is the one that the script wrote.
    let error = parse("Loop read {\n  x := 1\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 required\n     Specifically: Loop read "
    );
}

#[test]
fn the_loop_of_a_kind_names_itself_when_it_is_not_there() {
    // Measured on the binary of v2.0.19: the list of the
    // parameters that is empty says so, and the statement that is not
    // complete names itself.
    let error = parse("Loop Read,").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"Loop Read\" requires at least 1 parameter.\n     Specifically: Loop Read,"
    );
    let error = parse("Loop Read, \"a\"").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Loop Read\"");
    let error = parse("Loop Parse, \"a\"").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Loop Parse\"");
    // The word that follows the `Loop` is the count of the loop when the
    // line ends there, and the loop of a count is named "Loop".
    let error = parse("Loop Read").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Loop\"");
    let error = parse("Loop Parse").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Loop\"");
    let error = parse("Loop Files").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Loop\"");
}

#[test]
fn the_loop_of_a_kind_takes_the_parameters_that_it_takes() {
    // Measured on the binary of v2.0.19: `Loop Read`,
    // `Loop Files` and `Loop Reg` take two parameters, and `Loop Parse`
    // takes three. The one that is written too many is named with the
    // first of them.
    let error = parse("Loop Read, \"a\", \"b\", \"c\" {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"Loop Read\" accepts at most 2 parameters.\n     Specifically: Loop Read, \"a\""
    );
    let error = parse("Loop Parse, \"a\", \"b\", \"c\", \"d\" {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"Loop Parse\" accepts at most 3 parameters.\n     Specifically: Loop Parse, \"a\""
    );
    let error = parse("Loop Files, \"a\", \"b\", \"c\" {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"Loop Files\" accepts at most 2 parameters.\n     Specifically: Loop Files, \"a\""
    );
    let error = parse("Loop Reg, \"a\", \"b\", \"c\" {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"Loop Reg\" accepts at most 2 parameters.\n     Specifically: Loop Reg, \"a\""
    );
}

#[test]
fn the_count_of_the_loop_is_not_a_name_of_a_kind() {
    // Measured on the binary of v2.0.19: a comma after the
    // count says that the type of the loop is not a valid one.
    let error = parse("Loop 5, 6 {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid loop type.\n     Specifically: Loop 5, 6 {"
    );
    let error = parse("Loop Foo, 5 {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid loop type.\n     Specifically: Loop Foo, 5 {"
    );
    // The comma of a call is not there.
    let error = parse("Loop,").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: Loop,"
    );
}

#[test]
fn a_loop_without_a_count_goes_on_until_a_break() {
    // Measured on the binary of v2.0.19: the loop without
    // a count goes on until a break.
    let (report, _desktop) =
        run("i := 0\nLoop {\n  i := i + 1\n  If i = 3 {\n    Break\n  }\n}\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
}

#[test]
fn a_loop_that_runs_away_is_stopped_by_the_guard_rail() {
    // The loop of v2 has no bound of its own, and the tree has one: the
    // count of the statements.
    let (report, _desktop) = run("Loop {\n}");
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_deref()
            .unwrap_or("")
            .contains("ran more than"),
        "{:?}",
        report.error
    );
    assert_eq!(report.error_line, Some(1));
}

// -- the `until` of the loop of v2 -------------------------------------------
//
// Measured on the binary of v2.0.19, with the probes under
// `egm-review/keysharp-audit/wp1/`: the `until` follows the body of the
// loop -- on the line of the closing brace or on the line that comes next,
// with blank lines and comments between them -- and the condition is read
// after every turn of the body. The loop ends when the condition is true,
// and the count of the loop is the other end of it.

#[test]
fn the_until_of_the_loop_ends_it_after_the_body() {
    // `accept_basic.ahk` A1: the loop without a count ends on the third
    // turn.
    let (report, _desktop) = run("i := 0\nLoop {\n  i += 1\n} Until i >= 3\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
    // A3: the word does not know its case.
    let (report, _desktop) = run("i := 0\nLoop {\n  i += 1\n} UNTIL i >= 3\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
    // A7: the space between the closing brace and the word is not needed.
    let (report, _desktop) = run("i := 0\nLoop {\n  i += 1\n}Until i >= 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_until_of_the_loop_is_a_condition_of_v2() {
    // A4: the `=` of v2 is a comparison and not an assignment.
    let (report, _desktop) = run("i := 0\nLoop {\n  i += 1\n} until i = 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    // A5: the condition is a call of a function of the script.
    let (report, _desktop) =
        run("f() {\n  return true\n}\ni := 0\nLoop {\n  i += 1\n} until f()\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    // A6: the condition reads A_Index.
    let (report, _desktop) = run("i := 0\nLoop {\n  i += 1\n} until A_Index >= 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    // A14 and A15: the condition is an expression of two operands, and the
    // function of the script may be one of them.
    let (report, _desktop) = run("i := 0\nLoop {\n  i += 1\n} until (i >= 2 and i < 10)\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    let (report, _desktop) =
        run("f() {\n  return true\n}\ni := 0\nLoop {\n  i += 1\n} until (i > 5 or f())\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    // P7: the condition may write a variable.
    let (report, _desktop) =
        run("x := 0\ny := 0\nLoop {\n  x += 1\n} until (y := x) >= 2\nMsgBox y");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_count_of_the_loop_is_the_other_end_of_the_until() {
    // A2 and A9: the until ends the loop before the count does.
    let (report, _desktop) = run("i := 0\nLoop 10 {\n  i += 1\n} Until i > 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
    // A9b: the count ends the loop before the until does.
    let (report, _desktop) = run("i := 0\nLoop 2 {\n  i += 1\n} Until i > 5\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_until_of_the_loop_may_be_on_the_line_after_the_closing_brace() {
    // `accept_nextline.ahk` B1: the word on the line after the brace.
    let (report, _desktop) = run("i := 0\nLoop 3\n{\n  i += 1\n}\nUntil i >= 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    // B2: a blank line between them.
    let (report, _desktop) = run("i := 0\nLoop 3\n{\n  i += 1\n}\n\nUntil i >= 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    // B3: a comment on the line of the closing brace.
    let (report, _desktop) =
        run("i := 0\nLoop 3\n{\n  i += 1\n} ; the body is done\nUntil i >= 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    // B4: a comment after the condition.
    let (report, _desktop) =
        run("i := 0\nLoop 3\n{\n  i += 1\n}\nUntil i >= 2 ; the condition\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    // B5 and N2: the content of the block on the line of the brace that
    // opens it, and the until on the line of the closing brace.
    let (report, _desktop) = run("i := 0\nLoop 3\n{ i += 1\n} Until i >= 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_until_of_the_loop_follows_a_body_that_has_no_braces() {
    // F1 and F2: the body is one statement on the line after the loop.
    let (report, _desktop) = run("i := 0\nLoop 10\n  i += 1\nUntil i > 2\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
    let (report, _desktop) = run("i := 0\nLoop 10\n  i += 2\nUntil i >= 4\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4"]);
}

#[test]
fn the_until_of_the_loop_is_read_after_a_turn_that_used_continue() {
    // A10: the count of the loop and the turn that continued, and the
    // condition that is read after it. The loop without a count is the
    // same rule in v2 (A11 answers 2), and the runtime does not read the
    // until after a `continue` there yet.
    let (report, _desktop) = run(
        "i := 0\nLoop 10 {\n  i += 1\n  if (i = 2) {\n    continue\n  }\n} Until i = 2\nMsgBox i",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn a_break_leaves_the_loop_before_the_until_is_read() {
    // A13: the `break` leaves the loop, and the condition is not read.
    let (report, _desktop) =
        run("x := 0\ni := 0\nLoop {\n  i += 1\n  break\n} Until (x := 1)\nMsgBox i \"|\" x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|0"]);
}

#[test]
fn a_loop_of_zero_turns_does_not_read_the_until() {
    // A12: the loop whose count is zero never reads the condition.
    let (report, _desktop) = run("x := 0\nLoop 0 {\n} Until (x := 1)\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn the_until_of_the_loop_binds_the_loop_that_it_follows() {
    // E1: the until of the inner loop is the one read there, and the
    // until of the outer loop is read after each turn of the outer body.
    let (report, _desktop) = run(
        "outer := 0\ninner := 0\nLoop 3 {\n  Loop 2 {\n    inner += 1\n  } Until true\n  outer += 1\n} Until outer >= 2\nMsgBox outer \"|\" inner",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2|2"]);
    // E2: the outer loop has no until, and it counts its turns.
    let (report, _desktop) = run(
        "outer := 0\ninner := 0\nLoop 3 {\n  Loop 2 {\n    inner += 1\n  } Until true\n  outer += 1\n}\nMsgBox outer \"|\" inner",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3|3"]);
}

#[test]
fn the_until_of_the_loop_needs_a_condition_and_names_the_word_as_written() {
    // Measured on the binary of v2.0.19: the word with no
    // condition is refused with this message, and the text that it names
    // is the word as the script wrote it.
    let error = parse("Loop 1\n{\n} Until").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"Until\" requires at least 1 parameter.\n     Specifically: Until"
    );
    assert_eq!(error.line, 3);
    let error = parse("Loop 1\n{\n} until").expect_err("does not parse");
    assert_eq!(
        error.message,
        "\"Until\" requires at least 1 parameter.\n     Specifically: until"
    );
}

#[test]
fn the_until_of_the_while_is_not_a_condition_of_the_loop() {
    // Measured on the binary of v2.0.19: the `while` refuses
    // the word with "Unexpected \"Until\"", and the line that it names is
    // the line of the word. The `for` takes it, and the node of the `for`
    // of this tree has no field for it yet.
    let error =
        parse("i := 0\nWhile i < 5 {\n  i += 1\n}\nUntil i >= 3").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Until\"");
    assert_eq!(error.line, 5);
}

#[test]
fn only_the_access_the_mark_follows_is_lenient() {
    // Measured on the test suite of KeySharp (the corpus script
    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the mark of the
    // chain tolerates the one access it follows -- `holder.Prop?.Inner` is the
    // absent value -- and the access that comes before it is read the ordinary
    // way: `holder.Missing.Inner?.Value` is the `PropertyError` of the access
    // before the mark.
    let (report, _desktop) = run_in(
        concat!(
            "class Holder {\n",
            "    Prop => unset\n",
            "}\n",
            "h := Holder()\n",
            "v := h.Prop?.Inner\n",
            "MsgBox \"a\" IsSet(v)\n",
            "try {\n",
            "    v := h.Missing.Inner?.Value\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"b\" Type(e)\n",
            "}\n",
            "w := (h.Prop?)[1]\n",
            "MsgBox \"c\" IsSet(w)\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a0", "bPropertyError", "c0"]);
}

#[test]
fn a_member_that_is_not_there_is_asked_by_isset_but_its_holder_is_read() {
    // Measured on the test suite of KeySharp (the corpus script
    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: `IsSet` of a member
    // that is not there answers zero -- `holder.Present.Missing` has no value --
    // and the expression that holds the member is read: the failure of
    // `holder.Missing` is the failure of the question.
    let (report, _desktop) = run_in(
        concat!(
            "class Holder {\n",
            "    Present => { Inner: 9 }\n",
            "}\n",
            "h := Holder()\n",
            "MsgBox \"a\" IsSet(h.Present.Missing)\n",
            "try {\n",
            "    IsSet(h.Missing.Inner)\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"b\" Type(e)\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a0", "bPropertyError"]);
}

#[test]
fn the_absent_value_of_an_operand_is_the_absent_value_of_the_operation() {
    // Measured on the test suite of KeySharp (the corpus script
    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: an operator that
    // has the absent value for an operand answers the absent value, and the
    // other operand is not read -- `missing?.value + Bump2()` does not call
    // `Bump2()`; the unary operation and the question of the ternary are the
    // same. The assignment through the chain that has no value is skipped, the
    // value expression included.
    let (report, _desktop) = run_in(
        concat!(
            "sideEffects := 0\n",
            "Bump2() {\n",
            "    global sideEffects\n",
            "    return ++sideEffects\n",
            "}\n",
            "missing := unset\n",
            "optVal := missing?.value + Bump2()\n",
            "MsgBox \"a\" IsSet(optVal) sideEffects\n",
            "optVal := -(missing?) + Bump2()\n",
            "MsgBox \"b\" IsSet(optVal) sideEffects\n",
            "optVal := (missing?) ? Bump2() : Bump2()\n",
            "MsgBox \"c\" IsSet(optVal) sideEffects\n",
            "present := { value: 5 }\n",
            "optVal := present?.value + Bump2()\n",
            "MsgBox \"d\" optVal sideEffects\n",
            "missing?.value := Bump2()\n",
            "MsgBox \"e\" sideEffects\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a00", "b00", "c00", "d61", "e1"]);
}

#[test]
fn the_absent_value_of_an_expression_is_asked_by_isset() {
    // Measured on the test suite of KeySharp (the corpus script
    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: `IsSet` of an
    // expression asks whether the expression has a value, and the name is still
    // asked for its variable.
    let (report, _desktop) = run_in(
        concat!(
            "F(a?) {\n",
            "    return a\n",
            "}\n",
            "MsgBox \"a\" IsSet(F())\n",
            "MsgBox \"b\" IsSet(F(1))\n",
            "x := 5\n",
            "MsgBox \"c\" IsSet(x)\n",
            "y := unset\n",
            "MsgBox \"d\" IsSet(y)\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a0", "b1", "c1", "d0"]);
}

#[test]
fn a_property_may_take_the_parameters_of_its_access() {
    // Measured on the test suite of KeySharp (the corpus script
    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the property that
    // takes parameters -- `Items[Index] => unset`, `Pair[a, b] => ...` and the
    // accessor that has a setter -- is read and written with them, and the
    // brackets after the name of a property that has none are the item of the
    // value of the property.
    let (report, _desktop) = run_in(
        concat!(
            "class OptHolder\n",
            "{\n",
            "    Stored := 0\n",
            "    Items[Index] => unset\n",
            "    Writable[Index]\n",
            "    {\n",
            "        get\n",
            "        {\n",
            "            return this.Stored\n",
            "        }\n",
            "        set => this.Stored := Value\n",
            "    }\n",
            "    Pair[a, b] => a . \"|\" . b\n",
            "}\n",
            "o := OptHolder()\n",
            "v := o.Items[1]\n",
            "MsgBox \"a\" IsSet(v)\n",
            "o.Writable[1] := 7\n",
            "MsgBox \"b\" o.Stored \" \" o.Writable[2]\n",
            "MsgBox \"c\" o.Pair[1, 2]\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a0", "b7 7", "c1|2"]);
}

#[test]
fn a_property_of_the_v2_1_may_hold_the_absent_value() {
    // Measured on the binary of v2.1-alpha.39: the object literal leaves a
    // property whose value is the keyword `unset` out of the object, so the
    // count of its own properties is nought and the read of the name is the
    // absent value. The chain of the v2.1 that follows it is the absent
    // value as well.
    let (report, _desktop) = run_in(
        concat!(
            "o := { prop: unset }\n",
            "MsgBox \"a\" ObjOwnPropCount(o) \" \" IsSet(o.prop)\n",
            "v := o?.prop?.inner\n",
            "MsgBox \"b\" IsSet(v)\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a0 0", "b0"]);
}

#[test]
fn the_maybe_of_a_dynamic_name_is_skipped_when_the_name_has_no_value() {
    // Measured on the test suite of KeySharp (the corpus script
    // `assign-unset.ahk`) and on the notes of v2.1-alpha: the `?` before the
    // percent that closes a name the script builds marks the name as one that
    // may be absent. The member is not read and the parameters of the call and
    // of the item are not evaluated when the name has no value, and the name
    // that has one is read the way it was.
    let (report, _desktop) = run_in(
        concat!(
            "named := {X: 1, __Item: 9}\n",
            "missingName := unset\n",
            "evaluated := false\n",
            "MsgBox \"a\" (named.%missingName?% ?? \"none\")\n",
            "MsgBox \"b\" (named.%missingName?%(evaluated := true) ?? \"none\")\n",
            "MsgBox \"c\" (named.%missingName?%[evaluated := true] ?? \"none\")\n",
            "MsgBox \"d\" evaluated\n",
            "MsgBox \"e\" (%missingName?% ?? \"none\")\n",
            "presentName := \"X\"\n",
            "MsgBox \"f\" (named.%presentName?% ?? \"none\")\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["anone", "bnone", "cnone", "d0", "enone", "f1"]
    );
}

#[test]
fn a_dynamic_name_with_a_maybe_short_circuits_the_access_in_the_v2_1() {
    // alpha.34, commit 68436f50: `a.%b?% ?? c` no longer invokes the default
    // property with a name that could not be built. It short-circuits the
    // access the same way `%r?% ?? c` does, so `__Get` is not called at all.
    let script = concat!(
        "called := 0\n",
        "class Box {\n",
        "    __Get(name, params) {\n",
        "        global called\n",
        "        called += 1\n",
        "        return 42\n",
        "    }\n",
        "}\n",
        "o := Box()\n",
        "b := unset\n",
        "MsgBox (o.%b?% ?? 'default') '|' called\n",
    );
    let (report, _) = run_in(script, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["default|0"]);

    // The absent value is the answer even without a `??`: the read does not
    // fail and the default property is still not asked.
    let (report, _) = run_in(
        concat!(
            "called := 0\n",
            "class Box {\n",
            "    __Get(name, params) {\n",
            "        global called\n",
            "        called += 1\n",
            "        return 42\n",
            "    }\n",
            "}\n",
            "o := Box()\n",
            "b := unset\n",
            "r := o.%b?%\n",
            "MsgBox IsSet(r) '|' called\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0|0"]);

    // A name that has a value reaches the property as before.
    let (report, _) = run_in(
        "o := {X: 42}\nb := 'X'\nMsgBox (o.%b?% ?? 'default')\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42"]);

    // The v2 has neither `??` nor the mark on a built name.
    let error = ahk::parse_with(script, ahk::dialect::v2()).expect_err("the v2 refuses the syntax");
    assert!(!error.message.is_empty());
}

#[test]
fn the_comparison_with_the_absent_value_asks_whether_the_other_side_has_one() {
    // Measured on the binary of v2.1-alpha.39: the keyword `unset` is not
    // an operand of a comparison -- the load refuses `x = unset`,
    // `unset = x`, `x != unset` and `x is unset` with the words of the side
    // the keyword is on, and a literal on the left is refused the same way.
    // A name that has no value is a failure when it is read, so no
    // comparison reaches the absent value in this alpha.
    for (script, side) in [
        ("x := 123\nMsgBox (x = unset)\n", "right"),
        ("x := 123\nMsgBox (unset = x)\n", "left"),
        ("x := 123\nMsgBox (x != unset)\n", "right"),
        ("x := 123\nMsgBox (unset != x)\n", "left"),
        ("x := 123\nMsgBox (x is unset)\n", "right"),
        ("x := 123\nMsgBox (unset is x)\n", "left"),
        ("MsgBox (1 = unset)\n", "right"),
    ] {
        let error = ahk::parse_with(script, ahk::dialect::v2_1())
            .expect_err("the keyword is not an operand of a comparison");
        assert_eq!(
            error.message,
            format!("This operator's {side} operand must not be unset."),
            "{script}"
        );
    }
}

#[test]
fn the_chain_of_the_v2_1_is_skipped_when_the_value_is_absent() {
    // Measured on the binary of v2.1-alpha.39: the `?` that is glued to the
    // `.` asks whether the left side has a value. The chain is the absent
    // value when it has none, the steps after it are not read, a write
    // through it is not written, and a step whose left side has a value
    // answers it. The chain is written in an assignment here: the argument
    // of a call takes only a chain that ends in `??`, and a mark before a
    // call or before an item is refused at the load.
    let (report, _desktop) = run_in(
        concat!(
            "called := 0\n",
            "class Box {\n",
            "    __Get(name, params) {\n",
            "        global called\n",
            "        called += 1\n",
            "        return {b: 2}\n",
            "    }\n",
            "}\n",
            "o := Box()\n",
            "v := o?.a?.b\n",
            "MsgBox \"a\" v \"|\" called\n",
            "x := unset\n",
            "v := x?.a?.b\n",
            "MsgBox \"b\" IsSet(v) \"|\" called\n",
            "h := {w: {i: 1}}\n",
            "h?.w.i := 7\n",
            "MsgBox \"c\" h.w.i\n",
            "y := unset\n",
            "y?.w.i := 9\n",
            "MsgBox \"d\" \"written\"\n",
            "F() {\n",
            "    return {z: 5}\n",
            "}\n",
            "v := F()?.z\n",
            "MsgBox \"e\" v\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["a2|1", "b0|1", "c7", "dwritten", "e5"]
    );

    // Measured on the binary of v2.1-alpha.39, and not carried: the
    // argument of a call takes only a chain that ends in `??` (`Unset
    // parameter requires a final "?" or "??"`), a mark before an item is
    // `Unexpected "?"`, and a mark before a call is a `Syntax error.` --
    // the tree reads all three.
}

#[test]
fn the_setter_of_a_descriptor_writes_the_object_it_holds() {
    // Measured on the test suite of KeySharp (the corpus script
    // `class-ownprops.ahk`): the write of a property that is a
    // descriptor calls its setter, and the setter writes the same object. The
    // write kept the `Ref` of the object alive and panicked with "RefCell
    // already borrowed".
    let (report, _desktop) = run(concat!(
        "class C {\n",
        "    a := 0\n",
        "}\n",
        "o := C()\n",
        "o.DefineProp(\"a\", {get: (this) => 123, set: (this, v) => this.b := v})\n",
        "o.a := 100\n",
        "MsgBox o.a \" \" o.b\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["123 100"]);
}

#[test]
fn the_mechanisms_of_the_v2_1_ask_about_the_absent_value() {
    // Measured on the binary of v2.1-alpha.39: `??` takes the value of a
    // name, of a property or of a call on its left and answers the right
    // side when the left has no value; `??=` writes the value only when
    // the name has none. The keyword `unset` is not an operand of `is`, and
    // `??` does not take a literal or an arithmetic group on its left.
    let (report, _desktop) = run_in(
        concat!(
            "x := 5\n",
            "MsgBox \"a\" (x ?? 2)\n",
            "y := unset\n",
            "MsgBox \"b\" (y ?? 2)\n",
            "F(a?) {\n",
            "    return IsSet(a)\n",
            "}\n",
            "MsgBox \"c\" F() \"|\" F(7)\n",
            "G() {\n",
            "    return 7\n",
            "}\n",
            "MsgBox \"d\" (G() ?? \"none\")\n",
            "z := unset\n",
            "z ??= 5\n",
            "MsgBox \"e\" z\n",
            "z ??= 7\n",
            "MsgBox \"f\" z\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["a5", "b2", "c0|1", "d7", "e5", "f5"]
    );

    // The keyword is not an operand of `is` or of `=`.
    for script in ["x := 5\nMsgBox (x is unset)\n", "x := 5\nMsgBox (x = unset)\n"] {
        assert!(
            ahk::parse_with(script, ahk::dialect::v2_1()).is_err(),
            "{script}"
        );
    }

    // Measured on the binary of v2.1-alpha.39, and not carried: `??` takes
    // a maybe expression on its left only -- a literal and an arithmetic
    // group are `Unexpected "?"` there, and the tree reads them.
}

#[test]
fn a_static_without_a_value_shadows_the_global_of_the_same_name() {
    // Measured on the binary of v2.0.19: the `static z` of a
    // function has no value, and the read of it fails with the local variable
    // that has not been assigned a value; it does not read the global `z`.
    let (report, _desktop) = run(concat!(
        "z := 3\n",
        "F() {\n",
        "    static z\n",
        "    MsgBox z\n",
        "}\n",
        "F()\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This local variable has not been assigned a value.")
    );
}

#[test]
fn the_until_of_a_while_is_the_mechanism_of_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: a `while` carries no
    // `Until` -- the word that follows the body of the loop is refused at
    // the load, the way an unexpected word is.
    let error = ahk::parse_with(
        "x := 1\nwhile true\n{\n    x++\n}\nUntil (A_Index == 5)\nMsgBox x",
        ahk::dialect::v2_1(),
    )
    .expect_err("the v2.1 refuses the Until of a while");
    assert_eq!(error.message, "Unexpected \"Until\"");
}

#[test]
fn the_until_is_read_after_a_turn_that_continue_cut_short() {
    // Measured on the binary of v2.0.19: the `Until` is read
    // after the turn that `Continue` cut short as well, and the loop ends with
    // the variable at three. The v2.0.19 carries the `Until` of a `Loop`, and
    // the tree did not read it on that turn: the loop ran forever.
    let (report, _desktop) =
        run("z := 0\nLoop\n{\n    z++\n    continue\n}\nUntil z = 3\nMsgBox z");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
}

#[test]
fn the_word_until_is_reserved_in_v2_and_not_in_a_property() {
    // Measured on the binary of v2.0.19: the word is not the
    // name of a variable, and it is the name of a property.
    let error = parse("until := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "The following reserved word must not be used as a variable name:\n\"until\""
    );
    let (report, _desktop) = run("o := {until: 5}\nMsgBox o.until");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5"]);
}

#[test]
fn the_until_of_the_loop_of_a_kind_is_parsed() {
    // Measured on the binary of v2.0.19: the loops of a kind
    // take the until as well -- `Loop Parse "a,b,c", "," { } Until i >= 2`
    // ends on the second field. The parser attaches it; the runtime does
    // not read it for the kinds yet.
    assert!(parse("Loop Parse \"a,b,c\", \",\" {\n  i += 1\n} Until i >= 2").is_ok());
    assert!(parse("Loop Files \"*.txt\" {\n} Until true").is_ok());
}

#[test]
fn the_until_of_the_v1_is_still_the_statement_after_the_loop() {
    // Measured on the binary of AutoHotkey v1.1.37.02: the
    // `until` of the v1 is the condition of the loop, and the v1 reads it
    // from the statement after the body. The v2 change does not touch it.
    let (report, _desktop) = run_in(
        "i := 0\nLoop 3 {\ni := i + 1\n}\nUntil i == 2\nFileAppend, [%i%], *",
        ahk::dialect::v1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[2]".to_string()]);
    // The `until` that no loop takes is still refused when the load is
    // over.
    let error = ahk::parse_with("Until 1", ahk::dialect::v1()).expect_err("does not parse");
    assert_eq!(error.message, "UNTIL with no matching LOOP");
}

#[test]
fn the_fields_of_the_loop_that_parses_are_the_characters_of_the_text() {
    // Measured on the binary of v2.0.19: the delimiters
    // that are not there make every character of the text a field of its
    // own, and the spaces are fields too.
    let (report, desktop) = run("Loop Parse \"a b\" {\n  Send \"%A_LoopField%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["a", " ", "b"]);
    // The characters that are not wanted at the ends of a field are taken
    // away from them.
    let (report, desktop) =
        run("Loop Parse \" a , b \", \",\", \" \" {\n  Send \"%A_LoopField%\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["a", "b"]);
}

#[test]
fn the_variables_of_the_loops_are_there_before_the_first_loop() {
    // Measured on the binary of v2.0.19: the index is zero
    // and the others are empty.
    let (report, _desktop) = run("MsgBox \"[\" A_Index \"]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[0]"]);
    let (report, _desktop) = run("MsgBox \"[\" A_LoopField \"]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
    let (report, _desktop) = run("MsgBox \"[\" A_LoopReadLine \"]\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[]"]);
}

#[test]
fn the_capacity_of_a_string_that_has_no_value_is_the_one_that_was_asked_for() {
    // Measured on the binary of v2.0.19: a variable that
    // has no value is a text that is empty, and the capacity of it is
    // the one that was asked for.
    let (report, _desktop) = run("MsgBox VarSetStrCapacity(&x, 100)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["100"]);
    // Measured on the binary of v2.0.19: the capacity of a
    // text is the size class AHK keeps for it, and the "hello" of five
    // characters is of the class of seven. The tree keeps the class as
    // well since the block of the string memory.
    let (report, _desktop) = run("x := \"hello\"\nMsgBox VarSetStrCapacity(&x)");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);
}

#[test]
fn an_object_is_not_written_as_a_text() {
    // Measured on the binary of v2.0.19: v2 reads the
    // property "Ptr" of the value that it writes, and an object has
    // none.
    let (report, _desktop) = run("FileAppend Map(), \"*\"");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Map\" has no property named \"Ptr\".")
    );
    let (report, _desktop) = run("FileAppend [1, 2], \"*\"");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Array\" has no property named \"Ptr\".")
    );
}

#[test]
fn a_class_is_a_class_of_its_own_kind_and_a_prototype_is_of_its_own() {
    // Measured on the binary of v2.0.19: the refusal of
    // v2 names the class "Class" and the prototype "Prototype".
    let (report, _desktop) = run("FileAppend Gui, \"*\"");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Class\" has no property named \"Ptr\".")
    );
    let (report, _desktop) = run("FileAppend Gui.Prototype, \"*\"");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Prototype\" has no property named \"Ptr\".")
    );
    // The parameter of a built-in names the kind of the value that
    // arrived the same way.
    let (report, _desktop) = run("MsgBox Gui");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #1 of MsgBox requires a String, but received a Class.")
    );
}

#[test]
fn the_stack_of_an_error_names_the_frames_of_the_call() {
    // Measured on the binary of v2.0.19: every frame is a
    // line of its own -- the file, the line, the name of the frame and
    // the source of the line -- and the last line names the section that
    // starts the script. The script of the runner has no file of its own,
    // and the file of every frame is empty.
    let (report, _desktop) = run(
        "f() {\n  Throw Error(\"boom\")\n}\ntry {\n  f()\n} catch Any as err {\n  MsgBox err.Stack\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![" (2) : [f] Throw Error(\"boom\")\n (5) : [] f()\n> Auto-execute"]
    );
}

#[test]
fn the_stack_of_an_error_of_the_section_that_starts_the_script() {
    // The section that starts the script is the last frame of the stack,
    // and it has no name.
    let (report, _desktop) =
        run("try {\n  Throw Error(\"boom\")\n} catch Any as err {\n  MsgBox err.Stack\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![" (2) : [] Throw Error(\"boom\")\n> Auto-execute"]
    );
}

#[test]
fn the_stack_of_a_failure_of_the_run_names_the_line_that_failed() {
    // A failure that the script did not throw has a stack too.
    let (report, _desktop) =
        run("try {\n  x := 1 / 0\n} catch Any as err {\n  MsgBox err.Stack\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec![" (2) : [] x := 1 / 0\n> Auto-execute"]);
}

#[test]
fn the_stack_names_every_frame_of_the_call() {
    // The frames come from the inside out, and the name of a method is
    // the one that v2 gives it.
    let (report, _desktop) = run(
        "g() {\n  f()\n}\nf() {\n  h()\n}\nh() {\n  Throw Error(\"boom\")\n}\ntry {\n  g()\n} catch Any as err {\n  MsgBox err.Stack\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            " (8) : [h] Throw Error(\"boom\")\n (5) : [f] h()\n (2) : [g] f()\n (11) : [] g()\n> Auto-execute"
        ]
    );
}

#[test]
fn the_member_of_the_answer_of_a_call_is_read_in_a_statement() {
    // Measured on the binary of v2.0.19: the answer of a call
    // is a value, and the member of it is read the way the member of any
    // other value is. The statement reads it and leaves the value behind.
    let (report, _desktop) = run("Map().Count");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn the_method_of_the_answer_of_a_call_is_called_in_a_statement() {
    // Measured on the binary of v2.0.19: the method of the
    // answer of a call is called when the statement is the call of it.
    let (report, _desktop) = run(r#"Map().HasOwnProp("a")"#);
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn the_write_to_a_member_of_a_call_is_refused_when_the_property_is_read_only() {
    // Measured on the binary of v2.0.19: the write of a
    // property that may not be written is refused at the run, with
    // "Property is read-only.", the name of the property in the Extra, and
    // nothing in the What.
    let (report, _desktop) = run(r#"try {
    Map().Count := 1
} catch Any as e {
    MsgBox e.Message " | " e.What " | " e.Extra
}"#);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Property is read-only. |  | Count"]);
}

#[test]
fn the_call_itself_may_not_be_written() {
    // Measured on the binary of v2.0.19: the answer of a call
    // is not a value that may be written, and the refusal is at the load,
    // with the operator and the value named.
    let error = parse("Map() := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Invalid assignment.\n     Specifically: := 1"
    );
    let error = parse("Map()++").expect_err("does not parse");
    assert_eq!(error.message, "Invalid assignment.\n     Specifically: ++");
}

#[test]
fn the_item_of_the_answer_of_a_call_may_be_written() {
    // Measured on the binary of v2.0.19: the item of the
    // answer of a call is an item, and it may be written.
    let (report, _desktop) = run(r#"Map()["a"] := 1"#);
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn the_property_of_the_answer_of_a_constructor_may_be_written() {
    // Measured on the binary of v2.0.19: the property of the
    // answer of a constructor is a property of the instance, and it may be
    // written.
    let (report, _desktop) = run("class T {\n    P := 3\n}\nT().P := 1");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn the_hash_that_is_not_a_directive_is_an_illegal_character() {
    // Measured on the binary of v2.0.19: the hash is a
    // directive only at the start of a line, and anywhere else it is an
    // illegal character in an expression. The text that is named is the
    // expression, and the command of v2 carries the parenthesis that closes
    // it.
    let error = parse("x := 1 #y").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Illegal character in expression.\n     Specifically: #y"
    );
    let error = parse("MsgBox #y").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Illegal character in expression.\n     Specifically: #y)"
    );
}

#[test]
fn the_hash_that_follows_a_name_is_a_line_that_holds_no_action() {
    // Measured on the binary of v2.0.19: the hash that
    // follows a name is a part of it, and the line that holds it holds no
    // action.
    let error = parse("x#y").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: x#y"
    );
    let error = parse("x#y := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: x#y := 1"
    );
}

#[test]
fn the_directive_that_is_not_known_is_a_line_that_holds_no_action() {
    // Measured on the binary of v2.0.19: a name that the v2
    // does not know is not a directive at all, and the refusal is at the
    // load.
    let error = parse("#Foo").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: #Foo"
    );
    let error = parse("#Foo Bar").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: #Foo Bar"
    );
}

#[test]
fn the_double_deref_reads_the_variable_that_the_name_spells() {
    // Measured on the binary of v2.0.19: the double deref of
    // v2 is a name that the script builds -- the value of the expression is
    // the name of the variable whose value is the answer.
    let (report, _) = run("b := 42\nx := \"b\"\nMsgBox %x%");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42"]);
}

#[test]
fn the_dynamic_name_reads_the_variable_whose_name_is_built() {
    // Measured on the binary of v2.0.19: the pieces of the
    // name are the text that is written and the values of the expressions,
    // and the space between two of them is what tells that the name is
    // over.
    let (report, _) = run("MyArray1 := \"A\"\ni := 1\nMsgBox MyArray%i%");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["A"]);
}

#[test]
fn the_dynamic_name_may_be_written() {
    // Measured on the binary of v2.0.19: the name that the
    // script builds may be written to, and the variable that it names is
    // the one that changes.
    let (report, _) = run("MyArray1 := \"A\"\ni := 1\nMyArray%i% := \"B\"\nMsgBox MyArray1");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["B"]);
}

#[test]
fn the_double_deref_may_be_written() {
    // Measured on the binary of v2.0.19: the name that the
    // script builds may be written to.
    let (report, _) = run("b := 1\nx := \"b\"\n%x% := 7\nMsgBox b");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);
}

#[test]
fn the_name_that_is_not_a_variable_fails_with_its_name() {
    // Measured on the binary of v2.0.19: the name of a
    // dynamic variable reference is the name of a variable, and the one
    // that is not there fails with "Variable not found." and the name in
    // the `Extra`.
    let (report, _) = run(
        "try {\n    x := \"nope\"\n    MsgBox %x%\n} catch as e {\n    MsgBox e.Message\n    MsgBox e.Extra\n    MsgBox e.__Class\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Variable not found.", "nope", "Error"]);
}

#[test]
fn the_name_of_a_dynamic_reference_is_not_a_path() {
    // Measured on the binary of v2.0.19: the name of a
    // dynamic variable reference is a name, and not a path of names:
    // `%m.a%` is the variable `m.a`, and it is not there.
    let (report, _) = run(
        "try {\n    m := Map()\n    x := \"m.a\"\n    MsgBox %x%\n} catch as e {\n    MsgBox e.Message\n    MsgBox e.Extra\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Variable not found.", "m.a"]);
}

#[test]
fn the_dynamic_member_reads_the_property_that_the_name_spells() {
    // Measured on the binary of v2.0.19: the name of a
    // member may be built by the script: `m.%x%` is the member whose name
    // is the value of `x`.
    let (report, _) = run("m := {a: 1}\nx := \"a\"\nMsgBox m.%x%");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_dynamic_member_may_be_written() {
    // Measured on the binary of v2.0.19: the member whose
    // name the script builds may be written to.
    let (report, _) = run("m := {a: 1}\nx := \"a\"\nm.%x% := 7\nMsgBox m.a");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);
}

#[test]
fn the_dynamic_method_is_called_by_its_name() {
    // Measured on the binary of v2.0.19: `m.%x%()` is the
    // method whose name is the value of `x`, and the one that is not there
    // fails with the name of it.
    let (report, _) = run(
        "try {\n    m := {a: 1}\n    x := \"a\"\n    m.%x%()\n} catch as e {\n    MsgBox e.Message\n    MsgBox e.__Class\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "This value of type \"Object\" has no method named \"a\".",
            "MethodError"
        ]
    );
}

#[test]
fn the_dynamic_write_of_a_global_from_a_function_wants_a_global_declaration() {
    // Measured on the binary of v2.0.19: a function that
    // writes a name of the script says that it wants a global declaration,
    // and the failure is of the class `Error`.
    let (report, _) = run(
        "b := 1\ntry {\n    Write()\n} catch as e {\n    MsgBox e.Message\n    MsgBox e.Extra\n    MsgBox e.__Class\n}\n\nWrite() {\n    x := \"b\"\n    %x% := 7\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "This dynamic assignment requires a \"global\" declaration.",
            "b",
            "Error"
        ]
    );
}

#[test]
fn the_double_deref_that_does_not_close_is_refused_at_the_load() {
    // Measured on the binary of v2.0.19: the name that does
    // not close is refused at the load, and the text that is named is the
    // rest of the line, from the name.
    let error = parse("x := %a").expect_err("does not parse");
    assert_eq!(error.message, "Missing ending \"%\"\n     Specifically: %a");
    let error = parse("x := a%b").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing ending \"%\"\n     Specifically: a%b"
    );
}

#[test]
fn the_percent_sign_that_is_inside_a_name_is_a_syntax_error() {
    // Measured on the binary of v2.0.19: the percent sign
    // that is inside a name that the script builds is not a value, and v2
    // says "Syntax error." and the rest of the line, from it.
    let error = parse("x := %%y%%").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: %y%%");
}

#[test]
fn the_double_deref_alone_is_a_statement() {
    // Measured on the binary of v2.0.19: a statement that
    // begins with a double deref is a name that the script builds, and the
    // value it leaves behind is not used.
    let (report, _) = run("b := 42\nx := \"b\"\n%x%");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.output.is_empty());
}

#[test]
fn the_dynamic_name_of_a_function_is_the_function() {
    // Measured on the binary of v2.0.19: the name of a
    // dynamic variable reference is looked up the way a name that is
    // written is looked up: a function of the script is a value too.
    let (report, _) = run("f() {\n    return 1\n}\nx := \"f\"\nMsgBox %x%.__Class");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Func"]);
}

#[test]
fn the_bracket_that_is_not_closed_is_the_failure() {
    // Measured on the binary of v2.0.19: the bracket that is
    // not closed is the failure, and not the operand that is not there
    // inside it: `x := f(1,` is a "Missing ")" and not a "Missing
    // operand.".
    let error = parse("x := f(1,").expect_err("does not parse");
    assert_eq!(error.message, "Missing \")\"\n     Specifically: x := f(1,");
    let error = parse("x := [").expect_err("does not parse");
    assert_eq!(error.message, "Missing \"]\"\n     Specifically: x := [");
    let error = parse("x := {").expect_err("does not parse");
    assert_eq!(error.message, "Missing \"}\"\n     Specifically: x := {");
    let error = parse("x := (1 +").expect_err("does not parse");
    assert_eq!(error.message, "Missing \")\"\n     Specifically: x := (1 +");
}

#[test]
fn the_brace_that_closes_the_block_is_named_before_the_bracket() {
    // Measured on the binary of v2.0.19: a brace that closes
    // a block is named before the bracket that is not closed, and the text
    // that is named is the statement and the line of the failure.
    let error = parse("try {\n    x := f(1\n} catch as err {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \")\" before \"}\"\n     Specifically: x := f(1 } catch as err {"
    );
}

#[test]
fn the_button_of_a_click_is_a_value_and_not_a_word() {
    // Measured on the binary of v2.0.19: `Click 10, 20,
    // right` reads the variable `right`. The v2 refuses the script at the
    // load when that variable has no value, and the tree refuses it at the
    // run.
    let (report, _desktop) = run("Click 10, 20, right");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
}

#[test]
fn the_button_of_a_click_may_be_the_value_of_a_variable() {
    // Measured on the binary of v2.0.19: the value of the
    // variable is the name of the button, and not the name of the
    // variable.
    let (report, desktop) = run("right := \"left\"\nClick 10, 20, right");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "10,20,left,1".to_string())]
    );
}

#[test]
fn the_name_of_a_property_of_an_object_may_be_built() {
    // Measured on the binary of v2.0.19: `{%name%: 1}` is
    // the property whose name is the value of `name`.
    let (report, _desktop) = run("name := \"a\"\nx := {%name%: 1}\nFileAppend x.a, \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1".to_string()]);
}

#[test]
fn a_brace_that_opens_an_argument_of_a_command_opens_an_object() {
    // Measured on the binary of v2.0.19: `Send {Enter}` is
    // refused at the load, because the brace opens the literal of an
    // object and the name of a property is not there.
    let error = parse("Send {Enter}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"propertyname:\" in object literal."
    );
}

#[test]
fn the_button_of_a_mouse_click_is_the_first_parameter() {
    // Measured on the binary of v2.0.19: the button of a
    // `MouseClick` is the first parameter, and it is a text that is not
    // spread. `MouseClick 10, 20` is refused, and the "10" is the button.
    let (report, _desktop) = run("MouseClick 10, 20");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #1 of MouseClick is invalid.")
    );
}

#[test]
fn the_button_of_a_mouse_click_that_is_not_one_is_refused() {
    // Measured on the binary of v2.0.19.
    let (report, _desktop) = run("MouseClick \"nonsense\"");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #1 of MouseClick is invalid.")
    );
}

#[test]
fn the_button_of_a_mouse_click_is_not_spread() {
    // Measured on the binary of v2.0.19: the words of the
    // button are not the words of a click.
    let (report, _desktop) = run("MouseClick \"R D\"");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #1 of MouseClick is invalid.")
    );
}

#[test]
fn the_value_of_the_button_that_failed_is_in_the_extra() {
    // Measured on the binary of v2.0.19: the value that
    // failed is in the `Extra`, with the space at the end of it cut.
    let (report, _desktop) =
        run("try {\n    MouseClick \"Left \"\n} catch as err {\n    MsgBox err.Extra\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Left".to_string()]);
}

#[test]
fn a_mouse_click_takes_the_place_and_the_count() {
    let (report, desktop) = run("MouseClick \"Right\", 10, 20, 3");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "10,20,right,3".to_string())]
    );
}

#[test]
fn a_mouse_click_with_no_button_is_the_left_one() {
    // Measured on the binary of v2.0.19: a button that is
    // not there is the left one.
    let (report, desktop) = run("MouseClick");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "0,0,left,1".to_string())]
    );
}

#[test]
fn the_wheel_of_a_mouse_click_is_carried() {
    // Measured on the binary of v2.0.33: the `MouseClick
    // "WheelUp"` answers and the wheel turns.
    let (report, desktop) = run("MouseClick \"WheelUp\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("wheel".to_string(), "wheelup,1".to_string())]
    );
}

#[test]
fn the_fourth_button_of_a_mouse_click_is_carried() {
    // Measured on the binary of v2.0.33: the `MouseClick
    // "X1"` answers and the fourth button is the one that is pressed.
    let (report, desktop) = run("MouseClick \"X1\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("click".to_string(), "0,0,x1,1".to_string())]
    );
}

#[test]
fn the_value_that_the_is_refuses_is_in_the_extra() {
    // Measured on the binary of v2.0.19: the value that
    // arrived goes in the `Extra` of the failure, and the `What` is empty.
    let (report, _desktop) =
        run("try {\n    x := 1 is 2\n} catch as err {\n    MsgBox err.Extra\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2".to_string()]);
}

#[test]
fn the_value_of_the_list_is_the_last_one() {
    // Measured on the binary of v2.0.19: the value of a
    // parenthesized list is the last of its items.
    let (report, _desktop) = run("x := (\"a\", \"b\")\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["b"]);
}

#[test]
fn every_item_of_the_list_runs() {
    // Measured on the binary of v2.0.19: every item of a
    // parenthesized list runs.
    let (report, _desktop) =
        run("i := 0\nf() {\n    global i\n    i := i + 1\n}\nx := (f(), f())\nMsgBox i");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_name_with_a_space_and_a_parenthesis_is_a_command() {
    // Measured on the binary of v2.0.19: the parenthesis
    // that is spaced is not the list of the arguments of a call, and the
    // group is one parameter of the command.
    let (report, _desktop) = run("One(a) {\n    MsgBox a\n}\nOne (\"a\", \"b\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["b"]);
}

#[test]
fn the_command_with_a_group_and_a_text_has_two_parameters() {
    // Measured on the binary of v2.0.19: the parameters of
    // a command are the expressions that the commas separate.
    let (report, _desktop) = run("Two(a, b) {\n    MsgBox a\n    MsgBox b\n}\nTwo (\"a\"), \"b\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a", "b"]);
}

#[test]
fn the_commas_at_the_end_of_a_command_add_nothing() {
    // Measured on the binary of v2.0.19: the commas at the
    // end of the parameters of a command add nothing.
    let (report, _desktop) = run("One(a) {\n    MsgBox a\n}\nOne (\"a\"),");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a"]);
}

#[test]
fn the_member_with_a_space_and_a_parenthesis_is_a_command() {
    // Measured on the binary of v2.0.19: the parenthesis
    // that is spaced is not the list of the arguments of a call, and the
    // group is one parameter of the command.
    let (report, _desktop) = run(
        "class Thing {\n    Method(a) {\n        MsgBox a\n    }\n}\nt := Thing()\nt.Method (\"a\", \"b\")",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["b"]);
}

#[test]
fn the_member_with_a_space_is_not_a_call_in_an_expression() {
    // Measured on the binary of v2.0.19: in an expression the
    // parenthesis that is spaced is the value that follows the member, and
    // the concatenation of v2 takes the two.
    let (report, _desktop) = run(
        "class Thing {\n    Method(a) {\n        MsgBox a\n    }\n}\nt := Thing()\nx := t.Method (\"a\")",
    );
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a String but got a Func.")
    );
}

#[test]
fn the_parameter_that_is_not_there_is_a_missing_one() {
    // Measured on the binary of v2.0.33: the parameter
    // that the command does not give a value to is a missing one, and the
    // call is refused at load time with "Missing a required parameter.".
    let error = parse("Three(a, b, c) {\n    MsgBox a\n}\nThree (\"a\"),, \"c\"")
        .expect_err("refused at load");
    assert_eq!(error.message, "Missing a required parameter.");
    assert_eq!(error.line, 4);
}

#[test]
fn the_name_that_the_script_builds_is_incremented_the_way_a_variable_is() {
    // Measured on the binary of v2.0.19: `y%x%++` answers the
    // old value and stores the new one, and `++y%x%` answers the new one.
    let (report, _desktop) = run(concat!(
        "x := 1\n",
        "y1 := 5\n",
        "a := y%x%++\n",
        "b := ++y%x%\n",
        "FileAppend(a \"|\" b \"|\" y1, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5|7|7"]);
}

#[test]
fn the_hotkey_of_the_v2_is_a_line_of_its_own() {
    // Measured on the binary of v2.0.19: the hotkey of the v2
    // is a line whose name is followed by two colons, and the action of it is
    // the statement of the line, the block of the same line, the block of the
    // line that comes after it, or any statement (`return`). The `#` of the
    // Win modifier and the `$` of the hook are the first characters of the
    // line, and the fake desktop of the tests cannot watch the keyboard: the
    // script runs and says so in a note, because v2 has no failure of the load
    // for a hotkey.
    let (report, _desktop) = run(concat!(
        "F1::MsgBox \"one\"\n",
        "F2::{\n    MsgBox \"two\"\n}\n",
        "F3::\n{\n    MsgBox \"three\"\n}\n",
        "F4::return\n",
        "^!a::MsgBox \"chord\"\n",
        "F6 Up::MsgBox \"up\"\n",
        "#z::MsgBox \"hash\"\n",
        "$F5::MsgBox \"hook\"\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // The action of a hotkey does not run in this runner, and the statement
    // after the definitions does.
    assert_eq!(report.output, vec!["after"]);
    assert!(
        report.notes.iter().any(|note| note.contains("not watched")),
        "{:?}",
        report.notes
    );
}

/// The argument of a directive ends at the comment of the line.
///
/// Measured on the binary of the v2.0.33: the `#Hotstring r c` of a script
/// that has a comment after it is a directive with two options, and the tree
/// read the comment as one of them and refused the line with "Invalid
/// option.".
#[test]
fn the_argument_of_a_directive_ends_at_the_comment() {
    let (report, _desktop) = run("#Hotstring r c  ; a comment\nFileAppend(\"ok\", \"*\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok".to_string()]);
}

/// A hotstring keeps the script alive after its statements end.
///
/// Measured on the binary of the v2.0.33: the `::btw::by the way` of a
/// script that has nothing else keeps the script alive, and the tree ended
/// the run with the statements.
#[test]
fn a_hotstring_keeps_the_script_alive() {
    let (report, _desktop) = run("::btw::by the way\nFileAppend(Persistent(), \"*\")");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1".to_string()]);
}

/// The list of the arguments of a call may end with commas that add
/// nothing.
///
/// Measured on the binary of the v2.0.33: the `f("A",,,)` is one call with
/// one argument, and the tree refused it with "Missing ")"".
#[test]
fn the_list_of_the_arguments_may_end_with_commas() {
    let (report, _desktop) = run("f := (a) => a\nx := f(\"A\",,,)\nafter := x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("after").map(|value| value.to_text()),
        Some("A".to_string())
    );
}

/// The name of a hotkey of the v2 is the text of the line.
///
/// Measured on the binary of the v2.0.33: the backtick of the name is the
/// escape of the character that follows it, the same way it is in a text,
/// and the quote of the name is the key of the quote: the "CapsLock & `;::"
/// and the "CapsLock & '::" are hotkeys, and the tree refused them.
#[test]
fn the_name_of_a_hotkey_of_the_v2_is_the_text_of_the_line() {
    let (report, _desktop) = run(concat!(
        "CapsLock & `;::MsgBox \"one\"\n",
        "CapsLock & '::MsgBox \"two\"\n",
        "MsgBox \"three\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["three"]);
}

#[test]
fn the_hotkey_of_the_v2_refuses_the_shapes_the_binary_refuses() {
    // Measured on the binary of v2.0.19: the name that is
    // declared twice is "Duplicate hotkey.", the name that is not a key is
    // "Invalid key name.", and the braces that do not end the line are "This
    // line does not contain a recognized action.".
    let error = parse("F1::MsgBox \"a\"\nF1::MsgBox \"b\"\n").expect_err("does not parse");
    assert_eq!(error.message, "Duplicate hotkey.\n     Specifically: F1");
    let error = parse("zzz::MsgBox \"a\"\n").expect_err("does not parse");
    assert_eq!(error.message, "Invalid key name.\n     Specifically: zzz");
    let error = parse("F1::{}\n").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: {}"
    );
    let error = parse("F1::{ MsgBox \"x\" }\n").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: { MsgBox \"x\" }"
    );
}

/// The line of a hotkey of the v2 is the line of the hotkey, and not the
/// continuation of the expression that comes before it.
///
/// Measured on the binary of the v2.0.33: the `^` of the name of a hotkey
/// is the operator of the power, and a line that begins with an operator
/// continues the expression that comes before it -- but the line of a hotkey
/// is the line of the hotkey, and the two hotkeys of a script are two
/// hotkeys.
#[test]
fn two_hotkeys_of_the_v2_in_a_row_are_two_hotkeys() {
    let (report, _desktop) = run(concat!(
        "^j::MsgBox \"one\"\n",
        "^k::MsgBox \"two\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // And the hotkey that follows a hotkey with a block is a hotkey too.
    let (report, _desktop) = run(concat!(
        "^j:: {\n",
        "    MsgBox \"one\"\n",
        "}\n",
        "^k::MsgBox \"two\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
}

/// The body of a hotkey is a scope of its own.
///
/// Measured on the binary of the v2.0.33: the body of a hotkey is the body
/// of a function, and the `static` is a declaration in it.
#[test]
fn the_body_of_a_hotkey_is_a_scope_of_its_own() {
    let (report, _desktop) = run(concat!(
        "F3:: {\n",
        "    static last := \"\"\n",
        "    FileAppend(last, \"*\")\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
}

/// The line of a command that ends with a comma goes on at the next line.
///
/// Measured on the binary of the v2.0.33: the command of the v2 is a call
/// whose parentheses are not written, and the line that ends with a comma
/// continues on the line that follows.
#[test]
fn the_line_of_a_command_that_ends_with_a_comma_goes_on() {
    let (report, _desktop) = run(concat!(
        "MsgBox \"a\",\n",
        "    \"b\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
}

/// The hotkey carries the condition of the `#HotIf` that comes before it.
///
/// Measured on the binary of the v2.0.33: the same name under two different
/// conditions is two hotkeys, and the same name under the same condition is
/// one hotkey written twice, which is refused with "Duplicate hotkey.".
#[test]
fn the_same_hotkey_under_two_conditions_is_two_hotkeys() {
    let (report, _desktop) = run(concat!(
        "#HotIf mode = \"normal\"\n",
        "F5::FileAppend(\"a\", \"*\")\n",
        "#HotIf\n",
        "#HotIf mode = \"edit\"\n",
        "F5::FileAppend(\"b\", \"*\")\n",
        "#HotIf\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // And the same name under the same condition is a hotkey written twice.
    let error = parse(concat!(
        "#HotIf mode = \"normal\"\n",
        "F5::FileAppend(\"a\", \"*\")\n",
        "#HotIf\n",
        "#HotIf mode = \"normal\"\n",
        "F5::FileAppend(\"b\", \"*\")\n",
        "#HotIf\n",
    ))
    .expect_err("the hotkey written twice is refused");
    assert!(
        error.message.contains("Duplicate hotkey."),
        "{}",
        error.message
    );
}

/// The newline that is inside a bracket does not end the expression.
///
/// Measured on the binary of the v2.0.33: the values of the line that
/// follows are a part of the expression that is inside the bracket, and the
/// tree refused the call with "Missing ")"".
#[test]
fn the_values_of_the_line_that_follows_are_a_part_of_the_expression() {
    let (report, _desktop) = run(concat!(
        "FileAppend(\"a\"\n",
        "    \" b\", \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a b"]);
}

/// The line that begins with the dot is the member of the value that came
/// before it.
///
/// Measured on the binary of the v2.0.33: the `x.Add("a")` of one line and
/// the `.OnEvent(...)` of the next are one chain, and the tree refused it
/// with "Unexpected "."".
#[test]
fn the_line_that_begins_with_the_dot_is_the_member_of_the_value_before_it() {
    let (report, _desktop) = run(concat!(
        "x := {A: 1}\n",
        "y := x\n",
        "    .A\n",
        "FileAppend(y, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

/// The sign of a value may begin the line that continues the one before.
///
/// Measured on the binary of the v2.0.33: the `StrLen(` of one line and the
/// `-2` of the next is one argument, -2, and the tree refused it with
/// "Missing operand.".
#[test]
fn the_sign_may_begin_the_line_that_continues_the_one_before() {
    let (report, _desktop) = run(concat!(
        "x := StrLen(\n",
        "    -2\n",
        ")\n",
        "FileAppend(x, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

/// The comma at the end of a list may be followed by the newlines of the
/// bracket that closes it.
///
/// Measured on the binary of the v2.0.33: the list may be written in more
/// than one line, and the tree refused the `Max(` of one line, the `1, 2,` of
/// the next and the `)` of the third with "Unexpected ")"".
#[test]
fn the_comma_at_the_end_of_a_list_may_be_followed_by_the_newlines() {
    let (report, _desktop) = run(concat!(
        "x := Max(\n",
        "    1, 2,\n",
        ")\n",
        "FileAppend(x, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

/// The name of a class of the dialect is a value of a concatenation.
///
/// Measured on the binary of the v2.0.33: the `"a" class` is one text, and
/// the tree refused it with "This Class cannot be used as an output
/// variable.".
#[test]
fn the_name_of_a_class_may_be_a_value_of_a_concatenation() {
    // The load is what is measured here: the run of the text and of the class
    // is a failure of the runtime, and the reference has it too.
    parse("x := \"a\" Class\n").expect("parses");
}

/// The body of a hotkey is a scope of its own, and a variable of it may be
/// named after a class of the dialect.
///
/// Measured on the binary of the v2.0.33: the `F2:: { class := 1 }` is a
/// script that loads, and the tree refused it with "This Class cannot be
/// used as an output variable." because the assignment of it was read as one
/// of the scope of the script.
#[test]
fn the_body_of_a_hotkey_may_hold_a_variable_named_after_a_class() {
    let (report, _desktop) = run(concat!(
        "F2:: {\n",
        "    class := 1\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
}

/// The list of the parameters of a declaration may be written in more than
/// one line.
///
/// Measured on the binary of the v2.0.33: the `F(a,` of one line and the
/// `b := 0)` of the next is one declaration with two parameters, and the tree
/// refused it with "Missing parameter name.".
#[test]
fn the_list_of_the_parameters_may_be_written_in_more_than_one_line() {
    let (report, _desktop) = run(concat!(
        "F(a,\n",
        "b := 0) {\n",
        "    return a + b\n",
        "}\n",
        "FileAppend(F(1), \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

/// The name that the script builds may carry an index.
///
/// Measured on the binary of the v2.0.33: the `x.%a[1]%` is the variable
/// whose name is the "a[1]", and the tree refused it with "Missing ending
/// "%"" because the bracket was not a part of the operand of the percent
/// sign.
#[test]
fn the_name_that_the_script_builds_may_carry_an_index() {
    // The load is what is measured here: the run of a variable whose name
    // carries a bracket is not carried by the tree yet.
    parse(concat!(
        "a := [\"one\", \"two\"]\n",
        "x.%a[1]% := \"found\"\n",
    ))
    .expect("parses");
}

/// The piece of a name that the script builds is the whole expression that the
/// percent signs hold, and the v2 does not apply the rule of the operand of
/// the v1.
///
/// Measured on the binaries of v2.0.33 and of v2.1-alpha.39: the percent sign
/// that follows the expression closes the piece, and a space before it is not
/// a refusal -- the `a%b % c` is the name "a" and the piece `b`, and the
/// `a%b % c%` is refused with the name `c%` that does not close. A percent
/// sign inside a text of the expression does not close it: the
/// `o.%f("%", "p")%` is the name "%p".
#[test]
fn the_piece_of_a_name_is_the_whole_expression() {
    parse("o := {}\nf(a, b) => a b\nx := o.%f(1, 2)%\n").expect("parses");
    parse("o := {}\nf(a, b) => a b\nx := o.%f(\"%\", \"p\")%\n").expect("parses");
    parse("b := 1\nc := 2\nx := a%b % c\n").expect("parses");
    let error = parse("b := 1\nc := 2\nx := a%b % c%\n").expect_err("does not parse");
    assert_eq!(error.message, "Missing ending \"%\"\n     Specifically: c%");
}

/// A number that is glued after the percent sign that closes a piece is a
/// part of the name.
///
/// Measured on the binaries of v1.1.37.02, of v2.0.33 and of v2.1-alpha.39:
/// the `a%b%1` with the value "x" of `b` is the name "ax1", and the `%F%1`
/// with the value "S" of `F` is the name "S1". A text that is glued is not a
/// part of it: the `%F%"x"` is refused with "Missing space or operator before
/// this.".
#[test]
fn a_number_that_is_glued_after_the_percent_is_a_part_of_the_name() {
    let (report, _desktop) = run("b := \"x\"\nax1 := 5\nFileAppend(a%b%1, \"*\")\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5"]);
    let (report, _desktop) = run("F := \"S\"\nS1 := 7\nFileAppend(%F%1, \"*\")\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);
    let error = parse("F := \"S\"\ny := %F%\"x\"\n").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing space or operator before this.\n     Specifically: \"x\""
    );
}

/// The `?` that a parenthesis or a bracket follows is the `?` of a ternary,
/// and not the mark of the chain that may be skipped.
///
/// Measured on the source of v2.1-alpha.40 (`source/script.cpp`, the case of
/// the `?` of the infix, and `EXPR_SYMBOLS_AFTER_MAYBE` of `script.h`): the
/// mark is taken when the character that follows the `?` -- the whitespace
/// being skipped -- is one of `)`, `,`, `]`, `}`, `:`, `?` or the end of the
/// expression, and when a `.` that names a member follows it. The `(` and the
/// `[` are not among them: the `1?(2):5` is a ternary, and the `f?(2)` is
/// refused with `Unexpected "?"` -- measured on the binary of v2.1-alpha.39.
#[test]
fn the_question_mark_that_a_parenthesis_follows_is_a_ternary() {
    let (report, _desktop) = run_in(
        "x := 1?(2):5\nFileAppend(x, \"*\")\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    let error = ahk::parse_with("f(a) => a\ny := f?(2)\n", ahk::dialect::v2_1())
        .expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"?\"\n     Specifically: ?(2)");
}

/// The arm of a ternary may be on the line that follows the `?` when a
/// bracket is open.
///
/// Measured on the binary of v2.1-alpha.39: the `x := (1 ?\n 2 : 3)` is one
/// expression, and so is the same inside a call and inside an array. At the
/// end of a statement the newline is the end of the expression: the `x := 1 ?`
/// of a line is the mark of the value that may be absent.
#[test]
fn the_arm_of_a_ternary_may_follow_the_question_mark_on_the_next_line() {
    let (report, _desktop) = run_in(
        "x := (1 ?\n     2 : 3)\nFileAppend(x, \"*\")\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    let (report, _desktop) = run_in(
        "f(a) => a\nx := f(1 ?\n        2 : 3)\nFileAppend(x, \"*\")\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

/// A catch may name more than one class.
///
/// Measured on the binary of v2.1-alpha.39: the `catch TargetError, ValueError`
/// takes the values of both classes, a catch whose classes take nothing is
/// passed over, and the variable that holds the value follows the last class.
#[test]
fn a_catch_may_name_more_than_one_class() {
    let (report, _desktop) = run_in(
        concat!(
            "try {\n",
            "    throw ValueError(\"x\")\n",
            "} catch TargetError, ValueError {\n",
            "    FileAppend(\"tomou\", \"*\")\n",
            "}\n",
            "try {\n",
            "    throw ValueError(\"x\")\n",
            "} catch TargetError, IndexError {\n",
            "    FileAppend(\"nao\", \"*\")\n",
            "} catch ValueError as err {\n",
            "    FileAppend(\"segunda \" err.Message, \"*\")\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["tomou", "segunda x"]);
}

/// The switch of the v2 may carry the sense of the case of the comparison.
///
/// Measured on the binary of the v2.0.33: the second parameter of the switch
/// is the sense of the case: the `switch x, "On"` compares the texts with
/// the case of them, and the `switch x, "ZZZ"` is refused with "Parameter #2
/// invalid.".
#[test]
fn the_switch_may_carry_the_sense_of_the_case() {
    let (report, _desktop) = run(concat!(
        "x := \"On\"\n",
        "r := \"none\"\n",
        "switch x, \"On\" {\n",
        "    case \"on\":\n",
        "        r := \"on\"\n",
        "    default:\n",
        "        r := \"default\"\n",
        "}\n",
        "FileAppend(r, \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // The case of the texts is the one that the sense asks for: the "On" and
    // the "on" are not the same text.
    assert_eq!(report.output, vec!["default"]);
    // And the sense that is not one of them is refused at the run.
    let (report, _desktop) = run(concat!(
        "x := \"On\"\n",
        "switch x, \"ZZZ\" {\n",
        "    default:\n",
        "}\n",
    ));
    assert!(!report.ok, "the sense is refused");
    let error = report.error.as_deref().unwrap_or("");
    assert_eq!(error, "Parameter #2 invalid.");
}

/// The name of a hotkey may be a custom combination.
///
/// Measured on the binary of the v2.0.33: the `a & b` is one hotkey, and the
/// spaces around the `&` are free. The combination may not carry the prefixes
/// of the modifiers: the `^a & b` is "Invalid hotkey.".
#[test]
fn the_name_of_a_hotkey_may_be_a_custom_combination() {
    let (report, _desktop) = run("a & b::FileAppend(\"x\", \"*\")\n");
    assert!(report.ok, "{:?}", report.error);
    // And the prefixes of the modifiers are not one of the two keys.
    let error = parse("^a & b::FileAppend(\"x\", \"*\")\n").expect_err("the prefix is refused");
    assert!(
        error.message.contains("Invalid hotkey."),
        "{}",
        error.message
    );
    // And three keys are not one hotkey.
    let error = parse("a & b & c::FileAppend(\"x\", \"*\")\n").expect_err("the three are refused");
    assert!(
        error.message.contains("Unexpected"),
        "{}",
        error.message
    );
}

/// The body of a hotstring may carry the blocks.
///
/// Measured on the binary of the v2.0.33: the body of a hotstring is a block
/// of statements, and the `try` of it is a block too. The tree cut the body
/// at the first `}` of it and read the rest of it as statements of the
/// script.
#[test]
fn the_body_of_a_hotstring_may_carry_the_blocks() {
    // The load is what is measured here: the runtime has no dispatcher of a
    // hotstring yet.
    parse(concat!(
        "::calc::{\n",
        "    try {\n",
        "    } catch {\n",
        "    }\n",
        "}\n",
    ))
    .expect("parses");
}

/// The function that the script writes inside another one hides the function
/// of the machine of the same name.
///
/// Measured on the binary of the v2.0.33: the `Log(m, l := "INFO")` of a
/// function and the `Log("a", "INFO")` of another one that is inside it are
/// one call with two parameters, and the tree refused the script with "Too
/// many parameters passed to function." because the call went to the
/// builtin.
#[test]
fn the_function_that_is_written_inside_another_one_hides_the_builtin() {
    let (report, _desktop) = run(concat!(
        "F() {\n",
        "    Log(m, l := \"INFO\") {\n",
        "        return l\n",
        "    }\n",
        "    return Log(\"a\", \"INFO\")\n",
        "}\n",
        "FileAppend(F(), \"*\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["INFO"]);
}

#[test]
fn the_hotstring_of_the_v2_reads_the_options_of_the_hotstring_directive() {
    // Measured on the binary of v2.0.19: `#Hotstring X0` turns
    // the code mode of the hotstrings off, so a replacement that ends with `{`
    // is text and not a block, and the statements after the definition are the
    // statements of the script.
    let (report, _desktop) = run(concat!(
        "#Hotstring X0\n",
        ":T:brace::{\n",
        "\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["after"]);
    // And `#Hotstring X` turns the code mode back on: the block is the action.
    let (report, _desktop) = run(concat!(
        "#Hotstring X0\n",
        "#Hotstring X\n",
        "::block::{\n",
        "    MsgBox \"in the block\"\n",
        "}\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["after"]);
}

#[test]
fn the_value_that_may_be_absent_is_the_absent_value_when_it_has_none() {
    // Measured on the binary of v2.0.19: `(v?)` is the value of
    // `v` when it has one and the absent value when it has none; a parameter
    // `v?` is left without a value when the call does not give it; a property
    // of an object literal is left out when its value is the absent value; and
    // `x := (v?)` leaves the variable without a value.
    let (report, _desktop) = run(concat!(
        "F(v?) {\n",
        "    MsgBox \"isset=\" IsSet(v)\n",
        "}\n",
        "F()\n",
        "F(7)\n",
        "LiteralOf(v?) => {a: 1, b: (v?)}\n",
        "MsgBox \"props0=\" ObjOwnPropCount(LiteralOf()) \" has_b0=\" LiteralOf().HasProp(\"b\")\n",
        "MsgBox \"props1=\" ObjOwnPropCount(LiteralOf(5)) \" b1=\" LiteralOf(5).b\n",
        "G(v?) {\n",
        "    x := (v?)\n",
        "    MsgBox \"g=\" IsSet(x)\n",
        "}\n",
        "G()\n",
        "G(1)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "isset=0",
            "isset=1",
            "props0=1 has_b0=0",
            "props1=2 b1=5",
            "g=0",
            "g=1",
        ]
    );
}

#[test]
fn the_absent_value_gives_a_parameter_no_value() {
    // Measured on the binary of v2.0.19: an argument that is
    // `unset` gives its parameter no value at all -- a required parameter is
    // missing, a parameter with a default takes the default, a property of an
    // object literal is left out, and an assignment leaves the variable
    // without a value.
    let (report, _desktop) = run(concat!(
        "F(a) {\n",
        "    MsgBox \"f=\" a\n",
        "}\n",
        "try {\n",
        "    F(unset)\n",
        "} catch as e {\n",
        "    MsgBox Type(e) \": \" e.Message\n",
        "}\n",
        "G(a := 7) {\n",
        "    MsgBox \"g=\" IsSet(a) \" \" a\n",
        "}\n",
        "G(unset)\n",
        "o := {a: unset}\n",
        "MsgBox \"obj=\" ObjOwnPropCount(o)\n",
        "x := unset\n",
        "MsgBox \"x=\" IsSet(x)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "Error: Missing a required parameter.",
            "g=1 7",
            "obj=0",
            "x=0"
        ]
    );
}

#[test]
fn the_body_of_a_property_may_begin_on_the_line_after_its_name() {
    // Measured on the binary of v2.0.19: the name of a property,
    // the brace of its body and the brace of its getter may each be a line of
    // their own.
    let (report, _desktop) = run(concat!(
        "class B {\n",
        "    c\n",
        "    {\n",
        "        get\n",
        "        {\n",
        "            return 1\n",
        "        }\n",
        "    }\n",
        "}\n",
        "MsgBox B().c\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_increment_of_a_property_reads_the_object_that_holds_it_once() {
    // Measured on the binary of v2.0.19: `a.b.c.d++` calls the
    // getter of `c` one time, and the write goes to the value that was read.
    let (report, _desktop) = run(concat!(
        "class Inner {\n",
        "    d := 5\n",
        "}\n",
        "class Outer {\n",
        "    _i := Inner()\n",
        "    n := 0\n",
        "    c {\n",
        "        get {\n",
        "            this.n += 1\n",
        "            return this._i\n",
        "        }\n",
        "    }\n",
        "}\n",
        "o := Outer()\n",
        "o.c.d++\n",
        "MsgBox o._i.d \" \" o.n\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["6 1"]);
}

#[test]
fn the_parse_loop_reads_a_comma_separated_text_the_way_a_csv_file_is() {
    // Measured on the binary of v2.0.19: the delimiters of the
    // text "csv" read the text as a comma-separated file. A field that begins
    // with a quote runs to the closing quote, a pair of quotes in it is one
    // quote, the text between the closing quote and the comma is dropped, the
    // quotes are not part of the field, and an empty text has no field at all
    // while a comma at the end of it is the empty field after it.
    let (report, _desktop) = run(concat!(
        "x := \"`\"first field`\",SecondField,`\"the word `\"`\"special`\"`\" is quoted literally`\",,`\"last field, has literal comma`\"\"\n",
        "z := \"\"\n",
        "Loop Parse x, \"csv\"\n",
        "    z .= A_LoopField\n",
        "MsgBox z\n",
        "s := \"\"\n",
        "Loop Parse \"\", \",\"\n",
        "    s .= \"x\"\n",
        "MsgBox \"empty=[\" s \"]\"\n",
        "t := \"\"\n",
        "Loop Parse \"a,,b\", \",\"\n",
        "    t .= \"[\" A_LoopField \"]\"\n",
        "MsgBox t\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "first fieldSecondFieldthe word \"special\" is quoted literallylast field, has literal comma",
            "empty=[]",
            "[a][][b]",
        ]
    );
}

#[test]
fn a_function_that_reads_a_local_is_a_closure() {
    // Measured on the binary of v2.0.19: the arrow that reads a
    // local variable of the function that has it is a `Closure` -- and it is a
    // `Func` and an `Object` as well -- while the arrow that reads no such
    // variable, and the same arrow at the top of the script, is a `Func`.
    let (report, _desktop) = run(concat!(
        "f() => (x := 1, (*) => x)\n",
        "g() => ((*) => 9)\n",
        "h := (*) => 9\n",
        "MsgBox Type(f()) \" \" (f() is Closure) \" \" (f() is Func) \" \" (f() is Object)\n",
        "MsgBox Type(g()) \" \" (g() is Closure) \" \" (g() is Func)\n",
        "MsgBox Type(h) \" \" (h is Closure) \" \" (h is Func)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Closure 1 1 1", "Func 0 1", "Func 0 1"]);
}

#[test]
fn the_index_of_a_turn_is_set_before_the_condition_of_the_while() {
    // Measured on the binary of v2.0.19: the condition of the
    // first turn of a `while` reads `A_Index` as one, and the body reads the
    // same number -- the index is set before the condition is read -- and the
    // index the loop had before it is given back when it ends.
    let (report, _desktop) = run(concat!(
        "x := [], t := \"\"\n",
        "while (x.Push(A_Index), t .= A_Index, A_Index <= 3)\n",
        "    continue\n",
        "MsgBox x.Length \" \" t\n",
        "MsgBox A_Index\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4 1234", "0"]);
}

#[test]
fn the_equal_sign_compares_texts_as_texts_and_numbers_as_numbers() {
    // Measured on the binary of v2.0.19: two texts are compared
    // as texts -- "10" and "10.0" are not the same text -- and a text is
    // compared with a number as a number when it holds one, the hex of the
    // `0x` prefix included: `513 = "0x201"` and `"0x10" = 16` are one, and
    // `"0x10" = "16"` is zero. The `==` is the same rule with the case kept,
    // and two arrays are the same array and nothing else.
    let (report, _desktop) = run(concat!(
        "MsgBox (513 = \"0x201\") \" \" (\"0x10\" = 16) \" \" (\"10\" = \"10.0\") \" \" (\"010\" = \"10\") \" \" (\"0x10\" = \"16\") \" \" (\"abc\" = 0) \" \" (\"\" = 0)\n",
        "MsgBox (1 == \"1\") \" \" (1.0 == \"1\") \" \" (\"a\" == \"A\") \" \" (\"0x10\" == 16)\n",
        "x := [1, 2], y := [1, 2]\n",
        "MsgBox (x = y) \" \" (x = x) \" \" ([1, \"a\"] = [1, \"A\"])\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1 1 0 0 0 0 0", "1 1 0 1", "0 1 0"]);
}

#[test]
fn the_prototype_of_a_primitive_supplies_the_enumerator() {
    // Measured on the binary of v2.0.19: a script puts an
    // `__Enum` into the prototype of a class with
    // `({}.DefineProp)(String.Prototype, "__Enum", {Call: (this, n) => ...})`,
    // and the `for` over a text asks it -- the stub that answers a function
    // that gives no turn leaves the loop with no turn at all -- and the
    // `DeleteProp` takes it away.
    let (report, _desktop) = run(concat!(
        "({}.DefineProp)(String.Prototype, \"__Enum\", {Call: (this, n) => ((&c) => false)})\n",
        "n := 0\n",
        "for c in \"abc\"\n",
        "    n++\n",
        "MsgBox \"turns=\" n\n",
        "({}.DeleteProp)(String.Prototype, \"__Enum\")\n",
        "MsgBox \"deleted=\" (!({}.HasOwnProp)(String.Prototype, \"__Enum\"))\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["turns=0", "deleted=1"]);
}

#[test]
fn the_reference_of_a_variable_is_a_class_of_the_dialect() {
    // Measured on the binary of v2.0.19: `VarRef` is a class of
    // the dialect -- `Type(VarRef)` is Class and `IsObject(VarRef)` is one --
    // and a value that is a reference is one of it: `r := &x` then
    // `r is VarRef` is one, while a value that is not a reference is zero and
    // every value is of the class `Any`.
    let (report, _desktop) = run(concat!(
        "MsgBox Type(VarRef) \" \" IsObject(VarRef)\n",
        "x := 5\n",
        "r := &x\n",
        "MsgBox (r is VarRef) \" \" (x is VarRef) \" \" (x is Any)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Class 1", "1 0 1"]);
}

#[test]
fn the_value_of_an_expression_is_called_by_the_parenthesis_after_it() {
    // Measured on the binary of v2.0.19: a parenthesis that is
    // not spaced after a value is the list of the arguments of the call of the
    // value. A function is called through itself, an object through its `Call`
    // method (a property that holds a function counts), and a value that is
    // neither is "This value of type "Integer" has no method named "Call"."
    // of the class `MethodError`.
    let (report, _desktop) = run(concat!(
        "f := (a, b) => a + b\n",
        "MsgBox (f)(2, 3)\n",
        "o := {Call: (this, x) => \"called \" x}\n",
        "MsgBox (o)(7)\n",
        "MsgBox ([10, 20])[1]\n",
        "m := Map(\"a\", (v) => v \"!\")\n",
        "MsgBox (m[\"a\"])(\"hi\")\n",
        "try {\n",
        "    x := (5)(1)\n",
        "} catch as e {\n",
        "    MsgBox Type(e) \": \" e.Message\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "5",
            "called 7",
            "10",
            "hi!",
            "MethodError: This value of type \"Integer\" has no method named \"Call\".",
        ]
    );
}

#[test]
fn the_truth_of_a_text_is_the_truth_of_the_number_it_holds() {
    // Measured on the binary of v2.0.19: a text that is a number
    // is false when the number is zero -- "0", "00", "0x0", "0.0" and " 0" --
    // and a text that is not a number is true when it is not empty.
    let (report, _desktop) = run(concat!(
        "MsgBox (\"00\" || 2) \":\" (\"0x0\" || 2) \":\" (\"0x10\" || 2)\n",
        "MsgBox (\"\" || 2) \":\" (!\"0x0\") \":\" (\"0.0\" || 2) \":\" (\"abc\" || 2)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2:2:0x10", "2:1:2:abc"]);
}

#[test]
fn the_goto_of_a_computed_label_is_resolved_when_it_runs() {
    // Measured on the binary of v2.0.19: `goto(name)` resolves
    // the label when the jump runs, among the labels of the blocks that
    // enclose it; a label that is not there is an Error with "Label not found
    // in current scope." and the name in the `Extra`; a label of a block that
    // does not enclose the jump is "A Goto must not jump into a block that
    // doesn't enclose it."; and a jump that leaves a `finally` block is
    // "Jumps cannot exit a FINALLY block.".
    let (report, _desktop) = run(concat!(
        "Jump(name) {\n",
        "    result := \"\"\n",
        "    if (name != \"\")\n",
        "        goto(name)\n",
        "    result .= \"a\"\n",
        "first:\n",
        "    result .= \"b\"\n",
        "Second:\n",
        "    result .= \"c\"\n",
        "    return result\n",
        "}\n",
        "MsgBox Jump(\"\")\n",
        "MsgBox Jump(\"first\")\n",
        "MsgBox Jump(\"SECOND\")\n",
        "try {\n",
        "    Jump(\"nosuch\")\n",
        "} catch as e {\n",
        "    MsgBox e.Message \"|\" e.Extra\n",
        "}\n",
        "Into(name) {\n",
        "    if (name != \"\")\n",
        "        goto(name)\n",
        "    if (name = \"\") {\n",
        "        inside:\n",
        "        return 1\n",
        "    }\n",
        "    return 0\n",
        "}\n",
        "try {\n",
        "    Into(\"inside\")\n",
        "} catch as e {\n",
        "    MsgBox e.Message\n",
        "}\n",
        "JumpFinally(name, leave := false) {\n",
        "    try {\n",
        "        goto(name)\n",
        "    } finally {\n",
        "        if leave\n",
        "            goto(name)\n",
        "    }\n",
        "done:\n",
        "    return 1\n",
        "}\n",
        "try {\n",
        "    JumpFinally(\"done\", true)\n",
        "} catch as e {\n",
        "    MsgBox e.Message\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "abc",
            "bc",
            "c",
            "Label not found in current scope.|nosuch",
            "A Goto must not jump into a block that doesn't enclose it.",
            "Jumps cannot exit a FINALLY block.",
        ]
    );
}

#[test]
fn the_break_names_a_label_of_a_loop() {
    // Measured on the binary of v2.0.19: the break and the
    // continue may name a label that is written before a loop, and the level
    // is the number of the loops between the two. A label that no loop
    // follows is "Parameter #1 invalid.", and a label that is not there is
    // "Label not found in current scope." with the name in it.
    let (report, _desktop) = run(concat!(
        "outer:\n",
        "Loop 2\n",
        "{\n",
        "    Loop 3\n",
        "    {\n",
        "        if (A_Index == 2)\n",
        "            break outer\n",
        "    }\n",
        "    MsgBox \"the body of the outer loop is not run twice\"\n",
        "}\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["after"]);
    let failure = parse("Loop 3\n{\n    break nosuch\n}\n").expect_err("refused");
    assert_eq!(
        failure.message,
        "Label not found in current scope.\n     Specifically: nosuch"
    );
    let failure =
        parse("notloop:\nMsgBox \"x\"\nLoop 3\n{\n    break notloop\n}\n").expect_err("refused");
    assert_eq!(failure.message, "Parameter #1 invalid.");
    let failure = parse("l:\nLoop 2\n{\n    MsgBox \"x\"\n}\nbreak l\n").expect_err("refused");
    assert_eq!(
        failure.message,
        "Break/Continue must be enclosed by a Loop."
    );
}

#[test]
fn the_item_of_a_class_takes_more_than_one_parameter() {
    // Measured on the binary of v2.0.19: `obj[a, b]` is the
    // item of `obj` with two parameters, and a class of the script sees both
    // in its `__Item` -- the getter and the setter, the setter with the value
    // after them. A map and an array take one and answer "Too many parameters
    // passed to function." with the accessor in the `Extra`.
    let (report, _desktop) = run(concat!(
        "class Box {\n",
        "    __Item[a, b] {\n",
        "        get => a \"|\" b\n",
        "        set => MsgBox(\"set \" a \"|\" b \"=\" value)\n",
        "    }\n",
        "}\n",
        "obj := Box()\n",
        "MsgBox obj[1, 2]\n",
        "obj[3, 4] := 5\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|2", "set 3|4=5"]);
    // A class type takes one parameter, and the failure is of v2.
    let (report, _desktop) = run("m := Map()\nm[\"a\", \"b\"] := 1\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Too many parameters passed to function.")
    );
}

#[test]
fn the_number_before_the_point_of_the_concat_assign_is_a_number() {
    // Measured on the binary of v2.0.19: `n.1.="D"` is the
    // property "1" of `n` written by `.=`, and the point of the operator is
    // not the point of the number: the number is 1 and the operator is `.=`.
    let (report, _desktop) = run(concat!(
        "n := {1: \"Y\"}\n",
        "n.1 .= \"D\"\n",
        "MsgBox n.1\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["YD"]);
}

#[test]
fn the_hole_of_a_loop_parameter_keeps_its_place() {
    // Measured on the binary of v2.0.19: `Loop Parse "hello", ,
    // "l"` leaves the delimiters out and the loop walks the letters, and the
    // hole is the comma that follows a comma.
    let (report, _desktop) = run(concat!(
        "Loop Parse \"hello\", , \"l\" {\n",
        "    MsgBox A_LoopField\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["h", "e", "o"]);
}

#[test]
fn the_array_literal_takes_the_items_of_a_spread() {
    // Measured on the binary of v2.0.19: the last item of an
    // array literal may carry a star, and the items of the value it names take
    // its place -- `[a*]` is the items of `a`, the way a `for` loop walks
    // them: an array gives its items, a map its keys, and a class with an
    // `__Enum` its own. The star in the middle is "Missing operand." with the
    // text from the star, and so is a star after a trailing comma.
    let (report, _desktop) = run(concat!(
        "a := [1, 2]\n",
        "b := [a*]\n",
        "c := [0, a*]\n",
        "m := Map(\"k\", 1)\n",
        "d := [m*]\n",
        "class Empty {\n",
        "    static __Enum(n) => (&c) => false\n",
        "}\n",
        "none := [Empty*]\n",
        "MsgBox b.Length \":\" c.Length \":\" d.Length \":\" none.Length\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2:3:1:0"]);
    // The star in the middle is the refusal of the binary, and it is named
    // from the star.
    let failure = parse("a := [1, 2]\nb := [a*, 9]\n").expect_err("refused");
    assert_eq!(
        failure.message,
        "Missing operand.\n     Specifically: *, 9]"
    );
}

#[test]
fn the_hotif_directive_sets_the_condition_of_the_hotkeys() {
    // Measured on the binary of v2.0.19: `#HotIf` takes an
    // expression, and the hotkeys that follow it carry the condition until
    // the next `#HotIf`; the empty directive clears it. The forms this
    // runtime carries are the four window questions with a literal title, and
    // `#HotIfTimeout` is accepted (the question of this runtime answers at
    // once, so the timeout changes nothing).
    let (report, _desktop) = run(concat!(
        "#HotIf WinActive(\"a window\")\n",
        "F1::MsgBox \"one\"\n",
        "#HotIf WinExist(\"a window\")\n",
        "F2::MsgBox \"two\"\n",
        "#HotIf\n",
        "F3::MsgBox \"three\"\n",
        "#HotIfTimeout 100\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["after"]);
    // An expression is a condition: the `#HotIf 1` is carried, and the
    // hotkey is registered with it.
    let (report, _desktop) = run("#HotIf 1\nF1::MsgBox \"x\"\n");
    assert!(report.ok, "{:?}", report.error);
    // A condition that is not one expression is refused rather than
    // registered without its condition.
    let (report, _desktop) = run("#HotIf 1 +\nF1::MsgBox \"x\"\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "The condition of #HotIf is not one valid expression."
        )
    );
}

#[test]
fn the_exitapp_of_the_v2_takes_its_parentheses() {
    // Measured on the binary of v2.0.19: `ExitApp()` is a call
    // of the function with no code, and `ExitApp(3)` one that ends the script
    // with the three: the empty pair is not the syntax error of a group.
    let (report, _desktop) = run("MsgBox \"before\"\nExitApp()\nMsgBox \"after\"\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["before"]);
    assert_eq!(report.exit_code, Some(0));
    let (report, _desktop) = run("ExitApp(3)\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.exit_code, Some(3));
}

#[test]
fn the_hotstring_of_the_v2_is_a_line_of_raw_text() {
    // Measured on the binary of v2.0.19: `::btw::by the way` is
    // a hotstring, the text of it may hold the two colons again (`::1:::2`),
    // and the backtick escapes the colon (`::5`:::6`). The line without the
    // second pair of colons is "Invalid hotkey." with the line itself.
    let (report, _desktop) = run(concat!(
        "::btw::by the way\n",
        "::1:::2\n",
        "::5`:::6\n",
        ":*:st::starred\n",
        ":?:qm::question\n",
        ":*?:both::both of them\n",
        ":*:i\"q::I \"quote\"\n",
        ":?:; btu::; but\n",
        "::text1::\n",
        "(\n",
        "line one\n",
        "line two\n",
        ")\n",
        "::mf4::{\n",
        "    MsgBox \"x\"\n",
        "}\n",
        "::mf5::\n",
        "{\n",
        "    MsgBox \"y\"\n",
        "}\n",
        "MsgBox \"after\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["after"]);
    let error = parse("::btw\n").expect_err("does not parse");
    assert_eq!(error.message, "Invalid hotkey.\n     Specifically: ::btw");
    // Measured on the binary of v2.0.19: the line without the
    // second pair of colons and the one with an empty trigger are
    // "Invalid hotkey." with the line, and a replacement that is empty and has
    // no continuation section is "Hotkey or hotstring is missing its opening
    // brace.".
    let error = parse(":btw::x\n").expect_err("does not parse");
    assert_eq!(error.message, "Invalid hotkey.\n     Specifically: :btw::x");
    let error = parse(":*::x\n").expect_err("does not parse");
    assert_eq!(error.message, "Invalid hotkey.\n     Specifically: :*::x");
    let error = parse("::btw::\n").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Hotkey or hotstring is missing its opening brace."
    );
}

#[test]
fn a_text_that_holds_a_hexadecimal_number_is_a_number() {
    // Measured on the binary of v2.0.19: "0x1" + 0 is 1,
    // "0X1F" + 0 is 31, "-0x10" + 0 is -16, " 0x10 " + 0 is 16, `~"0x1"` is
    // -2, and "0x10" * 1 is 16. A text that holds a whole decimal number adds
    // as a whole number while "1e3" is a float. "0x" and "0xzz" hold no
    // number and are the "Expected a Number but got a String." of any other
    // text.
    let (report, _desktop) = run(concat!(
        "a := \"0x1\"\n",
        "b := \"0X1F\"\n",
        "c := \"-0x10\"\n",
        "d := \" 0x10 \"\n",
        "e := ~a\n",
        "f := b + 0\n",
        "g := c + 0\n",
        "h := d + 0\n",
        "i := a * 2\n",
        "t := \"2\"\n",
        "j := t + 1\n",
        "u := \"1e3\"\n",
        "k := u + 0\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    for (name, number) in [
        ("e", -2),
        ("f", 31),
        ("g", -16),
        ("h", 16),
        ("i", 2),
        ("j", 3),
    ] {
        assert_eq!(
            report.variables.get(name),
            Some(&Value::Int(number)),
            "{name}"
        );
    }
    assert_eq!(report.variables.get("k"), Some(&Value::Float(1000.0)));
}

#[test]
fn a_text_that_is_not_a_hexadecimal_number_is_not_a_number() {
    // Measured on the binary of v2.0.19: the prefix with no
    // digit and a digit that is not a hexadecimal one are not numbers.
    let (report, _desktop) = run("a := \"0x\"\nb := a + 0");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a Number but got a String.")
    );
    let (report, _desktop) = run("a := \"0xzz\"\nb := a + 0");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a Number but got a String.")
    );
}

#[test]
fn a_loop_may_carry_an_else_that_runs_when_it_took_no_turn() {
    // Measured on the binary of v2.0.19: every loop kind --
    // the counted one, the one without a count, `while`, `for`, `Files` and
    // `Parse` -- may carry an `else`, and the `else` runs exactly when the
    // loop took no turn. The `else` may come after a brace block or after the
    // one statement of the body.
    let (report, _desktop) = run(concat!(
        "seen := \"\"\n",
        "Loop 0 {\n",
        "    seen .= \"L0-body,\"\n",
        "} else {\n",
        "    seen .= \"L0-else,\"\n",
        "}\n",
        "Loop 1 {\n",
        "    seen .= \"L1-body,\"\n",
        "} else {\n",
        "    seen .= \"L1-else,\"\n",
        "}\n",
        "i := 0\n",
        "While (i < 0) {\n",
        "    seen .= \"W-body,\"\n",
        "} else {\n",
        "    seen .= \"W-else,\"\n",
        "}\n",
        "For x in [] {\n",
        "    seen .= \"F-body,\"\n",
        "} else {\n",
        "    seen .= \"F-else,\"\n",
        "}\n",
        "Loop Files \"zzz-nothing-*.txt\" {\n",
        "    seen .= \"LF-body,\"\n",
        "} else {\n",
        "    seen .= \"LF-else,\"\n",
        "}\n",
        "Loop Parse \"\" {\n",
        "    seen .= \"P-body,\"\n",
        "} else {\n",
        "    seen .= \"P-else,\"\n",
        "}\n",
        "Loop 0\n",
        "    seen .= \"S-body,\"\n",
        "else\n",
        "    seen .= \"S-else,\"\n",
        "FileAppend seen, \"*\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["L0-else,L1-body,W-else,F-else,LF-else,P-else,S-else,"]
    );
}

#[test]
fn the_optional_parameter_may_be_left_out() {
    // Measured on the binary of v2.0.19: `f(a, b?)` marks `b`
    // optional, and a call that leaves it out leaves it unset -- `IsSet(b)`
    // is zero -- while a call that gives it a value sets it. The method of a
    // class takes the optional parameter the same way.
    let (report, _desktop) = run(concat!(
        "f(a, b?) {\n",
        "    return IsSet(b) ? \"set:\" b : \"unset\"\n",
        "}\n",
        "class C {\n",
        "    m(a?, b?) {\n",
        "        return IsSet(a) \"|\" IsSet(b)\n",
        "    }\n",
        "}\n",
        "FileAppend(f(1) \"|\" f(1, 2) \"|\" C().m() \"|\" C().m(1, 2), \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["unset|set:2|0|0|1|1"]);
}

#[test]
fn a_reading_of_the_optional_parameter_that_is_left_out_is_unset() {
    // Measured on the binary of v2.0.19: a read of the
    // parameter that the call left out fails the way a read of an unset
    // local fails, and no warning is raised for it.
    let (report, _desktop) = run(concat!(
        "f(a?) {\n",
        "    try {\n",
        "        return a\n",
        "    } catch as e {\n",
        "        return Type(e) \": \" e.Message\n",
        "    }\n",
        "}\n",
        "FileAppend(f(), \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["UnsetError: This local variable has not been assigned a value."]
    );
}

#[test]
fn the_optional_parameter_has_the_refusals_of_v2() {
    // Measured on the binary of v2.0.19: the optional one may
    // not carry a default -- `f(a, b? := 2)` is "Missing comma" -- and a
    // required one may not come after it -- `f(a?, b)` is "Parameter default
    // required.", named after the required parameter.
    let error = parse("f(a, b? := 2) {\n    return b\n}\n").expect_err("does not parse");
    assert!(
        error.message.starts_with("Missing comma"),
        "{:?}",
        error.message
    );
    let error = parse("f(a?, b) {\n    return b\n}\n").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter default required.\n     Specifically: b"
    );
    // The arity of the call counts the required parameters alone.
    let error = parse("f(a, b?) {\n    return b\n}\nf()").expect_err("does not parse");
    assert!(
        error.message.starts_with("Too few parameters passed to function."),
        "{:?}",
        error.message
    );
}

#[test]
fn the_parameter_that_is_not_there_takes_its_default() {
    // Measured on the binary of v2.0.19: a parameter that
    // has a default takes it, and one that has none is a missing one.
    let (report, _desktop) =
        run("WithDefault(a, b := \"the default\") {\n    MsgBox b\n}\nWithDefault (\"a\"),,");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["the default"]);
}

#[test]
fn the_parameter_that_is_not_there_keeps_its_place() {
    // Measured on the binary of v2.0.33: the place of the
    // parameter that is not there is kept, and the number of the arguments
    // is checked at load time.
    let error =
        parse("Two(a, b) {\n    MsgBox a\n}\nTwo (\"a\"),, \"b\"").expect_err("refused at load");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: Two"
    );
}

#[test]
fn the_value_that_is_not_there_in_a_group_is_refused_at_the_load() {
    // Measured on the binary of v2.0.19: the value that is
    // not there in the list of a group is a "Syntax error.", and the comma
    // that follows it is named.
    let error = parse("x := (\"a\",, \"c\")").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: , \"c\")");
}

#[test]
fn the_expression_of_a_statement_goes_on() {
    // Measured on the binary of v2.0.19: the expression of a
    // statement begins with the call, and the operators that follow it are
    // a part of it. The value of it is thrown away.
    let (report, _desktop) = run("f() {\n    MsgBox \"[f]\"\n    return 3\n}\nf() + 1");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[f]"]);
}

#[test]
fn the_concatenation_of_a_statement_is_a_part_of_it() {
    // Measured on the binary of v2.0.19: the concatenation of
    // v2 is a part of the expression of a statement, and it wants a String.
    let (report, _desktop) = run(
        "class Thing {\n    Method() {\n        return \"m\"\n    }\n}\nt := Thing()\nf() {\n    return t.Method\n}\nf() \"a\"",
    );
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Expected a String but got a Func.")
    );
}

#[test]
fn the_comma_ends_the_expression_of_a_statement() {
    // Measured on the binary of v2.0.19: the expression of a
    // statement ends at the comma, and the rest of the line is the list of
    // v1: it is evaluated, and its value is thrown away.
    let (report, _desktop) =
        run("f() {\n    MsgBox \"[f]\"\n}\ng() {\n    MsgBox \"[g]\"\n}\nf(), g()");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[f]", "[g]"]);
}

#[test]
fn the_assignment_that_is_followed_by_a_comma_keeps_its_value() {
    // Measured on the binary of v2.0.19: the expression of the
    // assignment ends at the comma, and the value of it is the one of the
    // expression.
    let (report, _desktop) = run("x := 1, 2\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_member_that_has_parentheses_is_an_expression() {
    // Measured on the binary of v2.0.19: the member that has
    // parentheses is an expression, and the comma ends it: the rest of the
    // line is the list of v1, and it is evaluated.
    let (report, _desktop) = run(
        "class Thing {\n    Method() {\n        MsgBox \"[m]\"\n    }\n}\nt := Thing()\ng() {\n    MsgBox \"[g]\"\n}\nt.Method(), g()",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["[m]", "[g]"]);
}

#[test]
fn the_member_that_is_a_command_carries_its_arguments() {
    // Measured on the binary of v2.0.19: the member that has
    // no parentheses is a command of v2, and the rest of the line is the
    // list of its arguments.
    let (report, _desktop) =
        run("class Thing {\n    Method(a) {\n        MsgBox a\n    }\n}\nt := Thing()\nt.Method 7");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);
}

#[test]
fn the_parameters_of_the_command_of_a_member_are_separated_by_the_comma() {
    // Measured on the binary of v2.0.19: the space is the
    // concatenation of v2, and the comma is what separates the arguments.
    let (report, _desktop) = run(
        "class Thing {\n    Method(a, b) {\n        MsgBox a \",\" b\n    }\n}\nt := Thing()\nt.Method 7, 8",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7,8"]);
}

#[test]
fn the_parameter_that_is_not_there_in_a_method_is_a_missing_one() {
    // Measured on the binary of v2.0.19: the parameter that
    // the command does not give a value to keeps its place, and the method
    // is refused with "Missing a required parameter.".
    let (report, _desktop) = run(
        "class Thing {\n    Method(a, b) {\n        MsgBox a\n    }\n}\nt := Thing()\nt.Method , 7",
    );
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Missing a required parameter.")
    );
}

#[test]
fn the_line_that_ends_with_a_comma_continues_on_the_next_one() {
    // Measured on the binary of v2.0.19: the line that ends
    // with a comma continues on the next one, and the list of v1 goes on
    // with it.
    let (report, _desktop) = run("x := 1,\n2\nMsgBox x");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_number_of_the_arguments_is_checked_before_the_values() {
    // Measured on the binary of v2.0.19: the number of the
    // arguments of a call is checked before the arguments are evaluated: v2
    // refuses the script when it loads, and the refusal of the arity comes
    // before the failure of an argument.
    let error = parse("One(a) {\n    MsgBox a\n}\nOne(\"a\", nothingHere)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too many parameters passed to function.\n     Specifically: One"
    );
}

#[test]
fn the_number_of_the_arguments_of_a_method_is_checked_before_the_values() {
    // Measured on the binary of v2.0.19: the number of the
    // arguments of a method is checked before the arguments are evaluated,
    // and the failure carries the name of the method in the \"Extra\".
    let (report, _desktop) = run(
        "class Thing {\n    Method(a) {\n        MsgBox a\n    }\n}\nt := Thing()\nt.Method(\"a\", nothingHere)",
    );
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Too many parameters passed to function.")
    );
}

#[test]
fn the_built_in_that_takes_the_parameter_that_is_not_there() {
    // Measured on the binary of v2.0.19: the parameter that
    // is not there keeps its place in the list of the arguments of a call,
    // and the built-in takes it for the value that is not there.
    let (report, _desktop) = run("FileAppend Format(\"{}{}\", 1,, 2), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_built_in_with_the_parameter_that_is_not_there_at_the_end() {
    // Measured on the binary of v2.0.19: the parameter that
    // is not there and that is the last one is dropped: the commas at the
    // end of the list add nothing.
    let (report, _desktop) = run("FileAppend Format(\"{}{}\", 1,), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1{}"]);
}

#[test]
fn the_built_in_with_the_parameter_that_is_not_there_alone_is_refused() {
    // Measured on the binary of v2.0.19: the parameter that
    // is not there and that is the last one is dropped, and the built-in
    // that wants one is refused with the number of the arguments.
    let error = parse("FileAppend StrLen(,), \"*\"").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Too few parameters passed to function.\n     Specifically: StrLen"
    );
}

#[test]
fn the_comma_at_the_end_of_the_list_of_the_arguments_adds_nothing_in_the_v2() {
    // Measured on the binary of AutoHotkey v2.0.19: the comma
    // at the end of the list of the arguments adds nothing: the `Add(1,)` is
    // a call of one argument. The v1 counts it, and refuses the call when
    // the list is full.
    let (report, _desktop) = run("Add(a) {\n  return a\n}\nFileAppend Add(1,), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1".to_string()]);
}

#[test]
fn the_object_literal_that_is_written_in_more_than_one_line() {
    // Measured on the binary of v2.0.19: the literal of an
    // object may be written in more than one line: the property may be on
    // the line that follows the brace that opens it, and the brace that
    // closes it may be on a line of its own.
    let (report, _desktop) = run("x := {a: 1\n}\nFileAppend x.a, \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    let (report, _desktop) = run("x := {a: 1\n}\nFileAppend x.a, \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn the_block_that_opens_a_line_runs_its_statements() {
    // Measured on the binary of v2.0.19: the brace that opens
    // a line is a block of its own, and the statements between the braces
    // run.
    let (report, _desktop) = run("{\nx := 1\n}\nFileAppend x, \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    // The content may be on the line of the brace that opens it.
    let (report, _desktop) = run("{x := 2\n}\nFileAppend x, \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_member_of_a_number_is_read_at_the_run() {
    // Measured on the binary of v2.0.19: `1.abc` is the
    // number 1 and the member that follows it. The script loads, and it
    // fails at the run.
    let (report, _desktop) = run("x := 1.abc");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This value of type \"Integer\" has no property named \"abc\".")
    );
}

#[test]
fn the_definition_may_be_written_with_the_fat_arrow() {
    // Measured on the binary of v2.0.19: the body of a
    // definition may be an expression, and the fat arrow is what says so:
    // `f(a) => a + 1` is a function that answers the expression of it.
    let (report, _desktop) = run("f(a) => a + 1\nFileAppend f(1), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    // The parameters are the ones of a function, and the default of one of
    // them is a default.
    let (report, _desktop) = run("f(a, b := 2) => a + b\nFileAppend f(1), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
    // The method of a class may be written the same way.
    let (report, _desktop) = run("class X {\n    m() => 1\n}\nFileAppend X().m(), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
    // The arrow may be on the line of the parameters or on the one after it.
    let (report, _desktop) = run("f(a)\n=> a + 1\nFileAppend f(1), \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_case_of_a_switch_may_name_many_values() {
    // Measured on the binary of v2.0.19: a case may name
    // many values, and it matches when the subject of the switch is one of
    // them.
    let (report, _desktop) = run(
        "x := 2\nswitch (x) {\n    case 1, 2:\n        FileAppend \"one_or_two=\", \"*\"\n    default:\n        FileAppend \"other=\", \"*\"\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["one_or_two="]);
    let (report, _desktop) = run(
        "x := 9\nswitch (x) {\n    case 1, 2:\n        FileAppend \"one_or_two=\", \"*\"\n    default:\n        FileAppend \"other=\", \"*\"\n}",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["other="]);
    // The comma at the end of the list adds nothing.
    let (report, _desktop) =
        run("x := 2\nswitch (x) {\n    case 1, 2,:\n        FileAppend \"one_or_two=\", \"*\"\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["one_or_two="]);
}

// -- the words of the v2 ---------------------------------------------------------

#[test]
fn the_reserved_word_refuses_with_the_reason_of_the_word() {
    // Measured on the binary of v2.0.19: the reason belongs
    // to the word, and it is the same in every place where the word is
    // refused.
    let error = parse("if := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "The following reserved word must not be used as a variable name:\n\"if\""
    );
    let error = parse("true := 1").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: true");
    let error = parse("in := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected reserved word.\n     Specifically: in"
    );
}

#[test]
fn the_value_of_a_reserved_word_refuses_with_the_reason_of_the_word() {
    // Measured on the binary of v2.0.19: the reason is the
    // one of the word, in the value as well as in the name.
    let error = parse("x := if").expect_err("does not parse");
    assert_eq!(
        error.message,
        "The following reserved word must not be used as a variable name:\n\"if\""
    );
    let error = parse("x := and").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: and");
    let error = parse("x := in").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected reserved word.\n     Specifically: in"
    );
}

#[test]
fn the_name_of_a_function_may_not_be_a_reserved_word() {
    // Measured on the binary of v2.0.19: the name of a
    // function may not be a word that the language reserves, and the
    // refusal names the function.
    let error = parse("true() {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "The following reserved word must not be used as a function name:\n\"true\""
    );
    let error = parse("in() {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "The following reserved word must not be used as a function name:\n\"in\""
    );
    // The words that the v2 does not reserve are names.
    assert!(parse("until() {\n}").is_ok());
    assert!(parse("catch() {\n}").is_ok());
    assert!(parse("exitapp() {\n}").is_ok());
}

#[test]
fn the_words_that_the_v2_does_not_reserve_are_names() {
    // Measured on the binary of v2.0.19: the `elseif`, the
    // `default` and the `extends` are names in v2, and the branch of an `if`
    // is written with two words.
    assert!(parse("elseif := 1").is_ok());
    assert!(parse("default := 1").is_ok());
    assert!(parse("extends := 1").is_ok());
    assert!(parse("class default {\n}").is_ok());
    assert!(parse("class elseif {\n}").is_ok());
    assert!(parse("class extends {\n}").is_ok());
    assert!(parse("if 0 {\n} else if 1 {\n}").is_ok());
}

#[test]
fn the_output_variable_of_an_assignment_may_not_be_a_function() {
    // Measured on the binary of v2.0.19: the name of a
    // function of the machine may not be the output variable of an
    // assignment, and the plain assignment and the compound ones say it in
    // their own words.
    let error = parse("MsgBox := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Func cannot be used as an output variable.\n     Specifically: MsgBox"
    );
    let error = parse("MsgBox += 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Func cannot be assigned a value.\n     Specifically: MsgBox"
    );
    let error = parse("exitapp := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Func cannot be used as an output variable.\n     Specifically: exitapp"
    );
}

#[test]
fn the_declaration_that_is_refused_is_named_as_the_script_wrote_it() {
    // Measured on the binary of AutoHotkey v1.1.37.02: the `static
    // MODULEID := 230909, oldNotify="*"` is refused with the line as it
    // was written, the comma and the spaces of it. The text of the
    // tokens is not that text: the comma is not a token of the name and
    // the spaces of the script are not the spaces that the tokens carry.
    let error = ahk::parse_with(
        "static MODULEID := 230909, oldNotify=\"*\"\n",
        ahk::dialect::v1(),
    )
    .expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: static MODULEID := 230909, oldNotify=\"*\""
    );
    // Measured on the binary of AutoHotkey v2.0.33: the declaration of
    // the v2 is refused the same way.
    let error = ahk::parse("static MODULEID := 230909, oldNotify:=\"*\"\n").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected declaration.\n     Specifically: static MODULEID := 230909, oldNotify:=\"*\""
    );
    // Measured on the binary of AutoHotkey v1.1.37.02: the declaration
    // that goes on to the line that comes is named without the newline
    // in it.
    let error = ahk::parse_with("Static x\n, y := 1\n", ahk::dialect::v1())
        .expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: Static x, y := 1"
    );
    // Measured on the binary of AutoHotkey v2.0.33: the newline of it is
    // a space in the v2.
    let error = ahk::parse("static x\n, y := 1\n").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected declaration.\n     Specifically: static x , y := 1"
    );
}

#[test]
fn the_name_of_a_built_in_is_the_output_variable_of_a_statement_only() {
    // Measured on the binary of AutoHotkey v2.0.33: the `:=` of a
    // statement is the output variable of it, and the name of a built-in
    // is refused with "This Func cannot be used as an output variable.".
    let error = ahk::parse("Hotstring := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Func cannot be used as an output variable.\n     Specifically: Hotstring"
    );
    // Measured on the binary of AutoHotkey v2.0.33: the same `:=` inside
    // a list is an expression, and the refusal of it says that the
    // variable cannot be assigned a value.
    let error = ahk::parse("x := 1, Hotstring := 2").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Func cannot be assigned a value.\n     Specifically: Hotstring"
    );
    // Measured on the binary of AutoHotkey v2.0.33: and the same `:=`
    // inside the arguments of a call is an expression too.
    let error = ahk::parse("f(Hotstring := 1)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Func cannot be assigned a value.\n     Specifically: Hotstring"
    );
    // Measured on the binary of AutoHotkey v2.0.33: the compound
    // operator is never the output variable of a statement.
    let error = ahk::parse("Hotstring .= 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Func cannot be assigned a value.\n     Specifically: Hotstring"
    );
}

#[test]
fn a_local_may_be_named_after_a_function_of_the_machine() {
    // Measured on the binary of v2.0.19: the refusal is the
    // one of the global scope, and a local one may carry the name.
    assert!(parse("f() {\nMsgBox := 1\n}").is_ok());
    assert!(parse("f() {\nclass := 1\n}").is_ok());
    // The name that is declared global is a global one.
    let error = parse("f() {\nglobal MsgBox\nMsgBox := 1\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This Func cannot be used as an output variable.\n     Specifically: MsgBox"
    );
}

#[test]
fn a_parameter_may_be_named_after_a_function_or_a_class() {
    // Measured on the binary of v2.0.19: `f(exitapp)` and
    // `f(class)` are both of them.
    assert!(parse("f(exitapp) {\n}").is_ok());
    assert!(parse("f(class) {\n}").is_ok());
}

#[test]
fn the_name_of_a_class_may_be_the_name_of_a_function() {
    // Measured on the binary of v2.0.19: `class ExitApp { }`
    // is a class, and the `Class` is a class of the dialect and a class of
    // the script may not have its name.
    assert!(parse("class exitapp {\n}").is_ok());
    let error = parse("class class {\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This class declaration conflicts with an existing Class.\n     Specifically: Class"
    );
}

#[test]
fn the_default_of_a_switch_is_a_name_and_a_colon() {
    // Measured on the binary of v2.0.19: the label of the
    // default case is the name `default` and a colon, and the name alone in
    // the body of the switch is not a label.
    let statements = parse("switch 1 {\ndefault:\n}").expect("parses");
    let Node::Switch { cases, .. } = &statements[0] else {
        panic!("a switch")
    };
    assert_eq!(cases.len(), 1);
    assert!(cases[0].values.is_empty());
    let error = parse("switch 1 {\ndefault\n}").expect_err("does not parse");
    assert_eq!(error.message, "Expected Case/Default.");
}

#[test]
fn a_case_may_name_no_value() {
    // Measured on the binary of v2.0.19: the values of a case
    // may be none, and the colon is what says where the label of the case
    // ends.
    let statements = parse("switch 1 {\ncase:\n}").expect("parses");
    let Node::Switch { cases, .. } = &statements[0] else {
        panic!("a switch")
    };
    assert_eq!(cases.len(), 1);
    assert!(cases[0].values.is_empty());
    let error = parse("switch 1 {\ncase\n}").expect_err("does not parse");
    assert_eq!(error.message, "Missing \":\"\n     Specifically: case");
}

#[test]
fn the_elseif_is_a_name_and_not_a_branch() {
    // Measured on the binary of v2.0.19: the `elseif` is a
    // name in v2, and a script may write to it.
    let (report, desktop) = run("elseif := \"one\"\nSend elseif");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["one"]);
}

#[test]
fn the_default_in_the_body_of_a_case_is_a_statement() {
    // Measured on the binary of v2.0.19: the label of the
    // default case is the name and a colon, and the name alone in the body
    // of a case is a statement.
    let (report, desktop) = run("default := \"one\"\nswitch 1 {\ncase 1:\nSend default\n}");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["one"]);
}

#[test]
fn a_return_that_carries_a_value_outside_a_function_is_refused() {
    // Measured on the binary of v2.0.19: a return that carries
    // a value outside a function is refused at the load, and the reason
    // comes before the one of the expression that it carries.
    let error = parse("return 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Return's parameter should be blank except inside a function."
    );
    assert_eq!(error.line, 1);
}

#[test]
fn a_return_inside_a_function_carries_the_value() {
    // Measured on the binary of v2.0.19: a return inside a
    // function may carry a value.
    let (report, _) = run("f() {\n    return 1\n}\nf()");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_break_that_carries_a_parenthesis_is_a_break() {
    // Measured on the binary of v2.0.19: the v2 takes the
    // parenthesis of a break and of a continue, and it ignores what is
    // inside it.
    let (report, _) = run("Loop 2 {\n    break(1)\n}");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_break_with_a_parenthesis_outside_a_loop_is_refused() {
    // Measured on the binary of v2.0.19: the refusal of a break
    // that is not inside a loop comes after the parenthesis.
    let error = parse("break()").expect_err("does not parse");
    assert_eq!(error.message, "Break/Continue must be enclosed by a Loop.");
    assert_eq!(error.line, 1);
}

#[test]
fn a_try_that_carries_a_parenthesis_is_refused() {
    // Measured on the binary of v2.0.19: the try takes no
    // parenthesis, and the dialect names the statement that carries it.
    let error = parse("try() {\n}").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: try() {");
    assert_eq!(error.line, 1);
}

#[test]
fn a_finally_that_carries_a_parenthesis_is_refused() {
    // Measured on the binary of v2.0.19: the finally takes no
    // parenthesis, and the dialect names the statement that carries it.
    let error = parse("try {\n}\nfinally()").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: finally()");
    assert_eq!(error.line, 3);
}

#[test]
fn an_else_that_carries_a_parenthesis_is_refused() {
    // Measured on the binary of v2.0.19: the else takes no
    // parenthesis, and the dialect names the statement that carries it.
    let error = parse("if (1) {\n}\nelse()").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: else()");
    assert_eq!(error.line, 3);
}

#[test]
fn a_switch_without_a_subject_is_refused() {
    // Measured on the binary of v2.0.19: the switch needs a
    // subject, and it names itself when there is none.
    let error = parse("switch").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Switch\"");
    assert_eq!(error.line, 1);
}

#[test]
fn a_condition_that_is_empty_is_refused_after_the_body() {
    // Measured on the binary of v2.0.19: the v2 reads the body
    // of the construct before it reads the condition, and the refusal of a
    // condition that is empty comes after the one of the body.
    let error = parse("if()").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"If\"");
    let error = parse("if()\n{\n}").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: )");
}

#[test]
fn a_for_whose_list_is_empty_names_the_text_that_it_read() {
    // Measured on the binary of v2.0.19: the v2 names the text
    // that it read, and the text of the for ends at the parenthesis that
    // closes the list.
    let error = parse("for() {\n}").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: for(");
    let error = parse("for(1) {\n}").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: for(1");
}

#[test]
fn the_values_of_a_case_that_are_empty_name_the_closing_parenthesis() {
    // Measured on the binary of v2.0.19: the text that is
    // named is the closing parenthesis and not the rest of the line.
    let error = parse("switch 1 {\n    case(): x := 1\n}").expect_err("does not parse");
    assert_eq!(error.message, "Syntax error.\n     Specifically: )");
    assert_eq!(error.line, 2);
}

#[test]
fn the_catch_that_has_no_body_names_itself() {
    // Measured on the binary of v2.0.19: the catch needs a
    // body, and the construct that has none says so in its own words.
    let error = parse("try {\n}\ncatch").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Catch\"");
    assert_eq!(error.line, 3);
}

#[test]
fn the_finally_that_has_no_body_names_itself() {
    // Measured on the binary of v2.0.19: the finally needs a
    // body too.
    let error = parse("try {\n}\nfinally").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Finally\"");
    assert_eq!(error.line, 3);
}

#[test]
fn the_else_that_has_no_body_names_itself() {
    // Measured on the binary of v2.0.19: the else needs a
    // body as well.
    let error = parse("if (1) {\n}\nelse").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Else\"");
    assert_eq!(error.line, 3);
}

#[test]
fn the_else_of_a_try_needs_a_catch_before_it() {
    // Measured on the binary of v2.0.19: the else of a try
    // needs a catch before it, and it names itself when there is none.
    let error = parse("try {\n}\nelse {\n}").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"Else\"");
    // The catch before it is what makes the difference.
    let statements = parse("try {\n}\ncatch {\n}\nelse {\n}").expect("parses");
    assert_eq!(statements.len(), 1);
}

#[test]
fn the_content_of_a_block_may_be_on_the_line_of_the_brace_that_opens_it() {
    // Measured on the binary of v2.0.19: the content may be
    // there when the brace is at the start of its line.
    let statements = parse("if (1)\n{ x := 1\n}").expect("parses");
    assert_eq!(statements.len(), 1);
    // And the construct refuses it when the brace is not at the start of
    // its line.
    let error = parse("if (1) { x := 1 }").expect_err("does not parse");
    assert_eq!(error.message, "Unexpected \"If\"");
}

#[test]
fn the_body_of_a_try_that_is_on_one_line_says_that_the_brace_is_missing() {
    // Measured on the binary of v2.0.19: the block that is on
    // the line of the construct says that the brace is missing.
    let error = parse("try { x := 1 }").expect_err("does not parse");
    assert_eq!(error.message, "Missing \"}\"");
    // And the block that is empty is not a block at all.
    let error = parse("try {}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: }"
    );
}

#[test]
fn the_block_that_is_not_closed_names_the_construct_that_opened_it() {
    // Measured on the binary of v2.0.19: the block that is
    // empty names the construct that opened it, and the block that has
    // content names nothing.
    let error = parse("if (1) {").expect_err("does not parse");
    assert_eq!(error.message, "Missing \"}\"\n     Specifically: if (1) {");
    let error = parse("if (1) {\n    x := 1").expect_err("does not parse");
    assert_eq!(error.message, "Missing \"}\"");
}

#[test]
fn the_goto_whose_parenthesis_is_spaced_looks_for_the_whole_text() {
    // Measured on the binary of v2.0.19: the parenthesis
    // that is spaced is a part of the text of the name of the label.
    let error = parse("Goto (nowhere)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Label not found in current scope.\n     Specifically: (nowhere)"
    );
}

#[test]
fn the_name_of_a_member_that_is_a_text_is_an_illegal_character() {
    // Measured on the binary of v2.0.19: the name of a member
    // may not be a text: the `a.'b'` is refused with "Illegal character in
    // expression." and the text is named as it was written.
    let error = parse("a := 1\nx := a.'b'").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Illegal character in expression.\n     Specifically: 'b'"
    );
}

#[test]
fn the_statement_that_begins_with_a_member_whose_name_is_not_a_name_holds_no_action() {
    // Measured on the binary of v2.0.19: the statement that
    // begins with a member whose name is not a name holds no action: the
    // `a.'b' := 5` is refused with "This line does not contain a recognized
    // action." and the whole line is named.
    let error = parse("a := 1\na.'b' := 5").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: a.'b' := 5"
    );
}

#[test]
fn the_statement_that_begins_with_a_member_whose_name_is_not_a_name_and_a_sum_holds_no_action() {
    // Measured on the binary of v2.0.19: the `a.'b' + 1` is a
    // statement that holds no action, and the whole line is named.
    let error = parse("a := 1\na.'b' + 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This line does not contain a recognized action.\n     Specifically: a.'b' + 1"
    );
}

/// The mode of the loop of the files is a set of letters, and the letter that
/// is not one of them is refused when the loop runs.
///
/// Measured on the binary of AutoHotkey v2.0.19: the mode is the
/// "R" that walks into the folders, the "D" and the "K" that give the
/// folders, the "F" and the "V" that give the files, and the spaces between
/// them are ignored. The "A" is not one of them.
#[test]
fn the_mode_of_the_loop_of_the_files_carries_the_letters_of_v2() {
    let (report, _desktop) = run("Loop Files \"*.txt\", \"A\" {\n}\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "the mode of a `Loop Files` is the \"R\", the \"D\", the \"F\", the \"V\" or the \"K\", and the letter \"A\" is not one of them."
        )
    );
    assert_eq!(report.error_line, Some(1));
    // The spaces between the letters are ignored.
    let (report, desktop) =
        run("Loop Files \"*.txt\", \"D R\" {\n  Send \"%A_LoopFileName%\"\n}\n");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        desktop
            .calls
            .contains(&("list_files".to_string(), "/work|*.txt|D R".to_string())),
        "{:?}",
        desktop.calls
    );
}

/// The `#Warn` takes the type of the warning and the mode of it.
///
/// Measured on the binary of AutoHotkey v2.0.19: the type that
/// is not one of them is refused at the load with "Parameter #1 invalid." and
/// the source of the line up to the comma, and the mode that is not one of
/// them with "Parameter #2 invalid." and the text that was written.
#[test]
fn the_type_of_the_warn_that_is_not_one_of_them_is_refused() {
    let error = parse("#Warn Nope").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 invalid.\n     Specifically: #Warn Nope"
    );
    assert_eq!(error.line, 1);
}

/// The text that the refusal of the type names is the source of the line.
///
/// Measured on the binary of AutoHotkey v2.0.19: the case of
/// the script is the case of the text -- "#warn nope" -- and the spaces of
/// the line are the spaces of the text -- "#Warn    Nope".
#[test]
fn the_type_of_the_warn_is_named_with_the_source_of_the_line() {
    let error = parse("#warn nope").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 invalid.\n     Specifically: #warn nope"
    );
    let error = parse("#WARN NOPE").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 invalid.\n     Specifically: #WARN NOPE"
    );
    let error = parse("#Warn    Nope").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 invalid.\n     Specifically: #Warn    Nope"
    );
    // The text stops at the comma.
    let error = parse("#Warn Nope , StdOut").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 invalid.\n     Specifically: #Warn Nope"
    );
}

/// The mode of the `#Warn` that is not one of them is refused.
///
/// Measured on the binary of AutoHotkey v2.0.19: the text that
/// the refusal names is the text that comes after the comma, and it is the
/// whole of it -- "StdOut, Extra".
#[test]
fn the_mode_of_the_warn_that_is_not_one_of_them_is_refused() {
    let error = parse("#Warn All, StdOut, Extra").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #2 invalid.\n     Specifically: StdOut, Extra"
    );
    let error = parse("#Warn All, StdOut Extra").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #2 invalid.\n     Specifically: StdOut Extra"
    );
}

/// A type that is empty is not a type, and the mode is the text that comes
/// after the comma.
///
/// Measured on the binary of AutoHotkey v2.0.19: the "#Warn ,
/// StdOut" is not a failure, and the "#Warn ,Nope" is a refusal of the mode.
#[test]
fn the_empty_type_of_the_warn_is_not_a_type() {
    parse("#Warn , StdOut").expect("parses");
    parse("#Warn All").expect("parses");
    let error = parse("#Warn ,Nope").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #2 invalid.\n     Specifically: Nope"
    );
}

/// The line that never runs is warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the warning
/// is of the line that comes right after the statement that leaves the level,
/// and the mode of the "StdOut" writes it to the standard output.
#[test]
fn the_line_that_never_runs_is_warned_about() {
    let (report, _desktop) = run("#Warn Unreachable, StdOut\nreturn\nx := 1\ny := 2\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This line will never execute, due to Return preceding it."
    );
    assert_eq!(
        report.output,
        vec![
            "(3) : ==> Warning: This line will never execute, due to Return preceding it."
                .to_string()
        ]
    );
}

/// The bare `#Warn` resets the warnings the script turned off.
///
/// Measured on the source of v2.1-alpha.39: `#Warn` with no parameter names
/// no type and no mode, and the binary reads it as the reset of every
/// warning to the default reporting mode.
#[test]
fn the_bare_warn_resets_the_warnings() {
    let script = concat!(
        "#Warn Unreachable, Off\n",
        "#Warn\n",
        "return\n",
        "x := 1\n",
    );
    for dialect in [ahk::dialect::v2(), ahk::dialect::v2_1()] {
        let (report, _desktop) = run_in(script, dialect);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
        assert_eq!(report.warnings[0].line, 4);
    }
}

/// The type `UTF8` of the `#Warn` is a name of the gate.
///
/// Measured on the alpha changelog of v2.1: alpha.13 adds a warning for
/// undecodable bytes of a script file. The tree knows the type behind the
/// gate, and the v2 refuses it at the load with the source of the line.
#[test]
fn the_utf8_warning_type_is_known_only_behind_the_gate() {
    let error = ahk::parse_with("#Warn UTF8", ahk::dialect::v2())
        .expect_err("the v2 does not know the type");
    assert_eq!(
        error.message,
        "Parameter #1 invalid.\n     Specifically: #Warn UTF8"
    );
    ahk::parse_with("#Warn UTF8, StdOut", ahk::dialect::v2_1())
        .expect("the v2.1 knows the type and the mode");
    ahk::parse_with("#Warn utf8", ahk::dialect::v2_1())
        .expect("the name is read without a case");
}

/// An undecodable byte of the source warns behind the gate.
///
/// The runner reads a file as text with `from_utf8_lossy`, which puts U+FFFD
/// in the place of a byte that is not a valid UTF-8 sequence; that is what
/// the runtime sees, and the warning names the line that carries it.
#[test]
fn an_undecodable_byte_of_the_source_is_warned_about_behind_the_gate() {
    let undecodable = String::from_utf8_lossy(&[0xFF]);
    let script = format!("MsgBox \"a{undecodable}b\"");
    let (report, _) = run_in(&script, ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    let (report, _) = run_in(&script, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert_eq!(report.warnings[0].line, 1);
    assert_eq!(
        report.warnings[0].message,
        "The script contains an invalid UTF-8 byte sequence, replaced with U+FFFD."
    );
}

/// The `UTF8` warning follows the mode the script writes for it.
#[test]
fn the_utf8_warning_can_be_turned_off() {
    let undecodable = String::from_utf8_lossy(&[0xFF]);
    let script = format!("#Warn UTF8, Off\nMsgBox \"a{undecodable}b\"");
    let (report, _) = run_in(&script, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// The warning is of the level of the statement that leaves it.
///
/// Measured on the binary of AutoHotkey v2.0.19: the break of
/// a loop warns the line that comes after it in the body of the loop, and the
/// return of a block does not warn the line that comes after the block.
#[test]
fn the_warning_of_the_unreachable_line_is_of_its_own_level() {
    let (report, _desktop) = run("#Warn Unreachable, StdOut\nloop 3 {\nbreak\nx := 1\n}\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 4);
    assert_eq!(
        report.warnings[0].message,
        "This line will never execute, due to Break preceding it."
    );
    let (report, _desktop) = run("#Warn Unreachable, StdOut\nif 1 {\nreturn\n}\nx := 1\n");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// The label that is the target of the jump is not warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the `Goto`
/// warns the line that comes after it, and the label is the line that the
/// jump comes to.
#[test]
fn the_label_that_is_the_target_of_the_jump_is_not_warned_about() {
    let (report, _desktop) = run("#Warn Unreachable, StdOut\ngoto later\nx := 1\nlater:\ny := 2\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This line will never execute, due to Goto preceding it."
    );
}

/// The warning of the unreachable line is off when the directive says so.
///
/// Measured on the binary of AutoHotkey v2.0.19: the mode of
/// the "Off" is no warning at all.
#[test]
fn the_warning_of_the_unreachable_line_is_off_when_the_directive_says_so() {
    let (report, _desktop) = run("#Warn Unreachable, Off\nreturn\nx := 1\n");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(report.output.is_empty(), "{:?}", report.output);
}

/// The variable that is read and never written is warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the warning
/// is given before the failure of the run, and the text of it names the kind
/// of the variable.
#[test]
fn the_variable_that_is_read_and_never_written_is_warned_about() {
    let (report, _desktop) = run("#Warn VarUnset, StdOut\nx := nope\n");
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("This global variable has not been assigned a value.")
    );
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 2);
    assert_eq!(
        report.warnings[0].message,
        "This global variable appears to never be assigned a value.\n     Specifically: nope"
    );
    assert_eq!(
        report.output,
        vec!["(2) : ==> Warning: This global variable appears to never be assigned a value.\n     Specifically: nope".to_string()]
    );
}

/// The local variable that is read and never written is warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the text of
/// the warning of a local says "This local variable appears to never be
/// assigned a value.".
#[test]
fn the_local_variable_that_is_read_and_never_written_is_warned_about() {
    let (report, _desktop) = run("#Warn VarUnset, StdOut\nf() {\n  x := nope\n}\nf()\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This local variable appears to never be assigned a value.\n     Specifically: nope"
    );
}

/// The variable that is read and never written is warned about when the
/// script is read.
///
/// Measured on the binary of AutoHotkey v2.0.19: the warning is
/// given when the script is read, and not when the variable is read: the
/// `if 0 { x := nope }` is warned about, and the read of it never happens.
#[test]
fn the_variable_that_is_never_run_is_warned_about() {
    let (report, _desktop) = run("#Warn VarUnset, StdOut\nif 0 {\n  x := nope\n}\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This global variable appears to never be assigned a value.\n     Specifically: nope"
    );
}

/// The variable that is written after the read is not warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the name that
/// the scope writes is a local of it, and the warning is not given for it.
#[test]
fn the_variable_that_is_written_after_the_read_is_not_warned_about() {
    let (report, _desktop) = run("#Warn VarUnset, StdOut\nx := nope\nnope := 5\n");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// The variable that a call writes through a reference is not warned about.
///
/// Measured on the binary of AutoHotkey v2.0.33: the `Give(&y)` of a script
/// is not warned about, and neither is the `VarSetStrCapacity(&y, 10)` of a
/// function of it.
#[test]
fn the_variable_that_a_call_writes_through_a_reference_is_not_warned_about() {
    let (report, _desktop) = run("#Warn VarUnset, StdOut\nGive(&y)\nGive(&z) {\n  z := 1\n}\n");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let (report, _desktop) = run(
        "#Warn VarUnset, StdOut\nf() {\n  VarSetStrCapacity(&y, 10)\n  return y\n}\nf()\n",
    );
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// The name that the script has seen is a global one.
///
/// Measured on the binary of AutoHotkey v2.0.19: the script reads
/// the name and the function reads it after, and there is one warning only.
#[test]
fn the_name_that_the_script_has_seen_is_not_warned_about_again() {
    let (report, _desktop) = run("#Warn VarUnset, StdOut\nx := nope\nf() {\n  y := x\n}\nf()\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 2);
}

/// The variable of a class that is read and never written is warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the body of the
/// class is a scope of its own, and the name that it reads and that the script
/// does not write is a local of it.
#[test]
fn the_variable_of_a_class_that_is_never_written_is_warned_about() {
    let (report, _desktop) = run("#Warn VarUnset, StdOut\nclass A {\n  y := nope\n}\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 3);
    assert_eq!(
        report.warnings[0].message,
        "This local variable appears to never be assigned a value.\n     Specifically: nope"
    );
}

/// The type of the warning that the v2 does not know is refused.
///
/// Measured on the binary of AutoHotkey v2.0.19: a type that
/// is not one of the v2 is refused at the load. The `UseUnsetGlobal` is a
/// type of the v2, and it is carried.
#[test]
fn the_type_of_the_warn_that_the_v2_does_not_know_is_refused() {
    let error = parse("#Warn NotAWarningType, StdOut").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Parameter #1 invalid.\n     Specifically: #Warn NotAWarningType"
    );
}

/// The type of the warning that the tree carries is not named in the report.
///
/// The report names the types of the warning that the tree does not carry, and
/// the tree carries them all: the note is only there for the types that are
/// missing.
#[test]
fn the_type_of_the_warn_that_the_tree_carries_is_not_named_in_the_report() {
    let (report, _desktop) = run("#Warn LocalSameAsGlobal, StdOut\nx := 1\n");
    assert!(report.ok, "{:?}", report.error);
    assert!(
        !report
            .notes
            .iter()
            .any(|note| note.contains("LocalSameAsGlobal")),
        "{:?}",
        report.notes
    );
}

/// The local variable that has the name of a global one is warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the warning
/// is given once, when the script is read, and the text of it names the
/// variable and the function of it -- "x  (in function f)". The line of it is
/// the line of the write of the local.
#[test]
fn the_local_that_has_the_name_of_a_global_is_warned_about() {
    let (report, _desktop) =
        run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nf() {\n  x := 2\n}\nf()\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 4);
    assert_eq!(
        report.warnings[0].message,
        "This local variable has the same name as a global variable.\n     Specifically: x  (in function f)"
    );
    assert_eq!(
        report.output,
        vec!["(4) : ==> Warning: This local variable has the same name as a global variable.\n     Specifically: x  (in function f)".to_string()]
    );
}

/// The name that is only read is not a local of the v2.
///
/// Measured on the binary of AutoHotkey v2.0.19: the v2 reads
/// the scope of the script when the name is only read, and the name that it
/// only reads is not a local of it.
#[test]
fn the_local_that_is_only_read_is_not_warned_about() {
    let (report, _desktop) =
        run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nf() {\n  y := x\n}\nf()\n");
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// The local of a method that has the name of a global one is warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the name of the
/// method is "A.Prototype.m" -- the class, the prototype and the method -- and
/// the line of the warning is the line of the write of the local.
#[test]
fn the_local_of_a_method_that_has_the_name_of_a_global_is_warned_about() {
    let (report, _desktop) =
        run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nclass A {\n  m() {\n    x := 2\n  }\n}\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 5);
    assert_eq!(
        report.warnings[0].message,
        "This local variable has the same name as a global variable.\n     Specifically: x  (in function A.Prototype.m)"
    );
}

/// The local of a getter that has the name of a global one is warned about.
///
/// Measured on the binary of AutoHotkey v2.0.19: the name of the
/// getter is "A.Prototype.p.get", and the line of the warning is the line of
/// the write of the local.
#[test]
fn the_local_of_a_getter_that_has_the_name_of_a_global_is_warned_about() {
    let (report, _desktop) = run(
        "#Warn LocalSameAsGlobal, StdOut\nx := 1\nclass A {\n  p {\n    get {\n      x := 2\n    }\n  }\n}\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].line, 6);
    assert_eq!(
        report.warnings[0].message,
        "This local variable has the same name as a global variable.\n     Specifically: x  (in function A.Prototype.p.get)"
    );
}

/// The local that is declared global is not a local.
///
/// Measured on the binary of AutoHotkey v2.0.19: the local that
/// the function declares global is not warned about.
#[test]
fn the_local_that_is_declared_global_is_not_warned_about() {
    let (report, _desktop) =
        run("#Warn LocalSameAsGlobal, StdOut\nx := 1\nf() {\n  global x\n  x := 2\n}\nf()\n");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    // The local without a global is not warned about either.
    let (report, _desktop) = run("#Warn LocalSameAsGlobal, StdOut\nf() {\n  x := 2\n}\nf()\n");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// The body of the getter is a scope of the v2.
///
/// Measured on the binary of v2.0.19: the `return` of the body
/// of the getter is the value of the property, and the name that the body
/// writes is a local of it.
#[test]
fn the_body_of_the_getter_is_a_scope_of_the_v2() {
    let (report, desktop) = run(
        "class Thing {\n  p {\n    get {\n      return 1\n    }\n  }\n}\ninst := Thing()\nSend inst.p",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["1"]);
}

/// The getter that is on the same line as the name is refused.
///
/// Measured on the binary of v2.0.19: the script does not load,
/// and the member is named whole: "p { get { return 1 } }".
#[test]
fn the_getter_that_is_on_the_same_line_as_the_name_is_refused() {
    let error =
        parse("class Thing {\n  p { get {\n      return 1\n  } }\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Not a valid method, class or property definition.\n     Specifically: p { get { return 1 } }"
    );
    assert_eq!(error.line, 2);
}

/// The body of the getter that is on the line of the member is refused.
///
/// Measured on the binary of v2.0.19: the script does not load,
/// and the line of the member is named: "get { return 1 }".
#[test]
fn the_body_of_the_getter_that_is_on_the_line_of_the_member_is_refused() {
    let error =
        parse("class Thing {\n  p {\n    get { return 1 }\n  }\n}").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Not a valid property getter/setter.\n     Specifically: get { return 1 }"
    );
    assert_eq!(error.line, 3);
}

/// The setter of the v2 writes the value that is given to it.
///
/// Measured on the binary of v2.0.19: the body of the setter is
/// a scope, and the name "value" is the value that is written.
#[test]
fn the_setter_of_the_v2_writes_the_value_that_is_given_to_it() {
    let (report, desktop) = run(
        "class Thing {\n  p {\n    set {\n      this.stored := value\n    }\n  }\n}\ninst := Thing()\ninst.p := 7\nSend inst.stored",
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.types(), vec!["7"]);
}

/// The value of the setter is a parameter of it, and it is not warned about.
///
/// Measured on the binary of v2.0.19: the name "value" is the
/// value that is written, and the v2 does not warn about it.
#[test]
fn the_value_of_the_setter_is_not_warned_about_in_the_v2() {
    let (report, _desktop) = run(
        "#Warn VarUnset, StdOut\nclass Thing {\n  p {\n    set {\n      this.stored := value\n    }\n  }\n}\ninst := Thing()\ninst.p := 7\n",
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// The `this` of a class is not a variable.
///
/// Measured on the binary of v2.0.19: the `this` of the body of
/// a class, the one of a method, the one of a static method and the one of a
/// getter are not warned about, and the `this` of a function is.
#[test]
fn the_this_of_a_class_is_not_a_variable_of_the_v2() {
    let (report, _desktop) =
        run("#Warn VarUnset, StdOut\nclass Thing {\n  m() {\n    this.x := 1\n  }\n}\n");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let (report, _desktop) = run(
        "#Warn VarUnset, StdOut\nclass Thing {\n  p {\n    get {\n      this.x := 1\n    }\n  }\n}\n",
    );
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    // The `this` of a function is a variable that has no value.
    let (report, _desktop) = run("#Warn VarUnset, StdOut\nf() {\n  y := this\n}\n");
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(
        report.warnings[0].message,
        "This local variable appears to never be assigned a value.\n     Specifically: this"
    );
}

// -- break N, continue N, and the spread of a call ---------------------------
//
// Measured on the binary of v2.0.19: `break N`/`continue N`
// name the level of the loop that the flow leaves or continues, the level is
// an integer literal that is refused at the load when it is zero or above the
// count of the loops around it, and a `switch` is transparent to a break and
// to a continue. `f(arr*)` spreads every item of the value of the last
// argument into the arguments of the call; the spread is enumerated the way a
// `for` loop enumerates, and a middle spread is refused at the load with
// "Missing operand.".

#[test]
fn a_break_of_two_leaves_the_two_loops() {
    let (report, _desktop) = run(concat!(
        "out := \"\"\n",
        "Loop 2 {\n",
        "    Loop 2 {\n",
        "        out .= A_Index\n",
        "        break 2\n",
        "    }\n",
        "    out .= \"x\"\n",
        "}\n",
        "FileAppend(out, \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_continue_of_two_continues_the_outer_loop() {
    let (report, _desktop) = run(concat!(
        "out := \"\"\n",
        "Loop 3 {\n",
        "    Loop 3 {\n",
        "        If A_Index = 2\n",
        "            continue 2\n",
        "        out .= \"in\" A_Index \" \"\n",
        "    }\n",
        "    out .= \"after\" A_Index \" \"\n",
        "}\n",
        "FileAppend(out, \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["in1 in1 in1 "]);
}

#[test]
fn a_plain_break_and_a_plain_continue_are_the_level_one() {
    let (report, _desktop) = run(concat!(
        "out := \"\"\n",
        "Loop 2 {\n",
        "    Loop 2 {\n",
        "        out .= A_Index\n",
        "        break 1\n",
        "    }\n",
        "    out .= \"-\"\n",
        "}\n",
        "FileAppend(out, \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1-1-"]);
}

#[test]
fn a_level_of_zero_is_refused() {
    let error = parse("Loop 2 {\n    break 0\n}").expect_err("does not parse");
    assert_eq!(error.message, "Parameter #1 invalid.");
    assert_eq!(error.line, 2);
    let error = parse("Loop 2 {\n    continue 0\n}").expect_err("does not parse");
    assert_eq!(error.message, "Parameter #1 invalid.");
    assert_eq!(error.line, 2);
}

#[test]
fn a_level_above_the_loops_around_it_is_refused() {
    let error = parse("Loop 2 {\n    break 2\n}").expect_err("does not parse");
    assert_eq!(error.message, "Parameter #1 invalid.");
    assert_eq!(error.line, 2);
    let error =
        parse("Loop 2 {\n    Loop 2 {\n        continue 3\n    }\n}").expect_err("does not parse");
    assert_eq!(error.message, "Parameter #1 invalid.");
    assert_eq!(error.line, 3);
}

#[test]
fn a_level_outside_a_loop_names_the_enclosure() {
    // The refusal of the enclosure comes before the level: the real binary
    // answers "Break/Continue must be enclosed by a Loop." for a break of any
    // level that is not inside one.
    let error = parse("break 2").expect_err("does not parse");
    assert_eq!(error.message, "Break/Continue must be enclosed by a Loop.");
}

#[test]
fn a_break_of_a_level_inside_a_switch_leaves_the_loop() {
    // Measured on the binary of v2.0.19: the switch does not
    // take a break of its own -- a case body ends at the next case -- and the
    // break goes on to the loop that holds the switch.
    let (report, _desktop) = run(concat!(
        "out := \"\"\n",
        "Loop 2 {\n",
        "    switch A_Index {\n",
        "        case 1:\n",
        "            out .= \"one-\"\n",
        "            break\n",
        "        default:\n",
        "            out .= \"other-\"\n",
        "    }\n",
        "    out .= \"after\" A_Index \"-\"\n",
        "}\n",
        "FileAppend(out, \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["one-"]);
    // A level of two inside a switch inside one loop is above the one loop
    // around it: the switch does not count as a level.
    let error = parse("Loop 2 {\n    switch 1 {\n        case 1:\n            break 2\n    }\n}")
        .expect_err("does not parse");
    assert_eq!(error.message, "Parameter #1 invalid.");
}

#[test]
fn a_level_comes_out_of_a_parse_loop_and_a_while_loop() {
    let (report, _desktop) = run(concat!(
        "out := \"\"\n",
        "Loop 2 {\n",
        "    Loop Parse \"a,b,c\", \",\" {\n",
        "        out .= A_LoopField\n",
        "        If A_LoopField = \"b\"\n",
        "            break 2\n",
        "    }\n",
        "    out .= \"x\"\n",
        "}\n",
        "FileAppend(out, \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ab"]);
    let (report, _desktop) = run(concat!(
        "out := \"\"\n",
        "i := 0\n",
        "Loop 3 {\n",
        "    i += 1\n",
        "    j := 0\n",
        "    while (j < 3) {\n",
        "        j += 1\n",
        "        If j = 2\n",
        "            continue 2\n",
        "        out .= i \".\" j \" \"\n",
        "    }\n",
        "    out .= \"after-\"\n",
        "}\n",
        "FileAppend(out, \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1.1 2.1 3.1 "]);
}

#[test]
fn the_spread_of_a_call_spreads_the_array() {
    let (report, _desktop) = run(concat!(
        "F(a, b) {\n",
        "    return a \"/\" b\n",
        "}\n",
        "arr := [1, 2]\n",
        "FileAppend(F(arr*), \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1/2"]);
}

#[test]
fn the_spread_of_a_call_goes_through_a_value_and_a_variadic() {
    let (report, _desktop) = run(concat!(
        "F(a, b) {\n",
        "    return a \"/\" b\n",
        "}\n",
        "Sum(rest*) {\n",
        "    s := 0\n",
        "    for v in rest\n",
        "        s += v\n",
        "    return s\n",
        "}\n",
        "arr := [1, 2]\n",
        "g := F\n",
        "FileAppend(g(arr*) \"|\" Sum(arr*) \"|\" Abs([-3]*), \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1/2|3|3"]);
}

#[test]
fn the_spread_of_a_map_gives_its_keys() {
    // Measured on the binary of v2.0.19: the spread enumerates
    // the value the way a `for` loop does, and the `for` over a map walks its
    // keys.
    let (report, _desktop) = run(concat!(
        "F(a, b) {\n",
        "    return a \"/\" b\n",
        "}\n",
        "m := Map(\"a\", 1, \"b\", 2)\n",
        "FileAppend(F(m*), \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a/b"]);
}

#[test]
fn the_spread_of_an_empty_array_leaves_the_call_without_a_value() {
    let (report, _desktop) = run(concat!(
        "F(a, b) {\n",
        "    return a \"/\" b\n",
        "}\n",
        "arr := []\n",
        "FileAppend(F(arr*), \"*\")",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Missing a required parameter.")
    );
}

#[test]
fn a_spread_of_a_value_that_cannot_be_enumerated_is_refused() {
    let (report, _desktop) = run(concat!(
        "F(a, b) {\n",
        "    return a \"/\" b\n",
        "}\n",
        "x := 5\n",
        "FileAppend(F(x*), \"*\")",
    ));
    assert!(!report.ok);
    assert_eq!(report.error.as_deref(), Some("Value not enumerable."));
}

#[test]
fn a_middle_spread_is_refused() {
    // Measured on the binary of v2.0.19: only the last
    // argument may carry the star, and the refusal names the rest of the
    // line from the star -- also inside the list of another call.
    let error =
        parse("F(a, b) {\n    return a\n}\narr := [1, 2]\nF(arr*, 9)").expect_err("does not parse");
    assert!(
        error
            .message
            .starts_with("Missing operand.\n     Specifically: *, 9)"),
        "{:?}",
        error.message
    );
    let error = parse("F(a, b) {\n    return a\n}\narr := [1, 2]\nEmit(F(arr*, 9))")
        .expect_err("does not parse");
    assert!(
        error.message.starts_with("Missing operand."),
        "{:?}",
        error.message
    );
}

#[test]
fn the_spread_of_a_method_and_of_a_constructor_works() {
    let (report, _desktop) = run(concat!(
        "class C {\n",
        "    __New(a, b) {\n",
        "        this.v := a \"-\" b\n",
        "    }\n",
        "    m(a, b) {\n",
        "        return a \"+\" b\n",
        "    }\n",
        "}\n",
        "arr := [4, 5]\n",
        "inst := C(arr*)\n",
        "FileAppend(inst.v \"|\" inst.m(arr*), \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4-5|4+5"]);
}

#[test]
fn a_spread_is_a_value_where_a_reference_is_wanted() {
    // Measured on the binary of v2.0.19: an item of an array is
    // not a variable reference, and a spread argument is a value.
    let (report, _desktop) = run(concat!(
        "Swap(&x, &y) {\n",
        "    t := x\n",
        "    x := y\n",
        "    y := t\n",
        "}\n",
        "a := 1\n",
        "b := 2\n",
        "arr := [a, b]\n",
        "Swap(arr*)",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #1 of Swap requires a variable reference, but received an Integer.")
    );
}

#[test]
fn the_spread_of_a_class_enumerates_its_values() {
    let (report, _desktop) = run(concat!(
        "class E {\n",
        "    __Enum(n) {\n",
        "        return [7, 8].__Enum(n)\n",
        "    }\n",
        "}\n",
        "F(a, b) {\n",
        "    return a \"/\" b\n",
        "}\n",
        "FileAppend(F(E()*), \"*\")",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7/8"]);
}
#[test]
fn the_mode_of_the_title_is_a_setting_of_the_script() {
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    // Measured on the binary of v2.0.19: the command may be
    // written as a statement without the parentheses, and the mode that it
    // sets is the one that the built-in variable `A_TitleMatchMode` answers.
    let (report, _desktop) = run(concat!(
        "SetTitleMatchMode 3\n",
        "m := A_TitleMatchMode\n",
        "SetTitleMatchMode 2\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("m"), Some(&Value::Int(3)));
}

#[test]
fn the_mode_of_the_title_may_be_the_word_of_the_patterns() {
    let _turn = THE_TITLE_MODE_TURN
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    // Measured on the binary of v2.0.19: the word "RegEx" is the
    // mode of the patterns, and the built-in variable answers the word.
    let (report, _desktop) = run(concat!(
        "SetTitleMatchMode \"RegEx\"\n",
        "m := A_TitleMatchMode\n",
        "SetTitleMatchMode 2\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("m"),
        Some(&Value::Text("RegEx".into()))
    );
}
#[test]
fn a_hotkey_of_a_suspend_exempt_section_is_exempt() {
    // Measured on the binary of v2.0.19: `#SuspendExempt` covers
    // the hotkeys that come after it, and `#SuspendExempt False` stops
    // covering them; `Suspend 1` turns the state on and `Suspend 0` turns it
    // off. The runner has no keyboard, so the state is what is observable.
    let (report, _desktop) = run(concat!(
        "#SuspendExempt\n",
        "F1::return\n",
        "#SuspendExempt False\n",
        "F2::return\n",
        "Suspend 1\n",
        "a := A_IsSuspended\n",
        "Suspend 0\n",
        "b := A_IsSuspended\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("b"), Some(&Value::Int(0)));
}

#[test]
fn a_suspend_exempt_that_is_not_a_boolean_is_refused() {
    // Measured on the binary of v2.0.19: a value that is not a
    // boolean is the load failure "Parameter #1 invalid.".
    let (report, _desktop) = run("#SuspendExempt Bogus\n");
    assert_eq!(report.error.as_deref(), Some("Parameter #1 invalid."));
}
#[test]
fn the_two_kinds_of_absence_are_told_apart() {
    // Measured on the test suite of KeySharp (the corpus script
    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the result of an
    // access that the mark of the chain passed over is passed over by every
    // access after it -- `holder.Prop?.Inner` has no value and does not fail --
    // and the absent value that the script holds is a failure when it is used:
    // `holder.Prop.Inner` is an `UnsetError`, and so is `x.Inner` of a variable
    // that holds the absent value. The mark turns the absent value of the
    // access it follows into the one that is passed over, so
    // `(holder.Prop?)?.Inner` has no value either.
    let (report, _desktop) = run_in(
        concat!(
            "class Holder {\n",
            "    Prop => unset\n",
            "}\n",
            "h := Holder()\n",
            "v := h.Prop?.Inner\n",
            "MsgBox \"a\" IsSet(v)\n",
            "try {\n",
            "    v := h.Prop.Inner\n",
            "    MsgBox \"no throw 1\"\n",
            "} catch as e {\n",
            "    MsgBox \"b\" Type(e)\n",
            "}\n",
            "v := (h.Prop?)?.Inner\n",
            "MsgBox \"c\" IsSet(v)\n",
            "MsgBox \"d\" (h.Prop?.Inner ?? 12)\n",
            "x := unset\n",
            "try {\n",
            "    v := x.Inner\n",
            "    MsgBox \"no throw 2\"\n",
            "} catch as e {\n",
            "    MsgBox \"e\" Type(e)\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["a0", "bUnsetError", "c0", "d12", "eUnsetError"]
    );
}
#[test]
fn the_parenthesis_is_what_makes_the_mark_a_chain_on_a_value() {
    // Measured on the binary of v2.1-alpha.39: the mark that follows an
    // access tolerates the absent value of that access -- `h.Prop?.Inner`
    // has no value -- and the mark that follows a parenthesis is the chain
    // on a value: `(h?.Prop)?.Inner` reads `h.Prop` as a plain access, and
    // the property that the object literal left out is a `PropertyError`.
    let (report, _desktop) = run_in(
        concat!(
            "h := { Prop: unset }\n",
            "v := h.Prop?.Inner\n",
            "MsgBox \"a\" IsSet(v)\n",
            "try {\n",
            "    v := (h?.Prop)?.Inner\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"b\" Type(e)\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a0", "bPropertyError"]);
}

#[test]
fn the_line_of_the_arguments_of_a_call_is_the_line_of_the_call() {
    // Measured on the test suite of KeySharp (the corpus script
    // `op-null-assign.ahk`) and on the notes of v2.1-alpha: the `A_LineNumber`
    // of the arguments of a call is the line of the call, and not a line of the
    // body that the call ran -- the body leaves its own line behind, and the
    // argument after it has to see the line of the caller.
    let (report, _desktop) = run(concat!(
        "F(a) {\n",
        "    b := a + 1\n",
        "    return b\n",
        "}\n",
        "MsgBox \"b=\" F(1) \" \" A_LineNumber\n",
        "MsgBox \"c=\" A_LineNumber\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["b=2 5", "c=6"]);
}
#[test]
fn a_property_that_holds_a_function_is_called_as_a_method() {
    // Measured on the test suite of KeySharp (the corpus script
    // `class-ownprops.ahk`) and on the notes of v2.1-alpha: a property that holds
    // a function is called as the method of its object -- the descriptor of
    // `DefineProp` holds the getter in `get`, and `o.get()` calls it with `o` as
    // the `this` of the function, so `(this) => 456` answers 456 and a setter
    // that writes a property of `this` writes the object. The v2.0.19 refuses
    // the call with "This value of type ... has no method named get.".
    let (report, _desktop) = run_in(
        concat!(
            "o := { get: (this) => 456, set: (this) => this.b := 789 }\n",
            "MsgBox \"a\" o.get()\n",
            "o.set()\n",
            "MsgBox \"b\" o.b\n",
            "class Kls {\n",
            "    x := 1\n",
            "}\n",
            "k := Kls()\n",
            "k.DefineProp(\"p\", { get: (this) => this.x * 2 })\n",
            "MsgBox \"c\" k.p\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a456", "b789", "c2"]);
}

#[test]
fn v2_1_implicit_maybe_on_coalesce_and_coalesce_assign_for_properties_and_items() {
    // Measured on the binary of v2.1-alpha.39: `o.missing ?? d` and
    // `o.a ??= expr` treat a missing property as unset, initialize it on
    // `??=` and short-circuit the right side when it is already set. An item
    // is not covered by the implicit maybe: a missing key and an unset item
    // answer `UnsetItemError`, and an index out of range answers
    // `IndexError`, whether the operator is `??` or `??=`.
    let (report, _desktop) = run_in(
        concat!(
            "calls := 0\n",
            "Bump() {\n",
            "    global calls\n",
            "    calls += 1\n",
            "    return calls * 10\n",
            "}\n",
            "o := { existing: 1 }\n",
            "MsgBox (o.missing ?? \"d\") \"|\" (o.existing ?? \"d\")\n",
            "o.existing ??= Bump()\n",
            "o.a ??= Bump()\n",
            "o.a ??= Bump()\n",
            "MsgBox o.existing \"|\" o.a \"|\" calls\n",
            "m := Map(\"k1\", 7)\n",
            "MsgBox (m[\"k1\"] ?? \"none\")\n",
            "try {\n",
            "    v := m[\"nope\"] ?? \"none\"\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"a\" e.__Class \"|\" e.Message\n",
            "}\n",
            "m[\"k1\"] ??= Bump()\n",
            "try {\n",
            "    m[\"k2\"] ??= Bump()\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"b\" e.__Class \"|\" e.Message\n",
            "}\n",
            "arr := [unset, 5]\n",
            "try {\n",
            "    v := arr[1] ?? 99\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"c\" e.__Class \"|\" e.Message\n",
            "}\n",
            "try {\n",
            "    arr[1] ??= Bump()\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"d\" e.__Class \"|\" e.Message\n",
            "}\n",
            "try {\n",
            "    arr[3] ??= Bump()\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"e\" e.__Class \"|\" e.Message\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "d|1",
            "1|10|1",
            "7",
            "aUnsetItemError|Item has no value.",
            "bUnsetItemError|Item has no value.",
            "cUnsetItemError|Item has no value.",
            "dUnsetItemError|Item has no value.",
            "eIndexError|Invalid index.",
        ]
    );
}

#[test]
fn v2_1_carries_negated_regex_match_operator_and_v2_refuses_it() {
    let (report, _desktop) = run_in(
        concat!(
            "MsgBox (\"hello 123\" !~= \"\\d+\")\n",
            "MsgBox (\"hello\" !~= \"\\d+\")\n",
            "MsgBox (\"ABC\" !~= \"i)abc\")\n",
            "MsgBox (\"ABC\" !~= \"abc\")\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0", "1", "0", "1"]);
    // v2.0 must continue to reject `!~=` at load time.
    assert!(ahk::parse("x := \"abc\" !~= \"d\"").is_err());
}

#[test]
fn var_unset_warning_does_not_flag_unset_keyword_and_v2_1_type_of_unset() {
    let (report, _desktop) = run_in(
        concat!(
            "#Warn All, StdOut\n",
            "x := 1\n",
            "y := unset\n",
            "MsgBox IsSet(y) \"|\" Type(y?)\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0|unset"]);
    assert!(
        report.warnings.is_empty(),
        "unexpected warnings on unset keyword: {:?}",
        report.warnings
    );

    // Measured on the binary of v2.1-alpha.39: the keyword is not an
    // operand of `is` or of `=`.
    assert!(ahk::parse_with("a := (x is unset)\n", ahk::dialect::v2_1()).is_err());
    assert!(ahk::parse_with("b := (x = unset)\n", ahk::dialect::v2_1()).is_err());
}

#[test]
fn throw_is_a_function_of_the_v2_1_and_not_a_name_of_the_v2() {
    // The v2.1 documentation (alpha.39) lists `Throw` as a function, and a
    // function of a dialect is a value that a script can hold and pass.
    let (report, _desktop) = run_in(
        concat!(
            "f := Throw\n",
            "MsgBox Type(f)\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Func"]);

    // The same name is the statement in both dialects: the word at the
    // head of a line is not the function value.
    let (report, _desktop) = run_in(
        concat!(
            "caught := \"no\"\n",
            "try {\n",
            "    Throw(Error(\"boom\"))\n",
            "} catch {\n",
            "    caught := \"yes\"\n",
            "}\n",
            "MsgBox caught\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["yes"]);

    // The surface of the v2.0.33 stays pure: the word is reserved there.
    assert!(ahk::parse("f := Throw").is_err());
}

#[test]
fn props_is_a_function_of_the_v2_1_and_not_a_name_of_the_v2() {
    let (report, _desktop) = run_in(
        concat!(
            "class Thing {\n",
            "    x := 1\n",
            "}\n",
            "obj := Thing()\n",
            "names := \"\"\n",
            "for name, value in Props(obj) {\n",
            "    names := names name \",\"\n",
            "}\n",
            "MsgBox names\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["x,"]);

    // The v2.0.33 has no such function: the name is not in its table, and
    // the call is refused at run time.
    let (report, _desktop) = run("MsgBox Props(42)\n");
    assert!(!report.ok);
}

#[test]
fn enumerable_false_hides_a_property_and_defineprop_is_a_function_of_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: a descriptor with
    // `Enumerable: false` defines a property that the enumeration does not
    // see, and `DefineProp` is a function as well as a method.
    let (report, _desktop) = run_in(
        concat!(
            "o := {}\n",
            "DefineProp(o, \"shown\", {Value: 1})\n",
            "DefineProp(o, \"hidden\", {Value: 2, Enumerable: false})\n",
            "names := \"\"\n",
            "for p in Props(o)\n",
            "    names := names p \",\"\n",
            "MsgBox names \"|\" o.hidden\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["shown,|2"]);
}

#[test]
fn the_method_form_of_props_is_carried_by_the_v2_1() {
    let (report, _desktop) = run_in(
        concat!(
            "o := {a: 1, b: 2}\n",
            "names := \"\"\n",
            "for p in o.Props()\n",
            "    names := names p \",\"\n",
            "MsgBox names\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a,b,"]);
}

#[test]
fn the_implicit_ahk_module_reaches_the_builtins_of_the_v2_1() {
    let (report, _desktop) = run_in(
        concat!(
            "AHK.MsgBox(\"hello from AHK\")\n",
            "MsgBox AHK.StrLen(\"abcd\")\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hello from AHK", "4"]);

    // The v2 has no module: the name is an unassigned variable.
    let (report, _desktop) = run("AHK.MsgBox(\"hello\")\n");
    assert!(!report.ok);
}

#[test]
fn a_module_value_and_its_aliases_answer_their_names_in_the_v2_1() {
    let module = "F() {\n    return 7\n}\n";

    // `#Import` binds a Module object holding the namespace of the module.
    let (report, _) = run_in_with_module(
        "#Import MyMod\nm := MyMod\nMsgBox m.F()\n",
        "MyMod",
        module,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);

    // `as Alias` binds the namespace under another name, which the parser
    // knows as a module prefix before it reads the script.
    let (report, _) = run_in_with_module_alias(
        "#Import MyMod as Alias\nMsgBox Alias.F()\n",
        "MyMod",
        module,
        "Alias",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);

    // A wildcard imports every name of the module into the script.
    let (report, _) = run_in_with_module(
        "#Import MyMod { * }\nMsgBox F()\n",
        "MyMod",
        module,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);

    // One name may be imported under another name.
    let (report, _) = run_in_with_module(
        "#Import MyMod { F as G }\nMsgBox G()\n",
        "MyMod",
        module,
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);

    // Measured on the binary of v2.1-alpha.39: `Module` is a class, and a
    // class cannot be called -- the namespace of a module comes from
    // `#Import`, not from a call of the class.
    let (report, _) = run_in(
        concat!(
            "try {\n",
            "    m := Module(\"MyMod\")\n",
            "    MsgBox Type(m)\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["MethodError|This value of type \"Class\" has no method named \"Call\"."]
    );
}

/// The `A_LineFile` of the statements of a module answers the file of the
/// module.
///
/// Measured on the binary of v2.1-alpha.40 (2026-12-20): a `#Import`ed file
/// answers its own path for `A_LineFile` -- both while the body of the
/// module runs and inside a function of the module that the script calls
/// later -- and not the path of the script. This is the guard that keeps a
/// library such as UIA.ahk from starting its viewer when a script imports
/// it (`if A_LineFile = A_ScriptFullPath`).
#[test]
fn the_line_file_of_a_module_of_the_v2_1_is_the_file_of_the_module() {
    let _modules = the_modules_of_a_test();
    ahk::modules::clear();
    ahk::modules::register("MyMod");
    let module_source = "class Stub {\n    static Get() {\n        return A_LineFile = A_ScriptFullPath\n    }\n}\n";
    let mut desktop = Fake::default();
    let statements = ahk::parse_with(
        "#Import MyMod { Stub }\nFileAppend(Stub.Get() ? \"same\" : \"own\", \"*\")\n",
        ahk::dialect::v2_1(),
    )
    .expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2_1())
        .with_module("MyMod", module_source)
        .with_module_file("MyMod", "C:\\the-lib\\MyMod.ahk")
        .run(&statements);
    ahk::modules::clear();
    assert!(report.ok, "{:?}", report.error);
    // The method of the module answers the file of the module, and the
    // body of the module runs under the same file.
    assert_eq!(report.output, vec!["own"]);
}

#[test]
fn import_export_passes_a_modules_names_to_the_next_module_in_the_v2_1() {
    // alpha.17: `#Import Export X {*}` marks the names of X as exported by
    // the module that imports them, so a module that imports that one can
    // reach them as its own members.
    let base = "F() {\n    return 7\n}\nx := 5\n";
    let (report, _) = run_in_with_modules(
        "#Import Mid\nMsgBox Mid.F() \"|\" Mid.x\n",
        &[("Mid", "#Import Export Base {*}\n"), ("Base", base)],
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7|5"]);

    // A list passes on only the names it names.
    let (report, _) = run_in_with_modules(
        "#Import Mid\nMsgBox Mid.F()\n",
        &[
            ("Mid", "#Import Export Base { F }\n"),
            ("Base", base),
        ],
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);

    // The v2 has no module directives at all: it refuses the line when it
    // loads the script, before any module would be read.
    let error = ahk::parse_with(
        "#Import Export Base {*}\nMsgBox 1\n",
        ahk::dialect::v2(),
    )
    .expect_err("the v2 refuses the directive");
    assert!(error.message.contains("recognized action"), "{error:?}");
}

#[test]
fn a_module_runs_its_top_level_statements_on_the_first_reference_in_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: a module's top-level
    // statements run once, the first time one of its names is used.
    let (report, _) = run_in_with_module(
        "MsgBox MyMod.x\nMsgBox MyMod.x\n",
        "MyMod",
        "x := 5\nMsgBox \"module ran\"\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["module ran", "5", "5"]);

    // The first call of a function of the module runs it too.
    let (report, _) = run_in_with_module(
        "MsgBox MyMod.F()\nMsgBox MyMod.F()\n",
        "MyMod",
        concat!("MsgBox \"module ran\"\n", "F() {\n    return 7\n}\n"),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["module ran", "7", "7"]);
}

#[test]
fn the_requires_compatibility_mode_selects_the_v2_0_semantics_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: a `#Requires AutoHotkey`
    // whose version 2.0.x also meets sets the compatibility mode, and the
    // mode no longer selects the semantics of the return -- a function that
    // reaches its closing brace answers a blank text in both modes.
    let script = concat!(
        "#Requires AutoHotkey 2.0\n",
        "F(x) {\n",
        "    if x\n",
        "        return 5\n",
        "}\n",
        "MsgBox IsSet(F(0))\n",
    );
    let (report, _) = run_in(script, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);

    // A requirement that only a 2.1 pre-release meets enables true v2.1
    // mode, where reaching the closing brace without returning a value
    // yields `unset` (`IsSet(F(0)) == 0`), as measured on v2.1-alpha.40
    // (`#Requires AutoHotkey >=2.1-alpha`). The requirement of the release
    // itself (`AutoHotkey 2.1`) refuses the alpha -- measured on the same
    // binary, which answers "This script requires AutoHotkey 2.1." for it.
    let script = script.replace("#Requires AutoHotkey 2.0", "#Requires AutoHotkey >=2.1-alpha");
    let (report, _) = run_in(&script, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);

    // The keyword is not an operand of `is` in either mode.
    assert!(ahk::parse_with("MsgBox (F(0) is unset)\n", ahk::dialect::v2_1()).is_err());

    // The arity of `Type()` follows the dialect and not the mode: the call
    // with no parameter answers `unset` in the compatibility mode as well.
    let (report, _) = run_in(
        "#Requires AutoHotkey 2.0\nMsgBox Type()\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["unset"]);
}

#[test]
fn obj_create_with_data_ptr_and_the_unset_of_obj_get_data_ptr_in_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: `ObjCreateWithDataPtr` is
    // the function form of `Struct.At`, and `ObjGetDataPtr` answers unset
    // for an object that borrows no address.
    let (report, _desktop) = run_in(
        concat!(
            "n := Int32(42)\n",
            "p := ObjCreateWithDataPtr(Int32, n.Ptr)\n",
            "FileAppend (ObjGetDataPtr(p) = n.Ptr) \",\" IsSet(ObjGetDataPtr({})), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1,0"]);

    // A class that is not a struct is refused by the tree; the reference
    // answers an object of that class, whose `Ptr` is not a property of it
    // (measured on the binary of v2.1-alpha.39, not carried). The v2 still
    // has no name for either function.
    let (report, _desktop) = run_in(
        "p := ObjCreateWithDataPtr(Map, 0)\n",
        ahk::dialect::v2_1(),
    );
    assert!(!report.ok);
    let (report, _desktop) = run("MsgBox Type(ObjGetDataPtr)\n");
    assert!(!report.ok, "the v2 has no such name");
}

#[test]
fn define_prop_pack_caps_the_alignment_of_a_typed_field_in_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: `DefineProp` on a struct
    // class prototype may name `Type`, `Pack` and `Offset`. The pack of a
    // typed field caps its alignment, so two fields of eight bytes take
    // five together with pack one.
    let (report, _) = run_in(
        concat!(
            "struct PACKED {\n}\n",
            "DefineProp(PACKED.Prototype, 'x', {type: Int8, pack: 1})\n",
            "DefineProp(PACKED.Prototype, 'y', {type: Int32, pack: 1})\n",
            "p := PACKED(7, 9)\n",
            "FileAppend p.Size \",\" p.x \",\" p.y, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5,7,9"]);

    // Without a pack the natural alignment of the fields is kept.
    let (report, _) = run_in(
        concat!(
            "struct NATURAL {\n}\n",
            "DefineProp(NATURAL.Prototype, 'x', {type: Int8})\n",
            "DefineProp(NATURAL.Prototype, 'y', {type: Int32})\n",
            "FileAppend NATURAL().Size, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["8"]);

    // The pack values the binary accepts are the ones of #StructPack.
    let (report, _) = run_in(
        concat!(
            "struct BAD {\n}\n",
            "DefineProp(BAD.Prototype, 'x', {type: Int8, pack: 3})\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(!report.ok);
}

#[test]
fn num_get_and_num_put_take_the_numeric_struct_classes_in_the_v2_1() {
    // The alpha.34 change lets the numeric struct classes name the type of
    // NumGet and NumPut, the same way the older native type names do.
    let (report, _desktop) = run_in(
        concat!(
            "b := Buffer(8)\n",
            "NumPut(\"Int32\", 7, b, 0)\n",
            "FileAppend NumGet(b, 0, \"Int32\"), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);

    // The v2 keeps its own set of type names.
    let (report, _desktop) = run("b := Buffer(8)\nNumGet(b, 0, \"Int32\")\n");
    assert!(!report.ok);
}

#[test]
fn blank_unset_of_builtins_with_no_documented_answer_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: `GuiFromHwnd` of a handle
    // that is not a window answers an empty text in the v2.1 mode as well,
    // so `IsSet` is one and `Type` is `String` in both dialects.
    let (report, _desktop) = run_in(
        "r := GuiFromHwnd(999999)\nMsgBox IsSet(r) \"|\" Type(r)\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|String"]);

    let (report, _desktop) = run("r := GuiFromHwnd(999999)\nMsgBox IsSet(r) \"|\" Type(r)\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|String"]);
}

#[test]
fn multiple_initializer_declarations_are_one_expression_in_the_v2_1() {
    // The alpha.3 change: `global a := 1, b := 2` is one declaration whose
    // initializers run in order, as a single expression.
    let (report, _desktop) = run_in(
        "F() {\n    local a := 1, b := a + 1\n    return a \",\" b\n}\nMsgBox F()\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1,2"]);
}

#[test]
fn an_item_key_that_is_not_a_number_is_a_type_error_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: a key that is not a number
    // or a text answers `IndexError` with `Invalid index.` in the v2.1
    // mode, the way the v2 does.
    let (report, _desktop) = run_in(
        "a := [1, 2]\nb := {}\ntry {\n    v := a[b]\n} catch as e {\n    MsgBox e.__Class \"|\" e.Message\n}\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["IndexError|Invalid index."]);
}

#[test]
fn an_import_inside_a_function_binds_in_that_scope_in_the_v2_1() {
    // The alpha.21/33 form: an import written inside a function binds the
    // module in the scope of the function, not in the globals of the script.
    let (report, _desktop) = run_in_with_module(
        concat!(
            "F() {\n",
            "    #Import MyMod\n",
            "    return MyMod.F()\n",
            "}\n",
            "MsgBox F()\n",
        ),
        "MyMod",
        "F() {\n    return 7\n}\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);
}

#[test]
fn a_structured_array_gives_an_address_where_a_pointer_is_expected_in_the_v2_1() {
    let (report, _desktop) = run_in(
        "T := Int32[3]\na := T()\nFileAppend Type(T) \"|\" Type(a) \"|\" (a.Ptr != 0) \"|\" a[1], \"*\"\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Class|Int32[3]|1|0"]);
}

#[test]
fn a_script_may_define_a_ptr_subclass_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: a class that extends
    // `Struct.Ptr` is refused at the load -- the base class is invalid.
    let error = ahk::parse_with(
        concat!(
            "class MyPtr extends Struct.Ptr {\n",
            "}\n",
            "n := Int32(42)\n",
            "p := MyPtr(n.Ptr)\n",
        ),
        ahk::dialect::v2_1(),
    )
    .expect_err("the base class is refused");
    assert_eq!(error.message, "Invalid base class.");
}

#[test]
fn a_module_variable_can_be_referenced_in_the_v2_1() {
    // The alpha.33 form: `&Module.Var` gives a reference to the qualified
    // name of the variable of the module.
    let (report, _desktop) = run_in_with_module(
        "MsgBox Type(&MyMod.Var)\n",
        "MyMod",
        "Var := 5\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["VarRef"]);
}

#[test]
fn a_virtual_reference_to_an_item_and_a_dereference_work_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: `&obj[i]` is refused at the
    // load -- the `&` of an item requires a variable.
    let error = ahk::parse_with("a := [3, 4]\nr := &a[2]\n", ahk::dialect::v2_1())
        .expect_err("the reference of an item is refused");
    assert_eq!(error.message, "\"&\" requires a variable.");
}

#[test]
fn object_ref_and_module_ref_are_methods_in_the_v2_1() {
    // The alpha.10/33 forms: `Object.__Ref` is the method behind `&x.y`,
    // and `Module.__Ref` gives a VarRef to a qualified module variable.
    let (report, _desktop) = run_in(
        concat!(
            "o := {a: 3}\n",
            "r := o.__Ref(\"a\")\n",
            "FileAppend r.__Value, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3"]);
}

#[test]
fn virtual_references_read_and_write_a_property_in_the_v2_1() {
    // The alpha.10 virtual references: `&obj.prop` names the place, and
    // reading or writing through `__Value` reaches the property of the
    // target. The v2 refuses the reference of a property at the load.
    let (report, _desktop) = run_in(
        concat!(
            "o := {a: 3}\n",
            "r := &o.a\n",
            "FileAppend r.__Value \",\" o.a, \"*\"\n",
            "r.__Value := 9\n",
            "FileAppend o.a, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3,3", "9"]);

    assert!(ahk::parse_with("o := {a: 3}\nr := &o.a\n", ahk::dialect::v2()).is_err());
}

#[test]
fn an_empty_array_item_deleted_in_the_v2_1_answers_unset() {
    // Measured on the binary of v2.1-alpha.39: deleting a place that has
    // no value answers an empty text in the v2.1 mode as well, so `IsSet`
    // is one and `Type` is `String` in both dialects.
    let (report, _desktop) = run_in(
        "a := [1, unset]\nb := a.Delete(2)\nMsgBox IsSet(b) \"|\" Type(b)\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|String"]);

    let (report, _desktop) = run("a := [1, unset]\nb := a.Delete(2)\nMsgBox IsSet(b) \"|\" Type(b)\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|String"]);
}

#[test]
fn get_own_prop_desc_reports_the_typed_descriptor_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: a typed property cannot be
    // added to a plain object -- the call answers `Cannot add typed
    // property.`, in the tree as in the reference.
    let (report, _desktop) = run_in(
        concat!(
            "o := {}\n",
            "o.DefineProp(\"x\", {Type: Int32, Pack: 1})\n",
            "d := o.GetOwnPropDesc(\"x\")\n",
            "MsgBox (d.Type = Int32) \"|\" d.Pack\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(!report.ok);
    assert!(
        report
            .error
            .as_ref()
            .is_some_and(|error| error.contains("Cannot add typed property.")),
        "{:?}",
        report.error
    );
}

#[test]
fn the_prototype_of_a_struct_is_read_only_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: a write to a name on the
    // prototype of a struct class is accepted -- the name that is not a
    // field does not change the layout.
    let (report, _desktop) = run_in(
        concat!(
            "struct P {\n",
            "    x : Int32\n",
            "}\n",
            "try {\n",
            "    P.Prototype.newName := 5\n",
            "    MsgBox \"written\"\n",
            "} catch as e {\n",
            "    MsgBox e.Message\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["written"]);
}

#[test]
fn cloning_an_object_with_typed_properties_throws_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: the prototype of a struct
    // class has no `Clone` -- the call answers a `MethodError`, in the tree
    // as in the reference.
    let (report, _desktop) = run_in(
        concat!(
            "struct POINT {\n",
            "}\n",
            "DefineProp(POINT.Prototype, \"x\", {type: Int32})\n",
            "p := POINT()\n",
            "try {\n",
            "    c := POINT.Prototype.Clone()\n",
            "    MsgBox \"cloned\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["MethodError"]);
}

#[test]
fn mouse_get_pos_throws_an_os_error_in_the_v2_1() {
    // The alpha.9 change: when the position cannot be determined, the call
    // throws OSError in the v2.1 so a script can catch it. The v2 keeps the
    // plain failure of the desktop.
    let script = concat!(
        "try {\n",
        "    MouseGetPos(&X, &Y)\n",
        "} catch as e {\n",
        "    MsgBox e.__Class\n",
        "}\n",
    );
    let mut desktop = Fake {
        mouse_fails: true,
        ..Fake::default()
    };
    let (report, _) = run_on_in(script, &mut desktop, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["OSError"]);

    let mut desktop = Fake {
        mouse_fails: true,
        ..Fake::default()
    };
    let (report, _) = run_on_in(script, &mut desktop, ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Error"]);
}

#[test]
fn the_v2_1_carries_the_data_pointer_functions_of_a_struct() {
    // The official v2.1 adds `ObjGetDataSize`, `ObjSetDataPtr` and
    // `ObjGetDataPtr` beside `ObjCreateWithDataPtr`. The tree answers them
    // for the structs behind the gate.
    let (report, _desktop) = run_in(
        concat!(
            "n := Int32(42)\n",
            "m := Int32(9)\n",
            "p := ObjCreateWithDataPtr(Int32, n.Ptr)\n",
            "FileAppend ObjGetDataSize(n) \",\" (ObjGetDataPtr(p) = n.Ptr), \"*\"\n",
            "ObjSetDataPtr(p, m.Ptr)\n",
            "FileAppend (p.Ptr = m.Ptr), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["4,1", "1"]);

    // The v2 has none of these three names.
    let (report, _desktop) = run("MsgBox ObjGetDataSize\n");
    assert!(!report.ok);
}

#[test]
fn error_show_writes_the_error_to_the_report_in_the_v2_1() {
    // Measured on the notes of v2.1-alpha: `Error.Show` shows the error to
    // the person watching. Without a dialog the tree writes the text to
    // the report, the way it writes the text of a `MsgBox`.
    let (report, _desktop) = run_in(
        concat!(
            "e := Error(\"something happened\")\n",
            "e.Show()\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["something happened"]);
}

#[test]
fn the_implicit_maybe_answers_the_default_of_a_missing_property_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: the `??` of a property that
    // is not there carries an implicit maybe on the final lookup, so the
    // right side is the answer and no PropertyError is raised. An item is
    // not covered by it: an object with no `__Item` answers the
    // `PropertyError` of the item.
    let (report, _desktop) = run_in(
        concat!(
            "o := {}\n",
            "MsgBox (o.missing ?? \"d\")\n",
            "try {\n",
            "    v := o[5] ?? \"i\"\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "d",
            "PropertyError|This value of type \"Object\" has no property named \"__Item\"."
        ]
    );

    // The coalescing assignment initializes the missing property too.
    let (report, _desktop) = run_in(
        "o := {}\no.a ??= 5\nMsgBox o.a\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5"]);

    // The v2 has no `??` at all.
    assert!(ahk::parse("MsgBox (o.missing ?? \"d\")\n").is_err());
}

#[test]
fn a_parameter_default_may_be_as_long_as_the_script_writes_it() {
    // Measured on the notes of v2.1-alpha: the old limit on the length of
    // the text of a parameter default is gone. The tree keeps the whole
    // text the script wrote, in both dialects.
    let text = "a".repeat(5000);
    let source = format!("F(s := \"{text}\") {{\n    return StrLen(s)\n}}\nMsgBox F()\n");
    let (report, _desktop) = run_in(&source, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5000"]);
}

#[test]
fn hotif_answers_the_previous_condition_in_the_v2_1() {
    // Measured on the notes of v2.1-alpha: `HotIf` answers the condition
    // that was in force before the call, the value `A_HotIf` had.
    //
    // Measured on the binary of v2.1-alpha.39: the answer is the function of
    // the condition and not the name of it -- `Type(previous)` is `Func` and
    // `previous.Name` is `F1`, and the two are the same object -- and the
    // callback of a `HotIf` takes exactly one parameter: a function that
    // takes none or two is the `ValueError` "Invalid callback function.", so
    // the two callbacks of this script take one parameter each.
    let (report, _desktop) = run_in(
        concat!(
            "F1(a) {\n    return 1\n}\n",
            "F2(a) {\n    return 2\n}\n",
            "HotIf(F1)\n",
            "before := A_HotIf\n",
            "previous := HotIf(F2)\n",
            "FileAppend Type(before) \",\" before.Name \",\" Type(previous) \",\" previous.Name \",\" (previous = before) \",\" Type(A_HotIf) \",\" A_HotIf.Name \",\" (A_HotIf != before), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );

    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Func,F1,Func,F1,1,Func,F2,1"]);
}

#[test]
fn the_v2_1_reads_the_modifiers_of_a_shortcut_key() {
    // Measured on the source of the alpha: a bare key of the v2.1 is a
    // Ctrl+Alt combination, while the v2 hands the spelling to the shell.
    let source = concat!(
        "FileCreateShortcut \"t\", \"a.lnk\", \"\", \"\", \"\", \"\", \"a\"\n",
        "MsgBox \"done\"\n",
    );
    let (report, desktop) = run_in(source, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["done"]);
    assert_eq!(
        desktop.calls,
        vec![("create-shortcut".to_string(), "a.lnk|^!a".to_string())]
    );

    let (report, desktop) = run_in(source, ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["done"]);
    assert_eq!(
        desktop.calls,
        vec![("create-shortcut".to_string(), "a.lnk|a".to_string())]
    );
}

#[test]
fn the_v2_1_tray_set_icon_reaches_the_main_window() {
    // Measured on the source of the alpha (`source/script.cpp:960-969`):
    // the v2.1 gives the icon of the script to its main window before the
    // tray takes it, and the v2 leaves the window alone.
    let source = "TraySetIcon \"the.ico\", 2\nMsgBox A_IconNumber\n";
    let (report, desktop) = run_in(source, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    assert_eq!(
        desktop.calls,
        vec![
            ("load-picture".to_string(), "the.ico".to_string()),
            ("main-window-icon".to_string(), "the.ico|2".to_string()),
            ("tray-icon".to_string(), "the.ico".to_string()),
        ]
    );

    let (report, desktop) = run_in(source, ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
    assert_eq!(
        desktop.calls,
        vec![
            ("load-picture".to_string(), "the.ico".to_string()),
            ("tray-icon".to_string(), "the.ico".to_string()),
        ]
    );
}

#[test]
fn the_module_directives_are_known_to_the_v2_1_and_say_what_is_not_carried() {
    assert!(ahk::parse_with("#Module MyMod\n", ahk::dialect::v2_1()).is_ok());
    // Measured on the binary of v2.1-alpha.39: a `#Module` in a script that
    // the runner reads as one file runs -- the directive names the module
    // of the file, and the script has nothing to refuse.
    let (report, _desktop) = run_in("#Module MyMod\n", ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    // An import of a module the runner did not read says that it is not
    // there, and a module that was read is bound to its functions.
    let (report, _desktop) = run_in("#Import MyMod\n", ahk::dialect::v2_1());
    assert!(!report.ok);
    assert!(
        report.error.unwrap_or_default().contains("Module not found"),
        "the import says that the module was not read"
    );
    // The v2 does not know the directive at all.
    assert!(ahk::parse("#Module MyMod\n").is_err());
}

#[test]
fn the_v2_1_adds_the_functions_and_variables_it_documents_beside_the_ks() {
    let (report, _desktop) = run_in(
        concat!(
            "MsgBox Type(ATan2)\n",
            "MsgBox Type(WinGetAlwaysOnTop)\n",
            "MsgBox Type(WinGetEnabled)\n",
            "MsgBox A_HotIf\n",
            "MsgBox A_KeybdHookInstalled \"|\" A_MouseHookInstalled\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Func", "Func", "Func", "", "0|0"]);

    // The v2.0.33 has none of these names.
    let (report, _desktop) = run("MsgBox Type(ATan2)\n");
    assert!(!report.ok);
    let (report, _desktop) = run("MsgBox A_HotIf\n");
    assert!(!report.ok);
}

#[test]
fn the_v2_1_edit_takes_an_optional_file_name() {
    // Upstream v2.1-alpha.1 added an optional `Filename` parameter to
    // `Edit()`: the named file is opened with the editor of the machine.
    // The fake records the path the desktop was asked to open.
    let (report, desktop) = run_in("Edit(\"notes.txt\")\n", ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("edit".to_string(), "notes.txt".to_string())]
    );

    // With no name, the file of the script is the one the v2 opened.
    let source = "Edit()\n";
    let mut desktop = Fake::default();
    let statements = ahk::parse_with(source, ahk::dialect::v2_1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2_1())
        .with_script_path("script.ahk")
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        desktop.calls,
        vec![("edit".to_string(), "script.ahk".to_string())]
    );

    // The v2 still takes no parameter at all.
    assert!(ahk::parse_with("Edit(\"notes.txt\")", ahk::dialect::v2()).is_err());
}

#[test]
fn the_v2_1_mode_returns_unset_when_a_function_with_a_return_reaches_its_brace() {
    // Measured on the binary of v2.1-alpha.39: a function that reaches its
    // closing brace answers a blank text, whether or not it ever names a
    // `return` of a value, so `IsSet` is one in the v2.1 mode as well.
    let (report, _desktop) = run_in(
        concat!(
            "F(x) {\n",
            "    if x\n",
            "        return 1\n",
            "}\n",
            "G() {\n",
            "}\n",
            "r := F(0)\n",
            "s := G()\n",
            "MsgBox IsSet(r) \"|\" IsSet(s)\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|1"]);

    // The v2 always answers the blank, whether the function can return a
    // value or not.
    let (report, _desktop) = run(concat!(
        "F(x) {\n",
        "    if x\n",
        "        return 1\n",
        "}\n",
        "r := F(0)\n",
        "MsgBox IsSet(r)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_requirement_inside_a_function_does_not_set_the_mode() {
    // Measured on the binary of v2.1-alpha.39: a `#Requires` inside a
    // function body is checked when the script loads, and it does not set
    // the compatibility mode of the module's global code -- the mode is
    // read from the top-level directives before the run starts. The
    // function that reaches its closing brace answers a blank text in the
    // v2.1 mode as well, so both dialects answer `String` here.
    let nested = concat!(
        "F() {\n",
        "    #Requires AutoHotkey 2.0\n",
        "}\n",
        "F()\n",
        "G(x) {\n",
        "    if x\n",
        "        return 5\n",
        "}\n",
        "FileAppend Type(G(0)), \"*\"\n",
    );
    for (dialect, answer) in [
        (ahk::dialect::v2(), "String"),
        (ahk::dialect::v2_1(), "String"),
    ] {
        let (report, _desktop) = run_in(nested, dialect);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec![answer], "{:?}", report.error);
    }
    // A requirement at the top of the main module still sets the v2.0
    // mode of the gate: the same function answers a blank text there.
    let (report, _desktop) = run_in(
        concat!(
            "#Requires AutoHotkey 2.0\n",
            "G(x) {\n",
            "    if x\n",
            "        return 5\n",
            "}\n",
            "FileAppend Type(G(0)), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["String"]);
}

#[test]
fn the_arrow_tail_carries_the_blank_unset_in_the_v2_1() {
    // Measured on the binary of v2.1-alpha.39: a function with no return
    // value answers a blank text, and a fat arrow whose body calls it
    // passes that text to its own caller -- `IsSet` is one in the v2.1
    // mode as well.
    let (report, _desktop) = run_in(
        concat!(
            "F() {\n",
            "}\n",
            "G() => F()\n",
            "MsgBox IsSet(F()) \"|\" IsSet(G())\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|1"]);

    // The v2.0 compatibility mode answers the same empty text, and so does
    // the arrow that calls it.
    let (report, _desktop) = run_in(
        concat!(
            "#Requires AutoHotkey 2.0\n",
            "F() {\n",
            "}\n",
            "G() => F()\n",
            "MsgBox IsSet(F()) \"|\" IsSet(G())\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|1"]);
}

#[test]
fn a_return_of_unset_is_not_translated_in_the_v2_0_mode() {
    // Measured on the binary of v2.1-alpha.39: the note of the alpha.29 --
    // "If a function or property called from v2.0 mode returns blank-unset,
    // it is translated to \"\" (an empty string)" -- is not what the binary
    // does for an explicit `return unset` and for a built-in that has no
    // answer. The value of such a call is not a value, and reading it is the
    // `UnsetError` "No value was returned." in the compatibility mode as
    // well as in the mode of the v2.1.
    for head in ["#Requires AutoHotkey 2.0\n", ""] {
        let script = format!(
            "{head}F() {{\n    return unset\n}}\ntry {{\n    r := F()\n    MsgBox \"in\"\n}} catch as e {{\n    MsgBox e.__Class \"|\" e.Message\n}}\n"
        );
        let (report, _desktop) = run_in(&script, ahk::dialect::v2_1());
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(
            report.output,
            vec!["UnsetError|No value was returned."],
            "{head}"
        );
    }
    // A built-in that has no answer is the same failure in the mode of the
    // v2.0.
    let (report, _desktop) = run_in(
        concat!(
            "#Requires AutoHotkey 2.0\n",
            "try {\n",
            "    s := ObjGetDataPtr({})\n",
            "    MsgBox \"in\"\n",
            "} catch as e {\n",
            "    MsgBox e.__Class \"|\" e.Message\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["UnsetError|No value was returned."]);
    // `IsSet` reads the value of the call and answers zero in both modes.
    for head in ["#Requires AutoHotkey 2.0\n", ""] {
        let script = format!("{head}F() {{\n    return unset\n}}\nMsgBox IsSet(F())\n");
        let (report, _desktop) = run_in(&script, ahk::dialect::v2_1());
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec!["0"], "{head}");
    }
    // A body that reaches its closing brace still answers the empty text in
    // both modes: that is the return of no value, and not the `unset` one.
    for head in ["#Requires AutoHotkey 2.0\n", ""] {
        let script = format!("{head}F() {{\n}}\nr := F()\nMsgBox IsSet(r) \"|\" Type(r)\n");
        let (report, _desktop) = run_in(&script, ahk::dialect::v2_1());
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec!["1|String"], "{head}");
    }
}

#[test]
fn type_without_a_parameter_answers_unset_in_the_v2_1() {
    let (report, _desktop) = run_in("MsgBox Type()\n", ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["unset"]);

    // The v2 keeps the arity of the binary and refuses the call at load.
    let refusal = ahk::parse("MsgBox Type()\n").expect_err("the v2 refuses it");
    assert!(
        refusal.message.contains("Too few parameters"),
        "{}",
        refusal.message
    );
}

#[test]
fn a_required_parameter_may_follow_an_optional_one_in_the_v2_1() {
    let (report, _desktop) = run_in(
        concat!(
            "F(a?, b) {\n",
            "    return (IsSet(a) ? a : \"none\") \"|\" b\n",
            "}\n",
            "MsgBox F(, \"B\")\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["none|B"]);

    assert!(ahk::parse("F(a?, b) {\n    return b\n}\n").is_err());
}

#[test]
fn array_and_map_get_answer_unset_in_the_v2_1_mode() {
    // Measured on the binary of v2.1-alpha.39: `Array.Get` of an index that
    // is not there answers `IndexError` with `Invalid index.`, and
    // `Map.Get` of a key that is not there answers `UnsetItemError` with
    // `Item has no value.` -- neither answers the absent value.
    let (report, _desktop) = run_in(
        concat!(
            "a := [1, 2]\n",
            "m := Map(\"x\", 1)\n",
            "try {\n",
            "    r := a.Get(9)\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"a\" e.__Class \"|\" e.Message\n",
            "}\n",
            "try {\n",
            "    s := m.Get(\"missing\")\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"b\" e.__Class \"|\" e.Message\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "aIndexError|Invalid index.",
            "bUnsetItemError|Item has no value."
        ]
    );

    // The v2 still throws for an index or a key that is not there.
    let (report, _desktop) = run("MsgBox [1, 2].Get(9)\n");
    assert!(!report.ok);
}

#[test]
fn a_function_definition_is_an_expression_of_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: the definition may be
    // written inside a parenthesis, and the parenthesis may be called at
    // once.
    let (report, _desktop) = run_in(
        concat!(
            "x := (f() {\n",
            "    return 5\n",
            "})()\n",
            "MsgBox x\n",
            "MsgBox f()\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5", "5"]);

    // The v2.0.33 refuses the brace inside the expression.
    assert!(ahk::parse("x := (f() {\n    return 5\n})()\n").is_err());
}

#[test]
fn an_anonymous_function_definition_is_an_expression_of_the_v2_1() {
    // Measured on the source of v2.1-alpha.39: the definition may have no
    // name, and the parenthesis may call it at once. The tree gives the
    // nameless definition a name of its own, the way it finds the named one.
    let (report, _desktop) = run_in(
        concat!(
            "x := (() {\n",
            "    return 5\n",
            "})()\n",
            "MsgBox x\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5"]);

    // The fat arrow of a parenthesis is a lambda of v2, and the parenthesis
    // that follows calls it at once: `(() => 7)()` answers 7.
    let (report, _desktop) = run_in("MsgBox (() => 7)()\n", ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7"]);

    // Two anonymous definitions live side by side, each under its own name.
    // The body of a definition begins on the line of the brace that opens it.
    let (report, _desktop) = run_in(
        concat!(
            "x := (() {\n",
            "    return 1\n",
            "})()\n",
            "y := (() {\n",
            "    return 2\n",
            "})()\n",
            "MsgBox x \",\" y\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1,2"]);

    // The v2.0.33 refuses the brace inside the expression.
    assert!(ahk::parse("x := (() { return 5 })()\n").is_err());
}

#[test]
fn the_unset_keyword_does_not_raise_a_var_unset_warning() {
    // Measured on the binary of v2.1-alpha.39: the keyword is not an
    // operand of `is`, so the name that holds it is read with `Type(x?)`.
    let (report, _desktop) = run_in("x := unset\nMsgBox Type(x?)\n", ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["unset"]);
    assert!(
        report.warnings.is_empty(),
        "{:?}",
        report.warnings
    );
    assert!(ahk::parse_with("x := unset\nMsgBox (x is unset)\n", ahk::dialect::v2_1()).is_err());
}

#[test]
fn a_setter_accepts_an_unset_value_in_the_v2_1() {
    let (report, _desktop) = run_in(
        concat!(
            "class C {\n",
            "    stored := 0\n",
            "    p {\n",
            "        set {\n",
            "            this.stored := IsSet(value) ? 1 : 0\n",
            "        }\n",
            "    }\n",
            "}\n",
            "inst := C()\n",
            "inst.p := unset\n",
            "MsgBox inst.stored\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0"]);
}

#[test]
fn a_numeric_struct_makes_a_structured_array_in_the_v2_1() {
    let (report, _desktop) = run_in(
        concat!(
            "T := Int32[3]\n",
            "a := T()\n",
            "a[1] := 7\n",
            "a[2] := 9\n",
            "FileAppend a[1] \",\" a[2] \" size=\" ObjGetDataSize(a) \" len=\" a.Length \" is=\" (a is T) \",\" (a is Struct.Array), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7,9 size=12 len=3 is=1,1"]);

    let (report, _desktop) = run_in(
        concat!(
            "a := Struct.Array(Int32, 2)()\n",
            "a[2] := 5\n",
            "FileAppend a[2] \" size=\" ObjGetDataSize(a), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5 size=8"]);
}

#[test]
fn struct_ptr_boxes_an_address_in_the_v2_1() {
    // Official upstream C++ (`source/script_object.cpp`, `Object::StructPtrInvoke`,
    // `GetBoxedPointer`, `SetBoxedPointer`, `StructClass_At`):
    // - `Struct.At(addr)` / `Point.At(addr)` creates a struct view at `addr`
    //   whose `.Ptr == addr`.
    // - `Struct.Ptr(addr)` / `Point.Ptr(val)` creates a boxed pointer with
    //   `p.Value` holding the raw `IntPtr` address and `p.__Value` returning
    //   `unset` when null or a boxed struct view over `p.Value`.
    // - Writing `p.__Value` accepts a matching struct instance, `unset` (0),
    //   another pointer struct, or a `Struct.Array`, and throws `TypeError`
    //   for plain integers or incompatible types.
    let (report, _desktop) = run_in(
        concat!(
            "struct Point {\n",
            "    x : Int32, y : Int32\n",
            "}\n",
            "struct Node {\n",
            "    next : Point.Ptr\n",
            "}\n",
            "pt := Point(11, 22)\n",
            "at := Point.At(pt.Ptr)\n",
            "p := Point.Ptr()\n",
            "null_set := IsSet(p.__Value)\n",
            "p.__Value := pt\n",
            "v1 := p.__Value.x \",\" p.__Value.y\n",
            "p2 := Point.Ptr()\n",
            "p2.__Value := p\n",
            "v2 := (p2.Value = pt.Ptr) \",\" p2.__Value.y\n",
            "arr := Point[2]()\n",
            "p.__Value := arr\n",
            "v3 := (p.Value = arr.Ptr)\n",
            "p.__Value := unset\n",
            "v4 := p.Value \",\" IsSet(p.__Value)\n",
            "bad := \"none\"\n",
            "try {\n",
            "    p.__Value := 12345\n",
            "} catch as e {\n",
            "    bad := \"threw\"\n",
            "}\n",
            "nd := Node()\n",
            "f0 := IsSet(nd.next)\n",
            "nd.next := pt\n",
            "f1 := nd.next.x \",\" nd.next.y\n",
            "nd.next := unset\n",
            "f2 := IsSet(nd.next)\n",
            "FileAppend (at.Ptr = pt.Ptr) \"|\" at.x \"|\" null_set \"|\" v1 \"|\" v2 \"|\" v3 \"|\" v4 \"|\" bad \"|\" f0 \"|\" f1 \"|\" f2, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1|11|0|11,22|1,22|1|0,0|threw|0|11,22|0"]);
}

#[test]
fn assigning_unset_deletes_object_property_and_v2_1_map_and_array_items() {
    // Measured on 2026-11-28 on AutoHotkey v2.0.33 headless: `o.a := unset`
    // deletes `a` from `o`, and `o.missing := unset` is a no-op.
    let (report, _desktop) = run(concat!(
        "o := {a: 1, b: 2}\n",
        "o.a := unset\n",
        "o.missing := unset\n",
        "MsgBox o.HasOwnProp(\"a\") \"|\" ObjOwnPropCount(o)\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0|1"]);

    // In v2.1, `m[k] := unset` deletes the key, `a[i] := unset` clears the
    // slot while preserving Length, and property setters receive `value` unset.
    let (report, _desktop) = run_in(
        concat!(
            "o := {a: 1, b: 2}\n",
            "o.a := unset\n",
            "m := Map(\"k\", 1, \"j\", 2)\n",
            "m[\"k\"] := unset\n",
            "m[\"nope\"] := unset\n",
            "a := [10, 20]\n",
            "a[1] := unset\n",
            "class Holder {\n",
            "    seen := -1\n",
            "    p {\n",
            "        set {\n",
            "            this.seen := IsSet(value)\n",
            "        }\n",
            "    }\n",
            "}\n",
            "h := Holder()\n",
            "h.p := unset\n",
            "MsgBox o.HasOwnProp(\"a\") \"|\" ObjOwnPropCount(o) \"|\" m.Has(\"k\") \"|\" m.Count \"|\" a.Has(1) \"|\" a.Length \"|\" h.seen\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["0|1|0|1|0|2|0"]);
}

#[test]
fn the_property_that_holds_a_function_is_called_by_the_v2() {
    // Measured on the binary of v2.0.33: a property that holds
    // a function is called as the method of its object -- `o := { get: (this)
    // => 456 }` and then `o.get()` answers 456. The v2.0.19 refused the call
    // with "This value of type ... has no method named get."; the v2.0.33
    // calls it.
    let (report, _desktop) = run(concat!("o := { get: (this) => 456 }\n", "MsgBox o.get()\n",));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["456"]);
}
#[test]
fn the_comma_at_the_level_of_a_statement_separates_statements() {
    // Measured on the binary of v2.0.19: the comma at the level
    // of a statement separates statements and not expressions -- `x++, y++`
    // runs the two increments, and `x := 3, y := 4` runs the two assignments
    // -- and the value of the whole is the value of the last one.
    let (report, _desktop) = run(concat!(
        "x := 1\n",
        "x++, x++\n",
        "MsgBox \"a\" x\n",
        "y := 0\n",
        "y := 3, y := 4\n",
        "MsgBox \"b\" y\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a3", "b4"]);
}

#[test]
fn the_line_that_begins_with_a_comma_continues_the_statement() {
    // Measured on the binary of v2.0.19: a line that begins
    // with a comma continues the statement of the line before it -- `x := 1`
    // and then `, ++x` is one line of two statements -- and a line that begins
    // with a comma at the start of the script is refused.
    let (report, _desktop) = run(concat!(
        "x := 1\n",
        ", ++x\n",
        ", y := x\n",
        "MsgBox \"a\" y\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a2"]);
}

#[test]
fn a_declaration_may_carry_an_operator_of_the_write() {
    // Measured on the binary of v2.0.19: a declaration may
    // carry any operator of the write -- `global n += 1` adds the one to the
    // value that is there -- and the increment and the null assignment of the
    // v2.1 are not among them.
    let (report, _desktop) = run(concat!(
        "n := 10\n",
        "F() {\n",
        "    global n += 1\n",
        "}\n",
        "F()\n",
        "MsgBox \"a\" n\n",
        "G() {\n",
        "    local m := 4\n",
        "    local m *= 2\n",
        "    MsgBox \"b\" m\n",
        "}\n",
        "G()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a11", "b8"]);
}

#[test]
fn the_dot_that_ends_the_line_is_the_operator_of_the_concat() {
    // Measured on the binary of v2.0.19: the dot that ends the
    // line and that has a space before it is the operator of the concat, and
    // the operand of it is on the line below -- `z := x .` and then `"qwer"`
    // is the text of x and the text of qwer.
    let (report, _desktop) = run(concat!(
        "x := \"asdf\"\n",
        "z := x .\n",
        "\"qwer\"\n",
        "MsgBox \"a\" z\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["aasdfqwer"]);
}

#[test]
fn a_sub_version_is_met_when_it_is_the_least_one_that_runs() {
    // Measured on the binary of v2.0.19: `#Requires AutoHotkey
    // v2.0` and `#Requires AutoHotkey v2.0.19` both run, because the version
    // of the requirement is the least one that runs the script. The tree
    // refused both of them until this was fixed.
    let (report, _) = run("#Requires AutoHotkey v2.0\nFileAppend \"ok\", \"*\"");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["ok"]);
    let (report, _) = run("#Requires AutoHotkey v2.0.34\nFileAppend \"ok\", \"*\"");
    assert!(report.ok, "{:?}", report.error);
}

#[test]
fn a_version_later_than_this_runtime_is_refused() {
    // Measured on the binary of v2.0.19: `#Requires AutoHotkey
    // v2.0.20` does not run, because that version is later than the one that
    // is running.
    //
    // The release of the tree is the 2.0.34, and the version that is later
    // than it is the 2.0.35.
    let error = the_refusal_at_load("#Requires AutoHotkey v2.0.35");
    assert!(
        error.contains("This script requires AutoHotkey v2.0.35."),
        "{error}"
    );
}

#[test]
fn a_sub_version_with_no_interpreter_named_is_refused() {
    // Measured on the binary of v2.0.19: `#Requires v2.0` does
    // not run there, because the first word is read as the name of the
    // interpreter and `v2.0` is not one.
    let error = the_refusal_at_load("#Requires v2.0");
    assert!(
        error.contains("This script requires v2.0."),
        "{error}"
    );
}

#[test]
fn a_semicolon_after_whitespace_starts_a_comment_even_inside_a_quoted_string() {
    // Measured on the binaries of v2.0.33 and v1.1.37.02: whitespace followed
    // by `;` starts an end-of-line comment even inside a quoted literal
    // (`x := "a ; b"` fails with `Missing """` / `Specifically: x := "a`),
    // while `";"` without preceding whitespace, `` "a `; b" ``, and `;` inside
    // a continuation section stay literal.
    let err = parse("x := \"a ; b\"").expect_err("must refuse unclosed quote");
    assert_eq!(err.message, "Missing \"\"\"\n     Specifically: x := \"a");
    let err = parse("x := 'a ; b'").expect_err("must refuse unclosed single quote");
    assert_eq!(err.message, "Missing \"'\"\n     Specifically: x := 'a");
    assert!(parse("x := \"a; b\"").is_ok());
    assert!(parse("x := \"a `; b\"").is_ok());
    assert!(parse("x := \"\n(\n a ; b\n)\"").is_ok());
}

#[test]
fn for_loop_and_assume_global_cannot_assign_to_a_class_in_v2() {
    // Measured on the binary of v2.0.33: a `for` loop variable in the global
    // scope is an output variable and cannot name a built-in or script class
    // (`for file in list`, `class Shape {}` + `for shape in list`), and an
    // assume-global function (`global` alone) cannot assign to `Class`.
    let err = parse("for file in [1, 2] {\n}").expect_err("must refuse File in for");
    assert_eq!(
        err.message,
        "This Class cannot be used as an output variable.\n     Specifically: File"
    );
    let err = parse("class Shape {\n}\nfor i, shape in [1] {\n}")
        .expect_err("must refuse script class in for");
    assert_eq!(
        err.message,
        "This Class cannot be used as an output variable.\n     Specifically: Shape"
    );
    let err = parse("f() {\n    global\n    class := 1\n}")
        .expect_err("must refuse Class in assume-global");
    assert_eq!(
        err.message,
        "This Class cannot be used as an output variable.\n     Specifically: Class"
    );
    assert!(parse("f() {\n    for file in [1, 2] {\n    }\n}").is_ok());
    assert!(parse("f() {\n    global\n    local file := 1\n}").is_ok());
}

#[test]
fn script_defined_and_nested_functions_cannot_be_assigned_in_v2() {
    // Measured on the binary of v2.0.33: assigning to a script-defined
    // top-level function in the global scope or from an assume-global
    // function, or assigning to a nested function from its enclosing scope or
    // from inside itself or a sibling nested function without a shadowing
    // local/parameter, is refused with "This Func cannot be used as an output
    // variable.".
    let err = parse("Range() {\n}\nrange := 1").expect_err("must refuse Range");
    assert_eq!(
        err.message,
        "This Func cannot be used as an output variable.\n     Specifically: Range"
    );
    let err = parse("Mute := 1\nMute() {\n}").expect_err("must refuse Mute before def");
    assert_eq!(
        err.message,
        "This Func cannot be used as an output variable.\n     Specifically: Mute"
    );
    let err = parse("f() {\n    Report(*) {\n        report := 1\n    }\n}")
        .expect_err("must refuse self-assignment in nested func");
    assert_eq!(
        err.message,
        "This Func cannot be used as an output variable.\n     Specifically: Report"
    );
    let err = parse("f() {\n    g() {\n        return 1\n    }\n    h() {\n        g := 2\n    }\n}")
        .expect_err("must refuse sibling nested func assignment");
    assert_eq!(
        err.message,
        "This Func cannot be used as an output variable.\n     Specifically: g"
    );
    assert!(parse("Report(*) {\n    report := 1\n}").is_ok());
    assert!(parse("f() {\n    g() {\n        local g := 2\n    }\n}").is_ok());
    assert!(parse("f() {\n    g(g) {\n        g := 2\n    }\n}").is_ok());
}

#[test]
fn hotkeys_and_hotstrings_are_refused_inside_functions_in_v2() {
    // Measured on the binary of v2.0.33: hotkeys and hotstrings inside a
    // function or method body are refused at load time.
    let err = parse("f() {\n    ~RButton::MsgBox(1)\n}").expect_err("must refuse hotkey");
    assert_eq!(
        err.message,
        "Hotkeys/hotstrings are not allowed inside functions or classes.\n     Specifically: ~RButton::MsgBox(1)"
    );
    let err = parse("f() {\n    ::btw::by the way\n}").expect_err("must refuse hotstring");
    assert_eq!(
        err.message,
        "Hotkeys/hotstrings are not allowed inside functions or classes.\n     Specifically: ::btw::by the way"
    );
}

#[test]
fn preregistered_any_helpers_conflict_with_top_level_declarations_in_v2() {
    // Measured on the binary of v2.0.33 (and upstream script_object.cpp):
    // `GetMethod`, `HasBase`, `HasMethod`, and `HasProp` are pre-registered in
    // GlobalVars and conflict with top-level function or class declarations,
    // while other built-ins like `StrLen` and `FormatTime` can be shadowed.
    for name in ["GetMethod", "HasBase", "HasMethod", "HasProp"] {
        let err = parse(&format!("{name}(a, b) {{\n}}")).expect_err("must conflict");
        assert_eq!(
            err.message,
            format!("This function declaration conflicts with an existing Func.\n     Specifically: {name}")
        );
    }
    assert!(parse("StrLen(x) {\n    return 0\n}").is_ok());
    assert!(parse("f() {\n    HasProp(o, p) {\n        return false\n    }\n}").is_ok());
}

#[test]
fn hotstring_block_requires_bare_brace_and_not_text_or_raw_mode() {
    // Measured on the binary of v2.0.33: `:?*T:()::(){`, `::a::(){`, and
    // `:T:a::{` send literal replacement text rather than opening a block, so
    // a stray `}` on a following line is refused with `Unexpected "}"`.
    for bad in [":?*T:()::(){\n\n}", "::a::(){\n}", ":T:a::{\n}", ":R:a::{\n}"] {
        let err = parse(bad).expect_err("must refuse stray closing brace");
        assert!(
            err.message.starts_with("Unexpected \"}\""),
            "script: {bad}, got: {}",
            err.message
        );
    }
    assert!(parse("::a::{\n}").is_ok());
    assert!(parse("::a::\n{\n}").is_ok());
    assert!(parse(":X:a::{\n    x := 1\n}").is_ok());
}

#[test]
fn v2_call_arity_checks_calls_with_omitted_arguments_and_missing_required_params() {
    // Measured on the binary of v2.0.33: omitted arguments count toward the
    // maximum parameter count (`f(, 2)` when `f` takes 1 parameter fails with
    // `Too many parameters passed to function.`), and omitting a required
    // parameter (`OnMessage(0x123, , 0)`, `f(, 2)` when param 1 is required)
    // fails with `Missing a required parameter.`.
    let err = parse("FormatTime(s) {\n    return s\n}\nx := FormatTime(, \"HH:mm\")")
        .expect_err("must refuse too many params");
    assert_eq!(
        err.message,
        "Too many parameters passed to function.\n     Specifically: FormatTime"
    );
    let err = parse("OnMessage(0x123, , 0)").expect_err("must refuse omitted required param");
    assert_eq!(err.message, "Missing a required parameter.");
    let err = parse("f(a, b := 1) {\n}\nf(, 2)").expect_err("must refuse omitted required param");
    assert_eq!(err.message, "Missing a required parameter.");
    assert!(parse("f(a := 1, b := 2) {\n}\nf(, 2)").is_ok());
    assert!(parse("x := FormatTime(, \"HH:mm:ss\")").is_ok());
}

#[test]
fn required_parameter_after_defaulted_parameter_is_refused() {
    // Measured on the binaries of v2.0.33 and v1.1.37.02: a required parameter
    // after a parameter with a default value (`f(a := 1, b)`) is refused with
    // `Parameter default required.` naming the required parameter.
    let err = parse("f(a := 1, b) {\n}").expect_err("must refuse required after default");
    assert_eq!(err.message, "Parameter default required.\n     Specifically: b");
    assert!(parse("f(a := 1, b*) {\n}").is_ok());
}

#[test]
fn unary_varref_requires_a_variable_in_v2() {
    // Measured on the binary of v2.0.33: unary `&` requires a variable
    // (`&savedPos.x`, `&a[1]`, `&123` are refused at load time with
    // `"&" requires a variable.`).
    for bad in ["f(&o.x)", "f(&a[1])", "f(&123)"] {
        let err = parse(bad).expect_err("must refuse non-variable VarRef");
        assert_eq!(err.message, "\"&\" requires a variable.", "script: {bad}");
    }
    assert!(parse("f(&x)").is_ok());
    assert!(parse("f(&%a%)").is_ok());
    assert!(parse("f(&(x))").is_ok());
}

#[test]
fn isset_requires_parenthesis_and_is_reserved_in_v2() {
    // Measured on the binary of v2.0.33 (`v2.0.33:source/script.cpp` SYM_ISSET):
    // `IsSet` is an intrinsic operator in v2 that requires `(` immediately
    // after it (or command-style `IsSet y`), and cannot be used as a variable,
    // parameter, function, or class name. Member access (`obj.isSet`), object
    // keys (`{isSet: 1}`), class methods/properties, and labels remain valid.
    for bad in [
        "f() {\n    isSet := 1\n}",
        "isSet := 1",
        "x := isSet",
        "x := IsSet (y)",
        "isSet.x := 1",
        "for isSet in [] {\n}",
    ] {
        let err = parse(bad).expect_err("must refuse IsSet without (");
        assert!(
            err.message.starts_with("Missing \"(\""),
            "script: {bad}, got: {}",
            err.message
        );
    }
    for bad in [
        "f(isSet) {\n}",
        "local isSet",
        "global isSet",
        "f() {\n    static isSet := 1\n}",
        "try {\n} catch Error as isSet {\n}",
        "f := isSet => 1",
        "f := (isSet) => 1",
    ] {
        let err = parse(bad).expect_err("must refuse IsSet as variable name");
        assert!(
            err.message
                .starts_with("The following reserved word must not be used as a variable name:"),
            "script: {bad}, got: {}",
            err.message
        );
    }
    assert!(parse("IsSet() {\n}")
        .expect_err("must refuse IsSet as function name")
        .message
        .starts_with("The following reserved word must not be used as a function name:"));
    assert!(parse("class IsSet {\n}")
        .expect_err("must refuse IsSet as class name")
        .message
        .starts_with("The following reserved word must not be used as a class name:"));
    for ok in [
        "x := IsSet(y)",
        "IsSet y",
        "x := obj.isSet",
        "obj.isSet := 1",
        "x := {isSet: 1}",
        "class C {\n    isSet() {\n        return 1\n    }\n}",
        "class C {\n    isSet => 1\n}",
        "isSet:\nreturn",
    ] {
        assert!(parse(ok).is_ok(), "must accept: {ok}");
    }
}

#[test]
fn catch_class_is_validated_and_shadowed_by_local_variables_in_v2() {
    // Measured on the binary of v2.0.33 (`v2.0.33:source/script.cpp`
    // `PreparseCatchClass` / `FindClass`): an explicit `catch <Class>` must
    // resolve to a class in scope, so a local variable, parameter, static
    // variable, `for` variable, nested function, or `catch ... as <same>` in
    // the enclosing scope shadows the class and is refused with `Invalid class.`.
    for (bad, expected) in [
        (
            "f() {\n    for error in [] {\n    }\n    try {\n    } catch Error as err {\n    }\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
        (
            "f() {\n    try {\n    } catch Error as err {\n    }\n    error := 1\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
        (
            "f(error) {\n    try {\n    } catch Error as err {\n    }\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
        (
            "f() {\n    local error\n    try {\n    } catch Error as err {\n    }\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
        (
            "f() {\n    static error := 1\n    try {\n    } catch Error as err {\n    }\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
        (
            "f() {\n    try {\n    } catch Error as error {\n    }\n}",
            "Invalid class.\n     Specifically: Error as error",
        ),
        (
            "f() {\n    error := 1\n    try {\n    } catch Error {\n    }\n}",
            "Invalid class.\n     Specifically: Error",
        ),
        (
            "f() {\n    error := 1\n    g() {\n        try {\n        } catch Error as err {\n        }\n    }\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
        (
            "f() {\n    Error() {\n    }\n    try {\n    } catch Error as err {\n    }\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
        (
            "try {\n} catch NoSuchClass as err {\n}",
            "Invalid class.\n     Specifically: NoSuchClass as err",
        ),
        (
            "try {\n} catch StrLen as err {\n}",
            "Invalid class.\n     Specifically: StrLen as err",
        ),
        (
            "class C {\n    m() {\n        error := 1\n        try {\n        } catch Error as err {\n        }\n    }\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
        (
            "F1:: {\n    error := 1\n    try {\n    } catch Error as err {\n    }\n}",
            "Invalid class.\n     Specifically: Error as err",
        ),
    ] {
        let err = parse(bad).expect_err("must refuse invalid or shadowed catch class");
        assert_eq!(err.message, expected, "script: {bad}");
    }
    assert_eq!(
        parse("try {\n} catch as Error {\n}")
            .expect_err("top-level catch as Class must fail")
            .message,
        "This Class cannot be used as an output variable.\n     Specifically: Error"
    );
    for ok in [
        "f() {\n    error := 1\n    try {\n    } catch as err {\n    }\n}",
        "f() {\n    global error\n    try {\n    } catch Error as err {\n    }\n}",
        "f() {\n    error := 1\n    g() {\n        global error\n        try {\n        } catch Error as err {\n        }\n    }\n}",
        "f() {\n    error := 1\n    g() {\n        global\n        try {\n        } catch Error as err {\n        }\n    }\n}",
        "f() {\n    try {\n    } catch MyErr as err {\n    }\n}\nclass MyErr extends Error {\n}",
    ] {
        assert!(parse(ok).is_ok(), "must accept: {ok}");
    }
}

#[test]
fn varref_resolves_captured_and_global_scopes() {
    // Measured on the binary of v2.0.33: `&x := 0` inside a nested function
    // refers to the captured outer variable `x` (so calling it repeatedly
    // after the outer assigns `x` keeps the reference and assignment in the
    // same scope), and `&g := 0` with `global g` refers to the global `g`.
    let (report, _) = run(concat!(
        "WriteRef(&out, val) {\n",
        "    out := val\n",
        "}\n",
        "Outer() {\n",
        "    Inner(n) {\n",
        "        WriteRef(&x := 0, n)\n",
        "        return x\n",
        "    }\n",
        "    x := Inner(10)\n",
        "    a := x\n",
        "    x := Inner(20)\n",
        "    b := x\n",
        "    return a \",\" b\n",
        "}\n",
        "g := 1\n",
        "TouchGlobal() {\n",
        "    global g\n",
        "    WriteRef(&g := 0, 42)\n",
        "}\n",
        "nested := Outer()\n",
        "TouchGlobal()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("nested"),
        Some(&Value::Text("10,20".into()))
    );
    assert_eq!(report.variables.get("g"), Some(&Value::Int(42)));
}

#[test]
fn non_nested_function_does_not_share_callers_local_scope() {
    // Measured on the binary of v2.0.33: a top-level function called from
    // another function does not see or overwrite its caller's local variables,
    // and a nested function's own parameter shadows an outer local of the same
    // name.
    let (report, _) = run(concat!(
        "NonNested() {\n",
        "    x := 1\n",
        "    return x\n",
        "}\n",
        "Outer() {\n",
        "    x := 999\n",
        "    r := NonNested()\n",
        "    ShadowParam(x) {\n",
        "        x := 7\n",
        "        return x\n",
        "    }\n",
        "    s := ShadowParam(5)\n",
        "    return x \",\" r \",\" s\n",
        "}\n",
        "res := Outer()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("res"),
        Some(&Value::Text("999,1,7".into()))
    );
}

#[test]
fn warn_all_does_not_flag_static_inits_expression_assigns_or_hoisted_nested_fns() {
    // Measured on the binary of v2.0.33: `static c := 1`, `if !(x := c)`,
    // `&out := 0`, and a nested function defined after `return` emit zero
    // `#Warn All` warnings.
    let (report, _) = run(concat!(
        "#Warn All, StdOut\n",
        "WriteRef(&p, v) {\n",
        "    p := v\n",
        "}\n",
        "Outer() {\n",
        "    static c := 1\n",
        "    if !(x := c)\n",
        "        return 0\n",
        "    WriteRef(&y := 0, x)\n",
        "    return Helper(y)\n",
        "    Helper(v) {\n",
        "        return v + 1\n",
        "    }\n",
        "}\n",
        "ans := Outer()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("ans"), Some(&Value::Int(2)));
    assert!(
        report.output.is_empty(),
        "unexpected warnings: {:?}",
        report.output
    );
}

#[test]
fn fast_local_loop_handles_cold_branches_break_continue_and_var_mutations() {
    let (report, _) = run(concat!(
        "RunIt() {\n",
        "    total := 0\n",
        "    seen := []\n",
        "    step := 1\n",
        "    loop 10 {\n",
        "        if (A_Index = 3) {\n",
        "            step := 2\n",
        "            continue\n",
        "        }\n",
        "        if (A_Index = 8) {\n",
        "            seen.Push(A_Index)\n",
        "            break\n",
        "        }\n",
        "        if (A_Index = 5) {\n",
        "            created := 100\n",
        "            seen.Push(created)\n",
        "        }\n",
        "        total += step\n",
        "    }\n",
        "    return total \",\" seen.Length \",\" seen[1] \",\" seen[2] \",\" created\n",
        "}\n",
        "res := RunIt()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // Turns: 1 (+1), 2 (+1), 3 (step=2, continue), 4 (+2), 5 (created=100, +2), 6 (+2), 7 (+2), 8 (push 8, break)
    // total = 1 + 1 + 2 + 2 + 2 + 2 = 10
    assert_eq!(
        report.variables.get("res"),
        Some(&Value::Text("10,2,100,8,100".into()))
    );
}

#[test]
fn fast_local_loop_invalidates_buffer_caches_after_cold_resize_and_respects_byref() {
    let (report, _) = run(concat!(
        "IncRef(&x) {\n",
        "    loop 5 {\n",
        "        x += 1\n",
        "    }\n",
        "}\n",
        "WalkBuf() {\n",
        "    b := Buffer(16, 0)\n",
        "    NumPut(\"UInt\", 11, b, 0)\n",
        "    addr := b.Ptr\n",
        "    sum := 0\n",
        "    loop 4 {\n",
        "        sum += NumGet(b, 0, \"UInt\") + NumGet(addr, 0, \"UInt\") + (NumGet(b.Ptr, 0, \"UInt\") * 0)\n",
        "        if (A_Index = 2) {\n",
        "            b.Size := 32\n",
        "            NumPut(\"UInt\", 22, b, 0)\n",
        "            addr := b.Ptr\n",
        "        }\n",
        "    }\n",
        "    return sum\n",
        "}\n",
        "v := 10\n",
        "IncRef(&v)\n",
        "s := WalkBuf()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("v"), Some(&Value::Int(15)));
    // Turns 1..2: 11+11=22 each -> 44; turns 3..4: 22+22=44 each -> 88; total = 132
    assert_eq!(report.variables.get("s"), Some(&Value::Int(132)));
}

#[test]
fn shadowing_numget_disables_fast_path() {
    let (report, _) = run(concat!(
        "NumGet(a, b, c) {\n",
        "    return a + b\n",
        "}\n",
        "Test() {\n",
        "    s := 0\n",
        "    loop 3 {\n",
        "        s += NumGet(10, A_Index, \"UInt\")\n",
        "    }\n",
        "    return s\n",
        "}\n",
        "res := Test()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("res"), Some(&Value::Int(36)));
}

#[test]
fn the_call_of_a_method_is_in_the_compiled_path_of_the_loop() {
    // The loop that carries the call of a method is compiled, and the call
    // answers the same thing in every turn of it: the state of the object is
    // in the object, and the loop keeps the object in a register.
    let (report, _) = run(concat!(
        "class Counter {\n",
        "    total := 0\n",
        "    Add(n) {\n",
        "        this.total += n\n",
        "        return this.total\n",
        "    }\n",
        "}\n",
        "c := Counter()\n",
        "s := 0\n",
        "Loop 5 {\n",
        "    s := c.Add(2)\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("s"), Some(&Value::Int(10)));

    // The argument that reads a variable of the loop is not compiled: the
    // loop keeps the variable in a register, and the value of it is not in
    // the script while the loop runs. The answer is the same either way.
    let (report, _) = run(concat!(
        "class Counter {\n",
        "    Inc(n) {\n",
        "        return n + 1\n",
        "    }\n",
        "}\n",
        "c := Counter()\n",
        "i := 0\n",
        "Loop 5 {\n",
        "    i := c.Inc(i)\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("i"), Some(&Value::Int(5)));
}
#[test]
fn the_call_of_a_function_is_in_the_compiled_path_of_the_loop() {
    // The loop that carries the call of a function is compiled, and the
    // argument of the call is read from the registers of the loop: the
    // value of a variable of the loop is not in the script while the loop
    // runs.
    let (report, _) = run(concat!(
        "f(n) {\n",
        "    return n + 1\n",
        "}\n",
        "i := 0\n",
        "Loop 5 {\n",
        "    i := f(i)\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("i"), Some(&Value::Int(5)));

    // The function of two parameters, and the call that takes them.
    let (report, _) = run(concat!(
        "f(a, b) {\n",
        "    return a + b\n",
        "}\n",
        "i := 0\n",
        "s := 0\n",
        "Loop 5 {\n",
        "    i := f(1, 2)\n",
        "    s := f(s, i)\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("i"), Some(&Value::Int(3)));
    // The sum of the turns: the `i` is three in every turn, and the `s` is
    // the sum of it: 3 + 6 + 9 + 12 + 15.
    assert_eq!(report.variables.get("s"), Some(&Value::Int(15)));
}
#[test]
fn the_num_put_of_a_loop_is_in_the_compiled_path() {
    // The loop that carries the write of a number is compiled, and the
    // number that is written is the one of the turn.
    let (report, _) = run(concat!(
        "buf := Buffer(64)\n",
        "Loop 5 {\n",
        "    NumPut(\"Int64\", 7, buf, 0)\n",
        "}\n",
        "x := NumGet(buf, 0, \"Int64\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(7)));

    // The offset of the write is the one of the loop.
    let (report, _) = run(concat!(
        "buf := Buffer(64)\n",
        "i := 0\n",
        "Loop 5 {\n",
        "    NumPut(\"Int64\", 7, buf, i * 8)\n",
        "    i := i + 1\n",
        "}\n",
        "x := NumGet(buf, 32, \"Int64\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("x"), Some(&Value::Int(7)));

    // Expression-level NumPut returns the next address, address-target NumPut
    // writes through the cached mirror, and resizing invalidates the cache.
    let (report, _) = run(concat!(
        "buf := Buffer(16, 0)\n",
        "addr := buf.Ptr\n",
        "sum := 0\n",
        "Loop 4 {\n",
        "    p := NumPut(\"Int64\", A_Index * 10, buf, 0)\n",
        "    sum += NumGet(p - 8, 0, \"Int64\")\n",
        "    NumPut(\"UInt\", A_Index, addr, 8)\n",
        "    sum += NumGet(buf, 8, \"UInt\")\n",
        "    if (A_Index = 2) {\n",
        "        buf.Size := 32\n",
        "        addr := buf.Ptr\n",
        "    }\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    // (10+20+30+40) + (1+2+3+4) = 110
    assert_eq!(report.variables.get("sum"), Some(&Value::Int(110)));
}

/// The refusal of the load of the v2 is the one that is reported.
///
/// Measured on the binary of the v2.0.33 on 2026-11-26: the script is
/// loaded in two phases -- the lines of it are read and classified, and
/// the expressions of them are parsed after -- and the refusal of the load
/// is the one that is reported, whatever the order of the lines.
/// The probe is `scripts/measure-the-phases.py`.
#[test]
fn the_refusal_of_the_load_of_the_v2_is_the_one_that_is_reported() {
    // The declaration of the second line is a refusal of the load, and the
    // line of the first one is a refusal of an expression.
    let error = parse("x := {1.5: 1}\nStatic A := 1").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected declaration.\n     Specifically: Static A := 1"
    );
    assert_eq!(error.line, 2);

    // The text that is not closed is a refusal of the load too.
    let error = parse("x := {1.5: 1}\ny := \"never closed").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"\"\"\n     Specifically: y := \"never closed"
    );
    assert_eq!(error.line, 2);

    // The label that is written twice is a refusal of the load.
    let error = parse("x := {1.5: 1}\nLabel:\nLabel:").expect_err("does not parse");
    assert_eq!(error.message, "Duplicate label.\n     Specifically: Label");
    assert_eq!(error.line, 3);

    // When the load has no refusal of its own, the first refusal of an
    // expression is the one that is reported.
    let error = parse("x := {1.5: 1}\ny := Abs()").expect_err("does not parse");
    assert_eq!(error.message, "Invalid property name in object literal.");
    assert_eq!(error.line, 1);
}

/// The name that begins with a number is the refusal of an expression.
///
/// Measured on the binary of the v2.0.33 on 2026-11-26: the refusal of
/// the name is the refusal of an expression, and the refusal of the load
/// that comes before it is the one that is reported.
#[test]
fn the_name_that_begins_with_a_number_is_the_refusal_of_an_expression() {
    let error = parse("x := 12abc").expect_err("does not parse");
    assert_eq!(
        error.message,
        "This variable name starts with a number, which is not allowed:\n\"12abc\""
    );
    assert_eq!(error.line, 1);

    // The declaration of the first line is the refusal of the load.
    let error = parse("Static A := 1\nx := 12abc").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected declaration.\n     Specifically: Static A := 1"
    );
    assert_eq!(error.line, 1);
}

/// The percent sign of the v2 that does not close a name.
///
/// Measured on the binary of the v2.0.33 on 2026-11-26: the name that the
/// percent sign opens ends at the percent sign that closes it, and the
/// bracket that comes before it and closes nothing is the failure: the
/// `msgbox % "[" str1 "]")` is refused with "Unexpected ")" and the line, and
/// not with the missing ending of the name.
#[test]
fn the_percent_sign_of_the_v2_that_does_not_close_is_refused_by_the_bracket() {
    let error = parse("x := % \"a\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected \")\"\n     Specifically: x := % \"a\")"
    );
    assert_eq!(error.line, 1);

    let error = parse("msgbox % \"[\" str1 \"]\")").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Unexpected \")\"\n     Specifically: msgbox % \"[\" str1 \"]\")"
    );
    assert_eq!(error.line, 1);

    // The bracket that closes itself is not a failure: the name that the
    // percent sign opens is the one that does not close.
    let error = parse("x := % \"a\" (1)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing ending \"%\"\n     Specifically: % \"a\" (1)"
    );
    assert_eq!(error.line, 1);

    // The brace that opens a literal that is not closed is the failure.
    let error = parse("x := % \"a\" {").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing \"}\"\n     Specifically: x := % \"a\" {"
    );
    assert_eq!(error.line, 1);

    // The name that the percent sign opens and that nothing closes is the
    // missing ending.
    let error = parse("x := % \"a\"").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing ending \"%\"\n     Specifically: % \"a\""
    );
    assert_eq!(error.line, 1);

    // The parenthesis that closes the call is not a bracket that closes
    // nothing: the name that the percent sign opens is the one that does not
    // close.
    let error = parse("Tray.Add(arg3, % arg3)").expect_err("does not parse");
    assert_eq!(
        error.message,
        "Missing ending \"%\"\n     Specifically: % arg3)"
    );
    assert_eq!(error.line, 1);
}

/// The percent sign of the value of a legacy assignment of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-26: the value
/// of the legacy assignment is a parameter of the v1, and the percent sign of
/// it is checked when the script loads: the `x = 5 % 2` is refused with "This
/// parameter contains a variable name missing its ending percent sign." and
/// the text of the value.
#[test]
fn the_percent_sign_of_the_value_of_a_legacy_assignment_of_the_v1_is_checked() {
    assert_eq!(
        the_refusal_at_load_in("x = 5 % 2", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: 5 % 2"
    );
    assert_eq!(
        the_refusal_at_load_in("x = \"50%\"", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: \"50%\""
    );
    // The value that is an expression of the v1 names the operand of the
    // percent sign, and not the text of the value.
    assert_eq!(
        the_refusal_at_load_in("x = % %", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: %"
    );
    // The name that closes is the name of a variable, and the script loads.
    assert!(ahk::parse_with("x = %A%", ahk::dialect::v1()).is_ok());
}

/// The line of the v1 that begins with a name that the script builds holds no
/// action.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-26: the line
/// that begins with the percent sign holds no action, and not only when the
/// name that the script builds is the whole of it: the `%A% + 1` is refused
/// with "This line does not contain a recognized action." and the text of the
/// line, and the refusal of it comes before the check of the names.
#[test]
fn the_line_of_the_v1_that_begins_with_a_name_that_the_script_builds_holds_no_action() {
    assert_eq!(
        the_refusal_at_load_in("%A% + 1", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: %A% + 1"
    );
    assert_eq!(
        the_refusal_at_load_in("%A%\\%B%", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: %A%\\%B%"
    );
}

/// The backslash of the v1 is a letter of a name, and it is an illegal
/// character in an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
/// backslash is a letter of a name of the v1, and the name of the target of
/// an assignment is the name of a variable: the `A\B := 1` is refused with
/// "The following variable name contains an illegal character:" and the name
/// "A\B", and the line of the refusal is the line of the script.
///
/// The backslash that is not in a name is an illegal character in an
/// expression: the `x := a\b` is refused with "The leftmost character above
/// is illegal in an expression." and the symbol that begins at the
/// backslash, "\b".
#[test]
fn the_backslash_of_the_v1_is_a_letter_of_a_name_and_an_illegal_character_in_an_expression() {
    let error = ahk::parse_with("A\\B := 1\n", ahk::dialect::v1())
        .expect_err("the name of the target carries an illegal character");
    assert_eq!(
        error.message,
        "The following variable name contains an illegal character:\n\"A\\B\""
    );
    assert_eq!(error.line, 1);
    let error = ahk::parse_with("x := a\\b\n", ahk::dialect::v1())
        .expect_err("the backslash is an illegal character in an expression");
    assert_eq!(
        error.message,
        "The leftmost character above is illegal in an expression.\n     Specifically: \\b"
    );
    assert_eq!(error.line, 1);
    // The name of the target of the legacy assignment is checked as well.
    assert_eq!(
        the_refusal_at_load_in("A\\B = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"A\\B\""
    );
    // The backslash of a name that is not in an expression is the name of a
    // variable that is not there: the `x := %a\b%` is refused with the symbol
    // that begins at the backslash, and the percent sign is a part of it.
    assert_eq!(
        the_refusal_at_load_in("x := %a\\b%", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: \\b%"
    );
}

/// The failure of a character of the condition of the v1 is reported.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the v1
/// reads the characters of the condition before it reads the condition as an
/// expression, and the complaint of the characters is reported: the
/// `if (a\b = 1)` is refused with "The leftmost character above is illegal
/// in an expression." and the symbol that begins at the backslash, "\b", and
/// the `if (a"b")` with "The following variable name contains an illegal
/// character:" and the name "a"b"".
///
/// The complaint of the expression is not reported: the `if := 5` and the
/// `if 1 := 5` are accepted, the condition is false, and the body of the
/// construct does not run.
#[test]
fn the_failure_of_a_character_of_the_condition_of_the_v1_is_reported() {
    // The backslash of the v1 is an illegal character in an expression.
    let error = ahk::parse_with("if (a\\b = 1)\n", ahk::dialect::v1())
        .expect_err("the backslash is an illegal character in an expression");
    assert_eq!(
        error.message,
        "The leftmost character above is illegal in an expression.\n     Specifically: \\b"
    );
    assert_eq!(error.line, 1);
    // The quote of the v1 is an illegal character of a name.
    let error = ahk::parse_with("if (a\"b\")\n", ahk::dialect::v1())
        .expect_err("the quote is an illegal character of a name");
    assert_eq!(
        error.message,
        "The following variable name contains an illegal character:\n\"a\"b\"\""
    );
    assert_eq!(error.line, 1);
    // The `while` is a construct of the same family.
    assert_eq!(
        the_refusal_at_load_in("while (a\\b = 1)", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: \\b"
    );
    assert_eq!(
        the_refusal_at_load_in("while (a\"b\")", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\"b\"\""
    );
    // The failure of the condition as an expression is not reported.
    assert!(ahk::parse_with("if := 5\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if 1 := 5\n", ahk::dialect::v1()).is_ok());
    // The legacy condition of the v1 has a name of its own, and the name is
    // the name of a variable: the `if a\b = 1` is refused with the name
    // "a\b".
    assert_eq!(
        the_refusal_at_load_in("if a\\b = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\\b\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a\"b\" = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\"b\"\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a\\b in c", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\\b\""
    );
    // The `if a\b` is not the legacy form, and the complaint of it is the
    // complaint of the expression.
    assert_eq!(
        the_refusal_at_load_in("if a\\b", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: \\b"
    );
}

/// The percent sign of the target of an assignment of the v1 is checked.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the target
/// of an assignment is a name that the script builds, and the percent sign of
/// it has to be closed: the `a\b% := 1` is refused with "This parameter
/// contains a variable name missing its ending percent sign." and the operand
/// "a\b%", and the `a"b% := 1` with the operand "a"b%".
///
/// The text that is named is the operand of the percent sign: the `a% := 1`
/// is refused with the operand "a%", and the `a%5 := 1` with the operand
/// "a%5".
#[test]
fn the_percent_sign_of_the_target_of_an_assignment_of_the_v1_is_checked() {
    let error = ahk::parse_with("a\\b% := 1\n", ahk::dialect::v1())
        .expect_err("the percent sign of the name is not closed");
    assert_eq!(
        error.message,
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a\\b%"
    );
    assert_eq!(error.line, 1);
    let error = ahk::parse_with("a\"b% := 1\n", ahk::dialect::v1())
        .expect_err("the percent sign of the name is not closed");
    assert_eq!(
        error.message,
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a\"b%"
    );
    assert_eq!(error.line, 1);
    // The target that is not a name at all is refused the same way.
    assert_eq!(
        the_refusal_at_load_in("a% := 1", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%"
    );
    assert_eq!(
        the_refusal_at_load_in("a%5 := 1", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%5"
    );
    // The legacy assignment is checked as well.
    assert_eq!(
        the_refusal_at_load_in("a\\b% = 1", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a\\b%"
    );
    // The name that the script builds and that closes is a name.
    assert!(ahk::parse_with("a%b% := 1\n", ahk::dialect::v1()).is_ok());
}

/// The point of a member and the text of a member are complaints of their
/// own, and they are refused where they are.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the point
/// of a member that reaches into nothing is refused with "Ambiguous or
/// invalid use of "."." and the text that comes after the point, and the text
/// of a member is refused with "This character is not allowed here." and the
/// text that comes after the quote.
///
/// The complaint is not the complaint of the expression: the `if (a.)` and the
/// `x := a.` are refused with the same words, and the `while` is a construct
/// of the same family.
#[test]
fn the_point_of_a_member_and_the_text_of_a_member_are_complaints_of_their_own() {
    // The point of a member in a condition.
    let error = ahk::parse_with("if (a.)\n", ahk::dialect::v1())
        .expect_err("the point of the member is refused");
    assert_eq!(
        error.message,
        "Ambiguous or invalid use of \".\"\n     Specifically: .)"
    );
    assert_eq!(error.line, 1);
    // The point of a member in an expression.
    assert_eq!(
        the_refusal_at_load_in("x := a.", ahk::dialect::v1()),
        "Ambiguous or invalid use of \".\"\n     Specifically: ."
    );
    // The `while` is a construct of the same family.
    assert_eq!(
        the_refusal_at_load_in("while (a.)", ahk::dialect::v1()),
        "Ambiguous or invalid use of \".\"\n     Specifically: .)"
    );
    // The point of a member in a legacy condition.
    assert_eq!(
        the_refusal_at_load_in("if a. = 1", ahk::dialect::v1()),
        "Ambiguous or invalid use of \".\"\n     Specifically: . = 1"
    );
    // The text that is named is the rest of the line, from the point.
    assert_eq!(
        the_refusal_at_load_in("x := a. + 1", ahk::dialect::v1()),
        "Ambiguous or invalid use of \".\"\n     Specifically: . + 1"
    );
    assert_eq!(
        the_refusal_at_load_in("x := a..b", ahk::dialect::v1()),
        "Ambiguous or invalid use of \".\"\n     Specifically: ..b"
    );
    assert_eq!(
        the_refusal_at_load_in("x := a.b.", ahk::dialect::v1()),
        "Ambiguous or invalid use of \".\"\n     Specifically: ."
    );
    // The member that is there is not a complaint.
    assert!(ahk::parse_with("x := a.b\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if (a.b)\n", ahk::dialect::v1()).is_ok());
    // The member of a name that the script builds is refused the same way.
    assert_eq!(
        the_refusal_at_load_in("x := a.b%c", ahk::dialect::v1()),
        "Ambiguous or invalid use of \".\"\n     Specifically: .b%c"
    );
    // The text of a member in a condition.
    assert_eq!(
        the_refusal_at_load_in("if (a.\"b\")", ahk::dialect::v1()),
        "This character is not allowed here.\n     Specifically: \"b\")"
    );
    assert_eq!(
        the_refusal_at_load_in("while (a.\"b\")", ahk::dialect::v1()),
        "This character is not allowed here.\n     Specifically: \"b\")"
    );
    // The text of a member in an expression.
    assert_eq!(
        the_refusal_at_load_in("x := a.\"b\"", ahk::dialect::v1()),
        "This character is not allowed here.\n     Specifically: \"b\""
    );
    // The quote of the name is refused the way it was before: the name of the
    // v1 may not carry a quote.
    assert_eq!(
        the_refusal_at_load_in("if (a\"b\")", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\"b\"\""
    );
    // The v2 does not have these two complaints: the dot that reaches into
    // nothing is a "Syntax error." and the text of a member is an "Illegal
    // character in expression.".
    assert_eq!(
        the_refusal_at_load_in("x := a.", ahk::dialect::v2()),
        "Syntax error.\n     Specifically: ."
    );
    assert_eq!(
        the_refusal_at_load_in("x := a.\"b\"", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \"b\""
    );
}

/// The name of the legacy condition is the symbol that the script wrote.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the name
/// of the legacy condition is the symbol and not the token of it, and the
/// semicolon is a part of the symbol: the `if a;b = 1` is refused with "The
/// following variable name contains an illegal character:" and the name
/// "a;b".
#[test]
fn the_name_of_the_legacy_condition_is_the_symbol_that_the_script_wrote() {
    let error = ahk::parse_with("if a;b = 1\n", ahk::dialect::v1())
        .expect_err("the name of the condition carries an illegal character");
    assert_eq!(
        error.message,
        "The following variable name contains an illegal character:\n\"a;b\""
    );
    assert_eq!(error.line, 1);
    // The symbol is the whole of it: the `if a;b;c = 1` is refused with the
    // name "a;b;c", and the `if 1;b = 1` with the name "1;b".
    assert_eq!(
        the_refusal_at_load_in("if a;b;c = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a;b;c\""
    );
    assert_eq!(
        the_refusal_at_load_in("if 1;b = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"1;b\""
    );
    // The form that is not a comparison names the symbol as well.
    assert_eq!(
        the_refusal_at_load_in("if a;b in c", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a;b\""
    );
    // The space and the comma end the symbol, and the semicolon that has a
    // space before it is the comment of the line: the three are scripts that
    // load.
    assert!(ahk::parse_with("if a b = 1\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if a, b = 1\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if a ; b = 1\n", ahk::dialect::v1()).is_ok());
    // The quote and the backslash of the name are refused the way they were
    // before.
    assert_eq!(
        the_refusal_at_load_in("if a\"b\" = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\"b\"\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a\\b = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\\b\""
    );
}

/// The semicolon of the v1 is an illegal character in an expression.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the comma
/// ends the symbol of the legacy condition, and the line is not the legacy
/// condition any more -- it is an expression, and the semicolon that is glued
/// to the token that comes before it is an illegal character in an expression.
/// The `if a;b,b = 1` and the `if a;b` are refused with "The leftmost
/// character above is illegal in an expression." and the symbol that begins at
/// the semicolon, ";b".
#[test]
fn the_semicolon_of_the_v1_is_an_illegal_character_in_an_expression() {
    // The comma ends the symbol of the legacy condition: the line is an
    // expression, and the semicolon is an illegal character in it.
    let error = ahk::parse_with("if a;b,b = 1\n", ahk::dialect::v1())
        .expect_err("the semicolon is an illegal character in an expression");
    assert_eq!(
        error.message,
        "The leftmost character above is illegal in an expression.\n     Specifically: ;b"
    );
    assert_eq!(error.line, 1);
    // The semicolon alone is the same, and the number that comes first is the
    // same too.
    assert_eq!(
        the_refusal_at_load_in("if a;b", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;b"
    );
    assert_eq!(
        the_refusal_at_load_in("if 1;b", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;b"
    );
    // The symbol that begins at the semicolon ends at the space and at the
    // punctuation: the `if a;` names the semicolon alone, and the `if a; b`
    // names it alone as well.
    assert_eq!(
        the_refusal_at_load_in("if a;", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;"
    );
    assert_eq!(
        the_refusal_at_load_in("if a; b", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;"
    );
    // The point ends the symbol of the legacy condition as well: the
    // `if a.b;c = 1` is not the legacy condition, and the semicolon is
    // refused where it is.
    assert_eq!(
        the_refusal_at_load_in("if a.b;c = 1", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;c"
    );
    // The tail of the `if` of the v1 is read as an expression too: the
    // `if (1) x;y` is refused with the symbol that begins at the semicolon.
    assert_eq!(
        the_refusal_at_load_in("if (1) x;y", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;y"
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) FileAppend, a;b, *", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;b"
    );
    // The cases that the item 29 closed keep their answer: the symbol of the
    // legacy condition carries the semicolon, and the name of it is refused.
    assert_eq!(
        the_refusal_at_load_in("if a;b = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a;b\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a;b;c = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a;b;c\""
    );
    assert_eq!(
        the_refusal_at_load_in("if 1;b = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"1;b\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a;b in c", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a;b\""
    );
    // The space and the comma end the symbol, and the semicolon that has a
    // space before it is the comment of the line: the three are scripts that
    // load. The hash is not an illegal character in the v1.
    assert!(ahk::parse_with("if a b = 1\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if a, b = 1\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if a ; b = 1\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if (1) x ; y\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if a#b\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if (1) #x\n", ahk::dialect::v1()).is_ok());
    // The v2 says the same thing in its own words, and the tree says it too.
    assert_eq!(
        the_refusal_at_load_in("x := a;b", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: ;b"
    );
    assert_eq!(
        the_refusal_at_load_in("if a;b", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: ;b"
    );
}

/// The backtick in the tail of the `if` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the tail of
/// the `if` of the v1 is read as an expression, and the names of it are the
/// names of variables: the `if (1) FileAppend, a`b, *` is refused with "The
/// following variable name contains an illegal character:" and the name that
/// the escape made.
///
/// The name of a function is not the name of a variable, and the v1 does not
/// refuse it: the `if (1) FileAppend, a`b(1), *` is refused with "Call to
/// nonexistent function.".
///
/// The name that carries a percent sign is a text and not the name of a
/// variable, and the null ends the name in the v1: the `if (1) FileAppend,
/// a`%b, *` and the `if (1) FileAppend, a`0, *` are scripts that load.
#[test]
fn the_backtick_in_the_tail_of_the_if_of_the_v1_is_refused_with_the_name() {
    // The tail of the `if` is read as an expression, and the names of it are
    // the names of variables.
    assert_eq!(
        the_refusal_at_load_in("if (1) FileAppend, a`b, *", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) MsgBox, a`b", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    // The tail that is not a command keeps the answer that the item 30 gave
    // it, and the name of the legacy condition keeps the one of the item 29.
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a`b = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a`b", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    assert_eq!(
        the_refusal_at_load_in("x := a`b", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    // The other characters of the name of the tail are refused where they
    // are: the quote of the name and the backslash of it.
    assert_eq!(
        the_refusal_at_load_in("if (1) FileAppend, a\"b, *", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\"b\""
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) FileAppend, a\\b, *", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: \\b"
    );
    // The escape that carries a newline keeps the newline in the name.
    assert_eq!(
        the_refusal_at_load_in("if (1) a`n", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\n\""
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) FileAppend, a`n, *", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\n\""
    );
    // The name that carries a percent sign is a text and not the name of a
    // variable, and the null ends the name in the v1: the four are scripts
    // that load.
    assert!(ahk::parse_with("if (1) a b\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if (1) a`c\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if (1) FileAppend, a`%b, *\n", ahk::dialect::v1()).is_ok());
    assert!(ahk::parse_with("if (1) FileAppend, a`0, *\n", ahk::dialect::v1()).is_ok());
    // The v2 does not change: the backtick of the v2 is the escape character
    // of the name of an expression, and it is an illegal character in it.
    // The complaint names the character that the backtick carries, and the
    // tree names it since the item 32 was closed.
    assert_eq!(
        the_refusal_at_load_in("x := a`b", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8}"
    );
}

/// The order of the complaints of the v1, and the names that are not looked
/// at.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
/// complaint of a character of the expression comes before the complaint of
/// the name, the name of a call is the name that the escape made, and the
/// percent sign that the escape carries does not open the name of a variable.
#[test]
fn the_complaint_of_a_character_comes_before_the_complaint_of_the_name() {
    // The character that ends the name is the complaint that comes first.
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b;c, *", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;c"
    );
    assert_eq!(
        the_refusal_at_load_in("x := a`b;c", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;c"
    );
    assert_eq!(
        the_refusal_at_load_in("while a`b;c", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;c"
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b`c;d, *", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;d"
    );
    // The name is the complaint when no character of the expression is
    // refused: the character that ends the name is the one that is glued to
    // it.
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    assert_eq!(
        the_refusal_at_load_in("x := a`b + 1;c", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    assert_eq!(
        the_refusal_at_load_in("x := a`b ;c", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    assert_eq!(
        the_refusal_at_load_in("x := a`b, c;d", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
    // The cases that the items 26, 29, 30 and 31 closed keep their answers.
    assert_eq!(
        the_refusal_at_load_in("if a;b = 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a;b\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a;b,b = 1", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;b"
    );
    assert_eq!(
        the_refusal_at_load_in("if a;b", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;b"
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) x;y", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: ;y"
    );
    assert_eq!(
        the_refusal_at_load_in("if (a\\b = 1)", ahk::dialect::v1()),
        "The leftmost character above is illegal in an expression.\n     Specifically: \\b"
    );
    assert_eq!(
        the_refusal_at_load_in("if (a\"b\")", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\"b\"\""
    );
    assert_eq!(
        the_refusal_at_load_in("if (a.)", ahk::dialect::v1()),
        "Ambiguous or invalid use of \".\"\n     Specifically: .)"
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) FileAppend, a`b, *", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
}

/// The name of a call is the name that the escape made.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the name of
/// the call is the name with the escape expanded, and the rest of the text is
/// the text of the script.
#[test]
fn the_name_of_a_call_is_the_name_that_the_escape_made() {
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b(1)", ahk::dialect::v1()),
        "Call to nonexistent function.\n     Specifically: a\u{8}(1)"
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b`c(1)", ahk::dialect::v1()),
        "Call to nonexistent function.\n     Specifically: a\u{8}c(1)"
    );
    assert_eq!(
        the_refusal_at_load_in("a`b(1)", ahk::dialect::v1()),
        "Call to nonexistent function.\n     Specifically: a\u{8}(1)"
    );
    assert_eq!(
        the_refusal_at_load_in("x := a`b(1)", ahk::dialect::v1()),
        "Call to nonexistent function.\n     Specifically: a\u{8}(1)"
    );
    // The name of a call that carries a quote is the name as it was written,
    // and the name of the call of a name that the script builds is not
    // refused.
    assert_eq!(
        the_refusal_at_load_in("if (1) a\"b(1)", ahk::dialect::v1()),
        "Call to nonexistent function.\n     Specifically: a\"b(1)"
    );
    assert!(ahk::parse_with("if (1) %v%(1)\n", ahk::dialect::v1()).is_ok());
}

/// The percent sign that the escape carries does not open the name of a
/// variable.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the escape
/// of the v1 makes the percent sign that it carries a literal, and the name
/// that carries it is not a legal name of a variable.
#[test]
fn the_percent_sign_that_the_escape_carries_is_a_literal() {
    assert_eq!(
        the_refusal_at_load_in("StringLen, out, a`%b", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a%b\""
    );
    assert_eq!(
        the_refusal_at_load_in("Loop, Parse, a`%b, \"|\"", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a%b\""
    );
    // The percent sign that is not carried by the escape opens the name of
    // another variable, and the text is not the name of one.
    assert_eq!(
        the_refusal_at_load_in("StringLen, out, a%b", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    assert!(ahk::parse_with("StringLen, out, a%b%\n", ahk::dialect::v1()).is_ok());
    // The name of a variable that the escape made is a text in an expression,
    // and the name of a variable may not carry the percent sign.
    assert!(ahk::parse_with("x := a`%b\n", ahk::dialect::v1()).is_ok());
    assert_eq!(
        the_refusal_at_load_in("a`%b := 5", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a%b\""
    );
}

/// The escape of the v2 in an expression, and in the head of a statement.
///
/// Measured on the binary of the v2.0.33 on 2026-11-27: the backtick of the
/// v2 is the escape character, and the complaint of it names the character
/// that it carries.
#[test]
fn the_escape_of_the_v2_names_the_character_that_it_carries() {
    assert_eq!(
        the_refusal_at_load_in("x := a`b", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8}"
    );
    assert_eq!(
        the_refusal_at_load_in("x := `b", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8}"
    );
    // The head of a statement is refused with it, and not with the complaint
    // of the body that is not there.
    assert_eq!(
        the_refusal_at_load_in("if a`b", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8}"
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8}"
    );
    // The text of the complaint is the rest of the expression, with the
    // escape expanded.
    assert_eq!(
        the_refusal_at_load_in("x := a`b;c", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8};c"
    );
    assert_eq!(
        the_refusal_at_load_in("x := 1;c", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: ;c"
    );
    // The v1 does not change: the backtick of the v1 is the escape of the
    // name, and the name that it makes is refused with the name.
    assert_eq!(
        the_refusal_at_load_in("x := a`b", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\""
    );
}

/// The name that carries an escape and then a quote.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the name
/// of the v1 carries the quote, and the escape that it carries does not end
/// it: the `if (1) a`b"c, *` is refused with "The following variable name
/// contains an illegal character:" and the name "a<backspace>"c".
#[test]
fn the_name_of_the_v1_carries_the_quote_through_the_escape() {
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b\"c, *", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\"c\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a`b\"c", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\"c\""
    );
    assert_eq!(
        the_refusal_at_load_in("x := a`b\"c", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\"c\""
    );
    // The quote that comes before the escape is a part of the name too, and
    // the escapes of the symbol are expanded: the `a"b`c` is the name "a"bc".
    assert_eq!(
        the_refusal_at_load_in("if (1) a\"b`c, *", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\"bc\""
    );
    // The two quotes are a part of the name.
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b\"\"c, *", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\"\"c\""
    );
    // The name of a call is the name that the escape made: the
    // `if (1) a`b"c(1)` is refused with "Call to nonexistent function." and
    // the name "a<backspace>"c(1)".
    assert_eq!(
        the_refusal_at_load_in("if (1) a`b\"c(1)", ahk::dialect::v1()),
        "Call to nonexistent function.\n     Specifically: a\u{8}\"c(1)"
    );
    // The name of a command of the v1 is a text, and the refusal is the same
    // one: the `StringLen, out, a`b"c` names the same name.
    assert_eq!(
        the_refusal_at_load_in("StringLen, out, a`b\"c", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a\u{8}\"c\""
    );
}

/// The name of a label of the v1 may not carry an escape.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the name
/// of a label of the v1 is the text that comes before the colon, and it may
/// not carry an escape: the `a`b:` is refused with "This line does not
/// contain a recognized action." and the text of the name.
#[test]
fn the_name_of_a_label_of_the_v1_may_not_carry_an_escape() {
    assert_eq!(
        the_refusal_at_load_in("a`b:", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a`b:"
    );
    assert_eq!(
        the_refusal_at_load_in("a`b\"c:", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a`b\"c:"
    );
    // The quote is not an escape: the `a"b:` is a label that the official
    // loads.
    ahk::parse_with("a\"b:\n", ahk::dialect::v1()).expect("the label loads");
    // The escape of the comment flag is the one that may be there: the
    // `a`;b:` is a label that the official loads.
    ahk::parse_with("a`;b:\n", ahk::dialect::v1()).expect("the label loads");
}

/// The percent sign in the tail of the `if` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the tail
/// of the `if` of the v1 is read as an expression, and the percent sign that
/// opens the name of a variable is refused in it: the `if (1) a%b` is refused
/// with "This parameter contains a variable name missing its ending percent
/// sign." and the text "a%b".
#[test]
fn the_percent_sign_of_the_tail_of_the_if_of_the_v1_is_refused() {
    assert_eq!(
        the_refusal_at_load_in("if (1) a%b", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) a%b(1)", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    // The tail of a command is refused the same way.
    assert_eq!(
        the_refusal_at_load_in("if (1) FileAppend, a%b, *", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    // The condition of the `if` and of the `while` is refused the same way.
    assert_eq!(
        the_refusal_at_load_in("if (1%b) x", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: 1%b"
    );
    assert_eq!(
        the_refusal_at_load_in("while (1%b) x", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: 1%b"
    );
    // The legacy condition is refused the same way.
    assert_eq!(
        the_refusal_at_load_in("if a%b = 1", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: a%b"
    );
    // The name that the script builds and does not close is refused too.
    assert_eq!(
        the_refusal_at_load_in("if (1) %v", ahk::dialect::v1()),
        "This parameter contains a variable name missing its ending percent sign.\n     Specifically: %v"
    );
    assert_eq!(
        the_refusal_at_load_in("if (1) %%", ahk::dialect::v1()),
        "Empty variable reference (%%).\n     Specifically: %%"
    );
    // The name that the script builds and closes is a script that loads.
    ahk::parse_with("if (1) %v%\n", ahk::dialect::v1()).expect("the script loads");
}

/// The name that carries an escape and then a quote, in the v2.
///
/// Measured on the binary of AutoHotkey v2.0.33 on 2026-11-27: the text
/// that is not closed is refused when the lines of the script are read, and
/// the refusal of the load is the one that is reported: the `x := a`b"c` is
/// refused with the refusal of the quote that is not closed and the line of
/// the script, and not with the complaint of the backtick, which is a
/// refusal of an expression.
///
/// The tree stopped the name at the escape, and the complaint of the
/// expression came before the refusal of the load.
#[test]
fn the_name_that_carries_an_escape_and_then_a_quote_in_the_v2() {
    assert_eq!(
        the_refusal_at_load_in("x := a`b\"c", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: x := a`b\"c"
    );
    // The condition of the `if` is refused the same way.
    assert_eq!(
        the_refusal_at_load_in("if a`b\"c", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: if a`b\"c"
    );
    assert_eq!(
        the_refusal_at_load_in("if a`b\"c = 1", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: if a`b\"c = 1"
    );
    // The quote that comes before the escape is a text that is not closed
    // too.
    assert_eq!(
        the_refusal_at_load_in("x := a\"b`c", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: x := a\"b`c"
    );
    assert_eq!(
        the_refusal_at_load_in("x := a\"b", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: x := a\"b"
    );
    // The name of a call and the name of a parameter are refused the same
    // way.
    assert_eq!(
        the_refusal_at_load_in("x := a`b\"c(1)", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: x := a`b\"c(1)"
    );
    assert_eq!(
        the_refusal_at_load_in("f(a`b\"c)", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: f(a`b\"c)"
    );
    // The name of a variable and the name of a label are refused the same
    // way.
    assert_eq!(
        the_refusal_at_load_in("a`b\"c := 1", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: a`b\"c := 1"
    );
    assert_eq!(
        the_refusal_at_load_in("a`b\"c:", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: a`b\"c:"
    );
    // The parameter of a command of the v2 is refused the same way.
    assert_eq!(
        the_refusal_at_load_in("MsgBox, a`b\"c", ahk::dialect::v2()),
        "Missing \"\"\"\n     Specifically: MsgBox, a`b\"c"
    );
    // The escape alone is a refusal of an expression, and it keeps its
    // answer.
    assert_eq!(
        the_refusal_at_load_in("x := a`b", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8}"
    );
    // The quote that is closed is a text, and the escape is a refusal of an
    // expression: it keeps its answer too.
    assert_eq!(
        the_refusal_at_load_in("x := a`b\"c\"", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8}\"c\""
    );
    // The two quotes are a text that is closed: the escape is a refusal of
    // an expression.
    assert_eq!(
        the_refusal_at_load_in("x := a`b\"\"c", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \u{8}\"\"c"
    );
}

/// The text of the line that holds no action, in the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the text
/// that the refusal names is the text of the script, and not the name that
/// the escape made: the `a`b"c` is refused with "This line does not contain
/// a recognized action." and the text `a`b"c`, and the tree expanded the
/// escape before naming it.
///
/// The spaces of the script are a part of the text, and the comment that
/// ends the line is not: the `a  b` is the text "a  b", and the `a`b ;
/// comment` is the text "a`b".
#[test]
fn the_text_of_the_line_that_holds_no_action_in_the_v1() {
    assert_eq!(
        the_refusal_at_load_in("a`b", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a`b"
    );
    assert_eq!(
        the_refusal_at_load_in("a`b\"c", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a`b\"c"
    );
    assert_eq!(
        the_refusal_at_load_in("a\"b`c", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a\"b`c"
    );
    // The name of a label keeps its answer: the text of the name is the text
    // of the script.
    assert_eq!(
        the_refusal_at_load_in("a`b\"c:", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a`b\"c:"
    );
    // The escape before the comment flag is not a part of the text, and the
    // flag is a literal there.
    assert_eq!(
        the_refusal_at_load_in("a`;b", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a;b"
    );
    // The comment that ends the line is not a part of the text.
    assert_eq!(
        the_refusal_at_load_in("a`b ; comment", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a`b"
    );
    // The spaces of the script are a part of the text.
    assert_eq!(
        the_refusal_at_load_in("a  b", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a  b"
    );
    // The line that holds no action and that is not a label: the escape
    // before the colon is a part of the text.
    assert_eq!(
        the_refusal_at_load_in("a`:b", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a`:b"
    );
    // The line that holds no action with a quote keeps its answer.
    assert_eq!(
        the_refusal_at_load_in("a\"b", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: a\"b"
    );
}

/// The backslash of the v2 is not a letter of a name, and it is an illegal
/// character in an expression.
///
/// Measured on the binary of AutoHotkey v2.0.33 on 2026-11-27: the backslash
/// is not a letter of a name of the v2, and it is an illegal character in an
/// expression: the `x := a\b` is refused with "Illegal character in
/// expression." and the text that begins at it, "\b".
///
/// The line that begins with a name and that carries the backslash is a line
/// that holds no action: the `A\B := 1` is refused with "This line does not
/// contain a recognized action." and the line of the script.
#[test]
fn the_backslash_of_the_v2_is_an_illegal_character_in_an_expression() {
    let error = ahk::parse_with("x := a\\b\n", ahk::dialect::v2())
        .expect_err("the backslash is an illegal character in an expression");
    assert_eq!(
        error.message,
        "Illegal character in expression.\n     Specifically: \\b"
    );
    assert_eq!(error.line, 1);
    // The name of the expression is a name of a variable of the v2, and the
    // backslash is not a letter of it.
    assert_eq!(
        the_refusal_at_load_in("x := A\\B", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \\B"
    );
    // The name that the script builds is refused the same way, and the
    // complaint of the backslash comes before the one of the name that is not
    // closed.
    assert_eq!(
        the_refusal_at_load_in("x := %a\\b%", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \\b%"
    );
    // The condition of the `if` is an expression, and the text that is named
    // ends at the bracket that closes it.
    assert_eq!(
        the_refusal_at_load_in("if (a\\b)", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \\b)"
    );
    assert_eq!(
        the_refusal_at_load_in("if (a\\b = 1)", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \\b = 1)"
    );
    // The line that begins with a name and that carries the backslash holds
    // no action.
    assert_eq!(
        the_refusal_at_load_in("A\\B := 1", ahk::dialect::v2()),
        "This line does not contain a recognized action.\n     Specifically: A\\B := 1"
    );
    assert_eq!(
        the_refusal_at_load_in("A\\B", ahk::dialect::v2()),
        "This line does not contain a recognized action.\n     Specifically: A\\B"
    );
    // The member of the target is a name, and the backslash that comes after
    // it holds no action too.
    assert_eq!(
        the_refusal_at_load_in("A.B\\C := 1", ahk::dialect::v2()),
        "This line does not contain a recognized action.\n     Specifically: A.B\\C := 1"
    );
    // The item of the target is an expression, and the complaint of the
    // backslash is the one of the expression.
    assert_eq!(
        the_refusal_at_load_in("A[1]\\B := 1", ahk::dialect::v2()),
        "Illegal character in expression.\n     Specifically: \\B := 1"
    );
    // The parameter of a command is refused before the expression of it is
    // read.
    assert_eq!(
        the_refusal_at_load_in("MsgBox, a\\b", ahk::dialect::v2()),
        "Function calls require a space or \"(\".  Use comma only between parameters.\n     Specifically: MsgBox, a\\b"
    );
    // The backslash of a text is a backslash.
    ahk::parse_with("x := \"a\\b\"\n", ahk::dialect::v2())
        .expect("the backslash of a text is a text");
}

/// The padding of the complaint of the `between` of the legacy `if` of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the word
/// of the form is replaced by a comma and by the spaces that keep the length
/// of the line, and the name that an escape made is shorter than the name
/// that the script wrote: the `if a`b between c, d` is refused with the text
/// "if a`b ,       c, d".
///
/// The bound that is not there is padded too: the `if x between` is refused
/// with the six spaces that the word of the form takes.
#[test]
fn the_padding_of_the_complaint_of_the_between_keeps_the_length_of_the_line() {
    assert_eq!(
        the_refusal_at_load_in("if a`b between c, d", ahk::dialect::v1()),
        "BETWEEN requires the word AND.\n     Specifically: if a`b ,       c, d"
    );
    assert_eq!(
        the_refusal_at_load_in("if a between c, d", ahk::dialect::v1()),
        "BETWEEN requires the word AND.\n     Specifically: if a ,       c, d"
    );
    // The name that the escape made is shorter, and the padding keeps the
    // length of the line.
    assert_eq!(
        the_refusal_at_load_in("if x between 1", ahk::dialect::v1()),
        "BETWEEN requires the word AND.\n     Specifically: if x ,       1"
    );
    assert_eq!(
        the_refusal_at_load_in("if x between", ahk::dialect::v1()),
        "BETWEEN requires the word AND.\n     Specifically: if x ,      "
    );
    // The backslash of the v1 is a letter of a name, and the line keeps its
    // length.
    assert_eq!(
        the_refusal_at_load_in("if a\\b between c, d", ahk::dialect::v1()),
        "BETWEEN requires the word AND.\n     Specifically: if a\\b ,       c, d"
    );
    // The comment that ends the line is not a part of the text.
    assert_eq!(
        the_refusal_at_load_in("if x between 1 ; comment", ahk::dialect::v1()),
        "BETWEEN requires the word AND.\n     Specifically: if x ,       1"
    );
}

/// The `is` of the legacy condition of the v1 names the type that was written.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the type
/// that the v1 does not know is refused with "Parameter #2 invalid." and the
/// text of the type, and the type that is not there is refused with "\"is\"
/// requires at least 2 parameters." and the text of the condition up to the
/// word.
#[test]
fn the_is_of_the_legacy_if_of_the_v1_names_the_type_that_was_written() {
    assert_eq!(
        the_refusal_at_load_in("if x is 1", ahk::dialect::v1()),
        "Parameter #2 invalid.\n     Specifically: 1"
    );
    assert_eq!(
        the_refusal_at_load_in("if x is Object", ahk::dialect::v1()),
        "Parameter #2 invalid.\n     Specifically: Object"
    );
    // The `not` that comes after the word is the negation of the form, and the
    // text that is named is the type and not the `not`.
    assert_eq!(
        the_refusal_at_load_in("if x is not 1", ahk::dialect::v1()),
        "Parameter #2 invalid.\n     Specifically: 1"
    );
    // The text of the type is the rest of the line.
    assert_eq!(
        the_refusal_at_load_in("if x is 1 or 2", ahk::dialect::v1()),
        "Parameter #2 invalid.\n     Specifically: 1 or 2"
    );
    assert_eq!(
        the_refusal_at_load_in("if x is between 1 and 2", ahk::dialect::v1()),
        "Parameter #2 invalid.\n     Specifically: between 1 and 2"
    );
    // The comment that ends the line is not a part of the text.
    assert_eq!(
        the_refusal_at_load_in("if x is 1 ; comment", ahk::dialect::v1()),
        "Parameter #2 invalid.\n     Specifically: 1"
    );
    // The type that is not there wants a parameter, and the text that is named
    // is the condition up to the word.
    assert_eq!(
        the_refusal_at_load_in("if x is", ahk::dialect::v1()),
        "\"is\" requires at least 2 parameters.\n     Specifically: if x"
    );
    // The `not` that comes after the word is a part of the name of the form.
    assert_eq!(
        the_refusal_at_load_in("if x is not", ahk::dialect::v1()),
        "\"is not\" requires at least 2 parameters.\n     Specifically: if x"
    );
}

/// The text of the type of the `is` of the legacy condition of the v1 is the
/// text that the escape makes.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the type is
/// a parameter of the form, and the escapes of it are made: the `if x is
/// a`b` is refused with "Parameter #2 invalid." and the "a<backspace>", and
/// the `if x is a`;b` with the "a;b". The escape at the end of the line
/// carries nothing: the `if x is Integer`` is a script that loads.
#[test]
fn the_text_of_the_type_of_the_is_of_the_v1_is_the_text_that_the_escape_makes() {
    assert_eq!(
        the_refusal_at_load_in("if x is a`b", ahk::dialect::v1()),
        "Parameter #2 invalid.\n     Specifically: a\u{8}"
    );
    assert_eq!(
        the_refusal_at_load_in("if x is a`;b", ahk::dialect::v1()),
        "Parameter #2 invalid.\n     Specifically: a;b"
    );
    // The escape at the end of the line carries nothing, and the type of it is
    // the "Integer".
    ahk::parse_with("if x is Integer`", ahk::dialect::v1())
        .expect("the escape at the end of the line carries nothing");
    // The escape of the name of the type is made too.
    ahk::parse_with("if x is `Integer", ahk::dialect::v1())
        .expect("the escape of the name of the type is made");
}

/// The `not` that comes before the word of the `is` is not a form of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the `not`
/// that comes before the word of the form is a form of the v1 for the `in`,
/// the `contains` and the `between`, and it is not one for the `is`: the line
/// holds no action, and the word "not" is replaced by a comma and by the
/// spaces that keep the length of the line.
#[test]
fn the_not_before_the_is_of_the_legacy_if_of_the_v1_is_not_a_form() {
    assert_eq!(
        the_refusal_at_load_in("if x not is 1", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: if x ,   is 1"
    );
    assert_eq!(
        the_refusal_at_load_in("if x not is", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: if x ,   is"
    );
    assert_eq!(
        the_refusal_at_load_in("if x not is Integer", ahk::dialect::v1()),
        "This line does not contain a recognized action.\n     Specifically: if x ,   is Integer"
    );
}

/// The name of the variable of the legacy `if` of the v1 is looked at before
/// the type of the `is`.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
/// `if a;b is 1` is refused with "The following variable name contains an
/// illegal character:" and not with "Parameter #2 invalid.", and the type that
/// is not there is refused before the name.
#[test]
fn the_name_of_the_variable_of_the_is_of_the_v1_is_looked_at_first() {
    assert_eq!(
        the_refusal_at_load_in("if a;b is 1", ahk::dialect::v1()),
        "The following variable name contains an illegal character:\n\"a;b\""
    );
    assert_eq!(
        the_refusal_at_load_in("if a;b is", ahk::dialect::v1()),
        "\"is\" requires at least 2 parameters.\n     Specifically: if a;b"
    );
}

/// The types that the `is` of the legacy condition of the v1 knows are carried.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the
/// `if x is Integer` and the `if x is %y%` are scripts that load, and the
/// words of the type are words and not letters.
#[test]
fn the_types_that_the_is_of_the_legacy_if_of_the_v1_knows_are_carried() {
    for source in [
        "if x is Integer",
        "if x is not Integer",
        "if x is integer",
        "if x is %y%",
    ] {
        ahk::parse_with(source, ahk::dialect::v1())
            .unwrap_or_else(|error| panic!("{source}: {}", error.message));
    }
}

/// The refusal of the `if` of the v2 names the line of the `if`.
///
/// Measured on the binary of the v2.0.33 on 2026-11-27: the construct names
/// its own word, and the line of the refusal is the line of the construct --
/// and not the line that comes after it. The `if x is 1` of the first line
/// of a script is refused with "Unexpected \"If\"" and the line 1, and the
/// `while 1` of the second line of a script is refused with "Unexpected
/// \"While\"" and the line 2.
#[test]
fn the_refusal_of_the_if_of_the_v2_names_the_line_of_the_construct() {
    for (source, message, line) in [
        ("if x is 1\n", "Unexpected \"If\"", 1),
        ("if x is Object\n", "Unexpected \"If\"", 1),
        ("if x is Integer\n", "Unexpected \"If\"", 1),
        ("if (x)\n", "Unexpected \"If\"", 1),
        ("if (x) y := 1\n", "Unexpected \"If\"", 1),
        ("if ()\n", "Unexpected \"If\"", 1),
        ("if x is\n  y := 1\n", "Unexpected \"If\"", 1),
        ("while 1\n", "Unexpected \"While\"", 1),
        ("for x in y\n", "Unexpected \"For\"", 1),
        ("loop 1\n", "Unexpected \"Loop\"", 1),
        ("try\n", "Unexpected \"Try\"", 1),
        ("z := 0\nwhile 1\n", "Unexpected \"While\"", 2),
    ] {
        let error = ahk::parse_with(source, ahk::dialect::v2())
            .expect_err("the script is refused when it loads");
        assert_eq!(error.message, message, "{source}");
        assert_eq!(error.line, line, "{source}");
    }
}

/// The condition of the `if` of the v2 that fails is the refusal of the load.
///
/// Measured on the binary of the v2.0.33 on 2026-11-27: the script is loaded
/// in two phases, and the refusal of the load is the one that is reported.
/// The `is` of the v2 without a type is the refusal of the load, and the
/// `if` names itself: the `if x is` is refused with "Unexpected \"If\"" and
/// the line of the `if`, and not with the complaint of the expression of it
/// ("Missing operand.").
#[test]
fn the_condition_of_the_if_of_the_v2_that_fails_names_the_construct() {
    for (source, message) in [
        ("if x is\n", "Unexpected \"If\""),
        ("if x is 1\n", "Unexpected \"If\""),
        ("if x is Object\n", "Unexpected \"If\""),
        ("if 1 +\n", "Unexpected \"If\""),
        ("if not\n", "Unexpected \"If\""),
        ("if x and\n", "Unexpected \"If\""),
        ("if x .\n", "Unexpected \"If\""),
        ("while 1 +\n", "Unexpected \"While\""),
    ] {
        let error = ahk::parse_with(source, ahk::dialect::v2())
            .expect_err("the script is refused when it loads");
        assert_eq!(error.message, message, "{source}");
        assert_eq!(error.line, 1, "{source}");
    }
}

/// The bracket of the condition of the v2 keeps its own complaint.
///
/// Measured on the binary of the v2.0.33 on 2026-11-27: the bracket that is
/// not closed is refused when the lines of the script are read, and the
/// refusal of the load is the one that is reported: the `if (` is refused
/// with "Missing \")\"" and the line of the `if`.
#[test]
fn the_bracket_of_the_condition_of_the_if_of_the_v2_keeps_its_complaint() {
    let error = ahk::parse_with("if (\n", ahk::dialect::v2())
        .expect_err("the script is refused when it loads");
    assert_eq!(error.message, "Missing \")\"\n     Specifically: if (");
    assert_eq!(error.line, 1);
    let error = ahk::parse_with("if [1\n", ahk::dialect::v2())
        .expect_err("the script is refused when it loads");
    assert_eq!(error.message, "Missing \"]\"\n     Specifically: if [1");
    assert_eq!(error.line, 1);
}

/// The `if` of the v1 keeps its answers.
///
/// Measured on the binary of AutoHotkey v1.1.37.02 on 2026-11-27: the `is`
/// of the legacy condition of the v1 names the type that was written, and
/// the type that is not there wants a parameter. The refusal of the `if` of
/// the v1 is the one of the expression of it.
#[test]
fn the_if_of_the_v1_keeps_its_answers() {
    for (source, message) in [
        (
            "if x is 1\n",
            "Parameter #2 invalid.\n     Specifically: 1",
        ),
        (
            "if x is Object\n",
            "Parameter #2 invalid.\n     Specifically: Object",
        ),
        (
            "if x is not 1\n",
            "Parameter #2 invalid.\n     Specifically: 1",
        ),
        (
            "if x is between 1 and 2\n",
            "Parameter #2 invalid.\n     Specifically: between 1 and 2",
        ),
        (
            "if x is\n",
            "\"is\" requires at least 2 parameters.\n     Specifically: if x",
        ),
    ] {
        let error = ahk::parse_with(source, ahk::dialect::v1())
            .expect_err("the script is refused when it loads");
        assert_eq!(error.message, message, "{source}");
        assert_eq!(error.line, 1, "{source}");
    }
}

#[test]
fn a_replacement_callback_is_called_once_per_match_in_the_v2_1() {
    // Measured on the documentation of v2.1-alpha (`RegExReplace.htm`) and
    // on `source/lib/regex.cpp`: the callback receives the match object,
    // reads its groups and answers the text of the replacement. The v2 has
    // no callback, and treats the function value as the text "func".
    let source = concat!(
        "Add(Match) {\n",
        "    return Match[1] \"+\" Match[2]\n",
        "}\n",
        "n := 0\n",
        "r := RegExReplace(\"123+6567=\", \"^(\\d+)\\+(\\d+)=\", Add, &n)\n",
        "FileAppend r \"|\" n, \"*\"\n",
    );
    let (report, _) = run_in(source, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["123+6567|1"]);

    // Measured on AutoHotkey v2.0.33: v2 has no callback and rejects a Func
    // as parameter #3 with TypeError (instead of stringifying it as "func").
    let (report, _) = run_in(source, ahk::dialect::v2());
    assert!(!report.ok, "{:?}", report.output);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #3 of RegExReplace requires a String, but received a Func.")
    );
}

#[test]
fn a_fat_arrow_replacement_callback_and_text_replacement_keep_their_places() {
    // The callback of a v2.1 match reads the whole match with `.0`, and the
    // limit still bounds the swaps. A third parameter that is text keeps
    // the v2 meaning in both dialects.
    let source = concat!(
        "r := RegExReplace(\"a1b22\", \"[0-9]+\", m => \"[\" m.0 \"]\")\n",
        "s := RegExReplace(\"a1b22\", \"[0-9]+\", m => \"[\" m.0 \"]\", , 1)\n",
        "t := RegExReplace(\"a1b2\", \"[0-9]\", \"#\")\n",
        "FileAppend r \"|\" s \"|\" t, \"*\"\n",
    );
    let (report, _) = run_in(source, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a[1]b[22]|a[1]b22|a#b#"]);

    // Measured on AutoHotkey v2.0.33: v2 has no callback and rejects a Func
    // as parameter #3 with TypeError.
    let (report, _) = run_in(source, ahk::dialect::v2());
    assert!(!report.ok, "{:?}", report.output);
    assert_eq!(
        report.error.as_deref(),
        Some("Parameter #3 of RegExReplace requires a String, but received a Func.")
    );
}

#[test]
fn list_vars_shows_the_unset_variables_in_the_v2_1() {
    // Measured on the notes of v2.1-alpha.3: an absent value is written
    // `name: unset` instead of the length and capacity the v2 writes. The
    // tree's listing writes `name[value]` for a variable that has a value,
    // and the v2 leaves a name without a value out altogether.
    let source = concat!(
        "set := 7\n",
        "gone := unset\n",
        "ListVars()\n",
    );
    let (report, _) = run_in(source, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["a_args[array]", "a_linefile[*]", "gone: unset", "set[7]"]
    );

    let (report, _) = run_in(source, ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["a_args[array]", "a_linefile[*]", "set[7]"]
    );
}

#[test]
fn a_null_in_a_replacement_is_kept_in_the_v2_1() {
    // Measured on the notes of v2.1-alpha.10: the replacement no longer
    // ends at the first null. The v1 and the v2 hand a zero-terminated
    // text to the regex library, so the tail after the null is dropped;
    // the rest of the text being searched is still written.
    let source = concat!(
        "r := RegExReplace(\"a b\", \"a\", \"x\" Chr(0) \"y\")\n",
        "FileAppend StrLen(r) \"|\" r, \"*\"\n",
    );
    let (report, _) = run_in(source, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["5|x\0y b"]);

    let (report, _) = run_in(source, ahk::dialect::v2());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["3|x b"]);
}

#[test]
fn a_switch_without_a_subject_takes_the_first_true_case() {
    let (report, _) = run(concat!(
        "x := 0\n",
        "switch {\n",
        "    case 1 > 2: x := 1\n",
        "    case 2 > 1: x := 2\n",
        "    default: x := 3\n",
        "}\n",
        "FileAppend x, \"*\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn the_equal_sign_of_v1_is_refused_but_the_ternary_is_an_expression() {
    let (report, _) = run(concat!(
        "x := 1\n",
        "x = 1 ? y := 2 : 0\n",
        "FileAppend y, \"*\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["2"]);

    let refusal = ahk::parse("x := 1\nx = 1\n").expect_err("v2 refuses the v1 assignment");
    assert!(
        refusal.message.contains("Did you mean to use"),
        "{refusal:?}"
    );
}

#[test]
fn a_ternary_statement_may_begin_with_a_name() {
    let (report, _) = run(concat!(
        "title := true\n",
        "title ? y := 1 : ''\n",
        "FileAppend y, \"*\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);
}

#[test]
fn a_dynamic_member_is_a_target_of_a_chained_assignment() {
    let (report, _) = run(concat!(
        "o := {}\n",
        "key := 'pro'\n",
        "sink := o.%key%Suffix := 'v'\n",
        "FileAppend o.proSuffix \",\" sink, \"*\"\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["v,v"]);
}

#[test]
fn a_line_that_begins_with_an_operator_continues_the_expression() {
    let script = "a := 1\nb := 0\nif a\n    or b\n    FileAppend \"yes\", \"*\"\n";
    let (report, _) = run(script);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["yes"]);

    // A hotkey with a caret is not the continuation of the line above it.
    let two = "^a::FileAppend \"a\", \"*\"\n^b::FileAppend \"b\", \"*\"\n";
    let statements = ahk::parse(two).expect("two hotkeys parse");
    assert_eq!(statements.len(), 2, "{statements:?}");
}

#[test]
fn a_combination_hotkey_may_carry_the_tilde() {
    let statements = ahk::parse("~LControl & WheelUp::ToolTip \"x\"\n").expect("parses");
    assert!(!statements.is_empty());
}

#[test]
fn a_hot_if_condition_may_continue_on_the_next_line() {
    let source = concat!(
        "#HotIf WinActive(\"a\")\n",
        "    or WinActive(\"b\")\n",
        "F1::FileAppend \"x\", \"*\"\n",
    );
    let statements = ahk::parse(source).expect("parses");
    assert!(!statements.is_empty());
}

#[test]
fn v2_1_class_call_creates_dynamic_classes_and_struct_subclasses() {
    // Measured on the binary of v2.1-alpha.39: the class that a call of
    // `Class` makes has no name of its own, so `Type` of an instance of it
    // is an empty text; the layouts of the struct subclasses are the ones
    // the fields and the pack ask for.
    let (report, _) = run_in(
        concat!(
            "C := Class(Map)\n",
            "POINT := Class(Struct)\n",
            "DefineProp(POINT.Prototype, 'x', {type: Int32})\n",
            "DefineProp(POINT.Prototype, 'y', {type: Int32})\n",
            "AB := Class(Struct)\n",
            "DefineProp(AB.Prototype, 'a', {type: Int8})\n",
            "DefineProp(AB.Prototype, 'b', {type: Int32, pack: 1})\n",
            "MsgBox Type(C()) \"|\" POINT().Size \"|\" AB().Size\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["|8|5"]);
}

#[test]
fn v2_1_unset_item_and_member_lookups_return_unset_and_compat_mode_throws() {
    // Measured on the binary of v2.1-alpha.39: an unset item, a missing key
    // and a missing member are failures in the v2.1 mode -- they answer
    // `UnsetItemError`, `MethodError` and `PropertyError`, and not the
    // absent value.
    let (report, _) = run_in(
        concat!(
            "a := [1, unset]\n",
            "m := Map()\n",
            "o := {}\n",
            "try {\n",
            "    v := a[2]\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"a\" e.__Class \"|\" e.Message\n",
            "}\n",
            "try {\n",
            "    v := a.Get(2)\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"b\" e.__Class \"|\" e.Message\n",
            "}\n",
            "try {\n",
            "    v := m[\"k\"]\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"c\" e.__Class \"|\" e.Message\n",
            "}\n",
            "try {\n",
            "    v := m.Delete(\"k\")\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"d\" e.__Class \"|\" e.Message\n",
            "}\n",
            "try {\n",
            "    v := o.GetMethod(\"x\")\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"e\" e.__Class \"|\" e.Message\n",
            "}\n",
            "try {\n",
            "    v := o.GetOwnPropDesc(\"x\")\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"f\" e.__Class \"|\" e.Message\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "aUnsetItemError|Item has no value.",
            "bUnsetItemError|Item has no value.",
            "cUnsetItemError|Item has no value.",
            "dUnsetItemError|Item has no value.",
            "eMethodError|This value of type \"Object\" has no method named \"x\".",
            "fPropertyError|This value of type \"Object\" has no property named \"x\".",
        ]
    );

    // In v2.0 compatibility mode, missing lookups still throw as in v2.0.33.
    let (report, _) = run_in(
        concat!(
            "#Requires AutoHotkey 2.0\n",
            "m := Map()\n",
            "try {\n",
            "    v := m[\"k\"]\n",
            "    MsgBox \"no throw\"\n",
            "} catch as e {\n",
            "    MsgBox \"threw\"\n",
            "}\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["threw"]);
}

#[test]
fn v2_1_struct_array_propref_dotted_ptr_and_nested_value_accessor() {
    // Measured on the binary of v2.1-alpha.39: the property reference, the
    // dotted pointer of a struct that is declared after the one that names
    // it, and the nested `__value` accessor of a field whose type is a
    // struct answer the same in the tree and in the reference.
    let (report, _) = run_in(
        concat!(
            "o := {x: 42}\n",
            "r := PropRef(o, \"x\")\n",
            "struct S1 {\n",
            "    P1 : S2.Ptr\n",
            "}\n",
            "struct S2 {\n",
            "    P2 : S1\n",
            "    P3 : Int32\n",
            "}\n",
            "struct BoolBox {\n",
            "    raw : UInt8\n",
            "    __value {\n",
            "        get => this.raw\n",
            "        set => this.raw := !!value\n",
            "    }\n",
            "}\n",
            "struct Holder {\n",
            "    flag : BoolBox\n",
            "}\n",
            "h := Holder()\n",
            "h.flag := \"truthy\"\n",
            "MsgBox %r% \"|\" (S1().Size > 0) \"|\" h.flag\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42|1|1"]);

    // The `Offset` of the descriptor of a typed property of a packed class:
    // the tree answers it, and the reference has no `Offset` on that
    // descriptor (measured on the binary of v2.1-alpha.39, not carried).
    let (report, _) = run_in(
        concat!(
            "class Packed {\n",
            "    #StructPack 1\n",
            "    a : Int8\n",
            "    b : Int32\n",
            "}\n",
            "MsgBox Packed.Prototype.GetOwnPropDesc(\"b\").Offset\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["1"]);

    let (report, _) = run_in(
        "a := Int32[3]()\na[1] := 7\nMsgBox a[1] \",\" ObjGetDataSize(a)\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7,12"]);
}

#[test]
fn v2_1_multi_parameter_anonymous_and_named_function_expressions() {
    let (report, _) = run_in(
        concat!(
            "add := (a, b) {\n",
            "    return a + b\n",
            "}\n",
            "Apply(fn, x, y) {\n",
            "    return fn(x, y)\n",
            "}\n",
            "MakeAdder(n) {\n",
            "    return (x) {\n",
            "        return x + n\n",
            "    }\n",
            "}\n",
            "plus10 := MakeAdder(10)\n",
            "mul := Apply((a, b) {\n",
            "    return a * b\n",
            "}, 3, 4)\n",
            "if (1) {\n",
            "    ok := 1\n",
            "}\n",
            "MsgBox add(2, 5) \"|\" mul \"|\" plus10(5) \"|\" ok\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["7|12|15|1"]);
}

#[test]
fn v2_1_call_expression_struct_field_types_and_cstring() {
    let (report, _) = run_in(
        concat!(
            "CString(n, cp:=\"UTF-16\") {\n",
            "    c := Class(Struct)\n",
            "    unitSize := StrPut(\"\", cp)\n",
            "    DefineProp(c.Prototype, '_chars', {type: unitSize=2 ? UInt16[n] : Int8[n]})\n",
            "    DefineProp(c.Prototype, '__value', {\n",
            "        get: (this)        => StrGet(this,, cp),\n",
            "        set: (this, value) => StrPut(value, this,, cp)\n",
            "    })\n",
            "    return c\n",
            "}\n",
            "struct XStruct {\n",
            "    str : CString(32, \"UTF-8\")\n",
            "    wide : CString(16, \"UTF-16\")\n",
            "}\n",
            "x := XStruct()\n",
            "x.str := \"Hello!\"\n",
            "x.wide := \"World\"\n",
            "MsgBox x.str \"|\" x.wide \"|\" XStruct.Size\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["Hello!|World|64"]);
}

#[test]
fn v2_1_dllcall_struct_marshaling_by_value_ptr_varref_and_return() {
    #[derive(Default)]
    struct StructNativeDesktop {
        calls: Vec<(String, Vec<ahk::dll::NativeArg>)>,
    }
    impl Desktop for StructNativeDesktop {}
    impl Pictures for StructNativeDesktop {}
    impl Network for StructNativeDesktop {}
    impl Sound for StructNativeDesktop {}
    impl Machine for StructNativeDesktop {}
    impl Dialogs for StructNativeDesktop {}
        impl Windows for StructNativeDesktop {}
    impl WindowsRead for StructNativeDesktop {
    }
    impl WindowsChange for StructNativeDesktop {
    }
    impl Files for StructNativeDesktop {}
    impl Clipboard for StructNativeDesktop {}
    impl Timers for StructNativeDesktop {}
    impl Hotkeys for StructNativeDesktop {}
    impl Keyboard for StructNativeDesktop {
        fn type_text(&mut self, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> {
            Ok("ok".into())
        }
    }
    impl Pointer for StructNativeDesktop {
        fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> {
            Ok("ok".into())
        }
    }
    impl Screen for StructNativeDesktop {
        fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> {
            Ok("0x000000".into())
        }
    }
    impl Processes for StructNativeDesktop {
        fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Com for StructNativeDesktop {}
    impl Native for StructNativeDesktop {
        fn call_native(
            &mut self,
            call: &mut ahk::dll::NativeCall,
        ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
            self.calls.push((call.function.clone(), call.arguments.clone()));
            match call.function.as_str() {
                "WindowFromPoint" => {
                    let packed = match call.arguments.first().map(|a| &a.value) {
                        Some(ahk::dll::NativeValue::Integer(n)) => *n,
                        _ => 0,
                    };
                    let x = (packed & 0xffff_ffff) as i32;
                    let y = ((packed >> 32) & 0xffff_ffff) as i32;
                    Ok(ahk::dll::NativeResult {
                        kind: call.returns,
                        value: ahk::dll::NativeValue::Integer((x * 100 + y) as i64),
                    })
                }
                "GetCursorPos" => Ok(ahk::dll::NativeResult {
                    kind: call.returns,
                    value: ahk::dll::NativeValue::Integer(1),
                }),
                "lldiv" => {
                    let mut bytes = Vec::with_capacity(16);
                    bytes.extend_from_slice(&8766i64.to_le_bytes());
                    bytes.extend_from_slice(&549i64.to_le_bytes());
                    Ok(ahk::dll::NativeResult {
                        kind: call.returns,
                        value: ahk::dll::NativeValue::Bytes(bytes),
                    })
                }
                "LoadLibrary" => {
                    let is_good = match call.arguments.first().map(|a| &a.value) {
                        Some(ahk::dll::NativeValue::Bytes(b)) => {
                            ahk::dll::decode(b, ahk::dll::NativeType::Str) == "gdiplus"
                        }
                        _ => false,
                    };
                    Ok(ahk::dll::NativeResult {
                        kind: call.returns,
                        value: ahk::dll::NativeValue::Integer(if is_good { 0x1234 } else { 0 }),
                    })
                }
                _ => Ok(ahk::dll::NativeResult {
                    kind: call.returns,
                    value: ahk::dll::NativeValue::Integer(0),
                }),
            }
        }
    }

    let source = concat!(
        "struct Point {\n",
        "    x : Int32, y : Int32\n",
        "}\n",
        "struct lldiv_t {\n",
        "    quot : Int64, rem : Int64\n",
        "}\n",
        "struct LoadedHModule {\n",
        "    h : IntPtr\n",
        "    __value => this.h ? this : throw(OSError(\"load failed\"))\n",
        "}\n",
        "WindowFromPoint := DllCall.Bind(\"WindowFromPoint\", Point, unset, \"uptr\")\n",
        "GetCursorPos := DllCall.Bind(\"GetCursorPos\", Point.Ptr, unset)\n",
        "pt1 := Point(10, 25)\n",
        "w := WindowFromPoint(pt1)\n",
        "GetCursorPos(&pt2)\n",
        "res := DllCall(\"ucrtbase\\lldiv\", \"int64\", 31558149, \"int64\", 3600, lldiv_t)\n",
        "hmod := DllCall(\"LoadLibrary\", \"str\", \"gdiplus\", LoadedHModule)\n",
        "err := \"none\"\n",
        "try {\n",
        "    DllCall(\"LoadLibrary\", \"str\", \"missing\", LoadedHModule)\n",
        "} catch as e {\n",
        "    err := e.Message\n",
        "}\n",
        "MsgBox w \"|\" (pt2 is Point) \"|\" pt2.Size \"|\" res.quot \",\" res.rem \"|\" hmod.h \"|\" err\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::v2_1()).expect("parses");
    let mut desktop = StructNativeDesktop::default();
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2_1())
        .with_source(source)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec!["1025|1|8|8766,549|4660|load failed"]
    );
    // Verify `GetCursorPos` received a pointer argument for `&pt2`.
    let gcp = desktop
        .calls
        .iter()
        .find(|(name, _)| name == "GetCursorPos")
        .expect("GetCursorPos was called");
    assert_eq!(gcp.1.len(), 1);
    assert_eq!(gcp.1[0].kind, ahk::dll::NativeType::Ptr);
}

#[test]
fn v2_1_gui_dpiresize_modeless_menu_send_blind_and_wheel_remaps() {
    #[derive(Default)]
    struct V21UiDesktop {
        menu_shows: Vec<String>,
        events: Vec<String>,
    }
    impl Desktop for V21UiDesktop {}
    impl Pictures for V21UiDesktop {}
    impl Network for V21UiDesktop {}
    impl Sound for V21UiDesktop {}
    impl Machine for V21UiDesktop {}
    impl Dialogs for V21UiDesktop {}
    impl Files for V21UiDesktop {}
    impl Clipboard for V21UiDesktop {}
    impl Timers for V21UiDesktop {}
    impl Hotkeys for V21UiDesktop {}
    impl Screen for V21UiDesktop {
        fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> {
            Ok("0x000000".into())
        }
    }
    impl Processes for V21UiDesktop {
        fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for V21UiDesktop {}
    impl Com for V21UiDesktop {}
        impl Windows for V21UiDesktop {}
    impl WindowsRead for V21UiDesktop {
        fn carries_the_gui(&mut self) -> bool {
            true
        }
    }
    impl WindowsChange for V21UiDesktop {
        fn gui_open(&mut self, _title: &str) -> Result<u64, String> {
            Ok(1)
        }
        fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
            self.events.push(format!("opt:{}:{on}", name.to_lowercase()));
            Ok(())
        }
        fn menu_create(&mut self) -> Result<u64, String> {
            Ok(1)
        }
        fn menu_show(&mut self, _menu: u64) -> Result<Option<String>, String> {
            self.menu_shows.push("blocking".into());
            Ok(None)
        }
        fn menu_show_wait(&mut self, _menu: u64, wait: bool) -> Result<Option<String>, String> {
            self.menu_shows
                .push(if wait { "wait".into() } else { "modeless".into() });
            Ok(None)
        }
    }
    impl Keyboard for V21UiDesktop {
        fn type_text(&mut self, text: &str) -> Result<String, String> {
            self.events.push(format!("type:{text}"));
            Ok("ok".into())
        }
        fn press_key(&mut self, name: &str, _modifiers: &[String]) -> Result<String, String> {
            self.events.push(format!("key:{name}"));
            Ok("ok".into())
        }
    }
    impl Pointer for V21UiDesktop {
        fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> {
            Ok("ok".into())
        }
        fn mouse_wheel(
            &mut self,
            _x: Option<i64>,
            _y: Option<i64>,
            direction: &str,
            _count: u32,
        ) -> Result<String, String> {
            self.events.push(format!("wheel:{direction}"));
            Ok("ok".into())
        }
    }

    // 1. v2.1: Gui("+DPIResize"), modeless Menu.Show() vs Menu.Show("Wait"),
    //    Send "{Blind>^}a{Blind<^}b{WheelDown}".
    let source = concat!(
        "g := Gui(\"+DPIResize\")\n",
        "g.Opt(\"-DPIResize\")\n",
        "m := Menu()\n",
        "m.Show()\n",
        "m.Show(\"Wait\")\n",
        "Send \"{Blind>^}a{Blind<^}b{WheelDown}\"\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::v2_1()).expect("parses");
    let mut desktop = V21UiDesktop::default();
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2_1())
        .with_source(source)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.menu_shows, vec!["modeless", "wait"]);
    // The options of the constructor reach the desktop as well: `Gui("+DPIResize")`
    // is the v2.1 way of asking for an option, and the desktop is the one that
    // applies it. The `Opt` that follows is the second call.
    assert_eq!(
        desktop.events,
        vec![
            "opt:dpiresize:true",
            "opt:dpiresize:false",
            "type:a",
            "type:b",
            "wheel:wheeldown"
        ]
    );

    // 2. v2.0: Menu.Show() still uses blocking `menu_show`, and `+DPIResize` is refused.
    let v2_menu = ahk::parse_with("m := Menu()\nm.Show()\n", ahk::dialect::v2()).expect("parses");
    let mut v2_desktop = V21UiDesktop::default();
    let v2_report = Runtime::new(&mut v2_desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2())
        .run(&v2_menu);
    assert!(v2_report.ok, "{:?}", v2_report.error);
    assert_eq!(v2_desktop.menu_shows, vec!["blocking"]);

    let (v2_dpi_report, _) = run_in("g := Gui(\"+DPIResize\")\n", ahk::dialect::v2());
    assert!(!v2_dpi_report.ok);

    // 3. v2.1 wheel remaps parse and lower to `{Blind}` Send calls.
    let remap_stmts = ahk::parse_with(
        "a::WheelDown\nWheelUp::b\nWheelLeft::WheelRight\n",
        ahk::dialect::v2_1(),
    )
    .expect("wheel remaps parse in v2.1");
    assert_eq!(remap_stmts.len(), 3);
    for stmt in &remap_stmts {
        match stmt {
            Node::HotkeyDefinition { body, .. } => {
                assert!(
                    matches!(body.as_slice(), [Node::Call { name, .. }] if name == "Send"),
                    "expected wheel remap to lower to Send call, got {body:?}"
                );
            }
            other => panic!("expected HotkeyDefinition, got {other:?}"),
        }
    }
}

#[test]
fn v2_1_live_inputhook_capture_callbacks_keyopt_and_hook_vars() {
    use ahk::desktop::InputHookEvent;

    #[derive(Default)]
    struct HookTestDesktop {
        installed: bool,
        batches: Vec<Vec<InputHookEvent>>,
    }

    impl Desktop for HookTestDesktop {}
    impl Pictures for HookTestDesktop {}
    impl Network for HookTestDesktop {}
    impl Sound for HookTestDesktop {}
    impl Machine for HookTestDesktop {}
    impl Dialogs for HookTestDesktop {}
    impl Files for HookTestDesktop {}
    impl Clipboard for HookTestDesktop {}
    impl Timers for HookTestDesktop {}
    impl Hotkeys for HookTestDesktop {}
    impl Screen for HookTestDesktop {
        fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> {
            Ok("0x000000".into())
        }
    }
    impl Processes for HookTestDesktop {
        fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for HookTestDesktop {}
    impl Com for HookTestDesktop {}
        impl Windows for HookTestDesktop {}
    impl WindowsRead for HookTestDesktop {
    }
    impl WindowsChange for HookTestDesktop {
    }
    impl Pointer for HookTestDesktop {
        fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> {
            Ok("ok".into())
        }
    }
    impl Keyboard for HookTestDesktop {
        fn type_text(&mut self, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> {
            Ok("ok".into())
        }
        fn supports_input_hook(&mut self) -> bool {
            true
        }
        fn input_hook_install(&mut self, _keyboard: bool, _mouse: bool) -> Result<(), String> {
            self.installed = true;
            Ok(())
        }
        fn input_hook_uninstall(&mut self) -> Result<(), String> {
            self.installed = false;
            Ok(())
        }
        fn input_hook_installed(&mut self) -> (bool, bool) {
            (self.installed, false)
        }
        fn input_hook_poll(&mut self, _timeout_ms: u64) -> Result<Vec<InputHookEvent>, String> {
            if self.batches.is_empty() {
                Ok(Vec::new())
            } else {
                Ok(self.batches.remove(0))
            }
        }
    }

    fn key_ev(vk: u16, sc: u16, name: &str, ch: Option<char>, is_down: bool, mods: &str) -> InputHookEvent {
        InputHookEvent {
            vk,
            sc,
            key_name: name.to_string(),
            ch,
            is_down,
            modifiers: mods.to_string(),
        }
    }

    let mut desktop = HookTestDesktop {
        installed: false,
        batches: vec![
            // Batch 1 for first InputHook: "h", "i", "x", BackSpace, "!", Ctrl+Tab (EndKey)
            vec![
                key_ev(0x48, 35, "h", Some('h'), true, ""),
                key_ev(0x48, 35, "h", None, false, ""),
                key_ev(0x49, 23, "i", Some('i'), true, ""),
                key_ev(0x58, 45, "x", Some('x'), true, ""),
                key_ev(0x08, 14, "BackSpace", None, true, ""),
                key_ev(0x31, 2, "1", Some('!'), true, "<+"),
                key_ev(0x09, 15, "Tab", Some('\t'), true, "<^"),
            ],
            // Batch 2 for second InputHook (MatchList + FindAnywhere): "x", "f", "o", "o"
            vec![
                key_ev(0x58, 45, "x", Some('x'), true, ""),
                key_ev(0x46, 33, "f", Some('f'), true, ""),
                key_ev(0x4F, 24, "o", Some('o'), true, ""),
                key_ev(0x4F, 24, "o", Some('o'), true, ""),
            ],
        ],
    };

    let source = concat!(
        "MsgBox \"before=\" A_KeybdHookInstalled\n",
        "ih := InputHook(\"V H\", \"{Enter}\")\n",
        "ih.KeyOpt(\"{Tab}\", \"+E\")\n",
        "rec := {chars: \"\", ended: 0, downs: 0, ups: 0}\n",
        "ih.OnChar := (h, ch) => (rec.chars .= ch)\n",
        "ih.OnKeyDown := (h, vk, sc) => (rec.downs += 1)\n",
        "ih.OnKeyUp := (h, vk, sc) => (rec.ups += 1)\n",
        "ih.OnEnd := (h) => (rec.ended := 1)\n",
        "ih.Start()\n",
        "MsgBox \"during=\" A_KeybdHookInstalled\n",
        "reason1 := ih.Wait()\n",
        "MsgBox \"after=\" A_KeybdHookInstalled\n",
        "MsgBox \"reason1=\" reason1\n",
        "MsgBox \"inp1=\" ih.Input\n",
        "MsgBox \"ek1=\" ih.EndKey\n",
        "MsgBox \"em1=\" ih.EndMods\n",
        "MsgBox \"chars=\" rec.chars\n",
        "MsgBox \"ended=\" rec.ended\n",
        "MsgBox \"downs=\" rec.downs\n",
        "MsgBox \"ups=\" rec.ups\n",
        "\n",
        "ih2 := InputHook(\"*\", \"\", \"bar,foo\")\n",
        "ih2.Start()\n",
        "reason2 := ih2.Wait()\n",
        "MsgBox \"reason2=\" reason2\n",
        "MsgBox \"inp2=\" ih2.Input\n",
        "MsgBox \"m2=\" ih2.Match\n",
    );
    let statements = ahk::parse_with(source, ahk::dialect::v2_1()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2_1())
        .with_source(source)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.output,
        vec![
            "before=0",
            "during=1",
            "after=0",
            "reason1=EndKey",
            "inp1=hi!",
            "ek1=Tab",
            "em1=<^",
            "chars=hix!",
            "ended=1",
            "downs=6",
            "ups=1",
            "reason2=Match",
            "inp2=xfoo",
            "m2=foo",
        ]
    );
}

#[test]
fn v1_and_v2_live_input_inputhook_and_external_window_states() {
    use ahk::desktop::InputHookEvent;

    #[derive(Default)]
    struct CrossDialectDesktop {
        installed: bool,
        batches: Vec<Vec<InputHookEvent>>,
        external_windows: Vec<WindowInfo>,
        window_actions: Vec<(i64, String)>,
    }

    impl Desktop for CrossDialectDesktop {}
    impl Pictures for CrossDialectDesktop {}
    impl Network for CrossDialectDesktop {}
    impl Sound for CrossDialectDesktop {}
    impl Machine for CrossDialectDesktop {}
    impl Dialogs for CrossDialectDesktop {}
    impl Files for CrossDialectDesktop {}
    impl Clipboard for CrossDialectDesktop {}
    impl Timers for CrossDialectDesktop {}
    impl Hotkeys for CrossDialectDesktop {}
    impl Screen for CrossDialectDesktop {
        fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> {
            Ok("0x000000".into())
        }
    }
    impl Processes for CrossDialectDesktop {
        fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for CrossDialectDesktop {}
    impl Com for CrossDialectDesktop {}
        impl Windows for CrossDialectDesktop {}
    impl WindowsRead for CrossDialectDesktop {
        fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
            Ok(self.external_windows.clone())
        }
    }
    impl WindowsChange for CrossDialectDesktop {
        fn set_window_state(
            &mut self,
            window: &WindowInfo,
            state: &str,
        ) -> Result<bool, String> {
            self.window_actions.push((window.id, state.to_string()));
            Ok(true)
        }
    }
    impl Pointer for CrossDialectDesktop {
        fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> {
            Ok("ok".into())
        }
    }
    impl Keyboard for CrossDialectDesktop {
        fn type_text(&mut self, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> {
            Ok("ok".into())
        }
        fn supports_input_hook(&mut self) -> bool {
            true
        }
        fn input_hook_install(&mut self, _keyboard: bool, _mouse: bool) -> Result<(), String> {
            self.installed = true;
            Ok(())
        }
        fn input_hook_uninstall(&mut self) -> Result<(), String> {
            self.installed = false;
            Ok(())
        }
        fn input_hook_installed(&mut self) -> (bool, bool) {
            (self.installed, false)
        }
        fn input_hook_poll(&mut self, _timeout_ms: u64) -> Result<Vec<InputHookEvent>, String> {
            if self.batches.is_empty() {
                Ok(Vec::new())
            } else {
                Ok(self.batches.remove(0))
            }
        }
    }

    fn key_ev(vk: u16, sc: u16, name: &str, ch: Option<char>) -> InputHookEvent {
        InputHookEvent {
            vk,
            sc,
            key_name: name.to_string(),
            ch,
            is_down: true,
            modifiers: String::new(),
        }
    }

    let ext_win = WindowInfo {
        id: 777,
        title: "External App".into(),
        class: "ext_app".into(),
        ..Default::default()
    };

    // 1. AutoHotkey v1: legacy `Input` command + `InputHook` + external WinMinimize/Maximize/Restore/Close
    let mut v1_desktop = CrossDialectDesktop {
        installed: false,
        batches: vec![
            vec![
                key_ev(0x4F, 24, "o", Some('o')),
                key_ev(0x4B, 37, "k", Some('k')),
                key_ev(0x0D, 28, "Enter", None),
            ],
            vec![
                key_ev(0x58, 45, "x", Some('x')),
                key_ev(0x46, 33, "f", Some('f')),
                key_ev(0x4F, 24, "o", Some('o')),
                key_ev(0x4F, 24, "o", Some('o')),
            ],
            vec![
                key_ev(0x41, 30, "a", Some('a')),
                key_ev(0x42, 48, "b", Some('b')),
                key_ev(0x43, 46, "c", Some('c')),
            ],
            vec![
                key_ev(0x48, 35, "h", Some('h')),
                key_ev(0x49, 23, "i", Some('i')),
                key_ev(0x09, 15, "Tab", Some('\t')),
            ],
        ],
        external_windows: vec![ext_win.clone()],
        window_actions: Vec::new(),
    };

    let v1_source = concat!(
        "Input, out1, V, {Enter}\n",
        "MsgBox, % \"in1=\" out1 \"|\" ErrorLevel\n",
        "Input, out2, *, , bar,foo\n",
        "MsgBox, % \"in2=\" out2 \"|\" ErrorLevel\n",
        "Input, out3, L3\n",
        "MsgBox, % \"in3=\" out3 \"|\" ErrorLevel\n",
        "ih := InputHook(\"V\", \"{Tab}\")\n",
        "ih.Start()\n",
        "MsgBox, % \"v1hook=\" ih.InProgress\n",
        "ih.Wait()\n",
        "MsgBox, % \"v1ih=\" ih.Input \"|\" ih.EndReason \"|\" ih.EndKey \"|\" ih.InProgress\n",
        "WinMinimize, External App\n",
        "WinMaximize, External App\n",
        "WinRestore, External App\n",
        "WinClose, External App\n",
    );
    let v1_stmts = ahk::parse_with(v1_source, ahk::dialect::v1()).expect("v1 parses");
    let v1_report = Runtime::new(&mut v1_desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v1())
        .with_source(v1_source)
        .run(&v1_stmts);
    assert!(v1_report.ok, "{:?}", v1_report.error);
    assert_eq!(
        v1_report.output,
        vec![
            "in1=ok|EndKey:Enter",
            "in2=xfoo|Match",
            "in3=abc|Max",
            "v1hook=1",
            "v1ih=hi|EndKey|Tab|0",
        ]
    );
    assert_eq!(
        v1_desktop.window_actions,
        vec![
            (777, "minimize".to_string()),
            (777, "maximize".to_string()),
            (777, "restore".to_string()),
            (777, "close".to_string()),
        ]
    );

    // 2. AutoHotkey v2.0: live `InputHook` (rejects v2.1-only `H` option) + external window states
    let mut v2_desktop = CrossDialectDesktop {
        installed: false,
        batches: vec![vec![
            key_ev(0x76, 47, "v", Some('v')),
            key_ev(0x32, 3, "2", Some('2')),
            key_ev(0x09, 15, "Tab", Some('\t')),
        ]],
        external_windows: vec![ext_win],
        window_actions: Vec::new(),
    };
    let v2_source = concat!(
        "ih := InputHook(\"V\", \"{Tab}\")\n",
        "rec := {chars: \"\", ended: 0}\n",
        "ih.OnChar := (h, ch) => (rec.chars .= ch)\n",
        "ih.OnEnd := (h) => (rec.ended := 1)\n",
        "ih.Start()\n",
        "MsgBox \"v2hook=\" ih.InProgress\n",
        "r := ih.Wait()\n",
        "MsgBox \"v2ih=\" ih.Input \"|\" r \"|\" ih.EndKey \"|\" rec.chars \"|\" rec.ended \"|\" ih.InProgress\n",
        "WinActivate(\"External App\")\n",
        "WinMinimize(\"External App\")\n",
        "WinMaximize(\"External App\")\n",
        "WinRestore(\"External App\")\n",
        "WinClose(\"External App\")\n",
    );
    let v2_stmts = ahk::parse_with(v2_source, ahk::dialect::v2()).expect("v2 parses");
    let v2_report = Runtime::new(&mut v2_desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2())
        .with_source(v2_source)
        .run(&v2_stmts);
    assert!(v2_report.ok, "{:?}", v2_report.error);
    assert_eq!(
        v2_report.output,
        vec!["v2hook=1", "v2ih=v2|EndKey|Tab|v2|1|0"]
    );
    assert_eq!(
        v2_desktop.window_actions,
        vec![
            (777, "activate".to_string()),
            (777, "minimize".to_string()),
            (777, "maximize".to_string()),
            (777, "restore".to_string()),
            (777, "close".to_string()),
        ]
    );

    // Measured on AutoHotkey v2.0.33 and v2.1-alpha.40: unknown options on
    // `InputHook(Options)` (including `H` in v2.0 and `Z`) are silently ignored.
    let v2_h_stmts = ahk::parse_with("ih := InputHook(\"H\")\n", ahk::dialect::v2()).unwrap();
    let v2_h_report = Runtime::new(&mut v2_desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2())
        .run(&v2_h_stmts);
    assert!(v2_h_report.ok, "{:?}", v2_h_report.error);
}

#[test]
fn external_atspi_control_choose_and_get_items_and_choice() {
    #[derive(Default)]
    struct ExternalControlDesktop {
        items: Vec<String>,
        chosen: usize,
    }
    impl Desktop for ExternalControlDesktop {}
    impl Pictures for ExternalControlDesktop {}
    impl Network for ExternalControlDesktop {}
    impl Sound for ExternalControlDesktop {}
    impl Machine for ExternalControlDesktop {}
    impl Dialogs for ExternalControlDesktop {}
    impl Files for ExternalControlDesktop {}
    impl Clipboard for ExternalControlDesktop {}
    impl Timers for ExternalControlDesktop {}
    impl Hotkeys for ExternalControlDesktop {}
    impl Screen for ExternalControlDesktop {
        fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> {
            Ok("0x000000".into())
        }
    }
    impl Processes for ExternalControlDesktop {
        fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }
    impl Native for ExternalControlDesktop {}
    impl Com for ExternalControlDesktop {}
    impl Pointer for ExternalControlDesktop {
        fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> {
            Ok("ok".into())
        }
    }
    impl Keyboard for ExternalControlDesktop {
        fn type_text(&mut self, _: &str) -> Result<String, String> {
            Ok("ok".into())
        }
        fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> {
            Ok("ok".into())
        }
    }
        impl Windows for ExternalControlDesktop {}
    impl WindowsRead for ExternalControlDesktop {
        fn control_get_items(
            &mut self,
            control: &str,
            title: &str,
        ) -> Result<Option<Vec<String>>, String> {
            if control == "ComboBox1" && title == "Foreign App" {
                Ok(Some(self.items.clone()))
            } else {
                Ok(None)
            }
        }
        fn control_get_choice(
            &mut self,
            control: &str,
            title: &str,
        ) -> Result<Option<String>, String> {
            if control == "ComboBox1" && title == "Foreign App" {
                Ok(Some(
                    self.items
                        .get(self.chosen.saturating_sub(1))
                        .cloned()
                        .unwrap_or_default(),
                ))
            } else {
                Ok(None)
            }
        }
    }
    impl WindowsChange for ExternalControlDesktop {
        fn control_choose_index(
            &mut self,
            control: &str,
            title: &str,
            index: i64,
        ) -> Result<bool, String> {
            if control == "ComboBox1" && title == "Foreign App" && index >= 1 && (index as usize) <= self.items.len() {
                self.chosen = index as usize;
                Ok(true)
            } else {
                Ok(false)
            }
        }
    }

    let mut desktop = ExternalControlDesktop {
        items: vec!["Red".into(), "Green".into(), "Blue".into()],
        chosen: 1,
    };
    let source = concat!(
        "items := ControlGetItems(\"ComboBox1\", \"Foreign App\")\n",
        "MsgBox \"len=\" items.Length \",\" items[2]\n",
        "ControlChooseIndex(3, \"ComboBox1\", \"Foreign App\")\n",
        "MsgBox \"c1=\" ControlGetChoice(\"ComboBox1\", \"Foreign App\")\n",
        "ControlChooseString(\"green\", \"ComboBox1\", \"Foreign App\")\n",
        "MsgBox \"c2=\" ControlGetChoice(\"ComboBox1\", \"Foreign App\")\n",
    );
    let stmts = ahk::parse_with(source, ahk::dialect::v2()).expect("parses");
    let report = Runtime::new(&mut desktop, Duration::from_secs(10))
        .with_dialect(ahk::dialect::v2())
        .with_source(source)
        .run(&stmts);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["len=3,Green", "c1=Blue", "c2=Green"]);
}

#[test]
fn a_local_variable_may_share_a_class_name_when_not_reading_the_class() {
    let (report, _desktop) = run(concat!(
        "class Foo {\n",
        "    x := 42\n",
        "}\n",
        "make_foo() {\n",
        "    return Foo()\n",
        "}\n",
        "use_locals() {\n",
        "    foo := make_foo()\n",
        "    Array := [10, 20]\n",
        "    Object := {k: \"ok\"}\n",
        "    return foo.x \" \" Array[2] \" \" Object.k\n",
        "}\n",
        "MsgBox use_locals()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["42 20 ok"]);
}

#[test]
fn a_local_variable_shadows_a_class_when_assigned_a_callable_or_read_before_assignment() {
    let (report, _desktop) = run(concat!(
        "class Foo {\n",
        "}\n",
        "read_before_write() {\n",
        "    foo := Foo\n",
        "    return foo\n",
        "}\n",
        "read_before_write()\n",
    ));
    assert!(!report.ok);
    assert_eq!(
        report.error.as_deref(),
        Some(
            "This local variable has not been assigned a value. A global declaration inside the function may be required."
        )
    );

    let (report, _desktop) = run(concat!(
        "class Foo {\n",
        "}\n",
        "call_local_closure() {\n",
        "    Foo := () => \"local\"\n",
        "    return Foo()\n",
        "}\n",
        "MsgBox call_local_closure()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["local"]);
}

#[test]
fn comma_separated_assignments_do_not_warn_as_unassigned() {
    let (report, _desktop) = run(concat!(
        "f() {\n",
        "    a := 0, b := 1, c := Map()\n",
        "    c[b] := a + 2\n",
        "    return c[b]\n",
        "}\n",
        "MsgBox f()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.output, vec!["2"]);
}

#[test]
fn a_nested_function_writes_a_declared_local_of_the_function_around_it() {
    // SegoeStr() by SKAN: `Local C, S, D` and a fat-arrow nested function
    // `OrdAdd(M) => (C := ..., S := ..., D := ...)` that sets them before
    // the outer function reads them.
    let (report, _desktop) = run(concat!(
        "outer() {\n",
        "    Local C, S\n",
        "    set(M) => M = 1 ? (C := 10, S := 20) : (C := 0, S := 0)\n",
        "    set(1)\n",
        "    return C + S\n",
        "}\n",
        "MsgBox outer()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.output, vec!["30"]);
}

#[test]
fn segoe_str_converts_the_markup_of_the_forum_examples() {
    // SegoeStr() v0.16 by SKAN, autohotkey.com/r?t=139120.
    let library = include_str!("segoe/SegoeStr.ahk");
    let source = format!(
        "{library}\n{}",
        concat!(
            "MsgBox SegoeStr(\"7:Hello world\")\n",
            "MsgBox SegoeStr(\"Word1 \\6:Word2 \\Word3\")\n",
            "MsgBox SegoeStr(\"0:A_WinDir: |9:C:\\Windows\", \"|\")\n",
            "MsgBox SegoeStr(\"3:I \\U:0x1F49C\\ \\A:A\\3:uto\\A:H\\3:ot\\A:K\\3:ey\")\n",
            "MsgBox SegoeStr(\"4:UK \\F:GB\")\n",
            "MsgBox SegoeStr(\"1:AZaz09\\ \\D:az09\\ \\_:09\")\n",
        )
    );
    let (report, _desktop) = run(&source);
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(
        report.output,
        vec![
            "𝓗𝓮𝓵𝓵𝓸 𝔀𝓸𝓻𝓵𝓭",
            "Word1 𝑾𝒐𝒓𝒅2 Word3",
            "A_WinDir: 𝘾:\\𝙒𝙞𝙣𝙙𝙤𝙬𝙨",
            "𝗜 💜 🅰𝘂𝘁𝗼🅷𝗼𝘁🅺𝗲𝘆",
            "𝐔𝐊 🇬🇧",
            "𝙰𝚉𝚊𝚣𝟶𝟿 𝕒𝕫𝟘𝟡 ₀₉",
        ]
    );
}

#[test]
fn the_built_in_variables_of_an_extension_are_not_warned_about() {
    // The v2.1 adds `A_HotIf` and the two hook variables beside the table of
    // the v2.0.33, and the `ks` dialect adds its own names. They are values
    // that the dialect holds, and not variables that the script forgot to
    // assign: the warning of the unassigned variable does not name them.
    let (report, _desktop) = run_in(
        "FileAppend A_HotIf \",\" A_KeybdHookInstalled \",\" A_MouseHookInstalled, \"*\"\n",
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.output, vec![",0,0"]);
}

#[test]
fn the_built_in_variables_of_the_v1_are_not_warned_about() {
    // The v1 reads its built-in variables at the run and not at the load,
    // and the warning of the unassigned variable is off by default: the v1
    // has no type "VarUnset", and the pass that gives it does not run in the
    // v1. A built-in variable of the v1 is a value that the runtime holds
    // and not a variable that the script forgot to assign, and the ones that
    // the v1 has alone (`A_DefaultGui`, `A_ExitReason`, `A_OSType`,
    // `A_ThisLabel`) and the four that the v1 spells without the prefix are
    // values of it too.
    let (report, _desktop) = run_in(
        concat!(
            "a := A_DefaultGui\n",
            "b := Clipboard\n",
            "c := ComSpec\n",
            "d := ErrorLevel\n",
            "e := ProgramFiles\n",
        ),
        ahk::dialect::v1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn a_dynamic_name_may_be_the_left_of_the_or_maybe() {
    // Measured on AutoHotkey v2.0.33: `%p% ?? "fallback"` resolves the dynamic
    // variable name and evaluates to the fallback when that variable is unset.
    let (report, _desktop) = run_in(
        concat!(
            "f(a?) {\n",
            "    p := \"a\"\n",
            "    return %p% ?? \"fallback\"\n",
            "}\n",
            "FileAppend f() \"|\" f(\"ok\"), \"*\"\n",
        ),
        ahk::dialect::v2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["fallback|ok"]);
}

#[test]
fn v2_builtin_classes_lambdas_and_function_globals_do_not_warn_var_unset() {
    let (report, _desktop) = run_in(
        concat!(
            "#Warn VarUnset, StdOut\n",
            "f(x) {\n",
            "    a := x is String || x is Array || x is Object || x is Func || x is ComObjArray || x is VarRef\n",
            "    g := v => Trim(v)\n",
            "    return a ? g(\" ok \") : \"\"\n",
            "}\n",
            "init() {\n",
            "    global shared\n",
            "    shared := 42\n",
            "}\n",
            "reader() {\n",
            "    return shared\n",
            "}\n",
            "init()\n",
            "FileAppend f(\"hi\") \"|\" reader(), \"*\"\n",
        ),
        ahk::dialect::v2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.output, vec!["ok|42"]);
}

#[test]
fn empty_index_before_is_ternary_parses_and_runs_in_v2_1() {
    let (report, _desktop) = run_in(
        concat!(
            "class Box {\n",
            "    __Item[k?] => \"hello\"\n",
            "}\n",
            "b := Box()\n",
            "res := b[] is String ? b[] : \"no\"\n",
            "FileAppend res, \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["hello"]);
}

#[test]
fn nested_static_function_inside_class_method_does_not_leak_arity() {
    let (report, _desktop) = run_in(
        concat!(
            "class Holder {\n",
            "    static Make() {\n",
            "        return executor\n",
            "        static executor(a, b, c, d) {\n",
            "            return a + b + c + d\n",
            "        }\n",
            "    }\n",
            "}\n",
            "run2(executor) {\n",
            "    return executor(10, 20)\n",
            "}\n",
            "FileAppend run2((x, y) => x + y), \"*\"\n",
        ),
        ahk::dialect::v2_1(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["30"]);
}

#[test]
fn prototype_define_prop_call_method_is_inherited_by_builtin_instances() {
    let (report, _desktop) = run_in(
        concat!(
            "swap(this) {\n",
            "    out := Map()\n",
            "    for k, v in this\n",
            "        out[v] := k\n",
            "    return out\n",
            "}\n",
            "Map.Prototype.DefineProp(\"swapKeyVal\", { call: swap })\n",
            "m := Map(\"a\", \"1\")\n",
            "FileAppend m.swapKeyVal()[\"1\"], \"*\"\n",
        ),
        ahk::dialect::v2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["a"]);
}

#[test]
fn bare_try_swallows_error_subclasses_but_not_plain_values_across_v2_dialects() {
    for dialect in [ahk::dialect::v2(), ahk::dialect::v2_1(), ahk::dialect::h2()] {
        let (report, _desktop) = run_in(
            concat!(
                "class MyErr extends Error {\n",
                "}\n",
                "try throw OSError(\"boom\")\n",
                "try throw ValueError(\"bad\")\n",
                "try throw MyErr(\"custom\")\n",
                "FileAppend \"ok\", \"*\"\n",
            ),
            dialect,
        );
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec!["ok"]);
    }
    let (report, _desktop) = run_in("try throw \"plain\"\n", ahk::dialect::v2());
    assert!(!report.ok);
}

#[test]
fn func_object_properties_persist_across_reads() {
    for dialect in [ahk::dialect::v2(), ahk::dialect::v2_1(), ahk::dialect::h2()] {
        let (report, _desktop) = run_in(
            concat!(
                "trace(s) => s\n",
                "trace.Enabled := false\n",
                "FileAppend (trace.Enabled ? \"on\" : \"off\"), \"*\"\n",
            ),
            dialect,
        );
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec!["off"]);
    }
}

#[test]
fn isset_guard_suppresses_var_unset_warnings_for_guarded_variable() {
    let (report, _desktop) = run_in(
        concat!(
            "#Warn VarUnset, StdOut\n",
            "f() {\n",
            "    x := IsSet(InstallUtil) ? InstallUtil.DefaultDir : \"fallback\"\n",
            "    return x\n",
            "}\n",
            "FileAppend f(), \"*\"\n",
        ),
        ahk::dialect::v2(),
    );
    assert!(report.ok, "{:?}", report.error);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!(report.output, vec!["fallback"]);
}

#[test]
fn empty_index_before_is_ternary_works_across_v2_v2_1_and_h_v2() {
    for dialect in [ahk::dialect::v2(), ahk::dialect::v2_1(), ahk::dialect::h2()] {
        let (report, _desktop) = run_in(
            concat!(
                "class Box {\n",
                "    __Item[k?] => \"hello\"\n",
                "}\n",
                "b := Box()\n",
                "res := b[] is String ? b[] : \"no\"\n",
                "FileAppend res, \"*\"\n",
            ),
            dialect,
        );
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec!["hello"]);
    }
}

#[test]
fn v1_empty_index_before_ternary_works_in_v1_and_h_v1() {
    for dialect in [ahk::dialect::v1(), ahk::dialect::h1()] {
        let (report, _desktop) = run_in(
            "o := {}\nx := o[] ? 1 : 2\nFileAppend, %x%, *\n",
            dialect,
        );
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec!["2"]);
    }
}

#[test]
fn v2_and_v2_1_parser_fixes_cover_all_real_world_constructs() {
    // 1. #SingleInstance with `::` inside comment, hotstring continuation section,
    //    `*>!+::` hotkey, `^vkC0:: ^0` remap, `#DllLoad` in class, comma-chained
    //    class initializers, `o.%c%_Key_%k%()`, `Loop files.Length {`, leading `.`
    //    continuation, multi-line `#HotIf` with unclosed parens, `&(a := b)`.
    let v2_src = concat!(
        "#SingleInstance Force ; foo :: bar\n",
        "::addr::\n(\n123 Main\nCity\n)\n",
        "*>!+::return\n",
        "^vkC0:: ^0 ; zoom\n",
        "#HotIf WinActive(\"a\")\n",
        "    or (WinActive(\"b\")\n",
        "        and WinActive(\"c\")\n",
        "    ) and !WinActive(\"d\")\n",
        "#HotIf\n",
        "class C {\n",
        "    #DllLoad \"user32.dll\"\n",
        "    static Prototype.A := 1, Prototype.B := 2\n",
        "    m := Map(), m.CaseSense := false\n",
        "    Foo() => this\n",
        "    CallDyn(c, k) => this.%c%_Key_%k%()\n",
        "}\n",
        "files := [1, 2]\n",
        "Loop files.Length {\n",
        "    x := A_Index\n",
        "}\n",
        "obj := C()\n",
        "obj\n",
        "    .Foo()\n",
        "    .Foo()\n",
        "r := &(y := 1)\n",
        "FileAppend obj.A \"|\" obj.B \"|\" obj.m.CaseSense, \"*\"\n",
    );
    for dialect in [ahk::dialect::v2(), ahk::dialect::v2_1(), ahk::dialect::h2()] {
        let (report, _desktop) = run_in(v2_src, dialect);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec!["1|2|Off"]);
    }
}

#[test]
fn v2_1_module_shadowing_anonymous_blocks_and_export_parse_cleanly() {
    let v2_1_src = concat!(
        "Export Add(a, b) {\n",
        "    return a + b\n",
        "}\n",
        "Error := 1\n",
        "type := 2\n",
        "HasProp(a, b) => a + b\n",
        "runCb(cb) => cb()\n",
        "res := runCb((*) {\n",
        "    if (1)\n",
        "        return Add(Error, type) + HasProp(10, 20)\n",
        "    else\n",
        "        return 0\n",
        "})\n",
        "clean := \"abc\"\n",
        "n := 0\n",
        "Loop (StrLen(clean)) {\n",
        "    n += A_Index\n",
        "}\n",
        "FileAppend res \"|\" n, \"*\"\n",
    );
    let (report, _desktop) = run_in(v2_1_src, ahk::dialect::v2_1());
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.output, vec!["33|6"]);
}

#[test]
fn v1_parser_fixes_cover_bifs_deref_keywords_commas_and_for_omitted_value() {
    let v1_src = concat!(
        "SetBatchLines, 10ms\n",
        "SetFormat, float, 03\n",
        "f(local, continue, case) {\n",
        "    return local + continue + case\n",
        "}\n",
        "class C {\n",
        "    static OnBegin, OnBreak\n",
        "    static Class := \"RICH\"\n",
        "}\n",
        "a := Array(10, 20, 30)\n",
        "removed := ObjRemoveAt(a, 1)\n",
        "k := \"x\"\n",
        "%k%1 := 1, %k%2 := 2\n",
        "o := {-2: 9, -1: 8}\n",
        "cnt := 0\n",
        "for key, in o {\n",
        "    cnt += 1\n",
        "    continue 1\n",
        "}\n",
        "buf := \"hello world\"\n",
        "StringMid, part, buf, InStr(buf, \" \") + 1, 5\n",
        "FileAppend, % f(1, 2, 3) \"|\" removed \"|\" cnt \"|\" part \"|\" C.Class, *\n",
    );
    for dialect in [ahk::dialect::v1(), ahk::dialect::h1()] {
        let (report, _desktop) = run_in(v1_src, dialect);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.output, vec!["6|10|2|world|RICH"]);
    }
}

#[test]
fn cross_dialect_and_v1_edge_case_parser_fixes_preserve_dialect_isolation() {
    // 1. Cross-dialect constructs valid across v1, h1, v2, v2.1, h2:
    //    - multi-line block comment containing mid-line `/*...*/`
    //    - `Return:` label inside a function
    //    - backtick hotkey (`~*`::`)
    //    - glued bitwise `&` after dynamic variable (`typ%i%&0x4000 ? 1 : 0`)
    //    - empty-index assignment (`o[] := ""`)
    let common_src = concat!(
        "/*\n",
        "    DerefParamCountType /*UCHAR*/ param_count;\n",
        "*/\n",
        "f() {\n",
        "    o := {}\n",
        "    o[] := \"\"\n",
        "    i := 1\n",
        "    typ1 := 0x4000\n",
        "    typ%i%&0x4000 ? 1 : 0\n",
        "    Return:\n",
        "    Return 42\n",
        "}\n",
        "~*`::return\n",
    );
    for dialect in [
        ahk::dialect::v1(),
        ahk::dialect::h1(),
        ahk::dialect::v2(),
        ahk::dialect::v2_1(),
        ahk::dialect::h2(),
    ] {
        ahk::parse_with(common_src, dialect)
            .unwrap_or_else(|e| panic!("{} failed: {}", dialect.name(), e.message));
    }

    // 2. v1 / h1-specific constructs:
    //    - `#` as a variable name (`static #:=1`, `#:=2`)
    //    - `#IfWinActive` / `#IfWinNotActive` / `#IfWinExist` / `#IfWinNotExist`
    //      plus hotkey scoping across `#IfWinActive` blocks
    //    - `static x := -1` followed by bare `global`
    //    - `IfMsgBox Retry, { ... }` OTB block
    //    - `Loop, %dir%\*.* { ... }` OTB block
    //    - `IfEqual Binary, 1, Loop % n`
    //    - implicit concat before `!`, `~`, `not` (`"" !y`, `a is not b`)
    //    - incomplete ternary inside parens `(a ? b)`
    //    - `SplashImage` legacy command
    let v1_only_src = concat!(
        "#IfWinActive WindowA\n",
        "`::return\n",
        "#IfWinNotActive WindowB\n",
        "`::return\n",
        "#IfWinExist WindowC\n",
        "`::return\n",
        "#IfWinNotExist WindowD\n",
        "`::return\n",
        "#IfWinActive\n",
        "g() {\n",
        "    static # := 1, Offset := -1\n",
        "    global\n",
        "    # := 2\n",
        "    x := \"\" !y\n",
        "    If (a is not b)\n",
        "        z := (a ? b)\n",
        "    IfMsgBox Retry, {\n",
        "        x := 1\n",
        "    }\n",
        "    Loop, %dir%\\*.* {\n",
        "        break\n",
        "    }\n",
        "    IfEqual Binary, 1, Loop % n\n",
        "        x := 1\n",
        "    SplashImage, Off\n",
        "    Return Offset\n",
        "}\n",
    );
    for dialect in [ahk::dialect::v1(), ahk::dialect::h1()] {
        ahk::parse_with(v1_only_src, dialect)
            .unwrap_or_else(|e| panic!("{} failed: {}", dialect.name(), e.message));
    }

    // 3. Ensure v1-only syntax remains properly rejected in v2 / v2.1 / h2.
    for v1_only_snippet in [
        "f() {\n    static # := 1\n}",
        "#IfWinNotActive, foo\na::return",
        "f() {\n    static x := -1\n    global\n}",
        "x := \"\" !y",
        "x := (a ? b)",
    ] {
        for dialect in [ahk::dialect::v2(), ahk::dialect::v2_1(), ahk::dialect::h2()] {
            assert!(
                ahk::parse_with(v1_only_snippet, dialect).is_err(),
                "{} should reject v1-only snippet: {}",
                dialect.name(),
                v1_only_snippet
            );
        }
    }
}

#[test]
fn a_switch_defaults_to_case_sensitive_in_v2() {
    let (report, _desktop) = run(concat!(
        "f(v, cs := \"\") {\n",
        "  if (cs != \"\") {\n",
        "    switch v, cs {\n",
        "      case \"hi\": return \"match\"\n",
        "      default: return \"miss\"\n",
        "    }\n",
        "  }\n",
        "  switch v {\n",
        "    case \"hi\": return \"match\"\n",
        "    default: return \"miss\"\n",
        "  }\n",
        "}\n",
        "a := f(\"HI\")\n",
        "b := f(\"hi\")\n",
        "c := f(\"HI\", \"Off\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("miss".into())));
    assert_eq!(report.variables.get("b"), Some(&Value::Text("match".into())));
    assert_eq!(report.variables.get("c"), Some(&Value::Text("match".into())));
}

#[test]
fn omitted_optional_param_shadowing_builtin_class_is_unset_in_v2() {
    let (report, _desktop) = run(concat!(
        "f(func?, array?) {\n",
        "  got := IsSet(func) \",\" IsSet(array)\n",
        "  try {\n",
        "    x := func\n",
        "    return got \",read:\" Type(x)\n",
        "  } catch UnsetError {\n",
        "    return got \",unset\"\n",
        "  }\n",
        "}\n",
        "res := f()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("res"),
        Some(&Value::Text("0,0,unset".into()))
    );
}

#[test]
fn varref_in_assume_local_function_shadows_builtin_class_and_rejects_global() {
    let (report, _desktop) = run(concat!(
        "f() {\n",
        "  SplitPath \"https://example.com/a/b.txt\", &file\n",
        "  r := &Array\n",
        "  %r% := 42\n",
        "  return file \"|\" Array\n",
        "}\n",
        "g() {\n",
        "  global\n",
        "  try {\n",
        "    x := &File\n",
        "    return \"ok\"\n",
        "  } catch Error as e {\n",
        "    return Type(e) \"|\" e.Message\n",
        "  }\n",
        "}\n",
        "try {\n",
        "  x := &File\n",
        "  top := \"ok\"\n",
        "} catch Error as e2 {\n",
        "  top := Type(e2) \"|\" e2.Message\n",
        "}\n",
        "a := f()\n",
        "b := g()\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("a"), Some(&Value::Text("b.txt|42".into())));
    assert_eq!(
        report.variables.get("b"),
        Some(&Value::Text(
            "Error|This Class cannot have its reference taken.\n     Specifically: File".into()
        ))
    );
    assert_eq!(
        report.variables.get("top"),
        Some(&Value::Text(
            "Error|This Class cannot have its reference taken.\n     Specifically: File".into()
        ))
    );
}

#[test]
fn wave_a_runtime_and_builtin_regressions() {
    let (report, _desktop) = run(concat!(
        "total := 0\n",
        "AddToTotal(n) {\n",
        "    global total\n",
        "    total += n\n",
        "}\n",
        "Loop 5 {\n",
        "    total := total + 1\n",
        "    AddToTotal(10)\n",
        "}\n",
        "m := Map()\n",
        "m.CaseSense := \"Off\"\n",
        "m[\"É\"] := \"keep\"\n",
        "Loop 70\n",
        "    m[A_Index] := A_Index\n",
        "Loop 70\n",
        "    m.Delete(A_Index)\n",
        "has_e := m.Has(\"É\")\n",
        "empty := []\n",
        "arr := [1, 2, 3]\n",
        "try {\n",
        "    bad_idx := arr[empty*]\n",
        "} catch Error as e1 {\n",
        "    bad_idx := e1.Message\n",
        "}\n",
        "try {\n",
        "    bad_start := arr.IndexOf(1, -9223372036854775808)\n",
        "} catch Error as e2 {\n",
        "    bad_start := e2.Message\n",
        "}\n",
        "s := \"1`n2`n3`n4`n5`n6`n7`n8`n9`n10`n11`n12`n13`n14`n15`n16`n17`n18`n19`n20`n21\"\n",
        "sorted := Sort(s, , (a, b, *) => 1)\n",
        "pos := InStr(\"abcabc\", \"a\", , , 2)\n",
        "trimmed := Trim(\"  hi  \", unset)\n",
        "rx := RegExMatch(\"abc\", \"a\", &m2, unset)\n",
        "s2 := Sort(\"b`na\", , unset)\n",
        "try {\n",
        "    cat := \"a\"\n",
        "    cat .= []\n",
        "} catch Error as e3 {\n",
        "    cat := Type(e3)\n",
        "}\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("total"), Some(&Value::Int(55)));
    assert_eq!(report.variables.get("has_e"), Some(&Value::Int(1)));
    assert_eq!(
        report.variables.get("bad_idx"),
        Some(&Value::Text("Too few parameters passed to function.".into()))
    );
    assert!(report.variables.contains_key("bad_start"));
    assert!(matches!(report.variables.get("sorted"), Some(Value::Text(_))));
    assert_eq!(report.variables.get("pos"), Some(&Value::Int(4)));
    assert_eq!(report.variables.get("trimmed"), Some(&Value::Text("hi".into())));
    assert_eq!(report.variables.get("rx"), Some(&Value::Int(1)));
    assert_eq!(report.variables.get("s2"), Some(&Value::Text("a\nb".into())));
    assert_eq!(report.variables.get("cat"), Some(&Value::Text("TypeError".into())));
}

#[test]
fn wave_b_lexer_parser_dialect_and_warning_regressions() {
    assert!(parse("x := (\na").is_err());

    let (report, _) = run(concat!(
        "s1 := \"\n(\nhello\n  ) world\"\n",
        "/*\nline inside comment\n*/\n",
        "dot5 := 0\n",
        "set_dot(v) {\n    global dot5 := v\n}\n",
        "set_dot .5\n",
        "joined := \"\n(Join;\n    a\n    b\n)\"\n",
        "joined2 := \"\n(Join:\n    x\n    y\n)\"\n",
        "class Outer {\n",
        "    class Inner {\n",
        "        m() {\n",
        "            local g\n",
        "        }\n",
        "    }\n",
        "}\n",
        "g := 1\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("s1"), Some(&Value::Text("hello world".into())));
    assert_eq!(report.variables.get("dot5"), Some(&Value::Float(0.5)));
    assert_eq!(report.variables.get("joined"), Some(&Value::Text("a;b".into())));
    assert_eq!(report.variables.get("joined2"), Some(&Value::Text("x:y".into())));

    // Nested class warning name should be `Outer.Inner.Prototype.m`, not `Outer.Outer.Inner`.
    let (warn_report, _) = run(concat!(
        "#Warn LocalSameAsGlobal, OutputDebug\n",
        "g := 1\n",
        "class Outer {\n",
        "    class Inner {\n",
        "        m() {\n",
        "            g := 2\n",
        "        }\n",
        "    }\n",
        "}\n",
    ));
    assert!(
        warn_report
            .warnings
            .iter()
            .any(|w| w.message.contains("Outer.Inner.Prototype.m") && !w.message.contains("Outer.Outer")),
        "{:?}",
        warn_report.warnings
    );

    // Hotstring block brace counting must ignore braces inside strings and comments.
    assert!(parse("::btw::{\n    Send(\"}\") ; }\n    return\n}\n").is_ok());

    // Deeply nested expressions fail with SyntaxError rather than overflowing the stack.
    let deep = format!("x := {}1{}", "(".repeat(120), ")".repeat(120));
    assert!(parse(&deep).is_err());

    // Nested function arity is shadowed by a strictly deeper local variable.
    let (shadowed, _) = run(concat!(
        "outer() {\n",
        "    foo(a, b) {\n        return a + b\n    }\n",
        "    middle(foo) {\n",
        "        return foo(5)\n",
        "    }\n",
        "    return middle((x) => x + 10)\n",
        "}\n",
        "res := outer()\n",
    ));
    assert!(shadowed.ok, "{:?}", shadowed.error);
    assert_eq!(shadowed.variables.get("res"), Some(&Value::Int(15)));

    // Standard v2 directives with optional UTF-8 BOM must not flip detection to v1.
    for dir in [
        "\u{feff}#InputLevel 1\n",
        "#MaxThreads 2\n",
        "#MaxThreadsBuffer true\n",
        "#MaxThreadsPerHotkey 2\n",
        "#ErrorStdOut UTF-8\n",
    ] {
        assert!(
            ahk::dialect::the_dialect_of_the_source(dir).is_none(),
            "directive wrongly detected as v1: {dir:?}"
        );
    }
    assert!(
        ahk::dialect::the_dialect_of_the_source("/*\nfoo */ #NoEnv\n*/\nx := 1\n").is_none()
    );
}

/// Measured on v2.0.33: `Array.InsertAt(Index)` with 0 values is a valid no-op
/// returning `""`, `Array.RemoveAt(Index, 0)` removes 0 elements, negative length
/// throws `ValueError`, and 2-arg `RemoveAt` returns `""` (not removed count).
#[test]
fn v2_array_insertat_and_removeat_match_oracle() {
    let (report, _) = run(concat!(
        "safe(fn) {\n",
        "    try return \"ok:\" fn()\n",
        "    catch as e\n",
        "        return \"ERR:\" Type(e) \":\" e.Message\n",
        "}\n",
        "a := [1, 2, 3]\n",
        "r_ins := safe(() => a.InsertAt(1)) \"|\" a.Length \"|\" safe(() => a.InsertAt(4)) \"|\" safe(() => a.InsertAt(5))\n",
        "r0 := a.RemoveAt(1, 0)\n",
        "r2 := a.RemoveAt(1, 2)\n",
        "r_neg := safe(() => a.RemoveAt(1, -1))\n",
        "out := r_ins \"||\" r0 \":\" a.Length \":\" Type(r2) \":[\" r2 \"]|\" r_neg\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text(
            "ok:|3|ok:|ERR:ValueError:Parameter #1 of Array.Prototype.InsertAt is invalid.||:1:String:[]|ERR:ValueError:Parameter #2 of Array.Prototype.RemoveAt is invalid.".into()
        ))
    );
}

/// Measured on v2.0.33: `Enumerator` preserves `__Enum(n)` arity in `MaxParams`,
/// answers `IsByRef`/`IsOptional` for `1..=MaxParams` (throwing `ValueError` out
/// of range), and supports `Bind(...)` returning a callable `BoundFunc`.
#[test]
fn v2_enumerator_maxparams_isbyref_isoptional_and_bind_match_oracle() {
    let (report, _) = run(concat!(
        "safe(fn) {\n",
        "    try return fn()\n",
        "    catch as e\n",
        "        return \"ERR:\" Type(e) \":\" e.Message\n",
        "}\n",
        "e1 := [10, 20].__Enum(1)\n",
        "e2 := [10, 20].__Enum(2)\n",
        "e0 := [10, 20].__Enum()\n",
        "em := Map(\"a\", 1).__Enum(2)\n",
        "v := 0\n",
        "b0 := e1.Bind()\n",
        "b1 := e1.Bind(&v)\n",
        "r1 := b1(), v1 := v, r2 := b1(), v2 := v, r3 := b1()\n",
        "out := e1.MaxParams \",\" e2.MaxParams \",\" e0.MaxParams \",\" em.MaxParams\n",
        "out .= \"|\" e1.IsByRef(1) \",\" e1.IsByRef() \",\" e0.IsByRef() \",\" safe(() => e1.IsByRef(2))\n",
        "out .= \"|\" e1.IsOptional(1) \",\" e1.IsOptional() \",\" safe(() => e1.IsOptional(2))\n",
        "out .= \"|\" Type(b0) \",\" Type(b1) \",\" r1 \",\" v1 \",\" r2 \",\" v2 \",\" r3\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text(
            "1,2,0,2|1,1,0,ERR:ValueError:Parameter #1 of Func.Prototype.IsByRef is invalid.|1,1,ERR:ValueError:Parameter #1 of Func.Prototype.IsOptional is invalid.|BoundFunc,BoundFunc,1,10,1,20,0".into()
        ))
    );
}

/// Measured on v2.0.33: `Func.Bind()` with 0 arguments binds 0 parameters rather
/// than injecting an empty string as argument #1.
#[test]
fn v2_func_bind_zero_args_does_not_bind_empty_string() {
    let (report, _) = run(concat!(
        "add(a, b, c := 10) => a + b + c\n",
        "b0 := add.Bind()\n",
        "b1 := add.Bind(1)\n",
        "bh := add.Bind(, 2)\n",
        "out := b0(1, 2) \"|\" b1(2) \"|\" bh(1) \"|\" b0.MinParams \"|\" b0.MaxParams\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("13|13|13|0|0".into()))
    );
}

/// Measured on v2.0.33: `ComObjArray` enumerates values for 1 variable and
/// `(index, value)` pairs for 2 variables in v2 (distinct from v1's `(val, vt)`).
#[test]
fn v2_comobjarray_enumerates_index_and_value() {
    let (report, _) = run(concat!(
        "arr := ComObjArray(12, 3)\n",
        "arr[0] := \"a\", arr[1] := 42, arr[2] := \"z\"\n",
        "o1 := \"\", o2 := \"\"\n",
        "for v in arr\n",
        "    o1 .= v \",\"\n",
        "for k, v in arr\n",
        "    o2 .= k \":\" v \",\"\n",
        "out := o1 \"|\" o2\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("a,42,z,|0:a,1:42,2:z,".into()))
    );
}

/// Measured on v2.0.33: object literals `{..., base: Class.Prototype}` set the
/// object's base prototype (inheriting `__Item`, methods, and `Type(obj)` without
/// creating an own `"base"` property), and `static __Call(name, args)` dispatches
/// unknown static method calls on classes (as used by `UIA.ahk`).
#[test]
fn v2_object_literal_base_prototype_and_static_meta_call() {
    let (report, _) = run(concat!(
        "class E {\n",
        "    __Item[k] {\n",
        "        get => \"val:\" k \":\" this.x\n",
        "    }\n",
        "    Tag() => \"T:\" this.x\n",
        "}\n",
        "o := {x: 42, base: E.Prototype}\n",
        "class Outer {\n",
        "    class Inner {\n",
        "        static __Call(name, args) => \"called:\" name \":\" args[1]\n",
        "    }\n",
        "}\n",
        "out := Type(o) \"|\" o[30000] \"|\" o.Tag() \"|\" o.HasOwnProp(\"base\") \"|\" Outer.Inner.Bar(\"ok\")\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("out"),
        Some(&Value::Text("E|val:30000:42|T:42|0|called:Bar:ok".into()))
    );
}

