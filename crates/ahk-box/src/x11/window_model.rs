//! X11 window attributes, atoms cache, and AHK style/transparency bit mapping.

use std::ffi::{c_int, c_long, c_ulong, c_void};

use super::X11Desktop;

// ---------------------------------------------------------------------------
// The attributes of a window of the X11 and the mapping of the style bits.
// ---------------------------------------------------------------------------

/// The mirror of the `XWindowAttributes` of the Xlib.
///
/// WHY a mirror: the Xlib writes the structure and never gives it back
/// to him. The shape is the one of the headers of the X11, and the
/// assertions below pin the place of the fields that the tree reads -- a
/// wrong place is a failure of the compilation and not a wrong answer in
/// the run.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct XWindowAttributesMirror {
    /// The place of the window inside its mother.
    pub x: c_int,
    pub y: c_int,
    /// The width and the height of the window.
    pub width: c_int,
    pub height: c_int,
    pub border_width: c_int,
    pub depth: c_int,
    pub visual: *mut c_void,
    pub root: c_ulong,
    pub class: c_int,
    pub bit_gravity: c_int,
    pub win_gravity: c_int,
    pub backing_store: c_int,
    pub backing_planes: c_ulong,
    pub backing_pixel: c_ulong,
    pub save_under: c_int,
    pub colormap: c_ulong,
    pub map_installed: c_int,
    /// The state of the map of the window: `IsViewable` when it is on
    /// the screen.
    pub map_state: c_int,
    pub all_event_masks: c_long,
    pub your_event_mask: c_long,
    pub do_not_propagate_mask: c_long,
    /// The window commands the screen, and the window manager does not
    /// arrange it.
    pub override_redirect: c_int,
    pub screen: *mut c_void,
}

const _: () = {
    assert!(std::mem::offset_of!(XWindowAttributesMirror, map_state) > 0);
    assert!(
        std::mem::offset_of!(XWindowAttributesMirror, map_state)
            < std::mem::offset_of!(XWindowAttributesMirror, override_redirect)
    );
    assert!(
        std::mem::offset_of!(XWindowAttributesMirror, override_redirect)
            < std::mem::size_of::<XWindowAttributesMirror>()
    );
};

// The places of LP64, which is the shape of a machine of 64 bits of the
// Linux and of the FreeBSD. A wrong place here is a wrong answer in the
// run, and the assertion turns it into a failure of the compilation.
#[cfg(all(
    target_pointer_width = "64",
    any(target_os = "linux", target_os = "freebsd")
))]
const _: () = {
    assert!(std::mem::offset_of!(XWindowAttributesMirror, map_state) == 92);
    assert!(std::mem::offset_of!(XWindowAttributesMirror, override_redirect) == 120);
    assert!(std::mem::size_of::<XWindowAttributesMirror>() == 136);
};

/// The event of a client message, the mirror of the `XClientMessageEvent`.
///
/// WHY a mirror: the message that asks a change of the window manager is
/// an event, and the Xlib writes the whole event in the structure that
/// the hand gives to it.
#[repr(C)]
pub(super) struct XClientMessageEvent {
    /// The type of the event: `ClientMessage`.
    pub(super) kind: c_int,
    pub(super) serial: c_ulong,
    /// True when the event was sent by `XSendEvent`.
    pub(super) send_event: c_int,
    pub(super) display: *mut c_void,
    /// The window of whom the message is.
    pub(super) window: c_ulong,
    /// The type of the message: the atom that says it.
    pub(super) message_type: c_ulong,
    /// The shape of the data: 32 for the numbers of 32 bits.
    pub(super) format: c_int,
    /// The data of the message.
    pub(super) data: [c_long; 5],
}

const _: () = {
    assert!(std::mem::offset_of!(XClientMessageEvent, window) == 32);
    assert!(std::mem::offset_of!(XClientMessageEvent, message_type) == 40);
    assert!(std::mem::offset_of!(XClientMessageEvent, format) == 48);
    assert!(std::mem::offset_of!(XClientMessageEvent, data) == 56);
};

