//! The embedding of the AHK_H: the C ABI of the two forks, and the exports
//! this tree answers.
//!
//! The fork's reason to exist is the dll and the COM embedding; the tree's
//! reason is the interpreter. The phase H8 of the plan
//! ([docs/dialects/ahk-h-dialect.md](../../../docs/dialects/ahk-h-dialect.md)) is the
//! embedding, and this crate is its second round: **the exports with an
//! instance of a script, and the table of the threads**. The first round
//! measured the export tables of the two releases and contracted them; the
//! probes of `scripts/h8-probes` called the exports of the two releases and
//! measured what each one answers, and [`exports`] carries those answers.
//!
//! # What is here
//!
//! - [`pe`] -- the reader of a PE image: the export table, the machine and
//!   the version resource of a binary, read out of the file.
//! - [`contract`] -- what was measured on the binaries of the fork: every
//!   export with its ordinal and its signature, the COM classes with their
//!   GUIDs, and what this crate does with each one.
//! - [`instance`] -- an instance of a script: the record of a thread of the
//!   machine with a runtime and a desktop of its own, and the asks the
//!   exports make of it.
//! - [`threads`] -- the table of the threads: the ids the host gets, the id
//!   that names the thread of the process, and what an id that names no
//!   thread answers.
//! - [`exports`] -- the C ABI of the two shapes, and the rules that answer
//!   what the releases answer.
//! - [`refusal`] -- why an export refused: the reason the crate keeps where
//!   the fork hangs the caller or faults in it.
//!
//! # What is not here
//!
//! The COM server, the Mini build, the packaging of Ahk2Exe and the two
//! MinHook exports are not carried; [`contract`] says why for each one.
//! `ahkFindFunc` and `ahkFindLabel` are not exported either: they answer the
//! address of a `Func` and of a `Label` of the fork's C++, and the handles
//! the tree answers instead (the decision D2) are made inside the language
//! crate.

pub mod com;
pub mod contract;
pub mod exports;
pub mod instance;
pub mod pe;
pub mod refusal;
pub mod threads;
