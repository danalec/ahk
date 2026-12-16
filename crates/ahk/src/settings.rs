//! The settings of the pointer and of the keyboard.
//!
//! v2 keeps them in the thread that runs: the coordinate modes, the
//! delays of the keys and of the mouse, the method of the send, the
//! speed of the pointer, the mode of the caps lock, the encoding of the
//! files and the mask of the menu.
//!
//! The settings that the runtime keeps are the settings of v2: the mode of
//! the matching of the titles, the speed of it, the hidden windows, the
//! hidden text, the delay of the windowing functions, the delay of the
//! controls, the view of the registry and the five modes of the
//! coordinates.
//!
//! The one that the runtime does not keep is answered with the reason of
//! its own name: the shape of the cursor of the pointer is not a setting
//! of the runtime, and the desktop is the one that answers it -- the
//! module of the variables asks it.
//!
//! A script writes the name of a setting, and the setting changes:
//! `A_ControlDelay := 50` makes the delay 50, and the command of the
//! delay answers 50 after it. The way each one takes the value is the way
//! v2 takes it, and it is in `write_of`.
//!
//! The runtime has no field for them, so the state lives here, in the module
//! that answers it, and it is the thread's own: a script runs on one thread,
//! and two scripts on two threads keep their settings apart. The numbers are
//! in atomics: the crate runs without the standard library, and there is no
//! `Mutex` of it to keep a number behind.
//!
//! The numbers of v2 were measured on the binary of v2.0.19 the speed of the pointer is from 0 to 100 and its default
//! is 2, the delay of the mouse is 10 and the one of the keys is 10, the
//! method of the send is `Input`, and the mask of the menu is the Escape
//! key spelled `vk11sc01D`.

use alloc::format;
use alloc::string::{String, ToString};
use core::sync::atomic::{AtomicI32, AtomicU8, Ordering};

use crate::desktop::{TheOriginOfTheMenu, TitleMatch};
use crate::keys;
use crate::runtime::{self, Runtime, RuntimeError, TypeName, Value};

/// The coordinate modes, the way v2 names them.
const CLIENT: u8 = 0;
const SCREEN: u8 = 1;
const WINDOW: u8 = 2;
/// The mode that the v1 has when the mode is not one that it knows.
///
/// Measured on the binary of v1.1.37.02: the `CoordMode` with
/// a mode that the v1 does not know sets every mode of every target to the
/// "Event", and the v1 does not name that mode anywhere else.
const COORD_EVENT: u8 = 3;
const MODES: [&str; 4] = ["Client", "Screen", "Window", "Event"];

/// The targets of `CoordMode`, the way v2 names them.
const MOUSE: u8 = 0;
const PIXEL: u8 = 1;
const CARET: u8 = 2;
const MENU: u8 = 3;
const TOOLTIP: u8 = 4;

/// The methods of the send, the way v2 names them.
const INPUT: u8 = 0;
const EVENT: u8 = 1;
const PLAY: u8 = 2;
const INPUT_THEN_PLAY: u8 = 3;
const SEND_MODES: [&str; 4] = ["Input", "Event", "Play", "InputThenPlay"];

/// The encodings of the files that the tree carries.
///
/// The default of v2 is `CP0`, the code page of the machine, and v2
/// resolves it to the code page of the machine: on the machine of the
/// measurement it was `CP1252`. The tree carries that code page, and the
/// two that name a byte order, with the `-RAW` forms: the suffix says
/// that the file has no byte order mark.
///
/// Measured on the binary of v2.0.19: the variable keeps
/// the suffix (`FileEncoding "UTF-8-RAW"` leaves `A_FileEncoding` at
/// `UTF-8-RAW`), `FileEncoding "CP0"` is carried, and `FileEncoding
/// "ANSI"`, `FileEncoding "OEM"` and `FileEncoding "UTF8"` are refused.
/// Measured on the binary of v2.0.19: `FileEncoding
/// "CP1252"` is carried too, and the variable keeps the name.
const ENCODINGS: [&str; 8] = [
    "CP0",
    "CP1252",
    "CP1250",
    "UTF-8",
    "UTF-8-RAW",
    "UTF-16",
    "UTF-16-RAW",
    "CP437",
];

/// The key that closes a menu.
///
/// The default of v2 is the Escape key, and v2 spells it with the two
/// numbers of it: `vk11sc01D`. A script changes it by writing the
/// built-in variable.
const MASK_VK: u8 = 0x11;
const MASK_SC: u8 = 0x1d;

/// The delay of the controls that v2 uses.
///
/// Measured on the binary of v2.0.19: the delay of v2 is 20
/// when the command is not used, and it goes from -1 -- no pause at all --
/// to the biggest number of thirty-two bits.
const CONTROL_DELAY: i32 = 20;

/// The views of the registry, the way v2 names them.
///
/// Measured on the binary of v2.0.19: the view of v2 is
/// "Default" when the command is not used, and the answer of the command is
/// always a text: "Default", "32" or "64".
const REG_DEFAULT: i32 = 0;
const REG_32: i32 = 32;
const REG_64: i32 = 64;

/// The reason a value is not one of the values of a setting.
///
/// The dialect says it in these words, and the failure is of the class
/// `ValueError`.
pub(crate) const INVALID_VALUE: &str = "Invalid value.";

/// The reason a setting of the runtime is not kept.
///
/// The runtime keeps none of them yet: the delay of the control, the delay
/// of the windows and the speed of the matching of the titles are not in
/// it.
pub(crate) const NO_STATE: &str = "the runtime keeps no such state yet.";

/// The reason the shape of a cursor is not a setting.
///
/// The shape of the cursor belongs to the machine, and it changes with
/// what the pointer is over: the shape is not a setting of the runtime,
/// and the runtime asks the desktop for it (`crates/ahk/src/variables.rs`).
/// The name is carried there, and the answer -- or the reason of the
/// failure -- is the one of the machine.
const NO_CURSOR: &str =
    "the shape of the cursor is not a setting of the runtime: the desktop answers it.";

/// The reason the text of a window is not read.
///
/// The tree reads no text of a window, so it cannot tell the text of a
/// window that is hidden from it.
pub(crate) const NO_TEXT_OF_A_WINDOW: &str = "this runtime reads no text of a window.";

/// The modes of the matching of the titles, the way v2 numbers them.
///
/// Measured on the binary of v2.0.19: the mode 1 wants the
/// title of the window to start with the text, the mode 2 wants it to have
/// the text in it, and the mode 3 wants it to be the text. The mode of v2
/// is 2 when the command is not used, and it is the mode of the tree: the
/// name of a window is found in the title of it.
const MODE_STARTS: u8 = 1;
const MODE_CONTAINS: u8 = 2;
const MODE_EXACT: u8 = 3;

/// The mode of the pattern: the text that is wanted is a regular
/// expression.
///
/// Measured on the binary of v2.0.19: the mode is the word
/// "RegEx", and the variable answers with that word.
const MODE_PATTERN: u8 = 4;

/// The speeds of the matching of the titles, the way v2 names them.
///
/// Measured on the binary of v2.0.19: the speed of v2 is
/// "Fast" when the command is not used, and the tree reads no text of a
/// window: the speed changes nothing, and it is kept all the same.
const FAST: u8 = 0;
const SLOW: u8 = 1;
const SPEEDS: [&str; 2] = ["Fast", "Slow"];

/// The state of the settings.
///
/// The runtime has no field for them and the tree runs one thread, so
/// they live here, in the module that answers them.
struct State {
    coord_mouse: AtomicU8,
    coord_pixel: AtomicU8,
    key_delay: AtomicI32,
    key_delay_play: AtomicI32,
    key_duration: AtomicI32,
    key_duration_play: AtomicI32,
    mouse_delay: AtomicI32,
    mouse_delay_play: AtomicI32,
    send_mode: AtomicU8,
    send_level: AtomicI32,
    end_char: AtomicI32,
    mouse_speed: AtomicI32,
    caps_lock: AtomicI32,
    /// Whether the errors of the COM are raised.
    ///
    /// The v1 has the setting and the v2 does not: the v2 always raises
    /// the errors of the COM. The default of the v1 is the "on".
    com_obj_error: AtomicI32,
    encoding: AtomicU8,
    title_match_mode: AtomicU8,
    title_match_speed: AtomicU8,
    detect_hidden_windows: AtomicI32,
    detect_hidden_text: AtomicI32,
    win_delay: AtomicI32,
    control_delay: AtomicI32,
    reg_view: AtomicI32,
    coord_caret: AtomicU8,
    coord_menu: AtomicU8,
    coord_tooltip: AtomicU8,
    list_lines: AtomicI32,
    allow_main_window: AtomicI32,
    menu_mask_vk: AtomicU8,
    menu_mask_sc: AtomicU8,
}

/// The turn of the scripts, on a target that has the `std`.
///
/// WHY it waits for nothing there: the settings are the thread's own
/// (`state`), and a script runs on one thread of the machine. Two scripts
/// run beside each other on two threads -- a worker of the KeySharp runs a
/// function on a real thread, and a thread of the AHK_H runs a whole script
/// on one -- and neither changes the settings of the other. Before, the
/// settings were one static for the whole process and the turn was a mutex
/// of it: a worker made by a running script waited for the turn until the
/// script that made it ended. Measured on the runner of the tree
/// (`--dialect=ks`): `RealThread.Create` of a function that sleeps 300 ms,
/// then `Wait(1500)` on the worker, answered 0. The guard stays as the mark
/// that a script runs on this thread, and the cases of the tree take it for
/// the same reason: it is the one that the library hands to them.
#[cfg(feature = "std")]
pub struct TheTurn;

/// Take the turn of the script: the mark that a script runs on this thread.
#[cfg(feature = "std")]
pub fn the_turn_of_the_script() -> TheTurn {
    TheTurn
}

