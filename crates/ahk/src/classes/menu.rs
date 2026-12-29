//! The `Menu` and `MenuBar` classes.
//!
//! A menu is a set of named items with a callback each, built in one
//! statement and attached to a window later with `Gui.Menu :=`. Measured on
//! the binary of v2.0.19: `m.Add("&File", Callback)` answers
//! the empty text, a `Menu` given as the callback is a SUBMENU, and the
//! state methods -- `Check`, `Uncheck`, `ToggleCheck`, `Enable`, `Disable`,
//! `ToggleEnable`, `Rename`, `Delete`, `SetColor`, `SetIcon`, `Show` -- all
//! answer the empty text. `Default` and `ClickCount` are properties, read
//! and written (`mb.Default := "&Edit"` answers `&Edit` back on the read).
//! `IsChecked`/`IsEnabled` do not exist in v2.0.19.
//!
//! The items live in the property table of the object under one key, the
//! way the state of an array and of a buffer does, so the module owns the
//! whole of the state of a menu. Each item is stored as a quadruple of
//! `[name, target, checked, enabled]`: the target is a Text with the name of
//! the function to call, or the SUBMENU object itself.
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::runtime::{Runtime, RuntimeError, RuntimeFailure, Value};

/// The ten standard items of a v2 tray / menu bar (`AppendStandardItems`).
pub(crate) const V2_STANDARD_ITEMS: &[(&str, &str)] = &[
    ("&Open", "\u{1}Open"),
    ("&Help", "\u{1}Help"),
    ("", "\u{1}"),
    ("&Window Spy", "\u{1}WindowSpy"),
    ("&Reload Script", "\u{1}Reload"),
    ("&Edit Script", "\u{1}Edit"),
    ("", "\u{1}"),
    ("&Suspend Hotkeys", "\u{1}Suspend"),
    ("&Pause Script", "\u{1}Pause"),
    ("E&xit", "\u{1}Exit"),
];

/// The key the state of a menu lives under.
///
/// The name has a space in it, so a script cannot reach the inside of a
/// menu by property name.
const STATE: &str = "menu state";

/// The class of the object that carries the state of a menu.
const STATE_CLASS: &str = "menu-state";

/// The failure of a menu, with the line the script was on.
fn fail(message: impl Into<String>, line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: message.into(),
        line,
    })
}

/// One item of a menu: its name, what choosing it does, and its two flags.
struct Item {
    name: String,
    /// The name of the function to call, or `None` for a submenu or a
    /// plain holder.
    callback: Option<String>,
    /// The value of the function to call, when there is one.
    ///
    /// The name is not enough: a closure has no name in v2, and only the
    /// value of it can be called. The name is kept as well, because the
    /// helper of the window draws the bar and is told the name.
    function: Option<Value>,
    /// The submenu attached under this item, if any.
    submenu: Option<Value>,
    /// Whether the item carries a check mark. Measured on the binary of
    /// v2.0.19: `Check` sets it, `Uncheck` clears it,
    /// `ToggleCheck` flips it.
    checked: bool,
    /// Whether the item can be chosen. `Disable` clears it, `Enable` sets
    /// it, `ToggleEnable` flips it.
    enabled: bool,
}

/// The state of a menu: the items in the order they were added, plus the
/// properties of the bar itself.
struct MenuState {
    items: Vec<Item>,
    /// The name of the default item, or empty when there is none.
    default: String,
    /// How many clicks an item takes. Measured on the binary of v2.0.19 `mb.ClickCount := 2` reads back as 2.
    click_count: i64,
    /// Whether `AddStandard()` has already added the standard items.
    standard: bool,
    /// Configured background color, if any.
    color: String,
    /// Whether `SetColor` applies to this menu only (`true`) or submenus too (`false`).
    color_single: bool,
}

/// Parse a 1-based positional menu selector like `"1&"` into a 0-based index.
pub(crate) fn positional_index(selector: &str) -> Option<usize> {
    let digits = selector.strip_suffix('&')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<usize>().ok()?.checked_sub(1)
}

/// Locate an item index by `"N&"` 1-based position or case-insensitive name.
fn find_item_pos(items: &[Item], selector: &str) -> Option<usize> {
    if let Some(digits) = selector.strip_suffix('&')
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
    {
        return positional_index(selector).filter(|&idx| idx < items.len());
    }
    items
        .iter()
        .position(|item| item.name.eq_ignore_ascii_case(selector))
}

