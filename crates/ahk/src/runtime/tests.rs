use super::*;
use crate::desktop::{Clipboard, Com, Dialogs, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};

/// A desktop that fires a hotkey, and that does nothing else.
struct TheFake {
    /// The hotkey that fires, when one is waiting.
    fired: Option<String>,
    /// The message that the machine has, and that arrives when the
    /// script watches it.
    event: Option<String>,
    /// The messages that arrived at the windows of the script.
    arrived: Vec<String>,
    /// The events of the windows of the script that the machine has
    /// for the runtime, and that it gives the first time the runtime
    /// asks for them.
    windows: Vec<String>,
}

impl Desktop for TheFake {}
impl Keyboard for TheFake {
    fn type_text(&mut self, _text: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn press_key(&mut self, _key: &str, _modifiers: &[String]) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Pointer for TheFake {
    fn click(
        &mut self,
        _x: i64,
        _y: i64,
        _button: &str,
        _count: u32,
    ) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Screen for TheFake {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _kind: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".to_string())
    }
}
    impl Windows for TheFake {}
impl WindowsRead for TheFake {
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        let mut events = core::mem::take(&mut self.windows);
        events.append(&mut self.arrived);
        Ok(events)
    }
}
impl WindowsChange for TheFake {
    /// The script watches a message: the message that the machine had
    /// for that number arrives now.
    fn watch_a_message(&mut self, _number: i64) -> Result<(), String> {
        if let Some(event) = self.event.take() {
            self.arrived.push(event);
        }
        Ok(())
    }
}
impl Processes for TheFake {
    fn run(&mut self, _program: &str, _arguments: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }
}
impl Files for TheFake {
    fn working_directory(&mut self) -> Result<String, String> {
        Ok(String::new())
    }
    fn initial_working_directory(&mut self) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Clipboard for TheFake {}
impl Timers for TheFake {}
impl Hotkeys for TheFake {
    fn register_hotkey(&mut self, _name: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        Ok(self.fired.take())
    }
}
impl Native for TheFake {}
impl Com for TheFake {}
impl Pictures for TheFake {}
impl Network for TheFake {}
impl Sound for TheFake {}
impl Machine for TheFake {}
impl Dialogs for TheFake {}

/// Run a script of the v1 against the fake, and answer with the report.
fn run(script: &str) -> Report {
    run_with_events(script, None)
}

/// Run a script of the v1 against the fake, and answer with the
/// report. The fake gives the event of a window once.
fn run_with_events(script: &str, event: Option<&str>) -> Report {
    let statements =
        crate::parse_with(script, crate::dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = TheFake {
        fired: Some("F1".to_string()),
        event: event.map(|text| text.to_string()),
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(crate::dialect::v1())
        .run(&statements)
}

/// Run a script of the v1 against the fake, and answer with the
/// report. The fake gives the events of the windows of the script
/// when the runtime asks for them.
fn run_with_the_events_of_the_windows(script: &str, events: &[&str]) -> Report {
    let statements =
        crate::parse_with(script, crate::dialect::v1()).expect("the script of the v1 parses");
    let mut desktop = TheFake {
        fired: Some("F1".to_string()),
        event: None,
        arrived: Vec::new(),
        windows: events.iter().map(|text| text.to_string()).collect(),
    };
    Runtime::new(&mut desktop, Duration::from_secs(60))
        .with_dialect(crate::dialect::v1())
        .run(&statements)
}

/// The hotkey that is pressed while a function computes runs at once.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 peeks
/// between the commands, and a function of the script is a command.
/// The hotkey runs in a thread of its own, and the thread answers
/// while the function computes -- the body of the hotkey is between
/// the two writes of the function, and not after them.
///
/// The order of the writes is in the number itself: the write of the
/// function is a one, the write of the hotkey is a two and the last
/// write of the function is a three.
#[test]
fn the_hotkey_that_is_pressed_while_a_function_computes_runs_at_once() {
    let report = run(
        "out := 0\n\
         theFunction() {\n\
            global out\n\
            out := out * 10 + 1\n\
            Hotkey, F1, theHotkey\n\
            Loop 3 {\n\
               x := 1\n\
            }\n\
            out := out * 10 + 3\n\
         }\n\
         theHotkey() {\n\
            global out\n\
            out := out * 10 + 2\n\
         }\n\
         theFunction()\n",
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("123".to_string())
    );
}

/// The body of a hotkey does not write into the locals of the function
/// that was running when the hotkey was pressed.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 runs the
/// body of a hotkey in a thread of its own, and the variables of that
/// thread are the variables of the script. The local of the function
/// that was running keeps its value, and the write of the body goes
/// into the global of the script.
#[test]
fn the_body_of_a_hotkey_does_not_write_into_the_locals_of_the_function() {
    let report = run(
        "out := 0\n\
         globalMine := 0\n\
         theFunction()\n\
         TheLabel:\n\
            mine := 2\n\
            globalMine := 2\n\
            Return\n\
         theFunction() {\n\
            global out\n\
            global globalMine\n\
            local mine\n\
            mine := 1\n\
            Hotkey, F1, TheLabel\n\
            Loop 3 {\n\
               x := 1\n\
            }\n\
            out := mine * 10 + globalMine\n\
         }\n",
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    // The local of the function keeps its value (the one), and the
    // global of the script holds the write of the body of the hotkey
    // (the two).
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("12".to_string())
    );
}

/// The message that arrives while the thread is critical is not lost.
///
/// The thread that is critical is not interrupted: the timers and the
/// hotkeys wait for it to end. The messages of the machine are answered
/// all the same -- the windows of the script keep working -- and the
/// handler of the message runs.
#[test]
fn the_message_that_arrives_during_a_critical_section_is_not_lost() {
    let report = run_with_events(
        "out := 0\n\
         Handler(wParam, lParam, msg, hwnd) {\n\
            global out\n\
            out := out * 10 + 10\n\
            return\n\
         }\n\
         theFunction() {\n\
            global out\n\
            Critical, on\n\
            OnMessage(0x404, \"Handler\")\n\
            Loop 3 {\n\
               x := 1\n\
            }\n\
            Critical, off\n\
            out := out + 1\n\
         }\n\
         theFunction()\n",
        Some("message:1028:0:0:0"),
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    // The handler of the message ran (the ten), and the function went
    // on after it (the one).
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("11".to_string())
    );
}

/// The window of the script that is resized runs the label of the
/// event, and not the function of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the label
/// `PVwinGuiSize` of the script runs when the window `PVwin` of the
/// script is resized, and it is a **label**: a script that has the
/// label and the function of the same name runs the label, and the
/// function is not called.
///
/// The probe is `agentG2-3-both.ahk`, in the probes of the
/// measurement, and the answer of the v1 is the word `label`.
#[test]
fn the_window_that_is_resized_runs_the_label_of_the_event() {
    let report = run_with_the_events_of_the_windows(
        "out := 0\n\
         theFunction()\n\
         Return\n\
         PVwinGuiSize:\n\
            out := out * 10 + 1\n\
            Return\n\
         PVwinGuiSize(GuiHwnd, EventInfo, Width, Height) {\n\
            global out\n\
            out := out * 10 + 2\n\
         }\n\
         theFunction() {\n\
            global out\n\
            Loop 3 {\n\
               x := 1\n\
            }\n\
         }\n",
        &["v1size:PVwinGuiSize:0:300:200:4321"],
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    // The label ran (the one), and the function of the same name did
    // not (the two).
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("1".to_string())
    );
}

/// The label of the event reads the facts of the event in the built-in
/// variables.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the label
/// `PVwinGuiSize` of a window that is resized reads `A_GuiWidth` and
/// `A_GuiHeight` with the size of the client area of the window,
/// `A_EventInfo` and `ErrorLevel` with the kind of the change, and
/// `A_Gui` with the name of the window. The probe is
/// `agentG2-1-label.ahk`, in the probes of the measurement.
#[test]
fn the_label_of_the_event_reads_the_facts_of_the_event() {
    let report = run_with_the_events_of_the_windows(
        "out := 0\n\
         theFunction()\n\
         Return\n\
         PVwinGuiSize:\n\
            out := A_GuiWidth \",\" A_GuiHeight \",\" A_EventInfo \",\" ErrorLevel \",\" A_Gui\n\
            Return\n\
         theFunction() {\n\
            Loop 3 {\n\
               x := 1\n\
            }\n\
         }\n",
        &["v1size:PVwinGuiSize:0:300:200:4321"],
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("300,200,0,0,PVwin".to_string())
    );
}

/// The function of the event runs when the label of it is not there,
/// and it is called with the handle of the window, the kind of the
/// change and the size of the client area of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the CHM of the
/// v1.1.37.02 says of the event of the window that is resized: "If
/// GuiSize is a function, its parameters are as follows: GuiSize(GuiHwnd,
/// EventInfo, Width, Height)". The probe is `agentG2-2-func.ahk`, in the
/// probes of the measurement.
#[test]
fn the_function_of_the_event_runs_when_the_label_of_it_is_not_there() {
    let report = run_with_the_events_of_the_windows(
        "out := 0\n\
         theFunction()\n\
         Return\n\
         PVwinGuiSize(GuiHwnd, EventInfo, Width, Height) {\n\
            global out\n\
            out := GuiHwnd \",\" EventInfo \",\" Width \",\" Height\n\
         }\n\
         theFunction() {\n\
            Loop 3 {\n\
               x := 1\n\
            }\n\
         }\n",
        &["v1size:PVwinGuiSize:0:300:200:4321"],
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("4321,0,300,200".to_string())
    );
}

/// The window of the script without a name runs the label `GuiSize`.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the window of the
/// script without a name has the `Gui` for the prefix of the labels of
/// it, and the label of the event of the resize is the `GuiSize`. The
/// probe is `agentG2-5-default.ahk`, in the probes of the measurement.
#[test]
fn the_window_of_the_script_without_a_name_runs_the_label_guisize() {
    let report = run_with_the_events_of_the_windows(
        "out := 0\n\
         theFunction()\n\
         Return\n\
         GuiSize:\n\
            out := A_Gui\n\
            Return\n\
         theFunction() {\n\
            Loop 3 {\n\
               x := 1\n\
            }\n\
         }\n",
        &["v1size:GuiSize:0:300:200:4321"],
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    // The name of the window of the script without a name is the
    // number of it.
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("1".to_string())
    );
}

/// The window of the script that is resized with a client area of zero
/// is not an event of the v1.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the v1 calls the
/// label of the event once for the `Gui, Show` and once for every
/// resize of the window, and never with a client area of zero.
#[test]
fn the_window_that_is_resized_with_a_client_area_of_zero_runs_no_label() {
    let report = run_with_the_events_of_the_windows(
        "out := 0\n\
         theFunction()\n\
         Return\n\
         PVwinGuiSize:\n\
            out := out * 10 + 1\n\
            Return\n\
         theFunction() {\n\
            Loop 3 {\n\
               x := 1\n\
            }\n\
         }\n",
        &["v1size:PVwinGuiSize:0:0:0:4321"],
    );
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("out").map(|value| value.to_text()),
        Some("0".to_string())
    );
}

/// The `for` of the v1 walks the own properties of an object.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `for k, v in o` of the `{a: 1, b: 2}` has two turns, and the key and
/// the value of them are the name of the property and the value under
/// it. The names come in the order of their names, and the numeric
/// ones come before the text ones.
#[test]
fn the_for_of_the_v1_walks_the_properties_of_an_object() {
    let report = run("o := {b: 1, a: 2}\n\
                      keys := \"\"\n\
                      values := \"\"\n\
                      turns := 0\n\
                      for k, v in o {\n\
                          keys := keys k \" \"\n\
                          values := values v \" \"\n\
                          turns := turns + 1\n\
                      }\n");
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("keys").map(|value| value.to_text()),
        Some("a b ".to_string())
    );
    assert_eq!(
        report.variables.get("values").map(|value| value.to_text()),
        Some("2 1 ".to_string())
    );
    assert_eq!(
        report.variables.get("turns").map(|value| value.to_text()),
        Some("2".to_string())
    );
}

/// The `for` of the v1 walks the items of an array and the properties
/// of it.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the
/// `for k, v in a` of the `[1, 2]` has two turns, and the keys of them
/// are the indexes. The array with the property "name" has a turn for
/// the property too, and the turn of the property comes after the
/// turns of the items.
#[test]
fn the_for_of_the_v1_walks_the_items_and_the_properties_of_an_array() {
    let report = run("a := [1, 2]\n\
                      a.name := \"x\"\n\
                      keys := \"\"\n\
                      values := \"\"\n\
                      for k, v in a {\n\
                          keys := keys k \" \"\n\
                          values := values v \" \"\n\
                      }\n");
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("keys").map(|value| value.to_text()),
        Some("1 2 name ".to_string())
    );
    assert_eq!(
        report.variables.get("values").map(|value| value.to_text()),
        Some("1 2 x ".to_string())
    );
}

/// The `for` of the v1 over a value that is not an object has no turn,
/// and it does not fail.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `for i in 5`
/// of the v1 has no turn and it does not fail.
#[test]
fn the_for_of_the_v1_over_a_value_that_is_not_an_object_has_no_turn() {
    let report = run("turns := 0\n\
                      for k, v in 5\n\
                          turns := turns + 1\n");
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("turns").map(|value| value.to_text()),
        Some("0".to_string())
    );
}

