//! The accessibility bus of the desktop.
//!
//! AT-SPI is a D-Bus protocol, and that is what makes it worth reading: it is
//! the one description of the windows and the controls of them that a Wayland
//! session keeps, because the compositor is on the same bus. Measured on the
//! box: `org.a11y.Bus` runs, the compositor owns
//! `org.freedesktop.a11y.Manager`, and the registry at
//! `/org/a11y/atspi/accessible/root` lists the applications of the session.
//!
//! # Why `busctl` and not a crate
//!
//! The tree declares no D-Bus dependency, and it already shells out to `grim`,
//! `zenity`, `df` and `notify-send`. `busctl` is a tool of the machine like
//! them, and `--json=short` gives an answer that a few string operations read:
//!
//! ```text
//! {"type":"a(so)","data":[[[":1.1","/org/a11y/atspi/accessible/root"], ...]]}
//! {"type":"s","data":"xdg-desktop-portal-gtk"}
//! ```
//!
//! # What the tree looks like
//!
//! Measured on the box: an application's root has windows as its children, and
//! the `Name` of a window is the **title of the window**. That is the thing
//! that makes `ControlGetText(Control, WinTitle)` possible without correlating
//! a Wayland toplevel to a bus name: the title is in the tree already.
//!
//! Not every node has the `Text` interface -- a container does not -- so the
//! walk asks for the text of a node and keeps going when it is not there.
//!
//! # The boxes of the nodes
//!
//! The tree of the accessibility publishes the place and the size of every
//! node, and that is what a session that does not publish what is under the
//! pointer can answer with. Measured on the box: the `Component` interface
//! of a node answers `GetExtents`, and the call takes the kind of the
//! coordinates -- the zero is the screen of the session:
//!
//! ```text
//! busctl --address=unix:path=/run/user/1000/at-spi/bus_0 --json=short call \
//!   :1.10 /org/gnome/Zenity/a11y/1dd0277d_... org.a11y.atspi.Component GetExtents u 0
//! {"type":"(iiii)","data":[[0,0,300,227]]}
//! ```
//!
//! A call without the kind of the coordinates is refused by the bus with
//! "Type of message, “()”, does not match expected type “(u)”".
//!
//! **The box of an X11 client is the box of the X server.** Measured on the
//! box: the `zenity` of proof is a client of the rootless Xwayland, and
//! that X server has no window manager to place it, so its box is the one
//! of the origin -- `(0, 0, 300, 227)` -- while the window is really
//! elsewhere on the screen (measured with `grim`, the frame of the dialog
//! is around `(1130, 270)`). The box of a native Wayland application is
//! the place of the window: the `Cryptomator` answers `(870, 237, 650,
//! 498)`, which is where it is on the screen.
//!
//! A node that is not on the screen has no box: measured on the box, a
//! label that is not shown answers the smallest number of the machine for
//! the place, `-2147483648`, and a box of one pixel.

use std::collections::HashMap;
use std::process::Command;
use std::sync::OnceLock;

use ahk::desktop::{ControlAnswer, ControlEdit, ControlFlag};

/// One node of the tree: the connection that holds it, and its object path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// The bus name of the application, as AT-SPI gives it: `:1.4`.
    pub bus: String,
    /// The object path of the node.
    pub path: String,
}

/// The address of the accessibility bus, or why the session has none.
pub fn address() -> Result<String, String> {
    // WHY the refusal of a Mac here and not in each caller: the bus of the
    // accessibility is a thing of a Linux session -- it is the D-Bus of the
    // AT-SPI -- and a Mac has the Accessibility of the machine, which is
    // another thing. The questions that need the bus are not carried on a
    // Mac, and the reason says so instead of the error of a tool that is
    // not there.
    #[cfg(target_os = "macos")]
    {
        Err("the accessibility bus is a thing of a Linux session: a Mac has the \
             Accessibility of the machine, and the tree does not read it for these \
             questions."
            .to_string())
    }
    // WHY the refusal of a FreeBSD here and not in each caller: the bus of
    // the accessibility is the D-Bus of the AT-SPI, and a FreeBSD has
    // neither the bus nor the `busctl` of systemd that asks it. The
    // questions that need the bus are not carried on a FreeBSD, and the
    // reason says so instead of the error of a program that is not there.
    #[cfg(target_os = "freebsd")]
    {
        Err("the accessibility bus is a thing of a Linux session: a FreeBSD has neither the \
             bus nor the `busctl` of systemd that asks it."
            .to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
    {
    let output = Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.a11y.Bus",
            "/org/a11y/bus",
            "org.a11y.Bus",
            "GetAddress",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(
            "this session has no accessibility bus, so it describes no control".to_string(),
        );
    }
    let text = String::from_utf8_lossy(&output.stdout);
    // The answer is `s "unix:path=/run/user/1000/at-spi/bus_0"`.
    text.split('"')
        .nth(1)
        .map(str::to_string)
        .ok_or_else(|| "the accessibility bus gave no address".to_string())
    }
}

/// Cached variant of [`address`] that avoids spawning `busctl` on every spy tick
/// once the session accessibility bus address has been discovered.
pub fn cached_address() -> Result<String, String> {
    static CACHED: OnceLock<String> = OnceLock::new();
    if let Some(addr) = CACHED.get() {
        return Ok(addr.clone());
    }
    let addr = address()?;
    let _ = CACHED.set(addr.clone());
    Ok(addr)
}

/// Parse a `busctl get-property` boolean output (`b true` / `b false`).
pub fn parse_a11y_bool_property(raw: &str) -> Option<bool> {
    let trimmed = raw.trim();
    if trimmed == "b true" || trimmed.ends_with(" true") || trimmed == "true" {
        Some(true)
    } else if trimmed == "b false" || trimmed.ends_with(" false") || trimmed == "false" {
        Some(false)
    } else {
        None
    }
}

/// Query whether desktop accessibility (`org.a11y.Status.IsEnabled`) is enabled.
///
/// When `false`, GTK4, Qt, Electron, and Chromium applications typically do not
/// register their widget trees on AT-SPI2 until enabled.
pub fn is_a11y_enabled() -> Option<bool> {
    #[cfg(any(target_os = "macos", target_os = "freebsd"))]
    {
        None
    }
    #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
    {
        let output = Command::new("busctl")
            .args([
                "--user",
                "get-property",
                "org.a11y.Bus",
                "/org/a11y/bus",
                "org.a11y.Status",
                "IsEnabled",
            ])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        parse_a11y_bool_property(&String::from_utf8_lossy(&output.stdout))
    }
}

/// Enable desktop accessibility (`org.a11y.Status.IsEnabled = true`) for the
/// current user session so toolkits register their widgets on AT-SPI2.
pub fn enable_a11y() -> Result<(), String> {
    #[cfg(any(target_os = "macos", target_os = "freebsd"))]
    {
        Err("AT-SPI2 accessibility bus is only available on Linux sessions".to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "freebsd")))]
    {
        let output = Command::new("busctl")
            .args([
                "--user",
                "set-property",
                "org.a11y.Bus",
                "/org/a11y/bus",
                "org.a11y.Status",
                "IsEnabled",
                "b",
                "true",
            ])
            .output()
            .map_err(|e| format!("failed to run busctl: {e}"))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if err.is_empty() {
                "busctl set-property org.a11y.Status IsEnabled failed".to_string()
            } else {
                err
            });
        }
        Ok(())
    }
}

/// The quoted strings of an answer, after its `data`.
///
/// `busctl --json=short` writes `{"type": ..., "data": ...}` and nothing else
/// that is quoted, so the strings of the data are the answer. Handles JSON
/// string escapes such as `\"` and `\\`.
fn the_strings_of(answer: &str) -> Vec<String> {
    let Some((_, data)) = answer.split_once("\"data\":") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut chars = data.chars();
    while let Some(ch) = chars.next() {
        if ch != '"' {
            continue;
        }
        let mut s = String::new();
        let mut escaped = false;
        for c in chars.by_ref() {
            if escaped {
                match c {
                    '"' => s.push('"'),
                    '\\' => s.push('\\'),
                    '/' => s.push('/'),
                    'n' => s.push('\n'),
                    'r' => s.push('\r'),
                    't' => s.push('\t'),
                    other => s.push(other),
                }
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                break;
            } else {
                s.push(c);
            }
        }
        out.push(s);
    }
    out
}

/// The children of a node.
/// Whether an AT-SPI2 object path denotes a null/absent accessible node.
///
/// Toolkits differ: GTK3/ATK frequently emits `"/org/a11y/atspi/null"` while
/// Qt/pyatspi often emits `"/org/a11y/atspi/accessible/null"`.
pub fn is_null_atspi_path(path: &str) -> bool {
    path.is_empty()
        || path == "/org/a11y/atspi/null"
        || path == "/org/a11y/atspi/accessible/null"
        || path.ends_with("/null")
}

/// The children of a node.
pub fn children(address: &str, node: &Node) -> Result<Vec<Node>, String> {
    let answer = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetChildren",
        &[],
    )?;
    let strings = the_strings_of(&answer);
    // The answer is a list of pairs, a bus and a path each.
    Ok(strings
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|pair| !pair[0].is_empty() && !is_null_atspi_path(&pair[1]))
        .map(|pair| Node {
            bus: pair[0].clone(),
            path: pair[1].clone(),
        })
        .collect())
}

/// The name of a node.
pub fn name(address: &str, node: &Node) -> String {
    let Ok(answer) = get_property(address, node, "org.a11y.atspi.Accessible", "Name") else {
        return String::new();
    };
    the_strings_of(&answer)
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// The text of a node, when the node has the interface of a text.
///
/// A container has none, and a node that has none is not a failure: the walk
/// keeps going.
pub fn text(address: &str, node: &Node) -> Option<String> {
    let answer = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Text.GetText",
        // The signature is `ii` and not `uu`: `Text.GetText` takes two *signed*
        // thirty-two bit numbers in AT-SPI, and a call with the wrong signature
        // is not the text. Measured on the box on a `Gtk.Entry`.
        &["ii", "0", "4096"],
    )
    .ok()?;
    the_strings_of(&answer).into_iter().next()
}

