//! Unit tests for the X11 backend.

use ahk::desktop::{Keyboard, WindowsChange};

use super::hook::*;
use super::keymap::*;
use super::region::*;
use super::screen::*;
use super::window_model::*;
use super::windows::*;
use super::*;

/// The codes of the core errors of the X protocol are fixed by the
/// X11 headers, and the tree must name every one of them: the name
/// is what a script reads, and "code 8" says nothing.
#[test]
fn the_core_errors_of_the_x_protocol_are_named() {
    assert_eq!(the_name_of_the_x_error(8), Some("BadMatch"));
    assert_eq!(the_name_of_the_x_error(3), Some("BadWindow"));
    assert_eq!(the_name_of_the_x_error(1), Some("BadRequest"));
    assert_eq!(the_name_of_the_x_error(17), Some("BadImplementation"));
    // A code the protocol does not carry has no name, and the reason
    // says the number instead of inventing one.
    assert_eq!(the_name_of_the_x_error(200), None);
}

/// The names of AutoHotkey map to the X11 spelling that
/// `XStringToKeysym` accepts, and the single-character names keep their
/// case.
///
/// Measured on the binary of the v2.0.33: `GetKeyState("F13")` and
/// `GetKeyState("F24")` are names that it accepts, and `F25` is one
/// that it refuses.
#[test]
fn key_names_map_to_x11_keysyms() {
    let cases = [
        ("Enter", "Return"),
        ("Escape", "Escape"),
        ("Tab", "Tab"),
        ("Backspace", "BackSpace"),
        ("Space", "space"),
        ("Up", "Up"),
        ("Down", "Down"),
        ("Left", "Left"),
        ("Right", "Right"),
        ("Home", "Home"),
        ("End", "End"),
        ("PgUp", "Prior"),
        ("PgDn", "Next"),
        ("Delete", "Delete"),
        ("Insert", "Insert"),
        ("CapsLock", "Caps_Lock"),
        ("NumLock", "Num_Lock"),
        ("ScrollLock", "Scroll_Lock"),
        ("PrintScreen", "Print"),
        ("Pause", "Pause"),
        ("Numpad5", "KP_5"),
        ("NumpadAdd", "KP_Add"),
        ("NumpadEnter", "KP_Enter"),
        ("F1", "F1"),
        ("F12", "F12"),
        ("F13", "F13"),
        ("F24", "F24"),
        ("a", "a"),
        ("A", "A"),
        ("Z", "Z"),
        ("0", "0"),
        ("9", "9"),
        (">", "greater"),
        ("?", "question"),
    ];
    assert!(cases.len() >= 12);
    for (name, expected) in cases {
        assert_eq!(keysym_of(name), Some(expected), "{name}");
    }
    assert_eq!(keysym_of("NoSuchKey"), None);
}

/// Every key that the runtime names has a keysym of X11.
///
/// WHY: the tree knows the keys of AutoHotkey and XTEST wants a
/// keycode for each of them; a key without a keysym is a key that this
/// backend cannot press. Measured on the box before the change:
/// `Send "{F13 down}"` was refused with "unknown X11 key name".
#[test]
fn every_key_of_the_runtime_has_a_keysym() {
    for (name, code) in ahk::keys::EVDEV {
        // The codes of the mouse buttons are not keys of a keyboard.
        if name.starts_with("BTN_") {
            continue;
        }
        assert!(keysym_of_the_code(*code).is_some(), "{name}");
    }
    for (alias, _) in ahk::keys::KEY_ALIASES {
        // The wheel is not a key of the keyboard, and the buttons of the
        // pointer are not keys either.
        if alias.starts_with("lbutton")
            || alias.starts_with("rbutton")
            || alias.starts_with("mbutton")
            || alias.starts_with("xbutton")
        {
            continue;
        }
        assert!(keysym_of(alias).is_some(), "{alias}");
    }
}

/// Capitals and shifted punctuation need Shift; plain ones do not.
#[test]
fn shifted_characters_are_detected() {
    for character in ['A', 'Z', '>', '<', '?', '!', '"', ':', '_', '~', '{', '|'] {
        assert!(is_shifted_character(character), "{character}");
    }
    for character in ['a', 'z', '0', '9', ' ', '-', '.', '/', '\n', '\t'] {
        assert!(!is_shifted_character(character), "{character}");
    }
    assert_eq!(character_stroke('>'), Some(("greater", true)));
    assert_eq!(character_stroke('A'), Some(("A", true)));
    assert_eq!(character_stroke('a'), Some(("a", false)));
    assert_eq!(character_stroke('ç'), None);
}

/// The four modifiers the runtime hands over have left/right keysyms.
#[test]
fn modifiers_have_keysyms() {
    assert_eq!(modifier_keysym("ctrl"), Some("Control_L"));
    assert_eq!(modifier_keysym("RCtrl"), Some("Control_R"));
    assert_eq!(modifier_keysym("shift"), Some("Shift_L"));
    assert_eq!(modifier_keysym("alt"), Some("Alt_L"));
    assert_eq!(modifier_keysym("super"), Some("Super_L"));
    assert_eq!(modifier_keysym("nope"), None);
}

