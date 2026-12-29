//! Multi-window AutoHotkey v1 GUI, ListView, TreeView, ImageList and StatusBar
//! state for the Linux backends (`LabDesktop` and `X11Desktop`).
//!
//! AHK v1 lets a script create any number of named windows (`Gui, Name: ...`),
//! place controls with relative coordinates (`x+m`, `xs`, `yp`, `wp`, `rN`),
//! query and mutate control contents (`GuiControl`, `GuiControlGet`, `Submit`),
//! and drive ListView (`LV_*`), TreeView (`TV_*`), ImageList (`IL_*`) and
//! StatusBar (`SB_*`) controls.
//!
//! When a graphical session and `helper/ahk-gui.py` are available, `Show`
//! mirrors the window to a live GTK window via `crate::gui::TheWindow`; every
//! state query and mutation works deterministically in-process as well.

use std::collections::BTreeMap;
use std::path::Path;

use ahk::desktop::{TheCoordinate, ThePlaceOfTheV1, TheSize, TheStyleOfTheV1};

/// Normalise a v1 control kind into its canonical lowercase name and Win32
/// `ClassNN` prefix.
fn control_class_for_kind(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind.trim().to_ascii_lowercase().as_str() {
        "button" => ("button", "Button"),
        "checkbox" => ("checkbox", "Button"),
        "radio" => ("radio", "Button"),
        "groupbox" => ("groupbox", "Button"),
        "edit" => ("edit", "Edit"),
        "text" => ("text", "Static"),
        "pic" | "picture" => ("picture", "Static"),
        "listbox" => ("listbox", "ListBox"),
        "combobox" => ("combobox", "ComboBox"),
        "dropdownlist" | "ddl" => ("dropdownlist", "ComboBox"),
        "listview" => ("listview", "SysListView32"),
        "treeview" => ("treeview", "SysTreeView32"),
        "tab" | "tab2" | "tab3" => ("tab", "SysTabControl32"),
        "statusbar" => ("statusbar", "msctls_statusbar32"),
        "slider" => ("slider", "msctls_trackbar32"),
        "progress" => ("progress", "msctls_progress32"),
        "updown" => ("updown", "msctls_updown32"),
        "datetime" => ("datetime", "SysDateTimePick32"),
        "monthcal" => ("monthcal", "SysMonthCal32"),
        "hotkey" => ("hotkey", "msctls_hotkey32"),
        "link" => ("link", "SysLink"),
        "activex" => ("activex", "AtlAxWin"),
        "custom" => ("custom", "Custom"),
        _ => return None,
    })
}

/// Map a v1 control kind to the kind name accepted by `helper/ahk-gui.py`.
fn helper_kind_for(kind: &str) -> &'static str {
    match kind {
        "button" => "Button",
        "checkbox" | "radio" => "CheckBox",
        "edit" => "Edit",
        "listbox" => "ListBox",
        "combobox" => "ComboBox",
        "dropdownlist" => "DropDownList",
        "listview" => "ListView",
        "treeview" => "TreeView",
        "tab" => "Tab",
        "statusbar" => "StatusBar",
        "slider" => "Slider",
        "progress" => "Progress",
        "updown" => "UpDown",
        "datetime" => "DateTime",
        "monthcal" => "MonthCal",
        "hotkey" => "Hotkey",
        "link" => "Link",
        "picture" => "Pic",
        _ => "Text",
    }
}

/// Default dimensions `(width, height)` for a control kind when the script did
/// not specify explicit pixel bounds.
fn default_control_size(kind: &str, text: &str, rows: Option<i64>) -> (i64, i64) {
    let line_height = 20;
    let lines = rows.unwrap_or_else(|| text.lines().count().max(1) as i64).max(1);
    match kind {
        "button" => ((text.len() as i64 * 8 + 24).max(75), 24),
        "checkbox" | "radio" => ((text.len() as i64 * 8 + 26).max(60), 20),
        "edit" => (160, (lines * line_height + 4).max(22)),
        "text" | "link" => ((text.len() as i64 * 7 + 8).max(40), (lines * 16).max(18)),
        "groupbox" => (200, (lines * line_height + 24).max(60)),
        "listbox" => (160, (rows.unwrap_or(4).max(1) * 18 + 6).max(40)),
        "combobox" | "dropdownlist" => (160, 22),
        "listview" => (240, (rows.unwrap_or(5).max(1) * 20 + 28).max(100)),
        "treeview" => (200, (rows.unwrap_or(5).max(1) * 20 + 20).max(100)),
        "tab" => (240, 140),
        "statusbar" => (240, 22),
        "slider" => (160, 28),
        "progress" => (160, 20),
        "updown" => (18, 22),
        "datetime" => (160, 22),
        "monthcal" => (220, 160),
        "hotkey" => (160, 22),
        "picture" => (64, 64),
        _ => (120, 24),
    }
}

/// The extra space that the v1 leaves between two text controls.
///
/// Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`): two text
/// controls one under the other are 8 pixels farther apart than the gap of
/// the window. The measure is the same with the default margin of the
/// window (6 pixels), with a margin of 0, with a margin of 30 and with a
/// font of 12 points.
const THE_SPACE_BETWEEN_TWO_TEXTS: i64 = 8;

/// The gap that the v1 leaves between the control that was added before and
/// a control of a kind.
///
/// Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`): the gap is
/// the vertical margin of the window (the gap of 6 pixels of the default
/// margin, the gap of 30 pixels of a margin of 30 and the gap of 0 pixels
/// of a margin of 0), and it grows by 8 pixels between two text controls.
fn the_gap_of_the_flow(window: &V1Window, previous_is_a_text: bool, kind: &str) -> i64 {
    let mut gap = window.margin.1;
    if previous_is_a_text && kind == "text" {
        gap += THE_SPACE_BETWEEN_TWO_TEXTS;
    }
    gap
}

/// A column of a v1 `ListView`.
#[derive(Debug, Clone)]
pub struct LvColumn {
    pub title: String,
    pub width: i64,
}

/// A row of a v1 `ListView`.
#[derive(Debug, Clone, Default)]
pub struct LvRow {
    pub cells: Vec<String>,
    pub selected: bool,
    pub focused: bool,
    pub checked: bool,
    pub icon: Option<i64>,
}

/// State of a v1 `ListView` control.
#[derive(Debug, Clone, Default)]
pub struct LvState {
    pub columns: Vec<LvColumn>,
    pub rows: Vec<LvRow>,
    pub small_image_list: i64,
    pub large_image_list: i64,
    pub first_visible: i64,
}

/// A node of a v1 `TreeView`.
#[derive(Debug, Clone)]
pub struct TvItem {
    pub id: i64,
    pub parent: i64,
    pub text: String,
    pub children: Vec<i64>,
    pub expanded: bool,
    pub checked: bool,
    pub bold: bool,
    pub icon: Option<i64>,
}

/// State of a v1 `TreeView` control.
#[derive(Debug, Clone, Default)]
pub struct TvState {
    pub next_id: i64,
    pub roots: Vec<i64>,
    pub items: BTreeMap<i64, TvItem>,
    pub selected: i64,
}

impl TvState {
    fn new() -> Self {
        Self {
            next_id: 1,
            roots: Vec::new(),
            items: BTreeMap::new(),
            selected: 0,
        }
    }

    fn preorder(&self, only_visible: bool) -> Vec<i64> {
        let mut out = Vec::new();
        fn walk(
            state: &TvState,
            ids: &[i64],
            only_visible: bool,
            out: &mut Vec<i64>,
        ) {
            for &id in ids {
                out.push(id);
                if let Some(item) = state.items.get(&id)
                    && (!only_visible || item.expanded) {
                        walk(state, &item.children, only_visible, out);
                    }
            }
        }
        walk(self, &self.roots, only_visible, &mut out);
        out
    }

    fn remove_subtree(&mut self, id: i64) {
        if let Some(item) = self.items.remove(&id) {
            if self.selected == id {
                self.selected = 0;
            }
            for child in item.children {
                self.remove_subtree(child);
            }
        }
    }
}

/// State of a v1 `StatusBar` control.
#[derive(Debug, Clone, Default)]
pub struct SbState {
    pub parts: Vec<String>,
    pub widths: Vec<i32>,
}

/// A control inside a v1 GUI window.
#[derive(Debug, Clone)]
pub struct V1Control {
    pub handle: i64,
    pub kind: String,
    pub class: String,
    pub name: String,
    pub caption: String,
    pub value: String,
    pub items: Vec<String>,
    pub selected_index: i64,
    pub checked: i64,
    pub enabled: bool,
    pub visible: bool,
    pub style: u32,
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub font: Option<(String, String)>,
    pub tab_page: Option<usize>,
    pub lv: LvState,
    pub tv: TvState,
    pub sb: SbState,
}

/// A v1 GUI window.
#[derive(Debug)]
pub struct V1Window {
    pub name: String,
    pub handle: i64,
    pub title: String,
    pub controls: Vec<V1Control>,
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub margin: (i64, i64),
    pub section: Option<(i64, i64)>,
    pub color: Option<String>,
    pub control_color: Option<String>,
    pub font: Option<(String, String)>,
    pub delimiter: char,
    pub label: String,
    pub min_size: Option<(i64, i64)>,
    pub max_size: Option<(i64, i64)>,
    pub owner: Option<String>,
    pub options: BTreeMap<String, bool>,
    pub style: u32,
    pub ex_style: u32,
    pub menu_name: String,
    pub menu_json: String,
    pub shown: bool,
    pub visible: bool,
    pub focused_control: Option<usize>,
    pub current_tab_page: Option<usize>,
    pub helper: Option<crate::gui::TheWindow>,
}

/// An image list created with `IL_Create`.
#[derive(Debug, Clone)]
pub struct ImageList {
    pub large: bool,
    pub images: Vec<(String, i64)>,
}