/// The text of a control of a window.
///
/// The window is found by its **title**, which is the `Name` of a window in the
/// tree, and the control is found by its name inside that window. The two
/// failures are told apart, because v2 tells them apart: a title that no window
/// has is not the same fact as a window that has no such control.
pub fn control_text(address: &str, title: &str, control: &str) -> Result<ControlAnswer, String> {
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    let mut the_window_is_there = false;
    for application in children(address, &root)? {
        // The window is a child of the application, and its name is its title.
        for window in children(address, &application).unwrap_or_default() {
            if !name(address, &window).contains(title) {
                continue;
            }
            the_window_is_there = true;
            if let Some((_, found)) = the_control(address, &window, control, 0) {
                return Ok(ControlAnswer::Found(found));
            }
        }
    }
    if the_window_is_there {
        Ok(ControlAnswer::NoSuchControl)
    } else {
        Ok(ControlAnswer::NoSuchWindow)
    }
}

/// The windows of the session, and the node of each of them.
///
/// The walk starts at the registry of the bus and asks each application
/// for its windows: the name of a window is the title of it.
pub fn windows(address: &str) -> Result<Vec<(String, Node)>, String> {
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    let mut found = Vec::new();
    for application in children(address, &root)? {
        for window in children(address, &application).unwrap_or_default() {
            found.push((name(address, &window), window));
        }
    }
    Ok(found)
}

/// The node of a window of the session, by its title.
///
/// The title is the name of the node of the window, and a title that no
/// window has is the absence of the node.
pub fn window(address: &str, title: &str) -> Option<Node> {
    windows(address)
        .ok()?
        .into_iter()
        .find(|(name, _)| name.contains(title))
        .map(|(_, node)| node)
}

/// The nodes under a node, the walk being bounded in both ways.
///
/// The walk is bounded in the depth and in the number of the nodes, so
/// that a tree of a program that never ends does not hold the script.
pub fn the_nodes_under(address: &str, node: &Node) -> Vec<Node> {
    const DEPTH: usize = 8;
    const NODES: usize = 200;

    fn walk(
        address: &str,
        node: &Node,
        depth: usize,
        remaining: &mut usize,
        out: &mut Vec<Node>,
    ) {
        if depth > DEPTH || *remaining == 0 {
            return;
        }
        let children = children(address, node).unwrap_or_default();
        for child in children {
            if *remaining == 0 {
                break;
            }
            *remaining -= 1;
            out.push(child.clone());
            walk(address, &child, depth + 1, remaining, out);
        }
    }

    let mut out = Vec::new();
    let mut remaining = NODES;
    walk(address, node, 0, &mut remaining, &mut out);
    out
}

/// The role of a node: the kind of it, in the words of the session.
///
/// The role of a control is what the class of it is on a machine of
/// Windows: a "push button" is a button and an "entry" is a field of text.
pub fn role_name(address: &str, node: &Node) -> String {
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetRoleName",
        &[],
    ) else {
        return String::new();
    };
    the_strings_of(&answer)
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// Bring a window of the session to the front.
///
/// The action of a window is the one that the session publishes, and
/// "activate" is the one that gives it the focus.
pub fn activate(address: &str, title: &str) -> Result<(), String> {
    let node = window(address, title)
        .ok_or_else(|| format!("there is no window of this session named {title:?}"))?;
    let answer = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Action.GetActions",
        &[],
    )
    .map_err(|reason| format!("the window of this session offers no action: {reason}"))?;
    let actions = the_actions_of(&answer);
    if actions.is_empty() {
        return Err("the window of this session offers no action to do.".to_string());
    }
    let index = actions
        .iter()
        .position(|name| name.eq_ignore_ascii_case("activate"))
        .unwrap_or(0);
    call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Action.DoAction",
        &["i", &index.to_string()],
    )
    .map_err(|reason| format!("the window of this session refused the action: {reason}"))?;
    Ok(())
}

/// The roles of the accessibility that are containers of a window, and not
/// controls of it.
///
/// Measured on the box: the dialog of the keyring holds a filler that holds
/// the label and the button, and the `zenity` of proof holds nodes of the
/// role "generic" -- which are not in this table, and are controls of the
/// window.
pub const CONTAINERS: [&str; 6] = [
    "filler",
    "panel",
    "application",
    "window",
    "frame",
    "dialog",
];

/// The box of a node on the screen: the place of it and its size.
///
/// The extents are published by the `Component` interface of the node, and
/// the call takes the kind of the coordinates: the zero is the screen of
/// the session. Measured on the box, the answer of the call is four
/// numbers, and a call without the kind is refused by the bus with "Type
/// of message, “()”, does not match expected type “(u)”".
///
/// A node that is not on the screen has no box: measured on the box, a
/// label that is not shown answers the smallest number of the machine for
/// the place, `-2147483648`, and a box of one pixel.
pub fn extents(address: &str, node: &Node) -> Option<(i64, i64, i64, i64)> {
    extents_with_coord_type(address, node, 0)
}

/// Query a node's extents in `coord_type` (`0` = `ATSPI_COORD_TYPE_SCREEN`,
/// `1` = `ATSPI_COORD_TYPE_WINDOW`).
pub fn extents_with_coord_type(
    address: &str,
    node: &Node,
    coord_type: u32,
) -> Option<(i64, i64, i64, i64)> {
    let ct = coord_type.to_string();
    let answer = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Component.GetExtents",
        &["u", &ct],
    )
    .ok()?;
    let numbers = the_signed_numbers_of(&answer);
    if numbers.len() < 4 {
        return None;
    }
    let (x, y, width, height) = (numbers[0], numbers[1], numbers[2], numbers[3]);
    if x <= i32::MIN as i64 && y <= i32::MIN as i64 {
        return None;
    }
    if width <= 0 || height <= 0 {
        return None;
    }
    Some((x, y, width, height))
}

/// The window of the session whose box holds the point, and the title of it.
///
/// The bus publishes the box of every window of the session, and that is
/// what a session whose compositor does not publish what is under the
/// pointer can answer with.
///
/// The boxes of the windows of a session overlap, and the box that holds
/// the point and is the smallest of them is the one of the window that is
/// under the pointer: measured on the box, the point `(100, 100)` is in the
/// box of the `zenity` of proof -- `(0, 0, 300, 227)` -- and in the box of
/// the dialog of the keyring -- `(0, 0, 625, 234)` -- and the `zenity` is
/// the one that is under it.
///
/// The answer is `None` when no window of the session has the point: that
/// is an answer, and not a failure.
pub fn the_window_at(address: &str, x: i64, y: i64) -> Result<Option<(String, Node)>, String> {
    the_window_at_ignoring(address, x, y, &[])
}

/// Same as [`the_window_at`], skipping windows whose AT-SPI2 bus PID is in `ignore_pids`.
pub fn the_window_at_ignoring(
    address: &str,
    x: i64,
    y: i64,
    ignore_pids: &[u32],
) -> Result<Option<(String, Node)>, String> {
    let mut found: Option<(i64, String, Node)> = None;
    let mut pid_cache: HashMap<String, Option<u32>> = HashMap::new();
    for (title, window) in windows(address)? {
        if !ignore_pids.is_empty() {
            let pid = *pid_cache
                .entry(window.bus.clone())
                .or_insert_with(|| pid_of_bus(address, &window.bus));
            if let Some(pid) = pid
                && ignore_pids.contains(&pid)
            {
                continue;
            }
        }
        let Some((left, top, width, height)) = extents(address, &window) else {
            continue;
        };
        if width <= 0 || height <= 0 || x < left || x >= left + width || y < top || y >= top + height
        {
            continue;
        }
        let area = width.saturating_mul(height);
        let smaller = found
            .as_ref()
            .map(|(other, _, _)| area < *other)
            .unwrap_or(true);
        if smaller {
            found = Some((area, title, window));
        }
    }
    Ok(found.map(|(_, title, window)| (title, window)))
}

/// Find the best-matching AT-SPI2 window node by compositor title and/or PID,
/// skipping applications whose bus PID is in `ignore_pids`.
///
/// Essential on Wayland where native clients report window-relative `(0, 0)`
/// extents and therefore cannot be located by global screen `(x, y)` alone.
pub fn find_window_node(
    address: &str,
    title: &str,
    pid: Option<u32>,
    ignore_pids: &[u32],
) -> Option<Node> {
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    let apps = children(address, &root).ok()?;
    let target_title = title.trim();
    let mut pid_cache: HashMap<String, Option<u32>> = HashMap::new();
    let mut best: Option<(u32, Node)> = None;

    for app in apps {
        let app_pid = *pid_cache
            .entry(app.bus.clone())
            .or_insert_with(|| pid_of_bus(address, &app.bus));
        if !ignore_pids.is_empty()
            && let Some(p) = app_pid
            && ignore_pids.contains(&p)
        {
            continue;
        }
        let pid_matches = pid.is_some() && app_pid == pid;
        for win in children(address, &app).unwrap_or_default() {
            if is_null_atspi_path(&win.path) {
                continue;
            }
            let win_name = name(address, &win);
            let win_trim = win_name.trim();
            let exact_title = !target_title.is_empty() && win_trim == target_title;
            let partial_title = !target_title.is_empty()
                && !win_trim.is_empty()
                && (win_trim.contains(target_title) || target_title.contains(win_trim));

            let score = if pid_matches && exact_title {
                100
            } else if pid_matches && partial_title {
                85
            } else if exact_title {
                70
            } else if pid_matches {
                50
            } else if partial_title {
                35
            } else {
                0
            };
            if score == 0 {
                continue;
            }
            if score == 100 {
                return Some(win);
            }
            if best.as_ref().is_none_or(|(best_score, _)| score > *best_score) {
                best = Some((score, win));
            }
        }
    }
    best.map(|(_, node)| node)
}

