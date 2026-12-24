//! The window of a script, drawn by the helper, over a pipe.
//!
//! The language crate does no I/O and holds no toolkit, so a window of the
//! runtime is drawn by a program of its own -- `helper/ahk-gui.py` -- and this
//! is the pipe to it. One line of JSON in, one line of JSON out:
//!
//! ```text
//! in   {"op": "window", "title": "ahk-gui-probe"}
//! out  {"ok": true}
//! in   {"op": "add", "kind": "Edit", "text": "the field"}
//! out  {"ok": true, "id": 1, "classnn": "Edit1"}
//! in   {"op": "title"}
//! out  {"ok": true, "title": "ahk-gui-probe"}
//! in   {"op": "title", "set": "renamed"}
//! out  {"ok": true, "title": "renamed"}
//! in   {"op": "destroy"}
//! out  {"ok": true}
//! ```
//!
//! # Why a helper and not a binding
//!
//! The tree already reaches the desktop by running the tools of the box --
//! `grim`, `zenity`, `busctl`, `df` -- and a toolkit is the same kind of thing. A
//! binding would put GTK inside the runner and a `Gtk.main` loop inside a runtime
//! that deliberately has neither, and would commit the tree to GTK for good. The
//! helper keeps the language crate free of both, and it is one file.
//!
//! # The path of the helper is the caller's
//!
//! `open` takes it, so that this module does not guess where a file of the tree
//! is at run time. The convention of the tree is `helper/` beside the sources
//! (the raven's helper is there too), and the caller that knows its own layout
//! is the one that should say.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[derive(Debug, Clone)]
struct HeadlessLvRow {
    cells: Vec<String>,
    selected: bool,
    checked: bool,
    focused: bool,
}

#[derive(Debug, Clone)]
struct HeadlessTvItem {
    id: i64,
    parent: i64,
    text: String,
    expanded: bool,
    checked: bool,
    bold: bool,
}

#[derive(Debug, Clone)]
struct HeadlessControl {
    id: u64,
    kind: String,
    classnn: String,
    value: String,
    second_value: String,
    checked: i64,
    enabled: bool,
    visible: bool,
    items: Vec<String>,
    selected: i64,
    is_multi: bool,
    group_id: usize,
    selected_multi: Vec<i64>,
    lv_cols: Vec<String>,
    lv_rows: Vec<HeadlessLvRow>,
    tv_next_id: i64,
    tv_items: Vec<HeadlessTvItem>,
    tv_selected: i64,
    font: String,
}

#[derive(Debug)]
struct HeadlessGui {
    title: String,
    next_id: u64,
    tip_no: i64,
    controls: Vec<HeadlessControl>,
    opacity: Option<i64>,
    focused_classnn: String,
    next_radio_group: usize,
    last_radio_group: Option<usize>,
    back_color: Option<String>,
    margin_x: i64,
    margin_y: i64,
    visible: bool,
    geometry: (i64, i64, i64, i64),
}

impl HeadlessGui {
    fn new() -> Self {
        Self {
            title: String::new(),
            next_id: 1,
            tip_no: 0,
            controls: Vec::new(),
            opacity: None,
            focused_classnn: String::new(),
            next_radio_group: 0,
            last_radio_group: None,
            back_color: None,
            margin_x: 12,
            margin_y: 6,
            visible: false,
            geometry: (0, 0, 320, 180),
        }
    }

    fn json_quote(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        ahk::json::write_text(&mut out, s);
        out
    }

    fn class_prefix(kind: &str) -> &str {
        match kind.to_ascii_lowercase().as_str() {
            "edit" | "hotkey" => "Edit",
            "text" | "link" | "pic" | "picture" => "Static",
            "button" | "checkbox" | "radio" | "groupbox" => "Button",
            "combobox" | "dropdownlist" | "ddl" => "ComboBox",
            "listbox" => "ListBox",
            "listview" => "SysListView32",
            "treeview" => "SysTreeView32",
            "tab" | "tab2" | "tab3" => "SysTabControl32",
            "updown" => "msctls_updown32",
            "progress" => "msctls_progress32",
            "slider" => "msctls_trackbar32",
            "datetime" => "SysDateTimePick32",
            "monthcal" => "SysMonthCal32",
            "statusbar" => "msctls_statusbar32",
            _ => kind,
        }
    }

    fn control_mut(&mut self, id: u64) -> Option<&mut HeadlessControl> {
        self.controls.iter_mut().find(|c| c.id == id)
    }

    fn control(&self, id: u64) -> Option<&HeadlessControl> {
        self.controls.iter().find(|c| c.id == id)
    }