/// Construct a menu `Item` from its display name and optional callback/submenu target.
fn make_item(name: &str, target: Option<&Value>) -> Item {
    match target {
        Some(value @ Value::Object(object)) => {
            let borrowed = object.borrow();
            if borrowed.class == "menu" || borrowed.class == "menubar" || borrowed.class == "gui.menu" {
                Item {
                    name: name.to_string(),
                    callback: None,
                    function: None,
                    submenu: Some(value.clone()),
                    checked: false,
                    enabled: true,
                }
            } else {
                let callback = borrowed
                    .properties
                    .get("name")
                    .map(|held| held.value.to_text())
                    .unwrap_or_default();
                Item {
                    name: name.to_string(),
                    callback: Some(callback),
                    function: Some(value.clone()),
                    submenu: None,
                    checked: false,
                    enabled: true,
                }
            }
        }
        Some(value) => {
            let text = value.to_text();
            Item {
                name: name.to_string(),
                callback: if text.is_empty() { None } else { Some(text) },
                function: None,
                submenu: None,
                checked: false,
                enabled: true,
            }
        }
        None => Item {
            name: name.to_string(),
            callback: None,
            function: None,
            submenu: None,
            checked: false,
            enabled: true,
        },
    }
}

/// The state of a menu, as the object holds it.
fn state(this: &Value, line: u32) -> Result<MenuState, RuntimeFailure> {
    let Value::Object(object) = this else {
        return Err(fail("this value is not a menu.", line));
    };
    let inner = match object.borrow().value_of(STATE) {
        Some(Value::Object(inner)) => inner.clone(),
        _ => return Err(fail("this value is not a menu.", line)),
    };
    let inner = inner.borrow();
    let mut items = Vec::new();
    if let Some(Value::List(entries)) = inner.value_of("items") {
        for entry in entries {
            let Value::List(parts) = entry else {
                continue;
            };
            let mut iterator = parts.iter();
            let Some(name) = iterator.next() else {
                continue;
            };
            let name = name.to_text();
            let checked = iterator
                .next()
                .map(|value| value.to_text() == "1")
                .unwrap_or(false);
            let enabled = iterator
                .next()
                .map(|value| value.to_text() == "1")
                .unwrap_or(true);
            match iterator.next() {
                Some(target @ Value::Object(object)) => {
                    let class = object.borrow().class.clone();
                    if class == "menu" || class == "menubar" {
                        items.push(Item {
                            name,
                            callback: None,
                            function: None,
                            submenu: Some(target.clone()),
                            checked,
                            enabled,
                        });
                    } else {
                        let callback = object
                            .borrow()
                            .properties
                            .get("name")
                            .map(|held| held.value.to_text())
                            .unwrap_or_default();
                        items.push(Item {
                            name,
                            callback: Some(callback),
                            function: Some(target.clone()),
                            submenu: None,
                            checked,
                            enabled,
                        });
                    }
                }
                Some(Value::Text(callback)) if callback.is_empty() => {
                    items.push(Item {
                        name,
                        callback: None,
                        function: None,
                        submenu: None,
                        checked,
                        enabled,
                    });
                }
                Some(Value::Text(callback)) => {
                    items.push(Item {
                        name,
                        callback: Some(callback.to_string()),
                        function: None,
                        submenu: None,
                        checked,
                        enabled,
                    });
                }
                _ => items.push(Item {
                    name,
                    callback: None,
                    function: None,
                    submenu: None,
                    checked,
                    enabled,
                }),
            }
        }
    }
    let default = inner
        .value_of("default")
        .map(|value| value.to_text())
        .unwrap_or_default();
    let click_count = inner
        .value_of("clickcount")
        .map(|value| value.to_text().parse().unwrap_or(2))
        .unwrap_or(2);
    let standard = inner
        .value_of("standard")
        .map(|value| value.to_text() == "1")
        .unwrap_or(false);
    let color = inner
        .value_of("color")
        .map(|value| value.to_text())
        .unwrap_or_default();
    let color_single = inner
        .value_of("colorsingle")
        .map(|value| value.to_text() == "1")
        .unwrap_or(false);
    Ok(MenuState {
        items,
        default,
        click_count,
        standard,
        color,
        color_single,
    })
}