/// The turn of the scripts of a process, on a target that has no `std`:
/// the one static of the settings is behind it.
#[cfg(not(feature = "std"))]
static THE_TURN: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// The turn of the scripts of a process, on a target that has no `std`.
#[cfg(not(feature = "std"))]
pub struct TheTurn(#[allow(dead_code)] ());

/// Take the turn of the scripts, and wait for it while another script
/// has it.
///
/// WHY the wait is a spin and not a sleep: the target has no `std`, and
/// the tree runs one script at a time -- the wait is short and it is
/// rare.
#[cfg(not(feature = "std"))]
pub fn the_turn_of_the_script() -> TheTurn {
    while THE_TURN.swap(true, core::sync::atomic::Ordering::Relaxed) {
        core::hint::spin_loop();
    }
    TheTurn(())
}

// The guard of the `std` releases the turn when it is dropped: the
// `MutexGuard` inside the turn gives the turn back to the script that
// waits for it.

#[cfg(not(feature = "std"))]
impl Drop for TheTurn {
    /// Give the turn to the script that waits for it.
    fn drop(&mut self) {
        THE_TURN.store(false, core::sync::atomic::Ordering::Relaxed);
    }
}

/// The turn of the tests: the mark that a case touches the settings.
///
/// The settings are the thread's own (`state()`), so two cases that touch
/// them on two threads do not change the settings of each other. The guard
/// stays for the case that runs after another one on the same thread: it
/// puts the state back when it is dropped. The guard is here and not in the
/// tests of this module because the files and the variables read the same
/// state.
#[cfg(test)]
pub(crate) struct Turn(#[allow(dead_code)] TheTurn);

#[cfg(test)]
impl Turn {
    /// Take the turn: the mark that a case touches the settings.
    pub(crate) fn take() -> Self {
        Turn(the_turn_of_the_script())
    }
}

#[cfg(test)]
impl Drop for Turn {
    /// Put the state back the way v2 starts it, for the case that runs
    /// next on this thread.
    fn drop(&mut self) {
        put_the_state_back();
    }
}

/// Put the state back the way v2 starts it.
///
/// The settings are the thread's own, and a test that changes one of them
/// must not leave the change behind for the test that runs next on the same
/// thread.
///
/// WHY the write of the defaults of the dialect is not here: it happens
/// inside the run of the script, which writes the defaults of its dialect
/// on the thread it runs on.
#[cfg(test)]
pub(crate) fn put_the_state_back() {
    the_defaults_of_the_v2();
}

/// The defaults of the settings of the v1.
///
/// Measured on the binary of v1.1.37.02: the v1 begins with
/// the mode of the coordinates in the "Window" -- the mode of the v2 is the
/// "Client" -- with the method of the sending in the "Event" -- the method
/// of the v2 is the "Input" -- and with the mode of the matching of the
/// titles in 1 -- the mode of the v2 is 2. The rest of the settings are the
/// ones of the v2.
///
/// The state is the thread's own, so a run writes the defaults of its
/// dialect on the thread it runs on when the run begins.
pub fn the_defaults_of_the_v1() {
    the_defaults_of_the_v2();
    the_coord_modes(WINDOW);
    state().send_mode.store(EVENT, Ordering::Relaxed);
    state().title_match_mode.store(MODE_STARTS, Ordering::Relaxed);
}

/// The defaults of the settings of the v2.
///
/// Measured on the binary of v2.0.19: the mode of the
/// coordinates is the "Client", the method of the sending is the "Input",
/// the mode of the matching of the titles is the 2, the delay of the keys is
/// the 10, the delay of the pointer is the 10, the delay of the windows is
/// the 100, the delay of the controls is the 20, the speed of the pointer is
/// the 2, the view of the registry is the "Default" and the key that closes
/// a menu is the key that closes it.
pub fn the_defaults_of_the_v2() {
    the_coord_modes(CLIENT);
    state().key_delay.store(10, Ordering::Relaxed);
    state().key_delay_play.store(-1, Ordering::Relaxed);
    state().key_duration.store(-1, Ordering::Relaxed);
    state().key_duration_play.store(-1, Ordering::Relaxed);
    state().mouse_delay.store(10, Ordering::Relaxed);
    state().mouse_delay_play.store(-1, Ordering::Relaxed);
    state().send_mode.store(INPUT, Ordering::Relaxed);
    state().send_level.store(0, Ordering::Relaxed);
    state().end_char.store(0, Ordering::Relaxed);
    state().mouse_speed.store(2, Ordering::Relaxed);
    state().caps_lock.store(1, Ordering::Relaxed);
    state().encoding.store(0, Ordering::Relaxed);
    state().title_match_mode.store(MODE_CONTAINS, Ordering::Relaxed);
    state().title_match_speed.store(FAST, Ordering::Relaxed);
    state().detect_hidden_windows.store(0, Ordering::Relaxed);
    state().detect_hidden_text.store(1, Ordering::Relaxed);
    state().win_delay.store(100, Ordering::Relaxed);
    state().control_delay.store(CONTROL_DELAY, Ordering::Relaxed);
    state().reg_view.store(REG_DEFAULT, Ordering::Relaxed);
    state().list_lines.store(1, Ordering::Relaxed);
    state().allow_main_window.store(1, Ordering::Relaxed);
    state().menu_mask_vk.store(MASK_VK, Ordering::Relaxed);
    state().menu_mask_sc.store(MASK_SC, Ordering::Relaxed);
    state().com_obj_error.store(1, Ordering::Relaxed);
}

/// The mode of the coordinates of every target.
fn the_coord_modes(mode: u8) {
    let state = state();
    for target in [
        &state.coord_mouse,
        &state.coord_pixel,
        &state.coord_caret,
        &state.coord_menu,
        &state.coord_tooltip,
    ] {
        target.store(mode, Ordering::Relaxed);
    }
}

/// The state of the settings, with the defaults of v2.
const fn the_initial_state() -> State {
    State {
        coord_mouse: AtomicU8::new(CLIENT),
        coord_pixel: AtomicU8::new(CLIENT),
        key_delay: AtomicI32::new(10),
        key_delay_play: AtomicI32::new(-1),
        key_duration: AtomicI32::new(-1),
        key_duration_play: AtomicI32::new(-1),
        mouse_delay: AtomicI32::new(10),
        mouse_delay_play: AtomicI32::new(-1),
        send_mode: AtomicU8::new(INPUT),
        send_level: AtomicI32::new(0),
        end_char: AtomicI32::new(0),
        mouse_speed: AtomicI32::new(2),
        caps_lock: AtomicI32::new(1),
        com_obj_error: AtomicI32::new(1),
        encoding: AtomicU8::new(0),
        title_match_mode: AtomicU8::new(MODE_CONTAINS),
        title_match_speed: AtomicU8::new(FAST),
        detect_hidden_windows: AtomicI32::new(0),
        detect_hidden_text: AtomicI32::new(1),
        win_delay: AtomicI32::new(100),
        control_delay: AtomicI32::new(CONTROL_DELAY),
        reg_view: AtomicI32::new(REG_DEFAULT),
        coord_caret: AtomicU8::new(CLIENT),
        coord_menu: AtomicU8::new(CLIENT),
        coord_tooltip: AtomicU8::new(CLIENT),
        list_lines: AtomicI32::new(1),
        allow_main_window: AtomicI32::new(1),
        menu_mask_vk: AtomicU8::new(MASK_VK),
        menu_mask_sc: AtomicU8::new(MASK_SC),
    }
}

// The state of the settings of the script that runs on this thread.
//
// WHY it is the thread's own: the settings belong to a script, and two
// scripts run beside each other on two threads -- a worker of the KeySharp
// runs a function on a real thread, and a thread of the AHK_H runs a whole
// script on one -- and the two keep their settings apart. Before, the state
// was one static for the whole process. A target that has no `std` has one
// thread, and the state is the static below.
//
// WHY the state is counted: the borrow of a thread-local lasts the closure
// it is taken in, and the functions of this module answer numbers out of
// the state. A counted state lets `state()` answer a handle that derefs to
// it for the one expression that reads it, and nothing of the thread is
// kept beyond the thread.
#[cfg(feature = "std")]
thread_local! {
    static STATE: std::rc::Rc<State> = std::rc::Rc::new(the_initial_state());
}

/// The state of the settings: the static of the only thread.
#[cfg(not(feature = "std"))]
static STATE: State = the_initial_state();

/// The settings of the script that runs on this thread.
#[cfg(feature = "std")]
fn state() -> std::rc::Rc<State> {
    STATE.with(|state| state.clone())
}

/// The settings of the script that runs on this thread.
#[cfg(not(feature = "std"))]
fn state() -> &'static State {
    &STATE
}

/// The value of the built-in variable of the settings of this name.
///
/// The name is the one of the table of the variables: in lower case and
/// without the `A_` prefix. `None` means the name is not one of the
/// settings of this module. `Some(Err(reason))` means the name is one
/// of them and the tree cannot answer it: the reason says why.
pub fn value_of(name: &str) -> Option<Result<Value, &'static str>> {
    let value = match name {
        "coordmodemouse" => mode_text(state().coord_mouse.load(Ordering::Relaxed)),
        "coordmodepixel" => mode_text(state().coord_pixel.load(Ordering::Relaxed)),
        "coordmodecaret" => mode_text(state().coord_caret.load(Ordering::Relaxed)),
        "coordmodemenu" => mode_text(state().coord_menu.load(Ordering::Relaxed)),
        "coordmodetooltip" => mode_text(state().coord_tooltip.load(Ordering::Relaxed)),
        "defaultmousespeed" => Value::Int(state().mouse_speed.load(Ordering::Relaxed) as i64),
        "fileencoding" => Value::Text(encoding_text().into()),
        "keydelay" => Value::Int(state().key_delay.load(Ordering::Relaxed) as i64),
        "keydelayplay" => Value::Int(state().key_delay_play.load(Ordering::Relaxed) as i64),
        "keyduration" => Value::Int(state().key_duration.load(Ordering::Relaxed) as i64),
        "keydurationplay" => Value::Int(state().key_duration_play.load(Ordering::Relaxed) as i64),
        "listlines" => Value::Int(state().list_lines.load(Ordering::Relaxed) as i64),
        "menumaskkey" => Value::Text(menu_mask_text().into()),
        "mousedelay" => Value::Int(state().mouse_delay.load(Ordering::Relaxed) as i64),
        "mousedelayplay" => Value::Int(state().mouse_delay_play.load(Ordering::Relaxed) as i64),
        "sendlevel" => Value::Int(state().send_level.load(Ordering::Relaxed) as i64),
        "sendmode" => Value::Text(send_mode_text().into()),
        "storecapslockmode" => Value::Int(state().caps_lock.load(Ordering::Relaxed) as i64),
        "allowmainwindow" => Value::Int(state().allow_main_window.load(Ordering::Relaxed) as i64),
        "windelay" => Value::Int(state().win_delay.load(Ordering::Relaxed) as i64),
        "controldelay" => Value::Int(state().control_delay.load(Ordering::Relaxed) as i64),
        "regview" => Value::Text(reg_view_text(state().reg_view.load(Ordering::Relaxed)).into()),
        "detecthiddenwindows" => {
            Value::Int(state().detect_hidden_windows.load(Ordering::Relaxed) as i64)
        }
        "detecthiddentext" => Value::Int(state().detect_hidden_text.load(Ordering::Relaxed) as i64),
        "titlematchmode" => mode_value(state().title_match_mode.load(Ordering::Relaxed)),
        "titlematchmodespeed" => Value::Text(SPEEDS[state().title_match_speed.load(Ordering::Relaxed) as usize].into()),
        // The settings that the runtime does not keep: each one refuses
        // with the reason of its own name.
        "cursor" => return Some(Err(NO_CURSOR)),
        _ => return None,
    };
    Some(Ok(value))
}

/// The write of a built-in variable of the settings.
///
/// Measured on the binary of v2.0.19: the dialect writes the
/// setting itself. A setting that is a number takes the number of the
/// value, and a text that holds no number is zero; a setting that is a
/// flag takes one for a value that is not empty and not "0"; and a
/// setting that has a fixed set of values refuses the ones that are not of
/// it with "Invalid value.".
///
/// `None` means the name is not a setting of the runtime: the write is the
/// one of a variable of the script.
pub fn write_of(name: &str, value: &Value) -> Option<Result<Value, String>> {
    let written = match name {
        "allowmainwindow" => the_flag(&state().allow_main_window, value),
        "controldelay" => the_number(&state().control_delay, value),
        "coordmodecaret" => the_mode(&state().coord_caret, value),
        "coordmodemenu" => the_mode(&state().coord_menu, value),
        "coordmodemouse" => the_mode(&state().coord_mouse, value),
        "coordmodepixel" => the_mode(&state().coord_pixel, value),
        "coordmodetooltip" => the_mode(&state().coord_tooltip, value),
        "defaultmousespeed" => the_number(&state().mouse_speed, value),
        "detecthiddentext" => the_flag(&state().detect_hidden_text, value),
        "detecthiddenwindows" => the_flag(&state().detect_hidden_windows, value),
        "fileencoding" => the_encoding(value),
        "keydelay" => the_number(&state().key_delay, value),
        "keydelayplay" => the_number(&state().key_delay_play, value),
        "keyduration" => the_number(&state().key_duration, value),
        "keydurationplay" => the_number(&state().key_duration_play, value),
        "listlines" => the_flag(&state().list_lines, value),
        "menumaskkey" => the_menu_mask_key(value),
        "mousedelay" => the_number(&state().mouse_delay, value),
        "mousedelayplay" => the_number(&state().mouse_delay_play, value),
        "regview" => the_reg_view(value),
        "sendlevel" => the_level_of_the_send(value),
        "sendmode" => the_send_mode(value),
        "storecapslockmode" => the_flag(&state().caps_lock, value),
        "titlematchmode" => the_title_match_mode(value),
        "titlematchmodespeed" => the_title_match_speed(value),
        "windelay" => the_number(&state().win_delay, value),
        _ => return None,
    };
    Some(written)
}