/// Every symbol name is a NUL-terminated C string and none is repeated.
/// Pure data: this never calls `dlopen`.
#[test]
fn symbol_table_is_well_formed() {
    assert_eq!(ffi::SYMBOLS.len(), ffi::SYMBOL_COUNT);
    assert_eq!(ffi::LIBRARIES.len(), ffi::SYMBOL_COUNT);
    for name in ffi::SYMBOLS {
        assert_eq!(name.last(), Some(&0), "a symbol name must end in NUL");
        assert!(!name[..name.len() - 1].contains(&0), "no interior NUL");
    }
    for (i, name) in ffi::SYMBOLS.iter().enumerate() {
        for (j, other) in ffi::SYMBOLS.iter().enumerate().skip(i + 1) {
            assert_ne!(name, other, "duplicate symbol at {i} and {j}");
        }
    }
    // The two macros are NOT symbols and must not appear in the table.
    for forbidden in [b"XDestroyImage\0".as_slice(), b"XGetPixel\0".as_slice()] {
        assert!(!ffi::SYMBOLS.contains(&forbidden));
    }
    // Only the three `XTestFake*` calls are of libXtst; the calls of
    // the extensions are of their own library, and every other one is
    // of libX11. The table says which is which.
    let of_xtst: Vec<&[u8]> = ffi::SYMBOLS
        .iter()
        .zip(ffi::LIBRARIES.iter())
        .filter(|(_, library)| **library == ffi::Lib::Xtst)
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(of_xtst.len(), 3);
    for name in of_xtst {
        assert!(
            name.starts_with(b"XTestFake"),
            "only the XTest calls are of libXtst: {name:?}"
        );
    }
    // The calls of the SHAPE extension are of libXext, and they are the
    // only ones: the library is the one that carries the region of a
    // window, and it is optional.
    let of_xext: Vec<&[u8]> = ffi::SYMBOLS
        .iter()
        .zip(ffi::LIBRARIES.iter())
        .filter(|(_, library)| **library == ffi::Lib::Xext)
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(of_xext.len(), 4);
    for name in of_xext {
        assert!(
            name.starts_with(b"XShape"),
            "only the SHAPE calls are of libXext: {name:?}"
        );
    }
}

/// The calls that the hotkeys and the monitors need are in the table,
/// and the ones of the RandR extension are of their own library.
///
/// WHY: the table is the whole of the FFI, and a call that is not in
/// it is a call that the backend cannot make.
#[test]
fn the_symbols_of_the_hotkeys_and_of_the_monitors_are_in_the_table() {
    for name in [
        b"XGrabKey\0".as_slice(),
        b"XUngrabKey\0".as_slice(),
        b"XSelectInput\0".as_slice(),
        b"XGetAtomName\0".as_slice(),
        b"XRRGetScreenResourcesCurrent\0".as_slice(),
        b"XRRGetScreenResources\0".as_slice(),
        b"XRRGetMonitorInfo\0".as_slice(),
        b"XRRFreeMonitorInfo\0".as_slice(),
        b"XRRFreeScreenResources\0".as_slice(),
        b"XRRGetOutputPrimary\0".as_slice(),
        b"XRRGetMonitors\0".as_slice(),
        b"XRRFreeMonitors\0".as_slice(),
        b"XDefaultScreen\0".as_slice(),
        b"XDisplayWidth\0".as_slice(),
        b"XDisplayWidthMM\0".as_slice(),
        b"XGetKeyboardControl\0".as_slice(),
    ] {
        assert!(ffi::SYMBOLS.contains(&name), "the symbol is in the table: {name:?}");
    }
    assert_eq!(dpi_from_screen_dimensions(1920, 508), 96);
    assert_eq!(dpi_from_screen_dimensions(3840, 508), 192);
    assert_eq!(dpi_from_screen_dimensions(1920, 0), 96);
    assert_eq!(dpi_from_screen_dimensions(0, 508), 96);
    // The calls of the RandR extension are the only ones of
    // libXrandr, and the library is optional: a machine without it
    // loses the monitors and nothing else.
    let of_randr: Vec<&[u8]> = ffi::SYMBOLS
        .iter()
        .zip(ffi::LIBRARIES.iter())
        .filter(|(_, library)| **library == ffi::Lib::RandR)
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(of_randr.len(), 8);
    for name in of_randr {
        assert!(
            name.starts_with(b"XRR"),
            "only the RandR calls are of libXrandr: {name:?}"
        );
    }
}

/// Every modifier of the runtime has its bits in the X11.
///
/// WHY: the grab of a hotkey is one key with one set of modifiers, and
/// the bits of the grab are the ones of the header of the X11.
#[test]
fn the_mask_of_every_modifier_of_the_runtime_is_the_mask_of_the_x11() {
    assert_eq!(the_mask_of_the_modifier("ctrl"), 0x0004);
    assert_eq!(the_mask_of_the_modifier("alt"), 0x0008);
    assert_eq!(the_mask_of_the_modifier("shift"), 0x0001);
    assert_eq!(the_mask_of_the_modifier("win"), 0x0040);
    // The right-hand variants ask for a bit that the keyboard has to
    // be set with: `Mod3` and `Mod5` are the pair that this tree uses.
    assert_eq!(the_mask_of_the_modifier("rctrl"), 0x0004 | 0x0020);
    assert_eq!(the_mask_of_the_modifier("ralt"), 0x0008 | 0x0080);
    assert_eq!(the_mask_of_the_modifier("rshift"), 0x0001 | 0x0020);
    assert_eq!(the_mask_of_the_modifier("rwin"), 0x0040 | 0x0080);
    // A modifier that the runtime does not name has no bit.
    assert_eq!(the_mask_of_the_modifier("hyper"), 0);
}

/// The key of a hotkey and the bits of its modifiers come from the
/// spelling that the script wrote.
#[test]
fn the_key_and_the_mask_of_a_hotkey_are_read_from_its_name() {
    let spec = ahk::hotkeys::parse("^!a", true).expect("the hotkey");
    assert_eq!(spec.code, 30);
    assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0004 | 0x0008);
    let spec = ahk::hotkeys::parse("^+a", true).expect("the hotkey");
    assert_eq!(spec.code, 30);
    assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0004 | 0x0001);
    let spec = ahk::hotkeys::parse("#a", true).expect("the hotkey");
    assert_eq!(spec.code, 30);
    assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0040);
    // A hotkey without modifiers is the key alone.
    let spec = ahk::hotkeys::parse("a", true).expect("the hotkey");
    assert_eq!(spec.code, 30);
    assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0);
    // The right-hand variants of the runtime are the ones with an `r`,
    // and the spelling of them puts the `>` after the mark.
    let spec = ahk::hotkeys::parse("^>a", true).expect("the hotkey");
    assert_eq!(spec.modifiers, vec!["rctrl".to_string()]);
    assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0004 | 0x0020);
    let spec = ahk::hotkeys::parse("<^a", true).expect("the hotkey");
    assert_eq!(spec.modifiers, vec!["ctrl".to_string()]);
    assert_eq!(the_mask_of_the_modifiers(&spec.modifiers), 0x0004);
}