/// The controls of a window of the session, and the parent of each of them.
///
/// The walk is bounded in the depth and in the number of the nodes, so that
/// a tree of a program that never ends does not hold the script. The
/// containers of a window are not controls of it: the tree of the
/// accessibility calls them fillers and panels.
pub fn the_controls_under(address: &str, window: &Node) -> Vec<(Node, Node)> {
    const DEPTH: usize = 8;
    const NODES: usize = 200;

    fn walk(
        address: &str,
        node: &Node,
        depth: usize,
        remaining: &mut usize,
        out: &mut Vec<(Node, Node)>,
    ) {
        if depth > DEPTH || *remaining == 0 {
            return;
        }
        let children = children(address, node).unwrap_or_default();
        for child in children {
            if *remaining == 0 {
                break;
            }
            *remaining -= 1;
            let role = role_name(address, &child);
            if !role.is_empty() && !CONTAINERS.contains(&role.as_str()) {
                out.push((node.clone(), child.clone()));
            }
            walk(address, &child, depth + 1, remaining, out);
        }
    }

    let mut out = Vec::new();
    let mut remaining = NODES;
    walk(address, window, 0, &mut remaining, &mut out);
    out
}

/// The class of Windows that a role of the accessibility is.
///
/// The role of a control is what says the class of it: a "push button" is
/// a `Button` and an "entry" is an `Edit`. The names of the classes are
/// the ones of the table of the GUI of the v1 (`control_class_for_kind` of
/// `v1_gui.rs`), so that the two backends name the same control with the
/// same class.
///
/// Measured on the box: the roles of the tree are "button", "check box",
/// "label", "password text", "progress bar", "image", "icon", "separator",
/// and the containers "dialog", "panel", "filler", "frame", "application".
///
/// A role that has no class of Windows has none: the answer is then the
/// role itself, because the class of a control on a machine of Linux is
/// its role.
pub fn class_for_role(role: &str) -> Option<&'static str> {
    Some(match role.trim().to_ascii_lowercase().as_str() {
        "push button" | "button" | "toggle button" | "check box" | "radio button" => "Button",
        "entry" | "password text" | "text" => "Edit",
        "label" | "image" => "Static",
        "list box" => "ListBox",
        "combo box" => "ComboBox",
        "table" => "SysListView32",
        "tree table" => "SysTreeView32",
        "slider" => "msctls_trackbar32",
        "spin button" => "msctls_updown32",
        "progress bar" => "msctls_progress32",
        "page tab" => "SysTabControl32",
        "status bar" => "msctls_statusbar32",
        "link" => "SysLink",
        _ => return None,
    })
}

/// The class of a control of the session.
///
/// The class of a control on a machine of Windows is the class name of it,
/// and the role of the accessibility is what says which one it is. A role
/// that has no class of Windows is named by the role itself.
pub fn class_of(address: &str, node: &Node) -> String {
    let role = role_name(address, node);
    class_for_role(&role).unwrap_or(&role).to_string()
}

/// The number of a control among the controls of the same class of its
/// parent.
///
/// The number of each class is the number of the control of it, the way the
/// v1 numbers them: the first button is `Button1` and the second is
/// `Button2`.
pub fn the_number_of_the_class(address: &str, parent: &Node, node: &Node, class: &str) -> usize {
    let mut number = 0;
    for child in children(address, parent).unwrap_or_default() {
        if class_of(address, &child) == class {
            number += 1;
            if child == *node {
                break;
            }
        }
    }
    number.max(1)
}

/// The numbers of an answer, with the sign of them.
///
/// The extents of a node that is not on the screen are negative, and the
/// sign of a number is part of the answer.
fn the_signed_numbers_of(answer: &str) -> Vec<i64> {
    let Some((_, data)) = answer.split_once("\"data\":") else {
        return Vec::new();
    };
    let mut numbers = Vec::new();
    let mut current = String::new();
    let mut negative = false;
    for letter in data.chars() {
        if letter == '-' {
            negative = true;
            continue;
        }
        if letter.is_ascii_digit() {
            current.push(letter);
        } else if !current.is_empty() {
            let value = current.parse::<i64>().unwrap_or(0);
            numbers.push(if negative { -value } else { value });
            current.clear();
            negative = false;
        }
    }
    if !current.is_empty() {
        let value = current.parse::<i64>().unwrap_or(0);
        numbers.push(if negative { -value } else { value });
    }
    numbers
}

/// The text of the first node under one that has this name.
///
/// The walk is bounded in both ways -- the depth and the number of nodes -- so
/// that a tree of a program that never ends does not hold the script.
fn the_control(address: &str, node: &Node, control: &str, depth: usize) -> Option<(Node, String)> {
    fn walk(
        address: &str,
        node: &Node,
        control: &str,
        depth: usize,
        remaining: &mut usize,
    ) -> Option<(Node, String)> {
        const DEPTH: usize = 8;
        if depth > DEPTH || *remaining == 0 {
            return None;
        }
        let children = children(address, node).unwrap_or_default();
        for child in &children {
            if *remaining == 0 {
                break;
            }
            *remaining -= 1;
            // A control is named by its name, and a label of a dialog has none: its
            // text is the only name it has. Measured on the box, the
            // label of a `zenity` dialog answers an empty `Name` and the text of
            // the dialog through `Text`.
            let named = name(address, child);
            if named.contains(control) {
                // Measured on the box with a GTK3 window: a `label` is
                // named with its text, and it has **no** `Text` interface --
                // `Text.GetText` on one answers `impl_GetText: assertion
                // 'ATK_IS_TEXT (user_data)' failed`. So the name of a control that
                // has no text is the text of it.
                let text = text(address, child).unwrap_or(named);
                return Some((child.clone(), text));
            }
            if let Some(held) = text(address, child)
                && held.contains(control)
            {
                return Some((child.clone(), held));
            }
            if let Some(found) = walk(address, child, control, depth + 1, remaining) {
                return Some(found);
            }
        }
        None
    }

    const NODES: usize = 200;
    let mut remaining = NODES;
    let _ = depth;
    walk(address, node, control, 0, &mut remaining)
}

/// Whether a named control of a window has one bit of its accessibility state.
///
/// The bit is one of the `ATSPI_STATE_*` of the machine: read from
/// `/usr/include/at-spi-2.0/atspi/atspi-constants.h` on the box,
/// where the enum starts at `ATSPI_STATE_INVALID = 0`, so `ATSPI_STATE_ENABLED`
/// is **8** and `ATSPI_STATE_VISIBLE` is **30**. Measured on the box with a GTK3
/// window: the label `hello control` answers `0x43020100`, which has the 8 and
/// the 30 in it.
pub fn control_flag(
    address: &str,
    title: &str,
    control: &str,
    bit: u32,
) -> Result<ControlFlag, String> {
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    let mut the_window_is_there = false;
    for application in children(address, &root)? {
        for window in children(address, &application).unwrap_or_default() {
            if !name(address, &window).contains(title) {
                continue;
            }
            the_window_is_there = true;
            if let Some((node, _)) = the_control(address, &window, control, 0) {
                return Ok(if state_has(address, &node, bit) {
                    ControlFlag::Yes
                } else {
                    ControlFlag::No
                });
            }
        }
    }
    if the_window_is_there {
        Ok(ControlFlag::NoSuchControl)
    } else {
        Ok(ControlFlag::NoSuchWindow)
    }
}

/// Whether one bit of the state of a node is set.
///
/// `GetState` answers an array of numbers, one for every thirty-two bits, and
/// the bit asked for lives in the one that holds it.
fn state_has(address: &str, node: &Node, bit: u32) -> bool {
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetState",
        &[],
    ) else {
        return false;
    };
    let words = the_numbers_of(&answer);
    words
        .get((bit / 32) as usize)
        .map(|word| (word >> (bit % 32)) & 1 == 1)
        .unwrap_or(false)
}

/// The numbers of an answer, after its `data`.
fn the_numbers_of(answer: &str) -> Vec<u64> {
    let Some((_, data)) = answer.split_once("\"data\":") else {
        return Vec::new();
    };
    let mut numbers = Vec::new();
    let mut current = String::new();
    for letter in data.chars() {
        if letter.is_ascii_digit() {
            current.push(letter);
        } else if !current.is_empty() {
            numbers.extend(current.parse::<u64>().ok());
            current.clear();
        }
    }
    if !current.is_empty() {
        numbers.extend(current.parse::<u64>().ok());
    }
    numbers
}

/// Write a text into a named control of a window.
///
/// The interface is `org.a11y.atspi.EditableText`: it is on a control that takes
/// a text and not on a label, and a control that has none is told apart from a
/// control that is not there.
pub fn control_set_text(
    address: &str,
    title: &str,
    control: &str,
    text: &str,
) -> Result<ControlEdit, String> {
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    let mut the_window_is_there = false;
    for application in children(address, &root)? {
        for window in children(address, &application).unwrap_or_default() {
            if !name(address, &window).contains(title) {
                continue;
            }
            the_window_is_there = true;
            if let Some((node, _)) = the_control(address, &window, control, 0) {
                call(
                    address,
                    &node.bus,
                    &node.path,
                    "org.a11y.atspi.EditableText.SetTextContents",
                    &["s", text],
                )
                .map_err(|reason| {
                    format!("the control of this window does not take a text: {reason}")
                })?;
                return Ok(ControlEdit::Done);
            }
        }
    }
    if the_window_is_there {
        Ok(ControlEdit::NoSuchControl)
    } else {
        Ok(ControlEdit::NoSuchWindow)
    }
}

/// The names of the actions of an answer to `Action.GetActions`.
///
/// The answer is a list of triples -- the name, the description and the key
/// binding -- so the name of the action at the index `i` is the string `3 * i`.
fn the_actions_of(answer: &str) -> Vec<String> {
    the_strings_of(answer).into_iter().step_by(3).collect()
}

