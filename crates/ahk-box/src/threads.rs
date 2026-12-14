//! The threads of the AHK_H on every desktop.
//!
//! A thread of `AhkThread` or of `NewThread` runs a whole script on a real
//! thread of the machine, in the process of the script that made it. The
//! desktop of the thread is made by a factory the desktop gives: the factory
//! runs on the thread of the machine, so the desktop is made there and does
//! not cross a thread. The record of the thread is what the other threads
//! read and ask, and it is the one the runtime of the thread serves at its
//! points of interruption.

use std::sync::Arc;

use ahk::h::threads::live::{TheScript, TheThread};

use crate::workers::DesktopFactory;

/// Start a thread of the AHK_H that runs the script of the record, on a
/// thread of the machine with a desktop of its own.
pub fn start(
    factory: DesktopFactory,
    thread: Arc<TheThread>,
    script: TheScript,
    dialect: &'static str,
) -> Result<(), String> {
    let number = thread.number;
    ahk::runtime::enable_shared_cell_multithreading();
    std::thread::Builder::new()
        .name(format!("ahk-h-thread-{number}"))
        .spawn(move || {
            let mut desktop = factory();
            ahk::h::threads::live::run_the_thread(desktop.as_mut(), thread, script, dialect);
        })
        .map_err(|error| format!("the machine did not start the thread: {error}"))?;
    Ok(())
}