/// Holds all v1 GUI windows, active ListView/TreeView window name, and image lists.
#[derive(Debug)]
pub struct V1GuiState {
    pub windows: BTreeMap<String, V1Window>,
    pub active_list_window: String,
    pub image_lists: BTreeMap<i64, ImageList>,
    next_handle: i64,
    next_image_list: i64,
}

impl Default for V1GuiState {
    fn default() -> Self {
        Self::new()
    }
}

impl V1GuiState {
    pub fn new() -> Self {
        Self {
            windows: BTreeMap::new(),
            active_list_window: String::new(),
            image_lists: BTreeMap::new(),
            next_handle: 0x10000,
            next_image_list: 1,
        }
    }

    fn alloc_handle(&mut self) -> i64 {
        let h = self.next_handle;
        self.next_handle += 1;
        h
    }

    fn window(&self, name: &str) -> Result<&V1Window, String> {
        self.windows
            .get(name)
            .ok_or_else(|| format!("there is no window named {name}"))
    }

    fn window_mut(&mut self, name: &str) -> Result<&mut V1Window, String> {
        self.windows
            .get_mut(name)
            .ok_or_else(|| format!("there is no window named {name}"))
    }

    fn control(window: &V1Window, number: u64) -> Result<&V1Control, String> {
        let index = number
            .checked_sub(1)
            .ok_or_else(|| format!("there is no control with the number {number}"))?
            as usize;
        window
            .controls
            .get(index)
            .ok_or_else(|| format!("there is no control with the number {number}"))
    }

    fn control_mut(window: &mut V1Window, number: u64) -> Result<&mut V1Control, String> {
        let index = number
            .checked_sub(1)
            .ok_or_else(|| format!("there is no control with the number {number}"))?
            as usize;
        window
            .controls
            .get_mut(index)
            .ok_or_else(|| format!("there is no control with the number {number}"))
    }

    fn active_control_mut(&mut self, number: u64) -> Result<&mut V1Control, String> {
        let name = if self.windows.contains_key(&self.active_list_window) {
            self.active_list_window.clone()
        } else if self.windows.contains_key("1") {
            "1".to_string()
        } else if self.windows.contains_key("") {
            String::new()
        } else if let Some(first) = self.windows.keys().next().cloned() {
            first
        } else {
            return Err(format!(
                "there is no window named {}",
                self.active_list_window
            ));
        };
        let window = self.window_mut(&name)?;
        Self::control_mut(window, number)
    }

    fn classnn_of(window: &V1Window, number: u64) -> Result<String, String> {
        let target = Self::control(window, number)?;
        let idx = (number - 1) as usize;
        let ordinal = window.controls[..=idx]
            .iter()
            .filter(|c| c.class == target.class)
            .count();
        Ok(format!("{}{}", target.class, ordinal))
    }

    // ---- Window lifecycle ---------------------------------------------------

    pub fn windows_list(&self) -> Vec<String> {
        self.windows.keys().cloned().collect()
    }

    pub fn open(&mut self, name: &str, title: &str) -> Result<String, String> {
        if self.windows.contains_key(name) {
            return Ok(name.to_string());
        }
        let handle = self.alloc_handle();
        let window = V1Window {
            name: name.to_string(),
            handle,
            title: title.to_string(),
            controls: Vec::new(),
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            margin: (10, 8),
            section: None,
            color: None,
            control_color: None,
            font: None,
            delimiter: '|',
            label: String::new(),
            min_size: None,
            max_size: None,
            owner: None,
            options: BTreeMap::new(),
            style: 0x14CF_0000,
            ex_style: 0x0000_0100,
            menu_name: String::new(),
            menu_json: String::new(),
            shown: false,
            visible: false,
            focused_control: None,
            current_tab_page: None,
            helper: None,
        };
        self.windows.insert(name.to_string(), window);
        Ok(name.to_string())
    }

    pub fn is_open(&self, name: &str) -> bool {
        self.windows.contains_key(name)
    }

    pub fn number_of(&self, name: &str) -> Result<i64, String> {
        if !self.windows.contains_key(name) {
            return Err(format!("there is no window named {name}"));
        }
        let mut names: Vec<&String> = self.windows.keys().collect();
        names.sort();
        let place = names.iter().position(|other| other.as_str() == name).unwrap_or(0);
        Ok(place as i64 + 1)
    }

    pub fn use_window(&mut self, window: &str) {
        self.active_list_window = window.to_string();
    }

    pub fn add(
        &mut self,
        window_name: &str,
        kind: &str,
        variable: &str,
        text: &str,
        style: TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        let Some((canon_kind, class)) = control_class_for_kind(kind) else {
            return Err(format!("{kind:?} is not a kind of control"));
        };
        let handle = self.alloc_handle();
        let window = self.window_mut(window_name)?;
        let delim = window.delimiter;

        let mut items = Vec::new();
        let mut selected_index: i64 = 0;
        let mut lv = LvState::default();
        let tv = TvState::new();
        let mut sb = SbState::default();

        if matches!(canon_kind, "listbox" | "combobox" | "dropdownlist" | "tab") {
            let (parsed, chosen) = parse_delimited_items(text, delim);
            items = parsed;
            selected_index = style
                .choose
                .or(chosen)
                .unwrap_or(if canon_kind == "tab" && !items.is_empty() { 1 } else { 0 });
        } else if canon_kind == "listview" {
            let cols: Vec<LvColumn> = text
                .split(delim)
                .filter(|s| !s.is_empty())
                .map(|title| LvColumn {
                    title: title.to_string(),
                    width: 80,
                })
                .collect();
            lv.columns = if cols.is_empty() {
                vec![LvColumn {
                    title: "Column".to_string(),
                    width: 80,
                }]
            } else {
                cols
            };
            lv.first_visible = 1;
        } else if canon_kind == "statusbar" {
            sb.parts = vec![text.to_string()];
        }

        let checked = style.checked.unwrap_or(0);
        let value = match canon_kind {
            "checkbox" | "radio" => checked.to_string(),
            "listbox" | "combobox" | "dropdownlist" | "tab" => {
                if selected_index > 0 {
                    items
                        .get((selected_index - 1) as usize)
                        .cloned()
                        .unwrap_or_default()
                } else {
                    String::new()
                }
            }
            "slider" | "progress" | "updown" => {
                text.trim().parse::<i64>().unwrap_or(0).to_string()
            }
            _ => text.to_string(),
        };

        let (default_w, default_h) = default_control_size(canon_kind, text, None);
        // The place of a control whose options do not name a place is the
        // place of the flow: the first control of a window is at the margin
        // of the window, and the control that follows it is under the
        // control that was added before it.
        //
        // Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`): the
        // controls of a window are stacked one under the other, and the `x`
        // of a control that has no `x` is the `x` of the control before it.
        let (flow_x, flow_y) = match window.controls.last() {
            Some(previous) => {
                let gap = the_gap_of_the_flow(window, previous.kind == "text", canon_kind);
                (previous.x, previous.y + previous.height + gap)
            }
            None => (window.margin.0, window.margin.1),
        };
        let control = V1Control {
            handle,
            kind: canon_kind.to_string(),
            class: class.to_string(),
            name: variable.to_string(),
            caption: text.to_string(),
            value,
            items,
            selected_index,
            checked,
            enabled: (style.add & 0x0800_0000) == 0, // WS_DISABLED
            visible: (style.remove & 0x1000_0000) == 0, // -WS_VISIBLE
            style: (0x5000_0000 | style.add) & !style.remove,
            x: flow_x,
            y: flow_y,
            width: default_w,
            height: default_h,
            font: window.font.clone(),
            tab_page: if canon_kind == "tab" {
                None
            } else {
                window.current_tab_page
            },
            lv,
            tv,
            sb,
        };
        window.controls.push(control);
        let number = window.controls.len() as u64;
        if canon_kind == "tab" {
            window.current_tab_page = Some(1);
        }
        let classnn = Self::classnn_of(window, number)?;
        Ok((number, classnn))
    }

    pub fn caption(&self, window_name: &str, number: u64) -> Result<String, String> {
        let window = self.window(window_name)?;
        let control = Self::control(window, number)?;
        Ok(control.caption.clone())
    }

    pub fn place(
        &mut self,
        window_name: &str,
        number: u64,
        place: ThePlaceOfTheV1,
    ) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        let idx = number
            .checked_sub(1)
            .ok_or_else(|| format!("there is no control with the number {number}"))?
            as usize;
        if idx >= window.controls.len() {
            return Err(format!("there is no control with the number {number}"));
        }
        let prev = if idx > 0 {
            let p = &window.controls[idx - 1];
            Some((p.x, p.y, p.width, p.height, p.kind == "text"))
        } else {
            None
        };
        let (mx, my) = window.margin;
        let section = window.section.unwrap_or((mx, my));
        // The right edge and the bottom that the controls of the window
        // reach: a control whose options name a place in one direction and
        // not in the other goes to the next column or to the next row of
        // the window.
        //
        // Measured on the binary of the v1.1.37.02 (`AutoHotkeyU64.exe`):
        // in a window with two texts above it, the `Edit` with the options
        // `y6` is at "75, 6" -- the column starts at the right edge that
        // the texts reach (65) plus the margin of the window (10) -- and
        // the `Button` with the options `x10` is at "10, 52" -- the row
        // starts at the bottom that the controls reach (46) plus the
        // margin of the window (6).
        let (right, down) = window.controls[..idx].iter().fold((0, 0), |(right, down), control| {
            (
                right.max(control.x + control.width),
                down.max(control.y + control.height),
            )
        });