/// Click a named control of a window.
///
/// The click is an **action** of the accessibility layer: measured on the box with a GTK3 window, a `button` publishes the action `Click` at the
/// index zero, and the entry publishes `Activate`. A control that offers no
/// action is told apart from a control that is not there.
pub fn control_click(address: &str, title: &str, control: &str) -> Result<ControlEdit, String> {
    let node = match find_control(address, title, control)? {
        Found::Node(node) => node,
        Found::NoSuchWindow => return Ok(ControlEdit::NoSuchWindow),
        Found::NoSuchControl => return Ok(ControlEdit::NoSuchControl),
    };
    let answer = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Action.GetActions",
        &[],
    )
    .map_err(|reason| format!("the control of this window offers no action: {reason}"))?;
    let actions = the_actions_of(&answer);
    let index = actions
        .iter()
        .position(|name| {
            name.eq_ignore_ascii_case("click") || name.eq_ignore_ascii_case("activate")
        })
        .unwrap_or(0);
    if actions.is_empty() {
        return Err("the control of this window offers no action to do.".to_string());
    }
    call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Action.DoAction",
        &["i", &index.to_string()],
    )
    .map_err(|reason| format!("the control of this window refused the action: {reason}"))?;
    Ok(ControlEdit::Done)
}

/// Put the focus on a named control of a window.
pub fn control_focus(address: &str, title: &str, control: &str) -> Result<ControlEdit, String> {
    let node = match find_control(address, title, control)? {
        Found::Node(node) => node,
        Found::NoSuchWindow => return Ok(ControlEdit::NoSuchWindow),
        Found::NoSuchControl => return Ok(ControlEdit::NoSuchControl),
    };
    call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Component.GrabFocus",
        &[],
    )
    .map_err(|reason| format!("the control of this window takes no focus: {reason}"))?;
    Ok(ControlEdit::Done)
}

/// Read the text of a named control via AT-SPI2 (`Text.GetText` or `Accessible.Name`).
#[allow(dead_code)]
pub fn control_get_text(address: &str, title: &str, control: &str) -> Result<Option<String>, String> {
    let node = match find_control(address, title, control)? {
        Found::Node(node) => node,
        Found::NoSuchWindow | Found::NoSuchControl => return Ok(None),
    };
    if let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Text.GetText",
        &["ii", "0", "-1"],
    )
        && let Some(text) = the_strings_of(&answer).into_iter().next() {
            return Ok(Some(text));
        }
    Ok(Some(name(address, &node)))
}

/// Select a 0-based child item of a list/combo/tab control via `Selection.SelectChild`.
#[allow(dead_code)]
pub fn control_select_child(
    address: &str,
    title: &str,
    control: &str,
    index: i32,
) -> Result<ControlEdit, String> {
    let node = match find_control(address, title, control)? {
        Found::Node(node) => node,
        Found::NoSuchWindow => return Ok(ControlEdit::NoSuchWindow),
        Found::NoSuchControl => return Ok(ControlEdit::NoSuchControl),
    };
    call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Selection.SelectChild",
        &["i", &index.to_string()],
    )
    .map_err(|reason| format!("the control of this window does not support selection: {reason}"))?;
    Ok(ControlEdit::Done)
}

/// List the child item names of an external list/combo/tab control via AT-SPI2.
pub fn control_get_items(
    address: &str,
    title: &str,
    control: &str,
) -> Result<Option<Vec<String>>, String> {
    let node = match find_control(address, title, control)? {
        Found::Node(node) => node,
        Found::NoSuchWindow | Found::NoSuchControl => return Ok(None),
    };
    let kids = children(address, &node)?;
    let items = kids.iter().map(|child| name(address, child)).collect();
    Ok(Some(items))
}

/// Read the currently selected child's name via `Selection.GetSelectedChild(0)`.
pub fn control_get_choice(
    address: &str,
    title: &str,
    control: &str,
) -> Result<Option<String>, String> {
    let node = match find_control(address, title, control)? {
        Found::Node(node) => node,
        Found::NoSuchWindow | Found::NoSuchControl => return Ok(None),
    };
    let answer = match call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Selection.GetSelectedChild",
        &["i", "0"],
    ) {
        Ok(ans) => ans,
        Err(_) => return Ok(Some(String::new())),
    };
    let strings = the_strings_of(&answer);
    if strings.len() >= 2 && !strings[0].is_empty() && !strings[1].is_empty() {
        let selected = Node {
            bus: strings[0].clone(),
            path: strings[1].clone(),
        };
        return Ok(Some(name(address, &selected)));
    }
    Ok(Some(String::new()))
}

/// What the walk found.
enum Found {
    /// The control.
    Node(Node),
    /// No window of the session has this title.
    NoSuchWindow,
    /// The window is there and the control is not in it.
    NoSuchControl,
}

/// Walk from the registry to the window with this title and then to the control
/// with this name.
fn find_control(address: &str, title: &str, control: &str) -> Result<Found, String> {
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    let mut the_window_is_there = false;
    for application in children(address, &root)? {
        for window in children(address, &application).unwrap_or_default() {
            if !name(address, &window).contains(title) {
                continue;
            }
            the_window_is_there = true;
            if let Some((node, _)) = the_control(address, &window, control, 0) {
                return Ok(Found::Node(node));
            }
        }
    }
    if the_window_is_there {
        Ok(Found::NoSuchControl)
    } else {
        Ok(Found::NoSuchWindow)
    }
}

/// The process of the application that owns the window with this title.
///
/// The chain is measured on the box: the registry lists the
/// applications of the session by bus name, a window is a child of one and its
/// `Name` is its title, and **`busctl status <name>` answers `PID=2007`** -- so
/// the process is a question the bus can answer.
pub fn app_pid(address: &str, title: &str) -> Result<Option<i64>, String> {
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    for application in children(address, &root)? {
        for window in children(address, &application).unwrap_or_default() {
            if name(address, &window).contains(title) {
                return Ok(the_pid_of(address, &application.bus));
            }
        }
    }
    Ok(None)
}

/// The process of a bus name, from the status of the bus.
fn the_pid_of(address: &str, bus: &str) -> Option<i64> {
    let output = Command::new("busctl")
        .args([&format!("--address={address}"), "status", bus])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("PID=") {
            return rest.trim().parse().ok();
        }
    }
    None
}