/// Restore the state of a menu into the object that holds it.
fn restore(this: &Value, menu: &MenuState) {
    let Value::Object(object) = this else { return };
    let mut entries: Vec<Value> = Vec::new();
    for item in &menu.items {
        let target = match (&item.function, &item.callback, &item.submenu) {
            (Some(function), _, _) => function.clone(),
            (None, Some(callback), _) => Value::Text(callback.clone().into()),
            (None, None, Some(submenu)) => submenu.clone(),
            (None, None, None) => Value::Text("".into()),
        };
        entries.push(Value::List(vec![
            Value::Text(item.name.clone().into()),
            Value::Text((if item.checked { "1" } else { "0" }.to_string()).into()),
            Value::Text((if item.enabled { "1" } else { "0" }.to_string()).into()),
            target,
        ]));
    }
    let inner = crate::classes::object_with(
        STATE_CLASS,
        vec![
            ("items", Value::List(entries)),
            ("default", Value::Text(menu.default.clone().into())),
            ("clickcount", Value::Text(menu.click_count.to_string().into())),
            ("standard", Value::Text((if menu.standard { "1" } else { "0" }.to_string()).into())),
            ("color", Value::Text(menu.color.clone().into())),
            ("colorsingle", Value::Text((if menu.color_single { "1" } else { "0" }.to_string()).into())),
        ],
    );
    crate::runtime::put(&mut object.borrow_mut().properties, STATE, inner);
}

/// Initialize menu state on an existing `Menu` / `MenuBar` object.
pub(crate) fn attach_state(this: &Value, default: &str, with_standard: bool) {
    let items = if with_standard {
        V2_STANDARD_ITEMS
            .iter()
            .map(|(name, cb)| Item {
                name: (*name).to_string(),
                callback: Some((*cb).to_string()),
                function: None,
                submenu: None,
                checked: false,
                enabled: true,
            })
            .collect()
    } else {
        Vec::new()
    };
    let menu = MenuState {
        items,
        default: default.to_string(),
        click_count: 2,
        standard: with_standard,
        color: String::new(),
        color_single: false,
    };
    restore(this, &menu);
}

/// Ensure the `Menu` / `MenuBar` object has an initialized `MenuState` slot.
pub(crate) fn ensure_state(this: &Value) {
    if state(this, 0).is_err() {
        attach_state(this, "", false);
    }
}

/// Add a menu item or update an existing non-separator item by name.
/// Returns `(was_update, index)`.
pub(crate) fn add_item(
    this: &Value,
    name: &str,
    target: Option<&Value>,
    line: u32,
) -> Result<(bool, usize), RuntimeFailure> {
    let mut menu = state(this, line)?;
    let new_item = make_item(name, target);
    if !name.is_empty()
        && let Some(pos) = menu
            .items
            .iter()
            .position(|existing| existing.name.eq_ignore_ascii_case(name))
    {
        menu.items[pos].callback = new_item.callback;
        menu.items[pos].function = new_item.function;
        menu.items[pos].submenu = new_item.submenu;
        restore(this, &menu);
        return Ok((true, pos));
    }
    let pos = menu.items.len();
    menu.items.push(new_item);
    restore(this, &menu);
    Ok((false, pos))
}

/// Insert a menu item before `above` (by `"N&"` position or name), or append when `above` is empty.
pub(crate) fn insert_item(
    this: &Value,
    above: &str,
    name: &str,
    target: Option<&Value>,
    line: u32,
) -> Result<usize, RuntimeFailure> {
    let mut menu = state(this, line)?;
    let item = make_item(name, target);
    let pos = if above.is_empty() {
        menu.items.len()
    } else {
        find_item_pos(&menu.items, above).ok_or_else(|| fail("Nonexistent menu item.", line))?
    };
    menu.items.insert(pos, item);
    restore(this, &menu);
    Ok(pos)
}

/// Append the standard AHK v2 menu items once if not yet added.
/// Returns `true` when the standard items were added.
pub(crate) fn add_standard(this: &Value, line: u32) -> Result<bool, RuntimeFailure> {
    let mut menu = state(this, line)?;
    if menu.standard {
        return Ok(false);
    }
    menu.standard = true;
    for (name, cb) in V2_STANDARD_ITEMS {
        menu.items.push(Item {
            name: (*name).to_string(),
            callback: Some((*cb).to_string()),
            function: None,
            submenu: None,
            checked: false,
            enabled: true,
        });
    }
    restore(this, &menu);
    Ok(true)
}

/// Delete a single item by `"N&"` position or name. Returns the removed 0-based index.
pub(crate) fn delete_item(this: &Value, selector: &str, line: u32) -> Result<usize, RuntimeFailure> {
    let mut menu = state(this, line)?;
    let pos = find_item_pos(&menu.items, selector)
        .ok_or_else(|| fail("Nonexistent menu item.", line))?;
    let removed = menu.items.remove(pos);
    if !removed.name.is_empty() && menu.default.eq_ignore_ascii_case(&removed.name) {
        menu.default.clear();
    }
    restore(this, &menu);
    Ok(pos)
}

