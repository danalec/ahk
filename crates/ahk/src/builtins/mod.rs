//! The built-ins the language carries.
//!
//! AutoHotkey v2 keeps its built-ins in a flat table: a name, a handler,
//! an arity, and a byte that picks the flavour of a handler that several
//! names share. This module is that table in the same shape, so that the
//! language can grow to the whole of v2 without the dispatch becoming a
//! match with four hundred arms.
//!
//! The `kind` of a row is the record of the binary: it keeps its names
//! in two tables, and the kind says which one a name came from. It is
//! not a rule of the parser. v2 has no kind of command -- the
//! documentation says that the parentheses of a call may be left out
//! when the answer is not needed and the name is at the start of the
//! line, and that every function may be written that way -- so the
//! parser decides by the syntax alone.
//!
//! The arity is in the row too, and it is the arity of the binary, so
//! the runtime can answer "Too few parameters passed to function."
//! without every handler checking for itself. A handler that cannot
//! honour a parameter answers with the reason.
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

pub(crate) use crate::date::{date_add, date_diff, format_time};
pub(crate) use crate::dialogs::{dir_select, file_select, input_box, tray_tip};
use crate::dll::{Convention, NativeArg, NativeCall, NativeFailureKind, NativeType, NativeValue};
pub(crate) use crate::files::{
    dir_copy, dir_move, download, file_append, file_copy, file_encoding, file_get_attrib,
    file_get_size, file_get_time, file_install, file_move, file_open, file_read, file_set_attrib,
    file_set_time, ini_delete, ini_read, ini_write,
};
pub(crate) use crate::hotkeys::{
    get_key_state, hotif, hotif_window, hotkey, hotstring, install_hook, key_history, list_hotkeys,
};
pub(crate) use crate::pictures::{image_search, load_picture};
use crate::runtime::{
    Reference, Runtime, RuntimeError, RuntimeFailure, Scope, TypeName, Value, WindowAnswer,
    expected_type, put_with,
};
pub(crate) use crate::settings::{
    coord_mode, get_key_name, get_key_sc, get_key_vk, send_event, send_input, send_level,
    send_play, send_text, set_control_delay, set_default_mouse_speed, set_detect_hidden_text,
    set_detect_hidden_windows, set_key_delay, set_mouse_delay, set_reg_view,
    set_store_caps_lock_mode, set_title_match_mode, set_win_delay,
};
use core::cmp::Ordering;

/// What kind of built-in a name is.
///
/// The two kinds are the two tables of the binary. The parser does not
/// use them: v2 lets every function be written without parentheses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinKind {
    /// A name of the function table of the binary.
    Function,
    /// A name of the command table of the binary.
    Command,
}

/// The shape of one parameter of a built-in.
///
/// The shape is what the dialect says about the parameter: the value of an
/// expression, the name of a variable of the script, or the name of a
/// variable that the built-in writes into. The v2 writes a reference with
/// the `&`, and the v1 writes the name of a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parameter {
    /// The parameter is an expression, and the value of it reaches the
    /// handler.
    Value,
    /// The parameter is a reference that the caller passes, written with
    /// the `&` of the v2.
    Reference,
    /// The parameter is a reference the caller passes, and v2 declares it as
    /// a value of the kind `VarRef`: a value of another kind is refused with
    /// "requires a VarRef, but received ...", and the name of the built-in is
    /// in the `What` of the failure.
    ///
    /// Measured on the binary of v2.0.19: `MonitorGet(1, 9)` is
    /// "Parameter #2 of MonitorGet requires a VarRef, but received an
    /// Integer." with "MonitorGet" in the `What`, while the output variable of
    /// `RegExMatch` answers "a variable reference" with the empty `What`.
    VarRef,
    /// The parameter is the name of a variable of the script, and the value
    /// of that variable reaches the handler. The commands of the v1 read
    /// their input this way.
    Variable,
    /// The parameter is the name of a variable of the script, and the
    /// handler writes into it. The commands of the v1 write their output
    /// this way.
    Output,
    /// The parameter is the name of a thing of the machine -- a variable of
    /// the environment -- and the text of it reaches the handler. The name
    /// may not be blank, and the commands of the v1 that name a thing of
    /// the machine are checked at the load.
    Name,
}

/// What a built-in does with its arguments.
///
/// The variant is the byte that picks the flavour of a handler that
/// several names share. `Ceil` and `Floor` are one handler with two
/// variants, the way they are in the binary.
pub type BuiltinHandler =
    for<'a> fn(&mut Runtime<'a>, &[Value], u32, u8) -> Result<Value, RuntimeError>;