/// A method of a node.
fn call(
    address: &str,
    bus: &str,
    path: &str,
    method: &str,
    args: &[&str],
) -> Result<String, String> {
    let mut command = Command::new("busctl");
    // `busctl call` takes the interface and the method as two arguments, and
    // the caller writes them as one name. Passing the whole name as the
    // interface is what made `busctl` answer "Too few arguments.".
    let (interface, method) = method.rsplit_once('.').unwrap_or(("", method));
    let mut owned: Vec<String> = vec![
        format!("--address={address}"),
        "--json=short".to_string(),
        "call".to_string(),
        bus.to_string(),
        path.to_string(),
        interface.to_string(),
        method.to_string(),
    ];
    owned.extend(args.iter().map(|argument| argument.to_string()));
    for argument in &owned {
        command.arg(argument);
    }
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// A property of a node.
fn get_property(
    address: &str,
    node: &Node,
    interface: &str,
    property: &str,
) -> Result<String, String> {
    let output = Command::new("busctl")
        .args([
            &format!("--address={address}"),
            "--json=short",
            "get-property",
            &node.bus,
            &node.path,
            interface,
            property,
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Query screen geometry `(x, y, width, height)` of the AT-SPI2 window matching `title`.
pub fn window_geometry(address: &str, title: &str) -> Option<(i64, i64, i64, i64)> {
    let node = window(address, title)?;
    let (x, y, w, h) = extents(address, &node)?;
    // Ignore sentinel unmapped coordinates (`-2147483648`) or zero-sized frames.
    if w <= 0 || h <= 0 || x <= -1_000_000 || y <= -1_000_000 {
        return None;
    }
    Some((x, y, w, h))
}

/// Find the deepest accessible control at `(x, y)` and return its role name
/// (used for pure-Wayland `A_Cursor` inference when neither compositor nor XFixes answers).
pub fn role_at(address: &str, x: i64, y: i64) -> Option<String> {
    let (_title, win_node) = the_window_at(address, x, y).ok()??;
    // Walk descendants and pick the smallest box containing `(x, y)`.
    let mut best: Option<(i64, Node)> = None;
    for child in the_nodes_under(address, &win_node) {
        if let Some((cx, cy, cw, ch)) = extents(address, &child)
            && cw > 0 && ch > 0 && x >= cx && x < cx + cw && y >= cy && y < cy + ch {
                let area = cw.saturating_mul(ch);
                if best.as_ref().is_none_or(|(a, _)| area <= *a) {
                    best = Some((area, child));
                }
            }
    }
    let target = best.map(|(_, n)| n).unwrap_or(win_node);
    let role = role_name(address, &target);
    if role.is_empty() { None } else { Some(role) }
}

/// Query the screen coordinates `(x, y)` of the text caret in the currently
/// focused accessible control via `org.a11y.atspi.Text.CaretOffset` and
/// `GetCharacterExtents(offset, ATSPI_COORD_TYPE_SCREEN = 0)`.
pub fn focused_caret(address: &str) -> Result<Option<(i64, i64)>, String> {
    const ATSPI_STATE_FOCUSED: u32 = 12;
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    for application in children(address, &root)? {
        for win in children(address, &application).unwrap_or_default() {
            for node in the_nodes_under(address, &win) {
                if !state_has(address, &node, ATSPI_STATE_FOCUSED) {
                    continue;
                }
                let Ok(off_raw) = get_property(address, &node, "org.a11y.atspi.Text", "CaretOffset")
                else {
                    continue;
                };
                let offset = the_numbers_of(&off_raw).first().copied().unwrap_or(0) as i64;
                // Try the character at `offset`, and if at end-of-line fall back to `offset - 1`.
                for probe in [offset, (offset - 1).max(0)] {
                    if let Ok(ext_raw) = call(
                        address,
                        &node.bus,
                        &node.path,
                        "org.a11y.atspi.Text.GetCharacterExtents",
                        &["i", &probe.to_string(), "u", "0"],
                    )
                        && let Some((cx, cy)) = parse_caret_extents(&ext_raw) {
                            return Ok(Some((cx, cy)));
                        }
                }
                // Fallback to the focused control's own screen extents.
                if let Some((cx, cy, cw, ch)) = extents(address, &node)
                    && cw > 0 && ch > 0 && cx > -1_000_000 && cy > -1_000_000 {
                        return Ok(Some((cx, cy)));
                    }
            }
        }
    }
    Ok(None)
}

/// Parse `GetCharacterExtents` JSON reply (`{"type":"iiii","data":[x,y,w,h]}`)
/// into `(x, y)` screen coordinates, ignoring unmapped sentinel values.
pub fn parse_caret_extents(answer: &str) -> Option<(i64, i64)> {
    let (_, data) = answer.split_once("\"data\":")?;
    let mut nums = Vec::new();
    let mut cur = String::new();
    for ch in data.chars() {
        if ch.is_ascii_digit() || (ch == '-' && cur.is_empty()) {
            cur.push(ch);
        } else if !cur.is_empty() {
            if let Ok(v) = cur.parse::<i64>() {
                nums.push(v);
            }
            cur.clear();
        }
    }
    if !cur.is_empty()
        && let Ok(v) = cur.parse::<i64>() {
            nums.push(v);
        }
    if nums.len() >= 4 {
        let (x, y, w, h) = (nums[0], nums[1], nums[2], nums[3]);
        if (w > 0 || h > 0) && x > -1_000_000 && y > -1_000_000 {
            return Some((x, y));
        }
    }
    None
}

/// Synthesize Win32 control style bits from an AT-SPI2 `GetState` bitset.
pub fn style_bits_from_atspi_states(words: &[u64], extended: bool) -> i64 {
    if extended {
        return 0;
    }
    let has = |bit: u32| -> bool {
        words
            .get((bit / 32) as usize)
            .map(|w| (w >> (bit % 32)) & 1 == 1)
            .unwrap_or(false)
    };
    const ATSPI_STATE_EDITABLE: u32 = 7;
    const ATSPI_STATE_ENABLED: u32 = 8;
    const ATSPI_STATE_MULTI_LINE: u32 = 17;
    const ATSPI_STATE_VISIBLE: u32 = 30;
    const ATSPI_STATE_READ_ONLY: u32 = 41;

    let mut bits: i64 = 0x4000_0000; // WS_CHILD
    if has(ATSPI_STATE_VISIBLE) {
        bits |= 0x1000_0000; // WS_VISIBLE
    }
    if !has(ATSPI_STATE_ENABLED) {
        bits |= 0x0800_0000; // WS_DISABLED
    }
    if has(ATSPI_STATE_MULTI_LINE) {
        bits |= 0x0000_0004; // ES_MULTILINE
    }
    if has(ATSPI_STATE_READ_ONLY) && !has(ATSPI_STATE_EDITABLE) {
        bits |= 0x0000_0800; // ES_READONLY
    }
    bits
}

/// Read synthesized Win32 style bits for an AT-SPI2 control node.
pub fn control_style_bits(address: &str, node: &Node, extended: bool) -> i64 {
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetState",
        &[],
    ) else {
        return 0;
    };
    let words = the_numbers_of(&answer);
    style_bits_from_atspi_states(&words, extended)
}

/// Read synthesized Win32 style bits for a control matched by `(control, title)`.
pub fn control_style_by_name(
    address: &str,
    title: &str,
    control: &str,
    extended: bool,
) -> Result<Option<i64>, String> {
    match find_control(address, title, control)? {
        Found::Node(node) => Ok(Some(control_style_bits(address, &node, extended))),
        Found::NoSuchControl | Found::NoSuchWindow => Ok(None),
    }
}

/// Canonical AT-SPI2 state names indexed by `ATSPI_STATE_*` bit position (`0..=44`).
pub const ATSPI_STATE_NAMES: [&str; 45] = [
    "invalid",
    "active",
    "armed",
    "busy",
    "checked",
    "collapsed",
    "defunct",
    "editable",
    "enabled",
    "expandable",
    "expanded",
    "focusable",
    "focused",
    "has-tooltip",
    "horizontal",
    "iconified",
    "modal",
    "multi-line",
    "multiselectable",
    "opaque",
    "pressed",
    "resizable",
    "selectable",
    "selected",
    "sensitive",
    "showing",
    "single-line",
    "stale",
    "transient",
    "vertical",
    "visible",
    "manages-descendants",
    "indeterminate",
    "required",
    "truncated",
    "animated",
    "invalid-entry",
    "supports-autocompletion",
    "selectable-text",
    "is-default",
    "visited",
    "checkable",
    "has-popup",
    "read-only",
    "clickable",
];

/// Snapshot of a single AT-SPI2 accessibility element for Linux Window Spy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AtspiElementInfo {
    pub role: String,
    pub localized_role: String,
    pub name: String,
    pub description: String,
    pub text: String,
    pub value: String,
    pub bus: String,
    pub path: String,
    pub application: String,
    pub toolkit: String,
    pub pid: u32,
    pub rect: (i32, i32, i32, i32),
    pub states: Vec<String>,
    pub interfaces: Vec<String>,
    pub attributes: Vec<(String, String)>,
    pub actions: Vec<String>,
    pub children: Vec<String>,
    pub ancestor_path: String,
}

impl AtspiElementInfo {
    /// Multi-line summary of AT-SPI2 properties for the spy UI and `--once` CLI.
    pub fn format_multiline(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Role:         {}\n", self.role));
        if !self.localized_role.is_empty()
            && !self.localized_role.eq_ignore_ascii_case(&self.role)
        {
            out.push_str(&format!("Localized:    {}\n", self.localized_role));
        }
        out.push_str(&format!("Name:         {}\n", self.name));
        if !self.description.is_empty() {
            out.push_str(&format!("Description:  {}\n", self.description));
        }
        if !self.text.is_empty() {
            out.push_str(&format!("Text:         {}\n", truncate_single_line(&self.text, 240)));
        }
        if !self.value.is_empty() {
            out.push_str(&format!("Value:        {}\n", self.value));
        }
        out.push_str(&format!("Application:  {}\n", self.application));
        out.push_str(&format!("Toolkit:      {}\n", self.toolkit));
        let (x, y, w, h) = self.rect;
        out.push_str(&format!("Rect:         x: {x} y: {y} w: {w} h: {h}\n"));
        let state_str = if self.states.is_empty() {
            "(none)".to_string()
        } else {
            self.states.join(", ")
        };
        out.push_str(&format!("States:       {state_str}\n"));
        if !self.interfaces.is_empty() {
            out.push_str(&format!("Interfaces:   {}\n", self.interfaces.join(", ")));
        }
        if !self.attributes.is_empty() {
            let attr_str = self
                .attributes
                .iter()
                .take(8)
                .map(|(k, v)| format!("{k}={}", truncate_single_line(v, 48)))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!("Attributes:   {attr_str}\n"));
        }
        out.push_str(&format!(
            "Bus / Path:   {} {} (pid={})\n",
            self.bus, self.path, self.pid
        ));
        out
    }

    /// Actions, indented ancestor tree, and children preview for the secondary AT-SPI2 panel.
    pub fn format_tree_and_actions(&self) -> String {
        let mut out = String::new();
        out.push_str("Actions: ");
        if self.actions.is_empty() {
            out.push_str("(none)\n\n");
        } else {
            out.push_str(&self.actions.join(", "));
            out.push_str("\n\n");
        }
        out.push_str("AT-SPI2 Tree:\n");
        if self.ancestor_path.is_empty() {
            out.push_str("  (root)");
        } else {
            let parts: Vec<&str> = self.ancestor_path.split(" > ").collect();
            for (idx, part) in parts.iter().enumerate() {
                if idx > 0 {
                    out.push('\n');
                }
                if idx == 0 {
                    out.push_str(part);
                } else {
                    let indent = "  ".repeat(idx - 1);
                    out.push_str(&format!("{indent}\u{2514}\u{2500} {part}"));
                }
            }
        }
        if !self.children.is_empty() {
            out.push_str(&format!("\n\nChildren ({}):\n", self.children.len()));
            for child in &self.children {
                out.push_str(&format!("  \u{2022} {child}\n"));
            }
            if out.ends_with('\n') {
                out.pop();
            }
        }
        out
    }

    /// Compact single-line representation for console `--spy` output.
    pub fn format_one_line(&self) -> String {
        let mut desc = if self.role.is_empty() {
            "unknown".to_string()
        } else {
            self.role.clone()
        };
        if !self.name.is_empty() {
            desc.push_str(&format!(" {:?}", truncate_single_line(&self.name, 48)));
        }
        if !self.application.is_empty() {
            desc.push_str(&format!(" app={}", self.application));
        }
        if !self.toolkit.is_empty() {
            desc.push_str(&format!(" toolkit={}", self.toolkit));
        }
        desc
    }

    /// Compact copyable selector / summary string for "Copy AT-SPI".
    pub fn format_selector(&self) -> String {
        let mut parts = vec![format!("Role={}", self.role)];
        if !self.name.is_empty() {
            parts.push(format!("Name={:?}", self.name));
        }
        if !self.application.is_empty() {
            parts.push(format!("App={:?}", self.application));
        }
        if !self.toolkit.is_empty() {
            parts.push(format!("Toolkit={:?}", self.toolkit));
        }
        let mut out = parts.join(" ");
        if !self.ancestor_path.is_empty() {
            out.push_str("\nPath: ");
            out.push_str(&self.ancestor_path);
        }
        if !self.bus.is_empty() || !self.path.is_empty() {
            out.push_str(&format!("\nNode: {} {}", self.bus, self.path));
        }
        out
    }
}

fn truncate_single_line(text: &str, max_chars: usize) -> String {
    let clean: String = text
        .chars()
        .take(max_chars)
        .map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c })
        .collect();
    if text.chars().count() > max_chars {
        format!("{clean}...")
    } else {
        clean
    }
}