        let control = &window.controls[idx];
        let (def_w, def_h) = default_control_size(&control.kind, &control.caption, place.rows);
        // The gap of the flow is the vertical margin of the window, and it
        // grows between two text controls.
        //
        // Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`).
        let gap = the_gap_of_the_flow(
            window,
            prev.map(|p| p.4).unwrap_or(false),
            &control.kind,
        );
        let width = match place.width {
            Some(TheSize::Absolute(w)) if w >= 0 => w,
            Some(TheSize::FromThePrevious(delta)) => {
                prev.map(|p| (p.2 + delta).max(0)).unwrap_or(def_w)
            }
            _ => def_w,
        };
        let height = match place.height {
            Some(TheSize::Absolute(h)) if h >= 0 => h,
            Some(TheSize::FromThePrevious(delta)) => {
                prev.map(|p| (p.3 + delta).max(0)).unwrap_or(def_h)
            }
            _ => def_h,
        };

        let x = match place.x {
            Some(TheCoordinate::Absolute(v)) => v,
            Some(TheCoordinate::AfterThePrevious(d)) => {
                prev.map(|p| p.0 + p.2 + d).unwrap_or(mx + d)
            }
            Some(TheCoordinate::AfterThePreviousWithTheMargin) => {
                prev.map(|p| p.0 + p.2 + mx).unwrap_or(mx)
            }
            Some(TheCoordinate::FromTheMargin(d)) => mx + d,
            Some(TheCoordinate::FromThePrevious(d)) => prev.map(|p| p.0 + d).unwrap_or(mx + d),
            Some(TheCoordinate::FromTheSection(d)) => section.0 + d,
            // The `x` of a control whose options name a `y` and not an `x`
            // is the `x` of the next column of the window.
            //
            // Measured on the binary of the v1.1.37.02 (`AutoHotkeyU64.exe`).
            None => match place.y {
                // A relative `y` keeps the column of the control before it.
                Some(TheCoordinate::AfterThePrevious(_))
                | Some(TheCoordinate::AfterThePreviousWithTheMargin)
                | Some(TheCoordinate::FromThePrevious(_)) => prev.map(|p| p.0).unwrap_or(mx),
                Some(_) => right + mx,
                // The `x` of a control whose options do not name one is the `x`
                // of the control before it.
                //
                // Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`).
                None => prev.map(|p| p.0).unwrap_or(mx),
            },
        };
        let y = match place.y {
            Some(TheCoordinate::Absolute(v)) => v,
            Some(TheCoordinate::AfterThePrevious(d)) => {
                prev.map(|p| p.1 + p.3 + d).unwrap_or(my + d)
            }
            Some(TheCoordinate::AfterThePreviousWithTheMargin) => {
                prev.map(|p| p.1 + p.3 + my).unwrap_or(my)
            }
            Some(TheCoordinate::FromTheMargin(d)) => my + d,
            Some(TheCoordinate::FromThePrevious(d)) => prev.map(|p| p.1 + d).unwrap_or(my + d),
            Some(TheCoordinate::FromTheSection(d)) => section.1 + d,
            None => match place.x {
                // A relative `x` keeps the row of the control before it.
                //
                // Measured on the binary of the v1.1.37.02 (`AutoHotkeyU64.exe`):
                // the buttons with the options `x+10`, `x+m` and `xp+10` are
                // all in the row of the control before them.
                Some(TheCoordinate::AfterThePrevious(_))
                | Some(TheCoordinate::AfterThePreviousWithTheMargin)
                | Some(TheCoordinate::FromThePrevious(_)) => prev.map(|p| p.1).unwrap_or(my),
                // An `x` that is not a relative one starts a new row: the row
                // starts at the bottom that the controls reach, plus the
                // margin of the window.
                //
                // Measured on the binary of the v1.1.37.02 (`AutoHotkeyU64.exe`).
                Some(_) => down + my,
                // The `y` of a control whose options do not name one is under
                // the control before it, with the gap of the flow between
                // the two.
                _ => prev.map(|p| p.1 + p.3 + gap).unwrap_or(my),
            },
        };

        let control = &mut window.controls[idx];
        control.x = x;
        control.y = y;
        if width > 0 {
            control.width = width;
        }
        if height > 0 {
            control.height = height;
        }
        if place.section || number <= 1 {
            window.section = Some((x, y));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn window_place(
        &mut self,
        window_name: &str,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        centered_x: bool,
        centered_y: bool,
        screen: Option<(i64, i64)>,
    ) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        let (auto_w, auto_h) = compute_controls_extent(window);
        if let Some(w) = width {
            window.width = w.max(0);
        } else if !window.shown && window.width == 0 {
            window.width = auto_w;
        }
        if let Some(h) = height {
            window.height = h.max(0);
        } else if !window.shown && window.height == 0 {
            window.height = auto_h;
        }
        if let Some((min_w, min_h)) = window.min_size {
            if min_w > 0 {
                window.width = window.width.max(min_w);
            }
            if min_h > 0 {
                window.height = window.height.max(min_h);
            }
        }
        if let Some((max_w, max_h)) = window.max_size {
            if max_w > 0 {
                window.width = window.width.min(max_w);
            }
            if max_h > 0 {
                window.height = window.height.min(max_h);
            }
        }
        let (sw, sh) = screen.unwrap_or((1920, 1080));
        if let Some(nx) = x {
            window.x = nx;
        } else if centered_x || (!window.shown && window.width > 0) {
            window.x = ((sw - window.width) / 2).max(0);
        }
        if let Some(ny) = y {
            window.y = ny;
        } else if centered_y || (!window.shown && window.height > 0) {
            window.y = ((sh - window.height) / 2).max(0);
        }
        if let Some(helper) = window.helper.as_mut() {
            let _ = helper.send(&format!(
                "{{\"op\": \"window-move\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}}}",
                window.x, window.y, window.width, window.height
            ));
        }
        Ok(())
    }

    pub fn number_named(&self, window_name: &str, name: &str) -> Result<i64, String> {
        let window = self.window(window_name)?;
        // 1. Variable name (case-insensitive)
        if let Some(idx) = window
            .controls
            .iter()
            .position(|c| !c.name.is_empty() && c.name.eq_ignore_ascii_case(name))
        {
            return Ok(idx as i64 + 1);
        }
        // 2. ClassNN (case-insensitive)
        for idx in 0..window.controls.len() {
            if let Ok(classnn) = Self::classnn_of(window, idx as u64 + 1)
                && classnn.eq_ignore_ascii_case(name) {
                    return Ok(idx as i64 + 1);
                }
        }
        // 3. Handle (decimal or 0x...)
        if let Some(handle) = parse_handle(name)
            && let Some(idx) = window.controls.iter().position(|c| c.handle == handle) {
                return Ok(idx as i64 + 1);
            }
        // 4. Control caption matched with current TitleMatchMode
        let mode = ahk::settings::title_match_mode();
        if let Some(idx) = window
            .controls
            .iter()
            .position(|c| mode.matches(&c.caption, name).unwrap_or(false))
        {
            return Ok(idx as i64 + 1);
        }
        Err(format!("there is no control named {name}"))
    }

    pub fn control_handle(&self, window_name: &str, number: u64) -> Result<i64, String> {
        let window = self.window(window_name)?;
        Ok(Self::control(window, number)?.handle)
    }

    pub fn window_handle(&self, window_name: &str) -> Result<i64, String> {
        Ok(self.window(window_name)?.handle)
    }

    pub fn value(
        &mut self,
        window_name: &str,
        number: u64,
        setting: Option<&str>,
    ) -> Result<String, String> {
        let window = self.window_mut(window_name)?;
        let delim = window.delimiter;
        let control = Self::control_mut(window, number)?;
        match setting {
            None => match control.kind.as_str() {
                "checkbox" | "radio" => Ok(control.checked.to_string()),
                "listbox" | "combobox" | "dropdownlist" | "tab" => {
                    if control.selected_index > 0 {
                        Ok(control
                            .items
                            .get((control.selected_index - 1) as usize)
                            .cloned()
                            .unwrap_or_else(|| control.value.clone()))
                    } else {
                        Ok(control.value.clone())
                    }
                }
                _ => Ok(control.value.clone()),
            },
            Some(text) => {
                match control.kind.as_str() {
                    "checkbox" | "radio" => {
                        if let Ok(state) = text.trim().parse::<i64>() {
                            control.checked = state.clamp(0, 2);
                            control.value = control.checked.to_string();
                        } else {
                            control.caption = text.to_string();
                        }
                    }
                    "listbox" | "combobox" | "dropdownlist" | "tab" => {
                        if let Some(rest) = text.strip_prefix(delim) {
                            let (parsed, chosen) = parse_delimited_items(rest, delim);
                            control.items = parsed;
                            control.selected_index = chosen.unwrap_or(0);
                        } else if text.contains(delim) {
                            let (mut parsed, chosen) = parse_delimited_items(text, delim);
                            let base = control.items.len() as i64;
                            control.items.append(&mut parsed);
                            if let Some(c) = chosen {
                                control.selected_index = base + c;
                            }
                        } else if text.is_empty() {
                            control.items.clear();
                            control.selected_index = 0;
                            control.value.clear();
                        } else {
                            control.items.push(text.to_string());
                        }
                        if control.selected_index > 0 {
                            control.value = control
                                .items
                                .get((control.selected_index - 1) as usize)
                                .cloned()
                                .unwrap_or_default();
                        }
                        control.caption = text.to_string();
                    }
                    "slider" | "progress" | "updown" => {
                        let current = control.value.trim().parse::<i64>().unwrap_or(0);
                        let next = if let Some(delta) = text.trim().strip_prefix('+') {
                            current + delta.parse::<i64>().unwrap_or(0)
                        } else if let Some(delta) = text.trim().strip_prefix('-') {
                            current - delta.parse::<i64>().unwrap_or(0)
                        } else {
                            text.trim().parse::<i64>().unwrap_or(current)
                        };
                        control.value = next.to_string();
                        control.caption = control.value.clone();
                    }
                    _ => {
                        control.value = text.to_string();
                        control.caption = text.to_string();
                    }
                }
                Ok(text.to_string())
            }
        }
    }