/// The reason of a hotkey that the X11 cannot carry names the cause.
///
/// WHY: a grab of the X11 is one key with its modifiers, and a script
/// that is told why knows what to change.
#[test]
fn the_reason_of_a_hotkey_that_the_x11_cannot_carry_names_the_cause() {
    // A hotstring is a text that fires when it is typed, and the X11
    // grabs keys.
    assert_eq!(
        ahk::hotkeys::hotstring_text(":btw:").as_deref(),
        Some("btw"),
        "the text of the hotstring"
    );
    // A wildcard fires for any combination of the modifiers.
    let spec = ahk::hotkeys::parse("*a", true).expect("the hotkey");
    let reason = the_reason_the_x11_cannot_carry("*a", &spec).expect("the reason");
    assert!(reason.contains("wildcard"), "{reason}");
    // A combination is two keys at once.
    let spec = ahk::hotkeys::parse("a & b", true).expect("the hotkey");
    let reason = the_reason_the_x11_cannot_carry("a & b", &spec).expect("the reason");
    assert!(reason.contains("combination of two keys"), "{reason}");
    // A modifier that is held on its own has no key of its own.
    let spec = ahk::hotkeys::parse("&", true).expect("the hotkey");
    let reason = the_reason_the_x11_cannot_carry("&", &spec).expect("the reason");
    assert!(reason.contains("no key to grab"), "{reason}");
    // A hotkey that the X11 carries has no reason.
    let spec = ahk::hotkeys::parse("^a", true).expect("the hotkey");
    assert!(the_reason_the_x11_cannot_carry("^a", &spec).is_none());
}

/// The state of an event carries the lock of the caps and the buttons
/// of the pointer, and a grab of the keyboard does not care of them.
#[test]
fn the_state_of_an_event_leaves_the_lock_and_the_buttons_out() {
    assert_eq!(the_state_of_the_event(0x0004), 0x0004);
    assert_eq!(the_state_of_the_event(0x0004 | 0x0002), 0x0004);
    assert_eq!(the_state_of_the_event(0x0004 | 0x0100), 0x0004);
    assert_eq!(the_state_of_the_event(0x0004 | 0x0001), 0x0004 | 0x0001);
}

/// The scale of a monitor of the server is the density of the screen.
#[test]
fn the_scale_of_a_monitor_is_the_density_of_the_screen() {
    let monitor = XrrMonitorInfo {
        name: 0,
        primary: 1,
        automatic: 0,
        noutput: 1,
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        mwidth: 508,
        mheight: 285,
    };
    assert_eq!(the_scale_of_the_monitor(&monitor), 96);
    // A server that does not know the size of the monitor answers the
    // ordinary one.
    let unknown = XrrMonitorInfo {
        mwidth: 0,
        ..monitor
    };
    assert_eq!(the_scale_of_the_monitor(&unknown), 96);
}

/// The table of the mapping: each bit of Windows is read of the
/// attribute of the X11 that the table says, and a window with none of
/// them answers zero.
#[test]
fn the_style_bits_are_the_ones_of_windows() {
    use ahk::window_style::{
        WS_CHILD, WS_EX_LAYERED, WS_EX_TOPMOST, WS_MAXIMIZE, WS_MINIMIZE, WS_POPUP, WS_VISIBLE,
    };
    // The numbers are the ones of Windows, and not the ones of the X11.
    assert_eq!(WS_VISIBLE, 0x1000_0000);
    assert_eq!(WS_CHILD, 0x4000_0000);
    assert_eq!(WS_POPUP, 0x8000_0000);
    assert_eq!(WS_MINIMIZE, 0x2000_0000);
    assert_eq!(WS_MAXIMIZE, 0x0100_0000);
    assert_eq!(WS_EX_TOPMOST, 0x0000_0008);
    assert_eq!(WS_EX_LAYERED, 0x0008_0000);
    // A window with none of the bits answers zero: the extended style
    // of a window of the top of the screen is zero, and the normal
    // style of it has always the `WS_POPUP` -- a window of the X11
    // that stands on its own is a popup, and one that is inside of
    // another window is a child.
    let empty = WindowFacts::default();
    assert_eq!(style_bits(&empty, true), 0);
    assert_eq!(style_bits(&empty, false), i64::from(WS_POPUP));
    // A window of the top of the screen is visible and is a popup.
    let window = WindowFacts {
        visible: true,
        ..WindowFacts::default()
    };
    assert_eq!(style_bits(&window, false), i64::from(WS_VISIBLE | WS_POPUP));
    // A window inside another one is a child, and not a popup.
    let child = WindowFacts {
        visible: true,
        has_parent: true,
        ..WindowFacts::default()
    };
    assert_eq!(style_bits(&child, false), i64::from(WS_VISIBLE | WS_CHILD));
    // A window override-redirect is a popup even inside another one.
    let menu = WindowFacts {
        has_parent: true,
        override_redirect: true,
        ..WindowFacts::default()
    };
    assert_eq!(style_bits(&menu, false), i64::from(WS_CHILD | WS_POPUP));
    // The states and the opacity are of the half that the question asks.
    let states = WindowFacts {
        hidden: true,
        maximized: true,
        above: true,
        opacity: Some(0x8000_0000),
        ..WindowFacts::default()
    };
    assert_eq!(
        style_bits(&states, false),
        i64::from(WS_POPUP | WS_MINIMIZE | WS_MAXIMIZE)
    );
    assert_eq!(
        style_bits(&states, true),
        i64::from(WS_EX_TOPMOST | WS_EX_LAYERED)
    );
    // The `WS_EX_TRANSPARENT` is never put: the X11 does not express it.
    assert_eq!(style_bits(&states, true) & 0x0000_0020, 0);
}

