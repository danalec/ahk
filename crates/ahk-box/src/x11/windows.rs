//! X11 `Windows`, `WindowsRead`, and `WindowsChange` implementations.

use std::ffi::{c_int, c_long, c_short, c_uchar, c_uint, c_ulong, c_ushort, c_void};

use ahk::desktop::{
    Keyboard, Pointer, TheOriginOfTheMenu, TitleMatch, WindowAnswer, Windows, WindowsChange,
    WindowsRead,
};

use super::*;
use super::ffi;
use super::region::*;
use super::window_model::*;

/// The number of a window as the script reads it.
///
/// WHY a function: the number of a window of the X11 is an `XID` of 32
/// bits, and this is the only passage between the number of the server
/// and the number that the script reads. On a machine of 64 bits the
/// conversion is the same thing, and the `clippy` complains about it
/// without a reason.
#[allow(clippy::unnecessary_cast)]
pub(super) fn the_number_of_a_window(id: c_ulong) -> u64 {
    id as u64
}

/// The number of a window as the server of the X11 calls it.
///
/// WHY a function: the passage on the other side of the same account, and
/// the same reason of the `clippy`.
#[allow(clippy::unnecessary_cast)]
pub(super) fn the_window_id(id: u64) -> c_ulong {
    id as c_ulong
}

/// The number of a control, when its text is a number.
///
/// WHY the hexadecimal as well: the number of a window of the X11 is
/// written in decimal by the `xwininfo`, but a script can write the `0x`
/// that the rest of the tree uses.
pub(super) fn the_number_of_a_control(text: &str) -> Option<u64> {
    let text = text.trim();
    if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return u64::from_str_radix(digits, 16).ok();
    }
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok()
}

/// Scale a 32-bit `_NET_WM_WINDOW_OPACITY` cardinal into an AHK 0..=255 alpha.
pub(super) fn opacity_to_alpha(opacity: u32) -> i64 {
    (((opacity as u64) * 255 + (u32::MAX as u64 / 2)) / (u32::MAX as u64)) as i64
}

/// Scale an AHK 0..=255 alpha into a 32-bit `_NET_WM_WINDOW_OPACITY` cardinal.
pub(super) fn alpha_to_opacity(alpha: i64) -> c_ulong {
    let clamped = alpha.clamp(0, 255) as u64;
    ((clamped * u32::MAX as u64) / 255) as c_ulong
}

/// The AHK min/max state from X11 window facts: `1` maximized, `-1` minimized,
/// `0` normal.
pub(super) fn window_min_max_state(facts: &WindowFacts) -> i64 {
    if facts.maximized {
        1
    } else if facts.hidden || !facts.visible {
        -1
    } else {
        0
    }
}

/// Whether a window matches a title query and is not excluded by `excludes`.
pub(super) fn x11_window_matches(
    window: &ahk::desktop::WindowInfo,
    title: &str,
    mode: TitleMatch,
    excludes: &[String],
) -> Result<bool, String> {
    if title.is_empty() && excludes.is_empty() {
        return Ok(false);
    }
    let matched = if title.is_empty() {
        true
    } else if title.eq_ignore_ascii_case("A") {
        window.active
    } else {
        title_matches(&window.title, title, mode)?
    };
    if !matched {
        return Ok(false);
    }
    for excluded in excludes {
        if !excluded.is_empty() && title_matches(&window.title, excluded, mode)? {
            return Ok(false);
        }
    }
    Ok(true)
}

impl X11Desktop {
    /// The text of a property of a window, without the zero of the end.
    pub(super) fn the_text_of_a_property(display: *mut c_void, window: c_ulong, property: c_ulong) -> String {
        let bytes = ffi::property_bytes(display, window, property, 4096);
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }

    /// The place (in root/screen coordinates) and the size of a window.
    pub(super) fn the_geometry_of(display: *mut c_void, window: c_ulong) -> (i64, i64, i64, i64) {
        let mut root: c_ulong = 0;
        let mut x: c_int = 0;
        let mut y: c_int = 0;
        let mut width: c_uint = 0;
        let mut height: c_uint = 0;
        let mut border: c_uint = 0;
        let mut depth: c_uint = 0;
        let answered = ffi::XGetGeometry(
            display,
            window,
            &mut root,
            &mut x,
            &mut y,
            &mut width,
            &mut height,
            &mut border,
            &mut depth,
        );
        if answered == 0 {
            return (0, 0, 0, 0);
        }
        if root != 0 && window != root {
            let mut screen_x: c_int = 0;
            let mut screen_y: c_int = 0;
            let mut child: c_ulong = 0;
            if ffi::XTranslateCoordinates(
                display,
                window,
                root,
                0,
                0,
                &mut screen_x,
                &mut screen_y,
                &mut child,
            ) != 0
            {
                x = screen_x;
                y = screen_y;
            }
        }
        (x as i64, y as i64, width as i64, height as i64)
    }

    /// Screen-coordinate geometry of a specific X11 window ID.
    pub fn window_geometry_by_id(&mut self, id: i64) -> Option<ahk::desktop::WindowGeometry> {
        if id <= 0 {
            return None;
        }
        let display = self.connection().ok()?;
        let (x, y, width, height) = Self::the_geometry_of(display, id as c_ulong);
        if width <= 0 || height <= 0 {
            return None;
        }
        Some(ahk::desktop::WindowGeometry {
            x,
            y,
            width,
            height,
        })
    }

