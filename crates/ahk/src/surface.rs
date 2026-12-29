//! The surface of AutoHotkey v2.0.19, and where every name of it stands
//! in this tree.
//!
//! The plan of the project asks for a command that prints this table: it
//! turns "what is missing" from an opinion into a number. The surface of
//! v2.0.19 was read out of the binary of AutoHotkey64.exe, and the table
//! of it is here; the state of a name is what this tree does with it.
//!
//! A name is carried when the tree answers it. The answer may be a value
//! or the reason the tree cannot give one, and a name that is shaped for
//! Windows is carried the same way. A name that the tree does not answer
//! at all is pending, and the pending table is where the names that are
//! to do are written down.
//!
//! The module does no I/O: the tables are read when the crate is
//! compiled, and the caller prints what is found here.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::builtins;
use crate::classes;
use crate::dialect::Dialect;

/// The surface of v2.0.19, read out of the binary of AutoHotkey64.exe.
pub const SURFACE_V2: &str = include_str!("../reference/ahk-v2.0.34.surface.tsv");

/// The names of v2 that this tree does not carry yet.
pub const PENDING_V2: &str = include_str!("../reference/ahk-v2.0.34.pending.tsv");

/// The surface of v1.1.37.02, read out of the binary of AutoHotkeyU64.exe.
pub const SURFACE_V1: &str = include_str!("../reference/ahk-v1.1.37.02.surface.tsv");

/// The names of v1 that this tree does not carry yet.
pub const PENDING_V1: &str = include_str!("../reference/ahk-v1.1.37.02.pending.tsv");

/// The surface of AutoIt v3.3.18.0, measured from official Au3Check.dat.
pub const SURFACE_AU3: &str = include_str!("../reference/au3-3.3.18.0.surface.tsv");

/// The names of AutoIt v3.3.18.0 that this tree does not carry yet.
pub const PENDING_AU3: &str = include_str!("../reference/au3-3.3.18.0.pending.tsv");

/// The reason of a name that is not carried and that the pending table
/// does not name.
const NOT_CARRIED: &str = "this runtime does not carry that name yet.";

/// The reason of a method of a class that this runtime does not have.
const NO_CLASS: &str = "this runtime does not carry that class yet.";

/// What a name of v2 is.
///
/// The kind is the record of the reference: v2 keeps its names in two
/// tables, and the kind of a row says which one it came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A command: a name the script writes without parentheses.
    Command,
    /// A function: a name the script writes with parentheses.
    Function,
    /// A built-in variable: `A_ScriptDir` and the rest.
    Variable,
    /// A method of a class type.
    Method,
    /// A class type: a name that a script reads as the class.
    Class,
    /// A directive of the script: `#NoEnv`, `#include`, etc.
    Directive,
    /// A built-in macro of AutoIt: `@CRLF`, `@error`, etc.
    Macro,
    /// An `Opt` / `AutoItSetOption` setting key of AutoIt.
    Option,
}

impl Kind {
    /// The name of the kind, as the table of v2 spells it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Command => "command",
            Kind::Function => "function",
            Kind::Variable => "variable",
            Kind::Method => "method",
            Kind::Class => "class",
            Kind::Directive => "directive",
            Kind::Macro => "macro",
            Kind::Option => "option",
        }
    }

    /// The kind of a row of the table.
    fn of(text: &str) -> Kind {
        match text {
            "command" => Kind::Command,
            "function" => Kind::Function,
            "variable" => Kind::Variable,
            "class" => Kind::Class,
            "directive" => Kind::Directive,
            "macro" => Kind::Macro,
            "option" => Kind::Option,
            _ => Kind::Method,
        }
    }
}