    fn handle(&mut self, command: &str) -> String {
        let Ok(parsed) = ahk::json::read(command) else {
            return "{\"ok\": false, \"error\": \"invalid command JSON\"}".to_string();
        };
        let op = parsed.field_text("op").unwrap_or("");
        let id_arg = parsed.get("id").and_then(ahk::json::Read::as_i64).unwrap_or(0) as u64;
        match op {
            "window" => {
                self.title = parsed.field_text("title").unwrap_or("").to_string();
                self.controls.clear();
                self.next_id = 1;
                self.focused_classnn.clear();
                self.next_radio_group = 0;
                self.last_radio_group = None;
                self.back_color = None;
                self.margin_x = 12;
                self.margin_y = 6;
                self.visible = false;
                self.geometry = (0, 0, 320, 180);
                "{\"ok\": true}".to_string()
            }
            "add" => {
                let kind = parsed.field_text("kind").unwrap_or("Static");
                let text = parsed.field_text("text").unwrap_or("").to_string();
                let from_options = parsed
                    .get("from_options")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                let is_multi = parsed
                    .get("multi")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                let group = parsed
                    .get("group")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                let disabled = parsed
                    .get("disabled")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                let hidden = parsed
                    .get("hidden")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                let checked_opt = parsed.get("checked").and_then(ahk::json::Read::as_i64);
                let choose_opt = parsed.get("choose").and_then(ahk::json::Read::as_i64);

                let prefix = Self::class_prefix(kind);
                let count = self
                    .controls
                    .iter()
                    .filter(|c| Self::class_prefix(&c.kind).eq_ignore_ascii_case(prefix))
                    .count()
                    + 1;
                let classnn = format!("{prefix}{count}");
                let id = self.next_id;
                self.next_id += 1;
                if self.focused_classnn.is_empty() {
                    self.focused_classnn = classnn.clone();
                }

                let lower_kind = kind.to_ascii_lowercase();
                let group_id = if lower_kind == "radio" {
                    if group || self.last_radio_group.is_none() {
                        self.next_radio_group += 1;
                        self.last_radio_group = Some(self.next_radio_group);
                    }
                    self.last_radio_group.unwrap_or(0)
                } else {
                    self.last_radio_group = None;
                    0
                };

                let checked = match checked_opt {
                    Some(2) if lower_kind == "checkbox" => -1,
                    Some(v) => v,
                    None => 0,
                };
                if lower_kind == "radio" && checked == 1 {
                    for ctrl in &mut self.controls {
                        if ctrl.kind.eq_ignore_ascii_case("radio") && ctrl.group_id == group_id {
                            ctrl.checked = 0;
                        }
                    }
                }

                let mut items = Vec::new();
                if matches!(
                    lower_kind.as_str(),
                    "combobox" | "dropdownlist" | "ddl" | "listbox" | "tab" | "tab2" | "tab3"
                ) && !text.is_empty()
                {
                    let sep = if text.contains('\n') { '\n' } else { '|' };
                    items = text
                        .split(sep)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                }

                let mut selected = if matches!(lower_kind.as_str(), "tab" | "tab2" | "tab3") {
                    if items.is_empty() { 0 } else { 1 }
                } else {
                    0
                };
                let mut selected_multi = Vec::new();
                let mut value = text.clone();
                if let Some(c) = choose_opt
                    && c > 0
                    && (c as usize) <= items.len()
                {
                    if is_multi {
                        selected_multi.push(c);
                        selected = c;
                    } else {
                        selected = c;
                    }
                    if let Some(chosen) = items.get((c - 1) as usize) {
                        value = chosen.clone();
                    }
                } else if is_multi {
                    value.clear();
                }

                let lv_cols = if lower_kind == "listview" && !from_options && !text.is_empty() {
                    text.lines()
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect()
                } else {
                    Vec::new()
                };

                self.controls.push(HeadlessControl {
                    id,
                    kind: kind.to_string(),
                    classnn: classnn.clone(),
                    value,
                    second_value: String::new(),
                    checked,
                    enabled: !disabled,
                    visible: !hidden,
                    items,
                    selected,
                    is_multi,
                    group_id,
                    selected_multi,
                    lv_cols,
                    lv_rows: Vec::new(),
                    tv_next_id: 1,
                    tv_items: Vec::new(),
                    tv_selected: 0,
                    font: String::new(),
                });
                format!(
                    "{{\"ok\": true, \"id\": {}, \"classnn\": {}}}",
                    id,
                    Self::json_quote(&classnn)
                )
            }
            "title" => {
                if let Some(new_title) = parsed.field_text("set") {
                    self.title = new_title.to_string();
                }
                format!(
                    "{{\"ok\": true, \"title\": {}}}",
                    Self::json_quote(&self.title)
                )
            }
            "value" => {
                let setting = parsed.field_text("text").map(str::to_string);
                let Some(idx) = self.controls.iter().position(|c| c.id == id_arg) else {
                    return "{\"ok\": false, \"error\": \"no such control\"}".to_string();
                };
                let kind_low = self.controls[idx].kind.to_ascii_lowercase();
                if matches!(kind_low.as_str(), "tab" | "tab2" | "tab3") {
                    if let Some(v) = setting {
                        let page = v.trim().parse::<i64>().unwrap_or(0);
                        let pages = self.controls[idx].items.len() as i64;
                        if page < 1 || page > pages {
                            return "{\"ok\": false, \"error\": \"Invalid value.\"}".to_string();
                        }
                        self.controls[idx].selected = page;
                        return format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&v));
                    }
                    let page = self.controls[idx].selected.max(1);
                    return format!("{{\"ok\": true, \"value\": \"{page}\"}}");
                }
                if matches!(kind_low.as_str(), "checkbox" | "radio") {
                    if let Some(v) = setting {
                        if v == "0" {
                            self.controls[idx].checked = 0;
                            return "{\"ok\": true, \"value\": \"0\"}".to_string();
                        }
                        if v == "1" {
                            self.controls[idx].checked = 1;
                            if kind_low == "radio" {
                                let gid = self.controls[idx].group_id;
                                for (i, ctrl) in self.controls.iter_mut().enumerate() {
                                    if i != idx
                                        && ctrl.kind.eq_ignore_ascii_case("radio")
                                        && ctrl.group_id == gid
                                    {
                                        ctrl.checked = 0;
                                    }
                                }
                            }
                            return "{\"ok\": true, \"value\": \"1\"}".to_string();
                        }
                        if v == "-1" && kind_low == "checkbox" {
                            self.controls[idx].checked = -1;
                            return "{\"ok\": true, \"value\": \"-1\"}".to_string();
                        }
                        self.controls[idx].value = v;
                    }
                    return format!(
                        "{{\"ok\": true, \"value\": {}}}",
                        Self::json_quote(&self.controls[idx].value)
                    );
                }
                if self.controls[idx].is_multi && setting.is_none() {
                    let texts: Vec<&str> = self.controls[idx]
                        .selected_multi
                        .iter()
                        .filter_map(|&n| self.controls[idx].items.get((n - 1) as usize))
                        .map(String::as_str)
                        .collect();
                    let joined = texts.join("|");
                    return format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&joined));
                }
                if let Some(v) = setting {
                    self.controls[idx].value = v;
                }
                format!(
                    "{{\"ok\": true, \"value\": {}}}",
                    Self::json_quote(&self.controls[idx].value)
                )
            }
            "second-value" => {
                let setting = parsed.field_text("text").map(str::to_string);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if let Some(v) = setting {
                        ctrl.second_value = v;
                    }
                    format!(
                        "{{\"ok\": true, \"value\": {}}}",
                        Self::json_quote(&ctrl.second_value)
                    )
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "tooltip" => {
                self.tip_no += 1;
                format!("{{\"ok\": true, \"value\": {}}}", self.tip_no)
            }
            "scale" => "{\"ok\": true, \"value\": 1}".to_string(),
            "controls" => {
                let joined = self
                    .controls
                    .iter()
                    .map(|c| c.classnn.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&joined))
            }
            "all-text" => {
                let joined = self
                    .controls
                    .iter()
                    .map(|c| c.value.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&joined))
            }
            "opacity" => {
                if let Some(on) = parsed.get("on").and_then(ahk::json::Read::as_i64) {
                    self.opacity = Some(on);
                }
                match self.opacity {
                    Some(v) => format!("{{\"ok\": true, \"value\": {v}}}"),
                    None => "{\"ok\": true, \"value\": null}".to_string(),
                }
            }
            "flag" | "checked" => {
                let on = parsed.get("on").and_then(ahk::json::Read::as_bool);
                let val_set = parsed.get("value").and_then(ahk::json::Read::as_i64);
                let name = parsed.field_text("name").unwrap_or("");
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if name.eq_ignore_ascii_case("enabled") || name.eq_ignore_ascii_case("disabled") {
                        if let Some(b) = on {
                            ctrl.enabled = if name.eq_ignore_ascii_case("disabled") {
                                !b
                            } else {
                                b
                            };
                        }
                        let v = if name.eq_ignore_ascii_case("disabled") {
                            i64::from(!ctrl.enabled)
                        } else {
                            i64::from(ctrl.enabled)
                        };
                        return format!("{{\"ok\": true, \"value\": {v}}}");
                    }
                    if name.eq_ignore_ascii_case("visible") {
                        if let Some(b) = on {
                            ctrl.visible = b;
                        }
                        return format!("{{\"ok\": true, \"value\": {}}}", i64::from(ctrl.visible));
                    }
                    if let Some(b) = on {
                        ctrl.checked = i64::from(b);
                    } else if let Some(v) = val_set {
                        ctrl.checked = v;
                    }
                    let checked_val = ctrl.checked;
                    let is_radio = ctrl.kind.eq_ignore_ascii_case("radio");
                    let gid = ctrl.group_id;
                    if is_radio && checked_val == 1 {
                        for other in &mut self.controls {
                            if other.id != id_arg
                                && other.kind.eq_ignore_ascii_case("radio")
                                && other.group_id == gid
                            {
                                other.checked = 0;
                            }
                        }
                    }
                    format!("{{\"ok\": true, \"value\": {checked_val}}}")
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "combo-add" => {
                let text = parsed.field_text("text").unwrap_or("").to_string();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    ctrl.items.push(text);
                    "{\"ok\": true}".to_string()
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "combo-items" => {
                if let Some(ctrl) = self.control(id_arg) {
                    let joined = ctrl.items.join("\n");
                    format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&joined))
                } else {
                    "{\"ok\": true, \"value\": \"\"}".to_string()
                }
            }
            "control-items" => {
                if let Some(ctrl) = self.control(id_arg)
                    && !ctrl.items.is_empty()
                {
                    let joined = ctrl.items.join("\n");
                    format!(
                        "{{\"ok\": true, \"value\": {}, \"count\": {}}}",
                        Self::json_quote(&joined),
                        ctrl.items.len()
                    )
                } else {
                    "{\"ok\": true, \"value\": \"\", \"count\": 0}".to_string()
                }
            }
            "combo-choice" | "control-choice" => {
                if let Some(ctrl) = self.control(id_arg) {
                    let text = if ctrl.selected > 0 {
                        ctrl.items
                            .get((ctrl.selected - 1) as usize)
                            .map(String::as_str)
                            .unwrap_or("")
                    } else {
                        ""
                    };
                    format!(
                        "{{\"ok\": true, \"index\": {}, \"text\": {}}}",
                        ctrl.selected,
                        Self::json_quote(text)
                    )
                } else {
                    "{\"ok\": true, \"index\": 0, \"text\": \"\"}".to_string()
                }
            }
            "combo-select" => {
                let wanted = parsed.field_text("wanted").unwrap_or("");
                let by_text = parsed
                    .get("by_text")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    let idx = if by_text {
                        ctrl.items
                            .iter()
                            .position(|s| s.eq_ignore_ascii_case(wanted))
                            .map(|p| (p + 1) as i64)
                            .unwrap_or(0)
                    } else {
                        wanted.parse::<i64>().unwrap_or(0)
                    };
                    ctrl.selected = idx;
                    if idx > 0
                        && let Some(item) = ctrl.items.get((idx - 1) as usize)
                    {
                        ctrl.value = item.clone();
                    }
                    format!("{{\"ok\": true, \"value\": {idx}}}")
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "control-choices" => {
                if let Some(ctrl) = self.control(id_arg) {
                    let indices: Vec<String> = if ctrl.is_multi {
                        ctrl.selected_multi.iter().map(i64::to_string).collect()
                    } else if ctrl.selected > 0 {
                        vec![ctrl.selected.to_string()]
                    } else {
                        Vec::new()
                    };
                    format!("{{\"ok\": true, \"indices\": [{}]}}", indices.join(", "))
                } else {
                    "{\"ok\": true, \"indices\": []}".to_string()
                }
            }
            "control-select" => {
                let index = parsed.get("index").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if ctrl.is_multi {
                        if index <= 0 {
                            ctrl.selected_multi.clear();
                            ctrl.selected = 0;
                            ctrl.value.clear();
                        } else if (index as usize) <= ctrl.items.len() {
                            if !ctrl.selected_multi.contains(&index) {
                                ctrl.selected_multi.push(index);
                                ctrl.selected_multi.sort_unstable();
                            }
                            ctrl.selected = *ctrl.selected_multi.first().unwrap_or(&0);
                            ctrl.value = ctrl
                                .selected_multi
                                .iter()
                                .filter_map(|&n| ctrl.items.get((n - 1) as usize))
                                .cloned()
                                .collect::<Vec<_>>()
                                .join("|");
                        }
                    } else {
                        ctrl.selected = index;
                        if index > 0
                            && let Some(item) = ctrl.items.get((index - 1) as usize)
                        {
                            ctrl.value = item.clone();
                        } else if index <= 0 {
                            ctrl.value.clear();
                        }
                    }
                    "{\"ok\": true}".to_string()
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "combo-delete" => {
                let wanted = parsed.field_text("wanted").unwrap_or("").trim();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if wanted.is_empty() || wanted == "0" {
                        ctrl.items.clear();
                    } else if let Ok(n) = wanted.parse::<usize>()
                        && n >= 1
                        && n <= ctrl.items.len()
                    {
                        ctrl.items.remove(n - 1);
                    }
                    "{\"ok\": true}".to_string()
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "combo-find" => {
                let text = parsed.field_text("text").unwrap_or("");
                if let Some(ctrl) = self.control(id_arg) {
                    let pos = ctrl
                        .items
                        .iter()
                        .position(|s| s.eq_ignore_ascii_case(text))
                        .map(|p| (p + 1) as i64)
                        .unwrap_or(0);
                    format!("{{\"ok\": true, \"value\": {pos}}}")
                } else {
                    "{\"ok\": true, \"value\": 0}".to_string()
                }
            }
            "resolve" => {
                let classnn = parsed.field_text("classnn").unwrap_or("");
                if let Some(ctrl) = self
                    .controls
                    .iter()
                    .find(|c| c.classnn.eq_ignore_ascii_case(classnn))
                {
                    format!("{{\"ok\": true, \"value\": {}}}", ctrl.id)
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "classnn" => {
                if let Some(ctrl) = self.control(id_arg) {
                    format!(
                        "{{\"ok\": true, \"value\": {}}}",
                        Self::json_quote(&ctrl.classnn)
                    )
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "focused" => format!(
                "{{\"ok\": true, \"value\": {}}}",
                Self::json_quote(&self.focused_classnn)
            ),
            "focus" => {
                if let Some(ctrl) = self.control(id_arg) {
                    self.focused_classnn = ctrl.classnn.clone();
                }
                "{\"ok\": true}".to_string()
            }
            "paste" => {
                let text = parsed.field_text("text").unwrap_or("").to_string();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    ctrl.value = text;
                }
                "{\"ok\": true}".to_string()
            }
            "lines" => {
                let count = self
                    .control(id_arg)
                    .map(|c| c.value.lines().count().max(1) as i64)
                    .unwrap_or(0);
                format!("{{\"ok\": true, \"value\": {count}}}")
            }
            "list-add" => {
                let options = parsed.field_text("options").unwrap_or("");
                let cells: Vec<String> = parsed
                    .get("cells")
                    .map(ahk::json::Read::array)
                    .map(|arr| {
                        arr.iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    let cols = ctrl.lv_cols.len();
                    let mut row_cells = cells;
                    if cols > 0 {
                        row_cells.resize(cols, String::new());
                    }
                    let mut selected = false;
                    let mut checked = false;
                    let mut focused = false;
                    for tok in options.split_whitespace() {
                        match tok.to_ascii_lowercase().as_str() {
                            "select" | "+select" | "sel" | "+sel" => selected = true,
                            "-select" | "-sel" => selected = false,
                            "check" | "+check" => checked = true,
                            "-check" => checked = false,
                            "focus" | "+focus" => focused = true,
                            _ => {}
                        }
                    }
                    ctrl.lv_rows.push(HeadlessLvRow {
                        cells: row_cells,
                        selected,
                        checked,
                        focused,
                    });
                    format!("{{\"ok\": true, \"value\": {}}}", ctrl.lv_rows.len())
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "list-count" => {
                if let Some(ctrl) = self.control(id_arg) {
                    format!("{{\"ok\": true, \"value\": {}}}", ctrl.lv_rows.len())
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "list-col-count" => {
                if let Some(ctrl) = self.control(id_arg) {
                    format!("{{\"ok\": true, \"value\": {}}}", ctrl.lv_cols.len())
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "list-insert-col" => {
                let col = parsed.get("col").and_then(ahk::json::Read::as_i64).unwrap_or(1);
                let title = parsed.field_text("title").unwrap_or("").to_string();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    let insert_at = if col < 1 {
                        0
                    } else {
                        ((col - 1) as usize).min(ctrl.lv_cols.len())
                    };
                    ctrl.lv_cols.insert(insert_at, title);
                    for row in &mut ctrl.lv_rows {
                        if row.cells.len() < insert_at {
                            row.cells.resize(insert_at, String::new());
                        }
                        row.cells.insert(insert_at, String::new());
                    }
                    format!("{{\"ok\": true, \"value\": {}}}", insert_at + 1)
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "list-modify-col" => {
                let col = parsed.get("col").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let title = parsed.field_text("title").map(str::to_string);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if col >= 1 && (col as usize) <= ctrl.lv_cols.len() {
                        if let Some(t) = title {
                            ctrl.lv_cols[(col - 1) as usize] = t;
                        }
                        "{\"ok\": true, \"value\": 1}".to_string()
                    } else {
                        "{\"ok\": true, \"value\": 0}".to_string()
                    }
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "list-delete-col" => {
                let col = parsed.get("col").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if col >= 1 && (col as usize) <= ctrl.lv_cols.len() {
                        let idx = (col - 1) as usize;
                        ctrl.lv_cols.remove(idx);
                        for row in &mut ctrl.lv_rows {
                            if idx < row.cells.len() {
                                row.cells.remove(idx);
                            }
                        }
                        "{\"ok\": true, \"value\": 1}".to_string()
                    } else {
                        "{\"ok\": true, \"value\": 0}".to_string()
                    }
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "list-delete" => {
                let row = parsed.get("row").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if row <= 0 {
                        ctrl.lv_rows.clear();
                        "{\"ok\": true, \"value\": 1}".to_string()
                    } else if (row as usize) <= ctrl.lv_rows.len() {
                        ctrl.lv_rows.remove((row - 1) as usize);
                        "{\"ok\": true, \"value\": 1}".to_string()
                    } else {
                        "{\"ok\": true, \"value\": 0}".to_string()
                    }
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "list-text" => {
                let row = parsed.get("row").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let col = parsed.get("col").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let text = self
                    .control(id_arg)
                    .and_then(|ctrl| {
                        if col < 1 {
                            None
                        } else if row <= 0 {
                            ctrl.lv_cols.get((col - 1) as usize).cloned()
                        } else {
                            ctrl.lv_rows
                                .get((row - 1) as usize)
                                .and_then(|r| r.cells.get((col - 1) as usize))
                                .cloned()
                        }
                    })
                    .unwrap_or_default();
                format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&text))
            }
            "list-content" => {
                let selected_only = parsed
                    .get("selected")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                let content = self
                    .control(id_arg)
                    .map(|ctrl| {
                        ctrl.lv_rows
                            .iter()
                            .filter(|r| !selected_only || r.selected)
                            .map(|r| r.cells.join("\t"))
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(&content))
            }
            "list-modify" => {
                let row = parsed.get("row").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let has_options = parsed.get("options").is_some();
                let options = parsed.field_text("options").unwrap_or("");
                let cells: Vec<String> = parsed
                    .get("cells")
                    .map(ahk::json::Read::array)
                    .map(|arr| {
                        arr.iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if row >= 1 && (row as usize) <= ctrl.lv_rows.len() {
                        let target = &mut ctrl.lv_rows[(row - 1) as usize];
                        for (i, val) in cells.into_iter().enumerate() {
                            if i >= target.cells.len() {
                                target.cells.resize(i + 1, String::new());
                            }
                            target.cells[i] = val;
                        }
                        if !has_options {
                            target.selected = true;
                        } else {
                            for tok in options.split_whitespace() {
                                match tok.to_ascii_lowercase().as_str() {
                                    "select" | "+select" | "sel" | "+sel" => target.selected = true,
                                    "-select" | "-sel" => target.selected = false,
                                    "check" | "+check" => target.checked = true,
                                    "-check" => target.checked = false,
                                    "focus" | "+focus" => target.focused = true,
                                    "-focus" => target.focused = false,
                                    _ => {}
                                }
                            }
                        }
                        "{\"ok\": true, \"value\": 1}".to_string()
                    } else {
                        "{\"ok\": false, \"error\": \"there is no such row\"}".to_string()
                    }
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "list-next" => {
                let start = parsed.get("start").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let mode = parsed.field_text("mode").unwrap_or("").trim().to_ascii_lowercase();
                let next = self
                    .control(id_arg)
                    .and_then(|ctrl| {
                        ctrl.lv_rows
                            .iter()
                            .enumerate()
                            .skip(start.max(0) as usize)
                            .find(|(_, r)| match mode.as_str() {
                                "c" | "checked" => r.checked,
                                "f" | "focused" => r.focused,
                                _ => r.selected,
                            })
                            .map(|(i, _)| (i + 1) as i64)
                    })
                    .unwrap_or(0);
                format!("{{\"ok\": true, \"value\": {next}}}")
            }
            "list-insert" => {
                let row = parsed.get("row").and_then(ahk::json::Read::as_i64).unwrap_or(1);
                let options = parsed.field_text("options").unwrap_or("");
                let cells: Vec<String> = parsed
                    .get("cells")
                    .map(ahk::json::Read::array)
                    .map(|arr| {
                        arr.iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(ctrl) = self.control_mut(id_arg) {
                    let mut entry = HeadlessLvRow {
                        cells,
                        selected: false,
                        checked: false,
                        focused: false,
                    };
                    for tok in options.split_whitespace() {
                        match tok.to_ascii_lowercase().as_str() {
                            "select" | "+select" | "sel" | "+sel" => entry.selected = true,
                            "check" | "+check" => entry.checked = true,
                            "focus" | "+focus" => entry.focused = true,
                            _ => {}
                        }
                    }
                    let idx = row.saturating_sub(1).clamp(0, ctrl.lv_rows.len() as i64) as usize;
                    ctrl.lv_rows.insert(idx, entry);
                    format!("{{\"ok\": true, \"value\": {}}}", idx + 1)
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "tree-add" => {
                let text = parsed.field_text("text").unwrap_or("").to_string();
                let parent = parsed.get("parent").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let options = parsed.field_text("options").unwrap_or("");
                if let Some(ctrl) = self.control_mut(id_arg) {
                    let item_id = ctrl.tv_next_id;
                    ctrl.tv_next_id += 1;
                    ctrl.tv_items.push(HeadlessTvItem {
                        id: item_id,
                        parent,
                        text,
                        expanded: options.to_ascii_lowercase().contains("expand"),
                        checked: options.to_ascii_lowercase().contains("check")
                            && !options.to_ascii_lowercase().contains("-check"),
                        bold: options.to_ascii_lowercase().contains("bold")
                            && !options.to_ascii_lowercase().contains("-bold"),
                    });
                    if options.to_ascii_lowercase().contains("select") {
                        ctrl.tv_selected = item_id;
                    }
                    format!("{{\"ok\": true, \"value\": {item_id}}}")
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "tree-count" => {
                let count = self.control(id_arg).map(|c| c.tv_items.len()).unwrap_or(0);
                format!("{{\"ok\": true, \"value\": {count}}}")
            }
            "tree-text" => {
                let item = parsed.get("item").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let text = self
                    .control(id_arg)
                    .and_then(|c| c.tv_items.iter().find(|i| i.id == item))
                    .map(|i| i.text.as_str())
                    .unwrap_or("");
                format!("{{\"ok\": true, \"value\": {}}}", Self::json_quote(text))
            }
            "tree-relation" => {
                let item = parsed.get("item").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let relation = parsed.field_text("relation").unwrap_or("");
                let ans = self
                    .control(id_arg)
                    .and_then(|c| {
                        let cur = c.tv_items.iter().find(|i| i.id == item)?;
                        match relation {
                            "parent" => Some(cur.parent),
                            "child" => c.tv_items.iter().find(|i| i.parent == item).map(|i| i.id),
                            "next" => {
                                let sibs: Vec<i64> = c
                                    .tv_items
                                    .iter()
                                    .filter(|i| i.parent == cur.parent)
                                    .map(|i| i.id)
                                    .collect();
                                let pos = sibs.iter().position(|&id| id == item)?;
                                if let Some(&nxt) = sibs.get(pos + 1) {
                                    Some(nxt)
                                } else {
                                    c.tv_items
                                        .iter()
                                        .filter(|i| i.parent == 0 && i.id > item)
                                        .map(|i| i.id)
                                        .next()
                                }
                            }
                            "prev" => {
                                let sibs: Vec<i64> = c
                                    .tv_items
                                    .iter()
                                    .filter(|i| i.parent == cur.parent)
                                    .map(|i| i.id)
                                    .collect();
                                let pos = sibs.iter().position(|&id| id == item)?;
                                if pos > 0 { Some(sibs[pos - 1]) } else { None }
                            }
                            _ => None,
                        }
                    })
                    .unwrap_or(0);
                format!("{{\"ok\": true, \"value\": {ans}}}")
            }
            "tree-selection" => {
                let sel = self.control(id_arg).map(|c| c.tv_selected).unwrap_or(0);
                format!("{{\"ok\": true, \"value\": {sel}}}")
            }
            "tree-modify" => {
                let item = parsed.get("item").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let options = parsed.field_text("options").unwrap_or("");
                let new_text = parsed.field_text("text").map(str::to_string);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    if let Some(entry) = ctrl.tv_items.iter_mut().find(|i| i.id == item) {
                        if let Some(t) = new_text {
                            entry.text = t;
                        }
                        for tok in options.split_whitespace() {
                            match tok.to_ascii_lowercase().as_str() {
                                "select" | "+select" => ctrl.tv_selected = item,
                                "expand" | "+expand" => entry.expanded = true,
                                "-expand" => entry.expanded = false,
                                "check" | "+check" => entry.checked = true,
                                "-check" => entry.checked = false,
                                "bold" | "+bold" => entry.bold = true,
                                "-bold" => entry.bold = false,
                                _ => {}
                            }
                        }
                        format!("{{\"ok\": true, \"value\": {item}}}")
                    } else {
                        "{\"ok\": true, \"value\": 0}".to_string()
                    }
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "tree-get" => {
                let item = parsed.get("item").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                let attr = parsed.field_text("attr").unwrap_or("").trim().as_bytes().first().map(u8::to_ascii_lowercase);
                let matched = item > 0
                    && self
                        .control(id_arg)
                        .and_then(|c| c.tv_items.iter().find(|i| i.id == item))
                        .is_some_and(|entry| match attr {
                            Some(b'e') => entry.expanded,
                            Some(b'c') => entry.checked,
                            Some(b'b') => entry.bold,
                            _ => false,
                        });
                format!("{{\"ok\": true, \"value\": {}}}", if matched { 1 } else { 0 })
            }
            "tree-delete" => {
                let item = parsed.get("item").and_then(ahk::json::Read::as_i64).unwrap_or(0);
                if let Some(ctrl) = self.control_mut(id_arg) {
                    let mut to_remove = vec![item];
                    let mut idx = 0;
                    while idx < to_remove.len() {
                        let p = to_remove[idx];
                        for it in &ctrl.tv_items {
                            if it.parent == p && !to_remove.contains(&it.id) {
                                to_remove.push(it.id);
                            }
                        }
                        idx += 1;
                    }
                    ctrl.tv_items.retain(|i| !to_remove.contains(&i.id));
                    if to_remove.contains(&ctrl.tv_selected) {
                        ctrl.tv_selected = 0;
                    }
                    "{\"ok\": true, \"value\": 1}".to_string()
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "show" => {
                self.visible = true;
                "{\"ok\": true}".to_string()
            }
            "show-opts" => {
                let hide = parsed
                    .get("hide")
                    .and_then(ahk::json::Read::as_bool)
                    .unwrap_or(false);
                self.visible = !hide;
                if let Some(x) = parsed.get("x").and_then(ahk::json::Read::as_i64) {
                    self.geometry.0 = x;
                }
                if let Some(y) = parsed.get("y").and_then(ahk::json::Read::as_i64) {
                    self.geometry.1 = y;
                }
                if let Some(w) = parsed.get("w").and_then(ahk::json::Read::as_i64)
                    && w > 0
                {
                    self.geometry.2 = w;
                }
                if let Some(h) = parsed.get("h").and_then(ahk::json::Read::as_i64)
                    && h > 0
                {
                    self.geometry.3 = h;
                }
                "{\"ok\": true}".to_string()
            }
            "hide" => {
                self.visible = false;
                "{\"ok\": true}".to_string()
            }
            "window-move" => {
                if let Some(x) = parsed.get("x").and_then(ahk::json::Read::as_i64) {
                    self.geometry.0 = x;
                }
                if let Some(y) = parsed.get("y").and_then(ahk::json::Read::as_i64) {
                    self.geometry.1 = y;
                }
                if let Some(w) = parsed.get("w").and_then(ahk::json::Read::as_i64)
                    && w > 0
                {
                    self.geometry.2 = w;
                }
                if let Some(h) = parsed.get("h").and_then(ahk::json::Read::as_i64)
                    && h > 0
                {
                    self.geometry.3 = h;
                }
                "{\"ok\": true}".to_string()
            }
            "geometry" => format!(
                "{{\"ok\": true, \"value\": [{}, {}, {}, {}]}}",
                self.geometry.0, self.geometry.1, self.geometry.2, self.geometry.3
            ),
            "back-color" => {
                let color = parsed.field_text("color").unwrap_or("").to_string();
                self.back_color = if color.is_empty() { None } else { Some(color) };
                "{\"ok\": true}".to_string()
            }
            "margin" => {
                if let Some(mx) = parsed.get("x").and_then(ahk::json::Read::as_i64) {
                    self.margin_x = mx;
                }
                if let Some(my) = parsed.get("y").and_then(ahk::json::Read::as_i64) {
                    self.margin_y = my;
                }
                "{\"ok\": true}".to_string()
            }
            "control-font" => {
                let opts = parsed.field_text("options").unwrap_or("");
                let name = parsed.field_text("name").unwrap_or("");
                if let Some(ctrl) = self.control_mut(id_arg) {
                    ctrl.font = format!("{opts} {name}").trim().to_string();
                    "{\"ok\": true}".to_string()
                } else {
                    "{\"ok\": false, \"error\": \"no such control\"}".to_string()
                }
            }
            "snapshot" => {
                let ctrls = self
                    .controls
                    .iter()
                    .map(|c| {
                        format!(
                            "{{\"id\": {}, \"kind\": {}, \"classnn\": {}, \"text\": {}}}",
                            c.id,
                            Self::json_quote(&c.kind),
                            Self::json_quote(&c.classnn),
                            Self::json_quote(&c.value)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "{{\"ok\": true, \"title\": {}, \"visible\": {}, \"rect\": [{}, {}, {}, {}], \"controls\": [{}]}}",
                    Self::json_quote(&self.title),
                    self.visible,
                    self.geometry.0,
                    self.geometry.1,
                    self.geometry.2,
                    self.geometry.3,
                    ctrls
                )
            }
            "message" => {
                let default = parsed.field_text("default").unwrap_or("OK");
                let button = if default.is_empty() { "OK" } else { default };
                format!("{{\"ok\": true, \"button\": {}}}", Self::json_quote(button))
            }
            "destroy" => {
                self.controls.clear();
                self.title.clear();
                self.focused_classnn.clear();
                self.visible = false;
                "{\"ok\": true}".to_string()
            }
            _ => "{\"ok\": true}".to_string(),
        }
    }
}

#[derive(Debug)]
enum Transport {
    Process {
        program: Child,
        input: ChildStdin,
        lines: std::sync::mpsc::Receiver<String>,
    },
    Headless(HeadlessGui),
}

/// The pipe to the program that draws the window (or an in-memory headless state).
#[derive(Debug)]
pub struct TheWindow {
    transport: Transport,
}

/// Read the answers of the helper on a thread of their own.
///
/// The thread owns the reader, so the wait for an answer becomes a receive with a
/// timeout instead of a read that cannot be given up on.
fn the_lines_of(output: ChildStdout) -> std::sync::mpsc::Receiver<String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(output);
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if sender.send(line.trim_end().to_string()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    receiver
}

/// Candidate Python 3 interpreter names tried in order when launching GUI helpers.
///
/// Linux and macOS normally provide `python3`, while FreeBSD packages often
/// install versioned binaries such as `python3.12` without a `python3` symlink.
const PYTHON_CANDIDATES: &[&str] = &[
    "python3",
    "python3.13",
    "python3.12",
    "python3.11",
    "python3.10",
    "python3.9",
];

/// Spawn a Python 3 helper script, falling back to versioned `python3.X`
/// binaries when `python3` is not in `PATH` (common on FreeBSD).
pub(crate) fn spawn_python_helper(helper: &Path) -> Result<Child, String> {
    let mut last_error = None;
    for candidate in PYTHON_CANDIDATES {
        match Command::new(candidate)
            .arg(helper)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => return Ok(child),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                last_error = Some(error);
            }
            Err(error) => {
                return Err(format!(
                    "the window helper could not be started with `{candidate}`: {error}"
                ));
            }
        }
    }
    let detail = last_error
        .map(|error| error.to_string())
        .unwrap_or_else(|| "not found".to_string());
    Err(format!(
        "the window helper could not be started: none of `python3` or versioned `python3.X` \
         interpreters were found in PATH: {detail}"
    ))
}

impl TheWindow {
    /// Start an in-memory headless window state without spawning a GUI helper process.
    pub fn open_headless() -> Self {
        Self {
            transport: Transport::Headless(HeadlessGui::new()),
        }
    }

    /// Start the helper (or in-memory headless state when `the_gui_is_headless()` is active).
    ///
    /// The helper is launched with `python3` (or a versioned `python3.X`
    /// fallback such as `python3.12` on FreeBSD).
    pub fn open(helper: &Path) -> Result<Self, String> {
        if ahk::dialogs::the_gui_is_headless() {
            return Ok(Self::open_headless());
        }
        let mut program = spawn_python_helper(helper)?;
        let input = program
            .stdin
            .take()
            .ok_or("the window helper took no input")?;
        let output = program
            .stdout
            .take()
            .ok_or("the window helper gave no output")?;
        Ok(Self {
            transport: Transport::Process {
                program,
                input,
                lines: the_lines_of(output),
            },
        })
    }

    /// Send one command and wait up to 5 seconds for the helper's JSON reply.
    pub fn send(&mut self, command: &str) -> Result<String, String> {
        match &mut self.transport {
            Transport::Headless(state) => Ok(state.handle(command)),
            Transport::Process { input, lines, .. } => {
                Self::write_pipe_command(input, command)?;
                let answer = lines
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .map_err(|_| "the window helper stopped answering".to_string())?;
                if answer.is_empty() {
                    return Err("the window helper ended before it answered".to_string());
                }
                Ok(answer)
            }
        }
    }

    /// Send a modal command (such as `MsgBox`) and wait until the user
    /// dismisses the dialog without enforcing the 5-second non-modal timeout.
    pub fn send_blocking(&mut self, command: &str) -> Result<String, String> {
        match &mut self.transport {
            Transport::Headless(state) => Ok(state.handle(command)),
            Transport::Process { input, lines, .. } => {
                Self::write_pipe_command(input, command)?;
                let answer = lines
                    .recv()
                    .map_err(|_| "the window helper ended before it answered".to_string())?;
                if answer.is_empty() {
                    return Err("the window helper ended before it answered".to_string());
                }
                Ok(answer)
            }
        }
    }

    fn write_pipe_command(input: &mut ChildStdin, command: &str) -> Result<(), String> {
        input
            .write_all(the_line(command).as_bytes())
            .map_err(|error| format!("the window helper took no command: {error}"))?;
        input
            .flush()
            .map_err(|error| format!("the window helper took no command: {error}"))
    }

    fn shutdown_transport(&mut self) {
        let transport = std::mem::replace(
            &mut self.transport,
            Transport::Headless(HeadlessGui::new()),
        );
        if let Transport::Process {
            mut program,
            input,
            lines,
        } = transport
        {
            drop(input);
            drop(lines);
            if matches!(program.try_wait(), Ok(None) | Err(_)) {
                let _ = program.kill();
            }
            let _ = program.wait();
        }
    }

    /// Take the window away, and let the helper go.
    pub fn close(mut self) -> Result<(), String> {
        // The input closing is what ends the helper's loop, and its window.
        let _ = self.send("{\"op\": \"quit\"}");
        self.shutdown_transport();
        Ok(())
    }
}

impl Drop for TheWindow {
    fn drop(&mut self) {
        if matches!(self.transport, Transport::Process { .. }) {
            let _ = self.send("{\"op\": \"quit\"}");
            self.shutdown_transport();
        }
    }
}

/// One command as the line of the pipe.
///
/// The command carries its own braces; this adds the line break that ends it,
/// and nothing else.
fn the_line(command: &str) -> String {
    format!("{command}\n")
}

#[cfg(test)]
mod tests {
    use super::{TheWindow, the_line};

    #[test]
    fn a_command_is_one_line_of_the_pipe() {
        assert_eq!(the_line("{\"op\": \"quit\"}"), "{\"op\": \"quit\"}\n");
    }

    #[test]
    fn the_line_is_the_command_and_one_break() {
        let line = the_line("{}");
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1);
    }

    #[test]
    fn headless_window_round_trips_controls_and_closes_cleanly() {
        let mut window = TheWindow::open_headless();
        let res = window
            .send("{\"op\": \"window\", \"title\": \"Headless Probe\"}")
            .expect("window init");
        assert!(res.contains("\"ok\": true"));
        let added = window
            .send("{\"op\": \"add\", \"kind\": \"Edit\", \"text\": \"hello\"}")
            .expect("add edit");
        assert!(added.contains("\"classnn\": \"Edit1\""));
        let val = window
            .send("{\"op\": \"value\", \"id\": 1}")
            .expect("get value");
        assert!(val.contains("\"value\": \"hello\""));
        let lb = window
            .send("{\"op\": \"add\", \"kind\": \"ListBox\", \"text\": \"Alpha\\nBeta\\nGamma\"}")
            .expect("add listbox");
        assert!(lb.contains("\"classnn\": \"ListBox1\""));
        let items = window
            .send("{\"op\": \"control-items\", \"id\": 2}")
            .expect("get control-items");
        assert_eq!(
            items,
            "{\"ok\": true, \"value\": \"Alpha\\nBeta\\nGamma\", \"count\": 3}"
        );
        let msg = window
            .send_blocking("{\"op\": \"message\", \"text\": \"hi\", \"default\": \"Retry\"}")
            .expect("headless message");
        assert_eq!(msg, "{\"ok\": true, \"button\": \"Retry\"}");
        window.close().expect("close headless window");
    }

    /// The live half of the transport, and it is ignored by default.
    ///
    /// It needs three things this workstation does not have together: a
    /// graphical session for GTK, the helper of the tree, and the real
    /// `python3` with `gi`. The box has all three, and the run is:
    ///
    /// ```text
    /// AHK_GUI_HELPER=~/ahk/crates/ahk-box/helper/ahk-gui.py \
    ///     cargo test -p ahk-box -- --ignored
    /// ```
    #[test]
    #[ignore = "needs a graphical session and the helper; run it on the box"]
    fn the_helper_starts_and_answers() {
        let path =
            std::env::var("AHK_GUI_HELPER").expect("AHK_GUI_HELPER is the path of the helper");
        let mut window = TheWindow::open(std::path::Path::new(&path)).expect("the helper starts");
        let answer = window
            .send("{\"op\": \"window\", \"title\": \"ahk-transport-probe\"}")
            .expect("the helper answers");
        assert!(answer.contains("\"ok\": true"), "the helper said {answer}");
        window.close().expect("the helper goes");
    }
}