/// The `HasKey` of the v1 tells a number from its text.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the `[1, 2]` has
/// the key 1 and has not the key "1", and the key that is a text is the
/// name of a property.
#[test]
fn the_haskey_of_the_v1_tells_a_number_from_its_text() {
    let report = run("a := [1, 2]\n\
                      keynumber := a.HasKey(1)\n\
                      keytext := a.HasKey(\"1\")\n\
                      keymissing := a.HasKey(5)\n\
                      keyproperty := 0\n\
                      a.name := \"x\"\n\
                      keyproperty := a.HasKey(\"name\")\n");
    assert!(report.ok, "{:?} at line {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("keynumber").map(|value| value.to_text()),
        Some("1".to_string())
    );
    assert_eq!(
        report.variables.get("keytext").map(|value| value.to_text()),
        Some("0".to_string())
    );
    assert_eq!(
        report.variables.get("keymissing").map(|value| value.to_text()),
        Some("0".to_string())
    );
    assert_eq!(
        report.variables.get("keyproperty").map(|value| value.to_text()),
        Some("1".to_string())
    );
}

#[cfg(feature = "std")]
#[test]
fn resolve_source_location_and_dbg_stack_map_flattened_lines_to_origins() {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let rt_check = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_script_path("C:\\scripts\\main.ahk")
        .with_line_origins(vec![
            (1, 3, 1, "C:\\scripts\\main.ahk".to_string()),
            (4, 10, 1, "C:\\scripts\\Lib\\helper.ahk".to_string()),
            (12, 20, 5, "C:\\scripts\\main.ahk".to_string()),
        ]);
    assert_eq!(
        rt_check.resolve_source_location(2),
        ("C:\\scripts\\main.ahk".to_string(), 2)
    );
    assert_eq!(
        rt_check.resolve_source_location(6),
        ("C:\\scripts\\Lib\\helper.ahk".to_string(), 3)
    );
    assert_eq!(
        rt_check.resolve_source_location(15),
        ("C:\\scripts\\main.ahk".to_string(), 8)
    );
    // Unmapped separator line falls back to script_path + flat line
    assert_eq!(
        rt_check.resolve_source_location(11),
        ("C:\\scripts\\main.ahk".to_string(), 11)
    );

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("local addr").to_string();
    let server = std::thread::spawn(move || {
        let read_pkt = |stream: &mut std::net::TcpStream| -> String {
            let mut buf = Vec::new();
            let mut byte = [0u8; 1];
            while stream.read_exact(&mut byte).is_ok() && byte[0] != 0 {
                buf.push(byte[0]);
            }
            let len: usize = String::from_utf8_lossy(&buf).parse().expect("pkt len");
            let mut xml = vec![0u8; len];
            stream.read_exact(&mut xml).expect("pkt xml");
            stream.read_exact(&mut byte).expect("pkt nul");
            String::from_utf8(xml).expect("utf8")
        };
        let send_cmd = |stream: &mut std::net::TcpStream, cmd: &str| {
            stream.write_all(cmd.as_bytes()).expect("write");
            stream.write_all(b"\0").expect("nul");
            stream.flush().expect("flush");
        };

        let (mut sock, _) = listener.accept().expect("accept");
        let _init = read_pkt(&mut sock);
        send_cmd(
            &mut sock,
            "breakpoint_set -i 1 -t line -f file:///C:/scripts/Lib/helper.ahk -n 2",
        );
        let _bp_ack = read_pkt(&mut sock);
        // Skip entry pause
        send_cmd(&mut sock, "run -i 2");
        let brk = read_pkt(&mut sock);
        assert!(brk.contains("status=\"break\""), "unexpected break packet: {brk}");
        send_cmd(&mut sock, "stack_get -i 3");
        let stack = read_pkt(&mut sock);
        send_cmd(&mut sock, "run -i 4");
        let _done = read_pkt(&mut sock);
        stack
    });

    let script = "HelperFn() {\n    y := 42\n}\nMainStart := 1\nHelperFn()\n";
    let statements = crate::parse_with(script, crate::dialect::v1()).expect("parse v1");
    let mut desktop = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let dbg = crate::debug::DbgpClient::connect(&addr, "C:\\scripts\\main.ahk")
        .expect("dbgp connect");
    let report = Runtime::new(&mut desktop, Duration::from_secs(5))
        .with_dialect(crate::dialect::v1())
        .with_source(script)
        .with_script_path("C:\\scripts\\main.ahk")
        .with_line_origins(vec![
            (1, 3, 1, "C:\\scripts\\Lib\\helper.ahk".to_string()),
            (4, 5, 5, "C:\\scripts\\main.ahk".to_string()),
        ])
        .with_debugger(dbg)
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);

    let stack = server.join().expect("server join");
    assert!(
        stack.contains("level=\"0\"")
            && stack.contains("Lib/helper.ahk")
            && stack.contains("lineno=\"2\""),
        "expected level=0 in Lib/helper.ahk line 2, got: {stack}"
    );
    assert!(
        stack.contains("level=\"1\"")
            && stack.contains("main.ahk")
            && stack.contains("lineno=\"6\""),
        "expected level=1 in main.ahk line 6, got: {stack}"
    );
}

