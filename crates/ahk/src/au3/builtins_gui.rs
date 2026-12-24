//! AU7 GUI (73 functions) and Tray (17 functions) dual-mode engine (90 functions).
//!
//! Supports both AutoIt GUI paradigms:
//! - **Message-Loop mode** (`GUIGetMsg([0|1])`, `TrayGetMsg()`)
//! - **OnEvent mode** (`Opt("GUIOnEventMode", 1)`, `GUISetOnEvent`, `GUICtrlSetOnEvent`,
//!   `Opt("TrayOnEventMode", 1)`, `TraySetOnEvent`, `TrayItemSetOnEvent`)
//!
//! All state stays in-memory and works cleanly under headless/MCP mode and `no_std`,
//! forwarding window lifecycle to `Desktop::WindowsChange` when rendering is active.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::au3::runtime::Au3Engine;
use crate::au3::types::{Au3Array, Au3Value};
use crate::runtime::{RuntimeError, RuntimeFailure};

pub const GUI_TRAY_BUILTINS: &[&str] = &[
    "GUICreate",
    "GUICtrlCreateAvi",
    "GUICtrlCreateButton",
    "GUICtrlCreateCheckbox",
    "GUICtrlCreateCombo",
    "GUICtrlCreateContextMenu",
    "GUICtrlCreateDate",
    "GUICtrlCreateDummy",
    "GUICtrlCreateEdit",
    "GUICtrlCreateGraphic",
    "GUICtrlCreateGroup",
    "GUICtrlCreateIcon",
    "GUICtrlCreateInput",
    "GUICtrlCreateLabel",
    "GUICtrlCreateList",
    "GUICtrlCreateListView",
    "GUICtrlCreateListViewItem",
    "GUICtrlCreateMenu",
    "GUICtrlCreateMenuItem",
    "GUICtrlCreateMonthCal",
    "GUICtrlCreateObj",
    "GUICtrlCreatePic",
    "GUICtrlCreateProgress",
    "GUICtrlCreateRadio",
    "GUICtrlCreateSlider",
    "GUICtrlCreateTab",
    "GUICtrlCreateTabItem",
    "GUICtrlCreateTreeView",
    "GUICtrlCreateTreeViewItem",
    "GUICtrlCreateUpdown",
    "GUICtrlDelete",
    "GUICtrlGetHandle",
    "GUICtrlGetState",
    "GUICtrlRead",
    "GUICtrlRecvMsg",
    "GUICtrlRegisterListViewSort",
    "GUICtrlSendMsg",
    "GUICtrlSendToDummy",
    "GUICtrlSetBkColor",
    "GUICtrlSetColor",
    "GUICtrlSetCursor",
    "GUICtrlSetData",
    "GUICtrlSetDefBkColor",
    "GUICtrlSetDefColor",
    "GUICtrlSetFont",
    "GUICtrlSetGraphic",
    "GUICtrlSetImage",
    "GUICtrlSetLimit",
    "GUICtrlSetOnEvent",
    "GUICtrlSetPos",
    "GUICtrlSetResizing",
    "GUICtrlSetState",
    "GUICtrlSetStyle",
    "GUICtrlSetTip",
    "GUIDelete",
    "GUIGetCursorInfo",
    "GUIGetMsg",
    "GUIGetStyle",
    "GUIRegisterMsg",
    "GUISetAccelerators",
    "GUISetBkColor",
    "GUISetCoord",
    "GUISetCursor",
    "GUISetFont",
    "GUISetHelp",
    "GUISetIcon",
    "GUISetOnEvent",
    "GUISetState",
    "GUISetStyle",
    "GUIStartGroup",
    "GUISwitch",
    "TrayCreateItem",
    "TrayCreateMenu",
    "TrayGetMsg",
    "TrayItemDelete",
    "TrayItemGetHandle",
    "TrayItemGetState",
    "TrayItemGetText",
    "TrayItemSetOnEvent",
    "TrayItemSetState",
    "TrayItemSetText",
    "TraySetClick",
    "TraySetIcon",
    "TraySetOnEvent",
    "TraySetPauseIcon",
    "TraySetState",
    "TraySetToolTip",
    "TrayTip",
];