    pub fn flag(
        &mut self,
        window_name: &str,
        number: u64,
        what: &str,
        setting: Option<bool>,
    ) -> Result<i64, String> {
        let window = self.window_mut(window_name)?;
        let control = Self::control_mut(window, number)?;
        match what {
            "enabled" => {
                if let Some(on) = setting {
                    control.enabled = on;
                }
                Ok(i64::from(control.enabled))
            }
            "visible" => {
                if let Some(on) = setting {
                    control.visible = on;
                }
                Ok(i64::from(control.visible))
            }
            other => Err(format!("the tree does not carry the {other} of a control.")),
        }
    }

    pub fn set_visible(&mut self, window_name: &str, number: u64, on: bool) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        Self::control_mut(window, number)?.visible = on;
        Ok(())
    }

    pub fn focus(&mut self, window_name: &str, number: u64) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        let _ = Self::control(window, number)?;
        window.focused_control = Some((number - 1) as usize);
        Ok(())
    }

    pub fn focused(&self, window_name: &str) -> Result<String, String> {
        let window = self.window(window_name)?;
        match window.focused_control {
            Some(idx) if idx < window.controls.len() => Self::classnn_of(window, idx as u64 + 1),
            _ => Ok(String::new()),
        }
    }

    pub fn control_pos(
        &self,
        window_name: &str,
        number: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        let window = self.window(window_name)?;
        let control = Self::control(window, number)?;
        Ok((control.x, control.y, control.width, control.height))
    }

    pub fn show(
        &mut self,
        window_name: &str,
        title: &str,
        _activate: bool,
        helper_path: Option<&Path>,
    ) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        if !title.trim().is_empty() {
            window.title = title.to_string();
        }
        window.shown = true;
        window.visible = true;
        // Mirror to a live GTK window when a display and the helper script are present.
        if let Some(path) = helper_path {
            let has_display =
                std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
            if has_display {
                if window.helper.is_none() {
                    if let Ok(mut w) = crate::gui::TheWindow::open(path) {
                        let cmd = format!(
                            "{{\"op\": \"window\", \"title\": {}}}",
                            json_quote(&window.title)
                        );
                        if w.send(&cmd).is_ok() {
                            for ctrl in &window.controls {
                                let add_cmd = format!(
                                    "{{\"op\": \"add\", \"kind\": {}, \"text\": {}}}",
                                    json_quote(helper_kind_for(&ctrl.kind)),
                                    json_quote(&ctrl.caption)
                                );
                                let _ = w.send(&add_cmd);
                            }
                            if !window.menu_json.is_empty() {
                                let _ = w.send(&format!(
                                    "{{\"op\": \"menu-bar\", \"items\": {}}}",
                                    window.menu_json
                                ));
                            }
                            if window.width > 0 && window.height > 0 {
                                let _ = w.send(&format!(
                                    "{{\"op\": \"window-move\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}}}",
                                    window.x, window.y, window.width, window.height
                                ));
                            }
                            let _ = w.send("{\"op\": \"show\"}");
                            window.helper = Some(w);
                        }
                    }
                } else if let Some(w) = window.helper.as_mut() {
                    let _ = w.send(&format!(
                        "{{\"op\": \"title\", \"set\": {}}}",
                        json_quote(&window.title)
                    ));
                    let _ = w.send("{\"op\": \"show\"}");
                }
            }
        }
        Ok(())
    }

    pub fn auto_size(&mut self, window_name: &str) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        let (w, h) = compute_controls_extent(window);
        window.width = w;
        window.height = h;
        if let Some(helper) = window.helper.as_mut() {
            let _ = helper.send(&format!(
                "{{\"op\": \"window-move\", \"x\": null, \"y\": null, \"w\": {}, \"h\": {}}}",
                w, h
            ));
        }
        Ok(())
    }

    pub fn hide(&mut self, window_name: &str) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        window.visible = false;
        if let Some(helper) = window.helper.as_mut() {
            let _ = helper.send("{\"op\": \"hide\"}");
        }
        Ok(())
    }

    pub fn destroy(&mut self, window_name: &str) -> Result<(), String> {
        let Some(mut window) = self.windows.remove(window_name) else {
            return Err(format!("there is no window named {window_name}"));
        };
        if let Some(helper) = window.helper.take() {
            let _ = helper.close();
        }
        Ok(())
    }

    pub fn title(&mut self, window_name: &str, setting: Option<&str>) -> Result<String, String> {
        let window = self.window_mut(window_name)?;
        match setting {
            Some(new_title) => {
                window.title = new_title.to_string();
                if let Some(helper) = window.helper.as_mut() {
                    let _ = helper.send(&format!(
                        "{{\"op\": \"title\", \"set\": {}}}",
                        json_quote(new_title)
                    ));
                }
                Ok(window.title.clone())
            }
            None => Ok(window.title.clone()),
        }
    }

    pub fn option(
        &mut self,
        window_name: &str,
        name: &str,
        value: Option<&str>,
        on: bool,
    ) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        let lower = name.trim().to_ascii_lowercase();
        match lower.as_str() {
            "delimiter" => {
                if let Some(val) = value {
                    if let Some(ch) = val.chars().next() {
                        window.delimiter = ch;
                    }
                } else if !on {
                    window.delimiter = '|';
                }
            }
            "label" => {
                window.label = value.unwrap_or_default().to_string();
            }
            "minsize" => {
                window.min_size = if on {
                    value.and_then(parse_size_pair)
                } else {
                    None
                };
            }
            "maxsize" => {
                window.max_size = if on {
                    value.and_then(parse_size_pair)
                } else {
                    None
                };
            }
            _ => {
                window.options.insert(lower.clone(), on);
                if let Some(helper) = window.helper.as_mut() {
                    let _ = helper.send(&format!(
                        "{{\"op\": \"option\", \"name\": {}, \"on\": {}}}",
                        json_quote(name),
                        on
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn style(
        &mut self,
        window_name: &str,
        extended: bool,
        bits: u32,
        on: bool,
    ) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        let slot = if extended {
            &mut window.ex_style
        } else {
            &mut window.style
        };
        if on {
            *slot |= bits;
        } else {
            *slot &= !bits;
        }
        Ok(())
    }

    pub fn owner(
        &mut self,
        window_name: &str,
        owner: Option<&str>,
        _parent: bool,
    ) -> Result<(), String> {
        if let Some(owner_name) = owner {
            if owner_name == window_name {
                return Err("Invalid or nonexistent owner or parent window.".to_string());
            }
            if !owner_name.is_empty()
                && parse_handle(owner_name).is_none()
                && !self.windows.contains_key(owner_name)
            {
                return Err("Invalid or nonexistent owner or parent window.".to_string());
            }
        }
        let window = self.window_mut(window_name)?;
        window.owner = owner.map(str::to_string);
        Ok(())
    }

    pub fn classnn(&self, window_name: &str, number: u64) -> Result<String, String> {
        let window = self.window(window_name)?;
        Self::classnn_of(window, number)
    }

    pub fn control_name(&self, window_name: &str, number: u64) -> Result<String, String> {
        let window = self.window(window_name)?;
        Ok(Self::control(window, number)?.name.clone())
    }

    pub fn choose(
        &mut self,
        window_name: &str,
        number: u64,
        value: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        let window = self.window_mut(window_name)?;
        let control = Self::control_mut(window, number)?;
        let chosen = if by_text {
            let lower = value.to_ascii_lowercase();
            control
                .items
                .iter()
                .position(|item| item.to_ascii_lowercase() == lower)
                .or_else(|| {
                    control
                        .items
                        .iter()
                        .position(|item| item.to_ascii_lowercase().starts_with(&lower))
                })
                .map(|i| i as i64 + 1)
                .unwrap_or(0)
        } else {
            let idx = value.trim().parse::<i64>().unwrap_or(0);
            if idx >= 1 && (idx as usize) <= control.items.len() {
                idx
            } else {
                0
            }
        };
        control.selected_index = chosen;
        if chosen > 0 {
            control.value = control.items[(chosen - 1) as usize].clone();
        } else {
            control.value.clear();
        }
        Ok(chosen)
    }

    pub fn tab(&mut self, window_name: &str, tab: i64) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        window.current_tab_page = if tab > 0 { Some(tab as usize) } else { None };
        Ok(())
    }

    pub fn name_of_handle(&self, handle: i64) -> Result<String, String> {
        for (name, window) in &self.windows {
            if window.handle == handle {
                return Ok(name.clone());
            }
        }
        Err(format!("there is no window with the handle {handle}"))
    }

    pub fn color(&mut self, window_name: &str, color: &str) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        window.color = if color.trim().is_empty() {
            None
        } else {
            Some(color.trim().to_string())
        };
        Ok(())
    }

    pub fn control_color(&mut self, window_name: &str, color: &str) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        window.control_color = if color.trim().is_empty() {
            None
        } else {
            Some(color.trim().to_string())
        };
        Ok(())
    }

    pub fn margin(&mut self, window_name: &str, x: i64, y: i64) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        window.margin = (x.max(0), y.max(0));
        Ok(())
    }

    pub fn font(&mut self, window_name: &str, options: &str, name: &str) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        if options.trim().is_empty() && name.trim().is_empty() {
            window.font = None;
        } else {
            window.font = Some((options.to_string(), name.to_string()));
        }
        Ok(())
    }

    pub fn control_font(&mut self, window_name: &str, number: u64) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        let current = window.font.clone();
        Self::control_mut(window, number)?.font = current;
        Ok(())
    }

    pub fn menu_bar(
        &mut self,
        window_name: &str,
        menu_name: &str,
        json: &str,
    ) -> Result<(), String> {
        let window = self.window_mut(window_name)?;
        window.menu_name = menu_name.to_string();
        window.menu_json = json.to_string();
        if let Some(helper) = window.helper.as_mut()
            && !json.is_empty() {
                let _ = helper.send(&format!("{{\"op\": \"menu-bar\", \"items\": {json}}}"));
            }
        Ok(())
    }

    pub fn menu_bar_updated(&mut self, menu_name: &str, json: &str) -> Result<(), String> {
        for window in self.windows.values_mut() {
            if window.menu_name.eq_ignore_ascii_case(menu_name) {
                window.menu_json = json.to_string();
                if let Some(helper) = window.helper.as_mut()
                    && !json.is_empty() {
                        let _ =
                            helper.send(&format!("{{\"op\": \"menu-bar\", \"items\": {json}}}"));
                    }
            }
        }
        Ok(())
    }

    pub fn submit(&self, window_name: &str) -> Result<Vec<(String, String)>, String> {
        let window = self.window(window_name)?;
        let mut out = Vec::new();
        for control in &window.controls {
            if control.name.is_empty() {
                continue;
            }
            let val = match control.kind.as_str() {
                "checkbox" | "radio" => control.checked.to_string(),
                "listbox" | "combobox" | "dropdownlist" | "tab" => {
                    if control.selected_index > 0 {
                        control
                            .items
                            .get((control.selected_index - 1) as usize)
                            .cloned()
                            .unwrap_or_else(|| control.value.clone())
                    } else {
                        control.value.clone()
                    }
                }
                _ => control.value.clone(),
            };
            out.push((control.name.clone(), val));
        }
        Ok(out)
    }

    // ---- ListView (`LV_*`) --------------------------------------------------

    pub fn lv_add(&mut self, number: u64, options: &str, cells: &[String]) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        let opts = parse_lv_options(options);
        let col_count = control.lv.columns.len().max(cells.len()).max(1);
        let mut row_cells = vec![String::new(); col_count];
        let start = (opts.start_col.unwrap_or(1).max(1) - 1) as usize;
        for (i, cell) in cells.iter().enumerate() {
            let at = start + i;
            if at >= row_cells.len() {
                row_cells.resize(at + 1, String::new());
            }
            row_cells[at] = cell.clone();
        }
        let row = LvRow {
            cells: row_cells,
            selected: opts.selected.unwrap_or(false),
            focused: opts.focused.unwrap_or(false),
            checked: opts.checked.unwrap_or(false),
            icon: opts.icon,
        };
        if row.focused {
            for existing in &mut control.lv.rows {
                existing.focused = false;
            }
        }
        control.lv.rows.push(row);
        Ok(control.lv.rows.len() as i64)
    }

    pub fn lv_insert(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        let opts = parse_lv_options(options);
        let col_count = control.lv.columns.len().max(cells.len()).max(1);
        let mut row_cells = vec![String::new(); col_count];
        let start = (opts.start_col.unwrap_or(1).max(1) - 1) as usize;
        for (i, cell) in cells.iter().enumerate() {
            let at = start + i;
            if at >= row_cells.len() {
                row_cells.resize(at + 1, String::new());
            }
            row_cells[at] = cell.clone();
        }
        let item = LvRow {
            cells: row_cells,
            selected: opts.selected.unwrap_or(false),
            focused: opts.focused.unwrap_or(false),
            checked: opts.checked.unwrap_or(false),
            icon: opts.icon,
        };
        if item.focused {
            for existing in &mut control.lv.rows {
                existing.focused = false;
            }
        }
        let idx = row.saturating_sub(1).clamp(0, control.lv.rows.len() as i64) as usize;
        control.lv.rows.insert(idx, item);
        Ok(idx as i64 + 1)
    }

    pub fn lv_insertcol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: &str,
    ) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        let existing = control.lv.columns.len() as i64;
        let target = if col < 1 || col > existing + 1 {
            existing + 1
        } else {
            col
        };
        let mut width = 80i64;
        for word in options.split_whitespace() {
            if let Ok(w) = word.parse::<i64>() {
                width = w;
            }
        }
        let idx = (target - 1) as usize;
        control.lv.columns.insert(
            idx,
            LvColumn {
                title: title.to_string(),
                width,
            },
        );
        for row in &mut control.lv.rows {
            if idx <= row.cells.len() {
                row.cells.insert(idx, String::new());
            }
        }
        Ok(target)
    }

    pub fn lv_deletecol(&mut self, number: u64, col: i64) -> Result<bool, String> {
        let control = self.active_control_mut(number)?;
        if col < 1 {
            return Ok(false);
        }
        let idx = (col - 1) as usize;
        if idx >= control.lv.columns.len() {
            return Ok(false);
        }
        control.lv.columns.remove(idx);
        for row in &mut control.lv.rows {
            if idx < row.cells.len() {
                row.cells.remove(idx);
            }
        }
        Ok(true)
    }

    pub fn lv_delete(&mut self, number: u64, row: i64) -> Result<bool, String> {
        let control = self.active_control_mut(number)?;
        if row <= 0 {
            control.lv.rows.clear();
            return Ok(true);
        }
        let idx = (row - 1) as usize;
        if idx < control.lv.rows.len() {
            control.lv.rows.remove(idx);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn lv_count(&mut self, number: u64, mode: &str) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        let mode = mode.trim().to_ascii_lowercase();
        Ok(if mode.is_empty() {
            control.lv.rows.len() as i64
        } else if mode.starts_with('s') {
            control.lv.rows.iter().filter(|r| r.selected).count() as i64
        } else if mode.starts_with("col") {
            control.lv.columns.len() as i64
        } else {
            0
        })
    }

    pub fn lv_next(&mut self, number: u64, start: i64, mode: &str) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        let mode = mode.trim().to_ascii_lowercase();
        let begin = start.max(0) as usize;
        for (idx, row) in control.lv.rows.iter().enumerate().skip(begin) {
            let hit = match mode.as_str() {
                "c" | "checked" => row.checked,
                "f" | "focused" => row.focused,
                _ => row.selected,
            };
            if hit {
                return Ok(idx as i64 + 1);
            }
        }
        Ok(0)
    }

    pub fn lv_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        let control = self.active_control_mut(number)?;
        if row == 0 {
            // Row 0 reads the column header text in AHK v1.
            let cidx = col.max(1) as usize - 1;
            return Ok(control
                .lv
                .columns
                .get(cidx)
                .map(|c| c.title.clone())
                .unwrap_or_default());
        }
        if row < 1 || col < 1 {
            return Ok(String::new());
        }
        Ok(control
            .lv
            .rows
            .get((row - 1) as usize)
            .and_then(|r| r.cells.get((col - 1) as usize))
            .cloned()
            .unwrap_or_default())
    }

    pub fn lv_modify(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<bool, String> {
        let control = self.active_control_mut(number)?;
        let opts = parse_lv_options(options);
        let apply = |target: &mut LvRow| {
            if let Some(s) = opts.selected {
                target.selected = s;
            }
            if let Some(f) = opts.focused {
                target.focused = f;
            }
            if let Some(c) = opts.checked {
                target.checked = c;
            }
            if let Some(icon) = opts.icon {
                target.icon = Some(icon);
            }
            if !cells.is_empty() {
                let start = (opts.start_col.unwrap_or(1).max(1) - 1) as usize;
                for (i, cell) in cells.iter().enumerate() {
                    let at = start + i;
                    if at >= target.cells.len() {
                        target.cells.resize(at + 1, String::new());
                    }
                    target.cells[at] = cell.clone();
                }
            }
        };
        if row == 0 {
            for existing in &mut control.lv.rows {
                apply(existing);
            }
            return Ok(true);
        }
        if row < 1 {
            return Ok(false);
        }
        let idx = (row - 1) as usize;
        if idx >= control.lv.rows.len() {
            return Ok(false);
        }
        if opts.focused == Some(true) {
            for existing in &mut control.lv.rows {
                existing.focused = false;
            }
        }
        apply(&mut control.lv.rows[idx]);
        Ok(true)
    }

    pub fn lv_modifycol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Result<bool, String> {
        let control = self.active_control_mut(number)?;
        if col <= 0 {
            // Auto-size all columns.
            for c in &mut control.lv.columns {
                if c.width <= 0 {
                    c.width = 80;
                }
            }
            return Ok(true);
        }
        let idx = (col - 1) as usize;
        while control.lv.columns.len() <= idx {
            control.lv.columns.push(LvColumn {
                title: String::new(),
                width: 80,
            });
        }
        if let Some(new_title) = title {
            control.lv.columns[idx].title = new_title.to_string();
        }
        let mut sort_dir: Option<bool> = None; // Some(true) = asc, Some(false) = desc
        let mut numeric = false;
        for word in options.split_whitespace() {
            let lower = word.to_ascii_lowercase();
            if let Ok(w) = lower.parse::<i64>() {
                control.lv.columns[idx].width = w;
            } else {
                match lower.as_str() {
                    "sort" => sort_dir = Some(true),
                    "sortdesc" => sort_dir = Some(false),
                    "integer" | "float" => numeric = true,
                    _ => {}
                }
            }
        }
        if let Some(asc) = sort_dir {
            control.lv.rows.sort_by(|a, b| {
                let sa = a.cells.get(idx).map(String::as_str).unwrap_or("");
                let sb = b.cells.get(idx).map(String::as_str).unwrap_or("");
                let ord = if numeric {
                    let fa = sa.trim().parse::<f64>().unwrap_or(0.0);
                    let fb = sb.trim().parse::<f64>().unwrap_or(0.0);
                    fa.total_cmp(&fb)
                } else {
                    sa.to_ascii_lowercase().cmp(&sb.to_ascii_lowercase())
                };
                if asc { ord } else { ord.reverse() }
            });
        }
        Ok(true)
    }

    pub fn lv_setimagelist(&mut self, number: u64, list: i64, large: bool) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        let slot = if large {
            &mut control.lv.large_image_list
        } else {
            &mut control.lv.small_image_list
        };
        let previous = *slot;
        *slot = list;
        Ok(previous)
    }

    pub fn lv_firstvisible(&mut self, number: u64) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        if control.lv.rows.is_empty() {
            Ok(0)
        } else {
            Ok(control.lv.first_visible.max(1))
        }
    }

    // ---- StatusBar (`SB_*`) -------------------------------------------------

    pub fn sb_set_text(
        &mut self,
        window_name: &str,
        number: u64,
        text: &str,
        part: i64,
        _style: i64,
    ) -> Result<bool, String> {
        let Some(window) = self.windows.get_mut(window_name) else {
            return Ok(false);
        };
        let Ok(control) = Self::control_mut(window, number) else {
            return Ok(false);
        };
        let idx = part.max(1) as usize - 1;
        if control.sb.parts.len() <= idx {
            control.sb.parts.resize(idx + 1, String::new());
        }
        control.sb.parts[idx] = text.to_string();
        if idx == 0 {
            control.caption = text.to_string();
            control.value = text.to_string();
        }
        Ok(true)
    }

    pub fn sb_set_parts(
        &mut self,
        window_name: &str,
        number: u64,
        widths: &[i32],
    ) -> Result<i64, String> {
        let Some(window) = self.windows.get_mut(window_name) else {
            return Ok(0);
        };
        let Ok(control) = Self::control_mut(window, number) else {
            return Ok(0);
        };
        control.sb.widths = widths.to_vec();
        let needed = widths.len() + 1;
        if control.sb.parts.len() < needed {
            control.sb.parts.resize(needed, String::new());
        }
        Ok(control.handle)
    }

    // ---- ImageList (`IL_*`) -------------------------------------------------

    pub fn il_create(&mut self, _initial: i32, _grow: i32, large: bool) -> i64 {
        let id = self.next_image_list;
        self.next_image_list += 1;
        self.image_lists.insert(
            id,
            ImageList {
                large,
                images: Vec::new(),
            },
        );
        id
    }

    pub fn il_add(&mut self, list: i64, source: &str, icon_number: i64) -> i64 {
        let Some(il) = self.image_lists.get_mut(&list) else {
            return 0;
        };
        il.images.push((source.to_string(), icon_number));
        il.images.len() as i64
    }

    pub fn il_destroy(&mut self, list: i64) -> bool {
        self.image_lists.remove(&list).is_some()
    }

    // ---- TreeView (`TV_*`) --------------------------------------------------

    pub fn tv_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        if parent != 0 && !control.tv.items.contains_key(&parent) {
            return Ok(0);
        }
        let opts = parse_tv_options(options);
        let id = control.tv.next_id;
        control.tv.next_id += 1;
        let item = TvItem {
            id,
            parent,
            text: text.to_string(),
            children: Vec::new(),
            expanded: opts.expand.unwrap_or(false),
            checked: opts.check.unwrap_or(false),
            bold: opts.bold.unwrap_or(false),
            icon: opts.icon,
        };
        control.tv.items.insert(id, item);
        let siblings = if parent == 0 {
            &mut control.tv.roots
        } else {
            &mut control
                .tv
                .items
                .get_mut(&parent)
                .expect("checked above")
                .children
        };
        if opts.first {
            siblings.insert(0, id);
        } else {
            siblings.push(id);
        }
        if opts.sort {
            let texts: BTreeMap<i64, String> = control
                .tv
                .items
                .iter()
                .map(|(&k, v)| (k, v.text.to_ascii_lowercase()))
                .collect();
            let list = if parent == 0 {
                &mut control.tv.roots
            } else {
                &mut control.tv.items.get_mut(&parent).expect("checked").children
            };
            list.sort_by(|a, b| texts.get(a).cmp(&texts.get(b)));
        }
        if opts.select {
            control.tv.selected = id;
        }
        Ok(id)
    }

    pub fn tv_delete(&mut self, number: u64, item: i64) -> Result<bool, String> {
        let control = self.active_control_mut(number)?;
        if item == 0 {
            control.tv.roots.clear();
            control.tv.items.clear();
            control.tv.selected = 0;
            return Ok(true);
        }
        let Some(parent) = control.tv.items.get(&item).map(|i| i.parent) else {
            return Ok(false);
        };
        if parent == 0 {
            control.tv.roots.retain(|&id| id != item);
        } else if let Some(p) = control.tv.items.get_mut(&parent) {
            p.children.retain(|&id| id != item);
        }
        control.tv.remove_subtree(item);
        Ok(true)
    }

    pub fn tv_count(&mut self, number: u64) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        Ok(control.tv.items.len() as i64)
    }

    pub fn tv_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        let control = self.active_control_mut(number)?;
        Ok(control
            .tv
            .items
            .get(&item)
            .map(|i| i.text.clone())
            .unwrap_or_default())
    }

    pub fn tv_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        let control = self.active_control_mut(number)?;
        let Some(node) = control.tv.items.get(&item) else {
            return Ok(false);
        };
        Ok(match attribute.trim().to_ascii_lowercase().as_str() {
            "e" | "expand" | "expanded" => node.expanded,
            "c" | "check" | "checked" => node.checked,
            "b" | "bold" => node.bold,
            _ => false,
        })
    }

    pub fn tv_child(&mut self, number: u64, parent: i64) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        if parent == 0 {
            return Ok(control.tv.roots.first().copied().unwrap_or(0));
        }
        Ok(control
            .tv
            .items
            .get(&parent)
            .and_then(|i| i.children.first().copied())
            .unwrap_or(0))
    }

    pub fn tv_parent(&mut self, number: u64, item: i64) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        Ok(control.tv.items.get(&item).map(|i| i.parent).unwrap_or(0))
    }

    pub fn tv_next(&mut self, number: u64, item: i64, mode: &str) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        let mode = mode.trim().to_ascii_lowercase();
        if mode.is_empty() {
            // Next sibling at the same level; 0 returns first root.
            if item == 0 {
                return Ok(control.tv.roots.first().copied().unwrap_or(0));
            }
            let Some(parent) = control.tv.items.get(&item).map(|i| i.parent) else {
                return Ok(0);
            };
            let siblings = if parent == 0 {
                &control.tv.roots
            } else {
                match control.tv.items.get(&parent) {
                    Some(p) => &p.children,
                    None => return Ok(0),
                }
            };
            let Some(pos) = siblings.iter().position(|&id| id == item) else {
                return Ok(0);
            };
            return Ok(siblings.get(pos + 1).copied().unwrap_or(0));
        }
        // "Full" or "Checked"/"Check"/"C" walks in preorder.
        let checked_only = matches!(mode.as_str(), "c" | "check" | "checked");
        let order = control.tv.preorder(false);
        let start_idx = if item == 0 {
            0
        } else {
            match order.iter().position(|&id| id == item) {
                Some(pos) => pos + 1,
                None => return Ok(0),
            }
        };
        for &candidate in &order[start_idx..] {
            if !checked_only
                || control
                    .tv
                    .items
                    .get(&candidate)
                    .is_some_and(|n| n.checked)
            {
                return Ok(candidate);
            }
        }
        Ok(0)
    }

    pub fn tv_selection(&mut self, number: u64) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        Ok(control.tv.selected)
    }

    pub fn tv_prev(&mut self, number: u64, item: i64) -> Result<i64, String> {
        let control = self.active_control_mut(number)?;
        if item <= 0 {
            return Ok(0);
        }
        let Some(parent) = control.tv.items.get(&item).map(|i| i.parent) else {
            return Ok(0);
        };
        let siblings = if parent == 0 {
            &control.tv.roots
        } else {
            match control.tv.items.get(&parent) {
                Some(p) => &p.children,
                None => return Ok(0),
            }
        };
        let Some(pos) = siblings.iter().position(|&id| id == item) else {
            return Ok(0);
        };
        Ok(if pos == 0 { 0 } else { siblings[pos - 1] })
    }

    pub fn tv_modify(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<bool, String> {
        let control = self.active_control_mut(number)?;
        if !control.tv.items.contains_key(&item) {
            return Ok(false);
        }
        let opts = parse_tv_options(options);
        if let Some(node) = control.tv.items.get_mut(&item) {
            if let Some(new_text) = text {
                node.text = new_text.to_string();
            }
            if let Some(expand) = opts.expand {
                node.expanded = expand;
            }
            if let Some(check) = opts.check {
                node.checked = check;
            }
            if let Some(bold) = opts.bold {
                node.bold = bold;
            }
            if let Some(icon) = opts.icon {
                node.icon = Some(icon);
            }
        }
        if opts.select {
            control.tv.selected = item;
        }
        if opts.sort {
            let texts: BTreeMap<i64, String> = control
                .tv
                .items
                .iter()
                .map(|(&k, v)| (k, v.text.to_ascii_lowercase()))
                .collect();
            if let Some(node) = control.tv.items.get_mut(&item) {
                node.children.sort_by(|a, b| texts.get(a).cmp(&texts.get(b)));
            }
        }
        Ok(true)
    }
}