/// The plan of a change of style: what the X11 expresses is applied,
/// and what it does not express is refused with the reason.
#[test]
fn the_plan_of_a_style_change_says_what_the_x11_expresses() {
    use ahk::window_style::{
        WS_CHILD, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_MAXIMIZE, WS_MINIMIZE,
        WS_POPUP, WS_VISIBLE,
    };
    let window = WindowFacts {
        visible: true,
        ..WindowFacts::default()
    };
    // The style that is already there: nothing to do.
    let same = i64::from(WS_VISIBLE | WS_POPUP);
    assert_eq!(plan_style_change(&window, same, false), Ok(Vec::new()));
    // A style that takes the visibility away takes the window off the
    // screen.
    assert_eq!(
        plan_style_change(&window, i64::from(WS_POPUP), false),
        Ok(vec![StyleAction::Map(false)])
    );
    // Putting the window above the others.
    assert_eq!(
        plan_style_change(&window, i64::from(WS_EX_TOPMOST), true),
        Ok(vec![StyleAction::Above(true)])
    );
    let above = WindowFacts {
        visible: true,
        above: true,
        ..WindowFacts::default()
    };
    assert_eq!(
        plan_style_change(&above, 0, true),
        Ok(vec![StyleAction::Above(false)])
    );
    // The opacity of a window.
    assert_eq!(
        plan_style_change(&window, i64::from(WS_EX_LAYERED), true),
        Ok(vec![StyleAction::Layered(true)])
    );
    let layered = WindowFacts {
        visible: true,
        opacity: Some(0xffff_ffff),
        ..WindowFacts::default()
    };
    assert_eq!(
        plan_style_change(&layered, 0, true),
        Ok(vec![StyleAction::Layered(false)])
    );
    // The maximized and the minimized. The style keeps the `WS_POPUP`
    // and the `WS_VISIBLE` of the window that is there: a style that
    // says a window of the top of the screen is not a popup is
    // refused below.
    assert_eq!(
        plan_style_change(
            &window,
            i64::from(WS_VISIBLE | WS_POPUP | WS_MAXIMIZE),
            false
        ),
        Ok(vec![StyleAction::Maximized(true)])
    );
    assert_eq!(
        plan_style_change(
            &window,
            i64::from(WS_VISIBLE | WS_POPUP | WS_MINIMIZE),
            false
        ),
        Ok(vec![StyleAction::Minimized(true)])
    );
    // The mother of a window: the X11 does not express it, and the
    // refusal says which bit is the one.
    let refusal = plan_style_change(&window, i64::from(WS_CHILD), false);
    assert!(refusal.is_err());
    assert!(refusal.unwrap_err().contains("WS_CHILD"));
    // A style that takes the `WS_POPUP` away from a window of the top
    // of the screen is refused too: the X11 cannot move a window from
    // the top of the screen into another window.
    let refusal = plan_style_change(&window, i64::from(WS_VISIBLE), false);
    assert!(refusal.is_err());
    assert!(refusal.unwrap_err().contains("WS_POPUP"));
    // `WS_EX_TRANSPARENT` maps to XShape `ShapeInput` click-through.
    assert_eq!(
        plan_style_change(&window, i64::from(WS_EX_TRANSPARENT), true),
        Ok(vec![StyleAction::ClickThrough(true)])
    );
}

/// A window of the X11 has no colour key: the transparency of it is
/// the alpha of the whole window, and the answer is the empty text.
#[test]
fn the_trans_colour_of_a_window_is_the_empty_text() {
    assert_eq!(trans_colour(&WindowFacts::default()), "");
    let window = WindowFacts {
        visible: true,
        opacity: Some(0x8000_0000),
        ..WindowFacts::default()
    };
    assert_eq!(trans_colour(&window), "");
}

/// A control of a window of the X11 is a window of its own: its
/// number is the one of the window, and its class is the one of the
/// `WM_CLASS`.
#[test]
fn the_number_of_a_control_is_read() {
    assert_eq!(the_number_of_a_control("12345"), Some(12345));
    assert_eq!(the_number_of_a_control("0x1F"), Some(31));
    assert_eq!(the_number_of_a_control("Button"), None);
    assert_eq!(the_number_of_a_control(""), None);
    assert_eq!(the_number_of_a_control("12px"), None);
}

#[test]
fn x11_opacity_minmax_and_window_matching() {
    assert_eq!(opacity_to_alpha(0), 0);
    assert_eq!(opacity_to_alpha(u32::MAX), 255);
    assert_eq!(opacity_to_alpha(0x8000_0000), 128);
    assert_eq!(alpha_to_opacity(0), 0);
    assert_eq!(alpha_to_opacity(255), u32::MAX as c_ulong);
    assert_eq!(opacity_to_alpha(alpha_to_opacity(128) as u32), 128);

    let mut facts = WindowFacts {
        visible: true,
        ..WindowFacts::default()
    };
    assert_eq!(window_min_max_state(&facts), 0);
    facts.maximized = true;
    assert_eq!(window_min_max_state(&facts), 1);
    facts.maximized = false;
    facts.hidden = true;
    assert_eq!(window_min_max_state(&facts), -1);

    let w = ahk::desktop::WindowInfo {
        id: 42,
        title: "Probe Window".to_string(),
        class: "zenity".to_string(),
        active: true,
        exe: String::new(),
        pid: 100,
        text: String::new(),
    };
    assert!(x11_window_matches(&w, "Probe", TitleMatch::Contains, &[]).unwrap());
    assert!(!x11_window_matches(&w, "Probe", TitleMatch::Contains, &["Window".into()]).unwrap());
    assert!(x11_window_matches(&w, "A", TitleMatch::Contains, &[]).unwrap());
    assert!(!x11_window_matches(&w, "", TitleMatch::Contains, &[]).unwrap());
}

