//! The table of the threads: the ids the host gets, and what an id that
//! names no thread answers.
//!
//! The v2 model of the fork names threads by id, and the table `g_ahkThreads`
//! is what an id is looked up in. This is the table of the crate:
//!
//! - **the ids the host gets** count from 1, and `NewThread` answers the id
//!   of the thread it started -- 0 when it did not start one, the answer the
//!   release of the v2-H gives for a script that does not load;
//! - **the id 0** addresses the thread of the process that loaded the
//!   library: the first instance the host started ([`THE_ID_OF_THE_PROCESS`]);
//! - **an id that names no thread** is an id the table does not hold, and the
//!   exports answer what the release answers for it;
//! - **a thread that ended** stays in the table: its id keeps naming it, and
//!   the exports answer what the release answers for a thread that ended.
//!
//! Measured on the release of the v2-H (`scripts/h8-probes`, 2026-12-06,
//! through the launcher of `scripts/h5-threads-probes`, every run
//! `violations=0`): an id that names no thread and a thread that ended
//! answer the same -- `ahkReady` 0, `ahkgetvar` the empty text, `ahkassign`
//! -1, `ahkExec` 0, `ahkLabel` 0, `ahkPause` 0, `ahkFindFunc` and
//! `ahkFindLabel` 0, `addScript` 0, `ahkExecuteLine` 0 -- and `ahkFunction`
//! and `ahkPostFunction` **fault in the caller**. With no thread in the table
//! at all, every export of the release faults.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use ahk::h::threads::live::TheScript;

use crate::instance::AnInstance;

/// The id that addresses the thread of the process that loaded the library:
/// the first instance the host started.
pub const THE_ID_OF_THE_PROCESS: u32 = 0;

/// The instances the host started, in the order it started them.
static THE_TABLE: RwLock<Vec<Arc<AnInstance>>> = RwLock::new(Vec::new());

/// The id of the next instance. The ids count from 1: the id 0 is the thread
/// of the process that loaded the library, and `NewThread` answers 0 when it
/// started nothing.
static THE_NEXT_ID: AtomicU32 = AtomicU32::new(1);

/// One start at a time: the first instance of a process makes the record of
/// the thread of the process, and two starts that race for it would each
/// replace the record of the other.
static THE_STARTING: Mutex<()> = Mutex::new(());

/// The instances of the table.
fn the_table() -> Vec<Arc<AnInstance>> {
    THE_TABLE
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

/// Start an instance of a text, and answer it.
pub fn start_an_instance_of_a_text(
    text: &str,
    dialect: &'static str,
    title: &str,
) -> Result<Arc<AnInstance>, String> {
    start(
        TheScript {
            text: text.to_string(),
            is_file: false,
            args: Vec::new(),
            title: title.to_string(),
        },
        dialect,
        title,
    )
}

/// Start an instance of a file, and answer it.
pub fn start_an_instance_of_a_file(
    path: &str,
    dialect: &'static str,
    title: &str,
) -> Result<Arc<AnInstance>, String> {
    start(
        TheScript {
            text: path.to_string(),
            is_file: true,
            args: Vec::new(),
            title: title.to_string(),
        },
        dialect,
        title,
    )
}

/// Start an instance of a script with the parameters of its command line,
/// and answer it.
pub fn start_an_instance(
    script: TheScript,
    dialect: &'static str,
    title: &str,
) -> Result<Arc<AnInstance>, String> {
    start(script, dialect, title)
}

fn next_thread_id() -> u32 {
    loop {
        let current = THE_NEXT_ID.load(Ordering::Relaxed);
        let assigned = if current == 0 { 1 } else { current };
        let next = assigned.checked_add(1).filter(|&n| n != 0).unwrap_or(1);
        if THE_NEXT_ID
            .compare_exchange_weak(current, next, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            return assigned;
        }
    }
}

fn start(
    script: TheScript,
    dialect: &'static str,
    title: &str,
) -> Result<Arc<AnInstance>, String> {
    let _one_at_a_time = THE_STARTING
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let first = the_table().first().cloned();
    let record = match &first {
        None => AnInstance::the_first_record(),
        Some(first) => AnInstance::another_record(first.the_record(), title),
    };
    // The flag that says the lines of the top level of the script have run:
    // the desktop of the instance sets it when the run enters the loop that
    // stays alive.
    let stays_alive = Arc::new(AtomicBool::new(false));
    let ready_signal = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let join_handle = AnInstance::run_the_script(
        record.clone(),
        script,
        dialect,
        stays_alive.clone(),
        ready_signal.clone(),
    )?;
    if let Err(reason) = AnInstance::wait_for_the_script_to_start(&record) {
        record.ask_it_to_stop();
        let _ = join_handle.join();
        return Err(reason);
    }
    AnInstance::wait_until_the_top_level_ran(&record, &stays_alive, &ready_signal);
    let id = next_thread_id();
    let instance = AnInstance::new(id, record, dialect, title, stays_alive, join_handle);
    {
        let mut table = THE_TABLE.write().unwrap_or_else(|error| error.into_inner());
        for existing in table.iter() {
            existing.join_if_finished();
        }
        if dialect == "h1" {
            let mut idx = 0usize;
            table.retain(|existing| {
                let keep = idx == 0 || existing.it_runs() || existing.the_dialect() != "h1";
                idx += 1;
                keep
            });
        }
        table.push(instance.clone());
    }
    Ok(instance)
}

/// The instance an id names; nothing when the id names no thread of the
/// table. The id 0 names the first instance the host started.
pub fn the_instance_of(id: u32) -> Option<Arc<AnInstance>> {
    let table = THE_TABLE.read().unwrap_or_else(|error| error.into_inner());
    if id == THE_ID_OF_THE_PROCESS {
        return table.first().cloned();
    }
    table.iter().find(|instance| instance.id() == id).cloned()
}

/// The instance of the thread of the process that loaded the library: the
/// first one the host started.
pub fn the_primary() -> Option<Arc<AnInstance>> {
    the_instance_of(THE_ID_OF_THE_PROCESS)
}

/// The instance the host started last. The exports of the v1-H take no id of
/// a thread, and they act on this one: measured on the release, a second
/// `ahkdll` starts another instance and the exports act on the last one
/// started.
pub fn the_last_started() -> Option<Arc<AnInstance>> {
    THE_TABLE
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .last()
        .cloned()
}

/// The ids of the instances of the table, in the order they were started.
pub fn the_ids() -> Vec<u32> {
    the_table().iter().map(|instance| instance.id()).collect()
}

/// Whether any script thread in the table is still running (`DllCanUnloadNow` guard).
pub fn has_live_threads() -> bool {
    let table = THE_TABLE.read().unwrap_or_else(|error| error.into_inner());
    table.iter().any(|instance| instance.it_runs())
}