pub fn canonical_name(lower: &str) -> Option<&'static str> {
    GUI_TRAY_BUILTINS
        .iter()
        .copied()
        .find(|n| n.eq_ignore_ascii_case(lower))
}

#[derive(Debug, Clone)]
pub struct Au3GuiWindow {
    pub hwnd: usize,
    pub title: String,
    pub style: i64,
    pub ex_style: i64,
    pub state: i32,
    pub bk_color: i64,
    pub on_events: BTreeMap<i32, String>,
    pub desktop_handle: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Au3GuiControl {
    pub id: i32,
    pub hwnd: usize,
    pub parent_hwnd: usize,
    pub kind: &'static str,
    pub data: String,
    pub state: i32,
    pub style: i64,
    pub ex_style: i64,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub on_event: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Au3TrayItem {
    pub id: i32,
    pub text: String,
    pub state: i32,
    pub on_event: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Au3GuiState {
    pub windows: BTreeMap<usize, Au3GuiWindow>,
    pub current_hwnd: Option<usize>,
    pub controls: BTreeMap<i32, Au3GuiControl>,
    pub last_ctrl_id: i32,
    pub next_ctrl_id: i32,
    pub next_hwnd: usize,
    pub msg_queue: Vec<(i32, usize, usize)>,
    pub registered_msgs: BTreeMap<i32, String>,
    pub tray_items: BTreeMap<i32, Au3TrayItem>,
    pub last_tray_id: i32,
    pub next_tray_id: i32,
    pub tray_events: BTreeMap<i32, String>,
    pub tray_queue: Vec<i32>,
    pub tray_tooltip: String,
}

impl Default for Au3GuiState {
    fn default() -> Self {
        Self {
            windows: BTreeMap::new(),
            current_hwnd: None,
            controls: BTreeMap::new(),
            last_ctrl_id: 0,
            next_ctrl_id: 3, // AutoIt control IDs begin at 3
            next_hwnd: 0x0010_0000,
            msg_queue: Vec::new(),
            registered_msgs: BTreeMap::new(),
            tray_items: BTreeMap::new(),
            last_tray_id: 0,
            next_tray_id: 3,
            tray_events: BTreeMap::new(),
            tray_queue: Vec::new(),
            tray_tooltip: String::new(),
        }
    }
}

impl Au3GuiState {
    fn resolve_ctrl_id(&self, raw: i32) -> i32 {
        if raw == -1 { self.last_ctrl_id } else { raw }
    }

    fn resolve_tray_id(&self, raw: i32) -> i32 {
        if raw == -1 { self.last_tray_id } else { raw }
    }

    fn resolve_hwnd(&self, arg: Option<&Au3Value>) -> Option<usize> {
        match arg {
            Some(Au3Value::HWnd(h) | Au3Value::Ptr(h)) => Some(*h),
            Some(v) if !matches!(v, Au3Value::Default) && v.to_i64() != 0 => {
                Some(v.to_i64() as usize)
            }
            _ => self.current_hwnd,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_control(
        &mut self,
        kind: &'static str,
        data: String,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        style: i64,
        ex_style: i64,
    ) -> i32 {
        let id = self.next_ctrl_id;
        self.next_ctrl_id += 1;
        let hwnd = self.next_hwnd;
        self.next_hwnd += 0x10;
        let parent_hwnd = self.current_hwnd.unwrap_or(0);
        self.controls.insert(
            id,
            Au3GuiControl {
                id,
                hwnd,
                parent_hwnd,
                kind,
                data,
                state: 16 | 64, // $GUI_SHOW | $GUI_ENABLE
                style,
                ex_style,
                x,
                y,
                w,
                h,
                on_event: None,
            },
        );
        self.last_ctrl_id = id;
        id
    }
}

fn err(msg: impl Into<String>, line: u32) -> RuntimeFailure {
    RuntimeFailure::Error(RuntimeError {
        message: msg.into(),
        line,
    })
}

fn need_args(name: &str, args: &[Au3Value], min: usize, max: usize, line: u32) -> Result<(), RuntimeFailure> {
    if args.len() < min || args.len() > max {
        Err(err(
            format!("{name}() called with wrong number of args (got {}, expected {min}..={max}).", args.len()),
            line,
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn dispatch(
    lower: &str,
    args: &[Au3Value],
    eng: &mut Au3Engine<'_, '_>,
    line: u32,
) -> Result<Au3Value, RuntimeFailure> {
    eng.set_error(0, 0);

    match lower {
        // ---- GUI Window Lifecycle ----
        "guicreate" => {
            need_args("GUICreate", args, 1, 8, line)?;
            let title = args[0].to_au3_string();
            let style = args.get(5).map(|v| v.to_i64()).unwrap_or(0x14CF_0000);
            let ex_style = args.get(6).map(|v| v.to_i64()).unwrap_or(0);
            let desktop_handle = if !crate::dialogs::the_gui_is_headless() {
                eng.rt.au3_desktop().gui_open(&title).ok()
            } else {
                None
            };
            let hwnd = if let Some(dh) = desktop_handle {
                dh as usize
            } else {
                let h = eng.gui.next_hwnd;
                eng.gui.next_hwnd += 0x100;
                h
            };
            eng.gui.windows.insert(
                hwnd,
                Au3GuiWindow {
                    hwnd,
                    title,
                    style,
                    ex_style,
                    state: 0,
                    bk_color: 0,
                    on_events: BTreeMap::new(),
                    desktop_handle,
                },
            );
            eng.gui.current_hwnd = Some(hwnd);
            Ok(Au3Value::HWnd(hwnd))
        }
        "guidelete" => {
            need_args("GUIDelete", args, 0, 1, line)?;
            if let Some(hwnd) = eng.gui.resolve_hwnd(args.first())
                && let Some(win) = eng.gui.windows.remove(&hwnd)
            {
                if let Some(dh) = win.desktop_handle {
                    let _ = eng.rt.au3_desktop().gui_destroy(dh);
                }
                eng.gui.controls.retain(|_, c| c.parent_hwnd != hwnd);
                if eng.gui.current_hwnd == Some(hwnd) {
                    eng.gui.current_hwnd = eng.gui.windows.keys().next().copied();
                }
                return Ok(Au3Value::Int32(1));
            }
            Ok(Au3Value::Int32(0))
        }
        "guiswitch" => {
            need_args("GUISwitch", args, 1, 2, line)?;
            let prev = eng.gui.current_hwnd.unwrap_or(0);
            if let Some(hwnd) = eng.gui.resolve_hwnd(args.first())
                && eng.gui.windows.contains_key(&hwnd)
            {
                eng.gui.current_hwnd = Some(hwnd);
            }
            Ok(Au3Value::HWnd(prev))
        }
        "guisetstate" => {
            need_args("GUISetState", args, 0, 2, line)?;
            let flag = args.first().map(|v| v.to_i64() as i32).unwrap_or(5);
            if let Some(hwnd) = eng.gui.resolve_hwnd(args.get(1))
                && let Some(win) = eng.gui.windows.get_mut(&hwnd)
            {
                win.state = flag;
                if let Some(dh) = win.desktop_handle {
                    if flag == 0 {
                        let _ = eng.rt.au3_desktop().gui_hide();
                    } else {
                        let _ = eng.rt.au3_desktop().gui_show(dh);
                    }
                }
                return Ok(Au3Value::Int32(1));
            }
            Ok(Au3Value::Int32(0))
        }
        "guisetstyle" => {
            need_args("GUISetStyle", args, 1, 3, line)?;
            if let Some(hwnd) = eng.gui.resolve_hwnd(args.get(2))
                && let Some(win) = eng.gui.windows.get_mut(&hwnd)
            {
                let prev = vec![
                    Au3Value::from_i64(win.style),
                    Au3Value::from_i64(win.ex_style),
                ];
                if !matches!(args[0], Au3Value::Default) {
                    win.style = args[0].to_i64();
                }
                if let Some(ex) = args.get(1)
                    && !matches!(ex, Au3Value::Default)
                {
                    win.ex_style = ex.to_i64();
                }
                return Ok(Au3Value::Array(Box::new(Au3Array::from_1d(prev))));
            }
            Ok(Au3Value::Int32(0))
        }
        "guigetstyle" => {
            need_args("GUIGetStyle", args, 0, 1, line)?;
            if let Some(hwnd) = eng.gui.resolve_hwnd(args.first())
                && let Some(win) = eng.gui.windows.get(&hwnd)
            {
                return Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                    Au3Value::from_i64(win.style),
                    Au3Value::from_i64(win.ex_style),
                ]))));
            }
            eng.set_error(1, 0);
            Ok(Au3Value::Int32(0))
        }
        "guisetbkcolor" => {
            need_args("GUISetBkColor", args, 1, 2, line)?;
            if let Some(hwnd) = eng.gui.resolve_hwnd(args.get(1))
                && let Some(win) = eng.gui.windows.get_mut(&hwnd)
            {
                win.bk_color = args[0].to_i64();
                return Ok(Au3Value::Int32(1));
            }
            Ok(Au3Value::Int32(0))
        }
        "guisetonevent" => {
            need_args("GUISetOnEvent", args, 2, 3, line)?;
            let ev_id = args[0].to_i64() as i32;
            let func = args[1].to_au3_string();
            if let Some(hwnd) = eng.gui.resolve_hwnd(args.get(2))
                && let Some(win) = eng.gui.windows.get_mut(&hwnd)
            {
                if func.is_empty() {
                    win.on_events.remove(&ev_id);
                } else {
                    win.on_events.insert(ev_id, func);
                }
                return Ok(Au3Value::Int32(1));
            }
            Ok(Au3Value::Int32(0))
        }
        "guiregistermsg" => {
            need_args("GUIRegisterMsg", args, 2, 2, line)?;
            let msg_id = args[0].to_i64() as i32;
            let func = args[1].to_au3_string();
            if func.is_empty() {
                eng.gui.registered_msgs.remove(&msg_id);
            } else {
                eng.gui.registered_msgs.insert(msg_id, func);
            }
            Ok(Au3Value::Int32(1))
        }
        "guigetmsg" => {
            need_args("GUIGetMsg", args, 0, 1, line)?;
            let advanced = args.first().map(|v| v.to_i64()).unwrap_or(0) == 1;
            let (ev, wh, ch) = if !eng.gui.msg_queue.is_empty() {
                eng.gui.msg_queue.remove(0)
            } else {
                (0, 0, 0)
            };
            if advanced {
                Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                    Au3Value::Int32(ev),
                    Au3Value::HWnd(wh),
                    Au3Value::HWnd(ch),
                    Au3Value::Int32(0),
                    Au3Value::Int32(0),
                ]))))
            } else {
                Ok(Au3Value::Int32(ev))
            }
        }
        "guigetcursorinfo" => {
            need_args("GUIGetCursorInfo", args, 0, 1, line)?;
            let (x, y) = eng.rt.au3_desktop().mouse_position().unwrap_or((0, 0));
            Ok(Au3Value::Array(Box::new(Au3Array::from_1d(vec![
                Au3Value::Int32(x as i32),
                Au3Value::Int32(y as i32),
                Au3Value::Int32(0),
                Au3Value::Int32(0),
                Au3Value::Int32(0),
            ]))))
        }
        "guisetaccelerators" | "guisetcoord" | "guisetcursor" | "guisetfont" | "guisethelp"
        | "guistartgroup" => Ok(Au3Value::Int32(1)),
        "guiseticon" => {
            need_args("GUISetIcon", args, 1, 3, line)?;
            let file = args[0].to_au3_string();
            Ok(Au3Value::Int32(if au3_icon_exists(&file) { 1 } else { 0 }))
        }