/// Decode AT-SPI2 `GetState` 32-bit word array into human-readable state names.
pub fn decode_states(words: &[u64]) -> Vec<String> {
    let mut out = Vec::new();
    for (bit, &label) in ATSPI_STATE_NAMES.iter().enumerate() {
        let word_idx = bit / 32;
        let bit_idx = bit % 32;
        if let Some(&word) = words.get(word_idx)
            && ((word >> bit_idx) & 1) == 1
        {
            out.push(label.to_string());
        }
    }
    out
}

/// Accessible description (`org.a11y.atspi.Accessible.Description`).
pub fn description(address: &str, node: &Node) -> String {
    let Ok(answer) = get_property(address, node, "org.a11y.atspi.Accessible", "Description") else {
        return String::new();
    };
    the_strings_of(&answer)
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// Localized role name (`org.a11y.atspi.Accessible.GetLocalizedRoleName`).
pub fn localized_role_name(address: &str, node: &Node) -> String {
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetLocalizedRoleName",
        &[],
    ) else {
        return String::new();
    };
    the_strings_of(&answer)
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// Decoded AT-SPI2 states of a node (`org.a11y.atspi.Accessible.GetState`).
pub fn states(address: &str, node: &Node) -> Vec<String> {
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetState",
        &[],
    ) else {
        return Vec::new();
    };
    let words = the_numbers_of(&answer);
    decode_states(&words)
}

/// Action names supported by a node (`org.a11y.atspi.Action.GetActions`).
pub fn actions(address: &str, node: &Node) -> Vec<String> {
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Action.GetActions",
        &[],
    ) else {
        return Vec::new();
    };
    the_actions_of(&answer)
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect()
}

/// Short names of AT-SPI2 interfaces implemented by a node (`Accessible.GetInterfaces`).
pub fn interfaces(address: &str, node: &Node) -> Vec<String> {
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetInterfaces",
        &[],
    ) else {
        return Vec::new();
    };
    the_strings_of(&answer)
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.strip_prefix("org.a11y.atspi.").unwrap_or(&s).to_string())
        .collect()
}

/// Parse `GetAttributes` busctl JSON (`{"type":"a{ss}","data":[{"k":"v",...}]}`) into sorted pairs.
pub fn parse_attributes(answer: &str) -> Vec<(String, String)> {
    let strings = the_strings_of(answer);
    let mut pairs: Vec<(String, String)> = strings
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|pair| !pair[0].is_empty())
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    pairs
}

/// Accessibility attributes dictionary (`org.a11y.atspi.Accessible.GetAttributes`).
pub fn attributes(address: &str, node: &Node) -> Vec<(String, String)> {
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetAttributes",
        &[],
    ) else {
        return Vec::new();
    };
    parse_attributes(&answer)
}

/// Parse a numeric scalar from a busctl JSON property reply (`{"type":"d","data":42.5}`).
pub fn parse_value_number(answer: &str) -> Option<f64> {
    let (_, data) = answer.split_once("\"data\":")?;
    let trimmed = data.trim_start();
    let end = trimmed
        .find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'))
        .unwrap_or(trimmed.len());
    if end == 0 {
        return None;
    }
    trimmed[..end].parse::<f64>().ok().filter(|v| v.is_finite())
}

fn format_compact_f64(v: f64) -> String {
    if (v.fract()).abs() < 1e-6 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Read live numeric range/value summary (`org.a11y.atspi.Value`).
pub fn value_summary(address: &str, node: &Node) -> String {
    let cur = get_property(address, node, "org.a11y.atspi.Value", "CurrentValue")
        .ok()
        .and_then(|s| parse_value_number(&s));
    let Some(cur) = cur else {
        return String::new();
    };
    let min = get_property(address, node, "org.a11y.atspi.Value", "MinimumValue")
        .ok()
        .and_then(|s| parse_value_number(&s));
    let max = get_property(address, node, "org.a11y.atspi.Value", "MaximumValue")
        .ok()
        .and_then(|s| parse_value_number(&s));
    match (min, max) {
        (Some(lo), Some(hi)) if hi > lo => {
            format!(
                "{} ({}..{})",
                format_compact_f64(cur),
                format_compact_f64(lo),
                format_compact_f64(hi)
            )
        }
        _ => format_compact_f64(cur),
    }
}

/// Parent accessible node (`org.a11y.atspi.Accessible.Parent`).
pub fn parent(address: &str, node: &Node) -> Option<Node> {
    let answer = get_property(address, node, "org.a11y.atspi.Accessible", "Parent").ok()?;
    let strings = the_strings_of(&answer);
    if strings.len() < 2 {
        return None;
    }
    let bus = &strings[0];
    let path = &strings[1];
    if bus.is_empty() || is_null_atspi_path(path) {
        return None;
    }
    Some(Node {
        bus: bus.clone(),
        path: path.clone(),
    })
}

fn application_node(address: &str, node: &Node) -> Option<Node> {
    if let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetApplication",
        &[],
    ) {
        let strings = the_strings_of(&answer);
        if strings.len() >= 2 && !strings[0].is_empty() && !is_null_atspi_path(&strings[1]) {
            return Some(Node {
                bus: strings[0].clone(),
                path: strings[1].clone(),
            });
        }
    }
    Some(Node {
        bus: node.bus.clone(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    })
}

/// Toolkit name (`org.a11y.atspi.Application.ToolkitName`) for a node's application.
pub fn toolkit_name(address: &str, node: &Node) -> String {
    if let Ok(answer) = get_property(address, node, "org.a11y.atspi.Application", "ToolkitName")
        && let Some(val) = the_strings_of(&answer).into_iter().next()
        && !val.is_empty()
    {
        return val;
    }
    if let Some(app) = application_node(address, node)
        && app != *node
        && let Ok(answer) = get_property(address, &app, "org.a11y.atspi.Application", "ToolkitName")
        && let Some(val) = the_strings_of(&answer).into_iter().next()
    {
        return val;
    }
    String::new()
}

/// Owning application name (`org.a11y.atspi.Accessible.Name` of its Application node).
pub fn application_name(address: &str, node: &Node) -> String {
    let Some(app) = application_node(address, node) else {
        return String::new();
    };
    name(address, &app)
}

/// Process ID of an AT-SPI2 bus connection.
pub fn pid_of_bus(address: &str, bus: &str) -> Option<u32> {
    if bus.is_empty() {
        return None;
    }
    the_pid_of(address, bus).and_then(|pid| u32::try_from(pid).ok())
}

fn accessible_at_point_with_coord_type(
    address: &str,
    node: &Node,
    x: i64,
    y: i64,
    coord_type: u32,
) -> Option<Node> {
    let ct = coord_type.to_string();
    let answer = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Component.GetAccessibleAtPoint",
        &["iiu", &x.to_string(), &y.to_string(), &ct],
    )
    .ok()?;
    let strings = the_strings_of(&answer);
    if strings.len() < 2 {
        return None;
    }
    let bus = &strings[0];
    let path = &strings[1];
    if bus.is_empty() || is_null_atspi_path(path) {
        return None;
    }
    Some(Node {
        bus: bus.clone(),
        path: path.clone(),
    })
}

/// Resolve hit-testing coordinates `(query_x, query_y, coord_type, offset_x, offset_y)`
/// for an AT-SPI2 window.
///
/// Native Wayland toolkits (GTK3/GTK4/Qt) do not know their global compositor
/// screen position and report `(0, 0, w, h)` even for `ATSPI_COORD_TYPE_SCREEN=0`.
/// When the compositor gives a non-origin rectangle `(cx, cy, cw, ch)` while
/// AT-SPI2 reports `(0, 0)` (or no extents), translate the pointer to
/// window-local `(screen_x - cx, screen_y - cy)` and offset returned widget
/// rects by `+(cx, cy)` back into global screen coordinates.
pub fn resolve_atspi_query_coords(
    screen_x: i64,
    screen_y: i64,
    atspi_win_rect: Option<(i64, i64, i64, i64)>,
    compositor_rect: Option<(i64, i64, i64, i64)>,
) -> (i64, i64, u32, i64, i64) {
    if let Some((cx, cy, cw, ch)) = compositor_rect
        && cw > 0
        && ch > 0
    {
        let window_relative = match atspi_win_rect {
            Some((ax, ay, _, _)) => ax == 0 && ay == 0 && (cx != 0 || cy != 0),
            None => cx != 0 || cy != 0,
        };
        if window_relative {
            // GTK3 Wayland CSD windows often include invisible drop-shadow
            // margins in AT-SPI2 frame extents (`aw = cw + 2*pad_x`), whereas
            // the compositor reports the visible window geometry `(cx, cy, cw, ch)`.
            let (pad_x, pad_y) = match atspi_win_rect {
                Some((_, _, aw, ah))
                    if aw > cw && ah > ch && (aw - cw) <= 120 && (ah - ch) <= 120 =>
                {
                    ((aw - cw) / 2, (ah - ch) / 2)
                }
                _ => (0, 0),
            };
            return (
                screen_x - cx + pad_x,
                screen_y - cy + pad_y,
                1,
                cx - pad_x,
                cy - pad_y,
            );
        }
    }
    (screen_x, screen_y, 0, 0, 0)
}

/// First non-null AT-SPI2 child of `node` (for interactive tree navigation).
pub fn node_first_child(address: &str, node: &Node) -> Option<Node> {
    children(address, node).ok()?.into_iter().next()
}

/// Previous (`delta = -1`) or next (`delta = 1`) sibling of `node` under its parent.
pub fn node_sibling(address: &str, node: &Node, delta: isize) -> Option<Node> {
    let p = parent(address, node)?;
    let kids = children(address, &p).ok()?;
    let idx = kids.iter().position(|k| k == node)? as isize;
    let target = idx + delta;
    if target < 0 || (target as usize) >= kids.len() {
        return None;
    }
    kids.into_iter().nth(target as usize)
}