/// The X11 backend against a real server: the window of the test is a
/// window of 1 pixel, and it dies with the connection.
///
/// WHY skipped by default: the machine that runs the tests does not
/// always have a screen of the X11, and a test that needs one is
/// skipped.
#[test]
#[ignore = "needs a live X11 server"]
fn the_x11_server_answers_the_style_of_a_window() {
    use ahk::window_style::{WS_EX_LAYERED, WS_VISIBLE};
    let Ok(mut desktop) = X11Desktop::open() else {
        // The machine does not have a screen of the X11: there is
        // nothing to measure.
        return;
    };
    let display = desktop.display;
    let root = ffi::XDefaultRootWindow(display);
    let window = ffi::XCreateSimpleWindow(display, root, 0, 0, 1, 1, 0, 0, 0);
    assert_ne!(window, 0, "the X server did not give a window to the test");
    ffi::XMapWindow(display, window);
    ffi::XFlush(display);
    // The window manager can take a little while: the XWayland
    // asks the compositor of the Wayland before it shows the window,
    // and the map of the window only reaches the server of the X11
    // after that answer.
    std::thread::sleep(std::time::Duration::from_millis(500));

    let facts_of_the_window = |desktop: &mut X11Desktop| {
        let facts = desktop
            .the_facts_of_the_windows()
            .expect("the windows of the session");
        facts
            .into_iter()
            .find(|facts| facts.id == the_number_of_a_window(window))
            .expect("the window of the test is in the tree")
    };

    // The window is on the screen: the `WS_VISIBLE` is in its
    // style.
    //
    // The `WS_CHILD` and the `WS_POPUP` are not checked here: the
    // window manager can reparent the window -- the XWayland puts
    // the window of the client inside a frame -- and the mother of a
    // window of the X11 is what says which of the two bits it has.
    let facts = facts_of_the_window(&mut desktop);
    assert!(
        style_bits(&facts, false) & i64::from(WS_VISIBLE) != 0,
        "the window of the test is on the screen"
    );
    assert_eq!(style_bits(&facts, true), 0, "it has no extended style");

    // A opacidade: o `WS_EX_LAYERED` aparece, e some com ela.
    let actions = plan_style_change(&facts, i64::from(WS_EX_LAYERED), true)
        .expect("the plan of the opacity");
    desktop
        .apply_style_actions(display, root, window, &actions)
        .expect("the window takes an opacity");
    let facts = facts_of_the_window(&mut desktop);
    assert_eq!(
        style_bits(&facts, true),
        i64::from(WS_EX_LAYERED),
        "the window of the test has an opacity"
    );
    let actions = plan_style_change(&facts, 0, true).expect("the plan of taking it away");
    desktop
        .apply_style_actions(display, root, window, &actions)
        .expect("the window takes the opacity away");
    let facts = facts_of_the_window(&mut desktop);
    assert_eq!(
        style_bits(&facts, true),
        0,
        "the window of the test has no opacity any more"
    );

    // The window leaves the screen: `WS_VISIBLE` goes away with it.
    let without_the_visibility = style_bits(&facts, false) & !i64::from(WS_VISIBLE);
    let actions = plan_style_change(&facts, without_the_visibility, false)
        .expect("the plan of taking the window off the screen");
    desktop
        .apply_style_actions(display, root, window, &actions)
        .expect("the window goes off the screen");
    std::thread::sleep(std::time::Duration::from_millis(200));
    let facts = facts_of_the_window(&mut desktop);
    assert!(
        style_bits(&facts, false) & i64::from(WS_VISIBLE) == 0,
        "the window of the test is not on the screen any more"
    );

    ffi::XFlush(display);
}

/// The documented LP64 XImage offsets are the ones Xlib's header uses.
#[test]
fn ximage_pixel_layout_is_sane() {
    let layout = ximage_pixel_layout();
    assert_eq!(layout.width, 0);
    assert_eq!(layout.height, 4);
    assert_eq!(layout.data, 16);
    assert!(layout.depth < layout.bytes_per_line);
    assert!(layout.bytes_per_line < layout.bpp);
    assert!(layout.bpp < layout.red_mask);
    assert!(layout.red_mask < layout.green_mask);
    assert!(layout.green_mask < layout.blue_mask);
    // The exact numbers are LP64's; a 64-bit Windows pointer is LLP64.
    #[cfg(all(
        target_pointer_width = "64",
        any(target_os = "linux", target_os = "freebsd")
    ))]
    {
        assert_eq!(layout.depth, 40);
        assert_eq!(layout.bytes_per_line, 44);
        assert_eq!(layout.bpp, 48);
        assert_eq!(layout.red_mask, 56);
        assert_eq!(layout.blue_mask, 72);
    }
}

/// Mouse buttons and colours are parsed without a display.
#[test]
fn button_names_and_colours_are_pure() {
    assert_eq!(button_number("Left"), Some(1));
    assert_eq!(button_number("RButton"), Some(3));
    assert_eq!(button_number("wheel"), None);
    assert_eq!(parse_colour("#ff8000").unwrap(), [255, 128, 0]);
    assert_eq!(parse_colour("abc").unwrap(), [170, 187, 204]);
    assert!(parse_colour("nope").is_err());
}

/// A lazy desktop answers an honest error rather than panicking when the
/// libraries or the display are absent, and the state of the keys is
/// either an answer or a reason -- never a lie.
///
/// WHY: the state of the keys needs the display, and a machine that
/// has a server answers the question. The test says which of the two
/// happened, and it says that the answer is not empty.
#[test]
fn a_desktop_can_be_built_without_a_display() {
    let mut desktop = X11Desktop::new();
    assert!(desktop.display.is_null());
    assert!(desktop.failure.is_none());
    // The keys that the desktop holds are released when it goes away,
    // and there are none before the first press.
    assert!(desktop.held.is_empty());
    match desktop.keys_down() {
        Ok(names) => assert!(names.iter().all(|name| !name.is_empty())),
        Err(reason) => assert!(!reason.is_empty(), "the reason says why"),
    }
}