#[test]
fn v2_varref_percent_deref_and_isset_work_across_caller_scopes() {
    let script = "\
setRef(ref?, val := 'ok') {
a := IsSet(%ref%)
%ref% := val
b := %ref%
%ref% .= '!'
c := IsSet(%ref%)
return a ',' b ',' c ',' %ref%
}
shadowTest(ref) {
out := 'inner_local'
%ref% := 'to_outer'
return out
}
gRes := setRef(&gVar, 'hi')
caller() {
lVar := unset
lRes := setRef(&lVar, 'hey')
out := 'init'
innerVal := shadowTest(&out)
return lRes '|' lVar '|' innerVal '|' out
}
cRes := caller()
";
    let statements = crate::parse_with(script, crate::dialect::v2_1()).expect("parse v2.1");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2_1())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(
        report.variables.get("gvar").map(|v| v.to_text()),
        Some("hi!".to_string())
    );
    assert_eq!(
        report.variables.get("gres").map(|v| v.to_text()),
        Some("0,hi,1,hi!".to_string())
    );
    assert_eq!(
        report.variables.get("cres").map(|v| v.to_text()),
        Some("0,hey,1,hey!|hey!|inner_local|to_outer".to_string())
    );
}

#[test]
fn v2_empty_and_unset_index_preserve_defaults_and_reject_empty_regex_key() {
    let script = "\
RegExMatch('    -', '^(?<LVL>\\s+)?(foo)?.*$', &m)
r1 := m[]
r2 := m[unset]
errMsg := ''
try {
r3 := m['']
} catch as e {
errMsg := e.Message
}
class Pair {
__Item[a := 10, b := 20] => a ',' b
}
inst := Pair()
c1 := inst[]
c2 := inst[, 5]
c3 := inst[unset, 7]
";
    let statements = crate::parse_with(script, crate::dialect::v2_1()).expect("parse v2.1");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2_1())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("r1").map(|v| v.to_text()), Some("    -".to_string()));
    assert_eq!(report.variables.get("r2").map(|v| v.to_text()), Some("    -".to_string()));
    assert!(
        report
            .variables
            .get("errmsg")
            .map(|v| v.to_text())
            .unwrap_or_default()
            .contains("invalid")
    );
    assert_eq!(report.variables.get("c1").map(|v| v.to_text()), Some("10,20".to_string()));
    assert_eq!(report.variables.get("c2").map(|v| v.to_text()), Some("10,5".to_string()));
    assert_eq!(report.variables.get("c3").map(|v| v.to_text()), Some("10,7".to_string()));
}