/// Focus an AT-SPI2 node directly via `org.a11y.atspi.Component.GrabFocus`.
pub fn node_grab_focus(address: &str, node: &Node) -> Result<(), String> {
    call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Component.GrabFocus",
        &[],
    )
    .map(|_| ())
    .map_err(|reason| format!("Component.GrabFocus failed: {reason}"))
}

/// Invoke the default AT-SPI2 action on `node` (prefers `click`, `activate`, `press`, `toggle`).
pub fn node_do_default_action(address: &str, node: &Node) -> Result<String, String> {
    let answer = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Action.GetActions",
        &[],
    )
    .map_err(|reason| format!("node exposes no Action interface: {reason}"))?;
    let acts = the_actions_of(&answer);
    if acts.is_empty() {
        return Err("node offers no actions".to_string());
    }
    let idx = acts
        .iter()
        .position(|a| {
            a.eq_ignore_ascii_case("click")
                || a.eq_ignore_ascii_case("activate")
                || a.eq_ignore_ascii_case("press")
                || a.eq_ignore_ascii_case("toggle")
        })
        .unwrap_or(0);
    let action_name = acts[idx].clone();
    call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Action.DoAction",
        &["i", &idx.to_string()],
    )
    .map_err(|reason| format!("Action.DoAction({action_name}) failed: {reason}"))?;
    Ok(action_name)
}

fn format_path_segment(address: &str, node: &Node) -> String {
    let r = role_name(address, node);
    let n = name(address, node);
    let role_part = if r.is_empty() { "node" } else { r.as_str() };
    if n.is_empty() {
        role_part.to_string()
    } else {
        format!("{role_part}({:?})", truncate_single_line(&n, 28))
    }
}

fn build_ancestor_path(address: &str, node: &Node) -> String {
    let mut segments = vec![format_path_segment(address, node)];
    let mut cur = node.clone();
    for _ in 0..12 {
        let Some(p) = parent(address, &cur) else {
            break;
        };
        if p == cur || p.path == "/org/a11y/atspi/accessible/root" && p.bus == "org.a11y.atspi.Registry" {
            break;
        }
        segments.push(format_path_segment(address, &p));
        cur = p;
    }
    segments.reverse();
    segments.join(" > ")
}

/// Collect full AT-SPI2 inspection details for a specific node.
pub fn inspect_node(address: &str, node: &Node) -> AtspiElementInfo {
    let rect = extents(address, node)
        .map(|(x, y, w, h)| (x as i32, y as i32, w as i32, h as i32))
        .unwrap_or((0, 0, 0, 0));
    let ifaces = interfaces(address, node);
    let has_iface = |short: &str| {
        ifaces.is_empty() || ifaces.iter().any(|i| i.eq_ignore_ascii_case(short))
    };
    let node_text = if has_iface("Text") {
        text(address, node).unwrap_or_default()
    } else {
        String::new()
    };
    let node_actions = if has_iface("Action") {
        actions(address, node)
    } else {
        Vec::new()
    };
    let node_value = if !ifaces.is_empty() && ifaces.iter().any(|i| i.eq_ignore_ascii_case("Value"))
    {
        value_summary(address, node)
    } else {
        String::new()
    };
    let child_preview = children(address, node)
        .unwrap_or_default()
        .into_iter()
        .take(14)
        .map(|child| format_path_segment(address, &child))
        .collect();
    AtspiElementInfo {
        role: role_name(address, node),
        localized_role: localized_role_name(address, node),
        name: name(address, node),
        description: description(address, node),
        text: node_text,
        value: node_value,
        bus: node.bus.clone(),
        path: node.path.clone(),
        application: application_name(address, node),
        toolkit: toolkit_name(address, node),
        pid: pid_of_bus(address, &node.bus).unwrap_or(0),
        rect,
        states: states(address, node),
        interfaces: ifaces,
        attributes: attributes(address, node),
        actions: node_actions,
        children: child_preview,
        ancestor_path: build_ancestor_path(address, node),
    }
}

fn node_is_showing_or_visible(address: &str, node: &Node) -> bool {
    const ATSPI_STATE_SHOWING: u32 = 25;
    const ATSPI_STATE_VISIBLE: u32 = 30;
    let Ok(answer) = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Accessible.GetState",
        &[],
    ) else {
        return true;
    };
    let words = the_numbers_of(&answer);
    if words.is_empty() {
        return true;
    }
    let has_showing = words
        .first()
        .map(|w| ((w >> ATSPI_STATE_SHOWING) & 1) == 1)
        .unwrap_or(false);
    let has_visible = words
        .first()
        .map(|w| ((w >> ATSPI_STATE_VISIBLE) & 1) == 1)
        .unwrap_or(false);
    has_showing || has_visible
}

#[allow(clippy::too_many_arguments)]
fn smallest_node_at_dfs(
    address: &str,
    node: &Node,
    x: i64,
    y: i64,
    coord_type: u32,
    depth: usize,
    visited: &mut usize,
    best: &mut Option<(i64, Node)>,
) {
    const MAX_DEPTH: usize = 5;
    const MAX_VISITED: usize = 80;
    if depth > MAX_DEPTH || *visited >= MAX_VISITED {
        return;
    }
    *visited += 1;

    let node_extents = extents_with_coord_type(address, node, coord_type)
        .or_else(|| (coord_type != 0).then(|| extents_with_coord_type(address, node, 0)).flatten());
    if let Some((cx, cy, cw, ch)) = node_extents {
        if x < cx || x >= cx + cw || y < cy || y >= cy + ch {
            return;
        }
        if !node_is_showing_or_visible(address, node) {
            return;
        }
        let area = cw.saturating_mul(ch);
        if best.as_ref().is_none_or(|(a, _)| area <= *a) {
            *best = Some((area, node.clone()));
        }
    }

    if depth == MAX_DEPTH {
        return;
    }
    for child in children(address, node).unwrap_or_default().into_iter().take(40) {
        if *visited >= MAX_VISITED {
            break;
        }
        smallest_node_at_dfs(
            address,
            &child,
            x,
            y,
            coord_type,
            depth + 1,
            visited,
            best,
        );
    }
}

/// Inspect the deepest visible AT-SPI2 node inside `win_node` at global screen
/// coordinates `(screen_x, screen_y)`, translating Wayland window-relative
/// extents using `compositor_rect` when needed.
pub fn element_in_window_at(
    address: &str,
    win_node: &Node,
    screen_x: i64,
    screen_y: i64,
    compositor_rect: Option<(i64, i64, i64, i64)>,
) -> Option<AtspiElementInfo> {
    if is_null_atspi_path(&win_node.path) {
        return None;
    }
    let atspi_win_rect = extents(address, win_node);
    let (qx, qy, coord_type, off_x, off_y) =
        resolve_atspi_query_coords(screen_x, screen_y, atspi_win_rect, compositor_rect);

    let mut current = win_node.clone();
    for _ in 0..16 {
        let next = accessible_at_point_with_coord_type(address, &current, qx, qy, coord_type)
            .or_else(|| {
                (coord_type != 0)
                    .then(|| accessible_at_point_with_coord_type(address, &current, qx, qy, 0))
                    .flatten()
            });
        match next {
            Some(next) if next != current && !is_null_atspi_path(&next.path) => current = next,
            _ => break,
        }
    }

    let mut visited = 0usize;
    let mut best: Option<(i64, Node)> = None;
    smallest_node_at_dfs(
        address,
        &current,
        qx,
        qy,
        coord_type,
        0,
        &mut visited,
        &mut best,
    );
    let target = best.map(|(_, n)| n).unwrap_or(current);
    if is_null_atspi_path(&target.path) {
        return None;
    }
    let mut info = inspect_node(address, &target);
    if (off_x != 0 || off_y != 0) && info.rect.2 > 0 && info.rect.3 > 0 {
        info.rect.0 = info.rect.0.saturating_add(off_x as i32);
        info.rect.1 = info.rect.1.saturating_add(off_y as i32);
    }
    Some(info)
}

/// Find the smallest/deepest visible AT-SPI2 node at screen coordinates `(x, y)`.
pub fn element_at_point(address: &str, x: i64, y: i64) -> Option<AtspiElementInfo> {
    element_at_point_ignoring(address, x, y, &[])
}

/// Same as [`element_at_point`], skipping windows whose bus PID is in `ignore_pids`.
pub fn element_at_point_ignoring(
    address: &str,
    x: i64,
    y: i64,
    ignore_pids: &[u32],
) -> Option<AtspiElementInfo> {
    let (_title, win_node) = the_window_at_ignoring(address, x, y, ignore_pids).ok()??;
    element_in_window_at(address, &win_node, x, y, None)
}

fn find_focused_under(address: &str, node: &Node, depth: usize, visited: &mut usize) -> Option<Node> {
    const ATSPI_STATE_FOCUSED: u32 = 12;
    const MAX_DEPTH: usize = 8;
    const MAX_VISITED: usize = 120;
    if depth > MAX_DEPTH || *visited >= MAX_VISITED {
        return None;
    }
    *visited += 1;
    if state_has(address, node, ATSPI_STATE_FOCUSED) {
        return Some(node.clone());
    }
    if depth == MAX_DEPTH {
        return None;
    }
    for child in children(address, node).unwrap_or_default().into_iter().take(40) {
        if *visited >= MAX_VISITED {
            break;
        }
        if let Some(found) = find_focused_under(address, &child, depth + 1, visited) {
            return Some(found);
        }
    }
    None
}

/// Find the currently focused AT-SPI2 node, falling back to the active window.
pub fn focused_element(address: &str) -> Option<AtspiElementInfo> {
    focused_element_ignoring(address, &[])
}