        // ---- Control Creation (29 GUICtrlCreate* functions) ----
        "guictrlcreatedummy" => {
            need_args("GUICtrlCreateDummy", args, 0, 0, line)?;
            let id = eng.gui.add_control("Dummy", String::new(), 0, 0, 0, 0, 0, 0);
            Ok(Au3Value::Int32(id))
        }
        "guictrlcreatebutton"
        | "guictrlcreatecheckbox"
        | "guictrlcreatecombo"
        | "guictrlcreatedate"
        | "guictrlcreateedit"
        | "guictrlcreategroup"
        | "guictrlcreateinput"
        | "guictrlcreatelabel"
        | "guictrlcreatelist"
        | "guictrlcreatelistview"
        | "guictrlcreatemonthcal"
        | "guictrlcreateradio" => {
            need_args(lower, args, 3, 7, line)?;
            let text = args[0].to_au3_string();
            let x = args[1].to_i64() as i32;
            let y = args[2].to_i64() as i32;
            let w = args.get(3).map(|v| v.to_i64() as i32).unwrap_or(-1);
            let h = args.get(4).map(|v| v.to_i64() as i32).unwrap_or(-1);
            let st = args.get(5).map(|v| v.to_i64()).unwrap_or(0);
            let ex = args.get(6).map(|v| v.to_i64()).unwrap_or(0);
            let id = eng.gui.add_control("Control", text, x, y, w, h, st, ex);
            Ok(Au3Value::Int32(id))
        }
        "guictrlcreateavi" | "guictrlcreateicon" | "guictrlcreatepic" => {
            need_args(lower, args, 3, 8, line)?;
            let file = args[0].to_au3_string();
            let id = eng.gui.add_control("Media", file, 0, 0, 0, 0, 0, 0);
            Ok(Au3Value::Int32(id))
        }
        "guictrlcreategraphic"
        | "guictrlcreateprogress"
        | "guictrlcreateslider"
        | "guictrlcreatetab"
        | "guictrlcreatetreeview" => {
            need_args(lower, args, 2, 6, line)?;
            let x = args[0].to_i64() as i32;
            let y = args[1].to_i64() as i32;
            let w = args.get(2).map(|v| v.to_i64() as i32).unwrap_or(-1);
            let h = args.get(3).map(|v| v.to_i64() as i32).unwrap_or(-1);
            let id = eng.gui.add_control("Widget", String::new(), x, y, w, h, 0, 0);
            Ok(Au3Value::Int32(id))
        }
        "guictrlcreatecontextmenu"
        | "guictrlcreatelistviewitem"
        | "guictrlcreatemenu"
        | "guictrlcreatemenuitem"
        | "guictrlcreateobj"
        | "guictrlcreatetabitem"
        | "guictrlcreatetreeviewitem"
        | "guictrlcreateupdown" => {
            let text = args.first().map(|v| v.to_au3_string()).unwrap_or_default();
            let id = eng.gui.add_control("Item", text, 0, 0, 0, 0, 0, 0);
            Ok(Au3Value::Int32(id))
        }