/// Where a name of v2 stands in this tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// The tree answers the name with a value.
    Value,
    /// The tree carries the name and refuses it: the reason is the one of
    /// the handler that refuses it.
    Refusal(&'static str),
    /// The name is exported by the binary of the fork and is not a function
    /// of a script: neither binary answers the direct call of it, and the
    /// tree answers what the control object of `AhkExported()` answers. It
    /// is not a refusal -- the machine does answer the name -- and it is not
    /// a name to do.
    Exported(&'static str),
    /// The name is no name of the fork: measured on the two binaries, the
    /// fork has no function, no command and no directive of it, and the tree
    /// answers it the way they do. It is not a name to do -- there is nothing
    /// to carry -- and it is not the refusal of a name the tree carries: the
    /// reason is the measured answer of the two binaries and of the tree.
    NotAName(&'static str),
    /// The tree does not carry the name yet: the reason is the one of the
    /// pending table.
    Pending(&'static str),
}

impl State {
    /// The state as the runner prints it: the word of the state, and the
    /// reason when there is one.
    pub fn text(&self) -> String {
        match self {
            State::Value => "value".to_string(),
            State::Refusal(reason) => format!("refusal: {reason}"),
            State::Exported(reason) => format!("exported: {reason}"),
            State::NotAName(reason) => format!("not a name of the fork: {reason}"),
            State::Pending(reason) => format!("pending: {reason}"),
        }
    }
}

/// A name of v2 and where it stands in this tree.
#[derive(Clone, Debug)]
pub struct Entry {
    /// What the name is.
    pub kind: Kind,
    /// The class a method belongs to, empty for the names that are not
    /// methods.
    pub class: &'static str,
    /// The name, as v2 spells it.
    pub name: &'static str,
    /// Where the name stands in this tree.
    pub state: State,
}

impl Entry {
    /// The name as v2 spells it in the documentation: a method carries the
    /// class of its row, because v2 spells the same name in two classes
    /// and the two are two places.
    pub fn full_name(&self) -> String {
        if self.class.is_empty() {
            self.name.to_string()
        } else {
            format!("{}.{}", self.class, self.name)
        }
    }

    /// The line of the report: the name, the kind and the state.
    pub fn line(&self) -> String {
        format!(
            "{} {} {}",
            self.full_name(),
            self.kind.as_str(),
            self.state.text()
        )
    }
}

/// The counts of the states of the surface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Summary {
    /// The dialect that the surface is the surface of.
    pub dialect: &'static str,
    /// The entries of the table: one for every row of it.
    pub total: usize,
    /// The entries the tree answers with a value.
    pub values: usize,
    /// The entries the tree carries and refuses.
    pub refusals: usize,
    /// The entries that are exported by the binary of the fork and are not
    /// functions of a script: the tree answers them as the members of the
    /// control object of `AhkExported()`.
    pub exported: usize,
    /// The entries that are no names of the fork: neither binary of the fork
    /// answers them, and the tree answers them the way they do.
    pub not_a_name: usize,
    /// The entries the tree does not carry yet.
    pub pending: usize,
}

impl Summary {
    /// The counts as a sentence: the number is the point of the command.
    ///
    /// The sentence of the dialects that carry no exported name is the one
    /// it has always been, and the count of the exported names is added
    /// only when there is one.
    pub fn text(&self) -> String {
        let mut text = format!(
            "the surface of {} has {} entries: {} answer with a value, {} are refused, {} are pending.",
            self.dialect, self.total, self.values, self.refusals, self.pending
        );
        if self.exported > 0 {
            text.push_str(&format!(
                " {} are exported by the binary and are not functions of a script.",
                self.exported
            ));
        }
        if self.not_a_name > 0 {
            text.push_str(&format!(
                " {} are no names of the fork: neither binary answers them, and this runtime answers them the same way.",
                self.not_a_name
            ));
        }
        text
    }
}

/// Every name of v2, with the state of each one in this tree.
///
/// The table of v2 is the list of the names, and the tree is asked about
/// each one: a command and a function are in the built-in table, a
/// variable is in the table of the built-in variables, and a method is in
/// the class that owns it.
pub fn entries() -> Vec<Entry> {
    entries_of(crate::dialect::v2())
}

/// Every name of the dialect, with the state of each one in this tree.
///
/// The table of the dialect is the list of its names, and the tree is
/// asked about each one: a command and a function are in the table of the
/// built-ins of the dialect, a variable is in the table of the built-in
/// variables, and a method is in the class that owns it.
pub fn entries_of(dialect: &'static dyn Dialect) -> Vec<Entry> {
    let (surface, pending) = dialect.tables();
    // The rows a dialect adds to the table of the v2.0.19 come after it: the
    // `ks` dialect carries the rows of the extensions of KeySharp there, and
    // the dialects of the AHK carry none.
    let extension = dialect.the_extension_rows();
    rows(surface)
        .into_iter()
        .chain(rows_of_the_extension(extension, dialect))
        .map(|row| {
            let kind = Kind::of(row[0]);
            let (class, name) = (row[1], row[2]);
            Entry {
                kind,
                class,
                name,
                state: state_of(dialect, kind, class, name, pending),
            }
        })
        .collect()
}

pub fn summary(entries: &[Entry]) -> Summary {
    summary_of(entries, crate::dialect::v2())
}

/// The counts of the states of the surface of the dialect.
pub fn summary_of(entries: &[Entry], dialect: &'static dyn Dialect) -> Summary {
    let mut summary = Summary {
        dialect: dialect.name(),
        total: entries.len(),
        values: 0,
        refusals: 0,
        exported: 0,
        not_a_name: 0,
        pending: 0,
    };
    for entry in entries {
        match entry.state {
            State::Value => summary.values += 1,
            State::Refusal(_) => summary.refusals += 1,
            State::Exported(_) => summary.exported += 1,
            State::NotAName(_) => summary.not_a_name += 1,
            State::Pending(_) => summary.pending += 1,
        }
    }
    summary
}

/// The rows of a table, without the comments and without the line of
/// column names.
///
/// The surface table has a line of column names and the pending table has
/// none, so the column names are skipped where they are.
fn rows(table: &'static str) -> Vec<Vec<&'static str>> {
    let mut out: Vec<Vec<&'static str>> = Vec::new();
    for line in table.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&'static str> = line.split('\t').collect();
        if fields[0] == "kind" {
            continue;
        }
        out.push(fields);
    }
    out
}

/// The rows of the table of an extension that the dialect sees.
///
/// The table of an extension may carry a fourth column with the dialect
/// the row is for (`h1`, `h2` or `both`), because the two gates of the
/// AHK_H share one contract: a row that names another dialect is not in
/// the surface of this one. A table without the column is for every
/// dialect that reads it.
fn rows_of_the_extension(
    table: &'static str,
    dialect: &'static dyn Dialect,
) -> Vec<Vec<&'static str>> {
    let mut out: Vec<Vec<&'static str>> = Vec::new();
    for row in rows(table) {
        if let Some(only) = row.get(3) {
            let only = only.trim();
            if !only.is_empty() && only != "both" && only != dialect.the_name_to_parse_again() {
                continue;
            }
        }
        out.push(row);
    }
    out
}

/// The state of a name of the dialect in this tree.
///
/// The kind says where the answer comes from: a command and a function
/// are in the table of the built-ins, a variable is in the table of the
/// built-in variables, and a method is in the class that owns it.
fn state_of(
    dialect: &'static dyn Dialect,
    kind: Kind,
    class: &'static str,
    name: &'static str,
    pending: &'static str,
) -> State {
    match kind {
        Kind::Command | Kind::Function => {
            if dialect.id().is_au3() {
                if crate::au3::carries_function(name) {
                    return State::Value;
                }
                return State::Pending(reason_of_pending(pending, kind, class, name));
            }
            match the_builtin_of(dialect, name) {
            // The name is not in the table of the built-ins: the tree does
            // not answer it at all.
            None => {
                // The `macro` of the AHK_H is a keyword of a definition and
                // not a function of a script: the release reads the name as
                // a variable that has no value. The tree carries the
                // keyword -- the body runs in the scope of the caller, and
                // a read inside an expression answers the global of the
                // name (`crates/ahk/tests/h2_macro_reads.rs` pins the
                // measured cases) -- and that is the row of the contract.
                if name.eq_ignore_ascii_case("macro") && dialect.carries_the_macro_keyword() {
                    return State::Value;
                }
                // The names of the phase H5 are not functions of a script:
                // the two binaries of the fork refuse the direct call of
                // them, and the tree answers them as the members of the
                // control object of `AhkExported()`. The row says so, and it
                // is not a name to do.
                if crate::h::control::is_not_a_function_of_a_script(name) {
                    return State::Exported(crate::h::control::THE_REASON_OF_AN_EXPORT);
                }
                // The rows of the contract of the AHK_H that were measured on
                // the two releases: a name that the fork does not have, and
                // one that the tree answers another way than the release.
                let gate = dialect.the_name_to_parse_again();
                if let Some(reason) = crate::h::the_reason_of_a_name_that_is_no_name(name, gate) {
                    return State::NotAName(reason);
                }
                if let Some(reason) = crate::h::the_reason_of_a_row_that_is_to_do(name, gate) {
                    return State::Pending(reason);
                }
                State::Pending(reason_of_pending(pending, kind, class, name))
            }
            Some(builtin) => match builtins::refusal_of_the(builtin) {
                None => State::Value,
                Some(reason) => State::Refusal(reason),
            },
        }
        },
        Kind::Variable => {
            // The name is asked with the spelling of the dialect: the table
            // of the v2 carries the name with the prefix and the table of
            // the v1 carries it with it too, and the dialect is the one that
            // knows the name that its own table holds.
            // The variables the dialect adds beside the table of the v2.0.19
            // are answered the same way: the `ks` dialect adds the accessors
            // of KeySharp, and the surface of it lists them as values.
            if !dialect.carries_variable(name)
                && !dialect.carries_the_variable_of_the_extension(name)
            {
                return State::Pending(reason_of_pending(pending, kind, class, name));
            }
            if dialect.carries_the_variable_of_the_extension(name) {
                return State::Value;
            }
            match dialect.refusal_of_variable(name) {
                None => State::Value,
                Some(reason) => State::Refusal(reason),
            }
        }
        Kind::Class => {
            // A class type is a name that a script reads as the class.
            // Measured on the binary of v2.0.19: the class
            // is read, and the call of it is a call of its own.
            if classes::is_a_name_of_a_class(name)
                || dialect.carries_the_class_of_the_extension(name)
                || dialect.carries_the_class_of_the_runtime(name)
            {
                return State::Value;
            }
            State::Pending(reason_of_pending(pending, kind, class, name))
        }
        Kind::Method => {
            // The members the dialect adds beside the classes of the runtime
            // are answered the same way: the `ks` dialect adds the members of
            // KeySharp, and the surface of it lists them as values.
            if classes::carries(class, name)
                || dialect.carries_the_member_of_the_extension(class, name)
            {
                return State::Value;
            }
            // A class that this runtime does not have is a refusal and not
            // a name to do: the name is fine, the class is missing.
            if !carries_class(class) {
                return State::Refusal(NO_CLASS);
            }
            State::Pending(reason_of_pending(pending, kind, class, name))
        }
        Kind::Directive => {
            // A directive is read by the parser, and not by the runtime.
            // The name of the table has the hash that the dialect gives
            // it, and the dialect is the one that knows the name without it.
            let bare = name.strip_prefix('#').unwrap_or(name);
            if !dialect.carries_directive(bare) {
                // The rows of the contract of the AHK_H that were measured on
                // the two releases: a directive that the fork does not have,
                // and one that the tree refuses where the release loads it.
                let gate = dialect.the_name_to_parse_again();
                if let Some(reason) = crate::h::the_reason_of_a_name_that_is_no_name(name, gate) {
                    return State::NotAName(reason);
                }
                if let Some(reason) = crate::h::the_reason_of_a_row_that_is_to_do(name, gate) {
                    return State::Pending(reason);
                }
                return State::Pending(reason_of_pending(pending, kind, class, name));
            }
            // The directive is answered at the run, and the answer may be
            // the reason that this runtime cannot do it.
            match crate::runtime::refusal_of_directive(bare) {
                None => State::Value,
                Some(reason) => State::Refusal(reason),
            }
        }
        Kind::Macro => {
            if dialect.carries_macro(name) {
                State::Value
            } else {
                State::Pending(reason_of_pending(pending, kind, class, name))
            }
        }
        Kind::Option => {
            if dialect.carries_option(name) {
                State::Value
            } else {
                State::Pending(reason_of_pending(pending, kind, class, name))
            }
        }
    }
}

/// The built-in of this name, in the dialect.
///
/// The name is matched the way AutoHotkey matches it: without regard to
/// the case.
fn the_builtin_of(dialect: &'static dyn Dialect, name: &str) -> Option<&'static builtins::Builtin> {
    let wanted = name.to_lowercase();
    dialect
        .builtins()
        .iter()
        .find(|builtin| builtin.name.to_lowercase() == wanted)
        .or_else(|| dialect.the_builtin_of_the_extension(&wanted))
}

/// Whether this runtime has the class of a row of the surface.
///
/// The class types of the runtime are the ones the modules of the classes
/// own, and a class that is not there carries no name at all.
fn carries_class(class: &str) -> bool {
    !classes::names(class).is_empty()
}

/// The reason of a name that the tree does not carry.
///
/// The pending table says why, in a word, and the word is turned into the
/// sentence the tree answers with elsewhere.
fn reason_of_pending(
    pending: &'static str,
    kind: Kind,
    class: &'static str,
    name: &'static str,
) -> &'static str {
    for row in rows(pending) {
        if row[0] != kind.as_str() || row[1] != class || row[2] != name {
            continue;
        }
        return match row[3] {
            "windows" => "this is a name of Windows, and this desktop is not Windows.",
            "hotkey" => "this runtime has no hotkeys yet.",
            "class" => NO_CLASS,
            "variable" => "this runtime does not carry that variable yet.",
            _ => NOT_CARRIED,
        };
    }
    NOT_CARRIED
}