#[test]
fn str_ptr_allocates_fresh_buffer_when_previous_buffer_was_mutated() {
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let mut rt = Runtime::new(&mut fake, Duration::from_secs(5));
    let p1 = rt.the_address_of_a_text("hello");
    let p2 = rt.the_address_of_a_text("hello");
    assert_eq!(p1, p2, "unmutated text should reuse identical StrPtr");
    assert!(rt.the_bytes_are_written_at_a_text(p1, b"X\0"));
    let p3 = rt.the_address_of_a_text("hello");
    assert_ne!(p3, p1, "mutated StrPtr buffer must not be reused for original string");
    assert_eq!(rt.the_text_at_an_address(p3).as_deref(), Some("hello"));
}

#[test]
fn bell_backtick_a_escape_is_seven_in_v2_and_v2_1() {
    for dialect in [crate::dialect::v2(), crate::dialect::v2_1()] {
        let script = "a := Ord(\"`a\")\nupperA := Ord(\"`A\")\n";
        let statements = crate::parse_with(script, dialect).expect("parse");
        let mut fake = TheFake {
            fired: None,
            event: None,
            arrived: Vec::new(),
            windows: Vec::new(),
        };
        let report = Runtime::new(&mut fake, Duration::from_secs(5))
            .with_dialect(dialect)
            .run(&statements);
        assert!(report.ok, "{:?}", report.error);
        assert_eq!(report.variables.get("a").map(|v| v.to_text()), Some("7".to_string()));
        assert_eq!(
            report.variables.get("uppera").map(|v| v.to_text()),
            Some("65".to_string())
        );
    }
}