/// A region of the shape of the v2, out of the text that the script
/// wrote.
fn the_region(kind: ahk::desktop::WindowRegionKind) -> ahk::desktop::WindowRegion {
    ahk::desktop::WindowRegion {
        kind,
        points: Vec::new(),
        x: 0,
        y: 0,
        width: 0,
        height: 0,
        radius_x: 0,
        radius_y: 0,
        winding: false,
    }
}

/// The rows of a shape are the rows of pixels that it holds, and the
/// server draws them.
///
/// Measured on the box (pod158c): a mask of thirty-two by thirty-two
/// pixels given to the extension lands at `0,0 32x32` in the shape that
/// `XShapeQueryExtents` reads back.
#[test]
fn the_rows_of_a_shape_are_the_pixels_that_it_holds() {
    let (rectangles, held) = the_rectangles_of_a_shape(64, 64, |x, y| x < 32 && y < 32);
    // The rows that hold the same run of pixels are one rectangle.
    assert_eq!(rectangles.len(), 1);
    assert_eq!(rectangles[0].x, 0);
    assert_eq!(rectangles[0].y, 0);
    assert_eq!(rectangles[0].width, 32);
    assert_eq!(rectangles[0].height, 32);
    // The box of the pixels that the shape holds is what the server
    // reads back.
    assert_eq!(
        held,
        Some(TheBox {
            left: 0,
            top: 0,
            width: 32,
            height: 32
        })
    );
    // A shape with no pixel inside it holds nothing.
    let (rectangles, held) = the_rectangles_of_a_shape(8, 8, |_, _| false);
    assert!(rectangles.is_empty());
    assert_eq!(held, None);
    // Two runs on the same row are two rectangles.
    let (rectangles, _) =
        the_rectangles_of_a_shape(10, 1, |x, _| x < 3 || (5..7).contains(&x));
    assert_eq!(rectangles.len(), 2);
    assert_eq!(rectangles[0].x, 0);
    assert_eq!(rectangles[0].width, 3);
    assert_eq!(rectangles[1].x, 5);
    assert_eq!(rectangles[1].width, 2);
}

/// The ellipse of a region holds its middle and not its corners.
#[test]
fn the_ellipse_of_a_region_holds_its_middle() {
    let box_of = TheBox {
        left: 0,
        top: 0,
        width: 100,
        height: 100,
    };
    assert!(the_ellipse_holds(50, 50, &box_of));
    assert!(the_ellipse_holds(0, 50, &box_of));
    assert!(!the_ellipse_holds(0, 0, &box_of));
    assert!(!the_ellipse_holds(99, 99, &box_of));
    // A box with no size holds nothing.
    let empty = TheBox {
        left: 0,
        top: 0,
        width: 0,
        height: 0,
    };
    assert!(!the_ellipse_holds(0, 0, &empty));
}

/// The rectangle with rounded corners leaves the corners out and keeps
/// the middle of the edges.
#[test]
fn the_rounded_rectangle_of_a_region_leaves_its_corners_out() {
    let box_of = TheBox {
        left: 0,
        top: 0,
        width: 100,
        height: 100,
    };
    assert!(the_rounded_rectangle_holds(50, 0, &box_of, 20, 20));
    assert!(the_rounded_rectangle_holds(0, 50, &box_of, 20, 20));
    assert!(!the_rounded_rectangle_holds(0, 0, &box_of, 20, 20));
    assert!(!the_rounded_rectangle_holds(99, 99, &box_of, 20, 20));
    // Without a corner it is a rectangle.
    assert!(the_rounded_rectangle_holds(0, 0, &box_of, 0, 0));
}

/// The polygon of a region holds what is inside of it, and the winding
/// rule and the rule of the alternate areas tell the two apart.
#[test]
fn the_polygon_of_a_region_holds_what_is_inside_of_it() {
    let square = vec![(0, 0), (10, 0), (10, 10), (0, 10)];
    assert!(the_polygon_holds(5, 5, &square, false));
    assert!(the_polygon_holds(5, 5, &square, true));
    assert!(!the_polygon_holds(15, 5, &square, false));
    assert!(!the_polygon_holds(-1, 5, &square, false));
    // Two squares with the same winding: the place where they meet is
    // out of the region with the rule of the alternate areas and in it
    // with the winding rule.
    let two_squares = vec![
        (0, 0),
        (10, 0),
        (10, 10),
        (0, 10),
        (5, 5),
        (15, 5),
        (15, 15),
        (5, 15),
    ];
    assert!(!the_polygon_holds(7, 7, &two_squares, false));
    assert!(the_polygon_holds(7, 7, &two_squares, true));
    // A square with a square in it, wound the other way: the middle is
    // out of the region with the two rules alike.
    let with_a_hole = vec![
        (0, 0),
        (10, 0),
        (10, 10),
        (0, 10),
        (3, 3),
        (3, 7),
        (7, 7),
        (7, 3),
    ];
    assert!(!the_polygon_holds(5, 5, &with_a_hole, false));
    assert!(!the_polygon_holds(5, 5, &with_a_hole, true));
}