// ---- Helpers ----------------------------------------------------------------

fn parse_delimited_items(text: &str, delim: char) -> (Vec<String>, Option<i64>) {
    if text.is_empty() {
        return (Vec::new(), None);
    }
    let mut items = Vec::new();
    let mut chosen = None;
    let parts: Vec<&str> = text.split(delim).collect();
    let mut i = 0;
    while i < parts.len() {
        let part = parts[i];
        if part.is_empty() {
            // Double delimiter chooses the preceding item (`Item1||Item2`).
            if !items.is_empty() {
                chosen = Some(items.len() as i64);
            }
        } else {
            items.push(part.to_string());
        }
        i += 1;
    }
    (items, chosen)
}

fn compute_controls_extent(window: &V1Window) -> (i64, i64) {
    if window.controls.is_empty() {
        return (0, 0);
    }
    let mut max_x = 0i64;
    let mut max_y = 0i64;
    for c in &window.controls {
        if !c.visible {
            continue;
        }
        max_x = max_x.max(c.x + c.width);
        max_y = max_y.max(c.y + c.height);
    }
    (max_x + window.margin.0, max_y + window.margin.1)
}

fn parse_handle(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return i64::from_str_radix(hex, 16).ok();
    }
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>().ok()
}

fn parse_size_pair(text: &str) -> Option<(i64, i64)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some((w, h)) = text.split_once('x').or_else(|| text.split_once('X')) {
        let w = w.trim().parse::<i64>().unwrap_or(0);
        let h = h.trim().parse::<i64>().unwrap_or(0);
        Some((w, h))
    } else if let Ok(w) = text.parse::<i64>() {
        Some((w, 0))
    } else {
        None
    }
}