/// One built-in: the name, the arity, and the handler.
pub struct Builtin {
    /// The name, as AutoHotkey v2 spells it.
    pub name: &'static str,
    /// Whether it is a function or a command.
    pub kind: BuiltinKind,
    /// The fewest parameters it takes.
    pub min: u8,
    /// The most it takes. 255 means any number.
    pub max: u8,
    /// The flavour of the handler.
    pub variant: u8,
    /// The shape of each parameter.
    pub parameters: &'static [Parameter],
    /// What it does.
    pub handler: BuiltinHandler,
}

/// The names that are a command and a function at the same time.
///
/// The v2 has these names, and they can be written as a statement and as
/// an expression: measured on the binary of v2.0.33, the
/// `x := Persistent(true)` gives the value of before, and the `Persistent`
/// as a statement also does.
///
/// The table of the reference keeps them as "command", because that is how
/// the binary lists them, and the tree loads the name as a command and as a
/// function.
pub const THE_NAMES_THAT_ARE_BOTH: &[&str] = &[
    "DetectHiddenText",
    "DetectHiddenWindows",
    "FileEncoding",
    "ListLines",
    "Persistent",
    "SendLevel",
    "SendMode",
    "SetControlDelay",
    "SetDefaultMouseSpeed",
    "SetMouseDelay",
    "SetRegView",
    "SetStoreCapsLockMode",
    "SetTitleMatchMode",
];

/// Whether the name is a command and a function at the same time.
pub fn is_both(name: &str) -> bool {
    THE_NAMES_THAT_ARE_BOTH
        .iter()
        .any(|both| both.eq_ignore_ascii_case(name))
}

/// The built-ins of a table, indexed by the name in lower case.
///
/// The parser asks the table for a name once for every call of the script,
/// and the table of the v1 has 288 rows: the answer was a walk of the whole
/// table for every call, and every row of the walk lowered its name into a
/// new string. The index is the same question with a walk of the tree of
/// the names -- eight names for the table of the v1 -- and without a new
/// string.
///
/// A name may be in the table twice: the `GetKeyState` of the v1 is a
/// command and a function, and the index keeps both of them, in the order
/// of the table, so that the one that answers first is the one that the
/// walk of the table would have found.
pub struct TheIndexOfTheBuiltins {
    #[cfg(feature = "std")]
    by_name: std::sync::Arc<BTreeMap<String, Vec<&'static Builtin>>>,
    #[cfg(not(feature = "std"))]
    by_name: BTreeMap<String, Vec<&'static Builtin>>,
}

impl TheIndexOfTheBuiltins {
    /// The index of a table of built-ins.
    pub fn new(builtins: &'static [Builtin]) -> Self {
        #[cfg(feature = "std")]
        {
            type CacheEntry = (
                usize,
                usize,
                std::sync::Arc<BTreeMap<String, Vec<&'static Builtin>>>,
            );
            static CACHE: std::sync::OnceLock<std::sync::Mutex<Vec<CacheEntry>>> =
                std::sync::OnceLock::new();
            let cache = CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()));
            let key = (builtins.as_ptr() as usize, builtins.len());
            if let Ok(guard) = cache.lock()
                && let Some((_, _, map)) = guard.iter().find(|(p, l, _)| (*p, *l) == key)
            {
                return Self {
                    by_name: std::sync::Arc::clone(map),
                };
            }
            let built = std::sync::Arc::new(Self::build(builtins));
            if let Ok(mut guard) = cache.lock() {
                if let Some((_, _, map)) = guard.iter().find(|(p, l, _)| (*p, *l) == key) {
                    return Self {
                        by_name: std::sync::Arc::clone(map),
                    };
                }
                guard.push((key.0, key.1, std::sync::Arc::clone(&built)));
            }
            Self { by_name: built }
        }
        #[cfg(not(feature = "std"))]
        {
            Self {
                by_name: Self::build(builtins),
            }
        }
    }

    fn build(builtins: &'static [Builtin]) -> BTreeMap<String, Vec<&'static Builtin>> {
        let mut by_name: BTreeMap<String, Vec<&'static Builtin>> = BTreeMap::new();
        for builtin in builtins {
            by_name
                .entry(builtin.name.to_lowercase())
                .or_default()
                .push(builtin);
        }
        by_name
    }

    /// The built-ins of the table that the name names, in the order of the
    /// table.
    ///
    /// The name is the name in lower case: the index has the names of the
    /// table in lower case too, the way the parser writes them down.
    pub fn the_builtins_of_the_name(&self, name: &str) -> &[&'static Builtin] {
        match self.by_name.get(name) {
            Some(builtins) => builtins.as_slice(),
            None => &[],
        }
    }
}