#[test]
fn regex_dupnames_prefers_matched_group_when_start_equals_length() {
    let script = r#"
RegExMatch("--aa", "J)(?<x>bb)|(?<x>aa)", &m)
matched := m["x"]
matched_prop := m.x
pos := m.Pos["x"]
len := m.Len["x"]
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(
        report.variables.get("matched").map(|v| v.to_text()),
        Some("aa".to_string())
    );
    assert_eq!(
        report.variables.get("matched_prop").map(|v| v.to_text()),
        Some("aa".to_string())
    );
    assert_eq!(report.variables.get("pos").map(|v| v.to_text()), Some("3".to_string()));
    assert_eq!(report.variables.get("len").map(|v| v.to_text()), Some("2".to_string()));
}

#[test]
fn spread_array_preserves_unset_holes_in_calls_and_literals() {
    let script = r#"
concat_1_3(a, b := "y", c := "z") => a . b . c
concat_2_2(a, b) => a . b
safecall(fn, args*) {
  if fn.IsVariadic
args.Length := Max(args.Length, fn.MinParams)
  else
args.Length := Min(Max(args.Length, fn.MinParams), fn.MaxParams)
  for index, _ in args
if !args.Has(index) && !fn.IsOptional(index)
  args[index] := ""
  return fn(args*)
}
r1 := safecall(concat_1_3, "a",, "c")
r2 := safecall(concat_1_3,, "b", "c")
r3 := safecall(concat_1_3)
r4 := safecall(concat_2_2, "a", "b", ["c", "d", "e"]*)
arr := ["a", , "c"]
lit := [arr*]
has2 := lit.Has(2)
litlen := lit.Length
direct := concat_1_3(["a", , "c"]*)
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("r1").map(|v| v.to_text()), Some("ayc".to_string()));
    assert_eq!(report.variables.get("r2").map(|v| v.to_text()), Some("bc".to_string()));
    assert_eq!(report.variables.get("r3").map(|v| v.to_text()), Some("yz".to_string()));
    assert_eq!(report.variables.get("r4").map(|v| v.to_text()), Some("ab".to_string()));
    assert_eq!(report.variables.get("has2").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("litlen").map(|v| v.to_text()), Some("3".to_string()));
    assert_eq!(report.variables.get("direct").map(|v| v.to_text()), Some("ayc".to_string()));
}

#[test]
fn static_and_instance_methods_same_name_and_prototype_prop_work() {
    let script = r#"
class array_n extends Array {
  static base_index := 1
  static __New() => this.Prototype.Class := this
  __New(dims*) {
this.Length := dims[1]
  }
}
a := array_n(4)
cls_idx := a.Class.base_index
has_cls := array_n.Prototype.HasOwnProp("Class")

class Dual {
  static Foo() => "static"
  Foo() => "instance"
}
d := Dual()
sf := Dual.Foo()
inf := d.Foo()
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("cls_idx").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("has_cls").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("sf").map(|v| v.to_text()), Some("static".to_string()));
    assert_eq!(report.variables.get("inf").map(|v| v.to_text()), Some("instance".to_string()));
}

#[test]
fn array_prototype_base_dispatches_to_class_static_methods() {
    let script = r#"
class Array2 {
  static __New() => (Array2.base := Array.Prototype.base, Array.Prototype.base := Array2)
  static Join(delim := ",") {
out := ""
for v in this
  out .= (A_Index > 1 ? delim : "") v
return out
  }
  static FirstTwoLen {
get => this.Length
  }
}
a := [10, 20, 30]
base_eq := ObjGetBase(Array.Prototype) == Array2
has_base := a.HasBase(Array2)
has_m := a.HasMethod("Join")
joined := a.Join("-")
prop_len := a.FirstTwoLen
cloned := a.Clone()
cl_joined := cloned.Join(":")
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("base_eq").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("has_base").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("has_m").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(
        report.variables.get("joined").map(|v| v.to_text()),
        Some("10-20-30".to_string())
    );
    assert_eq!(report.variables.get("prop_len").map(|v| v.to_text()), Some("3".to_string()));
    assert_eq!(
        report.variables.get("cl_joined").map(|v| v.to_text()),
        Some("10:20:30".to_string())
    );
}

