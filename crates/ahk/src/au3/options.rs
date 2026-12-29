//! All 31 `Opt` / `AutoItSetOption` settings for AutoIt v3.3.18.0.
//!
//! Every option name and default value below was measured live on
//! `AutoIt3_x64.exe` 3.3.18.0 via `ahk-mcp`.

use alloc::string::{String, ToString};

use crate::au3::types::Au3Value;

/// All 31 canonical `Opt` / `AutoItSetOption` names in AutoIt 3.3.18.0.
pub const OPTIONS: &[&str] = &[
    "CaretCoordMode",
    "ExpandEnvStrings",
    "ExpandVarStrings",
    "GUICloseOnESC",
    "GUICoordMode",
    "GUIDataSeparatorChar",
    "GUIEventOptions",
    "GUIOnEventMode",
    "GUIResizeMode",
    "MouseClickDelay",
    "MouseClickDownDelay",
    "MouseClickDragDelay",
    "MouseCoordMode",
    "MustDeclareVars",
    "PixelCoordMode",
    "SendAttachMode",
    "SendCapslockMode",
    "SendKeyDelay",
    "SendKeyDownDelay",
    "SetExitCode",
    "TCPTimeout",
    "TrayAutoPause",
    "TrayIconDebug",
    "TrayIconHide",
    "TrayMenuMode",
    "TrayOnEventMode",
    "WinDetectHiddenText",
    "WinSearchChildren",
    "WinTextMatchMode",
    "WinTitleMatchMode",
    "WinWaitDelay",
];

pub fn is_known_option(name: &str) -> bool {
    OPTIONS.iter().any(|o| o.eq_ignore_ascii_case(name))
}

#[derive(Debug, Clone)]
pub struct Au3Options {
    pub caret_coord_mode: i32,
    pub expand_env_strings: i32,
    pub expand_var_strings: i32,
    pub gui_close_on_esc: i32,
    pub gui_coord_mode: i32,
    pub gui_data_separator_char: String,
    pub gui_event_options: i32,
    pub gui_on_event_mode: i32,
    pub gui_resize_mode: i32,
    pub mouse_click_delay: i32,
    pub mouse_click_down_delay: i32,
    pub mouse_click_drag_delay: i32,
    pub mouse_coord_mode: i32,
    pub must_declare_vars: i32,
    pub pixel_coord_mode: i32,
    pub send_attach_mode: i32,
    pub send_capslock_mode: i32,
    pub send_key_delay: i32,
    pub send_key_down_delay: i32,
    pub set_exit_code: i32,
    pub tcp_timeout: i32,
    pub tray_auto_pause: i32,
    pub tray_icon_debug: i32,
    pub tray_icon_hide: i32,
    pub tray_menu_mode: i32,
    pub tray_on_event_mode: i32,
    pub win_detect_hidden_text: i32,
    pub win_search_children: i32,
    pub win_text_match_mode: i32,
    pub win_title_match_mode: i32,
    pub win_wait_delay: i32,
}

impl Default for Au3Options {
    fn default() -> Self {
        Self {
            caret_coord_mode: 1,
            expand_env_strings: 0,
            expand_var_strings: 0,
            gui_close_on_esc: 1,
            gui_coord_mode: 1,
            gui_data_separator_char: "|".to_string(),
            gui_event_options: 0,
            gui_on_event_mode: 0,
            gui_resize_mode: 0,
            mouse_click_delay: 10,
            mouse_click_down_delay: 10,
            mouse_click_drag_delay: 250,
            mouse_coord_mode: 1,
            must_declare_vars: 0,
            pixel_coord_mode: 1,
            send_attach_mode: 0,
            send_capslock_mode: 1,
            send_key_delay: 5,
            send_key_down_delay: 5,
            set_exit_code: 0,
            tcp_timeout: 100,
            tray_auto_pause: 1,
            tray_icon_debug: 0,
            tray_icon_hide: 0,
            tray_menu_mode: 0,
            tray_on_event_mode: 0,
            win_detect_hidden_text: 0,
            win_search_children: 0,
            win_text_match_mode: 1,
            win_title_match_mode: 1,
            win_wait_delay: 250,
        }
    }
}