/// The box of a region is the place and the size of the shape, and the
/// window cuts it.
#[test]
fn the_box_of_a_region_is_cut_by_the_window() {
    let mut region = the_region(ahk::desktop::WindowRegionKind::Rectangle);
    region.x = 10;
    region.y = 20;
    region.width = 100;
    region.height = 60;
    assert_eq!(
        the_box_of_a_region(&region),
        Some(TheBox {
            left: 10,
            top: 20,
            width: 100,
            height: 60
        })
    );
    assert_eq!(
        the_box_of_a_region_in_the_window(&region, 200, 120),
        Some(TheBox {
            left: 10,
            top: 20,
            width: 100,
            height: 60
        })
    );
    // A region that hangs out of the window is cut by it.
    assert_eq!(
        the_box_of_a_region_in_the_window(&region, 60, 120),
        Some(TheBox {
            left: 10,
            top: 20,
            width: 50,
            height: 60
        })
    );
    // A region that is outside of the window has no shape.
    assert_eq!(the_box_of_a_region_in_the_window(&region, 5, 5), None);
    // The polygon carries its own box.
    let mut polygon = the_region(ahk::desktop::WindowRegionKind::Polygon);
    polygon.points = vec![(5, 5), (25, 5), (25, 15)];
    assert_eq!(
        the_box_of_a_region(&polygon),
        Some(TheBox {
            left: 5,
            top: 5,
            width: 20,
            height: 10
        })
    );
}

/// The shape of a region is the rows of pixels that it holds, and the
/// rectangle is not one of them: the extension takes it as a
/// rectangle.
#[test]
fn the_shape_of_a_region_is_the_rows_of_its_pixels() {
    let mut region = the_region(ahk::desktop::WindowRegionKind::Ellipse);
    region.width = 64;
    region.height = 64;
    let shape = the_shape_of_a_region(&region, 200, 120).expect("the ellipse");
    // The rows of the ellipse: the middle of it is wide and the top of
    // it is narrow.
    assert!(shape.rectangles.len() > 1);
    let first = shape.rectangles[0];
    let middle = shape.rectangles[shape.rectangles.len() / 2];
    assert!(middle.width > first.width);
    assert_eq!(
        shape.held,
        TheBox {
            left: 0,
            top: 0,
            width: 64,
            height: 64
        }
    );
    // A shape that is flat does not reach the sides of the box that
    // was asked for, and the box of its pixels is smaller.
    let mut flat = the_region(ahk::desktop::WindowRegionKind::Ellipse);
    flat.width = 100;
    flat.height = 2;
    let shape = the_shape_of_a_region(&flat, 200, 120).expect("the flat ellipse");
    assert!(shape.held.width < 100);
    assert_eq!(shape.held.height, 2);
    // The rectangle has no rows: the extension takes it as a rectangle.
    let rectangle = the_region(ahk::desktop::WindowRegionKind::Rectangle);
    assert!(the_shape_of_a_region(&rectangle, 200, 120).is_none());
}

/// The X server gives the region to a window, and the shape it holds is
/// the one that was asked for.
///
/// WHY skipped by default: the machine that runs the tests does not
/// always have a screen of the X11, and a test that needs one is
/// skipped.
#[test]
#[ignore = "needs a live X11 server"]
fn the_x11_server_gives_the_region_to_a_window() {
    let Ok(mut desktop) = X11Desktop::open() else {
        return;
    };
    let display = desktop.display;
    let root = ffi::XDefaultRootWindow(display);
    let window = ffi::XCreateSimpleWindow(display, root, 0, 0, 200, 120, 0, 0, 0);
    assert_ne!(window, 0, "the X server did not give a window to the test");
    ffi::XMapWindow(display, window);
    ffi::XFlush(display);
    std::thread::sleep(std::time::Duration::from_millis(500));

    let info = ahk::desktop::WindowInfo {
        id: window as i64,
        title: "The window of the test".to_string(),
        ..Default::default()
    };

    // The rectangle: the server holds it at the place that was asked
    // for.
    let mut region = the_region(ahk::desktop::WindowRegionKind::Rectangle);
    region.x = 10;
    region.y = 20;
    region.width = 100;
    region.height = 60;
    desktop
        .set_window_region(&info, &region)
        .expect("the window takes the region");
    let shape = ffi::the_shape_of_the_server(display, window).expect("the shape");
    assert!(shape.shaped);
    assert_eq!((shape.x, shape.y, shape.width, shape.height), (10, 20, 100, 60));

    // The region of the window itself: the shape is taken away.
    let none = the_region(ahk::desktop::WindowRegionKind::None);
    desktop
        .set_window_region(&info, &none)
        .expect("the window takes the region away");
    let shape = ffi::the_shape_of_the_server(display, window).expect("the shape");
    assert!(!shape.shaped, "the window has no shape of its own any more");

    // The ellipse: the server holds the box of it.
    let mut ellipse = the_region(ahk::desktop::WindowRegionKind::Ellipse);
    ellipse.width = 80;
    ellipse.height = 80;
    desktop
        .set_window_region(&info, &ellipse)
        .expect("the window takes the ellipse");
    let shape = ffi::the_shape_of_the_server(display, window).expect("the shape");
    assert!(shape.shaped);
    assert_eq!((shape.x, shape.y, shape.width, shape.height), (0, 0, 80, 80));

    // An ellipse that is flat: the server holds the box of the pixels
    // that are inside it, and that box is smaller than the one that
    // was asked for. The change happened, and the tree says so.
    let mut flat = the_region(ahk::desktop::WindowRegionKind::Ellipse);
    flat.width = 100;
    flat.height = 2;
    desktop
        .set_window_region(&info, &flat)
        .expect("the window takes the flat ellipse");
    let shape = ffi::the_shape_of_the_server(display, window).expect("the shape");
    assert!(shape.shaped);
    assert_eq!(shape.height, 2);
    assert!(
        shape.width < 100,
        "the flat ellipse does not reach the sides of the box: {}",
        shape.answer()
    );

    // ICCCM WM_HINTS InputHint lets X11 disable and re-enable input on a window.
    desktop
        .set_window_enabled(&info, false)
        .expect("the X server sets WM_HINTS InputHint=0");
    desktop
        .set_window_enabled(&info, true)
        .expect("the X server sets WM_HINTS InputHint=1");

    ffi::XFlush(display);
}