#[test]
fn onexit_onerror_closures_boundfuncs_callables_and_stderr_work() {
    let script = r#"
global cb_log := ""
class Runner {
  static Cleanup() {
global cb_log
cb_log .= "|cleanup"
  }
  static OnEnd(reason, code) {
global cb_log
cb_log .= "|bound:" reason
  }
  static Run() {
OnExit((*) => this.Cleanup())
OnExit(ObjBindMethod(Runner, "OnEnd"))
  }
}
class CallableObj {
  Call(reason, code) {
global cb_log
cb_log .= "|callable:" reason
  }
}
OnExit(CallableObj())
Runner.Run()
OnError(LogErr)
LogErr(err, mode) {
  global cb_log
  cb_log .= "|err:" mode
  return -1
}
OnError((err, mode) => 0, -1)
x := 1 / 0
FileAppend("out-line`n", "*")
FileAppend("err-line`n", "**")
f := FileOpen("**", "w")
f.Write("err-file`n")
f.Close()
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.console, "out-line\n");
    assert_eq!(report.stderr_console, "err-line\nerr-file\n");
    let log = report
        .variables
        .get("cb_log")
        .map(|v| v.to_text())
        .unwrap_or_default();
    assert!(log.contains("|err:Return"), "log={log}");
    assert!(log.contains("|callable:Exit"), "log={log}");
    assert!(log.contains("|cleanup"), "log={log}");
    assert!(log.contains("|bound:Exit"), "log={log}");
}

#[test]
fn func_is_variadic_and_max_params_match_v2() {
    let script = r#"
concat_2_v(a, b, c*) => a . b . c.Length
isv := concat_2_v.IsVariadic
minp := concat_2_v.MinParams
maxp := concat_2_v.MaxParams
opt1 := concat_2_v.IsOptional(1)
opt3 := concat_2_v.IsOptional(3)
opt10 := concat_2_v.IsOptional(10)
byr10 := concat_2_v.IsByRef(10)
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(report.variables.get("isv").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("minp").map(|v| v.to_text()), Some("2".to_string()));
    assert_eq!(report.variables.get("maxp").map(|v| v.to_text()), Some("2".to_string()));
    assert_eq!(report.variables.get("opt1").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("opt3").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("opt10").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("byr10").map(|v| v.to_text()), Some("0".to_string()));
}

#[test]
fn variadic_item_setter_binds_value_separate_from_indices() {
    let script = r#"
class Grid {
  store := Map()
  __Item[indices*] {
get => this.store[indices.Length ":" indices[1] "," indices[2]]
set => this.store[indices.Length ":" indices[1] "," indices[2]] := value
  }
}
g := Grid()
g[3, 4] := "ok"
res := g[3, 4]
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("res").map(|v| v.to_text()), Some("ok".to_string()));
}

#[test]
fn v2_fat_arrow_new_returns_instance_not_assigned_object() {
    let script = r#"
MyOut(x) => x
class Printer {
  __New(OutputFunc := 0, Newline := "`n") => (this.Newline := Newline, this.OutputFunc := OutputFunc)
  Call(val) => this.OutputFunc.Call(val . this.Newline)
}
p := Printer(MyOut)
t := Type(p)
res := p("hi")
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("t").map(|v| v.to_text()), Some("Printer".to_string()));
    assert_eq!(report.variables.get("res").map(|v| v.to_text()), Some("hi\n".to_string()));
}

#[test]
fn multiline_comma_separated_static_class_properties_all_initialize() {
    let script = r#"
class AsyncWaitLike {
  static A := 1
   , B := 2
   ; comment between declarations
   , C := 8
}
va := AsyncWaitLike.A
vb := AsyncWaitLike.B
vc := AsyncWaitLike.C
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("va").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("vb").map(|v| v.to_text()), Some("2".to_string()));
    assert_eq!(report.variables.get("vc").map(|v| v.to_text()), Some("8".to_string()));
}

#[test]
fn hasmethod_omitted_name_defaults_to_call() {
    let script = r#"
class Callable {
  Call(x := 1) => x
}
class Plain {
}
f := (x) => x
b := f.Bind(1)
c := Callable()
p := Plain()
f0 := HasMethod(f)
f1 := HasMethod(f, "Call")
f_m0 := f.HasMethod()
f_empty := HasMethod(f, "")
b0 := HasMethod(b)
b_m0 := b.HasMethod()
c0 := HasMethod(c)
c_m0 := c.HasMethod()
p0 := HasMethod(p)
p_m0 := p.HasMethod()
cls0 := HasMethod(Plain)
cls_m0 := Plain.HasMethod()
any0 := HasMethod(Any)
num0 := HasMethod(42)
arr0 := HasMethod([])
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("f0").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("f1").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("f_m0").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("f_empty").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("b0").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("b_m0").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("c0").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("c_m0").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("p0").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("p_m0").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("cls0").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("cls_m0").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("any0").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("num0").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("arr0").map(|v| v.to_text()), Some("0".to_string()));
}

#[test]
fn subclass_of_builtin_array_and_map_initializes_state_and_super_item() {
    let script = r#"
class array_n extends Array {
  __New(n) {
this.Length := n
  }
  __Item[indices*] {
get => super[indices[1]]
set => super[indices[1]] := value
  }
}
a := array_n(4)
a[1] := "A"
alen := a.Length
aval := a[1]

class SubArr extends Array {
}
b := SubArr(10, 20)
blen := b.Length
b1 := b[1]
b2 := b[2]

class SubMap extends Map {
}
m := SubMap("k", 99)
mcnt := m.Count
mv := m["k"]
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("alen").map(|v| v.to_text()), Some("4".to_string()));
    assert_eq!(report.variables.get("aval").map(|v| v.to_text()), Some("A".to_string()));
    assert_eq!(report.variables.get("blen").map(|v| v.to_text()), Some("2".to_string()));
    assert_eq!(report.variables.get("b1").map(|v| v.to_text()), Some("10".to_string()));
    assert_eq!(report.variables.get("b2").map(|v| v.to_text()), Some("20".to_string()));
    assert_eq!(report.variables.get("mcnt").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("mv").map(|v| v.to_text()), Some("99".to_string()));
}