/// Delete all items from the menu, resetting `default` and `standard`.
pub(crate) fn delete_all(this: &Value, line: u32) -> Result<(), RuntimeFailure> {
    let mut menu = state(this, line)?;
    menu.items.clear();
    menu.default.clear();
    menu.standard = false;
    restore(this, &menu);
    Ok(())
}

/// Rename a menu item (empty `new_name` converts it into a separator).
pub(crate) fn rename_item(
    this: &Value,
    selector: &str,
    new_name: &str,
    line: u32,
) -> Result<usize, RuntimeFailure> {
    let mut menu = state(this, line)?;
    let pos = find_item_pos(&menu.items, selector)
        .ok_or_else(|| fail("Nonexistent menu item.", line))?;
    let old = menu.items[pos].name.clone();
    if !old.is_empty() && menu.default.eq_ignore_ascii_case(&old) {
        menu.default = new_name.to_string();
    }
    menu.items[pos].name = new_name.to_string();
    restore(this, &menu);
    Ok(pos)
}

/// Resolve a menu selector (`"N&"` or name) to its 0-based index and display name.
pub(crate) fn resolve_item(
    this: &Value,
    selector: &str,
    line: u32,
) -> Result<(usize, String), RuntimeFailure> {
    let menu = state(this, line)?;
    let pos = find_item_pos(&menu.items, selector)
        .ok_or_else(|| fail("Nonexistent menu item.", line))?;
    Ok((pos, menu.items[pos].name.clone()))
}

/// Check or uncheck a menu item. Returns its 0-based index.
pub(crate) fn set_checked(
    this: &Value,
    selector: &str,
    on: bool,
    line: u32,
) -> Result<usize, RuntimeFailure> {
    let mut menu = state(this, line)?;
    let pos = find_item_pos(&menu.items, selector)
        .ok_or_else(|| fail("Nonexistent menu item.", line))?;
    menu.items[pos].checked = on;
    restore(this, &menu);
    Ok(pos)
}

/// Toggle the checked state of a menu item. Returns `(index, new_state)`.
pub(crate) fn toggle_checked(
    this: &Value,
    selector: &str,
    line: u32,
) -> Result<(usize, bool), RuntimeFailure> {
    let mut menu = state(this, line)?;
    let pos = find_item_pos(&menu.items, selector)
        .ok_or_else(|| fail("Nonexistent menu item.", line))?;
    let next = !menu.items[pos].checked;
    menu.items[pos].checked = next;
    restore(this, &menu);
    Ok((pos, next))
}

/// Enable or disable a menu item. Returns its 0-based index.
pub(crate) fn set_enabled(
    this: &Value,
    selector: &str,
    on: bool,
    line: u32,
) -> Result<usize, RuntimeFailure> {
    let mut menu = state(this, line)?;
    let pos = find_item_pos(&menu.items, selector)
        .ok_or_else(|| fail("Nonexistent menu item.", line))?;
    menu.items[pos].enabled = on;
    restore(this, &menu);
    Ok(pos)
}

/// Toggle the enabled state of a menu item. Returns `(index, new_state)`.
pub(crate) fn toggle_enabled(
    this: &Value,
    selector: &str,
    line: u32,
) -> Result<(usize, bool), RuntimeFailure> {
    let mut menu = state(this, line)?;
    let pos = find_item_pos(&menu.items, selector)
        .ok_or_else(|| fail("Nonexistent menu item.", line))?;
    let next = !menu.items[pos].enabled;
    menu.items[pos].enabled = next;
    restore(this, &menu);
    Ok((pos, next))
}

/// Whether a color string is valid for `Menu.Prototype.SetColor`.
///
/// Measured on AutoHotkey v2.0.34: accepts `""`, `"Default"`, optional `0x` +
/// hex digits, bare hex digits, and the 16 standard Win32/HTML color names;
/// non-hex names outside the 16 (such as `"Orange"` or `"ZZZZZZ"`) raise
/// `ValueError: Parameter #1 of Menu.Prototype.SetColor is invalid.`.
fn is_valid_color(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("default") {
        return true;
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return true;
    }
    matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "black"
            | "silver"
            | "gray"
            | "grey"
            | "white"
            | "maroon"
            | "red"
            | "purple"
            | "fuchsia"
            | "green"
            | "lime"
            | "olive"
            | "yellow"
            | "navy"
            | "blue"
            | "teal"
            | "aqua"
    )
}

