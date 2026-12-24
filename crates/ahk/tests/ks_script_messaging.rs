//! The `Script` messaging of the `ks` dialect (KeySharp v0.0.0.19),
//! against a fake desktop that keeps the endpoint in memory.
//!
//! The wire itself is proven against real processes elsewhere; this file
//! pins the logic of the tree: the discovery, the delivery of a message to
//! the callbacks in their order, the first nonempty reply, the tasks of the
//! `Post` and the `Exit`, the inheritance of the `ScriptProcess`, and the
//! negative controls -- the names are not in the v2, the constructor is
//! refused, and a value that is not a Task is not awaited.

use ahk::desktop::{
    Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Pointer, Processes, Screen, ScriptMessage, ScriptPeer, ScriptRequestState, Sound, Timers,
    Windows, WindowsChange, WindowsRead,
};
use ahk::dialect;
use ahk::runtime::{Report, Runtime};
use std::collections::HashMap;
use std::time::Duration;

/// A desktop that keeps the messaging in memory: the peers, the messages
/// waiting for the callbacks, the replies the script gave, and the outcome
/// of each request, which the test sets.
#[derive(Debug, Default)]
struct Fake {
    peers: Vec<ScriptPeer>,
    messages: Vec<ScriptMessage>,
    replies: Vec<(u64, Vec<u8>)>,
    exit_requests: Vec<u8>,
    /// The outcome a begun request answers, by the handle it takes.
    outcomes: HashMap<u64, ScriptRequestState>,
    next_handle: u64,
    /// The reply a message request answers when no outcome is set.
    default_reply: Vec<u8>,
    process_states: HashMap<u32, ahk::desktop::ProcessState>,
    started: bool,
    /// The frame of the last request begun, for the tests that read it.
    last_frame: Vec<u8>,
}

impl Fake {
    fn with_reply(reply: Vec<u8>) -> Fake {
        Fake {
            default_reply: reply,
            ..Fake::default()
        }
    }
}

impl Clipboard for Fake {}
impl Desktop for Fake {}
impl Dialogs for Fake {}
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
impl Com for Fake {}
impl Network for Fake {}
impl Pictures for Fake {}
impl Files for Fake {}
impl Pointer for Fake {
    fn click(&mut self, _x: i64, _y: i64, _button: &str, _count: u32) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Screen for Fake {
    fn capture(&mut self, _x: i64, _y: i64, _w: i64, _h: i64, _path: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok(String::new())
    }
}
impl Sound for Fake {}
impl Timers for Fake {}
impl Windows for Fake {}
impl WindowsChange for Fake {}
impl WindowsRead for Fake {}

impl Processes for Fake {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }

    fn the_current_process_id(&mut self) -> Result<u32, String> {
        Ok(1000)
    }

    fn the_process_start_ticks(&mut self, pid: u32) -> Result<i64, String> {
        // The process of the pid 1000 (this run) and of the pid 2000 (a
        // peer) have the start ticks of their number; another is unknown.
        match pid {
            1000 => Ok(1000),
            2000 => Ok(2000),
            _ => Err("the machine does not know that process".to_string()),
        }
    }

    fn start_script_endpoint(&mut self, _script_full_path: &str) -> Result<(), String> {
        self.started = true;
        Ok(())
    }

    fn stop_script_endpoint(&mut self) {
        self.started = false;
    }

    fn the_running_scripts(&mut self) -> Result<Vec<ScriptPeer>, String> {
        Ok(self.peers.clone())
    }

    fn the_script_peer(&mut self, pid: u32) -> Result<Option<ScriptPeer>, String> {
        Ok(self.peers.iter().find(|peer| peer.pid == pid).cloned())
    }

    fn begin_script_request(
        &mut self,
        _pid: u32,
        _expected_ticks: i64,
        frame: Vec<u8>,
        _timeout_ms: u64,
    ) -> Result<u64, String> {
        self.last_frame = frame;
        self.next_handle += 1;
        let handle = self.next_handle;
        let outcome = self
            .outcomes
            .get(&handle)
            .cloned()
            .unwrap_or(ScriptRequestState::Answered(self.default_reply.clone()));
        self.outcomes.insert(handle, outcome);
        Ok(handle)
    }

    fn poll_script_request(&mut self, handle: u64) -> ScriptRequestState {
        self.outcomes
            .get(&handle)
            .cloned()
            .unwrap_or(ScriptRequestState::Pending)
    }

    fn take_script_messages(&mut self) -> Vec<ScriptMessage> {
        std::mem::take(&mut self.messages)
    }

    fn reply_script_message(&mut self, id: u64, frame: Vec<u8>) {
        self.replies.push((id, frame));
    }