/// The write of a setting that is a number.
///
/// The dialect takes the number of the value, and a text that holds no
/// number is zero.
fn the_number(setting: &AtomicI32, value: &Value) -> Result<Value, String> {
    let number = value.to_number_lenient() as i32;
    setting.store(number, Ordering::Relaxed);
    Ok(Value::Int(number as i64))
}

/// The write of a setting that is a flag.
///
/// The dialect takes the truth of the value: a text that is not empty and
/// not "0" is true.
fn the_flag(setting: &AtomicI32, value: &Value) -> Result<Value, String> {
    let flag = if value.truthy() { 1 } else { 0 };
    setting.store(flag, Ordering::Relaxed);
    Ok(Value::Int(flag as i64))
}

/// The write of a setting that is a mode.
///
/// The dialect takes the name of the mode, and a name that is not one of
/// them is a value that is not valid.
fn the_mode(setting: &AtomicU8, value: &Value) -> Result<Value, String> {
    let wanted = value.to_text().to_lowercase();
    let mode = match wanted.as_str() {
        "client" => CLIENT,
        "screen" => SCREEN,
        "window" => WINDOW,
        _ => return Err(INVALID_VALUE.to_string()),
    };
    setting.store(mode, Ordering::Relaxed);
    Ok(Value::Text(MODES[mode as usize].into()))
}

/// The write of the method of the send.
fn the_send_mode(value: &Value) -> Result<Value, String> {
    let wanted = value.to_text().to_lowercase();
    let mode = match wanted.as_str() {
        "input" => INPUT,
        "event" => EVENT,
        "play" => PLAY,
        "inputthenplay" => INPUT_THEN_PLAY,
        _ => return Err(INVALID_VALUE.to_string()),
    };
    state().send_mode.store(mode, Ordering::Relaxed);
    Ok(Value::Text(SEND_MODES[mode as usize].into()))
}

/// The write of the encoding of the files.
///
/// The dialect takes the name of the encoding, and the name is kept the
/// way the table of the tree spells it.
fn the_encoding(value: &Value) -> Result<Value, String> {
    let wanted = value.to_text();
    let Some(encoding) = ENCODINGS
        .iter()
        .find(|encoding| encoding.eq_ignore_ascii_case(&wanted))
    else {
        return Err(INVALID_VALUE.to_string());
    };
    let index = ENCODINGS
        .iter()
        .position(|other| other == encoding)
        .unwrap_or(0);
    state().encoding.store(index as u8, Ordering::Relaxed);
    Ok(Value::Text(encoding.to_string().into()))
}

/// The write of the key that closes a menu.
///
/// The dialect takes the virtual key of the key and leaves the scan code
/// at zero: "vk58sc000" is the letter X.
///
/// Measured on the binary of v2.0.19: the dialect takes the
/// text of the virtual key and of the scan code as it is: "vk41sc01D" is
/// the key and the scan code, and "sc01D" is the scan code alone.
fn the_menu_mask_key(value: &Value) -> Result<Value, String> {
    let text = value.to_text();
    if let Some((vk, sc)) = the_virtual_key_and_the_scan_code(&text) {
        state().menu_mask_vk.store(vk as u8, Ordering::Relaxed);
        state().menu_mask_sc.store(sc as u8, Ordering::Relaxed);
        return Ok(Value::Text(menu_mask_text().into()));
    }
    let Some(key) = find_key(&text) else {
        return Err(INVALID_VALUE.to_string());
    };
    state().menu_mask_vk.store(key.code as u8, Ordering::Relaxed);
    state().menu_mask_sc.store(0, Ordering::Relaxed);
    Ok(Value::Text(menu_mask_text().into()))
}

/// The virtual key and the scan code of a text, when the text names them.
///
/// Measured on the binary of v2.0.19: the text is "vk41sc01D"
/// -- the key and the scan code -- or "sc01D" -- the scan code alone, and
/// the key of it is then zero. The numbers are the ones of the hexadecimal.
fn the_virtual_key_and_the_scan_code(text: &str) -> Option<(u32, u32)> {
    let lowered = text.to_lowercase();
    let (vk, sc) = match lowered.strip_prefix("vk") {
        Some(rest) => match rest.split_once("sc") {
            Some((key, scan)) => (the_number_of_a_key(key)?, the_number_of_a_key(scan)?),
            None => (the_number_of_a_key(rest)?, 0),
        },
        None => (0, the_number_of_a_key(lowered.strip_prefix("sc")?)?),
    };
    Some((vk, sc))
}

/// The number of a key in a text, read as the hexadecimal that it is.
fn the_number_of_a_key(text: &str) -> Option<u32> {
    if text.is_empty() || text.len() > 4 {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

/// The key that closes a menu, the way `A_MenuMaskKey` spells it.
fn menu_mask_text() -> String {
    format!(
        "vk{:02X}sc{:03X}",
        state().menu_mask_vk.load(Ordering::Relaxed),
        state().menu_mask_sc.load(Ordering::Relaxed)
    )
}

/// The current menu-masking virtual key and scan code (`A_MenuMaskKey` / `#MenuMaskKey`).
pub fn menu_mask_key() -> (u8, u8) {
    (
        state().menu_mask_vk.load(Ordering::Relaxed),
        state().menu_mask_sc.load(Ordering::Relaxed),
    )
}

/// The write of the view of the registry.
///
/// The dialect takes the number of the view or its name, and the answer is
/// always a text.
fn the_reg_view(value: &Value) -> Result<Value, String> {
    let view = match value {
        Value::Int(number) => match *number {
            32 => REG_32,
            64 => REG_64,
            _ => return Err(INVALID_VALUE.to_string()),
        },
        other => match other.to_text().to_lowercase().as_str() {
            "default" => REG_DEFAULT,
            "32" => REG_32,
            "64" => REG_64,
            _ => return Err(INVALID_VALUE.to_string()),
        },
    };
    state().reg_view.store(view, Ordering::Relaxed);
    Ok(Value::Text(reg_view_text(view).into()))
}

/// The write of the mode of the matching of the titles.
fn the_title_match_mode(value: &Value) -> Result<Value, String> {
    let Some(mode) = the_mode_of_the_matching(value) else {
        return Err(INVALID_VALUE.to_string());
    };
    state().title_match_mode.store(mode, Ordering::Relaxed);
    Ok(mode_value(mode))
}

/// The write of the speed of the matching of the titles.
///
/// Measured on the binary of v2.0.19: the dialect sends the
/// value to the mode of the matching when the mode takes it, and to the
/// speed when the speed takes it. A number is the mode, and a name is the
/// speed.
fn the_title_match_speed(value: &Value) -> Result<Value, String> {
    if let Some(mode) = the_mode_of_the_matching(value) {
        state().title_match_mode.store(mode, Ordering::Relaxed);
        return Ok(mode_value(mode));
    }
    let speed = match value.to_text().to_lowercase().as_str() {
        "fast" => FAST,
        "slow" => SLOW,
        _ => return Err(INVALID_VALUE.to_string()),
    };
    state().title_match_speed.store(speed, Ordering::Relaxed);
    Ok(Value::Text(SPEEDS[speed as usize].into()))
}

/// The mode of the matching of the titles that a value names, when it names
/// one.
///
/// The mode is the number from one to three, and the word "RegEx".
fn the_mode_of_the_matching(value: &Value) -> Option<u8> {
    match value {
        Value::Int(number) => match *number {
            1 => Some(MODE_STARTS),
            2 => Some(MODE_CONTAINS),
            3 => Some(MODE_EXACT),
            _ => None,
        },
        other => match other.to_text().to_lowercase().as_str() {
            "1" => Some(MODE_STARTS),
            "2" => Some(MODE_CONTAINS),
            "3" => Some(MODE_EXACT),
            "regex" => Some(MODE_PATTERN),
            _ => None,
        },
    }
}

/// The write of the level of the send.
///
/// The level is a number, and a text that holds no number is refused with
/// the kind of the value that arrived.
fn the_level_of_the_send(value: &Value) -> Result<Value, String> {
    let number = value
        .to_number_strict()
        .map_err(|_| runtime::expected_number(value))?;
    let level = number as i32;
    state().send_level.store(level, Ordering::Relaxed);
    Ok(Value::Int(level as i64))
}

/// The name of a coordinate mode.
fn mode_text(mode: u8) -> Value {
    Value::Text(MODES[mode as usize].into())
}

/// The name of the method of the send.
fn send_mode_text() -> String {
    SEND_MODES[state().send_mode.load(Ordering::Relaxed) as usize].to_string()
}

/// The name of the encoding of the files, as `A_FileEncoding` spells it.
fn encoding_text() -> String {
    file_encoding().to_string()
}

/// The name of the encoding of the files, as `A_FileEncoding` spells it.
///
/// The state is in this module: the files of the machine ask it here for
/// the encoding they are opened with, and there is one truth about it.
pub fn file_encoding() -> &'static str {
    ENCODINGS[state().encoding.load(Ordering::Relaxed) as usize]
}

/// The encoding the bytes of the files are written in.
///
/// The default of v2 is the code page of the machine, and the tree
/// carries the code page of the machine where the dialect was measured:
/// `CP1252`. The suffix of the raw files is kept, because it says that
/// the file has no byte order mark.
pub fn file_bytes_encoding() -> &'static str {
    match file_encoding() {
        "CP0" => "CP1252",
        other => other,
    }
}

/// The origin of the coordinates of a menu.
///
/// The v1: the mode of the menu is the "Window", and the place of the menu
/// is the place of the window that is in front of the machine. The
/// `CoordMode, Menu, Screen` makes the place of the menu the place of the
/// screen, and the `CoordMode, Menu, Client` makes it the place of the
/// client area of that window.
///
/// Measured on the binary of AutoHotkey v1.1.37.02: the mode that the v1
/// does not name -- the "Event" -- is the "Client" for the place of the
/// menu: the `Menu, MyMenu, Show, 10, 10` of a script of the v1 shows the
/// menu at the place of the client area of the window that was in front.
pub fn the_origin_of_the_menu() -> TheOriginOfTheMenu {
    match state().coord_menu.load(Ordering::Relaxed) {
        SCREEN => TheOriginOfTheMenu::Screen,
        WINDOW => TheOriginOfTheMenu::Window,
        // The "Client" and the "Event": the mode that the v1 does not name
        // is the "Client" for the place of the menu.
        _ => TheOriginOfTheMenu::Client,
    }
}

/// `CoordMode`: the way the coordinates are read.
///
/// Measured on the binary of v2.0.19: the command answers
/// the mode that was there before, and the five targets of v2 are the
/// mouse, the pixels, the caret, the menu and the tooltip. The mode of v2
/// is "Client" when the command is not used.
///
/// The second parameter says what the coordinates are relative to, and
/// it is the screen when it is not said.
///
/// The tree has no windows: the caret, the menu and the tooltip have no
/// coordinates to be relative to, and their modes are kept all the same.
pub fn coord_mode(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let target = text_of(values, 0);
    let relative = text_of(values, 1);
    let relative = if relative.is_empty() {
        "Screen".to_string()
    } else {
        relative
    };
    // The spelling of the two parameters is checked first: v2 says which
    // parameter is invalid before it says that the mode is not carried.
    let target_kind = match target.to_lowercase().as_str() {
        "mouse" => MOUSE,
        "pixel" => PIXEL,
        "caret" => CARET,
        "menu" => MENU,
        "tooltip" => TOOLTIP,
        _ => {
            return Err(RuntimeError {
                message: runtime::invalid_parameter(1, "CoordMode"),
                line,
            });
        }
    };
    let mode = match relative.to_lowercase().as_str() {
        "screen" => SCREEN,
        "window" => WINDOW,
        "client" => CLIENT,
        _ => {
            return Err(RuntimeError {
                message: runtime::invalid_parameter(2, "CoordMode"),
                line,
            });
        }
    };
    match target_kind {
        MOUSE => {
            let previous = state().coord_mouse.swap(mode, Ordering::Relaxed);
            Ok(mode_text(previous))
        }
        PIXEL => {
            let previous = state().coord_pixel.swap(mode, Ordering::Relaxed);
            Ok(mode_text(previous))
        }
        CARET => {
            let previous = state().coord_caret.swap(mode, Ordering::Relaxed);
            Ok(mode_text(previous))
        }
        MENU => {
            let previous = state().coord_menu.swap(mode, Ordering::Relaxed);
            Ok(mode_text(previous))
        }
        _ => {
            let previous = state().coord_tooltip.swap(mode, Ordering::Relaxed);
            Ok(mode_text(previous))
        }
    }
}