impl Au3Options {
    /// Get or set an option by name (case-insensitive), returning its previous value.
    pub fn get_or_set(&mut self, name: &str, new_val: Option<&Au3Value>) -> Result<Au3Value, String> {
        let lower = name.to_ascii_lowercase();
        if lower == "guidataseparatorchar" {
            let prev = Au3Value::String(self.gui_data_separator_char.clone());
            if let Some(v) = new_val {
                let s = v.to_au3_string();
                if let Some(ch) = s.chars().next() {
                    self.gui_data_separator_char = ch.to_string();
                } else {
                    self.gui_data_separator_char = "|".to_string();
                }
            }
            return Ok(prev);
        }
        let slot: &mut i32 = match lower.as_str() {
            "caretcoordmode" => &mut self.caret_coord_mode,
            "expandenvstrings" => &mut self.expand_env_strings,
            "expandvarstrings" => &mut self.expand_var_strings,
            "guicloseonesc" => &mut self.gui_close_on_esc,
            "guicoordmode" => &mut self.gui_coord_mode,
            "guieventoptions" => &mut self.gui_event_options,
            "guioneventmode" => &mut self.gui_on_event_mode,
            "guiresizemode" => &mut self.gui_resize_mode,
            "mouseclickdelay" => &mut self.mouse_click_delay,
            "mouseclickdowndelay" => &mut self.mouse_click_down_delay,
            "mouseclickdragdelay" => &mut self.mouse_click_drag_delay,
            "mousecoordmode" => &mut self.mouse_coord_mode,
            "mustdeclarevars" => &mut self.must_declare_vars,
            "pixelcoordmode" => &mut self.pixel_coord_mode,
            "sendattachmode" => &mut self.send_attach_mode,
            "sendcapslockmode" => &mut self.send_capslock_mode,
            "sendkeydelay" => &mut self.send_key_delay,
            "sendkeydowndelay" => &mut self.send_key_down_delay,
            "setexitcode" => &mut self.set_exit_code,
            "tcptimeout" => &mut self.tcp_timeout,
            "trayautopause" => &mut self.tray_auto_pause,
            "trayicondebug" => &mut self.tray_icon_debug,
            "trayiconhide" => &mut self.tray_icon_hide,
            "traymenumode" => &mut self.tray_menu_mode,
            "trayoneventmode" => &mut self.tray_on_event_mode,
            "windetecthiddentext" => &mut self.win_detect_hidden_text,
            "winsearchchildren" => &mut self.win_search_children,
            "wintextmatchmode" => &mut self.win_text_match_mode,
            "wintitlematchmode" => &mut self.win_title_match_mode,
            "winwaitdelay" => &mut self.win_wait_delay,
            _ => {
                return Err(alloc::format!(
                    "Unknown AutoIt option name: \"{name}\"."
                ));
            }
        };
        let prev = Au3Value::Int32(*slot);
        if let Some(v) = new_val {
            let mut next = v.to_i64() as i32;
            // Measured on AutoIt3_x64.exe 3.3.18.0: boolean flags clamp non-zero to 1,
            // and `-1` restores the built-in default on delay/match options (except WinTitleMatchMode).
            if matches!(
                lower.as_str(),
                "sendattachmode" | "sendcapslockmode" | "windetecthiddentext" | "winsearchchildren"
            ) {
                next = if next != 0 { 1 } else { 0 };
            } else if next == -1 {
                next = match lower.as_str() {
                    "mouseclickdelay" | "mouseclickdowndelay" => 10,
                    "mouseclickdragdelay" | "winwaitdelay" => 250,
                    "sendkeydelay" | "sendkeydowndelay" => 5,
                    "wintextmatchmode" => 1,
                    _ => next,
                };
            }
            *slot = next;
        }
        Ok(prev)
    }

    /// Integer-only option setter used by the AutoItX C ABI (`AU3_Opt` / `AU3_AutoItSetOption`),
    /// preserving negative values such as `SendKeyDelay = -1` (measured on `AutoItX3_x64.dll` 3.3.18.0).
    pub fn set_int(&mut self, name: &str, value: i32) -> Option<i32> {
        let lower = name.to_ascii_lowercase();
        let slot: &mut i32 = match lower.as_str() {
            "caretcoordmode" => &mut self.caret_coord_mode,
            "expandenvstrings" => &mut self.expand_env_strings,
            "expandvarstrings" => &mut self.expand_var_strings,
            "guicloseonesc" => &mut self.gui_close_on_esc,
            "guicoordmode" => &mut self.gui_coord_mode,
            "guieventoptions" => &mut self.gui_event_options,
            "guioneventmode" => &mut self.gui_on_event_mode,
            "guiresizemode" => &mut self.gui_resize_mode,
            "mouseclickdelay" => &mut self.mouse_click_delay,
            "mouseclickdowndelay" => &mut self.mouse_click_down_delay,
            "mouseclickdragdelay" => &mut self.mouse_click_drag_delay,
            "mousecoordmode" => &mut self.mouse_coord_mode,
            "mustdeclarevars" => &mut self.must_declare_vars,
            "pixelcoordmode" => &mut self.pixel_coord_mode,
            "sendattachmode" => &mut self.send_attach_mode,
            "sendcapslockmode" => &mut self.send_capslock_mode,
            "sendkeydelay" => &mut self.send_key_delay,
            "sendkeydowndelay" => &mut self.send_key_down_delay,
            "setexitcode" => &mut self.set_exit_code,
            "tcptimeout" => &mut self.tcp_timeout,
            "trayautopause" => &mut self.tray_auto_pause,
            "trayicondebug" => &mut self.tray_icon_debug,
            "trayiconhide" => &mut self.tray_icon_hide,
            "traymenumode" => &mut self.tray_menu_mode,
            "trayoneventmode" => &mut self.tray_on_event_mode,
            "windetecthiddentext" => &mut self.win_detect_hidden_text,
            "winsearchchildren" => &mut self.win_search_children,
            "wintextmatchmode" => &mut self.win_text_match_mode,
            "wintitlematchmode" => &mut self.win_title_match_mode,
            "winwaitdelay" => &mut self.win_wait_delay,
            _ => return None,
        };
        let prev = *slot;
        *slot = if matches!(
            lower.as_str(),
            "sendattachmode" | "sendcapslockmode" | "windetecthiddentext" | "winsearchchildren"
        ) {
            if value != 0 { 1 } else { 0 }
        } else {
            value
        };
        Some(prev)
    }
}