/// `ClientMessage`: the type of the event of a client message.
pub(super) const CLIENT_MESSAGE: c_int = 33;
/// `SubstructureRedirectMask | SubstructureNotifyMask`: the mask that the
/// window manager listens to on the root window.
///
/// WHY the two: the EWMH says that the client message goes to the root
/// window of the screen, and the manager listens to it with the two masks
/// of the substructure.
pub(super) const SUBSTRUCTURE_MASK: c_long = (1 << 20) | (1 << 19);
/// `XA_CARDINAL`: the type of a number of 32 bits in a property.
pub(super) const XA_CARDINAL: c_ulong = 6;
/// `XA_STRING`: the type of a Latin-1 string in a property (`WM_NAME`).
pub(super) const XA_STRING: c_ulong = 31;
/// `IsViewable`: the state of the map of a window that is on the screen.
pub(super) const IS_VIEWABLE: c_int = 2;
/// `IconicState`: the state of the ICCCM of a minimized window.
pub(super) const ICONIC_STATE: c_long = 3;
/// `NormalState`: the state of the ICCCM of a restored window.
pub(super) const NORMAL_STATE: c_long = 1;

/// How many levels of the tree of the windows the walk goes.
pub(super) const THE_DEPTH_OF_THE_TREE: usize = 3;
/// How many windows the walk reads at most.
///
/// WHY a ceiling: the walk asks the server for each window, and a
/// session with thousands of windows cannot make the tree wait for all
/// of them.
pub(super) const THE_MANY_WINDOWS: usize = 512;

/// How many clients the listing of the session reads at most.
///
/// WHY a ceiling: the client list of the window manager is a property of the
/// root window, and a session with thousands of clients cannot make the tree
/// wait for all of them.
pub(super) const THE_MANY_CLIENTS: usize = 512;

/// The atoms that the walk of the windows needs.
///
/// WHY only once: each atom is a trip to the server, and the walk asks
/// for them once and uses the list in every window.
pub(super) struct TheAtoms {
    /// The list of the windows that the window manager of the session
    /// manages: the `_NET_CLIENT_LIST` of the root window.
    pub(super) net_client_list: c_ulong,
    /// The stacking-ordered (bottom-to-top) managed client windows:
    /// `_NET_CLIENT_LIST_STACKING`.
    pub(super) net_client_list_stacking: c_ulong,
    pub(super) net_wm_name: c_ulong,
    pub(super) wm_class: c_ulong,
    pub(super) net_wm_pid: c_ulong,
    pub(super) net_wm_state: c_ulong,
    pub(super) net_wm_state_above: c_ulong,
    pub(super) net_wm_state_fullscreen: c_ulong,
    pub(super) net_wm_state_maximized_vert: c_ulong,
    pub(super) net_wm_state_maximized_horz: c_ulong,
    pub(super) net_wm_state_hidden: c_ulong,
    pub(super) net_wm_window_opacity: c_ulong,
}

impl TheAtoms {
    /// The atoms that the walk needs, asked of the server only once.
    pub(super) fn of(display: *mut c_void) -> Self {
        Self {
            net_client_list: X11Desktop::the_atom(display, "_NET_CLIENT_LIST"),
            net_client_list_stacking: X11Desktop::the_atom(display, "_NET_CLIENT_LIST_STACKING"),
            net_wm_name: X11Desktop::the_atom(display, "_NET_WM_NAME"),
            wm_class: X11Desktop::the_atom(display, "WM_CLASS"),
            net_wm_pid: X11Desktop::the_atom(display, "_NET_WM_PID"),
            net_wm_state: X11Desktop::the_atom(display, "_NET_WM_STATE"),
            net_wm_state_above: X11Desktop::the_atom(display, "_NET_WM_STATE_ABOVE"),
            net_wm_state_fullscreen: X11Desktop::the_atom(display, "_NET_WM_STATE_FULLSCREEN"),
            net_wm_state_maximized_vert: X11Desktop::the_atom(
                display,
                "_NET_WM_STATE_MAXIMIZED_VERT",
            ),
            net_wm_state_maximized_horz: X11Desktop::the_atom(
                display,
                "_NET_WM_STATE_MAXIMIZED_HORZ",
            ),
            net_wm_state_hidden: X11Desktop::the_atom(display, "_NET_WM_STATE_HIDDEN"),
            net_wm_window_opacity: X11Desktop::the_atom(display, "_NET_WM_WINDOW_OPACITY"),
        }
    }
}