#[test]
fn method_default_parameter_sees_this_and_earlier_params() {
    let script = r#"
class AW {
  static A := 1, B := 4, C := 8
  static Reg(x, flags := this.C) => x ":" flags
  BaseVal := 10
  Add(a, b := this.BaseVal + a) => b
}
r1 := AW.Reg("ok")
inst := AW()
r2 := inst.Add(5)
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("r1").map(|v| v.to_text()), Some("ok:8".to_string()));
    assert_eq!(report.variables.get("r2").map(|v| v.to_text()), Some("15".to_string()));
}

#[test]
fn shared_cell_multithreaded_transition_while_borrowed_synchronizes() {
    let cell = SharedCell::new(10i64);
    let shared = cell.borrow();
    enable_shared_cell_multithreading();
    // Same owning thread can still reentrantly borrow shared while holding
    // a guard entered prior to multithreading activation.
    assert_eq!(*cell.borrow(), 10);

    let bg_cell = cell.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let mut g = bg_cell.borrow_mut();
        *g = 42;
        tx.send(*g).expect("send");
    });
    // Give the worker thread a moment to observe borrow_state != 0 and block.
    std::thread::sleep(Duration::from_millis(15));
    assert!(rx.try_recv().is_err());
    drop(shared);
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).expect("worker woke"), 42);
    handle.join().expect("join");
    assert_eq!(*cell.borrow(), 42);
}

#[test]
fn regex_match_operator_utf16_cache_and_v1_crlf() {
    let script_v2 = r#"
p := "😀a" ~= "a"
p2 := "😀a" ~= "a"
"#;
    let statements = crate::parse_with(script_v2, crate::dialect::v2()).expect("parse v2");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("p").map(|v| v.to_text()), Some("3".to_string()));
    assert_eq!(report.variables.get("p2").map(|v| v.to_text()), Some("3".to_string()));

    let script_v1 = "r := (\"a`r`nb\" ~= \"a.\")\r\n";
    let statements = crate::parse_with(script_v1, crate::dialect::v1()).expect("parse v1");
    let report_v1 = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v1())
        .run(&statements);
    assert!(report_v1.ok, "{:?} at {:?}", report_v1.error, report_v1.error_line);
    assert_eq!(report_v1.variables.get("r").map(|v| v.to_text()), Some("0".to_string()));
}

#[test]
fn maybe_property_assign_evaluates_target_once() {
    let script = r#"
calls := 0
obj := { x: 0 }
GetObj(ret := unset) {
global calls
calls += 1
return ret
}
GetObj(obj)?.x := 7
GetObj(unset)?.x := 9
c_after_set := calls

calls2 := 0
GetObj2(ret := unset) {
global calls2
calls2 += 1
return ret
}
obj2 := {}
GetObj2(obj2)?.y ??= 11
r_coalesce := obj2.y
GetObj2(unset)?.y ??= 22
c_after_coalesce := calls2
"#;
    let statements = crate::parse_with(script, crate::dialect::v2_1()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2_1())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("c_after_set").map(|v| v.to_text()), Some("2".to_string()));
    assert_eq!(report.variables.get("c_after_coalesce").map(|v| v.to_text()), Some("2".to_string()));
    assert_eq!(report.variables.get("r_coalesce").map(|v| v.to_text()), Some("11".to_string()));
    assert_eq!(
        report.variables.get("obj").and_then(|v| match v {
            Value::Object(o) => o.borrow().value_of("x").map(|x| x.to_text()),
            _ => None,
        }),
        Some("7".to_string())
    );
}

#[test]
fn fast_loop_array_push_handles_rebound_target_and_override() {
    let script = r#"
first := []
second := []
arr := first
SwapArr(n) {
global arr, second
if (n = 1) {
    arr := second
}
return n * 10
}
Loop 2 {
arr.Push(SwapArr(A_Index))
}
f_len := first.Length
f_1 := first[1]
s_len := second.Length
s_1 := second[1]

custom := 0
BumpCustom(v) {
global custom
custom += v
}
arr2 := []
OverridePush(n) {
global arr2
arr2.DefineProp("Push", { Call: (self, v) => BumpCustom(v) })
return n + 5
}
Loop 1 {
arr2.Push(OverridePush(3))
}
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("f_len").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("f_1").map(|v| v.to_text()), Some("10".to_string()));
    assert_eq!(report.variables.get("s_len").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("s_1").map(|v| v.to_text()), Some("20".to_string()));
    assert_eq!(report.variables.get("custom").map(|v| v.to_text()), Some("8".to_string()));
}

#[test]
fn exact_64bit_int_text_eq_and_v1_int_div() {
    let script_v2 = r#"
ne_dec := (9007199254740993 == "9007199254740992")
eq_dec := (9007199254740993 == "9007199254740993")
eq_hex := (0x20000000000001 == "0x20000000000001")
ne_huge_hex := ("0x8000000000000000" == 9223372036854775807)
"#;
    let statements = crate::parse_with(script_v2, crate::dialect::v2()).expect("parse v2");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("ne_dec").map(|v| v.to_text()), Some("0".to_string()));
    assert_eq!(report.variables.get("eq_dec").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("eq_hex").map(|v| v.to_text()), Some("1".to_string()));
    assert_eq!(report.variables.get("ne_huge_hex").map(|v| v.to_text()), Some("0".to_string()));

    let script_v1 = "q := 9007199254740993 // 1\n";
    let statements = crate::parse_with(script_v1, crate::dialect::v1()).expect("parse v1");
    let report_v1 = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v1())
        .run(&statements);
    assert!(report_v1.ok, "{:?} at {:?}", report_v1.error, report_v1.error_line);
    assert_eq!(
        report_v1.variables.get("q").map(|v| v.to_text()),
        Some("9007199254740993".to_string())
    );
}