    /// Topmost viewable managed window containing `(x, y)` in Z-order, skipping
    /// `override_redirect` popups (e.g. overlays), hidden/minimized windows, and
    /// windows owned by any PID in `ignore_pids`.
    pub fn top_window_at(
        &mut self,
        x: i64,
        y: i64,
        ignore_pids: &[u32],
    ) -> Result<Option<i64>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let mut candidates = if atoms.net_client_list_stacking != 0 {
            ffi::property_u32_list(
                display,
                root,
                atoms.net_client_list_stacking,
                THE_MANY_CLIENTS as c_long,
            )
        } else {
            Vec::new()
        };
        if candidates.is_empty() && atoms.net_client_list != 0 {
            candidates = ffi::property_u32_list(
                display,
                root,
                atoms.net_client_list,
                THE_MANY_CLIENTS as c_long,
            );
        }
        if candidates.is_empty() {
            candidates = ffi::query_tree(display, root);
        }
        // Both `_NET_CLIENT_LIST_STACKING` and `XQueryTree` are ordered bottom-to-top.
        for window in candidates.into_iter().rev() {
            let Some(attrs) = ffi::window_attributes(display, window) else {
                continue;
            };
            if attrs.map_state != IS_VIEWABLE || attrs.override_redirect != 0 {
                continue;
            }
            if atoms.net_wm_state != 0 && atoms.net_wm_state_hidden != 0 {
                let states = ffi::property_atoms(display, window, atoms.net_wm_state, 32);
                if states.contains(&atoms.net_wm_state_hidden) {
                    continue;
                }
            }
            if !ignore_pids.is_empty()
                && atoms.net_wm_pid != 0
                && let Some(pid) = ffi::property_u32(display, window, atoms.net_wm_pid)
                && ignore_pids.contains(&pid)
            {
                continue;
            }
            let (wx, wy, ww, wh) = Self::the_geometry_of(display, window);
            if ww > 0 && wh > 0 && x >= wx && x < wx + ww && y >= wy && y < wy + wh {
                return Ok(Some(the_number_of_a_window(window) as i64));
            }
        }
        Ok(None)
    }

    /// Currently held X11 pointer buttons (`LButton`, `MButton`, `RButton`) via
    /// `XQueryPointer`'s modifier/button mask.
    pub fn pointer_buttons_down(&mut self) -> Result<Vec<String>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let mut root_return: c_ulong = 0;
        let mut child_return: c_ulong = 0;
        let mut root_x: c_int = 0;
        let mut root_y: c_int = 0;
        let mut win_x: c_int = 0;
        let mut win_y: c_int = 0;
        let mut mask: c_uint = 0;
        let asked = ffi::XQueryPointer(
            display,
            root,
            &mut root_return,
            &mut child_return,
            &mut root_x,
            &mut root_y,
            &mut win_x,
            &mut win_y,
            &mut mask,
        );
        if asked == 0 {
            return Err("XQueryPointer answered nothing about pointer buttons".to_string());
        }
        Ok(Self::pointer_buttons_from_mask(mask))
    }

    /// Decode X11 `XQueryPointer` button mask bits (`Button1Mask..Button3Mask`)
    /// into canonical AHK button names.
    pub fn pointer_buttons_from_mask(mask: c_uint) -> Vec<String> {
        let mut out = Vec::new();
        if (mask & (1 << 8)) != 0 {
            out.push("LButton".to_string());
        }
        if (mask & (1 << 9)) != 0 {
            out.push("MButton".to_string());
        }
        if (mask & (1 << 10)) != 0 {
            out.push("RButton".to_string());
        }
        out
    }

    /// The windows of the session, with the facts that the listing of them
    /// needs.
    ///
    /// WHY the client list: the EWMH says that the window manager of a
    /// session publishes the windows that it manages in the property
    /// `_NET_CLIENT_LIST` of the root window, and a client is a window of the
    /// top level -- the one that a script names. The children of the root are
    /// the answer when the manager publishes no list: they are the windows of
    /// the top level of the tree of the X11.
    ///
    /// WHY the order of the server: the listing is in the order the server
    /// publishes it, and the tree does not reorder it.
    fn the_windows_of_the_session(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let active = ffi::active_window(display, root).unwrap_or(0);
        let clients = if atoms.net_client_list == 0 {
            Vec::new()
        } else {
            ffi::property_u32_list(
                display,
                root,
                atoms.net_client_list,
                THE_MANY_CLIENTS as c_long,
            )
        };
        let windows = if clients.is_empty() {
            ffi::query_tree(display, root)
        } else {
            clients
        };
        Ok(windows
            .into_iter()
            .map(|window| Self::the_window_of_the_listing(display, &atoms, window, active))
            .collect())
    }

    /// The listing of one window of the session.
    ///
    /// WHY the `_NET_WM_NAME` and not the `WM_NAME`: the first one is the
    /// UTF-8 title that the window manager shows, and the second one is the
    /// old title, in the encoding of the locale. A window that has no
    /// `_NET_WM_NAME` answers the `WM_NAME`.
    ///
    /// WHY the class is the second half of the `WM_CLASS`: the property brings
    /// the instance of the program and the class of the window, and the class
    /// is the one that names the window.
    ///
    /// WHY the text is empty: the X server publishes no text of a window. The
    /// texts of the controls of a window of another program are the business of
    /// the accessibility layer, and the tree reads them there.
    ///
    /// WHY the executable is empty: the name of the file of the program is read
    /// when a criterion asks for it -- it is a call that opens the process of
    /// every window, and a list that nobody asks for does not pay for it.
    fn the_window_of_the_listing(
        display: *mut c_void,
        atoms: &TheAtoms,
        window: c_ulong,
        active: c_ulong,
    ) -> ahk::desktop::WindowInfo {
        let mut title = String::new();
        if atoms.net_wm_name != 0 {
            title = Self::the_text_of_a_property(display, window, atoms.net_wm_name);
        }
        if title.is_empty() {
            title = ffi::fetch_name(display, window).unwrap_or_default();
        }
        let mut class = String::new();
        if atoms.wm_class != 0 {
            let bytes = ffi::property_bytes(display, window, atoms.wm_class, 1024);
            let text = String::from_utf8_lossy(&bytes);
            let mut parts = text.split('\0');
            let instance = parts.next().unwrap_or_default().to_string();
            class = parts.next().unwrap_or_default().to_string();
            if class.is_empty() {
                class = instance;
            }
        }
        let mut pid = 0;
        if atoms.net_wm_pid != 0
            && let Some(value) = ffi::property_u32(display, window, atoms.net_wm_pid) {
                pid = value as i64;
            }
        ahk::desktop::WindowInfo {
            id: the_number_of_a_window(window) as i64,
            title,
            class,
            active: window == active,
            exe: String::new(),
            pid,
            text: String::new(),
        }
    }

    /// The facts of all the windows of the session, in one walk.
    ///
    /// WHY one walk: each attribute of a window is a trip to the server
    /// of the X11, and a question per attribute and per window is a
    /// storm of questions. The walk reads what matters of each window
    /// only once, and the rest of the backend asks the list.
    pub(super) fn the_facts_of_the_windows(&mut self) -> Result<Vec<WindowFacts>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let mut facts = Vec::new();
        let mut level = vec![root];
        for _ in 0..THE_DEPTH_OF_THE_TREE {
            let mut next = Vec::new();
            for parent in level {
                for window in ffi::query_tree(display, parent) {
                    facts.push(self.the_facts_of_a_window(display, root, &atoms, window, parent));
                    if facts.len() >= THE_MANY_WINDOWS {
                        return Ok(facts);
                    }
                    next.push(window);
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
        }
        Ok(facts)
    }

    /// The facts of a window, read one by one.
    #[allow(clippy::too_many_arguments)]
    fn the_facts_of_a_window(
        &self,
        display: *mut c_void,
        root: c_ulong,
        atoms: &TheAtoms,
        window: c_ulong,
        parent: c_ulong,
    ) -> WindowFacts {
        let mut facts = WindowFacts {
            id: the_number_of_a_window(window),
            parent: the_number_of_a_window(parent),
            ..WindowFacts::default()
        };
        // The title: the `_NET_WM_NAME` when the window has one, and the
        // `WM_NAME` when it does not.
        if atoms.net_wm_name != 0 {
            facts.name = Self::the_text_of_a_property(display, window, atoms.net_wm_name);
        }
        if facts.name.is_empty() {
            facts.name = ffi::fetch_name(display, window).unwrap_or_default();
        }
        // The class: the `WM_CLASS` brings the instance and the class,
        // separated by a zero.
        if atoms.wm_class != 0 {
            let bytes = ffi::property_bytes(display, window, atoms.wm_class, 1024);
            let text = String::from_utf8_lossy(&bytes);
            let mut parts = text.split('\0');
            facts.instance = parts.next().unwrap_or_default().to_string();
            facts.class = parts.next().unwrap_or_default().to_string();
        }
        // The process: the `_NET_WM_PID`.
        if atoms.net_wm_pid != 0
            && let Some(pid) = ffi::property_u32(display, window, atoms.net_wm_pid) {
                facts.pid = pid as i64;
            }
        // The geometry.
        let (x, y, width, height) = Self::the_geometry_of(display, window);
        facts.x = x;
        facts.y = y;
        facts.width = width;
        facts.height = height;
        // The map and the override-redirect.
        if let Some(attributes) = ffi::window_attributes(display, window) {
            facts.visible = attributes.map_state == IS_VIEWABLE;
            facts.override_redirect = attributes.override_redirect != 0;
        }
        // The mother: the window lives inside another one when its
        // mother is not the root of the screen.
        facts.has_parent = parent != 0 && parent != root;
        // The states.
        if atoms.net_wm_state != 0 {
            let states = ffi::property_atoms(display, window, atoms.net_wm_state, 64);
            let has = |atom: c_ulong| atom != 0 && states.contains(&atom);
            facts.above = has(atoms.net_wm_state_above);
            facts.fullscreen = has(atoms.net_wm_state_fullscreen);
            // The `WS_MAXIMIZE` is the window in both senses: the EWMH
            // says that a maximized window has the two states.
            facts.maximized =
                has(atoms.net_wm_state_maximized_vert) && has(atoms.net_wm_state_maximized_horz);
            facts.hidden = has(atoms.net_wm_state_hidden);
        }
        // The opacity.
        if atoms.net_wm_window_opacity != 0 {
            facts.opacity = ffi::property_u32(display, window, atoms.net_wm_window_opacity);
        }
        facts
    }

    /// The facts of the first window whose title matches what is looked
    /// for.
    ///
    /// WHY the mode of the runtime: the `SetTitleMatchMode` of the script
    /// holds for every question about a window, and the `WinGetStyle` of
    /// the v2 uses the mode that is in force.
    fn the_facts_of_the_window(&mut self, title: &str) -> Result<WindowFacts, String> {
        if title.is_empty() {
            return Err(
                "the title is empty: the runtime asks the desktop by the title of the window \
                 that the script found last, and that window has no title."
                    .to_string(),
            );
        }
        let mode = ahk::settings::title_match_mode();
        for facts in self.the_facts_of_the_windows()? {
            if title_matches(&facts.name, title, mode)? {
                return Ok(facts);
            }
        }
        Err(format!("no X11 window has a title that matches {title:?}"))
    }

    /// The facts of a control of a window.
    ///
    /// WHY the control is looked for like this: the X11 does not have
    /// the named control of a window -- a control is a window of its own,
    /// inside the window -- and the v2 takes the name of a control, its
    /// number or its class. The number of a control of the X11 is the
    /// number of the window of the control, and its class is the one of
    /// the `WM_CLASS`.
    fn the_facts_of_the_control(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<WindowFacts, String> {
        let window = self.the_facts_of_the_window(title)?;
        let wanted = control.trim();
        if wanted.is_empty() {
            return Err("the control has no name".to_string());
        }
        let facts = self.the_facts_of_the_windows()?;
        let children: Vec<&WindowFacts> = facts
            .iter()
            .filter(|facts| facts.parent == window.id)
            .collect();
        // The number: the number of the window of the control.
        if let Some(number) = the_number_of_a_control(wanted) {
            if let Some(found) = children.iter().find(|facts| facts.id == number) {
                return Ok((*found).clone());
            }
            return Err(format!(
                "the window {title:?} has no control with the number {number}"
            ));
        }
        // The class: the `WM_CLASS` of the control.
        for facts in children {
            if facts.class.eq_ignore_ascii_case(wanted)
                || facts.instance.eq_ignore_ascii_case(wanted)
            {
                return Ok(facts.clone());
            }
        }
        Err(format!(
            "the window {title:?} has no control named {wanted:?}"
        ))
    }

    /// Sends a client message to the root window of the screen.
    ///
    /// WHY to the root: the EWMH says that the request of a change of
    /// state goes to the root window of the screen, and the window
    /// manager listens to it with the masks of the substructure.
    fn send_a_client_message(
        display: *mut c_void,
        root: c_ulong,
        window: c_ulong,
        message_type: c_ulong,
        data: [c_long; 5],
    ) -> Result<(), String> {
        if message_type == 0 {
            return Err("the X server has no atom for that message".to_string());
        }
        let mut event = XClientMessageEvent {
            kind: CLIENT_MESSAGE,
            serial: 0,
            send_event: 1,
            display,
            window,
            message_type,
            format: 32,
            data,
        };
        ffi::XSendEvent(
            display,
            root,
            0,
            SUBSTRUCTURE_MASK,
            (&mut event as *mut XClientMessageEvent).cast::<c_void>(),
        );
        ffi::XFlush(display);
        Ok(())
    }

    /// Asks the window manager to put a state in the window, or to take
    /// it away.
    ///
    /// WHY a client message: the `_NET_WM_STATE` is of the window
    /// manager, and the EWMH says that the client asks for the change
    /// with a message to the root window of the screen.
    fn change_the_state(
        display: *mut c_void,
        root: c_ulong,
        window: c_ulong,
        state: c_ulong,
        add: bool,
    ) -> Result<(), String> {
        let message_type = Self::the_atom(display, "_NET_WM_STATE");
        // The data: the action (0 = take away, 1 = put), the atom of
        // the state, the source (1 = the application) and two empty
        // places.
        Self::send_a_client_message(
            display,
            root,
            window,
            message_type,
            [if add { 1 } else { 0 }, state as c_long, 1, 0, 0],
        )
    }

    /// Minimizes the window, or restores it, by the message of the ICCCM.
    ///
    /// WHY the ICCCM and not the EWMH: the `_NET_WM_STATE_HIDDEN` is a
    /// state that the window manager puts when it minimizes a window, and
    /// the request of the minimization is the message `WM_CHANGE_STATE`
    /// of the ICCCM, with the state `IconicState`.
    fn change_the_iconic_state(
        display: *mut c_void,
        root: c_ulong,
        window: c_ulong,
        iconic: bool,
    ) -> Result<(), String> {
        let message_type = Self::the_atom(display, "WM_CHANGE_STATE");
        Self::send_a_client_message(
            display,
            root,
            window,
            message_type,
            [if iconic { ICONIC_STATE } else { NORMAL_STATE }, 0, 0, 0, 0],
        )
    }

    /// Applies the plan of a change of style on the server of the X11.
    pub(super) fn apply_style_actions(
        &mut self,
        display: *mut c_void,
        root: c_ulong,
        window: c_ulong,
        actions: &[StyleAction],
    ) -> Result<(), String> {
        let atoms = TheAtoms::of(display);
        for action in actions {
            match *action {
                StyleAction::Map(true) => {
                    ffi::XMapWindow(display, window);
                }
                StyleAction::Map(false) => {
                    ffi::XUnmapWindow(display, window);
                }
                StyleAction::Above(above) => {
                    Self::change_the_state(display, root, window, atoms.net_wm_state_above, above)?;
                }
                StyleAction::Maximized(maximized) => {
                    Self::change_the_state(
                        display,
                        root,
                        window,
                        atoms.net_wm_state_maximized_vert,
                        maximized,
                    )?;
                    Self::change_the_state(
                        display,
                        root,
                        window,
                        atoms.net_wm_state_maximized_horz,
                        maximized,
                    )?;
                }
                StyleAction::Minimized(minimized) => {
                    Self::change_the_iconic_state(display, root, window, minimized)?;
                }
                StyleAction::Layered(layered) => {
                    if layered {
                        // The opacity of a window that lets nothing
                        // through: the `0xFFFFFFFF` of the EWMH.
                        let value: c_ulong = 0xffff_ffff;
                        ffi::XChangeProperty(
                            display,
                            window,
                            atoms.net_wm_window_opacity,
                            XA_CARDINAL,
                            32,
                            0,
                            (&value as *const c_ulong).cast::<c_uchar>(),
                            1,
                        );
                    } else {
                        // The window without opacity is a window
                        // without the property: there is no value that
                        // means "this window is not transparent".
                        ffi::XDeleteProperty(display, window, atoms.net_wm_window_opacity);
                    }
                }
                StyleAction::ClickThrough(on) => {
                    // XShape `ShapeInput = 2`, `ShapeSet = 0`: empty rect list makes the
                    // window click-through (`WS_EX_TRANSPARENT`); `None` mask restores input.
                    if let Some(shape) = ffi::xlib::shape_fns() {
                        unsafe {
                            if on {
                                (shape.combine_rects)(display, window, 2, 0, 0, std::ptr::null(), 0, 0, 0);
                            } else {
                                (shape.combine_mask)(display, window, 2, 0, 0, 0, 0);
                            }
                        }
                    }
                }
            }
        }
        ffi::XFlush(display);
        Ok(())
    }
}

impl Windows for X11Desktop {}
impl WindowsRead for X11Desktop {
    fn window_capabilities(&mut self) -> Vec<String> {
        // The names are the ones of `WinGetCapability`, and the list is the
        // part of them that this desktop carries.
        //
        // WHY the list is its own and not the one of the lab: the server of
        // X11 has the state of a window, and the lab box does not. The list
        // of the lab is the one of a session with no windows.
        vec![
            "AlwaysOnTopGet".to_string(),
            "AlwaysOnTopSet".to_string(),
            "WindowEnabledGet".to_string(),
            "ControlEnabledGet".to_string(),
            "WindowList".to_string(),
            "WindowActivate".to_string(),
            "WindowMinimize".to_string(),
            "WindowClose".to_string(),
        ]
    }
    fn window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        let facts = self.the_facts_of_the_windows()?;
        Ok(facts
            .iter()
            .find(|fact| fact.id as i64 == window.id)
            .map(|fact| fact.visible))
    }
    fn carries_the_gui(&mut self) -> bool {
        self.lab.carries_the_gui()
    }
    fn gui_combo_items(&mut self, number: u64) -> Result<String, String> {
        self.lab.gui_combo_items(number)
    }
    fn gui_combo_choice(&mut self, number: u64) -> Result<(i64, String), String> {
        self.lab.gui_combo_choice(number)
    }
    fn gui_control_items(&mut self, number: u64) -> Result<Vec<String>, String> {
        self.lab.gui_control_items(number)
    }
    fn gui_control_choice(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_control_choice(number)
    }
    fn gui_control_choices(&mut self, number: u64) -> Result<Vec<i64>, String> {
        self.lab.gui_control_choices(number)
    }
    fn gui_window_geometry(
        &mut self,
        handle: u64,
        client: bool,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        self.lab.gui_window_geometry(handle, client)
    }
    fn gui_margin(&mut self, handle: u64, x: Option<i64>, y: Option<i64>) -> Result<(), String> {
        self.lab.gui_margin(handle, x, y)
    }
    fn gui_combo_find(&mut self, number: u64, text: &str) -> Result<i64, String> {
        self.lab.gui_combo_find(number, text)
    }
    fn gui_status_text(&mut self) -> Result<String, String> {
        self.lab.gui_status_text()
    }
    fn gui_list_count(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_list_count(number)
    }
    fn gui_list_column_count(&mut self, number: u64) -> Option<i64> {
        self.lab.gui_list_column_count(number)
    }
    fn gui_list_insert_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<i64> {
        self.lab.gui_list_insert_col(number, col, options, title)
    }
    fn gui_list_modify_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<bool> {
        self.lab.gui_list_modify_col(number, col, options, title)
    }
    fn gui_list_delete_col(&mut self, number: u64, col: i64) -> Option<bool> {
        self.lab.gui_list_delete_col(number, col)
    }
    fn gui_list_delete(&mut self, number: u64, row: i64) -> Option<bool> {
        self.lab.gui_list_delete(number, row)
    }
    fn gui_list_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        self.lab.gui_list_text(number, row, col)
    }
    fn gui_list_content(&mut self, number: u64, selected: bool) -> Result<String, String> {
        self.lab.gui_list_content(number, selected)
    }
    fn gui_list_next(&mut self, number: u64, start: i64) -> Result<i64, String> {
        self.lab.gui_list_next(number, start)
    }
    fn gui_list_next_with_mode(
        &mut self,
        number: u64,
        start: i64,
        mode: &str,
    ) -> Result<i64, String> {
        self.lab.gui_list_next_with_mode(number, start, mode)
    }
    fn gui_tree_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        self.lab.gui_tree_get(number, item, attribute)
    }
    fn gui_tree_count(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_tree_count(number)
    }
    fn gui_tree_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        self.lab.gui_tree_text(number, item)
    }
    fn gui_tree_relation(&mut self, number: u64, item: i64, relation: &str) -> Result<i64, String> {
        self.lab.gui_tree_relation(number, item, relation)
    }
    fn gui_tree_selection(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_tree_selection(number)
    }
    fn gui_control_pos(&mut self, number: u64) -> Result<(i64, i64, i64, i64), String> {
        self.lab.gui_control_pos(number)
    }
    fn gui_caret(&mut self) -> Result<Option<(i64, i64)>, String> {
        self.lab.gui_caret()
    }
    fn gui_number_named(&mut self, classnn: &str) -> Result<i64, String> {
        self.lab.gui_number_named(classnn)
    }
    fn gui_classnn(&mut self, number: u64) -> Result<String, String> {
        self.lab.gui_classnn(number)
    }
    fn gui_handle(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_handle(number)
    }
    fn gui_focused(&mut self) -> Result<String, String> {
        self.lab.gui_focused()
    }
    fn gui_selection(&mut self, number: u64) -> Result<String, String> {
        self.lab.gui_selection(number)
    }
    fn gui_cursor(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_cursor(number)
    }
    fn gui_line_count(&mut self, number: u64) -> Result<i64, String> {
        self.lab.gui_line_count(number)
    }
    fn v1_gui_windows(&mut self) -> Result<Vec<String>, String> {
        self.lab.v1_gui_windows()
    }
    fn v1_gui_is_open(&mut self, name: &str) -> Result<bool, String> {
        self.lab.v1_gui_is_open(name)
    }
    fn v1_gui_number_of(&mut self, name: &str) -> Result<i64, String> {
        self.lab.v1_gui_number_of(name)
    }
    fn v1_gui_caption(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.lab.v1_gui_caption(window, number)
    }
    fn v1_gui_number_named(&mut self, window: &str, name: &str) -> Result<i64, String> {
        self.lab.v1_gui_number_named(window, name)
    }
    fn v1_gui_handle(&mut self, window: &str, number: u64) -> Result<i64, String> {
        self.lab.v1_gui_handle(window, number)
    }
    fn v1_gui_window_handle(&mut self, window: &str) -> Result<i64, String> {
        self.lab.v1_gui_window_handle(window)
    }
    fn v1_gui_focused(&mut self, window: &str) -> Result<String, String> {
        self.lab.v1_gui_focused(window)
    }
    fn v1_gui_control_pos(
        &mut self,
        window: &str,
        number: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        self.lab.v1_gui_control_pos(window, number)
    }
    fn v1_gui_classnn(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.lab.v1_gui_classnn(window, number)
    }
    fn v1_gui_control_name(&mut self, window: &str, number: u64) -> Result<String, String> {
        self.lab.v1_gui_control_name(window, number)
    }
    fn v1_gui_name_of_handle(&mut self, handle: i64) -> Result<String, String> {
        self.lab.v1_gui_name_of_handle(handle)
    }
    fn v1_gui_submit(&mut self, window: &str) -> Result<Vec<(String, String)>, String> {
        self.lab.v1_gui_submit(window)
    }
    fn v1_lv_count(&mut self, number: u64, mode: &str) -> Result<i64, String> {
        self.lab.v1_lv_count(number, mode)
    }
    fn v1_lv_next(&mut self, number: u64, start: i64, mode: &str) -> Result<i64, String> {
        self.lab.v1_lv_next(number, start, mode)
    }
    fn v1_lv_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        self.lab.v1_lv_text(number, row, col)
    }
    fn v1_lv_firstvisible(&mut self, number: u64) -> Result<i64, String> {
        self.lab.v1_lv_firstvisible(number)
    }
    fn v1_tv_count(&mut self, number: u64) -> Result<i64, String> {
        self.lab.v1_tv_count(number)
    }
    fn v1_tv_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        self.lab.v1_tv_text(number, item)
    }
    fn v1_tv_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        self.lab.v1_tv_get(number, item, attribute)
    }
    fn v1_tv_child(&mut self, number: u64, parent: i64) -> Result<i64, String> {
        self.lab.v1_tv_child(number, parent)
    }
    fn v1_tv_parent(&mut self, number: u64, item: i64) -> Result<i64, String> {
        self.lab.v1_tv_parent(number, item)
    }
    fn v1_tv_next(&mut self, number: u64, item: i64, mode: &str) -> Result<i64, String> {
        self.lab.v1_tv_next(number, item, mode)
    }
    fn v1_tv_prev(&mut self, number: u64, item: i64) -> Result<i64, String> {
        self.lab.v1_tv_prev(number, item)
    }
    fn v1_tv_selection(&mut self, number: u64) -> Result<i64, String> {
        self.lab.v1_tv_selection(number)
    }
    fn menu_handle(&mut self, menu: u64) -> Result<i64, String> {
        self.lab.menu_handle(menu)
    }
    fn menu_count(&mut self, menu: u64) -> Result<i64, String> {
        self.lab.menu_count(menu)
    }
    fn menu_is_enabled(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        self.lab.menu_is_enabled(menu, name)
    }
    fn menu_is_checked(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        self.lab.menu_is_checked(menu, name)
    }
    fn the_origin_of_the_menu(
        &mut self,
        origin: TheOriginOfTheMenu,
    ) -> Result<(i32, i32), String> {
        self.lab.the_origin_of_the_menu(origin)
    }
    fn gui_font_handle(&mut self, handle: u64) -> Result<i64, String> {
        self.lab.gui_font_handle(handle)
    }
    fn gui_is_open(&mut self) -> bool {
        self.lab.gui_is_open()
    }
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        self.lab.gui_events()
    }
    fn active_window(
        &mut self,
        _include_text: bool,
    ) -> Result<Option<ahk::desktop::WindowInfo>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let Some(active) = ffi::active_window(display, root) else {
            return Ok(None);
        };
        let atoms = TheAtoms::of(display);
        Ok(Some(Self::the_window_of_the_listing(
            display, &atoms, active, active,
        )))
    }
    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let Some(id) = ffi::active_window(display, root) else {
            return Ok(None);
        };
        Ok(ffi::fetch_name(display, id))
    }
    /// The texts of the controls of a window of another program: the tree
    /// of the accessibility of the session, which the tree of the box
    /// reads.
    fn window_text(&mut self, id: &str) -> Result<Option<String>, String> {
        self.lab.window_text(id)
    }
    /// The controls of a window of another program: the tree of the
    /// accessibility of the session, which the tree of the box reads.
    fn window_controls(&mut self, id: &str, handles: bool) -> Result<Option<String>, String> {
        self.lab.window_controls(id, handles)
    }
    /// The text of a control of a window: the tree of the accessibility of
    /// the session, which the tree of the box reads.
    fn control_text(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlAnswer, String> {
        self.lab.control_text(control, title)
    }
    /// Whether a control of a window is visible: the states of the tree of
    /// the accessibility of the session, which the tree of the box reads.
    fn control_visible(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlFlag, String> {
        self.lab.control_visible(control, title)
    }
    /// Whether a control of a window is enabled: the states of the tree of
    /// the accessibility of the session, which the tree of the box reads.
    fn control_enabled(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlFlag, String> {
        self.lab.control_enabled(control, title)
    }
    /// The process of a window: the tree of the accessibility of the session
    /// knows the process of every application, and the tree of the box
    /// reads it.
    fn window_pid(&mut self, title: &str) -> Result<Option<i64>, String> {
        self.lab.window_pid(title)
    }
    /// The windows of the session, in the order the X server lists them.
    ///
    /// WHY the client list of the root window: the EWMH says that the window
    /// manager of the session publishes there the windows that it manages, and
    /// a client is a window of the top level -- the one that a script names.
    /// The children of the root are the answer when the manager publishes no
    /// list.
    fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        self.the_windows_of_the_session()
    }
    /// The windows of the X11 session are the ones of the box, and the flag
    /// of the hidden windows is refused there.
    fn windows_including_hidden(
        &mut self,
        hidden: bool,
    ) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        self.lab.windows_including_hidden(hidden)
    }

    /// The windows whose title matches, in the order the desktop lists them.
    ///
    /// The empty title matches every window: the listing asks about every
    /// window of the session, and not about the one that the script found
    /// last -- the runtime resolves that one before it asks the desktop.
    ///
    /// WHY the mode of the question: the mode is the way the title of a window
    /// is matched with the text that is wanted, and it is the setting of the
    /// script -- the runtime hands it with the question.
    fn matching_windows(
        &mut self,
        title: &str,
        mode: TitleMatch,
    ) -> Result<Vec<ahk::desktop::WindowRef>, String> {
        let mut matched = Vec::new();
        for window in self.the_windows_of_the_session()? {
            if title.is_empty() || title_matches(&window.title, title, mode)? {
                matched.push(ahk::desktop::WindowRef {
                    id: window.id.to_string(),
                    class: window.class.clone(),
                });
            }
        }
        Ok(matched)
    }
    fn window_active(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        if title.is_empty() {
            return Ok(WindowAnswer::Unknown(
                "the title is empty: the runtime asks the desktop by the title of the window \
                 that the script found last, and that window has no title."
                    .to_string(),
            ));
        }
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let Some(id) = ffi::active_window(display, root) else {
            return Ok(WindowAnswer::Unknown(
                "the window manager publishes no _NET_ACTIVE_WINDOW; the active window is unknown"
                    .to_string(),
            ));
        };
        let Some(name) = ffi::fetch_name(display, id) else {
            return Ok(WindowAnswer::Unknown(format!(
                "the active X11 window {id} has no WM_NAME"
            )));
        };
        Ok(if title_matches(&name, title, mode)? {
            WindowAnswer::Active
        } else {
            WindowAnswer::NotActive
        })
    }
    fn window_exists(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        if title.is_empty() {
            return Ok(WindowAnswer::Unknown(
                "the title is empty: the runtime asks the desktop by the title of the window \
                 that the script found last, and that window has no title."
                    .to_string(),
            ));
        }
        let display = self.connection()?;
        let (titles, active) = self.the_top_level_windows()?;
        let mut found = false;
        let mut is_active = false;
        for window in titles {
            let Some(name) = ffi::fetch_name(display, window) else {
                continue;
            };
            if title_matches(&name, title, mode)? {
                found = true;
                if window == active {
                    is_active = true;
                    break;
                }
            }
        }
        if !found {
            Ok(WindowAnswer::Absent)
        } else if is_active {
            Ok(WindowAnswer::Active)
        } else {
            Ok(WindowAnswer::NotActive)
        }
    }
    /// The style of a window, or its extended style.
    ///
    /// WHY the bits of Windows: the v2 writes and reads the bits of
    /// Windows, and the tree maps the attributes of the X11 over them.
    /// The table of the mapping is in the documentation of
    /// [`style_bits`].
    fn window_style(&mut self, title: &str, extended: bool) -> Result<i64, String> {
        let facts = self.the_facts_of_the_window(title)?;
        Ok(style_bits(&facts, extended))
    }
    /// The colour that the window lets through.
    ///
    /// WHY the empty text: the X11 does not have the colour key of a
    /// window of Windows -- the transparency of a window of the X11 is
    /// the alpha of the `_NET_WM_WINDOW_OPACITY`, and it reaches the
    /// whole window. The answer is the same one that the v2 gives for a
    /// window that is not "layered".
    fn window_trans_color(&mut self, title: &str) -> Result<String, String> {
        let facts = self.the_facts_of_the_window(title)?;
        Ok(trans_colour(&facts))
    }
    /// The style of a control of a window, or its extended style.
    ///
    /// WHY the control is looked for by the number or by the class: the
    /// X11 does not have the named control of a window -- a control is a
    /// window of its own, inside the window -- and the v2 takes the name
    /// of a control, its number or its class.
    fn control_style(&mut self, control: &str, title: &str, extended: bool) -> Result<i64, String> {
        let facts = self.the_facts_of_the_control(control, title)?;
        Ok(style_bits(&facts, extended))
    }
    /// The window of the script: the X11 does not have one.
    ///
    /// WHY the refusal: the window of the script is the hidden window
    /// that has the messages of the session, and the X11 does not have a
    /// window like that. The tree only makes one window for the
    /// clipboard of the session, and it is not the window of the
    /// script.
    fn script_window(&mut self) -> Result<i64, String> {
        let display = self.connection()?;
        let window = self.the_clipboard_window(display)?;
        Ok(window as i64)
    }
    fn always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        // The `_NET_WM_STATE_ABOVE` the walk already reads.
        let facts = self.the_facts_of_the_windows()?;
        Ok(facts
            .iter()
            .find(|fact| fact.id as i64 == window.id)
            .map(|fact| fact.above))
    }
    fn window_exe(&mut self, id: i64) -> String {
        // The `_NET_WM_PID` of the window, then the executable of that
        // process out of /proc: the name of the file, without the folder.
        let Ok(facts) = self.the_facts_of_the_windows() else {
            return String::new();
        };
        let Some(fact) = facts.iter().find(|fact| fact.id as i64 == id) else {
            return String::new();
        };
        if fact.pid <= 0 {
            return String::new();
        }
        std::fs::read_link(format!("/proc/{}/exe", fact.pid))
            .ok()
            .and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .unwrap_or_default()
    }
    fn window_focused_control(&mut self, window_hwnd: u64) -> Result<Option<String>, String> {
        self.lab.window_focused_control(window_hwnd)
    }
    fn the_window_under_the_pointer(&mut self, mode: i64) -> Result<(i64, i64), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let mut root_ret: c_ulong = 0;
        let mut child_ret: c_ulong = 0;
        let mut rx: c_int = 0;
        let mut ry: c_int = 0;
        let mut wx: c_int = 0;
        let mut wy: c_int = 0;
        let mut mask: c_uint = 0;
        let ok = ffi::XQueryPointer(
            display,
            root,
            &mut root_ret,
            &mut child_ret,
            &mut rx,
            &mut ry,
            &mut wx,
            &mut wy,
            &mut mask,
        );
        if ok == 0 || child_ret == 0 {
            return Ok((0, 0));
        }
        let mut sub_ret: c_ulong = 0;
        if (mode & 2) != 0 {
            let mut r2: c_ulong = 0;
            let mut c2: c_ulong = 0;
            let _ = ffi::XQueryPointer(
                display,
                child_ret,
                &mut r2,
                &mut c2,
                &mut rx,
                &mut ry,
                &mut wx,
                &mut wy,
                &mut mask,
            );
            sub_ret = c2;
        }
        Ok((child_ret as i64, sub_ret as i64))
    }
    fn window_by_id(&mut self, id: i64) -> Option<ahk::desktop::WindowInfo> {
        if id <= 0 {
            return None;
        }
        if let Ok(windows) = self.the_windows_of_the_session()
            && let Some(found) = windows.into_iter().find(|window| window.id == id) {
                return Some(found);
            }
        let display = self.connection().ok()?;
        let root = ffi::XDefaultRootWindow(display);
        let window = id as c_ulong;
        // Confirm the XID is a live window before inspecting its properties.
        ffi::window_attributes(display, window)?;
        let atoms = TheAtoms::of(display);
        let active = ffi::active_window(display, root).unwrap_or(0);
        Some(Self::the_window_of_the_listing(display, &atoms, window, active))
    }
    fn window_parent(&mut self, id: i64) -> Result<Option<i64>, String> {
        if id <= 0 {
            return Ok(None);
        }
        let display = self.connection()?;
        Ok(ffi::the_parent_of(display, id as c_ulong).map(|parent| parent as i64))
    }
    fn window_transparent(&mut self, id: &str) -> Result<Option<i64>, String> {
        let Some(number) = the_number_of_a_control(id) else {
            return Ok(None);
        };
        let display = self.connection()?;
        let atoms = TheAtoms::of(display);
        if atoms.net_wm_window_opacity == 0 {
            return Ok(None);
        }
        let opacity = ffi::property_u32(
            display,
            the_window_id(number),
            atoms.net_wm_window_opacity,
        );
        Ok(opacity.map(opacity_to_alpha))
    }
    fn window_geometry(
        &mut self,
        title: &str,
        mode: TitleMatch,
    ) -> Result<Option<ahk::desktop::WindowGeometry>, String> {
        if title.is_empty() {
            return Ok(None);
        }
        let windows = self.the_windows_of_the_session()?;
        let mut target = None;
        for window in &windows {
            if x11_window_matches(window, title, mode, &[])? {
                target = Some(window.id);
                break;
            }
        }
        let Some(id) = target else {
            return Ok(None);
        };
        let display = self.connection()?;
        let (x, y, width, height) = Self::the_geometry_of(display, id as c_ulong);
        Ok(Some(ahk::desktop::WindowGeometry {
            x,
            y,
            width,
            height,
        }))
    }
    fn window_min_max(&mut self, title: &str, mode: TitleMatch) -> Result<Option<i64>, String> {
        if title.is_empty() {
            return Ok(None);
        }
        let windows = self.the_windows_of_the_session()?;
        let mut target = None;
        for window in &windows {
            if x11_window_matches(window, title, mode, &[])? {
                target = Some(window.id);
                break;
            }
        }
        let Some(id) = target else {
            return Ok(None);
        };
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let facts = self.the_facts_of_a_window(display, root, &atoms, id as c_ulong, root);
        Ok(Some(window_min_max_state(&facts)))
    }
    fn window_wait(
        &mut self,
        title: &str,
        mode: TitleMatch,
        what: ahk::desktop::WaitFor,
        timeout_ms: u64,
        excludes: &[String],
    ) -> Result<Option<String>, String> {
        let start = std::time::Instant::now();
        let deadline = std::time::Duration::from_millis(timeout_ms);
        loop {
            let windows = self.the_windows_of_the_session()?;
            let mut first_match: Option<i64> = None;
            let mut active_match: Option<i64> = None;
            for window in &windows {
                if x11_window_matches(window, title, mode, excludes)? {
                    if first_match.is_none() {
                        first_match = Some(window.id);
                    }
                    if window.active && active_match.is_none() {
                        active_match = Some(window.id);
                    }
                }
            }
            match what {
                ahk::desktop::WaitFor::Present => {
                    if let Some(id) = first_match {
                        return Ok(Some(id.to_string()));
                    }
                }
                ahk::desktop::WaitFor::Active => {
                    if let Some(id) = active_match {
                        return Ok(Some(id.to_string()));
                    }
                }
                ahk::desktop::WaitFor::NotActive => {
                    if active_match.is_none() {
                        return Ok(Some(String::new()));
                    }
                }
                ahk::desktop::WaitFor::Close => {
                    if first_match.is_none() {
                        return Ok(Some(String::new()));
                    }
                }
            }
            if start.elapsed() >= deadline {
                return Ok(None);
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    fn control_hwnds_of(&mut self, window: i64) -> Result<Vec<i64>, String> {
        if window <= 0 {
            return Ok(Vec::new());
        }
        let display = self.connection()?;
        let mut found = Vec::new();
        let mut level = vec![window as c_ulong];
        for _ in 0..THE_DEPTH_OF_THE_TREE {
            let mut next = Vec::new();
            for parent in level {
                for child in ffi::query_tree(display, parent) {
                    found.push(the_number_of_a_window(child) as i64);
                    if found.len() >= THE_MANY_WINDOWS {
                        return Ok(found);
                    }
                    next.push(child);
                }
            }
            if next.is_empty() {
                break;
            }
            level = next;
        }
        Ok(found)
    }
    fn control_classnn_of(&mut self, control: i64) -> Result<String, String> {
        if control <= 0 {
            return Err(format!("the handle {control} is not a control"));
        }
        let facts = self.the_facts_of_the_windows()?;
        let Some(target) = facts.iter().find(|f| f.id == control as u64) else {
            return Err(format!("no X11 control has the handle {control}"));
        };
        fn label(fact: &WindowFacts) -> &str {
            if !fact.class.is_empty() {
                fact.class.as_str()
            } else if !fact.instance.is_empty() {
                fact.instance.as_str()
            } else {
                "Window"
            }
        }
        let wanted_class = label(target);
        let mut ordinal = 0usize;
        for fact in &facts {
            if fact.parent == target.parent && label(fact).eq_ignore_ascii_case(wanted_class) {
                ordinal += 1;
                if fact.id == target.id {
                    break;
                }
            }
        }
        Ok(format!("{wanted_class}{}", ordinal.max(1)))
    }
    fn control_style_of_hwnd(&mut self, control: i64, extended: bool) -> Result<i64, String> {
        if control <= 0 {
            return Err(format!("the handle {control} is not a control"));
        }
        let facts = self.the_facts_of_the_windows()?;
        if let Some(target) = facts.iter().find(|f| f.id == control as u64) {
            return Ok(style_bits(target, extended));
        }
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atoms = TheAtoms::of(display);
        let window = control as c_ulong;
        if ffi::window_attributes(display, window).is_none() {
            return Err(format!("no X11 control has the handle {control}"));
        }
        let fact = self.the_facts_of_a_window(display, root, &atoms, window, 0);
        Ok(style_bits(&fact, extended))
    }
    fn control_get_items(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<Option<Vec<String>>, String> {
        self.lab.control_get_items(control, title)
    }
    fn control_get_choice(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<Option<String>, String> {
        self.lab.control_get_choice(control, title)
    }
    fn the_window_at(&mut self, x: i64, y: i64) -> Result<Option<i64>, String> {
        // The viewable window that contains the point; the walk goes from
        // the root down, so the last one that contains it is the topmost.
        let facts = self.the_facts_of_the_windows()?;
        let mut found = None;
        for fact in &facts {
            if fact.visible
                && x >= fact.x
                && x < fact.x + fact.width
                && y >= fact.y
                && y < fact.y + fact.height
            {
                found = Some(fact.id as i64);
            }
        }
        Ok(found)
    }
    fn window_set_transparent(&mut self, id: &str, alpha: i64) -> Result<(), String> {
        if id == "1" && self.lab.window_set_transparent(id, alpha).is_ok() {
            return Ok(());
        }
        let Some(number) = the_number_of_a_control(id) else {
            return Err("Target window not found.".to_string());
        };
        let display = self.connection()?;
        let atoms = TheAtoms::of(display);
        if atoms.net_wm_window_opacity == 0 {
            return Err("the X server has no _NET_WM_WINDOW_OPACITY atom".to_string());
        }
        let target = the_window_id(number);
        if ffi::window_attributes(display, target).is_none() {
            return Err("Target window not found.".to_string());
        }
        if alpha < 0 {
            ffi::XDeleteProperty(display, target, atoms.net_wm_window_opacity);
        } else {
            let value = alpha_to_opacity(alpha);
            ffi::XChangeProperty(
                display,
                target,
                atoms.net_wm_window_opacity,
                XA_CARDINAL,
                32,
                0,
                (&value as *const c_ulong).cast::<c_uchar>(),
                1,
            );
        }
        ffi::XFlush(display);
        Ok(())
    }
    fn window_control_pos(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        if window_hwnd == 1 && self.lab.gui_is_open() && control_hwnd > 0 {
            return self.lab.window_control_pos(window_hwnd, control_hwnd);
        }
        if control_hwnd == 0 {
            return Err("no X11 control handle was given".to_string());
        }
        let facts = self.the_facts_of_the_windows()?;
        if let (Some(ctrl), Some(win)) = (
            facts.iter().find(|f| f.id == control_hwnd),
            facts.iter().find(|f| f.id == window_hwnd),
        ) {
            return Ok((
                ctrl.x - win.x,
                ctrl.y - win.y,
                ctrl.width,
                ctrl.height,
            ));
        }
        let display = self.connection()?;
        let control = control_hwnd as c_ulong;
        if ffi::window_attributes(display, control).is_none() {
            return Err(format!("no X11 control has the handle {control_hwnd}"));
        }
        Ok(Self::the_geometry_of(display, control))
    }
    fn control_checked_hwnd(&mut self, control_hwnd: u64) -> Result<i64, String> {
        self.lab.control_checked_hwnd(control_hwnd)
    }
    fn control_choice_hwnd(&mut self, control_hwnd: u64) -> Result<(i64, String), String> {
        self.lab.control_choice_hwnd(control_hwnd)
    }
    fn control_find_string_hwnd(
        &mut self,
        control_hwnd: u64,
        needle: &str,
    ) -> Result<i64, String> {
        self.lab.control_find_string_hwnd(control_hwnd, needle)
    }
}
impl WindowsChange for X11Desktop {
    /// The windows of the X11 session are the ones of the box, whose class
    /// the tree does not name.
    fn set_the_class_of_the_windows(
        &mut self,
        main: Option<&str>,
        gui: Option<&str>,
    ) -> Result<(), String> {
        self.lab.set_the_class_of_the_windows(main, gui)
    }

    fn send_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<i64, String> {
        self.post_a_message(window, message, wparam, lparam)?;
        Ok(0)
    }
    fn post_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<(), String> {
        // Translate standard Win32 window messages to native EWMH / ICCCM / X11 actions
        // before falling back to a raw X11 ClientMessage.
        if window > 1 && window != 0xFFFF {
            let xwin = the_window_id(window as u64);
            match message {
                0x0010 => {
                    // WM_CLOSE -> _NET_CLOSE_WINDOW
                    let display = self.connection()?;
                    let root = ffi::XDefaultRootWindow(display);
                    let close = Self::the_atom(display, "_NET_CLOSE_WINDOW");
                    if close != 0 {
                        return Self::send_a_client_message(display, root, xwin, close, [0, 1, 0, 0, 0]);
                    }
                }
                0x0006 => {
                    // WM_ACTIVATE -> _NET_ACTIVE_WINDOW
                    let display = self.connection()?;
                    let root = ffi::XDefaultRootWindow(display);
                    let active = Self::the_atom(display, "_NET_ACTIVE_WINDOW");
                    if active != 0 {
                        return Self::send_a_client_message(display, root, xwin, active, [1, 0, 0, 0, 0]);
                    }
                }
                0x0112 => {
                    // WM_SYSCOMMAND
                    let display = self.connection()?;
                    let root = ffi::XDefaultRootWindow(display);
                    let atoms = TheAtoms::of(display);
                    match wparam & 0xFFF0 {
                        0xF020 => return Self::change_the_iconic_state(display, root, xwin, true),
                        0xF030 => {
                            Self::change_the_state(display, root, xwin, atoms.net_wm_state_maximized_vert, true)?;
                            return Self::change_the_state(display, root, xwin, atoms.net_wm_state_maximized_horz, true);
                        }
                        0xF120 => {
                            Self::change_the_iconic_state(display, root, xwin, false)?;
                            Self::change_the_state(display, root, xwin, atoms.net_wm_state_maximized_vert, false)?;
                            return Self::change_the_state(display, root, xwin, atoms.net_wm_state_maximized_horz, false);
                        }
                        0xF060 => {
                            let close = Self::the_atom(display, "_NET_CLOSE_WINDOW");
                            if close != 0 {
                                return Self::send_a_client_message(display, root, xwin, close, [0, 1, 0, 0, 0]);
                            }
                        }
                        _ => {}
                    }
                }
                0x0102 => {
                    // WM_CHAR
                    if let Some(ch) = char::from_u32(wparam as u32) {
                        let display = self.connection()?;
                        let root = ffi::XDefaultRootWindow(display);
                        let active = Self::the_atom(display, "_NET_ACTIVE_WINDOW");
                        if active != 0 {
                            let _ = Self::send_a_client_message(display, root, xwin, active, [1, 0, 0, 0, 0]);
                        }
                        ahk::desktop::Keyboard::type_text(self, &ch.to_string())?;
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        #[cfg(target_os = "linux")]
        if (message >= 0x0400 || message == 0x004A)
            && crate::wayland::bridge::ScriptMailbox::send_to(
                if window == 0xFFFF { None } else { Some(window as u32) },
                message,
                wparam,
                lparam,
            )
        {
            return Ok(());
        }
        self.the_client_message(window, message, wparam, lparam)?;
        Ok(())
    }
    fn watch_a_message(&mut self, _number: i64) -> Result<(), String> {
        // The events of the display are read by wait_for_event; there is
        // no per-number filter on the X server.
        Ok(())
    }
    /// The window of the script is drawn by the helper of the box, over a
    /// pipe, and the helper is a toolkit of the session: it speaks to the X
    /// server the way it speaks to the compositor, and the pipe does not know
    /// which. So the `Gui` of the v2 is the one of the box, and these are its
    /// one-liners -- not one line of Xlib is among them.
    fn gui_use(&mut self, handle: u64) -> Result<(), String> {
        self.lab.gui_use(handle)
    }
    fn gui_open(&mut self, title: &str) -> Result<u64, String> {
        self.lab.gui_open(title)
    }
    fn gui_add(&mut self, handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        self.lab.gui_add(handle, kind, text)
    }
    fn gui_add_with_options(
        &mut self,
        handle: u64,
        kind: &str,
        name: &str,
        text: &str,
        style: ahk::desktop::TheStyleOfTheV1,
        place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        self.lab
            .gui_add_with_options(handle, kind, name, text, style, place)
    }
    fn gui_combo_add(&mut self, number: u64, text: &str) -> Result<(), String> {
        self.lab.gui_combo_add(number, text)
    }
    fn gui_combo_select(
        &mut self,
        number: u64,
        wanted: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        self.lab.gui_combo_select(number, wanted, by_text)
    }
    fn gui_control_select(&mut self, number: u64, index: i64) -> Result<(), String> {
        self.lab.gui_control_select(number, index)
    }
    fn gui_combo_delete(&mut self, number: u64, index: &str) -> Result<(), String> {
        self.lab.gui_combo_delete(number, index)
    }
    fn gui_combo_dropdown(&mut self, number: u64, show: bool) -> Result<(), String> {
        self.lab.gui_combo_dropdown(number, show)
    }
    fn gui_list_add(&mut self, number: u64, cells: &[String]) -> Result<i64, String> {
        self.lab.gui_list_add(number, cells)
    }
    fn gui_list_add_with_options(
        &mut self,
        number: u64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.lab.gui_list_add_with_options(number, options, cells)
    }
    fn gui_list_insert(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.lab.gui_list_insert(number, row, options, cells)
    }
    fn gui_status_text_part(
        &mut self,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<(), String> {
        self.lab.gui_status_text_part(number, text, part, style)
    }
    fn gui_status_parts(&mut self, number: u64, widths: &[i32]) -> Result<i64, String> {
        self.lab.gui_status_parts(number, widths)
    }
    fn gui_status_icon(
        &mut self,
        number: u64,
        filename: &str,
        icon_number: i64,
        part: i64,
    ) -> Result<i64, String> {
        self.lab.gui_status_icon(number, filename, icon_number, part)
    }
    fn gui_list_modify(&mut self, number: u64, row: i64, cells: &[String]) -> Result<i64, String> {
        self.lab.gui_list_modify(number, row, cells)
    }
    fn gui_list_modify_with_options(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.lab
            .gui_list_modify_with_options(number, row, options, cells)
    }
    fn gui_tree_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        self.lab.gui_tree_add(number, text, parent, options)
    }
    fn gui_tree_modify(&mut self, number: u64, item: i64, options: &str) -> Result<i64, String> {
        self.lab.gui_tree_modify(number, item, options)
    }
    fn gui_tree_modify_text(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<i64, String> {
        self.lab.gui_tree_modify_text(number, item, options, text)
    }
    fn gui_tree_delete(&mut self, number: u64, item: i64) -> Result<i64, String> {
        self.lab.gui_tree_delete(number, item)
    }
    fn gui_second_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        self.lab.gui_second_value(number, setting)
    }
    fn gui_menu_bar(&mut self, json: &str) -> Result<(), String> {
        self.lab.gui_menu_bar(json)
    }
    fn gui_show(&mut self, handle: u64) -> Result<(), String> {
        self.lab.gui_show(handle)
    }
    fn gui_window_is_shown(
        &mut self,
        handle: u64,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        hide: bool,
        mode: &str,
        centered: (bool, bool),
    ) -> Result<(), String> {
        self.lab
            .gui_window_is_shown(handle, x, y, width, height, hide, mode, centered)
    }
    fn gui_font(&mut self, handle: u64, options: &str, name: &str) -> Result<(), String> {
        self.lab.gui_font(handle, options, name)
    }
    fn gui_control_font(
        &mut self,
        handle: u64,
        number: u64,
        options: &str,
        name: &str,
    ) -> Result<(), String> {
        self.lab.gui_control_font(handle, number, options, name)
    }
    fn gui_back_color(&mut self, handle: u64, color: &str) -> Result<(), String> {
        self.lab.gui_back_color(handle, color)
    }
    fn dbg_gui_snapshot(&mut self) -> Vec<ahk::desktop::DebugGuiWindowInfo> {
        self.lab.dbg_gui_snapshot()
    }
    fn dbg_gui_set_visible(&mut self, hwnd: Option<u64>, show: bool) -> Vec<u64> {
        self.lab.dbg_gui_set_visible(hwnd, show)
    }
    fn gui_destroy(&mut self, handle: u64) -> Result<(), String> {
        self.lab.gui_destroy(handle)
    }
    fn gui_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        self.lab.gui_value(number, setting)
    }
    fn gui_flag(&mut self, number: u64, name: &str, setting: Option<bool>) -> Result<i64, String> {
        self.lab.gui_flag(number, name, setting)
    }
    fn gui_control_state(&mut self, classnn: &str, what: &str, on: bool) -> Result<(), String> {
        self.lab.gui_control_state(classnn, what, on)
    }
    fn gui_visibility(&mut self, classnn: &str, on: bool) -> Result<(), String> {
        self.lab.gui_visibility(classnn, on)
    }
    fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
        self.lab.gui_option(name, on)
    }
    fn gui_hide(&mut self) -> Result<(), String> {
        self.lab.gui_hide()
    }
    fn gui_focus(&mut self, number: u64) -> Result<(), String> {
        self.lab.gui_focus(number)
    }
    fn gui_size(&mut self, number: u64, width: i64, height: i64) -> Result<(), String> {
        self.lab.gui_size(number, width, height)
    }
    fn gui_title(&mut self, handle: u64, setting: Option<&str>) -> Result<String, String> {
        self.lab.gui_title(handle, setting)
    }
    fn gui_place(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
    ) -> Result<(), String> {
        self.lab.gui_place(x, y, width, height)
    }
    fn v1_gui_open(&mut self, name: &str, title: &str) -> Result<String, String> {
        self.lab.v1_gui_open(name, title)
    }
    fn v1_gui_add(
        &mut self,
        window: &str,
        kind: &str,
        variable: &str,
        text: &str,
        style: ahk::desktop::TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        self.lab.v1_gui_add(window, kind, variable, text, style)
    }
    fn v1_gui_place(
        &mut self,
        window: &str,
        number: u64,
        place: ahk::desktop::ThePlaceOfTheV1,
    ) -> Result<(), String> {
        self.lab.v1_gui_place(window, number, place)
    }
    fn v1_gui_window_place(
        &mut self,
        window: &str,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        centered_x: bool,
        centered_y: bool,
    ) -> Result<(), String> {
        self.lab
            .v1_gui_window_place(window, x, y, width, height, centered_x, centered_y)
    }
    fn v1_gui_value(
        &mut self,
        window: &str,
        number: u64,
        setting: Option<&str>,
    ) -> Result<String, String> {
        self.lab.v1_gui_value(window, number, setting)
    }
    fn v1_gui_flag(
        &mut self,
        window: &str,
        number: u64,
        what: &str,
        setting: Option<bool>,
    ) -> Result<i64, String> {
        self.lab.v1_gui_flag(window, number, what, setting)
    }
    fn v1_gui_visible(&mut self, window: &str, number: u64, on: bool) -> Result<(), String> {
        self.lab.v1_gui_visible(window, number, on)
    }
    fn v1_gui_focus(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.lab.v1_gui_focus(window, number)
    }
    fn v1_gui_show(&mut self, window: &str, title: &str) -> Result<(), String> {
        self.lab.v1_gui_show(window, title)
    }
    fn v1_gui_show_without_activating(&mut self, window: &str, title: &str) -> Result<(), String> {
        self.lab.v1_gui_show_without_activating(window, title)
    }
    fn v1_gui_auto_size(&mut self, window: &str) -> Result<(), String> {
        self.lab.v1_gui_auto_size(window)
    }
    fn v1_gui_hide(&mut self, window: &str) -> Result<(), String> {
        self.lab.v1_gui_hide(window)
    }
    fn v1_gui_destroy(&mut self, window: &str) -> Result<(), String> {
        self.lab.v1_gui_destroy(window)
    }
    fn v1_gui_title(&mut self, window: &str, setting: Option<&str>) -> Result<String, String> {
        self.lab.v1_gui_title(window, setting)
    }
    fn v1_gui_option(
        &mut self,
        window: &str,
        name: &str,
        value: Option<&str>,
        on: bool,
    ) -> Result<(), String> {
        self.lab.v1_gui_option(window, name, value, on)
    }
    fn v1_gui_style(
        &mut self,
        window: &str,
        extended: bool,
        style: u32,
        on: bool,
    ) -> Result<(), String> {
        self.lab.v1_gui_style(window, extended, style, on)
    }
    fn v1_gui_owner(
        &mut self,
        window: &str,
        owner: Option<&str>,
        parent: bool,
    ) -> Result<(), String> {
        self.lab.v1_gui_owner(window, owner, parent)
    }
    fn v1_gui_choose(
        &mut self,
        window: &str,
        number: u64,
        value: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        self.lab.v1_gui_choose(window, number, value, by_text)
    }
    fn v1_gui_tab(&mut self, window: &str, tab: i64) -> Result<(), String> {
        self.lab.v1_gui_tab(window, tab)
    }
    fn v1_gui_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        self.lab.v1_gui_color(window, color)
    }
    fn v1_gui_control_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        self.lab.v1_gui_control_color(window, color)
    }
    fn v1_gui_margin(&mut self, window: &str, x: i64, y: i64) -> Result<(), String> {
        self.lab.v1_gui_margin(window, x, y)
    }
    fn v1_gui_font(&mut self, window: &str, options: &str, name: &str) -> Result<(), String> {
        self.lab.v1_gui_font(window, options, name)
    }
    fn v1_gui_control_font(&mut self, window: &str, number: u64) -> Result<(), String> {
        self.lab.v1_gui_control_font(window, number)
    }
    fn v1_gui_menu_bar(
        &mut self,
        window: &str,
        name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        self.lab.v1_gui_menu_bar(window, name, json, menu)
    }
    fn v1_gui_menu_bar_is_updated(
        &mut self,
        name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        self.lab.v1_gui_menu_bar_is_updated(name, json, menu)
    }
    fn v1_gui_use_window(&mut self, window: &str) -> Result<(), String> {
        self.lab.v1_gui_use_window(window)
    }
    fn v1_lv_add(&mut self, number: u64, options: &str, cells: &[String]) -> Result<i64, String> {
        self.lab.v1_lv_add(number, options, cells)
    }
    fn v1_lv_insert(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        self.lab.v1_lv_insert(number, row, options, cells)
    }
    fn v1_lv_insertcol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: &str,
    ) -> Result<i64, String> {
        self.lab.v1_lv_insertcol(number, col, options, title)
    }
    fn v1_lv_deletecol(&mut self, number: u64, col: i64) -> Result<bool, String> {
        self.lab.v1_lv_deletecol(number, col)
    }
    fn v1_lv_delete(&mut self, number: u64, row: i64) -> Result<bool, String> {
        self.lab.v1_lv_delete(number, row)
    }
    fn v1_lv_modify(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<bool, String> {
        self.lab.v1_lv_modify(number, row, options, cells)
    }
    fn v1_lv_modifycol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Result<bool, String> {
        self.lab.v1_lv_modifycol(number, col, options, title)
    }
    fn v1_lv_setimagelist(&mut self, number: u64, list: i64, large: bool) -> Result<i64, String> {
        self.lab.v1_lv_setimagelist(number, list, large)
    }
    fn v1_sb_set_text(
        &mut self,
        window: &str,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<bool, String> {
        self.lab.v1_sb_set_text(window, number, text, part, style)
    }
    fn v1_sb_set_parts(
        &mut self,
        window: &str,
        number: u64,
        widths: &[i32],
    ) -> Result<i64, String> {
        self.lab.v1_sb_set_parts(window, number, widths)
    }
    fn v1_il_create(&mut self, initial: i32, grow: i32, large: bool) -> Result<i64, String> {
        self.lab.v1_il_create(initial, grow, large)
    }
    fn v1_il_add(&mut self, list: i64, source: &str, icon_number: i64) -> Result<i64, String> {
        self.lab.v1_il_add(list, source, icon_number)
    }
    fn v1_il_destroy(&mut self, list: i64) -> Result<bool, String> {
        self.lab.v1_il_destroy(list)
    }
    fn v1_tv_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        self.lab.v1_tv_add(number, text, parent, options)
    }
    fn v1_tv_delete(&mut self, number: u64, item: i64) -> Result<bool, String> {
        self.lab.v1_tv_delete(number, item)
    }
    fn v1_tv_modify(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<bool, String> {
        self.lab.v1_tv_modify(number, item, options, text)
    }
    fn menu_create(&mut self) -> Result<u64, String> {
        self.lab.menu_create()
    }
    fn menu_add(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        self.lab.menu_add(menu, name, callback)
    }
    fn menu_update(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        self.lab.menu_update(menu, name, callback)
    }
    fn menu_delete(&mut self, menu: u64, name: &str) -> Result<(), String> {
        self.lab.menu_delete(menu, name)
    }
    fn menu_delete_the_menu(&mut self, menu: u64) -> Result<(), String> {
        self.lab.menu_delete_the_menu(menu)
    }
    fn menu_delete_all(&mut self, menu: u64) -> Result<(), String> {
        self.lab.menu_delete_all(menu)
    }
    fn menu_insert(
        &mut self,
        menu: u64,
        name: &str,
        callback: &str,
        above: &str,
    ) -> Result<(), String> {
        self.lab.menu_insert(menu, name, callback, above)
    }
    fn menu_set_submenu(
        &mut self,
        menu: u64,
        item: &str,
        submenu: u64,
    ) -> Result<(), String> {
        self.lab.menu_set_submenu(menu, item, submenu)
    }
    fn menu_set_icon(
        &mut self,
        menu: u64,
        item: &str,
        icon: &str,
        number: i64,
    ) -> Result<(), String> {
        self.lab.menu_set_icon(menu, item, icon, number)
    }
    fn the_menu_of_the_tray_of_the_script(&mut self, menu: u64) -> Result<(), String> {
        self.lab.the_menu_of_the_tray_of_the_script(menu)
    }
    fn menu_show_at(&mut self, menu: u64, x: i32, y: i32) -> Result<Option<String>, String> {
        self.lab.menu_show_at(menu, x, y)
    }
    fn menu_rename(&mut self, menu: u64, name: &str, new: &str) -> Result<(), String> {
        self.lab.menu_rename(menu, name, new)
    }
    fn menu_enable(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        self.lab.menu_enable(menu, name, on)
    }
    fn menu_check(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        self.lab.menu_check(menu, name, on)
    }
    fn menu_set_default(&mut self, menu: u64, name: &str) -> Result<(), String> {
        self.lab.menu_set_default(menu, name)
    }
    fn menu_set_color(&mut self, menu: u64, color: &str, single: bool) -> Result<(), String> {
        self.lab.menu_set_color(menu, color, single)
    }
    fn menu_show(&mut self, menu: u64) -> Result<Option<String>, String> {
        self.lab.menu_show(menu)
    }
    fn menu_show_wait(&mut self, menu: u64, wait: bool) -> Result<Option<String>, String> {
        self.lab.menu_show_wait(menu, wait)
    }
    fn gui_set_cue(&mut self, handle: u64, control: &str, cue: &str) -> Result<(), String> {
        self.lab.gui_set_cue(handle, control, cue)
    }
    fn gui_on_message(
        &mut self,
        handle: u64,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        self.lab.gui_on_message(handle, message, callback, on)
    }
    fn gui_control_on_message(
        &mut self,
        control: &str,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        self.lab
            .gui_control_on_message(control, message, callback, on)
    }
    fn menu_attach(&mut self, menu: u64) -> Result<(), String> {
        self.lab.menu_attach(menu)
    }
    fn menu_release(&mut self, menu: u64) -> Result<(), String> {
        self.lab.menu_release(menu)
    }
    fn minimize_all_windows(&mut self, undo: bool) -> Result<(), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atom = Self::the_atom(display, "_NET_SHOWING_DESKTOP");
        Self::send_a_client_message(
            display,
            root,
            root,
            atom,
            [if undo { 0 } else { 1 }, 0, 0, 0, 0],
        )
    }
    /// Bring a window of the session to the front: the action of the
    /// window in the tree of the accessibility.
    fn activate_window(&mut self, window: &ahk::desktop::WindowInfo) -> Result<(), String> {
        self.lab.activate_window(window)
    }
    /// Write a text into a control of a window: the editable text of the
    /// tree of the accessibility of the session, which the tree of the box
    /// reads.
    fn control_set_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        self.lab.control_set_text(control, title, text)
    }
    /// Click a control of a window: the actions of the tree of the
    /// accessibility of the session, which the tree of the box reads.
    fn control_click(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        self.lab.control_click(control, title)
    }
    /// Put the focus on a control of a window: the component of the tree of
    /// the accessibility of the session, which the tree of the box reads.
    fn control_focus(
        &mut self,
        control: &str,
        title: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        self.lab.control_focus(control, title)
    }
    /// Type a text into a control of a window.
    ///
    /// WHY two capabilities: the focus goes on the control through the tree
    /// of the accessibility of the box, and the keys go through the keyboard
    /// of this backend -- XTEST, which honours the focus of the X server.
    fn control_send_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ahk::desktop::ControlEdit, String> {
        match self.lab.control_focus(control, title)? {
            ahk::desktop::ControlEdit::Done => {}
            other => return Ok(other),
        }
        Keyboard::type_text(self, text)?;
        Ok(ahk::desktop::ControlEdit::Done)
    }
    /// Writes the style of a window, or its extended style.
    ///
    /// The `style` is the new ABSOLUTE style: the one that computes the
    /// `+`, the `-` and the `^` over the style that was there is the
    /// runtime.
    ///
    /// What the X11 expresses is applied -- the map of the window, the
    /// `ABOVE` state, the maximized state, the opacity -- and what the
    /// X11 does not express is refused with the reason.
    fn window_set_style(&mut self, title: &str, style: i64, extended: bool) -> Result<(), String> {
        let facts = self.the_facts_of_the_window(title)?;
        let actions = plan_style_change(&facts, style, extended)?;
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        self.apply_style_actions(display, root, the_window_id(facts.id), &actions)
    }
    /// Writes the colour that the window lets through.
    ///
    /// WHY the refusal: the X11 does not have the colour key of a window
    /// of Windows. What the X11 writes is the opacity of the window, and
    /// it is the `WS_EX_LAYERED` of the extended style.
    fn window_set_trans_color(&mut self, title: &str, color: &str) -> Result<(), String> {
        if self.lab.window_set_trans_color(title, color).is_ok() {
            return Ok(());
        }
        // The window is looked for first: a window that does not exist
        // has its own refusal, and not the one of the colour key.
        let _ = self.the_facts_of_the_window(title)?;
        let _ = color;
        Err(
            "the X11 server has no colour key for a window: the transparency of a window here \
             is the alpha of _NET_WM_WINDOW_OPACITY, and it reaches the whole window -- there \
             is no colour that is not drawn. The bit WS_EX_LAYERED of the extended style is \
             the one that the X11 answers, and it is the opacity that it writes."
                .to_string(),
        )
    }
    /// Writes the style of a control of a window, or its extended
    /// style.
    fn control_set_style(
        &mut self,
        control: &str,
        title: &str,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        let facts = self.the_facts_of_the_control(control, title)?;
        let actions = plan_style_change(&facts, style, extended)?;
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        self.apply_style_actions(display, root, the_window_id(facts.id), &actions)
    }
    fn set_always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        // A `_NET_WM_STATE` client message to the root: add or remove the
        // `_NET_WM_STATE_ABOVE` state, the way the EWMH says.
        #[repr(C)]
        struct ClientMessage {
            type_: c_int,
            serial: c_ulong,
            send_event: c_int,
            display: *mut c_void,
            window: c_ulong,
            message_type: c_ulong,
            format: c_int,
            l: [c_long; 5],
        }
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let state = Self::the_atom(display, "_NET_WM_STATE");
        let above = Self::the_atom(display, "_NET_WM_STATE_ABOVE");
        if state == 0 || above == 0 {
            return Err("the window manager publishes no _NET_WM_STATE".to_string());
        }
        let mut event = ClientMessage {
            type_: 33, // ClientMessage
            serial: 0,
            send_event: 1,
            display,
            window: window.id as c_ulong,
            message_type: state,
            format: 32,
            l: [if on { 1 } else { 0 }, above as c_long, 0, 1, 0],
        };
        // SubstructureNotify | SubstructureRedirect.
        let mask: c_long = (1 << 19) | (1 << 20);
        ffi::XSendEvent(display, root, 0, mask, (&mut event as *mut ClientMessage).cast());
        ffi::XFlush(display);
        Ok(())
    }
    fn control_set_style_of_hwnd(
        &mut self,
        control: i64,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        if control <= 0 {
            return Err(format!("the handle {control} is not a control"));
        }
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let facts = self.the_facts_of_the_windows()?;
        let target = if let Some(found) = facts.iter().find(|f| f.id == control as u64) {
            found.clone()
        } else {
            let atoms = TheAtoms::of(display);
            let window = control as c_ulong;
            if ffi::window_attributes(display, window).is_none() {
                return Err(format!("no X11 control has the handle {control}"));
            }
            self.the_facts_of_a_window(display, root, &atoms, window, 0)
        };
        let actions = plan_style_change(&target, style, extended)?;
        self.apply_style_actions(display, root, the_window_id(target.id), &actions)
    }
    fn move_window(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
    ) -> Result<(), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atom = Self::the_atom(display, "_NET_MOVERESIZE_WINDOW");
        // EWMH flags: source indication = 1 (normal application) in bits 12..15,
        // plus bits 8..11 for x, y, width, height.
        let mut flags: c_long = (1 << 12) | (1 << 8) | (1 << 9);
        if width > 0 {
            flags |= 1 << 10;
        }
        if height > 0 {
            flags |= 1 << 11;
        }
        Self::send_a_client_message(
            display,
            root,
            window.id as c_ulong,
            atom,
            [
                flags,
                x as c_long,
                y as c_long,
                width.max(0) as c_long,
                height.max(0) as c_long,
            ],
        )
    }
    fn set_window_alpha(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        alpha: i64,
    ) -> Result<(), String> {
        let display = self.connection()?;
        let atoms = TheAtoms::of(display);
        if atoms.net_wm_window_opacity == 0 {
            return Err("the X server has no _NET_WM_WINDOW_OPACITY atom".to_string());
        }
        let target = window.id as c_ulong;
        if alpha < 0 {
            ffi::XDeleteProperty(display, target, atoms.net_wm_window_opacity);
        } else {
            let value = alpha_to_opacity(alpha);
            ffi::XChangeProperty(
                display,
                target,
                atoms.net_wm_window_opacity,
                XA_CARDINAL,
                32,
                0,
                (&value as *const c_ulong).cast::<c_uchar>(),
                1,
            );
        }
        ffi::XFlush(display);
        Ok(())
    }
    fn set_window_title(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        title: &str,
    ) -> Result<(), String> {
        let display = self.connection()?;
        let target = window.id as c_ulong;
        let bytes = title.as_bytes();
        let net_wm_name = Self::the_atom(display, "_NET_WM_NAME");
        let utf8_string = Self::the_atom(display, "UTF8_STRING");
        if net_wm_name != 0 && utf8_string != 0 {
            ffi::XChangeProperty(
                display,
                target,
                net_wm_name,
                utf8_string,
                8,
                0,
                bytes.as_ptr(),
                bytes.len() as c_int,
            );
        }
        let wm_name = Self::the_atom(display, "WM_NAME");
        if wm_name != 0 {
            ffi::XChangeProperty(
                display,
                target,
                wm_name,
                XA_STRING,
                8,
                0,
                bytes.as_ptr(),
                bytes.len() as c_int,
            );
        }
        ffi::XFlush(display);
        Ok(())
    }
    /// The region of a window: the shape that it lets through.
    ///
    /// The SHAPE extension of the X server carries it: a rectangle for the
    /// rectangle, and the rows of pixels that it holds for the rounded
    /// rectangle, the ellipse and the polygon.
    ///
    /// Measured on the box (pod158c, the X server of the session, Xwayland
    /// on the display `:0`): the extension is there and it is version 1.1,
    /// a rectangle given to it is read back at the same place by
    /// `XShapeQueryExtents`, and the rows of an ellipse of eighty by
    /// thirty pixels are read back as the twenty-five rectangles of that
    /// ellipse.
    ///
    /// WHY the shape is read back: a change that did not happen is never
    /// reported as a change that did, and the only witness of the region
    /// is the server itself.
    fn set_window_region(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        region: &ahk::desktop::WindowRegion,
    ) -> Result<(), String> {
        let display = self.connection()?;
        let target = window.id as c_ulong;
        if ffi::window_attributes(display, target).is_none() {
            return Err("the X server has no such window.".to_string());
        }
        // The extension has to be asked for on THIS display before any of
        // its calls: libXext keeps the major opcode of the extension per
        // display, and it is this query that fills it in.
        let mut event_base: c_int = 0;
        let mut error_base: c_int = 0;
        if ffi::XShapeQueryExtension(display, &mut event_base, &mut error_base) == 0 {
            return Err(
                "the X server of this display has no SHAPE extension: the region of a window \
                 cannot be given to it."
                    .to_string(),
            );
        }
        let (_, _, window_width, window_height) = Self::the_geometry_of(display, target);
        // The box that the shape is expected to have, in the coordinates of
        // the window.
        let mut expected = match region.kind {
            ahk::desktop::WindowRegionKind::None => None,
            _ => match the_box_of_a_region_in_the_window(region, window_width, window_height) {
                Some(box_of_the_region) => Some(box_of_the_region),
                None => {
                    return Err(
                        "the region of the window is outside of it: the X server has no shape \
                         for it."
                            .to_string(),
                    )
                }
            },
        };
        match region.kind {
            ahk::desktop::WindowRegionKind::None => {
                // The region of the window itself: the shape is taken away.
                // Measured on the box: a mask of no pixmap leaves the
                // window with no shape, and the extents are those of the
                // whole window again.
                ffi::XShapeCombineMask(display, target, SHAPE_BOUNDING, 0, 0, 0, SHAPE_SET);
            }
            ahk::desktop::WindowRegionKind::Rectangle => {
                let box_of = expected.unwrap_or(TheBox {
                    left: 0,
                    top: 0,
                    width: 0,
                    height: 0,
                });
                let mut rectangle = XRectangle {
                    x: box_of.left as c_short,
                    y: box_of.top as c_short,
                    width: box_of.width as c_ushort,
                    height: box_of.height as c_ushort,
                };
                ffi::XShapeCombineRectangles(
                    display,
                    target,
                    SHAPE_BOUNDING,
                    0,
                    0,
                    &mut rectangle,
                    1,
                    SHAPE_SET,
                    UNSORTED,
                );
            }
            _ => {
                let Some(shape) = the_shape_of_a_region(region, window_width, window_height) else {
                    return Err(
                        "the X server did not make the rows of the region of the window.".to_string(),
                    );
                };
                let mut rectangles = shape.rectangles;
                ffi::XShapeCombineRectangles(
                    display,
                    target,
                    SHAPE_BOUNDING,
                    0,
                    0,
                    rectangles.as_mut_ptr(),
                    rectangles.len() as c_int,
                    SHAPE_SET,
                    UNSORTED,
                );
                // The shape that the server will read back is the box of
                // the pixels that the rows hold.
                expected = Some(shape.held);
            }
        }
        ffi::XFlush(display);
        // The read-back: the shape that the server holds is the witness of
        // the change, and a change that did not happen is never reported
        // as a change that did.
        let Some(shape) = ffi::the_shape_of_the_server(display, target) else {
            return Err("the X server did not answer with the shape of the window.".to_string());
        };
        let Some(box_of) = expected else {
            // The region of the window itself: the shape was taken away.
            if shape.shaped {
                return Err(
                    "the X server did not take the region of the window away.".to_string(),
                );
            }
            return Ok(());
        };
        if !shape.shaped
            || shape.x != box_of.left
            || shape.y != box_of.top
            || shape.width != box_of.width
            || shape.height != box_of.height
        {
            return Err(format!(
                "the X server did not give the region to the window: it holds the shape {}",
                shape.answer()
            ));
        }
        Ok(())
    }
    /// Whether a window takes the input of the machine.
    ///
    /// The X11 has no such state of a window, and the refusal says why.
    ///
    /// Measured on the box (pod158c, the X server of the session): the
    /// record that the server keeps of a window (`XGetWindowAttributes`)
    /// has no field for an enabled or a disabled window, and the core
    /// protocol of the X server (`Xproto.h` of the box) has no request
    /// for one -- the requests that take the input away are the grabs
    /// (`XGrabPointer`, `XGrabKeyboard`), which are of the DISPLAY and
    /// belong to the client that made them, and the window that is
    /// unmapped, which is the hidden window of v2 and not a disabled one.
    fn set_window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        if window.id == 1 && self.lab.gui_is_open() {
            return self.lab.gui_option("disabled", !on);
        }
        let display = self.connection()?;
        // ICCCM WM_HINTS (atom 35): 9 CARD32 words, word 0 = flags (InputHint = 1),
        // word 1 = input (1 = accepts input, 0 = disabled).
        const XA_WM_HINTS: c_ulong = 35;
        const INPUT_HINT: c_ulong = 1;
        let mut hints: [c_ulong; 9] = [0; 9];
        hints[0] = INPUT_HINT;
        hints[1] = if on { 1 } else { 0 };
        ffi::XChangeProperty(
            display,
            window.id as c_ulong,
            XA_WM_HINTS,
            XA_WM_HINTS,
            32,
            0, // PropModeReplace
            hints.as_ptr() as *const c_uchar,
            hints.len() as c_int,
        );
        ffi::XFlush(display);
        Ok(())
    }
    fn set_window_state(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        state: &str,
    ) -> Result<bool, String> {
        self.lab.set_window_state(window, state)
    }
    fn control_choose_index(
        &mut self,
        control: &str,
        title: &str,
        index: i64,
    ) -> Result<bool, String> {
        self.lab.control_choose_index(control, title, index)
    }
    fn control_command_hwnd(
        &mut self,
        control_hwnd: u64,
        sub_command: &str,
        value: &str,
    ) -> Result<(), String> {
        self.lab
            .control_command_hwnd(control_hwnd, sub_command, value)
    }
    fn control_move_hwnd(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
        x: Option<i64>,
        y: Option<i64>,
        w: Option<i64>,
        h: Option<i64>,
    ) -> Result<(), String> {
        if window_hwnd == 1 && self.lab.gui_is_open() {
            return self
                .lab
                .control_move_hwnd(window_hwnd, control_hwnd, x, y, w, h);
        }
        if control_hwnd == 0 {
            return Err("no X11 control handle was given".to_string());
        }
        let display = self.connection()?;
        let target = control_hwnd as c_ulong;
        if ffi::window_attributes(display, target).is_none() {
            return Err(format!("no X11 control has the handle {control_hwnd}"));
        }
        let mut flags: c_long = 1 << 12;
        if x.is_some() {
            flags |= 1 << 8;
        }
        if y.is_some() {
            flags |= 1 << 9;
        }
        if w.is_some() {
            flags |= 1 << 10;
        }
        if h.is_some() {
            flags |= 1 << 11;
        }
        if flags == (1 << 12) {
            return Ok(());
        }
        let root = ffi::XDefaultRootWindow(display);
        let atom = Self::the_atom(display, "_NET_MOVERESIZE_WINDOW");
        Self::send_a_client_message(
            display,
            root,
            target,
            atom,
            [
                flags,
                x.unwrap_or(0) as c_long,
                y.unwrap_or(0) as c_long,
                w.unwrap_or(0).max(0) as c_long,
                h.unwrap_or(0).max(0) as c_long,
            ],
        )
    }
    fn control_click_pos(
        &mut self,
        window_hwnd: u64,
        x: i64,
        y: i64,
        button: &str,
        count: u32,
    ) -> Result<(), String> {
        if window_hwnd == 1 && self.lab.gui_is_open() {
            return self.lab.control_click_pos(window_hwnd, x, y, button, count);
        }
        if window_hwnd == 0 {
            return Err("no X11 window handle was given".to_string());
        }
        let display = self.connection()?;
        let target = window_hwnd as c_ulong;
        if ffi::window_attributes(display, target).is_none() {
            return Err(format!("no X11 window has the handle {window_hwnd}"));
        }
        let (wx, wy) = if let Some(fact) = self
            .the_facts_of_the_windows()?
            .into_iter()
            .find(|f| f.id == window_hwnd)
        {
            (fact.x, fact.y)
        } else {
            let (gx, gy, _, _) = Self::the_geometry_of(display, target);
            (gx, gy)
        };
        Pointer::click(self, wx + x, wy + y, button, count.max(1)).map(|_| ())
    }
    fn control_send_text_hwnd(&mut self, control_hwnd: u64, text: &str) -> Result<(), String> {
        self.lab.control_send_text_hwnd(control_hwnd, text)
    }
    fn control_post_key_hwnd(
        &mut self,
        control_hwnd: u64,
        vk: u16,
        down: bool,
        up: bool,
    ) -> Result<(), String> {
        self.lab
            .control_post_key_hwnd(control_hwnd, vk, down, up)
    }
    fn launch_window_spy(&mut self) -> Result<(), String> {
        self.lab.launch_window_spy()
    }
    fn gui_flash(&mut self, handle: u64, blink: bool) -> Result<(), String> {
        if handle > 1 {
            let display = self.connection()?;
            let root = ffi::XDefaultRootWindow(display);
            let state = Self::the_atom(display, "_NET_WM_STATE");
            let demands = Self::the_atom(display, "_NET_WM_STATE_DEMANDS_ATTENTION");
            if state != 0 && demands != 0 {
                return Self::send_a_client_message(
                    display,
                    root,
                    handle as c_ulong,
                    state,
                    [if blink { 1 } else { 0 }, demands as c_long, 0, 1, 0],
                );
            }
        }
        self.lab.gui_flash(handle, blink)
    }
    fn window_menu_select(&mut self, window_hwnd: u64, items: &[String]) -> Result<(), String> {
        self.lab.window_menu_select(window_hwnd, items)
    }
}
