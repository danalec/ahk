//! The contract of the AHK_H, and the two gates that see it.
//!
//! The table `crates/ahk/reference/ahk-h.surface.tsv` is generated from the
//! two releases by `scripts/measure-ahk-h.py`, and this file is what pins
//! the state of every row: the row is in the surface of its dialect, the
//! plain dialect does not see the additions of the fork, and the count of
//! the surface of each gate is the count of its base plus the rows that are
//! for it.

use ahk::{dialect, h, surface};

/// The rows of the contract: the kind, the name and the dialect of each.
fn the_rows() -> Vec<(String, String, String)> {
    let mut rows = Vec::new();
    for line in h::SURFACE.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') || line.starts_with("kind\t") {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(
            fields.len(),
            4,
            "a row of the contract has four fields: {line}"
        );
        rows.push((
            fields[0].to_string(),
            fields[2].to_string(),
            fields[3].to_string(),
        ));
    }
    rows
}

/// Whether the dialect sees the row of the contract.
fn sees(only: &str, dialect: &str) -> bool {
    only == "both" || only == dialect
}

#[test]
fn every_row_of_the_contract_is_in_the_surface_of_its_dialect() {
    for (kind, name, only) in the_rows() {
        for (gate, dialect) in [("h1", dialect::h1()), ("h2", dialect::h2())] {
            if !sees(&only, gate) {
                continue;
            }
            let entries = surface::entries_of(dialect);
            let entry = entries
                .iter()
                .find(|entry| entry.name.eq_ignore_ascii_case(&name))
                .unwrap_or_else(|| panic!("the name {name} is not in the surface of {gate}"));
            assert_eq!(
                entry.kind.as_str(),
                kind,
                "the kind of {name} in the surface of {gate}"
            );
        }
    }
}

#[test]
fn the_plain_dialects_do_not_see_the_additions_of_their_gate() {
    // The guardrail of the plan: the surfaces of the v1 and of the v2 stay
    // pure. The v2 does not see a row of the h2 (nor one of both), and the
    // v1 does not see a row of the h1 (nor one of both). A name that the
    // fork adds to the v2 and that the v1 already has -- `Progress`,
    // `EnvUpdate` -- is a name of the v1, and it is not an addition of the
    // fork to it.
    for (plain, dialect, gate_of_the_additions) in [
        ("v1", dialect::v1(), "h1"),
        ("v2", dialect::v2(), "h2"),
    ] {
        let additions: Vec<String> = the_rows()
            .into_iter()
            .filter(|(_, _, only)| sees(only, gate_of_the_additions))
            .map(|(_, name, _)| name.to_lowercase())
            .collect();
        for entry in surface::entries_of(dialect) {
            assert!(
                !additions.contains(&entry.name.to_lowercase()),
                "the name {} of the AHK_H is in the surface of the {plain}",
                entry.name
            );
        }
    }
}

#[test]
fn the_surface_of_a_gate_is_its_base_plus_the_rows_of_the_gate() {
    for (gate, base, dialect) in [
        ("h1", dialect::v1(), dialect::h1()),
        ("h2", dialect::v2(), dialect::h2()),
    ] {
        let rows = the_rows()
            .into_iter()
            .filter(|(_, _, only)| sees(only, gate))
            .count();
        let base_count = surface::entries_of(base).len();
        let gate_count = surface::entries_of(dialect).len();
        assert_eq!(
            gate_count,
            base_count + rows,
            "the surface of {gate} is the surface of its base and the rows of the contract"
        );
    }
}