impl Builtin {
    /// Whether the parameter at this place is written back.
    ///
    /// The reference of the v2 is written back by the caller that passes
    /// it, and the output of the v1 is written back by the built-in that
    /// writes into the variable of the script.
    pub fn writes_back(&self, index: usize) -> bool {
        matches!(
            self.parameters.get(index),
            Some(Parameter::Reference) | Some(Parameter::Output)
        )
    }
}


mod helpers;
mod ks;
mod math;
mod runtime_builtins;
mod strings;
mod table;
mod win_controls;
mod windows_system;

#[allow(unused_imports)]
pub(super) use helpers::*;
pub(crate) use helpers::{desktop_failure, number_value, text_holds_an_integer};
pub(crate) use crate::core_ops::input::{SendPart, split_send};

#[allow(unused_imports)]
pub(super) use table::*;
pub use table::{
    BUILTINS, decides_references, find, find_command, names, parameters_of,
    reference_parameters, required_parameters, the_extra_of,
};
pub(crate) use table::{com_obj_connect, com_obj_flags, com_obj_value};

pub use runtime_builtins::{
    REFUSAL, Wants, has_wants, refusal_of, refusal_of_the, refuses_itself, wants,
};
#[allow(unused_imports)]
pub(super) use runtime_builtins::*;
#[allow(unused_imports)]
pub(crate) use runtime_builtins::*;

#[allow(unused_imports)]
pub(super) use math::*;
#[allow(unused_imports)]
pub(crate) use math::*;

#[allow(unused_imports)]
pub(super) use strings::*;
#[allow(unused_imports)]
pub(crate) use strings::*;

#[allow(unused_imports)]
pub(super) use windows_system::*;
#[allow(unused_imports)]
pub(crate) use windows_system::*;

#[allow(unused_imports)]
pub(super) use ks::*;
#[allow(unused_imports)]
pub(crate) use ks::*;

pub use win_controls::{TARGET_CONTROL, TARGET_WINDOW, THE_PARAMETERS_OF_A_CALLBACK};
#[allow(unused_imports)]
pub(super) use win_controls::*;
#[allow(unused_imports)]
pub(crate) use win_controls::*;

#[cfg(test)]
mod the_tests_of_a_send {
    use super::*;

    /// The parts of a `Send`, written as short names for the assertions.
    fn the_kinds(parts: &[SendPart]) -> Vec<String> {
        parts
            .iter()
            .map(|part| match part {
                SendPart::Text(text) => format!("text:{text}"),
                SendPart::Characters(text) => format!("characters:{text}"),
                SendPart::Key { name, .. } => format!("key:{name}"),
                SendPart::Down(name) => format!("down:{name}"),
                SendPart::Up(name) => format!("up:{name}"),
                SendPart::Sleep(millis) => format!("sleep:{millis}"),
                SendPart::Click { button, count, .. } => format!("click:{button}:{count}"),
            })
            .collect()
    }

    #[test]
    fn a_single_digit_in_braces_is_a_key_under_both_gates() {
        // The fork asks for a name longer than one character before it
        // takes a pause, so `{5}` is still the key named 5.
        for the_fork in [false, true] {
            assert_eq!(
                the_kinds(&split_send("a{5}b", the_fork)),
                ["text:a", "key:5", "text:b"]
            );
        }
    }

    #[test]
    fn the_pause_reads_the_leading_digits_of_the_name() {
        // `ATOI` stops at the first character that is not a digit.
        assert_eq!(
            the_kinds(&split_send("a{40x}b", true)),
            ["text:a", "sleep:40", "text:b"]
        );
        assert_eq!(
            the_kinds(&split_send("a{40x}b", false)),
            ["text:a", "key:40x", "text:b"]
        );
    }

    #[test]
    fn the_pause_of_the_fork_has_no_cap() {
        // The tree used to cap the wait at a minute, the way `Sleep` does;
        // the fork caps nothing (`source/keyboard_mouse.cpp`).
        assert_eq!(
            the_kinds(&split_send("a{120000}b", true)),
            ["text:a", "sleep:120000", "text:b"]
        );
    }
}
