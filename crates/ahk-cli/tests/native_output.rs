// SPDX-License-Identifier: AGPL-3.0-only
//! The place of a value that a native call writes into, against the machine
//! of the runner.
//!
//! The callee writes eight bytes into the place of a value of thirty-two
//! bits, and a place of four bytes that it writes eight bytes into is a
//! place that is not there: the call faults with an access violation, and
//! the script is told that an exception was thrown.
//!
//! The call of the case is the one of a real user: the `NetGroupEnum` of
//! the netapi32 takes seven parameters, and the seventh is the address of a
//! value of thirty-two bits (`ahk-scripts-v2`, `NetworkManagement`).
//!
//! Measured on the binary of the official v2.0.33: the call answers the
//! status of the machine, and it does not fault.

#![cfg(target_os = "windows")]

mod json_doc;

use json_doc::Json;
use std::io::Write;
use std::process::{Command, Stdio};

/// The runner, as it was built.
const RUNNER: &str = env!("CARGO_BIN_EXE_ahk");

/// Run a script and answer with the report and the text of it.
fn run(source: &str) -> (Json, String) {
    let mut child = Command::new(RUNNER)
        .arg("--auto-ok")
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

/// The native call of the corpus does not fault.
///
/// The place of the seventh parameter is a value of thirty-two bits, and the
/// callee writes into it. The tree answers the status of the machine.
#[test]
fn a_native_call_writes_into_the_place_of_a_value_without_faulting() {
    let (report, text) = run(concat!(
        "#DllLoad \"netapi32.dll\"\n",
        "status := DllCall(\"netapi32\\NetGroupEnum\", \"WStr\", \"dc.contoso.com\"\n",
        "    , \"UInt\", 1\n",
        "    , \"Ptr*\", &buf := 0\n",
        "    , \"UInt\", -1\n",
        "    , \"UInt*\", &read := 0\n",
        "    , \"UInt*\", &total := 0\n",
        "    , \"UInt*\", 0\n",
        "    , \"UInt\")\n",
    ));
    assert!(report.boolean("ok"), "the call faulted: {text}");
}