/// Set or clear the menu background color state.
pub(crate) fn set_color(
    this: &Value,
    color: &str,
    single: bool,
    line: u32,
) -> Result<(), RuntimeFailure> {
    if !is_valid_color(color) {
        return Err(fail("Parameter #1 of Menu.Prototype.SetColor is invalid.", line));
    }
    let mut menu = state(this, line)?;
    menu.color = color.to_string();
    menu.color_single = single;
    restore(this, &menu);
    Ok(())
}

/// Read a property of a `Menu` or `MenuBar`.
pub(crate) fn get_property(
    name: &str,
    this: &Value,
    line: u32,
) -> Option<Result<Value, RuntimeFailure>> {
    let menu = state(this, line).ok()?;
    if name.eq_ignore_ascii_case("default") {
        return Some(Ok(Value::Text(menu.default.into())));
    }
    if name.eq_ignore_ascii_case("clickcount") {
        return Some(Ok(Value::Int(menu.click_count)));
    }
    if name.eq_ignore_ascii_case("count") {
        return Some(Ok(Value::Int(menu.items.len() as i64)));
    }
    None
}

/// The callback of an item and its 1-based position, for the `menu:<name>`
/// event the helper sends when the item is chosen.
///
/// Documented on v2.0.19: the callback of a menu item is
/// called with (ItemName, ItemPos, MyMenu) -- the name of the item, its
/// 1-based position, and the menu object it was added to.
///
/// The callback is the **value** of the function and not its name: a
/// closure has no name in v2, and only the value of it can be called. An
/// item that was given a name and no value answers with the name, and the
/// runtime calls it by it.
pub(crate) fn the_callback_of(this: &Value, item: &str, line: u32) -> Option<(Value, i64)> {
    let menu = state(this, line).ok()?;
    let index = menu
        .items
        .iter()
        .position(|held| held.name.eq_ignore_ascii_case(item))
        .or_else(|| {
            menu.items.iter().position(|held| {
                held.callback
                    .as_deref()
                    .is_some_and(|cb| cb.eq_ignore_ascii_case(item))
            })
        })?;
    let held = &menu.items[index];
    let function = match (&held.function, &held.callback) {
        (Some(function), _) => function.clone(),
        (None, Some(callback)) => Value::Text(callback.clone().into()),
        (None, None) => return None,
    };
    Some((function, index as i64 + 1))
}

/// The name of the item by default of a menu, if the menu has one.
///
/// Measured on the binary of v2.0.19: the `Default` of a
/// menu is the name of the item that runs when the menu is chosen without
/// a name -- the `A_TrayMenu` of the script has "&Open" as its default.
pub(crate) fn the_default_of(this: &Value) -> Option<String> {
    let menu = state(this, 0).ok()?;
    if menu.default.is_empty() {
        None
    } else {
        Some(menu.default.clone())
    }
}

/// Write a property of a `Menu` or `MenuBar`.
pub(crate) fn set_property(
    name: &str,
    this: &Value,
    value: &Value,
    rt: &mut Runtime,
    line: u32,
) -> Option<Result<(), RuntimeFailure>> {
    let mut menu = state(this, line).ok()?;
    if name.eq_ignore_ascii_case("default") {
        let wanted = value.to_text();
        if wanted.is_empty() {
            menu.default.clear();
        } else {
            let Some(pos) = find_item_pos(&menu.items, &wanted) else {
                return Some(Err(fail("Nonexistent menu item.", line)));
            };
            menu.default = menu.items[pos].name.clone();
        }
        restore(this, &menu);
        let _ = rt;
        return Some(Ok(()));
    }
    if name.eq_ignore_ascii_case("clickcount") {
        let count = value
            .to_number()
            .map(|n| n as i64)
            .or_else(|| value.to_text().trim().parse::<i64>().ok())
            .unwrap_or(0);
        // Measured on AutoHotkey v2.0.33: only 1 or 2 are accepted.
        if count != 1 && count != 2 {
            return Some(Err(RuntimeFailure::Error(RuntimeError {
                message: "Parameter #1 of Menu.Prototype.ClickCount.Set is invalid.".to_string(),
                line,
            })));
        }
        menu.click_count = count;
        restore(this, &menu);
        let _ = rt;
        return Some(Ok(()));
    }
    None
}