/// Same as [`focused_element`], skipping applications whose bus PID is in `ignore_pids`.
pub fn focused_element_ignoring(address: &str, ignore_pids: &[u32]) -> Option<AtspiElementInfo> {
    const ATSPI_STATE_ACTIVE: u32 = 1;
    let root = Node {
        bus: "org.a11y.atspi.Registry".to_string(),
        path: "/org/a11y/atspi/accessible/root".to_string(),
    };
    let apps = children(address, &root).ok()?;
    let mut active_windows = Vec::new();
    let mut other_windows = Vec::new();
    let mut pid_cache: HashMap<String, Option<u32>> = HashMap::new();
    for app in apps {
        if !ignore_pids.is_empty() {
            let pid = *pid_cache
                .entry(app.bus.clone())
                .or_insert_with(|| pid_of_bus(address, &app.bus));
            if let Some(pid) = pid
                && ignore_pids.contains(&pid)
            {
                continue;
            }
        }
        for win in children(address, &app).unwrap_or_default() {
            if state_has(address, &win, ATSPI_STATE_ACTIVE) {
                active_windows.push(win);
            } else {
                other_windows.push(win);
            }
        }
    }
    for win in &active_windows {
        let mut visited = 0usize;
        if let Some(focused) = find_focused_under(address, win, 0, &mut visited) {
            return Some(inspect_node(address, &focused));
        }
    }
    if let Some(active_win) = active_windows.first() {
        return Some(inspect_node(address, active_win));
    }
    for win in &other_windows {
        if !node_is_showing_or_visible(address, win) {
            continue;
        }
        let mut visited = 0usize;
        if let Some(focused) = find_focused_under(address, win, 0, &mut visited) {
            return Some(inspect_node(address, &focused));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_atspi_caret_extents_and_synthesizes_control_styles() {
        assert_eq!(
            parse_caret_extents(r#"{"type":"iiii","data":[240,180,2,18]}"#),
            Some((240, 180))
        );
        assert_eq!(
            parse_caret_extents(r#"{"type":"iiii","data":[-2147483648,-2147483648,0,0]}"#),
            None
        );

        // ATSPI_STATE_VISIBLE (30) + ATSPI_STATE_ENABLED (8) + ATSPI_STATE_MULTI_LINE (17)
        let word0 = (1u64 << 30) | (1u64 << 8) | (1u64 << 17);
        let bits = style_bits_from_atspi_states(&[word0, 0], false);
        assert_ne!(bits & 0x1000_0000, 0); // WS_VISIBLE
        assert_eq!(bits & 0x0800_0000, 0); // not WS_DISABLED
        assert_ne!(bits & 0x0000_0004, 0); // ES_MULTILINE

        // Disabled + ReadOnly (bit 41 -> word 1 bit 9)
        let bits2 = style_bits_from_atspi_states(&[1u64 << 30, 1u64 << 9], false);
        assert_ne!(bits2 & 0x0800_0000, 0); // WS_DISABLED
        assert_ne!(bits2 & 0x0000_0800, 0); // ES_READONLY
    }

    /// The role of a control is what says the class of it, and the classes
    /// are the ones of the table of the GUI of the v1.
    ///
    /// Measured on the box: the roles of the tree of the accessibility are
    /// "button", "check box", "label", "password text", "progress bar",
    /// "image" and "icon", and the buttons of the dialog of the keyring
    /// are the ones that carry the class "Button".
    #[test]
    fn the_roles_name_the_classes_of_windows() {
        assert_eq!(class_for_role("push button"), Some("Button"));
        assert_eq!(class_for_role("button"), Some("Button"));
        assert_eq!(class_for_role("check box"), Some("Button"));
        assert_eq!(class_for_role("radio button"), Some("Button"));
        assert_eq!(class_for_role("entry"), Some("Edit"));
        assert_eq!(class_for_role("password text"), Some("Edit"));
        assert_eq!(class_for_role("label"), Some("Static"));
        assert_eq!(class_for_role("list box"), Some("ListBox"));
        assert_eq!(class_for_role("combo box"), Some("ComboBox"));
        assert_eq!(class_for_role("progress bar"), Some("msctls_progress32"));
        assert_eq!(class_for_role("slider"), Some("msctls_trackbar32"));
    }

    /// The case and the spaces of a role do not matter, and a role that has
    /// no class of Windows has none.
    #[test]
    fn the_role_is_the_one_that_is_asked_about() {
        assert_eq!(class_for_role("  Push Button "), Some("Button"));
        assert_eq!(class_for_role("PASSWORD TEXT"), Some("Edit"));
        assert_eq!(class_for_role("filler"), None);
        assert_eq!(class_for_role("panel"), None);
        assert_eq!(class_for_role("dialog"), None);
        assert_eq!(class_for_role("frame"), None);
        assert_eq!(class_for_role("icon"), None);
        assert_eq!(class_for_role(""), None);
    }

    /// The numbers of an answer keep the sign of them: the extents of a
    /// node that is not on the screen are negative.
    #[test]
    fn the_numbers_of_an_answer_keep_their_sign() {
        let answer = "{\"type\":\"(iiii)\",\"data\":[[-2147483648,-2147483648,1,1]]}";
        assert_eq!(the_signed_numbers_of(answer), vec![-2147483648, -2147483648, 1, 1]);
        let answer = "{\"type\":\"(iiii)\",\"data\":[[0,0,300,227]]}";
        assert_eq!(the_signed_numbers_of(answer), vec![0, 0, 300, 227]);
        assert!(the_signed_numbers_of("no answer here").is_empty());
    }

    #[test]
    fn decodes_atspi_state_bitmask_and_formats_element_info() {
        // invalid (0), active (1), enabled (8), focused (12), visible (30), clickable (44)
        let word0 = (1u64 << 0) | (1u64 << 1) | (1u64 << 8) | (1u64 << 12) | (1u64 << 30);
        let word1 = 1u64 << (44 - 32);
        let decoded = decode_states(&[word0, word1]);
        assert_eq!(
            decoded,
            vec!["invalid", "active", "enabled", "focused", "visible", "clickable"]
        );

        let info = AtspiElementInfo {
            role: "push button".to_string(),
            localized_role: "push button".to_string(),
            name: "Save".to_string(),
            description: "Save document".to_string(),
            text: "Save".to_string(),
            value: String::new(),
            bus: ":1.42".to_string(),
            path: "/org/a11y/atspi/accessible/12".to_string(),
            application: "gedit".to_string(),
            toolkit: "GTK".to_string(),
            pid: 1234,
            rect: (100, 200, 80, 32),
            states: vec!["enabled".to_string(), "visible".to_string()],
            interfaces: vec!["Accessible".to_string(), "Action".to_string()],
            attributes: vec![("toolkit".to_string(), "gtk".to_string())],
            actions: vec!["click".to_string()],
            children: vec!["label(\"Save\")".to_string()],
            ancestor_path: "application(\"gedit\") > frame(\"Unsaved\") > push button(\"Save\")"
                .to_string(),
        };
        let multi = info.format_multiline();
        assert!(multi.contains("Role:         push button"));
        assert!(multi.contains("Toolkit:      GTK"));
        assert!(multi.contains("Interfaces:   Accessible, Action"));
        assert!(multi.contains("Attributes:   toolkit=gtk"));
        assert!(multi.contains("x: 100 y: 200 w: 80 h: 32"));

        let tree = info.format_tree_and_actions();
        assert!(tree.contains("Actions: click"));
        assert!(tree.contains("\u{2514}\u{2500} frame(\"Unsaved\")"));
        assert!(tree.contains("Children (1):"));

        let one = info.format_one_line();
        assert!(one.contains("push button \"Save\" app=gedit toolkit=GTK"));

        let strings = the_strings_of(r#"{"type":"s","data":"Hello \"World\""}"#);
        assert_eq!(strings, vec!["Hello \"World\""]);

        assert!(is_null_atspi_path(""));
        assert!(is_null_atspi_path("/org/a11y/atspi/null"));
        assert!(is_null_atspi_path("/org/a11y/atspi/accessible/null"));
        assert!(!is_null_atspi_path("/org/a11y/atspi/accessible/12"));

        assert_eq!(
            parse_attributes(r#"{"type":"a{ss}","data":[{"toolkit":"gtk","id":"btn-save"}]}"#),
            vec![
                ("id".to_string(), "btn-save".to_string()),
                ("toolkit".to_string(), "gtk".to_string()),
            ]
        );
        assert_eq!(parse_value_number(r#"{"type":"d","data":42.5}"#), Some(42.5));
        assert_eq!(parse_value_number(r#"{"type":"d","data":0}"#), Some(0.0));

        assert_eq!(parse_a11y_bool_property("b true\n"), Some(true));
        assert_eq!(parse_a11y_bool_property("b false\n"), Some(false));
        assert_eq!(parse_a11y_bool_property("invalid"), None);

        // Wayland client reports (0, 0, 360, 277) while compositor placed window at (400, 200).
        assert_eq!(
            resolve_atspi_query_coords(450, 260, Some((0, 0, 360, 277)), Some((400, 200, 360, 277))),
            (50, 60, 1, 400, 200)
        );
        // Wayland GTK3 CSD client with 20px drop-shadow margins around visible 360x297 window.
        assert_eq!(
            resolve_atspi_query_coords(
                1344,
                220,
                Some((0, 0, 400, 337)),
                Some((1287, 201, 360, 297))
            ),
            (77, 39, 1, 1267, 181)
        );
        // X11 / real screen-space client reports (400, 200, 360, 277): no offset needed.
        assert_eq!(
            resolve_atspi_query_coords(450, 260, Some((400, 200, 360, 277)), Some((400, 200, 360, 277))),
            (450, 260, 0, 0, 0)
        );
        // Compositor window actually at (0, 0): no offset needed.
        assert_eq!(
            resolve_atspi_query_coords(50, 60, Some((0, 0, 360, 277)), Some((0, 0, 360, 277))),
            (50, 60, 0, 0, 0)
        );
    }
}