/// `CoordMode, Mouse, Screen`: the way the coordinates are read, the way the
/// v1 reads them.
///
/// Measured on the binary of v1.1.37.02: the target that the
/// v1 does not know changes nothing, and the mode that it does not know
/// sets every mode of every target to the "Event" -- the mode that the v1
/// has and does not name. The mode that is not said is the "Screen".
pub fn set_the_coord_mode_of_the_v1(target: &str, relative: &str) {
    let mode = match relative.trim().to_lowercase().as_str() {
        "" | "screen" => SCREEN,
        "window" => WINDOW,
        "client" => CLIENT,
        _ => COORD_EVENT,
    };
    // The target that the v1 does not know changes nothing.
    let wanted = match target.trim().to_lowercase().as_str() {
        "mouse" => &state().coord_mouse,
        "pixel" => &state().coord_pixel,
        "caret" => &state().coord_caret,
        "menu" => &state().coord_menu,
        "tooltip" => &state().coord_tooltip,
        _ => return,
    };
    // The mode that the v1 does not know sets every mode, and not only the
    // one of the target.
    if mode == COORD_EVENT {
        for other in [
            &state().coord_mouse,
            &state().coord_pixel,
            &state().coord_caret,
            &state().coord_menu,
            &state().coord_tooltip,
        ] {
            other.store(COORD_EVENT, Ordering::Relaxed);
        }
        return;
    }
    wanted.store(mode, Ordering::Relaxed);
}

/// `SetTitleMatchMode`: the mode of the matching of the titles, or its
/// speed.
///
/// Measured on the binary of v2.0.19: the command takes the
/// mode -- a number from 1 to 3 or the word "RegEx" -- or the speed -- the
/// word "Fast" or the word "Slow" -- and it answers the value that was
/// there before of the setting it changed. A value that is none of them is
/// refused with "Parameter #1 of SetTitleMatchMode is invalid.".
///
/// The mode is a number from 1 to 3, and the text of a number is a number
/// too: "1" is the mode 1. The word of the pattern does not care about the
/// case, and the tree answers with the word of v2: "RegEx".
///
/// The tree matches the titles the way the mode says, and the mode is
/// handed to the desktop with the question about a window.
pub fn set_title_match_mode(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let invalid = || RuntimeError {
        message: runtime::invalid_parameter(1, "SetTitleMatchMode"),
        line,
    };
    let mode = match values.first() {
        Some(Value::Int(1)) => Some(MODE_STARTS),
        Some(Value::Int(2)) => Some(MODE_CONTAINS),
        Some(Value::Int(3)) => Some(MODE_EXACT),
        Some(Value::Text(text)) if text == "1" => Some(MODE_STARTS),
        Some(Value::Text(text)) if text == "2" => Some(MODE_CONTAINS),
        Some(Value::Text(text)) if text == "3" => Some(MODE_EXACT),
        Some(Value::Text(text)) if text.eq_ignore_ascii_case("regex") => Some(MODE_PATTERN),
        _ => None,
    };
    if let Some(mode) = mode {
        let previous = state().title_match_mode.swap(mode, Ordering::Relaxed);
        return Ok(mode_value(previous));
    }
    // The speed of the matching: the tree reads no text of a window, and
    // the speed changes nothing, and it is kept all the same.
    let speed = match values.first() {
        Some(Value::Text(text)) if text.eq_ignore_ascii_case("fast") => Some(FAST),
        Some(Value::Text(text)) if text.eq_ignore_ascii_case("slow") => Some(SLOW),
        _ => None,
    };
    if let Some(speed) = speed {
        let previous = state().title_match_speed.swap(speed, Ordering::Relaxed);
        return Ok(Value::Text(SPEEDS[previous as usize].into()));
    }
    Err(invalid())
}

/// The mode of the matching of the titles that the script has set.
///
/// The runtime hands it to the desktop with the question about a window.
pub fn title_match_mode() -> TitleMatch {
    match state().title_match_mode.load(Ordering::Relaxed) {
        MODE_STARTS => TitleMatch::Starts,
        MODE_EXACT => TitleMatch::Exact,
        MODE_PATTERN => TitleMatch::Pattern,
        _ => TitleMatch::Contains,
    }
}

/// Whether the text of a hidden control is read (`DetectHiddenText`).
///
/// The `WinGetText` of the v1 skips a control whose window is not visible
/// while the setting is off (source `lib/win.cpp`, `EnumChildGetText`), and
/// the setting is on by default.
pub fn detect_hidden_text() -> bool {
    state().detect_hidden_text.load(Ordering::Relaxed) != 0
}

/// The value of the mode of the matching of the titles.
///
/// The mode is a number from 1 to 3, and the pattern is the word of v2:
/// "RegEx".
fn mode_value(mode: u8) -> Value {
    if mode == MODE_PATTERN {
        Value::Text("RegEx".into())
    } else {
        Value::Int(mode as i64)
    }
}

/// `DetectHiddenWindows`: the hidden windows are seen by the window commands.
///
/// Measured on the binary of v2.0.19: the command answers the
/// value that was there before. The parameter is a boolean of any kind: what
/// is not zero is true.
///
/// The windows of this desktop are the ones of the compositor, and it has no
/// hidden ones: the setting changes nothing, and it is kept all the same.
pub fn set_detect_hidden_windows(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = values.first().map(|value| value.truthy()).unwrap_or(false);
    let previous = state()
        .detect_hidden_windows
        .swap(wanted as i32, Ordering::Relaxed);
    Ok(Value::Int(previous as i64))
}

/// Whether the hidden windows are seen by the window commands.
///
/// Measured on the binary of v1.1.37.02: the setting is
/// "Off" at the start of a script of the v1, and the command that changes
/// it answers the value that was there before.
///
/// The setting is the one that decides which windows the enumeration of
/// the machine walks: the hidden ones are left out, and the windows that
/// the compositor has cloaked -- the windows of another virtual desktop --
/// are left out as well. Measured on the binaries of v1.1.37.02 and of
/// v2.0.33: with the setting off the list of the windows is
/// the visible ones that are not cloaked, and with it on the list is every
/// window of the machine.
pub fn detect_hidden_windows() -> bool {
    state().detect_hidden_windows.load(Ordering::Relaxed) != 0
}

/// `DetectHiddenText`: the text of the hidden windows is read.
///
/// Measured on the binary of v2.0.19: the command answers the
/// value that was there before.
///
/// The tree reads no text of a window, hidden or not: the setting changes
/// nothing, and it is kept all the same.
pub fn set_detect_hidden_text(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = values.first().map(|value| value.truthy()).unwrap_or(false);
    let previous = state()
        .detect_hidden_text
        .swap(wanted as i32, Ordering::Relaxed);
    Ok(Value::Int(previous as i64))
}

/// `SetWinDelay`: the pause after a windowing function.
///
/// Measured on the binary of v2.0.19: the command answers the
/// delay that was there before, and the delay of v2 is 100 when the command
/// is not used. A delay of -1 is no pause at all, and a delay of 0 is the
/// smallest one.
///
/// The pause is done after every windowing function except `WinActive` and
/// `WinExist`, the way v2 does it.
pub fn set_win_delay(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let delay = number_argument(values, 0, "SetWinDelay", line)? as i64;
    let previous = state().win_delay.swap(delay as i32, Ordering::Relaxed);
    Ok(Value::Int(previous as i64))
}

/// The pause that follows a windowing function.
///
/// The pause of v2 is not done after `WinActive` and `WinExist`, and a delay
/// of -1 is no pause at all.
pub fn the_win_delay() -> i64 {
    state().win_delay.load(Ordering::Relaxed) as i64
}

/// `SetControlDelay`: the pause after a change of a control.
///
/// Measured on the binary of v2.0.19: the command answers the
/// delay that was there before, the delay of v2 is 20 when the command is
/// not used, and a delay that is not a number from -1 to 2147483647 is
/// refused. A delay of -1 is no pause at all, and a delay of 0 is the
/// smallest one.
///
/// The tree has no controls of a window: the delay changes nothing, and it
/// is kept all the same.
pub fn set_control_delay(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let delay = number_argument(values, 0, "SetControlDelay", line)? as i64;
    if !(-1..=2147483647).contains(&delay) {
        return Err(RuntimeError {
            message: runtime::invalid_parameter(1, "SetControlDelay"),
            line,
        });
    }
    let previous = state().control_delay.swap(delay as i32, Ordering::Relaxed);
    Ok(Value::Int(previous as i64))
}

/// The delay of the controls of the v1, and the one that was there before.
///
/// Measured on the binary of v1.1.37.02: the v1 does not
/// check the delay, and the number that does not fit in the machine wraps
/// around it.
pub fn set_the_control_delay_of_the_v1(delay: i32) -> i32 {
    state().control_delay.swap(delay, Ordering::Relaxed)
}

/// `SetRegView`: the view of the registry.
///
/// Measured on the binary of v2.0.19: the command answers the
/// view that was there before, and the view of v2 is "Default" when the
/// command is not used. The view is 32, 64 or the word "Default", and the
/// answer is always a text.
///
/// The tree does not carry the registry: the view changes nothing, and it is
/// kept all the same.
pub fn set_reg_view(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let wanted = match values.first() {
        Some(Value::Int(32)) => REG_32,
        Some(Value::Int(64)) => REG_64,
        Some(Value::Text(text)) if text == "32" => REG_32,
        Some(Value::Text(text)) if text == "64" => REG_64,
        Some(Value::Text(text)) if text.eq_ignore_ascii_case("default") => REG_DEFAULT,
        _ => {
            return Err(RuntimeError {
                message: runtime::invalid_parameter(1, "SetRegView"),
                line,
            });
        }
    };
    let previous = state().reg_view.swap(wanted, Ordering::Relaxed);
    Ok(Value::Text(reg_view_text(previous).into()))
}

/// The name of the view of the registry, as `A_RegView` spells it.
fn reg_view_text(view: i32) -> String {
    match view {
        REG_32 => "32".to_string(),
        REG_64 => "64".to_string(),
        _ => "Default".to_string(),
    }
}

/// `SetMouseDelay`: the pause after a movement of the mouse.
///
/// The delay of the `Play` method is the one of `SendPlay`, and the
/// tree does not post the messages of that method: the delay is carried
/// and reported, and the pause between two movements is the one of the
/// pointer of the box.
pub fn set_mouse_delay(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let delay = number_argument(values, 0, "SetMouseDelay", line)? as i64;
    let mode = text_of(values, 1);
    let play = match mode.to_lowercase().as_str() {
        "" => false,
        "play" => true,
        _ => {
            return Err(RuntimeError {
                message: runtime::invalid_parameter(2, "SetMouseDelay"),
                line,
            });
        }
    };
    if play {
        let previous = state().mouse_delay_play.swap(delay as i32, Ordering::Relaxed);
        return Ok(Value::Int(previous as i64));
    }
    let previous = state().mouse_delay.swap(delay as i32, Ordering::Relaxed);
    // The pointer of the box pauses between two movements.
    rt.desktop()
        .set_mouse_delay(delay)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Int(previous as i64))
}