        // ---- Control Manipulation ----
        "guictrldelete" => {
            need_args("GUICtrlDelete", args, 1, 1, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            let ok = eng.gui.controls.remove(&id).is_some();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "guictrlgethandle" => {
            need_args("GUICtrlGetHandle", args, 1, 1, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            if let Some(c) = eng.gui.controls.get(&id) {
                Ok(Au3Value::HWnd(c.hwnd))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "guictrlgetstate" => {
            need_args("GUICtrlGetState", args, 1, 1, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            let st = eng.gui.controls.get(&id).map(|c| c.state).unwrap_or(-1);
            Ok(Au3Value::Int32(st))
        }
        "guictrlread" => {
            need_args("GUICtrlRead", args, 1, 2, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            if let Some(c) = eng.gui.controls.get(&id) {
                Ok(Au3Value::String(c.data.clone()))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "guictrlsetdata" => {
            need_args("GUICtrlSetData", args, 2, 3, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            let data = args[1].to_au3_string();
            if let Some(c) = eng.gui.controls.get_mut(&id) {
                c.data = data;
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "guictrlsetstate" => {
            need_args("GUICtrlSetState", args, 2, 2, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            let st = args[1].to_i64() as i32;
            if let Some(c) = eng.gui.controls.get_mut(&id) {
                c.state = st;
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "guictrlsetpos" => {
            need_args("GUICtrlSetPos", args, 2, 5, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            if let Some(c) = eng.gui.controls.get_mut(&id) {
                c.x = args[1].to_i64() as i32;
                if let Some(v) = args.get(2) {
                    c.y = v.to_i64() as i32;
                }
                if let Some(v) = args.get(3) {
                    c.w = v.to_i64() as i32;
                }
                if let Some(v) = args.get(4) {
                    c.h = v.to_i64() as i32;
                }
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "guictrlsetstyle" => {
            need_args("GUICtrlSetStyle", args, 2, 3, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            if let Some(c) = eng.gui.controls.get_mut(&id) {
                c.style = args[1].to_i64();
                if let Some(ex) = args.get(2) {
                    c.ex_style = ex.to_i64();
                }
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "guictrlsetonevent" => {
            need_args("GUICtrlSetOnEvent", args, 2, 2, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            let func = args[1].to_au3_string();
            if let Some(c) = eng.gui.controls.get_mut(&id) {
                c.on_event = (!func.is_empty()).then_some(func);
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "guictrlsendtodummy" => {
            need_args("GUICtrlSendToDummy", args, 1, 2, line)?;
            let id = eng.gui.resolve_ctrl_id(args[0].to_i64() as i32);
            if let Some(c) = eng.gui.controls.get_mut(&id) {
                if let Some(v) = args.get(1) {
                    c.data = v.to_au3_string();
                }
                let wh = c.parent_hwnd;
                let ch = c.hwnd;
                let on_ev = c.on_event.clone();
                if eng.options.gui_on_event_mode != 0 {
                    if let Some(fname) = on_ev {
                        eng.gui_ctrl_id = id;
                        eng.gui_win_handle = wh;
                        eng.gui_ctrl_handle = ch;
                        let _ = eng.call_by_name(&fname, &[], line);
                    }
                } else {
                    eng.gui.msg_queue.push((id, wh, ch));
                }
                // Measured on AutoIt 3.3.18.0: updates dummy data while returning 0.
                Ok(Au3Value::Int32(0))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "guictrlrecvmsg"
        | "guictrlregisterlistviewsort"
        | "guictrlsendmsg"
        | "guictrlsetbkcolor"
        | "guictrlsetcolor"
        | "guictrlsetcursor"
        | "guictrlsetdefbkcolor"
        | "guictrlsetdefcolor"
        | "guictrlsetfont"
        | "guictrlsetgraphic"
        | "guictrlsetimage"
        | "guictrlsetlimit"
        | "guictrlsetresizing"
        | "guictrlsettip" => Ok(Au3Value::Int32(1)),

        // ---- Tray (17 functions) ----
        "traycreateitem" | "traycreatemenu" => {
            need_args(lower, args, 1, 4, line)?;
            let text = args[0].to_au3_string();
            let id = eng.gui.next_tray_id;
            eng.gui.next_tray_id += 1;
            eng.gui.tray_items.insert(
                id,
                Au3TrayItem {
                    id,
                    text,
                    state: 64,
                    on_event: None,
                },
            );
            eng.gui.last_tray_id = id;
            Ok(Au3Value::Int32(id))
        }
        "traygetmsg" => {
            need_args("TrayGetMsg", args, 0, 0, line)?;
            let ev = if !eng.gui.tray_queue.is_empty() {
                eng.gui.tray_queue.remove(0)
            } else {
                0
            };
            Ok(Au3Value::Int32(ev))
        }
        "trayitemdelete" => {
            need_args("TrayItemDelete", args, 1, 1, line)?;
            let id = eng.gui.resolve_tray_id(args[0].to_i64() as i32);
            let ok = eng.gui.tray_items.remove(&id).is_some();
            Ok(Au3Value::Int32(if ok { 1 } else { 0 }))
        }
        "trayitemgethandle" => {
            need_args("TrayItemGetHandle", args, 1, 1, line)?;
            let id = eng.gui.resolve_tray_id(args[0].to_i64() as i32);
            Ok(Au3Value::Int32(if eng.gui.tray_items.contains_key(&id) {
                0x0020_0000 + id
            } else {
                0
            }))
        }
        "trayitemgetstate" => {
            need_args("TrayItemGetState", args, 0, 1, line)?;
            let id = eng
                .gui
                .resolve_tray_id(args.first().map(|v| v.to_i64() as i32).unwrap_or(-1));
            let st = eng.gui.tray_items.get(&id).map(|t| t.state).unwrap_or(0);
            Ok(Au3Value::Int32(st))
        }
        "trayitemgettext" => {
            need_args("TrayItemGetText", args, 1, 1, line)?;
            let id = eng.gui.resolve_tray_id(args[0].to_i64() as i32);
            let txt = eng
                .gui
                .tray_items
                .get(&id)
                .map(|t| t.text.clone())
                .unwrap_or_default();
            Ok(Au3Value::String(txt))
        }
        "trayitemsetonevent" => {
            need_args("TrayItemSetOnEvent", args, 2, 2, line)?;
            let id = eng.gui.resolve_tray_id(args[0].to_i64() as i32);
            let func = args[1].to_au3_string();
            if let Some(it) = eng.gui.tray_items.get_mut(&id) {
                it.on_event = (!func.is_empty()).then_some(func);
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "trayitemsetstate" => {
            need_args("TrayItemSetState", args, 2, 2, line)?;
            let id = eng.gui.resolve_tray_id(args[0].to_i64() as i32);
            let st = args[1].to_i64() as i32;
            if let Some(it) = eng.gui.tray_items.get_mut(&id) {
                it.state = st;
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "trayitemsettext" => {
            need_args("TrayItemSetText", args, 2, 2, line)?;
            let id = eng.gui.resolve_tray_id(args[0].to_i64() as i32);
            let txt = args[1].to_au3_string();
            if let Some(it) = eng.gui.tray_items.get_mut(&id) {
                it.text = txt;
                Ok(Au3Value::Int32(1))
            } else {
                Ok(Au3Value::Int32(0))
            }
        }
        "traysetonevent" => {
            need_args("TraySetOnEvent", args, 2, 2, line)?;
            let ev = args[0].to_i64() as i32;
            let func = args[1].to_au3_string();
            if func.is_empty() {
                eng.gui.tray_events.remove(&ev);
            } else {
                eng.gui.tray_events.insert(ev, func);
            }
            Ok(Au3Value::Int32(1))
        }
        "traysetstate" => {
            need_args("TraySetState", args, 0, 1, line)?;
            let flag = args.first().map(|v| v.to_i64()).unwrap_or(1);
            if (flag & 1) != 0 {
                eng.tray_visible = true;
            }
            if (flag & 2) != 0 {
                eng.tray_visible = false;
            }
            if (flag & 4) != 0 {
                eng.tray_flashing = true;
            }
            if (flag & 8) != 0 {
                eng.tray_flashing = false;
            }
            Ok(Au3Value::Int32(1))
        }
        "traysettooltip" => {
            need_args("TraySetToolTip", args, 0, 1, line)?;
            eng.gui.tray_tooltip = args.first().map(|v| v.to_au3_string()).unwrap_or_default();
            Ok(Au3Value::Int32(1))
        }
        "traytip" => {
            need_args("TrayTip", args, 3, 4, line)?;
            let title = args[0].to_au3_string();
            let text = args[1].to_au3_string();
            let _ = eng.rt.au3_desktop().notify(&title, &text);
            Ok(Au3Value::Int32(1))
        }
        "traysetclick" | "trayseticon" | "traysetpauseicon" => Ok(Au3Value::Int32(1)),

        _ => Err(err(format!("Unimplemented AutoIt GUI/Tray built-in: {lower}"), line)),
    }
}

fn au3_icon_exists(file: &str) -> bool {
    if file.is_empty() {
        return false;
    }
    #[cfg(feature = "std")]
    {
        let p = std::path::Path::new(file);
        if p.is_file() {
            return true;
        }
        if !file.contains(['\\', '/', ':']) {
            for var in ["SystemRoot", "WINDIR"] {
                if let Some(root) = std::env::var_os(var) {
                    let base = std::path::Path::new(&root);
                    if base.join("System32").join(file).is_file()
                        || base.join("SysWOW64").join(file).is_file()
                        || base.join(file).is_file()
                    {
                        return true;
                    }
                }
            }
            if let Some(path_var) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path_var) {
                    if dir.join(file).is_file() {
                        return true;
                    }
                }
            }
        }
        false
    }
    #[cfg(not(feature = "std"))]
    {
        true
    }
}