#[derive(Default)]
struct LvRowOpts {
    selected: Option<bool>,
    focused: Option<bool>,
    checked: Option<bool>,
    icon: Option<i64>,
    start_col: Option<i64>,
}

fn parse_lv_options(options: &str) -> LvRowOpts {
    let mut out = LvRowOpts::default();
    for word in options.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        let (name, on) = match lower.strip_prefix('-') {
            Some(rest) => (rest, false),
            None => (lower.strip_prefix('+').unwrap_or(lower.as_str()), true),
        };
        match name {
            "select" => out.selected = Some(on),
            "focus" => out.focused = Some(on),
            "check" => out.checked = Some(on),
            _ => {
                if let Some(n) = name.strip_prefix("icon").and_then(|s| s.parse::<i64>().ok()) {
                    out.icon = Some(n);
                } else if let Some(n) =
                    name.strip_prefix("col").and_then(|s| s.parse::<i64>().ok())
                {
                    out.start_col = Some(n);
                }
            }
        }
    }
    out
}

#[derive(Default)]
struct TvItemOpts {
    select: bool,
    expand: Option<bool>,
    check: Option<bool>,
    bold: Option<bool>,
    icon: Option<i64>,
    first: bool,
    sort: bool,
}

fn parse_tv_options(options: &str) -> TvItemOpts {
    let mut out = TvItemOpts::default();
    for word in options.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        let (name, on) = match lower.strip_prefix('-') {
            Some(rest) => (rest, false),
            None => (lower.strip_prefix('+').unwrap_or(lower.as_str()), true),
        };
        match name {
            "select" => out.select = on,
            "expand" => out.expand = Some(on),
            "check" => out.check = Some(on),
            "bold" => out.bold = Some(on),
            "first" => out.first = on,
            "sort" => out.sort = on,
            _ => {
                if let Some(n) = name.strip_prefix("icon").and_then(|s| s.parse::<i64>().ok()) {
                    out.icon = Some(n);
                }
            }
        }
    }
    out
}