#[test]
fn memory_error_oom_array_capacity_and_file_length_truncation() {
    let script = r#"
buf_cls := ""
try {
b := Buffer(1 << 45)
} catch as e {
buf_cls := Type(e)
}
arr_cls := ""
a := []
try {
a.Length := 1 << 30
} catch as e {
arr_cls := Type(e)
}
a.Length := 5
arr_len := a.Length
arr_cap := a.Capacity
"#;
    let statements = crate::parse_with(script, crate::dialect::v2()).expect("parse");
    let mut fake = TheFake {
        fired: None,
        event: None,
        arrived: Vec::new(),
        windows: Vec::new(),
    };
    let report = Runtime::new(&mut fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report.ok, "{:?} at {:?}", report.error, report.error_line);
    assert_eq!(report.variables.get("buf_cls").map(|v| v.to_text()), Some("MemoryError".to_string()));
    assert_eq!(report.variables.get("arr_cls").map(|v| v.to_text()), Some("MemoryError".to_string()));
    assert_eq!(report.variables.get("arr_len").map(|v| v.to_text()), Some("5".to_string()));
    let cap: i64 = report
        .variables
        .get("arr_cap")
        .and_then(|v| v.to_number())
        .unwrap_or(0.0) as i64;
    assert!(cap >= 5, "expected capacity >= 5, got {cap}");

    struct FileFake {
        data: Vec<u8>,
    }
    impl Desktop for FileFake {}
    impl Keyboard for FileFake {
        fn type_text(&mut self, _: &str) -> Result<String, String> { Ok(String::new()) }
        fn press_key(&mut self, _: &str, _: &[String]) -> Result<String, String> { Ok(String::new()) }
    }
    impl Pointer for FileFake {
        fn click(&mut self, _: i64, _: i64, _: &str, _: u32) -> Result<String, String> { Ok(String::new()) }
    }
    impl Screen for FileFake {
        fn capture(&mut self, _: i64, _: i64, _: i64, _: i64, _: &str) -> Result<String, String> { Ok(String::new()) }
        fn pixel(&mut self, _: i64, _: i64) -> Result<String, String> { Ok(String::new()) }
    }
    impl Windows for FileFake {}
    impl WindowsRead for FileFake {}
    impl WindowsChange for FileFake {}
    impl Processes for FileFake {
        fn run(&mut self, _: &str, _: &str) -> Result<(i32, String, String), String> { Ok((0, String::new(), String::new())) }
    }
    impl Files for FileFake {
        fn working_directory(&mut self) -> Result<String, String> { Ok(String::new()) }
        fn initial_working_directory(&mut self) -> Result<String, String> { Ok(String::new()) }
        fn open_file(&mut self, _path: &str, _mode: &str) -> Result<i64, String> { Ok(1) }
        fn read_file_at(&mut self, _h: i64, pos: i64, count: i64) -> Result<Vec<u8>, String> {
            let start = (pos.max(0) as usize).min(self.data.len());
            let end = (start.saturating_add(count.max(0) as usize)).min(self.data.len());
            Ok(self.data[start..end].to_vec())
        }
        fn write_file_at(&mut self, _h: i64, pos: i64, bytes: &[u8]) -> Result<usize, String> {
            let start = pos.max(0) as usize;
            let end = start + bytes.len();
            if end > self.data.len() {
                self.data.resize(end, 0);
            }
            self.data[start..end].copy_from_slice(bytes);
            Ok(bytes.len())
        }
        fn file_size(&mut self, _h: i64) -> Result<i64, String> { Ok(self.data.len() as i64) }
        fn set_file_length(&mut self, _h: i64, size: i64) -> Result<(), String> {
            self.data.resize(size.max(0) as usize, 0);
            Ok(())
        }
        fn close_file(&mut self, _h: i64) -> Result<(), String> {
            Ok(())
        }
    }
    impl Clipboard for FileFake {}
    impl Timers for FileFake {}
    impl Hotkeys for FileFake {
        fn register_hotkey(&mut self, _: &str) -> Result<String, String> { Ok(String::new()) }
        fn fired_hotkey(&mut self) -> Result<Option<String>, String> { Ok(None) }
    }
    impl Native for FileFake {}
    impl Com for FileFake {}
    impl Pictures for FileFake {}
    impl Network for FileFake {}
    impl Sound for FileFake {}
    impl Machine for FileFake {}
    impl Dialogs for FileFake {}

    let file_script = r#"
f := FileOpen("mem.bin", "rw")
f.Length := 3
out_len := f.Length
f.Close()
"#;
    let statements = crate::parse_with(file_script, crate::dialect::v2()).expect("parse");
    let mut f_fake = FileFake { data: b"0123456789".to_vec() };
    let report_f = Runtime::new(&mut f_fake, Duration::from_secs(5))
        .with_dialect(crate::dialect::v2())
        .run(&statements);
    assert!(report_f.ok, "{:?} at {:?}", report_f.error, report_f.error_line);
    assert_eq!(report_f.variables.get("out_len").map(|v| v.to_text()), Some("3".to_string()));
    assert_eq!(&f_fake.data, b"012");
}
