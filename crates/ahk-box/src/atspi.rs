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

use std::process::Command;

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

/// The quoted strings of an answer, after its `data`.
///
/// `busctl --json=short` writes `{"type": ..., "data": ...}` and nothing else
/// that is quoted, so the strings of the data are the answer.
fn the_strings_of(answer: &str) -> Vec<String> {
    let Some((_, data)) = answer.split_once("\"data\":") else {
        return Vec::new();
    };
    data.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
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
        .chunks_exact(2)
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

    fn walk(address: &str, node: &Node, depth: usize, out: &mut Vec<Node>) {
        if depth > DEPTH {
            return;
        }
        let children = children(address, node).unwrap_or_default();
        for child in children.iter().take(NODES) {
            out.push(child.clone());
            walk(address, child, depth + 1, out);
        }
    }

    let mut out = Vec::new();
    walk(address, node, 0, &mut out);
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
    let answer = call(
        address,
        &node.bus,
        &node.path,
        "org.a11y.atspi.Component.GetExtents",
        // The kind of the coordinates is the zero, which is the screen of
        // the session: the one of the window would answer the box of the
        // node inside the window of it.
        &["u", "0"],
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
    let mut found: Option<(i64, String, Node)> = None;
    for (title, window) in windows(address)? {
        let Some((left, top, width, height)) = extents(address, &window) else {
            continue;
        };
        if x < left || x >= left + width || y < top || y >= top + height {
            continue;
        }
        let area = width * height;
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

/// The controls of a window of the session, and the parent of each of them.
///
/// The walk is bounded in the depth and in the number of the nodes, so that
/// a tree of a program that never ends does not hold the script. The
/// containers of a window are not controls of it: the tree of the
/// accessibility calls them fillers and panels.
pub fn the_controls_under(address: &str, window: &Node) -> Vec<(Node, Node)> {
    const DEPTH: usize = 8;
    const NODES: usize = 200;

    fn walk(address: &str, node: &Node, depth: usize, out: &mut Vec<(Node, Node)>) {
        if depth > DEPTH {
            return;
        }
        let children = children(address, node).unwrap_or_default();
        for child in children.iter().take(NODES) {
            let role = role_name(address, child);
            if !role.is_empty() && !CONTAINERS.contains(&role.as_str()) {
                out.push((node.clone(), child.clone()));
            }
            walk(address, child, depth + 1, out);
        }
    }

    let mut out = Vec::new();
    walk(address, window, 0, &mut out);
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
    const DEPTH: usize = 8;
    const NODES: usize = 200;
    if depth > DEPTH {
        return None;
    }
    let children = children(address, node).unwrap_or_default();
    for child in children.iter().take(NODES) {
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
        if let Some(held) = text(address, child) {
            if held.contains(control) {
                return Some((child.clone(), held));
            }
        }
        if let Some(found) = the_control(address, child, control, depth + 1) {
            return Some(found);
        }
    }
    None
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
    ) {
        if let Some(text) = the_strings_of(&answer).into_iter().next() {
            return Ok(Some(text));
        }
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