fn json_quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_gui_window_controls_layout_and_submit() {
        let mut gui = V1GuiState::new();
        gui.open("Main", "My Title").unwrap();
        assert!(gui.is_open("Main"));
        assert_eq!(gui.title("Main", None).unwrap(), "My Title");
        assert_eq!(gui.number_of("Main").unwrap(), 1);

        let (e_num, e_cls) = gui
            .add("Main", "Edit", "UserName", "Alice", TheStyleOfTheV1::default())
            .unwrap();
        assert_eq!((e_num, e_cls.as_str()), (1, "Edit1"));
        gui.place(
            "Main",
            e_num,
            ThePlaceOfTheV1 {
                x: Some(TheCoordinate::Absolute(10)),
                y: Some(TheCoordinate::Absolute(20)),
                width: Some(TheSize::Absolute(120)),
                height: Some(TheSize::Absolute(24)),
                rows: None,
                section: true,
                auto_pos: Default::default(),
            },
        )
        .unwrap();
        assert_eq!(gui.control_pos("Main", e_num).unwrap(), (10, 20, 120, 24));

        let chk_style = TheStyleOfTheV1 {
            checked: Some(1),
            ..Default::default()
        };
        let (c_num, c_cls) = gui
            .add("Main", "CheckBox", "Agree", "I agree", chk_style)
            .unwrap();
        assert_eq!((c_num, c_cls.as_str()), (2, "Button1"));
        assert_eq!(gui.value("Main", c_num, None).unwrap(), "1");
        assert_eq!(gui.caption("Main", c_num).unwrap(), "I agree");

        let (d_num, _) = gui
            .add(
                "Main",
                "DropDownList",
                "Color",
                "Red|Green||Blue",
                TheStyleOfTheV1::default(),
            )
            .unwrap();
        assert_eq!(gui.value("Main", d_num, None).unwrap(), "Green");
        assert_eq!(gui.choose("Main", d_num, "Blue", true).unwrap(), 3);
        assert_eq!(gui.value("Main", d_num, None).unwrap(), "Blue");

        assert_eq!(gui.number_named("Main", "UserName").unwrap(), 1);
        assert_eq!(gui.number_named("Main", "Button1").unwrap(), 2);

        let submitted = gui.submit("Main").unwrap();
        assert_eq!(
            submitted,
            vec![
                ("UserName".to_string(), "Alice".to_string()),
                ("Agree".to_string(), "1".to_string()),
                ("Color".to_string(), "Blue".to_string()),
            ]
        );

        let hwnd = gui.window_handle("Main").unwrap();
        assert_eq!(gui.name_of_handle(hwnd).unwrap(), "Main");
        gui.destroy("Main").unwrap();
        assert!(!gui.is_open("Main"));
    }

    #[test]
    fn v1_listview_treeview_imagelist_and_statusbar() {
        let mut gui = V1GuiState::new();
        gui.open("1", "Lists").unwrap();
        gui.use_window("1");

        // ListView
        let (lv, _) = gui
            .add("1", "ListView", "MyLV", "Name|Score", TheStyleOfTheV1::default())
            .unwrap();
        assert_eq!(gui.lv_count(lv, "Column").unwrap(), 2);
        assert_eq!(gui.lv_count(lv, "Col").unwrap(), 2);
        assert_eq!(gui.lv_count(lv, "C").unwrap(), 0);
        let r1 = gui
            .lv_add(lv, "Select", &["Bob".to_string(), "10".to_string()])
            .unwrap();
        let r2 = gui
            .lv_add(lv, "Check", &["Ana".to_string(), "30".to_string()])
            .unwrap();
        assert_eq!((r1, r2), (1, 2));
        assert_eq!(gui.lv_count(lv, "").unwrap(), 2);
        assert_eq!(gui.lv_count(lv, "Selected").unwrap(), 1);
        assert_eq!(gui.lv_count(lv, "S").unwrap(), 1);
        assert_eq!(gui.lv_next(lv, 0, "").unwrap(), 1);
        assert_eq!(gui.lv_next(lv, 0, "Checked").unwrap(), 2);
        assert_eq!(gui.lv_text(lv, 2, 1).unwrap(), "Ana");
        assert!(gui.lv_modifycol(lv, 1, "Sort", Some("Player")).unwrap());
        assert_eq!(gui.lv_text(lv, 0, 1).unwrap(), "Player");
        assert_eq!(gui.lv_text(lv, 1, 1).unwrap(), "Ana");
        assert!(gui.lv_delete(lv, 1).unwrap());
        assert_eq!(gui.lv_count(lv, "").unwrap(), 1);

        // ImageList
        let il = gui.il_create(4, 2, false);
        assert_eq!(gui.il_add(il, "icon.png", 1), 1);
        assert_eq!(gui.lv_setimagelist(lv, il, false).unwrap(), 0);
        assert!(gui.il_destroy(il));
        assert!(!gui.il_destroy(il));

        // TreeView
        let (tv, _) = gui
            .add("1", "TreeView", "MyTV", "", TheStyleOfTheV1::default())
            .unwrap();
        let root = gui.tv_add(tv, "Root", 0, "Expand Select").unwrap();
        let child = gui.tv_add(tv, "Child", root, "Check Bold").unwrap();
        assert_eq!(gui.tv_count(tv).unwrap(), 2);
        assert_eq!(gui.tv_selection(tv).unwrap(), root);
        assert_eq!(gui.tv_child(tv, root).unwrap(), child);
        assert_eq!(gui.tv_parent(tv, child).unwrap(), root);
        assert!(gui.tv_get(tv, child, "Checked").unwrap());
        assert!(gui.tv_get(tv, child, "Bold").unwrap());
        assert_eq!(gui.tv_next(tv, 0, "Checked").unwrap(), child);
        assert!(gui.tv_modify(tv, child, "-Check", Some("Leaf")).unwrap());
        assert_eq!(gui.tv_text(tv, child).unwrap(), "Leaf");
        assert!(!gui.tv_get(tv, child, "Checked").unwrap());
        assert!(gui.tv_delete(tv, root).unwrap());
        assert_eq!(gui.tv_count(tv).unwrap(), 0);

        // StatusBar
        let (sb, _) = gui
            .add("1", "StatusBar", "", "Ready", TheStyleOfTheV1::default())
            .unwrap();
        assert_ne!(gui.sb_set_parts("1", sb, &[100, 200]).unwrap(), 0);
        assert!(gui.sb_set_text("1", sb, "Running", 2, 0).unwrap());
    }

    /// The flow of the controls of a window: the control that follows one is
    /// under it, with the gap of the window between the two.
    ///
    /// Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`): a window
    /// with a text, an edit and a button puts them one under the other, and
    /// the gap between them is the vertical margin of the window.
    #[test]
    fn v1_gui_flow_stacks_the_controls_under_the_one_before() {
        let mut gui = V1GuiState::new();
        gui.open("Main", "Flow").unwrap();
        let margin = gui.windows.get("Main").unwrap().margin;

        let (text, _) = gui
            .add("Main", "Text", "", "hello", TheStyleOfTheV1::default())
            .unwrap();
        let (edit, _) = gui
            .add("Main", "Edit", "", "the text", TheStyleOfTheV1::default())
            .unwrap();
        let (button, _) = gui
            .add("Main", "Button", "", "OK", TheStyleOfTheV1::default())
            .unwrap();

        // The first control of a window is at the margin of the window.
        let (tx, ty, _, th) = gui.control_pos("Main", text).unwrap();
        assert_eq!((tx, ty), (margin.0, margin.1));
        assert_eq!(gui.control_pos("Main", text).unwrap(), (10, 8, 43, 18));

        // The second control is under the first one, with the gap of the
        // window between the two.
        let (ex, ey, _, eh) = gui.control_pos("Main", edit).unwrap();
        assert_eq!(ex, tx);
        assert_eq!(ey - (ty + th), margin.1);
        assert!(ey > ty);
        assert_eq!(gui.control_pos("Main", edit).unwrap(), (10, 34, 160, 24));

        // The third control is under the second one, with the same gap.
        let (bx, by, _, _) = gui.control_pos("Main", button).unwrap();
        assert_eq!(bx, tx);
        assert_eq!(by - (ey + eh), margin.1);
        assert!(by > ey);
        assert_eq!(gui.control_pos("Main", button).unwrap(), (10, 66, 75, 24));
    }

    /// Two text controls are farther apart than the other controls.
    ///
    /// Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`): two text
    /// controls one under the other are 8 pixels farther apart than the gap
    /// of the window.
    #[test]
    fn v1_gui_flow_leaves_the_extra_space_between_two_texts() {
        let mut gui = V1GuiState::new();
        gui.open("Main", "Flow").unwrap();
        let margin = gui.windows.get("Main").unwrap().margin;

        let (first, _) = gui
            .add("Main", "Text", "", "hello", TheStyleOfTheV1::default())
            .unwrap();
        let (second, _) = gui
            .add("Main", "Text", "", "world", TheStyleOfTheV1::default())
            .unwrap();
        let (third, _) = gui
            .add("Main", "Edit", "", "the text", TheStyleOfTheV1::default())
            .unwrap();

        let (_, fy, _, fh) = gui.control_pos("Main", first).unwrap();
        let (_, sy, _, _) = gui.control_pos("Main", second).unwrap();
        assert_eq!(sy - (fy + fh), margin.1 + THE_SPACE_BETWEEN_TWO_TEXTS);
        assert_eq!(gui.control_pos("Main", second).unwrap(), (10, 42, 43, 18));

        // The text that follows an edit is not farther away than the gap.
        let (_, ty, _, th) = gui.control_pos("Main", second).unwrap();
        let (_, ey, _, _) = gui.control_pos("Main", third).unwrap();
        assert_eq!(ey - (ty + th), margin.1);
        assert_eq!(gui.control_pos("Main", third).unwrap(), (10, 68, 160, 24));
    }

    /// The options of a control win over the flow, and the flow goes on under
    /// the control that they moved.
    ///
    /// Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`): the
    /// control that follows a moved control is under it, and the `x` of a
    /// control whose options do not name one is the `x` of the control
    /// before it.
    #[test]
    fn v1_gui_options_win_over_the_flow() {
        let mut gui = V1GuiState::new();
        gui.open("Main", "Flow").unwrap();
        let margin = gui.windows.get("Main").unwrap().margin;

        let (text, _) = gui
            .add("Main", "Text", "", "hello", TheStyleOfTheV1::default())
            .unwrap();
        let (edit, _) = gui
            .add("Main", "Edit", "", "the text", TheStyleOfTheV1::default())
            .unwrap();
        let (tx, ty, tw, th) = gui.control_pos("Main", text).unwrap();

        // `x50 y30` puts the control where the options of it say.
        gui.place(
            "Main",
            edit,
            ThePlaceOfTheV1 {
                x: Some(TheCoordinate::Absolute(50)),
                y: Some(TheCoordinate::Absolute(30)),
                width: None,
                height: None,
                rows: None,
                section: false,
                auto_pos: Default::default(),
            },
        )
        .unwrap();
        assert_eq!(gui.control_pos("Main", edit).unwrap(), (50, 30, 160, 24));

        // The control that follows it is under it, and its `x` is its `x`.
        let (button, _) = gui
            .add("Main", "Button", "", "OK", TheStyleOfTheV1::default())
            .unwrap();
        let (bx, by, _, bh) = gui.control_pos("Main", button).unwrap();
        assert_eq!(bx, 50);
        assert_eq!(by - (30 + 24), margin.1);

        // `x+10 y+10` puts the control at the edge of the one before it.
        let (relative, _) = gui
            .add("Main", "Button", "", "OK", TheStyleOfTheV1::default())
            .unwrap();
        gui.place(
            "Main",
            relative,
            ThePlaceOfTheV1 {
                x: Some(TheCoordinate::AfterThePrevious(10)),
                y: Some(TheCoordinate::AfterThePrevious(10)),
                width: None,
                height: None,
                rows: None,
                section: false,
                auto_pos: Default::default(),
            },
        )
        .unwrap();
        let (rx, ry, _, _) = gui.control_pos("Main", relative).unwrap();
        assert_eq!(rx, bx + 75 + 10);
        assert_eq!(ry, by + bh + 10);

        // `xp+10 yp+10` puts the control at the place of the one before it.
        let (from_the_previous, _) = gui
            .add("Main", "Button", "", "OK", TheStyleOfTheV1::default())
            .unwrap();
        gui.place(
            "Main",
            from_the_previous,
            ThePlaceOfTheV1 {
                x: Some(TheCoordinate::FromThePrevious(10)),
                y: Some(TheCoordinate::FromThePrevious(10)),
                width: None,
                height: None,
                rows: None,
                section: false,
                auto_pos: Default::default(),
            },
        )
        .unwrap();
        assert_eq!(
            gui.control_pos("Main", from_the_previous).unwrap(),
            (rx + 10, ry + 10, 75, 24)
        );

        // The first control is at the margin of the window.
        assert_eq!((tx, ty), (margin.0, margin.1));
        assert_eq!(tw, 43);
        assert_eq!(th, 18);
    }

    /// A control that is added after the window was shown keeps the flow.
    ///
    /// Measured on the binary of v1.1.37.02 (`AutoHotkeyU64.exe`): the
    /// control that is added after the `Gui, Show` is under the control that
    /// was added before it.
    #[test]
    fn v1_gui_flow_goes_on_after_the_window_was_shown() {
        let mut gui = V1GuiState::new();
        gui.open("Main", "Flow").unwrap();
        let margin = gui.windows.get("Main").unwrap().margin;

        let (text, _) = gui
            .add("Main", "Text", "", "hello", TheStyleOfTheV1::default())
            .unwrap();
        gui.show("Main", "Flow", true, None).unwrap();
        let (button, _) = gui
            .add("Main", "Button", "", "OK", TheStyleOfTheV1::default())
            .unwrap();

        let (_, ty, _, th) = gui.control_pos("Main", text).unwrap();
        let (bx, by, _, _) = gui.control_pos("Main", button).unwrap();
        assert_eq!(bx, margin.0);
        assert_eq!(by - (ty + th), margin.1);
    }

    /// A control whose options name a place in one direction and not in the
    /// other goes to the next column or to the next row of the window.
    ///
    /// Measured on the binary of the v1.1.37.02 (`AutoHotkeyU64.exe`): in a
    /// window with two texts above it, the `Edit` with the options `y6` is
    /// at "75, 6" -- the column starts at the right edge that the texts
    /// reach (65) plus the margin of the window (10) -- and the `Button`
    /// with the options `x10` is at "10, 52" -- the row starts at the
    /// bottom that the controls reach (46) plus the margin of the window
    /// (6).
    #[test]
    fn v1_gui_a_place_in_one_direction_goes_to_the_next_column_or_row() {
        let mut gui = V1GuiState::new();
        gui.open("Main", "Flow").unwrap();
        let margin = gui.windows.get("Main").unwrap().margin;

        let (first, _) = gui
            .add("Main", "Text", "", "hello", TheStyleOfTheV1::default())
            .unwrap();
        let (second, _) = gui
            .add("Main", "Text", "", "world", TheStyleOfTheV1::default())
            .unwrap();
        let (edit, _) = gui
            .add("Main", "Edit", "", "the text", TheStyleOfTheV1::default())
            .unwrap();
        let (button, _) = gui
            .add("Main", "Button", "", "OK", TheStyleOfTheV1::default())
            .unwrap();

        // The right edge that the two texts reach.
        let (fx, _, fw, _) = gui.control_pos("Main", first).unwrap();
        let (sx, _, sw, _) = gui.control_pos("Main", second).unwrap();
        let right = fx.max(sx) + fw.max(sw);

        // The bottom that the two texts reach.
        let (_, fy, _, fh) = gui.control_pos("Main", first).unwrap();
        let (_, sy, _, sh) = gui.control_pos("Main", second).unwrap();
        let down = (fy + fh).max(sy + sh);

        // The `y6` of the edit: the column of the window, at the height that
        // the options name.
        gui.place(
            "Main",
            edit,
            ThePlaceOfTheV1 {
                x: None,
                y: Some(TheCoordinate::Absolute(6)),
                width: None,
                height: None,
                rows: None,
                section: false,
                auto_pos: Default::default(),
            },
        )
        .unwrap();
        assert_eq!(gui.control_pos("Main", edit).unwrap().0, right + margin.0);
        assert_eq!(gui.control_pos("Main", edit).unwrap().1, 6);

        // The `x10` of the button: the row of the window, at the width that
        // the options name.
        gui.place(
            "Main",
            button,
            ThePlaceOfTheV1 {
                x: Some(TheCoordinate::Absolute(10)),
                y: None,
                width: None,
                height: None,
                rows: None,
                section: false,
                auto_pos: Default::default(),
            },
        )
        .unwrap();
        assert_eq!(gui.control_pos("Main", button).unwrap().0, 10);
        assert_eq!(gui.control_pos("Main", button).unwrap().1, down + margin.1);
    }
}