/// What the walk reads of a window of the X11.
///
/// WHY a structure: the style of a window is a FUNCTION of these facts,
/// and the function is pure -- this way it is tested on any machine,
/// without a server and without a screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowFacts {
    /// The number of the window on the server of the X11.
    pub id: u64,
    /// The number of the window that contains it, when it is inside
    /// another one.
    pub parent: u64,
    /// The title of the window: `_NET_WM_NAME` when it has one, and
    /// `WM_NAME` when it does not.
    pub name: String,
    /// The instance of the window: the first half of the `WM_CLASS`.
    pub instance: String,
    /// The class of the window: the second half of the `WM_CLASS`.
    pub class: String,
    /// The process that made the window, by the `_NET_WM_PID`.
    pub pid: i64,
    /// The place of the window.
    pub x: i64,
    pub y: i64,
    /// The size of the window.
    pub width: i64,
    pub height: i64,
    /// The window is on the screen: its `map_state` is `IsViewable`.
    pub visible: bool,
    /// The window is inside another window.
    pub has_parent: bool,
    /// The window is override-redirect: it commands the screen and the
    /// window manager does not arrange it.
    pub override_redirect: bool,
    /// The `_NET_WM_STATE` has the `_NET_WM_STATE_ABOVE`.
    pub above: bool,
    /// The `_NET_WM_STATE` has the `_NET_WM_STATE_FULLSCREEN`.
    pub fullscreen: bool,
    /// The `_NET_WM_STATE` has the two states of maximized.
    pub maximized: bool,
    /// The `_NET_WM_STATE` has the `_NET_WM_STATE_HIDDEN`.
    pub hidden: bool,
    /// The `_NET_WM_WINDOW_OPACITY` of the window, when it has one.
    pub opacity: Option<u32>,
}

/// The style of a window of the X11, in the bits of Windows that the X11
/// expresses.
///
/// The table is the choice of the tree, and each line says where the X11
/// reads the bit:
///
/// | bit | value | where it comes from in the X11 |
/// |-----|-------|------------------------------|
/// | `WS_VISIBLE` | `0x10000000` | the window is mapped (`map_state` is `IsViewable`) |
/// | `WS_CHILD` | `0x40000000` | the window is inside another window (its mother is not the root of the screen) |
/// | `WS_POPUP` | `0x80000000` | the window is override-redirect, or it is a top-level one |
/// | `WS_MINIMIZE` | `0x20000000` | the `_NET_WM_STATE` has the `_NET_WM_STATE_HIDDEN` |
/// | `WS_MAXIMIZE` | `0x01000000` | the `_NET_WM_STATE` has the `_NET_WM_STATE_MAXIMIZED_VERT` and the `_NET_WM_STATE_MAXIMIZED_HORZ` |
/// | `WS_EX_TOPMOST` | `0x00000008` | the `_NET_WM_STATE` has the `_NET_WM_STATE_ABOVE` |
/// | `WS_EX_LAYERED` | `0x00080000` | the window has the `_NET_WM_WINDOW_OPACITY` |
/// | `WS_EX_TRANSPARENT` | `0x00000020` | the X11 does not express it: it is never put |
///
/// The window that has none of these bits answers 0.
///
/// The window that lives at the top of the screen always has the
/// `WS_POPUP` -- a window of the X11 that stands on its own is a popup,
/// and one that is inside another window is a child -- and the zero is
/// the one of the extended style of a plain window.
///
/// WHY the numbers of Windows and not the ones of the X11: a script of the
/// v2 writes the bits of Windows (`WinSetStyle("title", 0x10000000)`), and
/// the tree has to answer a number that the same script understands on
/// any desktop.
pub fn style_bits(facts: &WindowFacts, extended: bool) -> i64 {
    use ahk::window_style::{
        WS_CHILD, WS_EX_LAYERED, WS_EX_TOPMOST, WS_MAXIMIZE, WS_MINIMIZE, WS_POPUP, WS_VISIBLE,
    };
    if extended {
        let mut bits = 0i64;
        if facts.above {
            bits |= i64::from(WS_EX_TOPMOST);
        }
        if facts.opacity.is_some() {
            bits |= i64::from(WS_EX_LAYERED);
        }
        return bits;
    }
    let mut bits = 0i64;
    if facts.visible {
        bits |= i64::from(WS_VISIBLE);
    }
    if facts.has_parent {
        bits |= i64::from(WS_CHILD);
    }
    if facts.override_redirect || !facts.has_parent {
        bits |= i64::from(WS_POPUP);
    }
    if facts.hidden {
        bits |= i64::from(WS_MINIMIZE);
    }
    if facts.maximized {
        bits |= i64::from(WS_MAXIMIZE);
    }
    bits
}