/// `SetDefaultMouseSpeed`: the speed of the pointer.
///
/// The speed of v2 is from 0 to 100, and 0 moves the pointer at once.
/// The pointer of the box moves in steps, and the speed is the number of
/// them.
pub fn set_default_mouse_speed(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let speed = number_argument(values, 0, "SetDefaultMouseSpeed", line)?;
    if !(0.0..=100.0).contains(&speed) {
        return Err(RuntimeError {
            message: runtime::invalid_parameter(1, "SetDefaultMouseSpeed"),
            line,
        });
    }
    let speed = speed as i64;
    let previous = state().mouse_speed.swap(speed as i32, Ordering::Relaxed);
    rt.desktop()
        .set_mouse_speed(speed)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })?;
    Ok(Value::Int(previous as i64))
}

/// `SetStoreCapsLockMode`: whether the state of the caps lock is put back.
///
/// v2 has no boolean of its own: a number is true when it is not zero,
/// and a text is true when it is not empty.
pub fn set_store_caps_lock_mode(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let setting = values.first().map(|value| value.truthy()).unwrap_or(false);
    let previous = state().caps_lock.swap(setting as i32, Ordering::Relaxed);
    Ok(Value::Int(previous as i64))
}

/// Whether the errors of the COM are raised.
///
/// The v1 has the setting: the `ComObjError` of the v1 turns it on and off,
/// and it answers the value that was there before. The default of the v1
/// is the "on", and the v2 has no such setting.
pub fn com_obj_error() -> bool {
    state().com_obj_error.load(Ordering::Relaxed) != 0
}

/// The errors of the COM are raised, or they are not.
pub fn set_com_obj_error(on: bool) {
    state().com_obj_error.store(on as i32, Ordering::Relaxed);
}

/// `GetKeyName`: the name of the key.
///
/// The name is the one v2 gives the key. A name the tree does not know
/// is the empty string, the way v2 answers a name it does not know.
pub fn get_key_name(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Text(key_name(&text_of(values, 0)).into()))
}

/// `GetKeySC`: the code of the Linux input event of the key.
///
/// The code of the event is the one the box writes to its device. It is
/// not the scan code of the PC keyboard: the two numberings part company
/// on the extended keys.
pub fn get_key_sc(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Int(key_event(&text_of(values, 0)) as i64))
}

/// `GetKeyVK`: the virtual key code of Windows of the key.
pub fn get_key_vk(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    _line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    Ok(Value::Int(key_code(&text_of(values, 0)) as i64))
}

/// `SendText`: the text, typed as it stands.
///
/// The braces of v2 are not read here: the text goes to the keyboard as
/// it is written, one character at a time.
pub fn send_text(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let raw = text_of(values, 0);
    let text = if rt.dialect().is_the_v1() {
        raw
    } else {
        rt.interpolate(&raw, line)?
    };
    rt.desktop()
        .type_text(&text)
        .map(Value::text)
        .map_err(|reason| RuntimeError {
            message: reason,
            line,
        })
}

/// `SendEvent`: the keys, sent the way the box sends them.
///
/// The event method of v2 is the method of Windows, and the tree has one
/// keyboard: the keys go through it, the way `Send` sends them.
pub fn send_event(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if rt.dialect().is_the_v1() {
        return crate::builtins::send_without_play_redirect(rt, values, line);
    }
    send_keys(rt, values, line)
}

/// `SendInput`: the keys, sent the way the box sends them.
///
/// The input method of v2 is the method of the keyboard of the box: the
/// keys go through it, the way `Send` sends them.
pub fn send_input(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if rt.dialect().is_the_v1() {
        return crate::builtins::send_without_play_redirect(rt, values, line);
    }
    send_keys(rt, values, line)
}

/// `SendPlay`: deliver keystrokes using the `Play` method (`WH_JOURNALPLAYBACK`
/// with automatic `SendInput` fallback on Windows; paced keyboard delivery on
/// Unix), honoring `A_KeyDelayPlay` and `A_KeyDurationPlay`.
pub fn send_play(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    crate::builtins::send_play_impl(rt, values, line)
}

/// Whether `A_SendMode` is currently `"Play"`.
pub fn send_mode_is_play() -> bool {
    state().send_mode.load(Ordering::Relaxed) == PLAY
}

/// Active `(A_KeyDelayPlay, A_KeyDurationPlay)` timings in milliseconds.
pub fn play_delays() -> (i64, i64) {
    (
        state().key_delay_play.load(Ordering::Relaxed) as i64,
        state().key_duration_play.load(Ordering::Relaxed) as i64,
    )
}

/// The level of the events the script sends: the one `SendLevel` set.
pub fn the_send_level() -> i64 {
    state().send_level.load(Ordering::Relaxed) as i64
}

/// The level of the events the script sends is made the one given, with no
/// answer: the replacement of a hotstring is sent at the level zero, and the
/// level of the script is put back after it.
pub fn the_send_level_is(level: i64) {
    state().send_level.store(level as i32, Ordering::Relaxed);
}

/// The character that ended the abbreviation of the last hotstring that
/// fired: `A_EndChar`, and zero when the hotstring needed no ending
/// character.
pub fn the_end_char() -> i32 {
    state().end_char.load(Ordering::Relaxed)
}

/// `A_EndChar` is made the character given.
pub fn the_end_char_is(character: char) {
    state().end_char.store(character as i32, Ordering::Relaxed);
}

/// `SendLevel`: the level of the events the script sends.
///
/// The level tells the hotkeys which of the artificial events they are
/// to ignore. The events the script sends carry the level in the mark of
/// them (the Windows backend writes it in `dwExtraInfo`, the way the
/// official does), and the hook of the keyboard lets a hotkey fire on an
/// artificial event only when the level of the event is above the level
/// of the hotkey.
pub fn send_level(
    rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    if rt.dialect().is_the_v1() {
        let level = values
            .first()
            .and_then(|v| v.to_text().trim().parse::<i32>().ok());
        let Some(level) = level.filter(|l| (0..=100).contains(l)) else {
            return Ok(Value::Int(state().send_level.load(Ordering::Relaxed) as i64));
        };
        let previous = state().send_level.swap(level, Ordering::Relaxed);
        return Ok(Value::Int(previous as i64));
    }
    let level = number_argument(values, 0, "SendLevel", line)?;
    if !(0.0..=100.0).contains(&level) {
        return Err(RuntimeError {
            message: runtime::invalid_parameter(1, "SendLevel"),
            line,
        });
    }
    let previous = state().send_level.swap(level as i32, Ordering::Relaxed);
    Ok(Value::Int(previous as i64))
}

/// The keys of a spec, sent the way the tree sends them.
///
/// The tree sends the keys with one `Send`, so the names of v2 that
/// send keys -- `SendEvent`, `SendInput` and `Send` -- send them the
/// same way.
fn send_keys(rt: &mut Runtime<'_>, values: &[Value], line: u32) -> Result<Value, RuntimeError> {
    let send = crate::builtins::find("send").expect("the tree carries Send");
    (send.handler)(rt, values, line, send.variant)
}

/// Set `A_SendMode` (`"Input"`, `"Event"`, `"Play"`, or `"InputThenPlay"`).
pub fn set_send_mode(mode: &str) -> Result<&'static str, String> {
    let wanted = mode.trim().to_lowercase();
    let found = match wanted.as_str() {
        "input" => INPUT,
        "event" => EVENT,
        "play" => PLAY,
        "inputthenplay" => INPUT_THEN_PLAY,
        _ => return Err(runtime::invalid_parameter(1, "SendMode")),
    };
    state().send_mode.store(found, Ordering::Relaxed);
    Ok(SEND_MODES[found as usize])
}

/// `SetKeyDelay`: the pause between the keys.
///
/// The gap between the keys of the box is the one that was measured on
/// the lab box, and it is the gap that makes every key of
/// a burst count. The delay of v2 is carried and reported, and the gap
/// of the keyboard is the one that is used.
pub fn set_key_delay(
    _rt: &mut Runtime<'_>,
    values: &[Value],
    line: u32,
    _variant: u8,
) -> Result<Value, RuntimeError> {
    let delay = optional_number_argument(values, 0, "SetKeyDelay", line)?.map(|n| n as i32);
    let duration = optional_number_argument(values, 1, "SetKeyDelay", line)?.map(|n| n as i32);
    let mode = text_of(values, 2);
    let play = match mode.to_lowercase().as_str() {
        "" => false,
        "play" => true,
        _ => {
            return Err(RuntimeError {
                message: runtime::invalid_parameter(3, "SetKeyDelay"),
                line,
            });
        }
    };
    if let Some(delay) = delay {
        if play {
            state().key_delay_play.store(delay, Ordering::Relaxed);
        } else {
            state().key_delay.store(delay, Ordering::Relaxed);
        }
    }
    if let Some(duration) = duration {
        if play {
            state().key_duration_play.store(duration, Ordering::Relaxed);
        } else {
            state().key_duration.store(duration, Ordering::Relaxed);
        }
    }
    Ok(Value::Text("".into()))
}

/// `FileEncoding`: the encoding the files are opened with.
///
/// The name has to be one of the encodings of the tree: a file read
/// with an encoding the tree does not know is a file read as something
/// else. The tree carries one code page -- `CP1252`, the one of the
/// machine where the dialect was measured -- and a name of another one
/// is refused with the message v2 gives for a name it does not know.
///
/// The name is carried the way v2 carries it: `utf-8` becomes `UTF-8`,
/// and the suffix `-RAW` is kept.
pub fn set_file_encoding(name: &str) -> Result<&'static str, String> {
    let wanted = name.trim().to_uppercase();
    // The v2 of the tree does not carry the CP437 of the v1: the test of the
    // v2 dialect pins that refusal. The FileEncoding of the v1 carries it
    // through set_file_encoding_of_the_v1.
    if wanted == "CP437" {
        return Err(format!(
            "the code page {wanted} is not one this runtime carries: it knows the code page of the machine (CP1252)."
        ));
    }
    set_the_file_encoding(&wanted)
}

/// The encoding of the files that the `FileEncoding` of the v1 sets.
///
/// Read in the source of v1.1.37.02 (`script.cpp`, ACT_FILEENCODING): the
/// v1 carries the CP437 as well, and the handler normalizes CP65001 to
/// UTF-8 and CP1200 to UTF-16 first.
pub fn set_file_encoding_of_the_v1(name: &str) -> Result<&'static str, String> {
    set_the_file_encoding(&name.trim().to_uppercase())
}

/// Store the encoding whose name is the upper-case name of the tree.
fn set_the_file_encoding(wanted: &str) -> Result<&'static str, String> {
    let found = ENCODINGS
        .iter()
        .position(|encoding| *encoding == wanted);
    let found = match found {
        Some(found) => found,
        None => {
            // v2 takes any code page of the machine and resolves it to
            // the code page of the machine. The tree carries one of them,
            // and it says which one it is.
            if is_a_code_page(wanted) {
                return Err(format!(
                    "the code page {wanted} is not one this runtime carries: it knows the code page of the machine (CP1252)."
                ));
            }
            return Err(runtime::invalid_parameter(1, "FileEncoding"));
        }
    };
    state().encoding.store(found as u8, Ordering::Relaxed);
    Ok(ENCODINGS[found])
}

/// Whether a name is the name of a code page.
///
/// The name of a code page is `CP` and a number: `CP0` is the code page
/// of the machine, and `CP1252` is the one that the tree carries.
pub(crate) fn is_a_code_page(name: &str) -> bool {
    let Some(number) = name.strip_prefix("CP") else {
        return false;
    };
    !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit())
}