#[test]
fn the_state_of_every_row_is_a_value_an_export_a_name_that_is_no_name_or_the_pending_reason() {
    // A row that the base of the gate does not answer is pending, and a row
    // that the base answers -- a name the fork adds to the v2 and the v1
    // already has -- is a value of the base. The values added in the phase
    // H3 are `Struct` and `sizeof`, and then the handles: `Alias`, `GetVar`,
    // `FindFunc` and `FindLabel` under both gates.
    //
    // The rows of kind `function` of the phase H5 are neither: they are
    // **exported by the binary and are not functions of a script** -- the two
    // binaries refuse the direct call of them, and the tree answers them as
    // the members of the control object of `AhkExported()`. That is the state
    // the contract gives them (`surface::State::Exported`), and it is not a
    // refusal: the machine does answer the name.
    let mut values = Vec::new();
    let mut exported = Vec::new();
    let mut no_names = Vec::new();
    let mut pending = Vec::new();
    for (kind, name, only) in the_rows() {
        for (gate, dialect) in [("h1", dialect::h1()), ("h2", dialect::h2())] {
            if !sees(&only, gate) {
                continue;
            }
            let entries = surface::entries_of(dialect);
            let entry = entries
                .iter()
                .find(|entry| entry.name.eq_ignore_ascii_case(&name))
                .unwrap();
            match entry.state {
                surface::State::Value => values.push(format!("{gate}:{name}")),
                surface::State::Pending(reason) => {
                    // The row is to do, and the reason of the contract is the
                    // measured divergence between the two releases and the
                    // tree: a row that is pending without it would hide one.
                    assert!(
                        reason.contains("measured on the two releases"),
                        "the row {gate}:{name} is pending without its measured reason: {reason}"
                    );
                    pending.push(format!("{gate}:{name}"));
                }
                surface::State::Exported(reason) => {
                    // The state is the one of the phase H5: the name is
                    // exported by the binary and is not a function of a
                    // script, which is what the two binaries answer.
                    assert!(
                        reason.contains("exported by the binary")
                            && reason.contains("not a function of a script"),
                        "the name {name} of {gate} is exported for another reason: {reason}"
                    );
                    exported.push(format!("{gate}:{name}"));
                }
                surface::State::NotAName(reason) => {
                    // The name is no name of the fork: the two releases have
                    // no function, no command and no directive of it, and the
                    // tree answers it the way they do. The reason of the
                    // contract is that measured answer.
                    assert!(
                        reason.contains("measured on the two releases"),
                        "the row {gate}:{name} is no name of the fork without its measured reason: {reason}"
                    );
                    no_names.push(format!("{gate}:{name}"));
                }
                surface::State::Refusal(reason) => {
                    panic!("the name {name} of {gate} is refused: {reason}")
                }
            }
            assert_eq!(entry.kind.as_str(), kind);
        }
    }
    // The numbers of this round, measured on the tree: 231 rows across the
    // two gates, of which 191 are values, 32 are exported by the binary, 4
    // are no names of the fork and 4 are pending.
    //
    // The values are the names of the phase H1 that both gates carry, the
    // handles of H3 (`Struct`, `sizeof`, `Alias`, `GetVar`, `FindFunc`,
    // `FindLabel`) with the two variables of the handles under both gates
    // (`A_ScriptStruct` and `A_GlobalStruct`, which answer a handle of the
    // tree and not the address of the `g_script` and of the `g` of the
    // fork), the native calls of H4 under both gates (`DynaCall`,
    // `MCodeH`, `#DllImport` and `ComObjDll`), the archive of H6
    // under both gates (`SevenZip`, `UnZip`, `UnZipBuffer`,
    // `UnZipRawMemory`, `ZipAddBuffer`, `ZipAddFile`, `ZipAddFolder`,
    // `ZipCloseBuffer`, `ZipCloseFile`, `ZipCreateBuffer`, `ZipCreateFile`,
    // `ZipInfo`, `ZipOptions`, `ZipRawMemory`, with `ZipCompressionLevel`
    // under the h1 and `A_ZipCompressionLevel` under the h2) and the cipher
    // of H6 under both gates (`CryptAES`, the AES of the CryptoAPI of the
    // machine), the dump of H6 under both gates (`ObjDump` and `ObjLoad`),
    // the names of H5 under the h2 (`A_ThreadID`, `A_ArgsMap` and
    // `A_MainThreadID`), the resources of H7 under both gates (`ResExist`,
    // `ResGet`, `ResPut`, `ResPutFile` and `ResDelete`) with the variables of
    // H7 (`A_ModuleHandle` under both gates, `A_IsMini` and `A_MemoryModule`
    // under the h1), the memory module of H7 under both gates
    // (`MemoryLoadLibrary`, `MemoryGetProcAddress`, `MemoryFreeLibrary`,
    // `MemoryFindResource`, `MemorySizeofResource`, `MemoryLoadResource`
    // and `MemoryLoadString`) and `ResourceLoadLibrary` under the h1, the
    // two directives of the targets under the h2
    // (`#TargetWindowError` and `#TargetControlError`), the names of the v2
    // alone, and the rows the base of a gate already answers.
    //
    // The round before this one counted 186 values: the ones of the round
    // before that, plus `AhkThread`
    // under the h1 -- the release of the v1-H answers it as a function of a
    // script, the library being in the resources of the executable
    // (measured) -- and plus `NewThread` under the h2, which the release of
    // the v2-H reads as a variable that has no value and which the tree
    // answers itself; and plus the three names that the decision D6 made
    // callable: `ObjShare` under both gates and `ThreadObj` under the h2,
    // which the releases answer as functions of a script (measured); and
    // plus `SplashImage` under the h2, which this round carried: the release
    // of the v2-H answers the name as a `Func` of the library of the
    // resources, and the tree answers the calls the way the release does
    // (`crates/ahk/tests/h_splash_image.rs` pins the answers); and plus
    // `#UseStdLib` under the h2, which this round carried: the release loads
    // a script that carries it bare, with `On`, with `Off` and with a value
    // that is none of them, and the tree reads the line
    // (`crates/ahk/tests/h_directives.rs` pins the load); and plus
    // `#CriticalObjectSleepTime` under the h2, which this round carried: the
    // release loads a script that carries it bare, with `1` and with a value
    // that is no number, and the tree reads the line; and plus
    // `#CriticalObjectTimeOut` under the h2, which this round carried the
    // same way; and plus `CriticalSection` under both gates, which this
    // round carried: both releases answer the name as a function of a
    // script, and the tree answers the address of a critical section of the
    // machine (`crates/ahk/tests/h_critical_section.rs` pins the answers).
    //
    // The 191 values are the ones of the round before, plus `Macro` under
    // the h2, which this round carried: a read of a name inside an
    // expression of a macro answers the global of the name, a name that the
    // macro writes is read as the empty text, and the writes reach the
    // caller (`crates/ahk/tests/h2_macro_reads.rs` pins the fourteen probes
    // `x-macro-*` of `scripts/contract-close-probes`); plus `CriticalObject`
    // under both gates, which this round carried: both releases answer the
    // name as a function of a script, the call answers an object that takes a
    // critical section of the machine around every access of the members of
    // the object it wraps, the modes 1 and 2 answer the two numbers of the
    // object and of the section, the mode 3 and the two numbers answer an
    // object, no argument answers a new object, and the counter of the page
    // -- four threads of one million increments each on the releases, which
    // answer 4000000, and sixteen threads of 250 000 increments each on the
    // tree under the h1, which answer the same total -- keeps the total of
    // its increments (`crates/ahk/tests/h_critical_object.rs` pins the
    // answers); and plus
    // `CreateScript` under both gates, which this round carried: both
    // releases answer the name as a function of a script, a text is answered
    // with a line break after every line of it, and a span of two labels and
    // a function are read from the file of the script and from the files it
    // includes (`crates/ahk/tests/h_create_script.rs` pins the answers).
    //
    // The 32 rows that are exported by the binary are the names of the phase
    // H5 that neither binary answers as a function of a script: the exports
    // of the module (`ahkFunction`, `ahkPostFunction`, `ahkExec`,
    // `addScript`, `addFile`, `ahkassign`, `ahkgetvar`, `ahkLabel`,
    // `ahkPause`, `ahkReady`, `ahkTerminate`, `ahkReload`, `ahkdll`,
    // `ahktextdll`, `ahkExecuteLine`, `ahkFindFunc`, `ahkFindLabel` and
    // `ahkisunicode`) and the library script of the fork that was not made
    // callable (`DynaRun`). The tree answers the measured ones as the
    // members of the control object of `AhkExported()` and of the object of
    // a thread, and the direct call of each of them is refused the way the
    // v1-H refuses it at the load.
    //
    // The four rows that are no names of the fork were measured on the two
    // releases and on the tree (`scripts/contract-close-probes`, the answers
    // of the releases and of the tree are the files beside the probes), and
    // the state of the contract says what the machines answer:
    //
    // * `WinApi` under both gates. The v1-H refuses the call at the load
    //   with "Call to nonexistent function." and the command with "This line
    //   does not contain a recognized action."; the v2-H reads the name as a
    //   variable that was never assigned ("This variable has not been
    //   assigned a value. Specifically: global WinApi", with the warning of
    //   the load beside it) and refuses the command with "Function calls
    //   require a space or "("." The tree answers the same four refusals --
    //   its text of the read of the v2 is the one of the v2.0.33, "This
    //   global variable has not been assigned a value.", where the fork
    //   writes no "global" -- and the page documents only
    //   `OutputVar := Function(Arg1, Arg2, ...)`: a name of the table called
    //   directly, which both releases and the tree answer
    //   (`IsWindowVisible(0)` is 0 in the four of them).
    // * `SetNumScrollCapsLockState` under the h1. The v1-H refuses the call
    //   at the load with "Call to nonexistent function." and the command
    //   with "This line does not contain a recognized action."; its page is
    //   the page of `SetCapsLockState`, `SetNumLockState` and
    //   `SetScrollLockState`. The tree answers the same two refusals.
    // * `#AllowSameLineComments` under the h1. The v1-H refuses the directive
    //   at the load with "This line does not contain a recognized action."
    //   (its page says that the directive was removed in v1.1.09), and the
    //   tree refuses it with the same text.
    //
    // No row of the contract is pending: phase E0 of `docs/design/ahk2exe-design.md`
    // carried `BinRun`, `ResDllCreate`, and `DynaRun` under both `h1` and `h2`
    // gates in `crate::h::run` over `crate::h::pe_write`.
    assert_eq!(
        (values.len(), exported.len(), no_names.len(), pending.len()),
        (197, 30, 4, 0),
        "the values are {values:?}, the exported are {exported:?}, the names that are no names of the fork are {no_names:?}, the pending are {pending:?}"
    );
    let mut the_no_names = no_names.clone();
    the_no_names.sort();
    assert_eq!(
        the_no_names,
        [
            "h1:#AllowSameLineComments",
            "h1:SetNumScrollCapsLockState",
            "h1:WinApi",
            "h2:WinApi",
        ],
        "the rows that are no names of the fork"
    );
    assert!(
        pending.is_empty(),
        "the rows that are to do: {pending:?}"
    );
}