/// What a change of style means for the server of the X11.
///
/// WHY a plan and not the application: the plan is a pure function of the
/// facts and of the new style, and it can be tested on any machine,
/// without a server and without a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleAction {
    /// Map the window, or take it off the screen (`WS_VISIBLE`).
    Map(bool),
    /// Minimize the window, or restore it (`WS_MINIMIZE`).
    Minimized(bool),
    /// Maximize the window, or take it off the maximum (`WS_MAXIMIZE`).
    Maximized(bool),
    /// Put the window above the others, or take it off there
    /// (`WS_EX_TOPMOST`).
    Above(bool),
    /// Give an opacity to the window, or take it off it (`WS_EX_LAYERED`).
    Layered(bool),
    /// Enable or disable pointer pass-through via XShape `ShapeInput` (`WS_EX_TRANSPARENT`).
    ClickThrough(bool),
}

/// The plan of a change of style, or the refusal with the reason.
///
/// The `style` is the new ABSOLUTE style: the runtime has already
/// computed the `+`, the `-` and the `^` over the style that was there.
///
/// The bits that the X11 does not express are refused with the reason --
/// a window that cannot be changed is a failure, and not a silent "0".
///
/// The refusal of the mother of a window holds for the `WS_CHILD` and for
/// the `WS_POPUP`: the mother of a window of the X11 is decided when it
/// is made, and a window that is at the top of the screen cannot go
/// inside another window. A style that does not carry the `WS_POPUP` of a
/// window that is at the top of the screen is refused with that reason.
pub fn plan_style_change(
    current: &WindowFacts,
    style: i64,
    extended: bool,
) -> Result<Vec<StyleAction>, String> {
    use ahk::window_style::{
        WS_CHILD, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_MAXIMIZE, WS_MINIMIZE,
        WS_POPUP, WS_VISIBLE,
    };
    // The style of the v2 is of 32 bits, and this is how it is read: the
    // `ATOU` of the v2 stops at the number of 32 bits.
    let wanted = style as u32;
    let mut actions = Vec::new();
    if extended {
        let above = wanted & WS_EX_TOPMOST != 0;
        if above != current.above {
            actions.push(StyleAction::Above(above));
        }
        let layered = wanted & WS_EX_LAYERED != 0;
        if layered != current.opacity.is_some() {
            actions.push(StyleAction::Layered(layered));
        }
        if wanted & WS_EX_TRANSPARENT != 0 {
            actions.push(StyleAction::ClickThrough(true));
        }
        return Ok(actions);
    }
    let visible = wanted & WS_VISIBLE != 0;
    if visible != current.visible {
        actions.push(StyleAction::Map(visible));
    }
    // The `WS_CHILD` and the `WS_POPUP` say where the window lives: the
    // mother of a window of the X11 is decided when it is made, and the
    // X server does not have a call that changes it.
    let child = wanted & WS_CHILD != 0;
    let popup = wanted & WS_POPUP != 0;
    let is_child = current.has_parent;
    let is_popup = current.override_redirect || !current.has_parent;
    if child != is_child || popup != is_popup {
        return Err(
            "the X11 server does not express WS_CHILD (0x40000000) nor WS_POPUP \
             (0x80000000): the mother of a window is decided when the window is made, and \
             the X server has no call that changes it"
                .to_string(),
        );
    }
    let minimized = wanted & WS_MINIMIZE != 0;
    if minimized != current.hidden {
        actions.push(StyleAction::Minimized(minimized));
    }
    let maximized = wanted & WS_MAXIMIZE != 0;
    if maximized != current.maximized {
        actions.push(StyleAction::Maximized(maximized));
    }
    Ok(actions)
}

/// The colour that a window lets through.
///
/// WHY the empty text: the X11 does not have the colour key of a window
/// of Windows. The transparency of a window of the X11 is the alpha of
/// the `_NET_WM_WINDOW_OPACITY`, and it reaches the whole window -- there
/// is no colour that is not drawn. The answer is the same one that the v2
/// gives for a window that is not "layered": the empty text.
pub fn trans_colour(facts: &WindowFacts) -> String {
    let _ = facts;
    String::new()
}

// ---------------------------------------------------------------------------
// The region of a window: the shapes of it, as a mask of pixels.
// ---------------------------------------------------------------------------