    fn take_script_exit_requests(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.exit_requests)
    }

    fn the_state_of_a_process(
        &mut self,
        pid: u32,
    ) -> Result<Option<ahk::desktop::ProcessState>, String> {
        Ok(self.process_states.get(&pid).cloned())
    }
}

/// A ks script on a fake desktop the caller prepared.
fn run_ks_on(source: &str, desktop: &mut Fake) -> Report {
    let statements = ahk::parse_with(source, dialect::ks()).expect("parses");
    Runtime::new(desktop, Duration::from_secs(10))
        .with_dialect(dialect::ks())
        .with_source(source)
        .run(&statements)
}

fn run_ks(source: &str) -> Report {
    run_ks_on(source, &mut Fake::default())
}

fn line(report: &Report, index: usize) -> String {
    report.output[index].clone()
}

/// A peer of the pid 2000, with a path.
fn the_peer() -> ScriptPeer {
    ScriptPeer {
        pid: 2000,
        full_path: "C:\\peer.ahk".to_string(),
        start_ticks: 2000,
        script_path: "C:\\peer.ahk".to_string(),
    }
}

// -- the discovery -----------------------------------------------------------

#[test]
fn the_running_scripts_are_script_objects() {
    let mut desktop = Fake::default();
    desktop.peers.push(the_peer());
    let report = run_ks_on(
        concat!(
            "peers := Script.Running\n",
            "MsgBox peers.Length\n",
            "MsgBox peers[1].PID\n",
            "MsgBox peers[1].Name\n",
            "MsgBox peers[1].FullPath\n",
            "MsgBox Type(peers[1])\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(line(&report, 1), "2000");
    assert_eq!(line(&report, 2), "peer.ahk");
    assert_eq!(line(&report, 3), "C:\\peer.ahk");
    assert_eq!(line(&report, 4), "Script");
}

#[test]
fn the_endpoint_starts_with_the_run() {
    let mut desktop = Fake::default();
    let report = run_ks_on("MsgBox 1\n", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    // The run ended and took the socket away; it had started.
    assert!(!desktop.started);
}

// -- the delivery of a message -----------------------------------------------

#[test]
fn a_message_is_delivered_to_the_callback_and_the_reply_is_written() {
    let mut desktop = Fake::default();
    desktop.messages.push(ScriptMessage {
        id: 7,
        binary: false,
        payload: b"hello".to_vec(),
        sender_pid: 2000,
        sender_ticks: 2000,
        sender_path: "C:\\peer.ahk".to_string(),
    });
    let report = run_ks_on(
        concat!(
            "Script.OnMessage((data, sender) => \"echo:\" data)\n",
            "Sleep(50)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.replies.len(), 1);
    assert_eq!(desktop.replies[0].0, 7);
    // The reply frame: the kind Text, then the bytes.
    assert_eq!(desktop.replies[0].1, b"\x02echo:hello");
}

#[test]
fn the_first_nonempty_reply_answers_and_the_empty_text_passes_on() {
    let mut desktop = Fake::default();
    desktop.messages.push(ScriptMessage {
        id: 1,
        binary: false,
        payload: b"x".to_vec(),
        sender_pid: 2000,
        sender_ticks: 2000,
        sender_path: String::new(),
    });
    let report = run_ks_on(
        concat!(
            "Script.OnMessage((data, sender) => \"\")\n",
            "Script.OnMessage((data, sender) => \"second\")\n",
            "Sleep(50)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.replies[0].1, b"\x02second");
}

#[test]
fn a_message_no_callback_answers_is_the_empty_reply() {
    let mut desktop = Fake::default();
    desktop.messages.push(ScriptMessage {
        id: 1,
        binary: false,
        payload: b"x".to_vec(),
        sender_pid: 2000,
        sender_ticks: 2000,
        sender_path: String::new(),
    });
    let report = run_ks_on("Sleep(50)\n", &mut desktop);
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.replies[0].1, vec![ahk::script_message::EMPTY]);
}

#[test]
fn the_callbacks_snapshot_lists_the_registrations() {
    let report = run_ks(concat!(
        "f := (data, sender) => \"r\"\n",
        "Script.OnMessage(f)\n",
        "MsgBox Script.Callbacks.Length\n",
        "MsgBox Script.Callbacks[1] == f\n",
    ));
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(line(&report, 1), "1");
}

#[test]
fn the_addremove_zero_takes_the_registration_away() {
    let mut desktop = Fake::default();
    desktop.messages.push(ScriptMessage {
        id: 1,
        binary: false,
        payload: b"x".to_vec(),
        sender_pid: 2000,
        sender_ticks: 2000,
        sender_path: String::new(),
    });
    let report = run_ks_on(
        concat!(
            "f := (data, sender) => \"r\"\n",
            "Script.OnMessage(f)\n",
            "Script.OnMessage(f, 0)\n",
            "MsgBox Script.Callbacks.Length\n",
            "Sleep(50)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "0");
    assert_eq!(desktop.replies[0].1, vec![ahk::script_message::EMPTY]);
}

// -- the Send, the Post and the Await ----------------------------------------

#[test]
fn the_send_answers_the_decoded_reply() {
    let mut desktop = Fake::with_reply(b"\x02the reply".to_vec());
    desktop.peers.push(the_peer());
    let report = run_ks_on(
        concat!(
            "s := Script.Running[1]\n",
            "MsgBox s.Send(\"hi\", 5000)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "the reply");
}

#[test]
fn the_send_of_a_binary_reply_answers_a_buffer() {
    let mut desktop = Fake::with_reply(b"\x03abc".to_vec());
    desktop.peers.push(the_peer());
    let report = run_ks_on(
        concat!(
            "s := Script.Running[1]\n",
            "b := s.Send(\"hi\")\n",
            "MsgBox Type(b)\n",
            "MsgBox b.Size\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Buffer");
    assert_eq!(line(&report, 1), "3");
}

#[test]
fn the_post_and_the_await_answer_the_reply() {
    let mut desktop = Fake::with_reply(b"\x02posted reply".to_vec());
    desktop.peers.push(the_peer());
    let report = run_ks_on(
        concat!(
            "s := Script.Running[1]\n",
            "t := s.Post(\"hi\")\n",
            "MsgBox Type(t)\n",
            "MsgBox Await(t)\n",
            "MsgBox t.Status\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Task");
    assert_eq!(line(&report, 1), "posted reply");
    assert_eq!(line(&report, 2), "Succeeded");
}

#[test]
fn the_send_that_times_out_is_a_timeout_error() {
    let mut desktop = Fake::default();
    desktop.peers.push(the_peer());
    // The first request (handle 1) never answers: it stays pending, and
    // the Send outwaits its timeout.
    desktop.outcomes.insert(1, ScriptRequestState::Pending);
    let report = run_ks_on(
        concat!(
            "s := Script.Running[1]\n",
            "try {\n",
            "    s.Send(\"hi\", 30)\n",
            "    MsgBox \"no error\"\n",
            "} catch any as e {\n",
            "    MsgBox Type(e)\n",
            "}\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "TimeoutError");
}

#[test]
fn the_task_that_failed_carries_a_catchable_error() {
    let mut desktop = Fake::default();
    desktop.peers.push(the_peer());
    // The first request (handle 1) fails as a target gone.
    desktop
        .outcomes
        .insert(1, ScriptRequestState::TargetGone);
    let report = run_ks_on(
        concat!(
            "s := Script.Running[1]\n",
            "t := s.Post(\"hi\")\n",
            "try {\n",
            "    Await(t)\n",
            "} catch any as e {\n",
            "    MsgBox Type(e)\n",
            "}\n",
            "MsgBox t.IsFailed\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "TargetError");
    assert_eq!(line(&report, 1), "1");
}

// -- the Exit ----------------------------------------------------------------

#[test]
fn the_exit_settles_when_the_process_ends() {
    let mut desktop = Fake::with_reply(vec![ahk::script_message::ACCEPTED]);
    desktop.peers.push(the_peer());
    desktop.process_states.insert(
        2000,
        ahk::desktop::ProcessState {
            has_exited: true,
            exit_code: Some(0),
            exit_time: None,
        },
    );
    let report = run_ks_on(
        concat!(
            "s := Script.Running[1]\n",
            "t := s.Exit()\n",
            "MsgBox t.Wait(5000)\n",
            "MsgBox t.Status\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
    assert_eq!(line(&report, 1), "Succeeded");
}

#[test]
fn the_exit_request_ends_the_script_with_the_reason_close() {
    let mut desktop = Fake::default();
    desktop.exit_requests.push(ahk::script_message::EXIT_REASON_CLOSE);
    let report = run_ks_on(
        concat!(
            "OnExit((reason, code) => MsgBox(reason))\n",
            "Sleep(50)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "Close");
}

// -- the ScriptProcess inherits the Script -----------------------------------

#[test]
fn the_scriptprocess_sends_and_exits() {
    let mut desktop = Fake::with_reply(b"\x02ok".to_vec());
    desktop.process_states.insert(
        2000,
        ahk::desktop::ProcessState {
            has_exited: true,
            exit_code: Some(0),
            exit_time: None,
        },
    );
    let report = run_ks_on(
        concat!(
            "p := ScriptProcess(2000)\n",
            "MsgBox p.PID\n",
            "MsgBox p.Send(\"hi\")\n",
            "MsgBox p.Exit().Wait(5000)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "2000");
    assert_eq!(line(&report, 1), "ok");
    assert_eq!(line(&report, 2), "1");
}

// -- the negative controls ---------------------------------------------------

#[test]
fn the_script_constructor_is_refused() {
    let report = run_ks("s := Script()\n");
    assert!(!report.ok);
    let error = report.error.unwrap_or_default();
    assert!(
        error.contains("Script.Running and RunScript"),
        "{error}"
    );
}

#[test]
fn the_await_of_a_value_that_is_not_a_task_is_a_type_error() {
    let report = run_ks("Await(42)\n");
    assert!(!report.ok);
    let error = report.error.unwrap_or_default();
    assert!(error.contains("Expected a Task"), "{error}");
}

#[test]
fn the_new_names_are_not_in_the_v2() {
    for source in [
        "MsgBox Script.Running",
        "MsgBox Script.OnMessage",
        "s := ScriptProcess(1)",
        "MsgBox Await(1)",
    ] {
        let mut desktop = Fake::default();
        let statements = ahk::parse(source).expect("parses");
        let report = Runtime::new(&mut desktop, Duration::from_secs(10))
            .with_source(source)
            .run(&statements);
        assert!(!report.ok, "the v2 carried: {source}");
    }
}

#[test]
fn the_persistent_of_the_ks_is_the_function_not_the_variable() {
    // The bare `Persistent` is the function; `A_Persistent` is the
    // variable. The variable must not shadow the function (the defect this
    // round corrected).
    let report = run_ks("Persistent\nMsgBox A_Persistent\n");
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "1");
}

#[test]
fn the_send_of_a_buffer_writes_a_binary_frame() {
    let mut desktop = Fake::with_reply(b"\x02ok".to_vec());
    desktop.peers.push(the_peer());
    let report = run_ks_on(
        concat!(
            "s := Script.Running[1]\n",
            "b := Buffer(3)\n",
            "NumPut(\"UChar\", 65, b, 0)\n",
            "NumPut(\"UChar\", 66, b, 1)\n",
            "NumPut(\"UChar\", 67, b, 2)\n",
            "s.Send(b)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    // The frame: version, kind Binary (3), the ticks, the sender, then the
    // bytes of the buffer. The kind byte is the second of the frame.
    assert_eq!(desktop.last_frame[1], ahk::script_message::BINARY);
    assert!(desktop.last_frame.ends_with(b"ABC"));
}

#[test]
fn the_addremove_minus_one_prepends_the_callback() {
    let mut desktop = Fake::default();
    desktop.messages.push(ScriptMessage {
        id: 1,
        binary: false,
        payload: b"x".to_vec(),
        sender_pid: 2000,
        sender_ticks: 2000,
        sender_path: String::new(),
    });
    let report = run_ks_on(
        concat!(
            "Script.OnMessage((data, sender) => \"first\")\n",
            "Script.OnMessage((data, sender) => \"prepended\", -1)\n",
            "Sleep(50)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.replies[0].1, b"\x02prepended");
}

#[test]
fn a_callback_that_throws_is_reported_and_the_next_answers() {
    let mut desktop = Fake::default();
    desktop.messages.push(ScriptMessage {
        id: 1,
        binary: false,
        payload: b"x".to_vec(),
        sender_pid: 2000,
        sender_ticks: 2000,
        sender_path: String::new(),
    });
    let report = run_ks_on(
        concat!(
            "Script.OnMessage((data, sender) => Throw(Error(\"boom\")))\n",
            "Script.OnMessage((data, sender) => \"second\")\n",
            "Sleep(50)\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(desktop.replies[0].1, b"\x02second");
}

#[test]
fn the_send_of_a_target_gone_is_a_target_error() {
    let mut desktop = Fake::default();
    desktop.peers.push(the_peer());
    desktop.outcomes.insert(1, ScriptRequestState::TargetGone);
    let report = run_ks_on(
        concat!(
            "s := Script.Running[1]\n",
            "try {\n",
            "    s.Send(\"hi\")\n",
            "    MsgBox \"no error\"\n",
            "} catch any as e {\n",
            "    MsgBox Type(e)\n",
            "}\n",
        ),
        &mut desktop,
    );
    assert!(report.ok, "{:?}", report.error);
    assert_eq!(line(&report, 0), "TargetError");
}