#[test]
fn x11_xi2_and_grab_symbols_are_in_the_table() {
    for name in [
        b"XQueryExtension\0".as_slice(),
        b"XGetEventData\0".as_slice(),
        b"XFreeEventData\0".as_slice(),
        b"XGrabKeyboard\0".as_slice(),
        b"XUngrabKeyboard\0".as_slice(),
        b"XGetInputFocus\0".as_slice(),
        b"XIQueryVersion\0".as_slice(),
        b"XISelectEvents\0".as_slice(),
    ] {
        assert!(ffi::SYMBOLS.contains(&name), "missing X11 symbol: {name:?}");
    }
    let of_xi: Vec<&[u8]> = ffi::SYMBOLS
        .iter()
        .zip(ffi::LIBRARIES.iter())
        .filter(|(_, library)| **library == ffi::Lib::Xi)
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(of_xi.len(), 2);
    for name in of_xi {
        assert!(name.starts_with(b"XI"), "only XI2 calls live in libXi: {name:?}");
    }
}

#[test]
fn x11_hook_state_drives_hotstrings_hook_hotkeys_inputhook_and_selective_capture() {
    let mut state = X11HookState {
        hook_keyboard: true,
        hook_mouse: true,
        ..Default::default()
    };
    assert!(state.hotstrings.register(":btw:"));
    assert!(state.hotstrings.register(":C:BTW:"));
    state.hook_hotkeys.register("*F1").unwrap();
    state.hook_hotkeys.register("~^c").unwrap();
    state.hook_hotkeys.register("CapsLock & j").unwrap();
    state.hook_hotkeys.register(">^k").unwrap();

    // Hotstring `:btw:` with BackSpace correction ("bx<BS>tw")
    assert_eq!(state.feed_key("b", 56, true, Some('b')).0, Vec::<String>::new());
    state.feed_key("b", 56, false, None);
    assert_eq!(state.feed_key("x", 53, true, Some('x')).0, Vec::<String>::new());
    state.feed_key("x", 53, false, None);
    state.feed_key("BackSpace", 22, true, None);
    state.feed_key("BackSpace", 22, false, None);
    assert_eq!(state.feed_key("t", 28, true, Some('t')).0, Vec::<String>::new());
    state.feed_key("t", 28, false, None);
    // The `w` that completes the `btw` fires nothing: a hotstring
    // without the option `*` waits for an ending character, and a letter
    // is not one. Measured on the binary of v2.0.33
    // (`scripts/hook-probes/hs-end.ahk`, the probe of the case
    // `a_hotstring_fires_when_the_text_is_typed` of
    // `crates/ahk-box/src/hotkeys.rs`), and measured again on the state
    // of this hook: the `w` answers `[]` and the space answers the
    // abbreviation with the ending character.
    assert_eq!(state.feed_key("w", 25, true, Some('w')).0, Vec::<String>::new());
    state.feed_key("w", 25, false, None);
    assert_eq!(
        state.feed_key("space", 65, true, Some(' ')).0,
        vec!["btw ".to_string()]
    );
    state.feed_key("space", 65, false, None);

    // Hook hotkey `*F1` with Shift held -> fires and suppresses
    state.feed_key("Shift_L", 50, true, None);
    let (fired, suppress) = state.feed_key("F1", 67, true, None);
    assert_eq!(fired, vec!["*F1".to_string()]);
    assert!(suppress);
    state.feed_key("F1", 67, false, None);
    state.feed_key("Shift_L", 50, false, None);

    // Hook hotkey `~^c` passthrough -> fires and does NOT suppress
    state.feed_key("Control_L", 37, true, None);
    let (fired, suppress) = state.feed_key("c", 54, true, Some('c'));
    assert_eq!(fired, vec!["~^c".to_string()]);
    assert!(!suppress);
    state.feed_key("c", 54, false, None);
    state.feed_key("Control_L", 37, false, None);

    // Side-specific `>^k` matches Control_R only
    state.feed_key("Control_L", 37, true, None);
    assert!(state.feed_key("k", 45, true, Some('k')).0.is_empty());
    state.feed_key("k", 45, false, None);
    state.feed_key("Control_L", 37, false, None);
    state.feed_key("Control_R", 105, true, None);
    let (fired, suppress) = state.feed_key("k", 45, true, Some('k'));
    assert_eq!(fired, vec![">^k".to_string()]);
    assert!(suppress);
    state.feed_key("k", 45, false, None);
    state.feed_key("Control_R", 105, false, None);

    // Custom two-key combo `CapsLock & j`
    state.feed_key("Caps_Lock", 66, true, None);
    let (fired, suppress) = state.feed_key("j", 44, true, Some('j'));
    assert_eq!(fired, vec!["CapsLock & j".to_string()]);
    assert!(suppress);
    state.feed_key("j", 44, false, None);
    state.feed_key("Caps_Lock", 66, false, None);

    // Selective capture: VisibleText=false suppresses printable 'a', passes Escape
    state.capture.update(false, true, "");
    assert!(state.feed_key("a", 38, true, Some('a')).1);
    assert!(state.feed_key("a", 38, false, None).1);
    assert!(!state.feed_key("Escape", 9, true, None).1);
    assert!(!state.feed_key("Escape", 9, false, None).1);

    // Mouse button + wheel events into InputHook queue
    state.hook_events.clear();
    state.feed_button(1, true);
    state.feed_button(4, true);
    state.feed_button(4, false); // wheel release ignored
    assert_eq!(state.hook_events.len(), 2);
    assert_eq!(state.hook_events[0].key_name, "LButton");
    assert_eq!(state.hook_events[1].key_name, "WheelUp");
}

#[test]
fn decodes_x11_pointer_button_mask() {
    assert!(X11Desktop::pointer_buttons_from_mask(0).is_empty());
    assert_eq!(
        X11Desktop::pointer_buttons_from_mask(1 << 8),
        vec!["LButton".to_string()]
    );
    assert_eq!(
        X11Desktop::pointer_buttons_from_mask((1 << 8) | (1 << 9) | (1 << 10)),
        vec![
            "LButton".to_string(),
            "MButton".to_string(),
            "RButton".to_string()
        ]
    );
}