/// The text of the argument at this place, or the empty string.
fn text_of(values: &[Value], index: usize) -> String {
    values
        .get(index)
        .map(|value| value.to_text())
        .unwrap_or_default()
}

/// The number of the argument at this place, as the maths wants it.
///
/// A string that holds a number is a number; a string that holds
/// anything else is not one, and the message names the parameter and
/// the kind that arrived, the way v2 names them.
fn number_argument(
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<f64, RuntimeError> {
    let value = values.get(index).cloned().unwrap_or(Value::Int(0));
    value.to_number_strict().map_err(|_| RuntimeError {
        message: runtime::requires(index + 1, name, TypeName::Number, &value),
        line,
    })
}

/// Optional numeric parameter: omitted/`unset` leaves the setting unchanged, while
/// a supplied non-numeric value raises the v2 `TypeError` parameter message.
fn optional_number_argument(
    values: &[Value],
    index: usize,
    name: &str,
    line: u32,
) -> Result<Option<f64>, RuntimeError> {
    let Some(value) = values.get(index) else {
        return Ok(None);
    };
    if matches!(value, Value::Unset) {
        return Ok(None);
    }
    value.to_number_strict().map(Some).map_err(|_| RuntimeError {
        message: runtime::requires(index + 1, name, TypeName::Number, value),
        line,
    })
}

// -- the keys -------------------------------------------------------------------

/// One key of the tree.
///
/// The name is the one v2 gives the key, the event is the name of the
/// Linux input event, and the code is the virtual key code of Windows.
struct Key {
    /// The name v2 gives the key.
    name: String,
    /// The code of the Linux input event.
    event: u16,
    /// The virtual key code of Windows.
    code: u32,
}

/// The keys the tree carries, by the name v2 gives them.
const KEYS: &[(&str, &str, u32)] = &[
    ("Escape", "ESC", 0x1b),
    ("Space", "SPACE", 0x20),
    ("Tab", "TAB", 0x09),
    ("Enter", "ENTER", 0x0d),
    ("Backspace", "BACKSPACE", 0x08),
    ("CapsLock", "CAPSLOCK", 0x14),
    ("Numlock", "NUMLOCK", 0x90),
    ("ScrollLock", "SCROLLLOCK", 0x91),
    ("PrintScreen", "SYSRQ", 0x2c),
    ("Pause", "PAUSE", 0x13),
    ("Delete", "DELETE", 0x2e),
    ("Insert", "INSERT", 0x2d),
    ("Home", "HOME", 0x24),
    ("End", "END", 0x23),
    ("PgUp", "PAGEUP", 0x21),
    ("PgDn", "PAGEDOWN", 0x22),
    ("Up", "UP", 0x26),
    ("Down", "DOWN", 0x28),
    ("Left", "LEFT", 0x25),
    ("Right", "RIGHT", 0x27),
    ("Control", "LEFTCTRL", 0x11),
    ("Shift", "LEFTSHIFT", 0x10),
    ("Alt", "LEFTALT", 0x12),
    ("LWin", "LEFTMETA", 0x5b),
    ("RWin", "RIGHTMETA", 0x5c),
    ("RControl", "RIGHTCTRL", 0xa3),
    ("LShift", "LEFTSHIFT", 0xa0),
    ("LAlt", "LEFTALT", 0xa4),
    ("RAlt", "RIGHTALT", 0xa5),
    ("Numpad0", "KP0", 0x60),
    ("Numpad1", "KP1", 0x61),
    ("Numpad2", "KP2", 0x62),
    ("Numpad3", "KP3", 0x63),
    ("Numpad4", "KP4", 0x64),
    ("Numpad5", "KP5", 0x65),
    ("Numpad6", "KP6", 0x66),
    ("Numpad7", "KP7", 0x67),
    ("Numpad8", "KP8", 0x68),
    ("Numpad9", "KP9", 0x69),
    ("NumpadEnter", "KPENTER", 0x0d),
    ("NumpadAdd", "KPPLUS", 0x6b),
    ("NumpadSub", "KPMINUS", 0x6d),
    ("NumpadDiv", "KPSLASH", 0x6f),
    ("NumpadDot", "KPDOT", 0x6e),
    ("NumpadClear", "KP5", 0x0c),
    ("F1", "F1", 0x70),
    ("F2", "F2", 0x71),
    ("F3", "F3", 0x72),
    ("F4", "F4", 0x73),
    ("F5", "F5", 0x74),
    ("F6", "F6", 0x75),
    ("F7", "F7", 0x76),
    ("F8", "F8", 0x77),
    ("F9", "F9", 0x78),
    ("F10", "F10", 0x79),
    ("Volume_Mute", "MUTE", 0xad),
    ("Volume_Down", "VOLUMEDOWN", 0xae),
    ("Volume_Up", "VOLUMEUP", 0xaf),
    ("-", "MINUS", 0xbd),
    ("=", "EQUAL", 0xbb),
    ("[", "LEFTBRACE", 0xdb),
    ("]", "RIGHTBRACE", 0xdd),
    (";", "SEMICOLON", 0xba),
    ("'", "APOSTROPHE", 0xde),
    ("`", "GRAVE", 0xc0),
    ("\\", "BACKSLASH", 0xdc),
    (",", "COMMA", 0xbc),
    (".", "DOT", 0xbe),
    ("/", "SLASH", 0xbf),
];

/// The modifiers, by the names a script writes for them.
///
/// The tree takes the generic name and the name of the left key for the
/// same key -- the box has one control, on the left -- and v2 has a name
/// for each of them. The name the script wrote is the name it gets.
const MODIFIERS: &[(&str, &str, &str, u32)] = &[
    ("ctrl", "Control", "LEFTCTRL", 0x11),
    ("control", "Control", "LEFTCTRL", 0x11),
    ("lctrl", "LControl", "LEFTCTRL", 0xa2),
    ("lcontrol", "LControl", "LEFTCTRL", 0xa2),
    ("ctrlleft", "LControl", "LEFTCTRL", 0xa2),
    ("rctrl", "RControl", "RIGHTCTRL", 0xa3),
    ("rcontrol", "RControl", "RIGHTCTRL", 0xa3),
    ("ctrlright", "RControl", "RIGHTCTRL", 0xa3),
    ("shift", "Shift", "LEFTSHIFT", 0x10),
    ("lshift", "LShift", "LEFTSHIFT", 0xa0),
    ("shiftleft", "LShift", "LEFTSHIFT", 0xa0),
    ("alt", "Alt", "LEFTALT", 0x12),
    ("lalt", "LAlt", "LEFTALT", 0xa4),
    ("altleft", "LAlt", "LEFTALT", 0xa4),
    ("ralt", "RAlt", "RIGHTALT", 0xa5),
    ("altright", "RAlt", "RIGHTALT", 0xa5),
    ("lwin", "LWin", "LEFTMETA", 0x5b),
    ("winleft", "LWin", "LEFTMETA", 0x5b),
    ("rwin", "RWin", "RIGHTMETA", 0x5c),
    ("winright", "RWin", "RIGHTMETA", 0x5c),
];

/// The name v2 gives the key of this name.
///
/// A name the tree does not know is the empty string, the way v2 answers
/// a name it does not know.
pub(crate) fn key_name(name: &str) -> String {
    match find_key(name) {
        Some(key) => key.name,
        None => String::new(),
    }
}

/// The code of the Linux input event of the key of this name.
///
/// A name the tree does not know is the zero, the way v2 answers it.
pub(crate) fn key_event(name: &str) -> u16 {
    match find_key(name) {
        Some(key) => key.event,
        None => 0,
    }
}

/// The virtual key code of Windows of the key of this name.
///
/// A name the tree does not know is the zero, the way v2 answers it.
pub(crate) fn key_code(name: &str) -> u32 {
    match find_key(name) {
        Some(key) => key.code,
        None => 0,
    }
}

/// The key of this name, when the tree knows it.
///
/// The name is the one the script writes: the name of v2, the name of a
/// character, or one of the aliases of the tree (`Esc`, `Return`,
/// `CtrlLeft`...).
fn find_key(name: &str) -> Option<Key> {
    if name.is_empty() {
        return None;
    }
    // The name is not trimmed: the space is a key of its own.
    let wanted = name.to_lowercase();
    // The modifiers: the name the script wrote is the name it gets.
    if let Some((_, answer, event, code)) = MODIFIERS
        .iter()
        .find(|(spelling, _, _, _)| *spelling == wanted)
    {
        return Some(Key {
            name: answer.to_string(),
            event: event_of(event),
            code: *code,
        });
    }
    // The name of v2.
    if let Some((answer, event, code)) = KEYS
        .iter()
        .find(|(key, _, _)| key.eq_ignore_ascii_case(&wanted))
    {
        return Some(Key {
            name: answer.to_string(),
            event: event_of(event),
            code: *code,
        });
    }
    // A letter or a digit is named after itself.
    if let Some(key) = character_key(&wanted) {
        return Some(key);
    }
    // The aliases of the tree: they name an event, and the event names
    // the key.
    let event = keys::resolve_name(&wanted).ok().or_else(|| {
        // A mark of the layout is typed with a key of its own: the `!`
        // is the `1` key with the shift held.
        let mut chars = wanted.chars();
        let first = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        keys::character_stroke(first).map(|(code, _)| code)
    })?;
    key_of_event(event)
}

/// The key of an event of the Linux input, when the tree knows it.
fn key_of_event(event: u16) -> Option<Key> {
    if let Some((_, answer, _, code)) = MODIFIERS
        .iter()
        .find(|(_, _, name, _)| event_of(name) == event)
    {
        return Some(Key {
            name: answer.to_string(),
            event,
            code: *code,
        });
    }
    if let Some((answer, _, code)) = KEYS.iter().find(|(_, name, _)| event_of(name) == event) {
        return Some(Key {
            name: answer.to_string(),
            event,
            code: *code,
        });
    }
    // The letters and the digits are named after themselves.
    let name = keys::EVDEV
        .iter()
        .find(|(_, code)| *code == event)
        .map(|(name, _)| *name)?;
    let mut chars = name.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if first.is_ascii_alphabetic() {
        let capital = first.to_ascii_uppercase();
        return Some(Key {
            name: first.to_lowercase().to_string(),
            event,
            code: capital as u32,
        });
    }
    if first.is_ascii_digit() {
        return Some(Key {
            name: first.to_string(),
            event,
            code: first as u32,
        });
    }
    None
}

/// The key of a letter or of a digit.
///
/// The letters and the digits are named after themselves: the name of the
/// `a` key is `a`, and the code of the letter is the code of its
/// capital.
fn character_key(character: &str) -> Option<Key> {
    let mut chars = character.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if first.is_ascii_alphabetic() {
        let capital = first.to_ascii_uppercase();
        let event = event_of(&capital.to_string());
        return Some(Key {
            name: first.to_lowercase().to_string(),
            event,
            code: capital as u32,
        });
    }
    if first.is_ascii_digit() {
        let event = event_of(&first.to_string());
        return Some(Key {
            name: first.to_string(),
            event,
            code: first as u32,
        });
    }
    // The space is a key of its own, and v2 names it.
    if first == ' ' {
        return Some(Key {
            name: "Space".to_string(),
            event: event_of("SPACE"),
            code: 0x20,
        });
    }
    None
}

/// The code of the Linux input event of this name.
fn event_of(event: &str) -> u16 {
    keys::EVDEV
        .iter()
        .find(|(name, _)| *name == event)
        .map(|(_, code)| *code)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
use crate::desktop::{Clipboard, Com, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, Windows, WindowsChange, WindowsRead};
    use crate::runtime::Clock;
    use core::time::Duration;

    /// A desktop that records what it was asked to do.
    #[derive(Debug, Default)]
    struct Fake {
        /// The text that was typed.
        typed: Vec<String>,
        /// The keys that were pressed.
        pressed: Vec<String>,
        /// The speed of the pointer, when it was set.
        speed: Option<i64>,
        /// The delay of the pointer, when it was set.
        delay: Option<i64>,
    }

    impl Desktop for Fake {}
    impl Pictures for Fake {}
    impl Network for Fake {}
    impl Sound for Fake {}
    impl Machine for Fake {}
    impl Dialogs for Fake {}

    impl Files for Fake {}

    impl Clipboard for Fake {}

    impl Timers for Fake {}

    impl Hotkeys for Fake {}

        impl Windows for Fake {}
    impl WindowsRead for Fake {
    }
    impl WindowsChange for Fake {
    }

    impl Native for Fake {}
    impl Com for Fake {}

    impl Keyboard for Fake {
        fn type_text(&mut self, text: &str) -> Result<String, String> {
            self.typed.push(text.to_string());
            Ok(String::new())
        }
        fn press_key(&mut self, name: &str, _modifiers: &[String]) -> Result<String, String> {
            self.pressed.push(name.to_string());
            Ok(String::new())
        }
    }

    impl Pointer for Fake {
        fn click(
            &mut self,
            _x: i64,
            _y: i64,
            _button: &str,
            _count: u32,
        ) -> Result<String, String> {
            Ok(String::new())
        }
        fn set_mouse_speed(&mut self, speed: i64) -> Result<String, String> {
            self.speed = Some(speed);
            Ok(String::new())
        }
        fn set_mouse_delay(&mut self, delay: i64) -> Result<String, String> {
            self.delay = Some(delay);
            Ok(String::new())
        }
    }

    impl Screen for Fake {
        fn capture(
            &mut self,
            _x: i64,
            _y: i64,
            _width: i64,
            _height: i64,
            _filename: &str,
        ) -> Result<String, String> {
            Ok(String::new())
        }
        fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
            Ok(String::new())
        }
    }

    impl Processes for Fake {
        fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
            Ok((0, String::new(), String::new()))
        }
    }

    /// The clock of the tests: it counts from an arbitrary origin.
    #[derive(Debug)]
    struct TheClock;

    impl Clock for TheClock {
        fn now_ms(&self) -> u64 {
            1234
        }
        fn sleep_ms(&mut self, _millis: u64) {}
    }

    /// Put the state back the way v2 starts it.
    fn reset() {
        put_the_state_back();
    }

    /// Run a body against a runtime that asks a fake desktop, and give
    /// the fake back.
    fn with_runtime<F: FnOnce(&mut Runtime<'_>)>(body: F) -> Fake {
        let mut desktop = Fake::default();
        let mut clock = TheClock;
        {
            let mut rt = Runtime::with_clock(&mut desktop, &mut clock, Duration::from_secs(10));
            body(&mut rt);
        }
        desktop
    }

    /// The value of the built-in variable of the settings of this name.
    fn value(name: &str) -> Value {
        match value_of(name) {
            Some(Ok(value)) => value,
            Some(Err(reason)) => {
                panic!("{name} answered with a reason instead of a value: {reason}")
            }
            None => panic!("{name} is not a setting of this module"),
        }
    }

    #[test]
    fn the_defaults_are_the_ones_of_v2() {
        let _turn = Turn::take();
        reset();
        // Measured on the binary of v2.0.19.
        assert_eq!(value("coordmodemouse"), Value::Text("Client".into()));
        assert_eq!(value("coordmodepixel"), Value::Text("Client".into()));
        assert_eq!(value("defaultmousespeed"), Value::Int(2));
        assert_eq!(value("fileencoding"), Value::Text("CP0".into()));
        assert_eq!(value("keydelay"), Value::Int(10));
        assert_eq!(value("keydelayplay"), Value::Int(-1));
        assert_eq!(value("keyduration"), Value::Int(-1));
        assert_eq!(value("keydurationplay"), Value::Int(-1));
        assert_eq!(value("listlines"), Value::Int(1));
        assert_eq!(value("menumaskkey"), Value::Text("vk11sc01D".into()));
        assert_eq!(value("mousedelay"), Value::Int(10));
        assert_eq!(value("mousedelayplay"), Value::Int(-1));
        assert_eq!(value("sendlevel"), Value::Int(0));
        assert_eq!(value("sendmode"), Value::Text("Input".into()));
        assert_eq!(value("storecapslockmode"), Value::Int(1));
        assert_eq!(value("allowmainwindow"), Value::Int(1));
        // Measured on the binary of v2.0.19.
        assert_eq!(value("titlematchmode"), Value::Int(2));
        assert_eq!(value("titlematchmodespeed"), Value::Text("Fast".into()));
        assert_eq!(value("controldelay"), Value::Int(20));
        assert_eq!(value("regview"), Value::Text("Default".into()));
        assert_eq!(value("coordmodecaret"), Value::Text("Client".into()));
        assert_eq!(value("coordmodemenu"), Value::Text("Client".into()));
        assert_eq!(value("coordmodetooltip"), Value::Text("Client".into()));
    }

    #[test]
    fn the_encoding_of_the_files_is_the_one_v2_carries() {
        let _turn = Turn::take();
        reset();
        // Measured on the binary of v2.0.19.
        assert_eq!(value("fileencoding"), Value::Text("CP0".into()));
        assert_eq!(set_file_encoding("utf-8"), Ok("UTF-8"));
        assert_eq!(value("fileencoding"), Value::Text("UTF-8".into()));
        // The suffix of the raw files is kept, the way v2 keeps it.
        assert_eq!(set_file_encoding("UTF-16-RAW"), Ok("UTF-16-RAW"));
        assert_eq!(value("fileencoding"), Value::Text("UTF-16-RAW".into()));
        // The bytes of a file are UTF-16 when the encoding says so, and
        // the suffix of the raw files is kept: it says that the file has
        // no byte order mark.
        assert_eq!(file_bytes_encoding(), "UTF-16-RAW");
        assert_eq!(set_file_encoding("CP0"), Ok("CP0"));
        // The bytes of a file are the code page of the machine, the one
        // where the dialect was measured.
        assert_eq!(file_bytes_encoding(), "CP1252");
        // Measured on the binary of v2.0.19: the name of
        // the code page is carried, and the variable keeps it.
        assert_eq!(set_file_encoding("CP1252"), Ok("CP1252"));
        assert_eq!(value("fileencoding"), Value::Text("CP1252".into()));
        assert_eq!(file_bytes_encoding(), "CP1252");
        // A name that v2 does not know is refused with the message of
        // v2.
        assert_eq!(
            set_file_encoding("ANSI"),
            Err("Parameter #1 of FileEncoding is invalid.".to_string())
        );
        // A code page that the tree does not carry is refused with the
        // reason of its own: the tree carries one code page.
        assert_eq!(
            set_file_encoding("CP437"),
            Err("the code page CP437 is not one this runtime carries: it knows the code page of the machine (CP1252)."
                .to_string())
        );
    }

    #[test]
    fn the_modes_of_the_caret_the_menu_and_the_tooltip_are_kept() {
        let _turn = Turn::take();
        reset();
        // Measured on the binary of v2.0.19: the mode of v2
        // is "Client" when the command is not used, and the command answers
        // the mode that was there before.
        for name in ["coordmodecaret", "coordmodemenu", "coordmodetooltip"] {
            assert_eq!(value(name), Value::Text("Client".into()), "{name}");
        }
        with_runtime(|rt| {
            let previous =
                coord_mode(rt, &[text("Caret"), text("Screen")], 1, 0).expect("the mode changes");
            assert_eq!(previous, Value::Text("Client".into()));
        });
        assert_eq!(value("coordmodecaret"), Value::Text("Screen".into()));
        // The menu and the tooltip are a mode of their own.
        assert_eq!(value("coordmodemenu"), Value::Text("Client".into()));
        assert_eq!(value("coordmodetooltip"), Value::Text("Client".into()));
    }

    #[test]
    fn the_mode_of_the_matching_of_the_titles_is_kept() {
        let _turn = Turn::take();
        reset();
        // Measured on the binary of v2.0.19: the mode is a
        // number from 1 to 3 or the word "RegEx", and the command answers
        // the mode that was there before.
        assert_eq!(value("titlematchmode"), Value::Int(2));
        with_runtime(|rt| {
            let previous =
                set_title_match_mode(rt, &[Value::Int(3)], 1, 0).expect("the mode changes");
            assert_eq!(previous, Value::Int(2));
        });
        assert_eq!(value("titlematchmode"), Value::Int(3));
        // The pattern is the word of v2, and the answer is the word too.
        with_runtime(|rt| {
            let previous =
                set_title_match_mode(rt, &[text("RegEx")], 1, 0).expect("the mode changes");
            assert_eq!(previous, Value::Int(3));
        });
        assert_eq!(value("titlematchmode"), Value::Text("RegEx".into()));
        // The speed is a setting of its own.
        with_runtime(|rt| {
            let previous =
                set_title_match_mode(rt, &[text("Slow")], 1, 0).expect("the speed changes");
            assert_eq!(previous, Value::Text("Fast".into()));
        });
        assert_eq!(value("titlematchmodespeed"), Value::Text("Slow".into()));
        assert_eq!(value("titlematchmode"), Value::Text("RegEx".into()));
        // A value that is none of them is refused with the message of v2.
        with_runtime(|rt| {
            assert_eq!(
                message(set_title_match_mode(rt, &[text("Bogus")], 1, 0)),
                "Parameter #1 of SetTitleMatchMode is invalid."
            );
        });
    }

    #[test]
    fn the_mask_of_the_menu_takes_the_virtual_key_and_the_scan_code() {
        let _turn = Turn::take();
        reset();
        // Measured on the binary of v2.0.19: the dialect
        // takes the text of the virtual key and of the scan code as it is,
        // and the scan code alone is a mask whose key is zero.
        assert_eq!(value("menumaskkey"), Value::Text("vk11sc01D".into()));
        assert_eq!(
            write_of("menumaskkey", &text("vk41sc01D"))
                .unwrap()
                .unwrap(),
            Value::Text("vk41sc01D".into())
        );
        assert_eq!(value("menumaskkey"), Value::Text("vk41sc01D".into()));
        assert_eq!(
            write_of("menumaskkey", &text("sc01D")).unwrap().unwrap(),
            Value::Text("vk00sc01D".into())
        );
        assert_eq!(value("menumaskkey"), Value::Text("vk00sc01D".into()));
        // The name of a key is a mask too, and the scan code of it is zero.
        assert_eq!(
            write_of("menumaskkey", &text("Esc")).unwrap().unwrap(),
            Value::Text("vk1Bsc000".into())
        );
    }

    #[test]
    fn the_speed_of_the_matching_sends_a_number_to_the_mode() {
        let _turn = Turn::take();
        reset();
        // Measured on the binary of v2.0.19: the dialect sends
        // the value to the mode of the matching when the mode takes it, and
        // to the speed when the speed takes it.
        assert_eq!(value("titlematchmode"), Value::Int(2));
        assert_eq!(value("titlematchmodespeed"), Value::Text("Fast".into()));
        assert_eq!(
            write_of("titlematchmodespeed", &Value::Int(3))
                .unwrap()
                .unwrap(),
            Value::Int(3)
        );
        assert_eq!(value("titlematchmode"), Value::Int(3));
        // The speed is the one that was there.
        assert_eq!(value("titlematchmodespeed"), Value::Text("Fast".into()));
        // A name is the speed.
        assert_eq!(
            write_of("titlematchmodespeed", &text("Slow"))
                .unwrap()
                .unwrap(),
            Value::Text("Slow".into())
        );
        assert_eq!(value("titlematchmodespeed"), Value::Text("Slow".into()));
        assert_eq!(value("titlematchmode"), Value::Int(3));
        // A value that neither of them takes is refused.
        assert_eq!(
            write_of("titlematchmodespeed", &text("Bogus"))
                .unwrap()
                .unwrap_err(),
            "Invalid value."
        );
    }

    #[test]
    fn the_delay_of_the_controls_is_kept_and_answers_the_one_it_replaces() {
        let _turn = Turn::take();
        reset();
        // Measured on the binary of v2.0.19: the delay of v2
        // is 20 when the command is not used.
        assert_eq!(value("controldelay"), Value::Int(20));
        with_runtime(|rt| {
            let previous =
                set_control_delay(rt, &[Value::Int(50)], 1, 0).expect("the delay changes");
            assert_eq!(previous, Value::Int(20));
        });
        assert_eq!(value("controldelay"), Value::Int(50));
        // A delay that is not a number is refused with the message of v2.
        with_runtime(|rt| {
            assert_eq!(
                message(set_control_delay(rt, &[text("x")], 1, 0)),
                "Parameter #1 of SetControlDelay requires a Number, but received a String."
            );
        });
        // A delay that is out of the range is refused with the message of v2.
        with_runtime(|rt| {
            assert_eq!(
                message(set_control_delay(rt, &[Value::Int(-2)], 1, 0)),
                "Parameter #1 of SetControlDelay is invalid."
            );
        });
    }

    #[test]
    fn the_view_of_the_registry_is_kept_and_answers_the_one_it_replaces() {
        let _turn = Turn::take();
        reset();
        // Measured on the binary of v2.0.19: the view of v2 is
        // "Default" when the command is not used, and the answer is always
        // a text.
        assert_eq!(value("regview"), Value::Text("Default".into()));
        with_runtime(|rt| {
            let previous = set_reg_view(rt, &[Value::Int(32)], 1, 0).expect("the view changes");
            assert_eq!(previous, Value::Text("Default".into()));
        });
        assert_eq!(value("regview"), Value::Text("32".into()));
        // The word "Default" is the view of v2, and it is case-insensitive.
        with_runtime(|rt| {
            let previous = set_reg_view(rt, &[text("default")], 1, 0).expect("the view changes");
            assert_eq!(previous, Value::Text("32".into()));
        });
        assert_eq!(value("regview"), Value::Text("Default".into()));
        // A view that is not one is refused with the message of v2.
        with_runtime(|rt| {
            assert_eq!(
                message(set_reg_view(rt, &[Value::Int(33)], 1, 0)),
                "Parameter #1 of SetRegView is invalid."
            );
        });
    }

    #[test]
    fn the_names_of_the_keys_are_the_ones_of_v2() {
        // Measured on the binary of v2.0.19.
        assert_eq!(key_name("a"), "a");
        assert_eq!(key_name("A"), "a");
        assert_eq!(key_name("1"), "1");
        assert_eq!(key_name(" "), "Space");
        assert_eq!(key_name("Esc"), "Escape");
        assert_eq!(key_name("Enter"), "Enter");
        assert_eq!(key_name("Backspace"), "Backspace");
        assert_eq!(key_name("Ctrl"), "Control");
        assert_eq!(key_name("Shift"), "Shift");
        assert_eq!(key_name("Alt"), "Alt");
        assert_eq!(key_name("LWin"), "LWin");
        assert_eq!(key_name("RWin"), "RWin");
        assert_eq!(key_name("Numpad0"), "Numpad0");
        assert_eq!(key_name("NumpadEnter"), "NumpadEnter");
        assert_eq!(key_name("Volume_Up"), "Volume_Up");
        assert_eq!(key_name("NumLock"), "Numlock");
        assert_eq!(key_name("PgUp"), "PgUp");
        assert_eq!(key_name("PrintScreen"), "PrintScreen");
        assert_eq!(key_name("/"), "/");
        // A name the tree does not know is the empty string.
        assert_eq!(key_name("NoSuchKey"), "");
        assert_eq!(key_name(""), "");
    }

    #[test]
    fn the_codes_of_the_keys_are_the_ones_of_the_tree() {
        // The code of the event is the one the box writes, and the code
        // of Windows is the one of the PC keyboard.
        assert_eq!(key_event("a"), 30);
        assert_eq!(key_code("a"), 65);
        assert_eq!(key_event(" "), 57);
        assert_eq!(key_code(" "), 32);
        assert_eq!(key_event("Escape"), 1);
        assert_eq!(key_code("Escape"), 27);
        assert_eq!(key_event("Home"), 102);
        assert_eq!(key_code("Home"), 36);
        // A name the tree does not know is the zero.
        assert_eq!(key_event("NoSuchKey"), 0);
        assert_eq!(key_code("NoSuchKey"), 0);
    }

    /// The text of a parameter.
    fn text(value: &str) -> Value {
        Value::Text(value.to_string().into())
    }

    /// The message of a failure.
    fn message(result: Result<Value, RuntimeError>) -> String {
        match result {
            Ok(value) => panic!("the call answered {value:?} instead of failing"),
            Err(error) => error.message,
        }
    }

    #[test]
    fn the_coordinate_mode_answers_the_mode_it_replaces() {
        let _turn = Turn::take();
        reset();
        with_runtime(|rt| {
            let previous =
                coord_mode(rt, &[text("Mouse"), text("Screen")], 1, 0).expect("the mode changes");
            assert_eq!(previous, Value::Text("Client".into()));
        });
        assert_eq!(value("coordmodemouse"), Value::Text("Screen".into()));
        // The pixels are a mode of their own.
        assert_eq!(value("coordmodepixel"), Value::Text("Client".into()));
    }

    #[test]
    fn the_coordinate_mode_without_a_second_parameter_is_the_screen() {
        let _turn = Turn::take();
        reset();
        with_runtime(|rt| {
            coord_mode(rt, &[text("Pixel")], 1, 0).expect("the mode changes");
        });
        assert_eq!(value("coordmodepixel"), Value::Text("Screen".into()));
    }

    #[test]
    fn a_coordinate_mode_that_is_not_a_name_is_refused() {
        let _turn = Turn::take();
        reset();
        with_runtime(|rt| {
            assert_eq!(
                message(coord_mode(rt, &[text("Mouse"), text("Bogus")], 1, 0)),
                "Parameter #2 of CoordMode is invalid."
            );
            assert_eq!(
                message(coord_mode(rt, &[text("Bogus"), text("Screen")], 1, 0)),
                "Parameter #1 of CoordMode is invalid."
            );
        });
    }

    #[test]
    fn the_delay_of_the_mouse_is_kept_and_answers_the_one_it_replaces() {
        let _turn = Turn::take();
        reset();
        let desktop = with_runtime(|rt| {
            let previous = set_mouse_delay(rt, &[Value::Int(50)], 1, 0).expect("the delay changes");
            assert_eq!(previous, Value::Int(10));
        });
        assert_eq!(value("mousedelay"), Value::Int(50));
        // The pointer of the box pauses between two movements.
        assert_eq!(desktop.delay, Some(50));
    }

    #[test]
    fn the_delay_of_the_play_method_is_kept_apart() {
        let _turn = Turn::take();
        reset();
        let desktop = with_runtime(|rt| {
            let previous = set_mouse_delay(rt, &[Value::Int(50), text("Play")], 1, 0)
                .expect("the delay changes");
            assert_eq!(previous, Value::Int(-1));
        });
        assert_eq!(value("mousedelayplay"), Value::Int(50));
        assert_eq!(value("mousedelay"), Value::Int(10));
        // The pointer of the box is not the pointer of the play method.
        assert_eq!(desktop.delay, None);
    }

    #[test]
    fn a_delay_of_the_mouse_that_is_not_a_number_is_refused() {
        let _turn = Turn::take();
        reset();
        with_runtime(|rt| {
            assert_eq!(
                message(set_mouse_delay(rt, &[text("abc")], 1, 0)),
                "Parameter #1 of SetMouseDelay requires a Number, but received a String."
            );
            assert_eq!(
                message(set_mouse_delay(rt, &[Value::Int(50), text("Bogus")], 1, 0)),
                "Parameter #2 of SetMouseDelay is invalid."
            );
        });
    }

    #[test]
    fn the_speed_of_the_pointer_is_kept_and_answers_the_one_it_replaces() {
        let _turn = Turn::take();
        reset();
        let desktop = with_runtime(|rt| {
            let previous =
                set_default_mouse_speed(rt, &[Value::Int(20)], 1, 0).expect("the speed changes");
            assert_eq!(previous, Value::Int(2));
        });
        assert_eq!(value("defaultmousespeed"), Value::Int(20));
        // The pointer of the box moves in steps.
        assert_eq!(desktop.speed, Some(20));
    }

    #[test]
    fn a_speed_outside_the_range_of_v2_is_refused() {
        let _turn = Turn::take();
        reset();
        with_runtime(|rt| {
            assert_eq!(
                message(set_default_mouse_speed(rt, &[Value::Int(101)], 1, 0)),
                "Parameter #1 of SetDefaultMouseSpeed is invalid."
            );
            assert_eq!(
                message(set_default_mouse_speed(rt, &[Value::Int(-5)], 1, 0)),
                "Parameter #1 of SetDefaultMouseSpeed is invalid."
            );
        });
    }

    #[test]
    fn the_mode_of_the_caps_lock_is_a_boolean() {
        let _turn = Turn::take();
        reset();
        with_runtime(|rt| {
            let previous =
                set_store_caps_lock_mode(rt, &[Value::Int(0)], 1, 0).expect("the mode changes");
            assert_eq!(previous, Value::Int(1));
        });
        assert_eq!(value("storecapslockmode"), Value::Int(0));
        with_runtime(|rt| {
            let previous =
                set_store_caps_lock_mode(rt, &[Value::Int(1)], 1, 0).expect("the mode changes");
            assert_eq!(previous, Value::Int(0));
        });
        assert_eq!(value("storecapslockmode"), Value::Int(1));
    }

    #[test]
    fn the_level_of_the_send_is_kept() {
        let _turn = Turn::take();
        reset();
        with_runtime(|rt| {
            let previous = send_level(rt, &[Value::Int(3)], 1, 0).expect("the level changes");
            assert_eq!(previous, Value::Int(0));
        });
        assert_eq!(value("sendlevel"), Value::Int(3));
        with_runtime(|rt| {
            assert_eq!(
                message(send_level(rt, &[Value::Int(101)], 1, 0)),
                "Parameter #1 of SendLevel is invalid."
            );
        });
    }

    #[test]
    fn the_text_is_typed_as_it_stands() {
        let _turn = Turn::take();
        reset();
        let desktop = with_runtime(|rt| {
            send_text(rt, &[text("a{b}c")], 1, 0).expect("the text is typed");
        });
        // The braces of v2 are not read here.
        assert_eq!(desktop.typed, vec!["a{b}c".to_string()]);
    }

    #[test]
    fn the_keys_are_sent_the_way_the_tree_sends_them() {
        let _turn = Turn::take();
        reset();
        let desktop = with_runtime(|rt| {
            send_event(rt, &[text("{a}")], 1, 0).expect("the key is sent");
            send_input(rt, &[text("{b}")], 1, 0).expect("the key is sent");
        });
        assert_eq!(desktop.pressed, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn the_play_method_delivers_keys_and_honors_send_mode() {
        let _turn = Turn::take();
        reset();
        assert_eq!(set_send_mode("Play"), Ok("Play"));
        assert!(send_mode_is_play());
        assert_eq!(set_send_mode("InputThenPlay"), Ok("InputThenPlay"));
        assert!(!send_mode_is_play());
        let desktop = with_runtime(|rt| {
            send_play(rt, &[text("abc{Enter}")], 1, 0).expect("SendPlay delivers keys");
        });
        assert_eq!(desktop.typed, vec!["abc".to_string()]);
        assert_eq!(desktop.pressed, vec!["Enter".to_string()]);
    }
}
