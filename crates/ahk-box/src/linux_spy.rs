// Copyright (c) 2026 Dan Alec and contributors
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Linux Window Spy with AT-SPI2 inspection, Wayland/X11 context,
//! dark/light theme preference persistence, Event History Log, and GTK3 GUI runner.

#[cfg(target_os = "linux")]
use std::collections::{HashMap, VecDeque};
#[cfg(target_os = "linux")]
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "linux")]
use std::sync::Mutex;
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

use crate::atspi::AtspiElementInfo;

#[cfg(target_os = "linux")]
use ahk::desktop::{Keyboard, Pointer, Screen, WindowsRead};

/// Window Spy color theme preference.
///
/// [`ThemePref::Auto`] follows the desktop preference when supported and
/// defaults to Dark when no preference can be probed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePref {
    Auto,
    Dark,
    Light,
}

impl ThemePref {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "system" | "os" => Some(Self::Auto),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::Auto,
        }
    }

    pub fn button_label(self) -> &'static str {
        match self {
            Self::Auto => "Theme: Auto",
            Self::Dark => "Theme: Dark",
            Self::Light => "Theme: Light",
        }
    }
}

/// Resolve whether dark mode should be active for a preference and OS probe result.
///
/// Defaults to Dark (`true`) when `os_dark` is `None`.
pub fn resolve_is_dark(pref: ThemePref, os_dark: Option<bool>) -> bool {
    match pref {
        ThemePref::Dark => true,
        ThemePref::Light => false,
        ThemePref::Auto => os_dark.unwrap_or(true),
    }
}

/// Parse `org.freedesktop.portal.Settings.Read` output for `color-scheme`.
///
/// `1` => Dark (`Some(true)`), `2` => Light (`Some(false)`), `0`/other => `None`.
pub fn parse_portal_color_scheme(output: &str) -> Option<bool> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        return None;
    }
    let last_token = trimmed
        .split(|c: char| c.is_whitespace() || c == ',' || c == '}' || c == ':')
        .rfind(|tok| !tok.is_empty())?;
    match last_token {
        "1" => Some(true),
        "2" => Some(false),
        _ => None,
    }
}

/// Parse `gsettings get org.gnome.desktop.interface color-scheme` output.
pub fn parse_gsettings_color_scheme(output: &str) -> Option<bool> {
    let lower = output.trim().trim_matches('\'').trim_matches('"').to_ascii_lowercase();
    match lower.as_str() {
        "prefer-dark" => Some(true),
        "prefer-light" => Some(false),
        _ => None,
    }
}

/// Parse `gsettings get org.gnome.desktop.interface gtk-theme` output.
pub fn parse_gsettings_gtk_theme(output: &str) -> Option<bool> {
    let lower = output.trim().trim_matches('\'').trim_matches('"').to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    if lower.ends_with("-dark") || lower.ends_with(":dark") || lower.contains("dark") {
        Some(true)
    } else if lower.contains("light") {
        Some(false)
    } else {
        None
    }
}

/// Config path for Window Spy preferences (`$XDG_CONFIG_HOME/ahk/window-spy.conf`
/// or `$HOME/.config/ahk/window-spy.conf`).
pub fn theme_config_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed).join("ahk").join("window-spy.conf"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return Some(
                PathBuf::from(trimmed)
                    .join(".config")
                    .join("ahk")
                    .join("window-spy.conf"),
            );
        }
    }
    None
}

/// Load a saved theme preference from a specific config file path.
pub fn load_theme_pref_from(path: &Path) -> ThemePref {
    let Ok(content) = std::fs::read_to_string(path) else {
        return ThemePref::Auto;
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, val)) = trimmed.split_once('=')
            && key.trim().eq_ignore_ascii_case("theme")
            && let Some(pref) = ThemePref::parse(val)
        {
            return pref;
        }
    }
    ThemePref::Auto
}

/// Persist a theme preference to a specific config file path.
pub fn save_theme_pref_to(path: &Path, pref: ThemePref) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create config dir {}: {err}", parent.display()))?;
    }
    std::fs::write(path, format!("theme={}\n", pref.as_str()))
        .map_err(|err| format!("failed to write config {}: {err}", path.display()))
}

pub fn load_saved_theme_pref() -> ThemePref {
    theme_config_path()
        .map(|p| load_theme_pref_from(&p))
        .unwrap_or(ThemePref::Auto)
}

pub fn save_theme_pref(pref: ThemePref) {
    if let Some(path) = theme_config_path() {
        let _ = save_theme_pref_to(&path, pref);
    }
}

/// Probe Linux desktop dark mode preference via XDG Desktop Portal, then `gsettings`.
#[cfg(target_os = "linux")]
pub fn detect_os_dark_theme() -> Option<bool> {
    if let Ok(out) = std::process::Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            "Read",
            "ss",
            "org.freedesktop.appearance",
            "color-scheme",
        ])
        .output()
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        if let Some(dark) = parse_portal_color_scheme(&text) {
            return Some(dark);
        }
    }

    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        if let Some(dark) = parse_gsettings_color_scheme(&text) {
            return Some(dark);
        }
    }

    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .output()
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        if let Some(dark) = parse_gsettings_gtk_theme(&text) {
            return Some(dark);
        }
    }

    None
}

/// Complete Linux + AT-SPI2 Window Spy snapshot at one instant.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinuxSpySnapshot {
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub win_mouse_x: i32,
    pub win_mouse_y: i32,
    pub client_mouse_x: i32,
    pub client_mouse_y: i32,
    pub pixel_hex: String,
    pub backend: String,
    pub compositor: String,

    pub window_id: i64,
    pub window_title: String,
    pub window_class: String,
    pub window_exe: String,
    pub window_pid: u32,
    pub window_rect: (i32, i32, i32, i32),

    pub control_classnn: String,
    pub control_name: String,
    pub control_text: String,
    pub control_rect: (i32, i32, i32, i32),

    pub visible_text: String,
    pub atspi: Option<AtspiElementInfo>,
    pub atspi_status: String,
    pub a11y_disabled: bool,
    pub preserved_self: bool,
}

impl LinuxSpySnapshot {
    pub fn format_window_section(&self) -> String {
        if self.window_id == 0 && self.window_title.is_empty() && self.window_class.is_empty() {
            return format!("(no window) [{}]", self.backend_display());
        }
        let (wx, wy, ww, wh) = self.window_rect;
        format!(
            "{title}\nahk_class {cls}\nahk_exe {exe}\nahk_pid {pid}\nahk_id {id} (0x{id:X})\nBackend: {backend}\nScreen: x: {wx} y: {wy} w: {ww} h: {wh}",
            title = self.window_title,
            cls = self.window_class,
            exe = self.window_exe,
            pid = self.window_pid,
            id = self.window_id,
            backend = self.backend_display(),
        )
    }

    pub fn format_mouse_and_control_section(&self) -> String {
        let pixel = if self.pixel_hex.is_empty() {
            "N/A"
        } else {
            &self.pixel_hex
        };
        let mut out = format!(
            "Screen:  {}, {}\nWindow:  {}, {}\nClient:  {}, {}\nColor:   {}\n",
            self.mouse_x,
            self.mouse_y,
            self.win_mouse_x,
            self.win_mouse_y,
            self.client_mouse_x,
            self.client_mouse_y,
            pixel,
        );
        if !self.control_classnn.is_empty() || !self.control_name.is_empty() {
            let (cx, cy, cw, ch) = self.control_rect;
            out.push_str(&format!(
                "\nClassNN: {}\nName:    {}\nScreen:  x: {} y: {} w: {} h: {}\nText:    {}",
                if self.control_classnn.is_empty() {
                    "-"
                } else {
                    &self.control_classnn
                },
                sanitize_single_line(&self.control_name, 160),
                cx,
                cy,
                cw,
                ch,
                sanitize_single_line(&self.control_text, 240),
            ));
        } else {
            out.push_str("\nControl: (none)");
        }
        out
    }

    pub fn format_atspi_section(&self) -> String {
        match &self.atspi {
            Some(info) => info.format_multiline(),
            None => {
                if self.atspi_status.is_empty() {
                    "AT-SPI2 status: unavailable".to_string()
                } else {
                    format!("AT-SPI2 status: {}", self.atspi_status)
                }
            }
        }
    }

    pub fn format_atspi_tree_section(&self) -> String {
        match &self.atspi {
            Some(info) => info.format_tree_and_actions(),
            None => "(no AT-SPI2 element)".to_string(),
        }
    }

    pub fn format_visible_text_section(&self) -> String {
        if self.visible_text.is_empty() {
            "(none)".to_string()
        } else {
            self.visible_text.clone()
        }
    }

    /// Generate a ready-to-paste AutoHotkey v2 automation snippet from the snapshot.
    pub fn format_ahk_snippet(&self) -> String {
        let mut criteria = Vec::new();
        if !self.window_title.is_empty() {
            criteria.push(self.window_title.clone());
        }
        if !self.window_class.is_empty() {
            criteria.push(format!("ahk_class {}", self.window_class));
        }
        if !self.window_exe.is_empty() {
            criteria.push(format!("ahk_exe {}", self.window_exe));
        }
        let win_title = escape_ahk_string(&criteria.join(" "));
        let pixel = if self.pixel_hex.is_empty() {
            "N/A"
        } else {
            &self.pixel_hex
        };
        let mut out = format!(
            "; Generated by AHK Window Spy (AT-SPI2)\nwinTitle := \"{win_title}\"\nWinActivate(winTitle)\nMouseMove({}, {}) ; Screen: {}, {} | Client: {}, {} | Color: {}",
            self.win_mouse_x,
            self.win_mouse_y,
            self.mouse_x,
            self.mouse_y,
            self.client_mouse_x,
            self.client_mouse_y,
            pixel,
        );
        if !self.control_name.is_empty() {
            out.push_str(&format!(
                "\n; ControlClick(\"{}\", winTitle)",
                escape_ahk_string(&self.control_name)
            ));
        } else if !self.control_classnn.is_empty() {
            out.push_str(&format!(
                "\n; ControlClick(\"{}\", winTitle)",
                escape_ahk_string(&self.control_classnn)
            ));
        }
        if let Some(a) = &self.atspi {
            out.push_str(&format!(
                "\n; AT-SPI2: Role={} Name={:?} App={:?} Toolkit={:?}",
                a.role, a.name, a.application, a.toolkit
            ));
        }
        out
    }

    /// Full human-readable CLI report (`ahk --spy --once`).
    pub fn format_cli_report(&self) -> String {
        format!(
            "=== Window ({}) ===\n{}\n\n=== Mouse & Control ===\n{}\n\n=== AT-SPI2 Accessibility ===\n{}\n\n{}\n\n=== Visible Window Text ===\n{}",
            self.backend_display(),
            self.format_window_section(),
            self.format_mouse_and_control_section(),
            self.format_atspi_section().trim_end(),
            self.format_atspi_tree_section(),
            self.format_visible_text_section(),
        )
    }

    /// Compact single-line output (`ahk --spy --console`).
    pub fn format_console_line(&self) -> String {
        let atspi = self
            .atspi
            .as_ref()
            .map(AtspiElementInfo::format_one_line)
            .unwrap_or_else(|| "-".to_string());
        let ctrl = if !self.control_classnn.is_empty() {
            self.control_classnn.as_str()
        } else {
            "-"
        };
        format!(
            "{},{} {} [{}] ({}) | {} | ctrl={} | AT-SPI2: {}",
            self.mouse_x,
            self.mouse_y,
            self.window_title,
            self.window_class,
            self.window_exe,
            self.backend_display(),
            ctrl,
            atspi
        )
    }

    /// Structured JSON report for `ahk --spy --once --json` and `Copy JSON`.
    pub fn to_json(&self) -> String {
        let atspi_json = match &self.atspi {
            Some(a) => format!(
                "{{\"role\":{},\"localized_role\":{},\"name\":{},\"description\":{},\"text\":{},\"value\":{},\"bus\":{},\"path\":{},\"application\":{},\"toolkit\":{},\"pid\":{},\"rect\":{{\"left\":{},\"top\":{},\"width\":{},\"height\":{}}},\"states\":[{}],\"interfaces\":[{}],\"attributes\":{{{}}},\"actions\":[{}],\"children\":[{}],\"ancestor_path\":{}}}",
                json_str(&a.role),
                json_str(&a.localized_role),
                json_str(&a.name),
                json_str(&a.description),
                json_str(&a.text),
                json_str(&a.value),
                json_str(&a.bus),
                json_str(&a.path),
                json_str(&a.application),
                json_str(&a.toolkit),
                a.pid,
                a.rect.0,
                a.rect.1,
                a.rect.2,
                a.rect.3,
                a.states
                    .iter()
                    .map(|s| json_str(s))
                    .collect::<Vec<_>>()
                    .join(","),
                a.interfaces
                    .iter()
                    .map(|s| json_str(s))
                    .collect::<Vec<_>>()
                    .join(","),
                a.attributes
                    .iter()
                    .map(|(k, v)| format!("{}:{}", json_str(k), json_str(v)))
                    .collect::<Vec<_>>()
                    .join(","),
                a.actions
                    .iter()
                    .map(|act| json_str(act))
                    .collect::<Vec<_>>()
                    .join(","),
                a.children
                    .iter()
                    .map(|ch| json_str(ch))
                    .collect::<Vec<_>>()
                    .join(","),
                json_str(&a.ancestor_path),
            ),
            None => "null".to_string(),
        };

        format!(
            "{{\"backend\":{},\"compositor\":{},\"mouse\":{{\"x\":{},\"y\":{},\"win_x\":{},\"win_y\":{},\"client_x\":{},\"client_y\":{},\"pixel\":{}}},\"window\":{{\"id\":{},\"title\":{},\"class\":{},\"exe\":{},\"pid\":{},\"rect\":[{},{},{},{}]}},\"control\":{{\"classnn\":{},\"name\":{},\"text\":{},\"rect\":[{},{},{},{}]}},\"a11y_disabled\":{},\"atspi_status\":{},\"atspi\":{},\"visible_text\":{}}}",
            json_str(self.backend_label()),
            json_str(&self.compositor),
            self.mouse_x,
            self.mouse_y,
            self.win_mouse_x,
            self.win_mouse_y,
            self.client_mouse_x,
            self.client_mouse_y,
            json_str(&self.pixel_hex),
            self.window_id,
            json_str(&self.window_title),
            json_str(&self.window_class),
            json_str(&self.window_exe),
            self.window_pid,
            self.window_rect.0,
            self.window_rect.1,
            self.window_rect.2,
            self.window_rect.3,
            json_str(&self.control_classnn),
            json_str(&self.control_name),
            json_str(&self.control_text),
            self.control_rect.0,
            self.control_rect.1,
            self.control_rect.2,
            self.control_rect.3,
            self.a11y_disabled,
            json_str(&self.atspi_status),
            atspi_json,
            json_str(&self.visible_text),
        )
    }

    fn backend_label(&self) -> &str {
        if self.backend.is_empty() {
            "Headless"
        } else {
            &self.backend
        }
    }

    pub fn backend_display(&self) -> String {
        let base = self.backend_label();
        if base == "Wayland" && !self.compositor.is_empty() {
            format!("{base} ({})", self.compositor)
        } else {
            base.to_string()
        }
    }
}

/// High-level source category of a captured Linux Window Spy event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxEventCategory {
    Keyboard,
    Mouse,
    Display,
    Atspi,
    Dbus,
}

impl LinuxEventCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Mouse => "mouse",
            Self::Display => "display",
            Self::Atspi => "atspi",
            Self::Dbus => "dbus",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Keyboard => "KEY",
            Self::Mouse => "MOUSE",
            Self::Display => "DISP",
            Self::Atspi => "ATSPI",
            Self::Dbus => "DBUS",
        }
    }
}

/// Complete captured Linux event record with timestamps, coordinates, and context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxSpyEventRecord {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub timestamp_iso: String,
    pub elapsed_ms: u64,
    pub category: LinuxEventCategory,
    pub event_type: String,
    pub detail: String,
    pub key_name: Option<String>,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub win_x: Option<i32>,
    pub win_y: Option<i32>,
    pub client_x: Option<i32>,
    pub client_y: Option<i32>,
    pub window_title: Option<String>,
    pub window_class: Option<String>,
    pub window_exe: Option<String>,
    pub window_pid: Option<u32>,
    pub atspi_role: Option<String>,
    pub atspi_name: Option<String>,
    pub atspi_app: Option<String>,
    pub atspi_path: Option<String>,
}

/// Live recording & source filter toggles for the Event History Log.
#[derive(Debug)]
pub struct LinuxEventFilter {
    pub recording: Arc<AtomicBool>,
    pub keyboard: Arc<AtomicBool>,
    pub mouse: Arc<AtomicBool>,
    pub mouse_move: Arc<AtomicBool>,
    pub display: Arc<AtomicBool>,
    pub atspi: Arc<AtomicBool>,
    pub dbus: Arc<AtomicBool>,
    pub grab_window: Arc<AtomicBool>,
    pub grab_atspi: Arc<AtomicBool>,
}

impl Default for LinuxEventFilter {
    fn default() -> Self {
        Self {
            recording: Arc::new(AtomicBool::new(true)),
            keyboard: Arc::new(AtomicBool::new(true)),
            mouse: Arc::new(AtomicBool::new(true)),
            mouse_move: Arc::new(AtomicBool::new(false)),
            display: Arc::new(AtomicBool::new(false)),
            atspi: Arc::new(AtomicBool::new(false)),
            dbus: Arc::new(AtomicBool::new(false)),
            grab_window: Arc::new(AtomicBool::new(true)),
            grab_atspi: Arc::new(AtomicBool::new(true)),
        }
    }
}

impl LinuxEventFilter {
    pub fn set_by_key(&self, key: &str, value: bool) {
        match key {
            "recording" => self.recording.store(value, Ordering::Relaxed),
            "keyboard" => self.keyboard.store(value, Ordering::Relaxed),
            "mouse" => self.mouse.store(value, Ordering::Relaxed),
            "mouse_move" => self.mouse_move.store(value, Ordering::Relaxed),
            "display" => self.display.store(value, Ordering::Relaxed),
            "atspi" => self.atspi.store(value, Ordering::Relaxed),
            "dbus" => self.dbus.store(value, Ordering::Relaxed),
            "grab_window" => self.grab_window.store(value, Ordering::Relaxed),
            "grab_atspi" => self.grab_atspi.store(value, Ordering::Relaxed),
            _ => {}
        }
    }

    pub fn format_status_line(&self, count: usize) -> String {
        let rec = if self.recording.load(Ordering::Relaxed) {
            "Recording"
        } else {
            "PAUSED"
        };
        let mut srcs = Vec::new();
        if self.keyboard.load(Ordering::Relaxed) {
            srcs.push("Keyboard");
        }
        if self.mouse.load(Ordering::Relaxed) {
            srcs.push("Mouse");
        }
        if self.mouse_move.load(Ordering::Relaxed) {
            srcs.push("Move");
        }
        if self.display.load(Ordering::Relaxed) {
            srcs.push("X11/Wayland");
        }
        if self.atspi.load(Ordering::Relaxed) {
            srcs.push("AT-SPI");
        }
        if self.dbus.load(Ordering::Relaxed) {
            srcs.push("D-Bus");
        }
        let src_txt = if srcs.is_empty() {
            "None".to_string()
        } else {
            srcs.join(", ")
        };

        let mut ctx = Vec::new();
        if self.grab_window.load(Ordering::Relaxed) {
            ctx.push("Window");
        }
        if self.grab_atspi.load(Ordering::Relaxed) {
            ctx.push("AT-SPI2");
        }
        let ctx_txt = if ctx.is_empty() {
            "Off".to_string()
        } else {
            ctx.join("+")
        };

        format!("{rec} \u{2022} {count} events \u{2022} Sources: {src_txt} \u{2022} Context: {ctx_txt}")
    }
}

/// Convert Unix epoch milliseconds into UTC ISO-8601 (`YYYY-MM-DDTHH:MM:SS.mmmZ`).
pub fn format_unix_ms_iso(unix_ms: u64) -> String {
    let millis = unix_ms % 1000;
    let total_secs = unix_ms / 1000;
    let secs_of_day = total_secs % 86_400;
    let days = (total_secs / 86_400) as i64;

    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    let sec = secs_of_day % 60;

    // Howard Hinnant's civil_from_days algorithm (Gregorian calendar).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}.{millis:03}Z")
}

fn short_time_from_iso(iso: &str) -> &str {
    iso.get(11..23).unwrap_or(iso)
}

/// Format a single compact line for the Event History Stream view.
pub fn format_event_log_line(rec: &LinuxSpyEventRecord) -> String {
    let time = short_time_from_iso(&rec.timestamp_iso);
    let tag = rec.category.short_tag();
    let mut subject = String::new();
    if let Some(k) = &rec.key_name {
        subject.push_str(k);
    }
    if !rec.detail.is_empty() {
        if !subject.is_empty() {
            subject.push(' ');
        }
        subject.push_str(&rec.detail);
    }

    let mut ctx = String::new();
    if let Some(exe) = &rec.window_exe {
        let label = if exe.is_empty() {
            rec.window_class.as_deref().unwrap_or("")
        } else {
            exe.as_str()
        };
        if !label.is_empty() {
            ctx.push_str(&format!(" | Win: {label}"));
        }
    } else if let Some(cls) = &rec.window_class
        && !cls.is_empty()
    {
        ctx.push_str(&format!(" | Win: {cls}"));
    }

    if let Some(role) = &rec.atspi_role {
        ctx.push_str(&format!(" | AT-SPI2: {role}"));
        if let Some(name) = &rec.atspi_name
            && !name.is_empty()
        {
            ctx.push_str(&format!(" \"{}\"", sanitize_single_line(name, 42)));
        }
    }

    format!(
        "#{:04}  {}  [{:<5}]  {:<18} ({},{})  {}{}",
        rec.seq,
        time,
        tag,
        rec.event_type,
        rec.mouse_x,
        rec.mouse_y,
        sanitize_single_line(&subject, 96),
        ctx
    )
}

/// Format a detailed multi-line summary for the Event Details inspector pane.
pub fn format_event_inspector(rec: &LinuxSpyEventRecord) -> String {
    let mut out = format!(
        "Seq:        #{}\nTimestamp:  {} (unix_ms: {}, +{} ms)\nSource:     {} / {}\n",
        rec.seq,
        rec.timestamp_iso,
        rec.timestamp_ms,
        rec.elapsed_ms,
        rec.category.as_str(),
        rec.event_type,
    );
    if !rec.detail.is_empty() {
        out.push_str(&format!("Detail:     {}\n", rec.detail));
    }
    if let Some(key) = &rec.key_name {
        out.push_str(&format!("Key:        {key}\n"));
    }
    let rel_win = match (rec.win_x, rec.win_y) {
        (Some(x), Some(y)) => format!("{x}, {y}"),
        _ => "-".to_string(),
    };
    let rel_cli = match (rec.client_x, rec.client_y) {
        (Some(x), Some(y)) => format!("{x}, {y}"),
        _ => "-".to_string(),
    };
    out.push_str(&format!(
        "Coords:     Screen({}, {})  |  Window({})  |  Client({})\n",
        rec.mouse_x, rec.mouse_y, rel_win, rel_cli
    ));

    if rec.window_title.is_some()
        || rec.window_class.is_some()
        || rec.window_exe.is_some()
        || rec.window_pid.is_some()
    {
        out.push_str(&format!(
            "\n[Window]    {}  |  ahk_class {}  |  ahk_exe {} (pid {})\n",
            sanitize_single_line(rec.window_title.as_deref().unwrap_or(""), 80),
            rec.window_class.as_deref().unwrap_or(""),
            rec.window_exe.as_deref().unwrap_or(""),
            rec.window_pid.unwrap_or(0),
        ));
    }

    if rec.atspi_role.is_some() || rec.atspi_name.is_some() || rec.atspi_path.is_some() {
        out.push_str(&format!(
            "\n[AT-SPI2]   Role={}  Name=\"{}\"  App={}\n[Path]      {}",
            rec.atspi_role.as_deref().unwrap_or(""),
            sanitize_single_line(rec.atspi_name.as_deref().unwrap_or(""), 72),
            rec.atspi_app.as_deref().unwrap_or(""),
            rec.atspi_path.as_deref().unwrap_or(""),
        ));
    }

    out
}

/// Export captured events as a complete JSON document.
pub fn events_to_json(records: &[LinuxSpyEventRecord]) -> String {
    let exported_ms = now_unix_ms();
    let exported_iso = format_unix_ms_iso(exported_ms);
    let mut items = String::new();
    for (idx, rec) in records.iter().enumerate() {
        if idx > 0 {
            items.push(',');
        }
        let key_json = opt_json_str(rec.key_name.as_deref());
        let win_x = opt_num_json(rec.win_x);
        let win_y = opt_num_json(rec.win_y);
        let cli_x = opt_num_json(rec.client_x);
        let cli_y = opt_num_json(rec.client_y);

        let window_json = if rec.window_title.is_some()
            || rec.window_class.is_some()
            || rec.window_exe.is_some()
            || rec.window_pid.is_some()
        {
            format!(
                "{{\"title\":{},\"class\":{},\"exe\":{},\"pid\":{}}}",
                json_str(rec.window_title.as_deref().unwrap_or("")),
                json_str(rec.window_class.as_deref().unwrap_or("")),
                json_str(rec.window_exe.as_deref().unwrap_or("")),
                rec.window_pid.unwrap_or(0),
            )
        } else {
            "null".to_string()
        };

        let atspi_json =
            if rec.atspi_role.is_some() || rec.atspi_name.is_some() || rec.atspi_path.is_some() {
                format!(
                    "{{\"role\":{},\"name\":{},\"application\":{},\"path\":{}}}",
                    json_str(rec.atspi_role.as_deref().unwrap_or("")),
                    json_str(rec.atspi_name.as_deref().unwrap_or("")),
                    json_str(rec.atspi_app.as_deref().unwrap_or("")),
                    json_str(rec.atspi_path.as_deref().unwrap_or("")),
                )
            } else {
                "null".to_string()
            };

        items.push_str(&format!(
            "{{\"seq\":{},\"timestamp_ms\":{},\"timestamp_iso\":{},\"elapsed_ms\":{},\"category\":{},\"event_type\":{},\"detail\":{},\"key_name\":{},\"coords\":{{\"screen_x\":{},\"screen_y\":{},\"win_x\":{},\"win_y\":{},\"client_x\":{},\"client_y\":{}}},\"window\":{},\"atspi\":{}}}",
            rec.seq,
            rec.timestamp_ms,
            json_str(&rec.timestamp_iso),
            rec.elapsed_ms,
            json_str(rec.category.as_str()),
            json_str(&rec.event_type),
            json_str(&rec.detail),
            key_json,
            rec.mouse_x,
            rec.mouse_y,
            win_x,
            win_y,
            cli_x,
            cli_y,
            window_json,
            atspi_json,
        ));
    }

    format!(
        "{{\"generator\":\"AHK Window Spy Event History\",\"exported_at\":{},\"count\":{},\"events\":[{}]}}",
        json_str(&exported_iso),
        records.len(),
        items,
    )
}

/// Parse a line emitted by `dbus-monitor --session` or `dbus-monitor --address=...`.
pub fn parse_dbus_monitor_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("signal ") {
        return Some(("DBUS_SIGNAL".to_string(), extract_dbus_summary(rest)));
    }
    if let Some(rest) = trimmed.strip_prefix("method call ") {
        return Some(("DBUS_METHOD_CALL".to_string(), extract_dbus_summary(rest)));
    }
    if let Some(rest) = trimmed.strip_prefix("method return ") {
        return Some(("DBUS_METHOD_RETURN".to_string(), extract_dbus_summary(rest)));
    }
    if let Some(rest) = trimmed.strip_prefix("error ") {
        return Some(("DBUS_ERROR".to_string(), extract_dbus_summary(rest)));
    }
    if let Some(idx) = trimmed.find("Type=signal") {
        return Some(("DBUS_SIGNAL".to_string(), trimmed[idx..].to_string()));
    }
    if let Some(idx) = trimmed.find("Type=method_call") {
        return Some(("DBUS_METHOD_CALL".to_string(), trimmed[idx..].to_string()));
    }
    None
}

fn extract_dbus_summary(rest: &str) -> String {
    let mut iface = None;
    let mut member = None;
    let mut path = None;
    for part in rest.split(';') {
        let p = part.trim();
        if let Some(v) = p
            .split_whitespace()
            .find_map(|tok| tok.strip_prefix("interface="))
        {
            iface = Some(v);
        }
        if let Some(v) = p
            .split_whitespace()
            .find_map(|tok| tok.strip_prefix("member="))
        {
            member = Some(v);
        }
        if let Some(v) = p.split_whitespace().find_map(|tok| tok.strip_prefix("path=")) {
            path = Some(v);
        }
    }
    match (iface, member, path) {
        (Some(i), Some(m), Some(p)) => format!("{i}.{m} ({p})"),
        (Some(i), Some(m), None) => format!("{i}.{m}"),
        _ => rest.to_string(),
    }
}

fn now_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn opt_json_str(value: Option<&str>) -> String {
    match value {
        Some(v) => json_str(v),
        None => "null".to_string(),
    }
}

fn opt_num_json(value: Option<i32>) -> String {
    match value {
        Some(v) => v.to_string(),
        None => "null".to_string(),
    }
}

fn sanitize_single_line(text: &str, max_chars: usize) -> String {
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

fn escape_ahk_string(text: &str) -> String {
    text.replace('`', "``").replace('"', "`\"")
}

pub(crate) fn json_str(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_json_string_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":");
    let (_, after_key) = json.split_once(&needle)?;
    let rest = after_key.trim_start();
    let mut chars = rest.chars();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    let mut escaped = false;
    for ch in chars {
        if escaped {
            match ch {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            }
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_json_bool_field(json: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\":");
    let (_, after_key) = json.split_once(&needle)?;
    let rest = after_key.trim_start();
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Linux runtime capture, event threads, and GTK3 GUI runner
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
const PYTHON_CANDIDATES: &[&str] = &[
    "python3",
    "/usr/bin/python3",
    "python3.14",
    "python3.13",
    "python3.12",
    "python3.11",
    "python3.10",
    "python3.9",
];

#[cfg(target_os = "linux")]
#[derive(Default)]
struct SpySessionCache {
    wayland_client: Option<crate::wayland::Client>,
    wayland_client_failed_at: Option<Instant>,
    app_id_pids: HashMap<String, u32>,
    visible_text: Option<(String, String, Instant, String)>,
    a11y_enabled: Option<(Instant, Option<bool>)>,
}

#[cfg(target_os = "linux")]
impl SpySessionCache {
    fn wayland_windows(&mut self) -> Vec<(i64, crate::wayland::Window)> {
        if self.wayland_client.is_none() {
            let can_retry = self
                .wayland_client_failed_at
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(3));
            if can_retry {
                match crate::wayland::Client::open() {
                    Ok(client) => {
                        self.wayland_client = Some(client);
                        self.wayland_client_failed_at = None;
                    }
                    Err(_) => {
                        self.wayland_client_failed_at = Some(Instant::now());
                    }
                }
            }
        }
        if let Some(client) = self.wayland_client.as_mut() {
            match client.windows_with_ids() {
                Ok(wins) => return wins,
                Err(_) => {
                    self.wayland_client = None;
                    self.wayland_client_failed_at = Some(Instant::now());
                }
            }
        }
        Vec::new()
    }

    fn resolve_pid_cached(&mut self, app_id: &str, ignore_pids: &[u32]) -> u32 {
        let key = app_id.trim();
        if key.is_empty() {
            return 0;
        }
        if let Some(&pid) = self.app_id_pids.get(key)
            && pid != 0
            && !ignore_pids.contains(&pid)
            && Path::new(&format!("/proc/{pid}")).exists()
        {
            return pid;
        }
        let pid = resolve_pid_from_app_id(key, ignore_pids);
        if pid != 0 {
            self.app_id_pids.insert(key.to_string(), pid);
        } else {
            self.app_id_pids.remove(key);
        }
        pid
    }

    fn visible_text_for(&mut self, addr: &str, win_node: &crate::atspi::Node) -> String {
        if let Some((bus, path, ts, cached)) = &self.visible_text
            && bus == &win_node.bus
            && path == &win_node.path
            && ts.elapsed() < Duration::from_millis(800)
        {
            return cached.clone();
        }
        let fresh = collect_visible_text_bounded(addr, win_node);
        self.visible_text = Some((
            win_node.bus.clone(),
            win_node.path.clone(),
            Instant::now(),
            fresh.clone(),
        ));
        fresh
    }

    fn is_a11y_enabled(&mut self) -> Option<bool> {
        if let Some((ts, val)) = self.a11y_enabled
            && ts.elapsed() < Duration::from_secs(3)
        {
            return val;
        }
        let val = crate::atspi::is_a11y_enabled();
        self.a11y_enabled = Some((Instant::now(), val));
        val
    }
}

#[cfg(target_os = "linux")]
const EMBEDDED_SPY_HELPER: &str = include_str!("../helper/ahk-spy.py");

#[cfg(target_os = "linux")]
const MAX_STORED_EVENTS: usize = 10_000;

#[cfg(target_os = "linux")]
fn detect_backend() -> &'static str {
    let wayland = std::env::var("WAYLAND_DISPLAY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let force_x11 = std::env::var("AHK_DESKTOP")
        .map(|v| v.trim().eq_ignore_ascii_case("x11"))
        .unwrap_or(false);
    if wayland && !force_x11 {
        return "Wayland";
    }
    let display = std::env::var("DISPLAY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    if display && crate::x11_available() {
        return "X11";
    }
    if wayland {
        return "Wayland";
    }
    "Headless"
}

#[cfg(target_os = "linux")]
fn exe_name_for_pid(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    let proc_dir = PathBuf::from(format!("/proc/{pid}"));
    if let Ok(target) = std::fs::read_link(proc_dir.join("exe"))
        && let Some(name) = target.file_name()
    {
        let text = name.to_string_lossy().trim().to_string();
        if !text.is_empty() {
            return text;
        }
    }
    if let Ok(comm) = std::fs::read_to_string(proc_dir.join("comm")) {
        return comm.trim().to_string();
    }
    String::new()
}

#[cfg(target_os = "linux")]
fn grim_works() -> bool {
    static GRIM_OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *GRIM_OK.get_or_init(|| {
        let wayland = std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        if !wayland {
            return false;
        }
        let probe = std::env::temp_dir().join(format!("ahk-grim-probe-{}.png", std::process::id()));
        let Ok(mut child) = std::process::Command::new("grim")
            .args(["-g", "0,0 1x1"])
            .arg(&probe)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        else {
            return false;
        };
        let start = Instant::now();
        let ok = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) => {
                    if start.elapsed() >= Duration::from_millis(500) {
                        let _ = child.kill();
                        let _ = child.wait();
                        break false;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(_) => break false,
            }
        };
        let _ = std::fs::remove_file(&probe);
        ok
    })
}

#[cfg(target_os = "linux")]
fn detect_compositor(backend: &str) -> String {
    if backend != "Wayland" {
        return String::new();
    }
    if let Some(comp) = crate::wayland::compositor::Compositor::detect() {
        return match comp {
            crate::wayland::compositor::Compositor::Hyprland => "Hyprland",
            crate::wayland::compositor::Compositor::Sway => "Sway",
            crate::wayland::compositor::Compositor::Niri => "Niri",
            crate::wayland::compositor::Compositor::KWin => "KWin",
            crate::wayland::compositor::Compositor::Gnome => "GNOME",
        }
        .to_string();
    }
    for var in ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION"] {
        if let Ok(val) = std::env::var(var) {
            let lower = val.to_ascii_lowercase();
            if lower.contains("cosmic") {
                return "COSMIC".to_string();
            }
            if lower.contains("hyprland") {
                return "Hyprland".to_string();
            }
            if lower.contains("sway") {
                return "Sway".to_string();
            }
            if lower.contains("niri") {
                return "Niri".to_string();
            }
            if lower.contains("kde") || lower.contains("plasma") {
                return "KWin".to_string();
            }
            if lower.contains("gnome") {
                return "GNOME".to_string();
            }
            if lower.contains("river") {
                return "River".to_string();
            }
            if lower.contains("labwc") {
                return "labwc".to_string();
            }
            if lower.contains("wayfire") {
                return "Wayfire".to_string();
            }
            if lower.contains("weston") {
                return "Weston".to_string();
            }
        }
    }
    String::new()
}

#[cfg(target_os = "linux")]
fn normalize_pixel_hex(raw: String) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "N/A".to_string();
    }
    if trimmed.starts_with('#') && trimmed.len() == 7 {
        return trimmed.to_ascii_uppercase();
    }
    trimmed.to_string()
}

#[cfg(target_os = "linux")]
fn normalize_app_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Best-effort `/proc` PID resolution when a Wayland foreign-toplevel protocol
/// gives `app_id` (e.g. `kitty`, `com.system76.CosmicFiles`) without a PID.
#[cfg(target_os = "linux")]
fn resolve_pid_from_app_id(app_id: &str, ignore_pids: &[u32]) -> u32 {
    let trimmed = app_id.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let full_lower = trimmed.to_ascii_lowercase();
    let tail = trimmed.rsplit('.').next().unwrap_or(trimmed);
    let tail_lower = tail.to_ascii_lowercase();
    let tail_norm = normalize_app_token(tail);
    let full_norm = normalize_app_token(trimmed);
    let own_pid = std::process::id();

    let Ok(entries) = std::fs::read_dir("/proc") else {
        return 0;
    };
    let mut fuzzy_hit = 0u32;
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Ok(pid) = fname.to_string_lossy().parse::<u32>() else {
            continue;
        };
        if pid == 0 || pid == own_pid || ignore_pids.contains(&pid) {
            continue;
        }
        let proc_dir = entry.path();
        let exe_name = std::fs::read_link(proc_dir.join("exe"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let comm = std::fs::read_to_string(proc_dir.join("comm"))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        for cand in [&exe_name, &comm] {
            if cand.is_empty() {
                continue;
            }
            let c_lower = cand.to_ascii_lowercase();
            if c_lower == full_lower || c_lower == tail_lower {
                return pid;
            }
            if fuzzy_hit == 0 {
                let c_norm = normalize_app_token(cand);
                if !c_norm.is_empty() && (c_norm == tail_norm || c_norm == full_norm) {
                    fuzzy_hit = pid;
                }
            }
        }
    }
    fuzzy_hit
}

#[cfg(target_os = "linux")]
fn current_pointer_and_pixel(
    backend: &str,
    lab: &mut crate::LabDesktop,
    x11: &mut Option<crate::x11::X11Desktop>,
    ignore_pids: &[u32],
) -> ((i32, i32), String) {
    let can_grim = grim_works();
    let pos = if backend == "Wayland" {
        crate::wayland::compositor::cursor_position()
            .or_else(|| x11.as_mut().and_then(|d| d.mouse_position().ok()))
            .or_else(|| lab.mouse_position().ok())
            .unwrap_or((0, 0))
    } else if backend == "X11" {
        x11.as_mut()
            .and_then(|d| d.mouse_position().ok())
            .or_else(|| lab.mouse_position().ok())
            .unwrap_or((0, 0))
    } else {
        lab.mouse_position().ok().unwrap_or((0, 0))
    };

    let mx = pos.0 as i32;
    let my = pos.1 as i32;

    let raw_pixel = if backend == "X11" {
        x11.as_mut()
            .and_then(|d| d.pixel(pos.0, pos.1).ok())
            .or_else(|| if can_grim { lab.pixel(pos.0, pos.1).ok() } else { None })
            .unwrap_or_else(|| "N/A".to_string())
    } else if backend == "Wayland" {
        if can_grim {
            lab.pixel(pos.0, pos.1).ok()
        } else {
            // Only fall back to XWayland pixel sampling when an actual XWayland
            // window sits under the pointer; otherwise XWayland root returns black.
            x11.as_mut().and_then(|d| {
                let has_xwin = d
                    .top_window_at(pos.0, pos.1, ignore_pids)
                    .ok()
                    .flatten()
                    .is_some();
                if has_xwin {
                    d.pixel(pos.0, pos.1).ok()
                } else {
                    None
                }
            })
        }
        .unwrap_or_else(|| "N/A".to_string())
    } else {
        "N/A".to_string()
    };

    ((mx, my), normalize_pixel_hex(raw_pixel))
}

#[cfg(target_os = "linux")]
fn collect_visible_text_bounded(address: &str, win_node: &crate::atspi::Node) -> String {
    const MAX_DEPTH: usize = 3;
    const MAX_NODES: usize = 28;
    const MAX_BYTES: usize = 1600;

    fn walk(
        address: &str,
        node: &crate::atspi::Node,
        depth: usize,
        visited: &mut usize,
        bytes: &mut usize,
        lines: &mut Vec<String>,
    ) {
        if depth > MAX_DEPTH || *visited >= MAX_NODES || *bytes >= MAX_BYTES {
            return;
        }
        *visited += 1;
        let label = crate::atspi::name(address, node);
        let candidate = if label.trim().is_empty() {
            let ifaces = crate::atspi::interfaces(address, node);
            if ifaces.iter().any(|i| i.eq_ignore_ascii_case("Text")) {
                crate::atspi::text(address, node).unwrap_or_default()
            } else {
                String::new()
            }
        } else {
            label
        };
        let trimmed = candidate.trim();
        if !trimmed.is_empty() && !lines.iter().any(|existing| existing == trimmed) {
            let clipped = sanitize_single_line(trimmed, 200);
            *bytes += clipped.len() + 1;
            lines.push(clipped);
        }
        if depth == MAX_DEPTH {
            return;
        }
        for child in crate::atspi::children(address, node)
            .unwrap_or_default()
            .into_iter()
            .take(12)
        {
            if *visited >= MAX_NODES || *bytes >= MAX_BYTES {
                break;
            }
            walk(address, &child, depth + 1, visited, bytes, lines);
        }
    }

    let mut visited = 0usize;
    let mut bytes = 0usize;
    let mut lines = Vec::new();
    walk(address, win_node, 0, &mut visited, &mut bytes, &mut lines);
    lines.join("\n")
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct InspectedWindow {
    id: i64,
    title: String,
    class: String,
    exe: String,
    pid: u32,
    rect: (i32, i32, i32, i32),
    atspi_node: Option<crate::atspi::Node>,
}

#[cfg(target_os = "linux")]
fn inspect_wayland_window(
    cache: &mut SpySessionCache,
    follow_mouse: bool,
    mx: i32,
    my: i32,
    atspi_addr: Option<&str>,
    ignore_pids: &[u32],
    has_previous: bool,
) -> InspectedWindow {
    let mut win_id = 0i64;
    let mut win_title = String::new();
    let mut win_class = String::new();
    let mut win_exe = String::new();
    let mut win_pid = 0u32;
    let mut win_rect = (0, 0, 0, 0);
    let mut atspi_win_node: Option<crate::atspi::Node> = None;

    // Query compositor IPC independently so GNOME, KWin, Hyprland, Sway, and Niri
    // still report full window metadata even when ext-foreign-toplevel is absent.
    let compositor_rich = crate::wayland::compositor::list_windows_rich()
        .and_then(|res| res.ok())
        .unwrap_or_default();

    let mut matched_from_protocol = false;
    let windows = cache.wayland_windows();
    if !windows.is_empty() {
        // Try matching by point against protocol geometry first when following mouse.
        let mut matched: Option<(i64, crate::wayland::Window)> = None;
        if follow_mouse {
            let mut best_area = i64::MAX;
            for (id, w) in &windows {
                if !has_previous && w.title.starts_with("AHK Window Spy") {
                    continue;
                }
                if let Some(g) = w.geometry
                    && g.width > 0
                    && g.height > 0
                    && mx >= g.x
                    && mx < g.x + g.width
                    && my >= g.y
                    && my < g.y + g.height
                {
                    let area = (g.width as i64).saturating_mul(g.height as i64);
                    if area < best_area {
                        best_area = area;
                        matched = Some((*id, w.clone()));
                    }
                }
            }
        }
        if matched.is_none() {
            matched = windows
                .iter()
                .find(|(_, w)| w.active && (has_previous || !w.title.starts_with("AHK Window Spy")))
                .or_else(|| {
                    windows
                        .iter()
                        .find(|(_, w)| has_previous || !w.title.starts_with("AHK Window Spy"))
                })
                .or_else(|| windows.first())
                .cloned();
        }
        if let Some((id, w)) = matched {
            matched_from_protocol = true;
            win_id = id;
            win_title = w.title.clone();
            win_class = w.app_id.clone();
            if let Some(g) = w.geometry {
                win_rect = (g.x, g.y, g.width, g.height);
            }
            if let Some(cw) = compositor_rich.iter().find(|cw| {
                (!w.app_id.is_empty() && cw.info.class == w.app_id && cw.info.title == w.title)
                    || (!w.title.is_empty() && cw.info.title == w.title)
            }) {
                if cw.info.pid > 0 {
                    win_pid = u32::try_from(cw.info.pid).unwrap_or(0);
                }
                if !cw.info.exe.is_empty() {
                    win_exe = cw.info.exe.clone();
                }
                if win_rect == (0, 0, 0, 0)
                    && let Some(g) = cw.geometry
                {
                    win_rect = (g.x as i32, g.y as i32, g.width as i32, g.height as i32);
                }
            }
        }
    }

    if !matched_from_protocol && !compositor_rich.is_empty() {
        let hit_info = if follow_mouse {
            crate::wayland::compositor::hit_test_windows(&compositor_rich, mx as i64, my as i64)
        } else {
            None
        };
        let picked = hit_info
            .and_then(|hit| {
                compositor_rich
                    .iter()
                    .find(|cw| cw.info.id == hit.id && cw.info.title == hit.title)
            })
            .or_else(|| compositor_rich.iter().find(|cw| cw.info.active))
            .or_else(|| compositor_rich.first());
        if let Some(cw) = picked {
            win_id = cw.info.id;
            win_title = cw.info.title.clone();
            win_class = cw.info.class.clone();
            win_exe = cw.info.exe.clone();
            if cw.info.pid > 0 {
                win_pid = u32::try_from(cw.info.pid).unwrap_or(0);
            }
            if let Some(g) = cw.geometry {
                win_rect = (g.x as i32, g.y as i32, g.width as i32, g.height as i32);
            }
        }
    }

    if win_pid == 0 && !win_class.is_empty() {
        win_pid = cache.resolve_pid_cached(&win_class, ignore_pids);
    }

    if let Some(addr) = atspi_addr {
        // Match AT-SPI2 window by compositor title & PID first (handles Wayland
        // clients whose AT-SPI2 extents report (0, 0) regardless of position).
        if !win_title.is_empty() || win_pid != 0 {
            atspi_win_node = crate::atspi::find_window_node(
                addr,
                &win_title,
                (win_pid != 0).then_some(win_pid),
                ignore_pids,
            );
        }
        if atspi_win_node.is_none()
            && follow_mouse
            && let Ok(Some((title, node))) =
                crate::atspi::the_window_at_ignoring(addr, mx as i64, my as i64, ignore_pids)
        {
            atspi_win_node = Some(node.clone());
            if win_title.is_empty() {
                win_title = title;
            }
        }
        if let Some(node) = atspi_win_node.as_ref() {
            if win_rect == (0, 0, 0, 0)
                && let Some((x, y, w, h)) = crate::atspi::extents(addr, node)
            {
                win_rect = (x as i32, y as i32, w as i32, h as i32);
            }
            if win_pid == 0
                && let Some(pid) = crate::atspi::pid_of_bus(addr, &node.bus)
            {
                win_pid = pid;
            }
        }
    }

    if win_exe.is_empty() && win_pid != 0 {
        win_exe = exe_name_for_pid(win_pid);
    }
    InspectedWindow {
        id: win_id,
        title: win_title,
        class: win_class,
        exe: win_exe,
        pid: win_pid,
        rect: win_rect,
        atspi_node: atspi_win_node,
    }
}

#[cfg(target_os = "linux")]
fn inspect_x11_window(
    x11: &mut crate::x11::X11Desktop,
    follow_mouse: bool,
    mx: i32,
    my: i32,
    atspi_addr: Option<&str>,
    ignore_pids: &[u32],
    has_previous: bool,
) -> InspectedWindow {
    // When we already have a captured target (`has_previous`), do not skip `ignore_pids`
    // in `top_window_at` so moving the pointer onto Window Spy itself triggers
    // `preserved_self` instead of inspecting behind the Spy window. On first capture
    // or `--once`, skip `ignore_pids` to land on a real target immediately.
    let filter_pids: &[u32] = if has_previous { &[] } else { ignore_pids };
    let mut win_id = if follow_mouse {
        x11.top_window_at(mx as i64, my as i64, filter_pids)
            .ok()
            .flatten()
            .unwrap_or(0)
    } else {
        x11.windows()
            .ok()
            .and_then(|list| {
                list.into_iter()
                    .find(|w| w.active && !filter_pids.contains(&(w.pid.max(0) as u32)))
                    .map(|w| w.id)
            })
            .unwrap_or(0)
    };
    if win_id == 0 {
        win_id = x11
            .windows()
            .ok()
            .and_then(|list| {
                list.into_iter()
                    .find(|w| w.active && !filter_pids.contains(&(w.pid.max(0) as u32)))
                    .map(|w| w.id)
            })
            .unwrap_or(0);
    }
    let info = if win_id > 0 {
        x11.window_by_id(win_id)
    } else {
        None
    };
    let (win_title, win_class, mut win_exe, win_pid) = match info {
        Some(w) => (
            w.title,
            w.class,
            w.exe,
            u32::try_from(w.pid).unwrap_or(0),
        ),
        None => (String::new(), String::new(), String::new(), 0),
    };
    if win_exe.is_empty() && win_pid != 0 {
        win_exe = exe_name_for_pid(win_pid);
    }
    let mut win_rect = if win_id > 0 {
        x11.window_geometry_by_id(win_id)
            .map(|g| (g.x as i32, g.y as i32, g.width as i32, g.height as i32))
            .unwrap_or((0, 0, 0, 0))
    } else {
        (0, 0, 0, 0)
    };
    if win_rect == (0, 0, 0, 0)
        && !win_title.is_empty()
        && let Ok(Some(geom)) = x11.window_geometry(&win_title, ahk::desktop::TitleMatch::Exact)
    {
        win_rect = (
            geom.x as i32,
            geom.y as i32,
            geom.width as i32,
            geom.height as i32,
        );
    }
    let is_self_window =
        (win_pid != 0 && ignore_pids.contains(&win_pid)) || win_title.starts_with("AHK Window Spy");
    let atspi_win_node = if is_self_window {
        None
    } else {
        atspi_addr.and_then(|addr| {
            if !win_title.is_empty() || win_pid != 0 {
                crate::atspi::find_window_node(
                    addr,
                    &win_title,
                    (win_pid != 0).then_some(win_pid),
                    ignore_pids,
                )
            } else {
                None
            }
        })
    };
    if win_rect == (0, 0, 0, 0)
        && let (Some(addr), Some(node)) = (atspi_addr, atspi_win_node.as_ref())
        && let Some((x, y, w, h)) = crate::atspi::extents(addr, node)
    {
        win_rect = (x as i32, y as i32, w as i32, h as i32);
    }
    InspectedWindow {
        id: win_id,
        title: win_title,
        class: win_class,
        exe: win_exe,
        pid: win_pid,
        rect: win_rect,
        atspi_node: atspi_win_node,
    }
}

/// Perform one synchronous Linux + AT-SPI2 capture at the current pointer position.
#[cfg(target_os = "linux")]
pub fn capture_once() -> LinuxSpySnapshot {
    let own = [std::process::id()];
    capture_snapshot(true, None, &own)
}

/// Core Linux snapshot capture safe for both CLI and background GUI worker.
#[cfg(target_os = "linux")]
pub fn capture_snapshot(
    follow_mouse: bool,
    previous: Option<&LinuxSpySnapshot>,
    ignore_pids: &[u32],
) -> LinuxSpySnapshot {
    let mut lab = crate::LabDesktop::new();
    let mut x11 = if crate::x11_available() {
        Some(crate::x11::X11Desktop::new())
    } else {
        None
    };
    let mut cache = SpySessionCache::default();
    capture_snapshot_with_desktops(
        follow_mouse,
        previous,
        ignore_pids,
        &mut lab,
        &mut x11,
        &mut cache,
    )
}

/// Stream live console lines reusing persistent desktop handles and session caches.
#[cfg(target_os = "linux")]
pub fn run_console_loop() -> ! {
    let own = [std::process::id()];
    let mut lab = crate::LabDesktop::new();
    let mut x11 = if crate::x11_available() {
        Some(crate::x11::X11Desktop::new())
    } else {
        None
    };
    let mut cache = SpySessionCache::default();
    let mut prev = LinuxSpySnapshot::default();
    let mut last = String::new();
    loop {
        let snap = capture_snapshot_with_desktops(
            true,
            Some(&prev),
            &own,
            &mut lab,
            &mut x11,
            &mut cache,
        );
        let line = snap.format_console_line();
        if line != last {
            println!("{line}");
            last = line;
        }
        prev = snap;
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(target_os = "linux")]
fn capture_snapshot_with_desktops(
    follow_mouse: bool,
    previous: Option<&LinuxSpySnapshot>,
    ignore_pids: &[u32],
    lab: &mut crate::LabDesktop,
    x11: &mut Option<crate::x11::X11Desktop>,
    cache: &mut SpySessionCache,
) -> LinuxSpySnapshot {
    let backend = detect_backend();
    let compositor = detect_compositor(backend);

    let ((mx, my), pixel_hex) = current_pointer_and_pixel(backend, lab, x11, ignore_pids);
    let atspi_addr = crate::atspi::cached_address();

    let has_previous = previous
        .is_some_and(|prev| !prev.window_title.is_empty() || prev.window_id != 0);

    // 1. Inspect the window FIRST so Wayland compositor geometry + PID + title
    //    are available for Wayland-relative AT-SPI2 coordinate translation, and so
    //    hovering Window Spy short-circuits before walking AT-SPI2.
    let InspectedWindow {
        id: window_id,
        title: mut window_title,
        class: mut window_class,
        exe: mut window_exe,
        pid: mut window_pid,
        rect: mut window_rect,
        atspi_node: mut atspi_win_node,
    } = if backend == "X11" {
        if let Some(x11_ref) = x11.as_mut() {
            inspect_x11_window(
                x11_ref,
                follow_mouse,
                mx,
                my,
                atspi_addr.as_deref().ok(),
                ignore_pids,
                has_previous,
            )
        } else {
            InspectedWindow::default()
        }
    } else if backend == "Wayland" {
        inspect_wayland_window(
            cache,
            follow_mouse,
            mx,
            my,
            atspi_addr.as_deref().ok(),
            ignore_pids,
            has_previous,
        )
    } else {
        InspectedWindow::default()
    };

    let hovering_self_window = (window_pid != 0 && ignore_pids.contains(&window_pid))
        || window_title.starts_with("AHK Window Spy");
    if hovering_self_window
        && let Some(prev) = previous
        && has_previous
    {
        let mut kept = prev.clone();
        kept.mouse_x = mx;
        kept.mouse_y = my;
        kept.pixel_hex = pixel_hex;
        kept.preserved_self = true;
        return kept;
    }

    // 2. Inspect the AT-SPI2 element using the matched window node + geometry.
    let mut a11y_disabled = false;
    let (atspi_elem, atspi_status) = match &atspi_addr {
        Ok(addr) => {
            let comp_rect = (window_rect.2 > 0 && window_rect.3 > 0).then_some((
                window_rect.0 as i64,
                window_rect.1 as i64,
                window_rect.2 as i64,
                window_rect.3 as i64,
            ));
            let found = if follow_mouse {
                if let Some(win_node) = atspi_win_node.as_ref() {
                    let mut hit = crate::atspi::element_in_window_at(
                        addr,
                        win_node,
                        mx as i64,
                        my as i64,
                        comp_rect,
                    );
                    // On Wayland compositors without window geometry (e.g. COSMIC),
                    // if pointer coords missed the window's (0, 0)-relative box and
                    // landed on the outer frame, prefer a focused widget inside that
                    // same application when available.
                    if comp_rect.is_none()
                        && hit.as_ref().is_some_and(|h| h.path == win_node.path)
                        && let Some(focused) =
                            crate::atspi::focused_element_ignoring(addr, ignore_pids)
                        && focused.bus == win_node.bus
                    {
                        hit = Some(focused);
                    }
                    hit
                } else {
                    crate::atspi::element_at_point_ignoring(addr, mx as i64, my as i64, ignore_pids)
                        .or_else(|| crate::atspi::focused_element_ignoring(addr, ignore_pids))
                }
            } else {
                crate::atspi::focused_element_ignoring(addr, ignore_pids)
            };
            match found {
                Some(info) => (Some(info), "OK".to_string()),
                None => {
                    if cache.is_a11y_enabled() == Some(false) {
                        a11y_disabled = true;
                        (
                            None,
                            "AT-SPI2 disabled in session (org.a11y.Status.IsEnabled=false) — click 'Enable AT-SPI2' or pass --enable-atspi".to_string(),
                        )
                    } else {
                        (None, "No AT-SPI2 element found".to_string())
                    }
                }
            }
        }
        Err(err) => (None, err.clone()),
    };

    if let Some(elem) = atspi_elem.as_ref() {
        if elem.pid != 0
            && ignore_pids.contains(&elem.pid)
            && let Some(prev) = previous
            && has_previous
        {
            let mut kept = prev.clone();
            kept.mouse_x = mx;
            kept.mouse_y = my;
            kept.pixel_hex = pixel_hex;
            kept.preserved_self = true;
            return kept;
        }
        if window_pid == 0 && elem.pid != 0 {
            window_pid = elem.pid;
        }
        if window_class.is_empty() && !elem.application.is_empty() {
            window_class = elem.application.clone();
        }
        if window_title.is_empty() && !elem.application.is_empty() {
            window_title = elem.application.clone();
        }
        if window_exe.is_empty() && window_pid != 0 {
            window_exe = exe_name_for_pid(window_pid);
        }
        if window_rect == (0, 0, 0, 0) && elem.rect.2 > 0 && elem.rect.3 > 0 {
            window_rect = elem.rect;
        }
        if atspi_win_node.is_none() && !elem.bus.is_empty() && !elem.path.is_empty() {
            atspi_win_node = Some(crate::atspi::Node {
                bus: elem.bus.clone(),
                path: elem.path.clone(),
            });
        }
    }

    let win_mouse_x = mx - window_rect.0;
    let win_mouse_y = my - window_rect.1;
    let client_mouse_x = win_mouse_x;
    let client_mouse_y = win_mouse_y;

    let (control_classnn, control_name, control_text, control_rect) = match &atspi_elem {
        Some(elem) => {
            let cls = crate::atspi::class_for_role(&elem.role)
                .unwrap_or(&elem.role)
                .to_string();
            let txt = if elem.text.is_empty() {
                elem.name.clone()
            } else {
                elem.text.clone()
            };
            (cls, elem.name.clone(), txt, elem.rect)
        }
        None => (String::new(), String::new(), String::new(), (0, 0, 0, 0)),
    };

    let visible_text = match (atspi_addr.as_deref(), atspi_win_node.as_ref()) {
        (Ok(addr), Some(win_node)) => cache.visible_text_for(addr, win_node),
        _ => String::new(),
    };

    LinuxSpySnapshot {
        mouse_x: mx,
        mouse_y: my,
        win_mouse_x,
        win_mouse_y,
        client_mouse_x,
        client_mouse_y,
        pixel_hex,
        backend: backend.to_string(),
        compositor,
        window_id,
        window_title,
        window_class,
        window_exe,
        window_pid,
        window_rect,
        control_classnn,
        control_name,
        control_text,
        control_rect,
        visible_text,
        atspi: atspi_elem,
        atspi_status,
        a11y_disabled,
        preserved_self: false,
    }
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct EventLogStore {
    records: VecDeque<LinuxSpyEventRecord>,
    next_seq: u64,
    version: u64,
    start_unix_ms: u64,
}

#[cfg(target_os = "linux")]
struct EventCoords {
    mouse_x: i32,
    mouse_y: i32,
    win_x: Option<i32>,
    win_y: Option<i32>,
    client_x: Option<i32>,
    client_y: Option<i32>,
}

#[cfg(target_os = "linux")]
struct EventWindowCtx {
    title: String,
    class: String,
    exe: String,
    pid: u32,
}

#[cfg(target_os = "linux")]
struct EventAtspiCtx {
    role: String,
    name: String,
    application: String,
    path: String,
}

#[cfg(target_os = "linux")]
struct EventContextParts {
    coords: EventCoords,
    window: Option<EventWindowCtx>,
    atspi: Option<EventAtspiCtx>,
}

#[cfg(target_os = "linux")]
impl EventLogStore {
    fn push(
        &mut self,
        category: LinuxEventCategory,
        event_type: String,
        detail: String,
        key_name: Option<String>,
        ctx: EventContextParts,
    ) {
        let now_ms = now_unix_ms();
        if self.start_unix_ms == 0 {
            self.start_unix_ms = now_ms;
        }
        self.next_seq += 1;
        let seq = self.next_seq;
        let elapsed_ms = now_ms.saturating_sub(self.start_unix_ms);
        let (window_title, window_class, window_exe, window_pid) = match ctx.window {
            Some(w) => (Some(w.title), Some(w.class), Some(w.exe), Some(w.pid)),
            None => (None, None, None, None),
        };
        let (atspi_role, atspi_name, atspi_app, atspi_path) = match ctx.atspi {
            Some(a) => (Some(a.role), Some(a.name), Some(a.application), Some(a.path)),
            None => (None, None, None, None),
        };
        let rec = LinuxSpyEventRecord {
            seq,
            timestamp_ms: now_ms,
            timestamp_iso: format_unix_ms_iso(now_ms),
            elapsed_ms,
            category,
            event_type,
            detail,
            key_name,
            mouse_x: ctx.coords.mouse_x,
            mouse_y: ctx.coords.mouse_y,
            win_x: ctx.coords.win_x,
            win_y: ctx.coords.win_y,
            client_x: ctx.coords.client_x,
            client_y: ctx.coords.client_y,
            window_title,
            window_class,
            window_exe,
            window_pid,
            atspi_role,
            atspi_name,
            atspi_app,
            atspi_path,
        };
        if self.records.len() >= MAX_STORED_EVENTS {
            self.records.pop_front();
        }
        self.records.push_back(rec);
        self.version = self.version.wrapping_add(1);
    }
}

/// Multi-source Linux event capture controller (`dbus-monitor`, AT-SPI2 bus, and desktop poller).
#[cfg(target_os = "linux")]
pub struct LinuxEventCapture {
    pub filter: Arc<LinuxEventFilter>,
    store: Arc<Mutex<EventLogStore>>,
    stop: Arc<AtomicBool>,
    children: Arc<Mutex<Vec<std::process::Child>>>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

#[cfg(target_os = "linux")]
impl LinuxEventCapture {
    pub fn start(
        filter: Arc<LinuxEventFilter>,
        latest_snap: Arc<Mutex<LinuxSpySnapshot>>,
    ) -> Self {
        let store = Arc::new(Mutex::new(EventLogStore::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let children: Arc<Mutex<Vec<std::process::Child>>> = Arc::new(Mutex::new(Vec::new()));
        let mut threads = Vec::new();

        // 1. Session D-Bus monitor thread (`dbus-monitor --session`)
        threads.push(spawn_dbus_monitor_thread(
            None,
            LinuxEventCategory::Dbus,
            Arc::clone(&filter),
            Arc::clone(&store),
            Arc::clone(&latest_snap),
            Arc::clone(&stop),
            Arc::clone(&children),
        ));

        // 2. AT-SPI2 bus monitor thread (`dbus-monitor --address=<atspi>`)
        if let Ok(addr) = crate::atspi::cached_address() {
            threads.push(spawn_dbus_monitor_thread(
                Some(addr),
                LinuxEventCategory::Atspi,
                Arc::clone(&filter),
                Arc::clone(&store),
                Arc::clone(&latest_snap),
                Arc::clone(&stop),
                Arc::clone(&children),
            ));
        }

        // 3. Desktop poller thread (Keyboard, Mouse Move, Display focus/window changes)
        threads.push(spawn_desktop_poller_thread(
            Arc::clone(&filter),
            Arc::clone(&store),
            Arc::clone(&latest_snap),
            Arc::clone(&stop),
        ));

        Self {
            filter,
            store,
            stop,
            children,
            threads,
        }
    }

    pub fn records_snapshot(&self) -> Vec<LinuxSpyEventRecord> {
        self.store
            .lock()
            .map(|g| g.records.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.store.lock() {
            g.records.clear();
            g.next_seq = 0;
            g.start_unix_ms = 0;
            g.version = g.version.wrapping_add(1);
        }
    }

    pub fn poll_updates(&self, last_version: &mut u64) -> Option<(usize, Vec<LinuxSpyEventRecord>)> {
        let g = self.store.lock().ok()?;
        if g.version == *last_version {
            return None;
        }
        *last_version = g.version;
        let total = g.records.len();
        let start = total.saturating_sub(300);
        let slice = g.records.iter().skip(start).cloned().collect();
        Some((total, slice))
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(mut guard) = self.children.lock() {
            for child in guard.iter_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
            guard.clear();
        }
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
    }
}

#[cfg(target_os = "linux")]
fn context_from_snap(filter: &LinuxEventFilter, snap: &LinuxSpySnapshot) -> EventContextParts {
    let coords = EventCoords {
        mouse_x: snap.mouse_x,
        mouse_y: snap.mouse_y,
        win_x: Some(snap.win_mouse_x),
        win_y: Some(snap.win_mouse_y),
        client_x: Some(snap.client_mouse_x),
        client_y: Some(snap.client_mouse_y),
    };
    let window = if filter.grab_window.load(Ordering::Relaxed)
        && (!snap.window_title.is_empty() || !snap.window_class.is_empty())
    {
        Some(EventWindowCtx {
            title: snap.window_title.clone(),
            class: snap.window_class.clone(),
            exe: snap.window_exe.clone(),
            pid: snap.window_pid,
        })
    } else {
        None
    };
    let atspi = if filter.grab_atspi.load(Ordering::Relaxed) {
        snap.atspi.as_ref().map(|a| EventAtspiCtx {
            role: a.role.clone(),
            name: a.name.clone(),
            application: a.application.clone(),
            path: a.ancestor_path.clone(),
        })
    } else {
        None
    };
    EventContextParts {
        coords,
        window,
        atspi,
    }
}

#[cfg(target_os = "linux")]
fn spawn_dbus_monitor_thread(
    address: Option<String>,
    category: LinuxEventCategory,
    filter: Arc<LinuxEventFilter>,
    store: Arc<Mutex<EventLogStore>>,
    latest_snap: Arc<Mutex<LinuxSpySnapshot>>,
    stop: Arc<AtomicBool>,
    children: Arc<Mutex<Vec<std::process::Child>>>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let is_enabled = || match category {
            LinuxEventCategory::Dbus => filter.dbus.load(Ordering::Relaxed),
            LinuxEventCategory::Atspi => filter.atspi.load(Ordering::Relaxed),
            _ => false,
        };
        // Lazy start: avoid spawning idle `dbus-monitor` processes until the
        // user actually enables D-Bus or AT-SPI event capture.
        while !stop.load(Ordering::Relaxed) && !is_enabled() {
            std::thread::sleep(Duration::from_millis(200));
        }
        if stop.load(Ordering::Relaxed) {
            return;
        }

        let mut cmd = std::process::Command::new("dbus-monitor");
        if let Some(addr) = address {
            cmd.arg(format!("--address={addr}"));
        } else {
            cmd.arg("--session");
        }
        cmd.stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());

        let Ok(mut child) = cmd.spawn() else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return;
        };
        if let Ok(mut guard) = children.lock() {
            guard.push(child);
        }

        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        while !stop.load(Ordering::Relaxed) {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if !filter.recording.load(Ordering::Relaxed) || !is_enabled() {
                        continue;
                    }
                    let Some((raw_type, summary)) = parse_dbus_monitor_line(&line) else {
                        continue;
                    };
                    let event_type = if category == LinuxEventCategory::Atspi {
                        raw_type.replace("DBUS_", "ATSPI_")
                    } else {
                        raw_type
                    };
                    let snap = latest_snap
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    let ctx = context_from_snap(&filter, &snap);
                    if let Ok(mut g) = store.lock() {
                        g.push(category, event_type, summary, None, ctx);
                    }
                }
            }
        }
    })
}

#[cfg(target_os = "linux")]
fn poll_keys_down_merged(
    backend: &str,
    lab: &mut crate::LabDesktop,
    x11: &mut Option<crate::x11::X11Desktop>,
) -> Vec<String> {
    let mut keys = if backend == "X11" {
        x11.as_mut()
            .and_then(|d| d.keys_down().ok())
            .unwrap_or_default()
    } else {
        lab.keys_down().ok().unwrap_or_default()
    };
    if keys.is_empty() {
        keys = if backend == "X11" {
            lab.keys_down().ok().unwrap_or_default()
        } else {
            x11.as_mut()
                .and_then(|d| d.keys_down().ok())
                .unwrap_or_default()
        };
    }
    keys
}

#[cfg(target_os = "linux")]
fn spawn_desktop_poller_thread(
    filter: Arc<LinuxEventFilter>,
    store: Arc<Mutex<EventLogStore>>,
    latest_snap: Arc<Mutex<LinuxSpySnapshot>>,
    stop: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut lab = crate::LabDesktop::new();
        let mut x11 = if crate::x11_available() {
            Some(crate::x11::X11Desktop::new())
        } else {
            None
        };
        let backend = detect_backend();
        let mut prev_keys: Vec<String> = Vec::new();
        let mut prev_buttons: Vec<String> = Vec::new();
        let mut prev_pos: Option<(i32, i32)> = None;
        let mut prev_move_time = Instant::now();
        let mut prev_win: Option<(i64, String)> = None;

        while !stop.load(Ordering::Relaxed) {
            if filter.recording.load(Ordering::Relaxed) {
                let snap = latest_snap
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();

                if filter.keyboard.load(Ordering::Relaxed) {
                    let keys = poll_keys_down_merged(backend, &mut lab, &mut x11);

                    for k in &keys {
                        if !prev_keys.contains(k) {
                            let ctx = context_from_snap(&filter, &snap);
                            if let Ok(mut g) = store.lock() {
                                g.push(
                                    LinuxEventCategory::Keyboard,
                                    "KeyDown".to_string(),
                                    String::new(),
                                    Some(k.clone()),
                                    ctx,
                                );
                            }
                        }
                    }
                    for k in &prev_keys {
                        if !keys.contains(k) {
                            let ctx = context_from_snap(&filter, &snap);
                            if let Ok(mut g) = store.lock() {
                                g.push(
                                    LinuxEventCategory::Keyboard,
                                    "KeyUp".to_string(),
                                    String::new(),
                                    Some(k.clone()),
                                    ctx,
                                );
                            }
                        }
                    }
                    prev_keys = keys;
                }

                if filter.mouse.load(Ordering::Relaxed)
                    && let Some(buttons) = x11
                        .as_mut()
                        .and_then(|d| d.pointer_buttons_down().ok())
                {
                    for b in &buttons {
                        if !prev_buttons.contains(b) {
                            let ctx = context_from_snap(&filter, &snap);
                            if let Ok(mut g) = store.lock() {
                                g.push(
                                    LinuxEventCategory::Mouse,
                                    "MouseDown".to_string(),
                                    String::new(),
                                    Some(b.clone()),
                                    ctx,
                                );
                            }
                        }
                    }
                    for b in &prev_buttons {
                        if !buttons.contains(b) {
                            let ctx = context_from_snap(&filter, &snap);
                            if let Ok(mut g) = store.lock() {
                                g.push(
                                    LinuxEventCategory::Mouse,
                                    "MouseUp".to_string(),
                                    String::new(),
                                    Some(b.clone()),
                                    ctx,
                                );
                            }
                        }
                    }
                    prev_buttons = buttons;
                }

                if filter.mouse_move.load(Ordering::Relaxed) {
                    let cur = (snap.mouse_x, snap.mouse_y);
                    let moved = prev_pos
                        .map(|(px, py)| {
                            (cur.0 - px).abs() >= 8 || (cur.1 - py).abs() >= 8
                        })
                        .unwrap_or(false);
                    if moved && prev_move_time.elapsed() >= Duration::from_millis(50) {
                        prev_move_time = Instant::now();
                        let ctx = context_from_snap(&filter, &snap);
                        if let Ok(mut g) = store.lock() {
                            g.push(
                                LinuxEventCategory::Mouse,
                                "MouseMove".to_string(),
                                String::new(),
                                None,
                                ctx,
                            );
                        }
                    }
                    prev_pos = Some(cur);
                }

                if filter.display.load(Ordering::Relaxed) {
                    let cur_win = (snap.window_id, snap.window_title.clone());
                    if let Some((pid, ptitle)) = &prev_win
                        && (*pid != cur_win.0 || *ptitle != cur_win.1)
                    {
                        let event_type = if *pid != cur_win.0 {
                            "FocusChanged"
                        } else {
                            "TitleChanged"
                        };
                        let ctx = context_from_snap(&filter, &snap);
                        if let Ok(mut g) = store.lock() {
                            g.push(
                                LinuxEventCategory::Display,
                                event_type.to_string(),
                                format!("{} [{}]", snap.window_title, snap.window_class),
                                None,
                                ctx,
                            );
                        }
                    }
                    prev_win = Some(cur_win);
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        }
    })
}

/// Find the first Python interpreter on the host that can import PyGObject GTK 3.0.
///
/// Checking `python3`, `/usr/bin/python3`, and versioned interpreters avoids
/// venv/pyenv/conda `python3` shims that lack system `python-gobject` (`gi`).
#[cfg(target_os = "linux")]
pub fn find_gtk3_python() -> Option<&'static str> {
    for candidate in PYTHON_CANDIDATES {
        let Ok(out) = std::process::Command::new(candidate)
            .args([
                "-c",
                "import gi; gi.require_version('Gtk', '3.0'); from gi.repository import Gtk",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
        else {
            continue;
        };
        if out.success() {
            return Some(candidate);
        }
    }
    None
}

/// Check if an interactive Linux GUI session (Wayland or X11 + Python GTK3) is available.
#[cfg(target_os = "linux")]
pub fn has_interactive_gui() -> bool {
    let has_display = std::env::var("WAYLAND_DISPLAY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
        || std::env::var("DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
    has_display && find_gtk3_python().is_some()
}

/// RAII cleanup guard for a temporarily materialized embedded `ahk-spy.py`.
#[cfg(target_os = "linux")]
struct HelperFileGuard {
    path: PathBuf,
    temporary: bool,
}

#[cfg(target_os = "linux")]
impl Drop for HelperFileGuard {
    fn drop(&mut self) {
        if self.temporary {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(target_os = "linux")]
fn materialize_spy_helper_guarded() -> Result<HelperFileGuard, String> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for rel in ["helper/ahk-spy.py", "ahk-spy.py"] {
            let candidate = dir.join(rel);
            if candidate.is_file() {
                return Ok(HelperFileGuard {
                    path: candidate,
                    temporary: false,
                });
            }
        }
    }

    let manifest_helper = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("helper")
        .join("ahk-spy.py");
    if manifest_helper.is_file() {
        return Ok(HelperFileGuard {
            path: manifest_helper,
            temporary: false,
        });
    }

    let base = std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let target = base.join(format!("ahk-spy-{}.py", std::process::id()));
    std::fs::write(&target, EMBEDDED_SPY_HELPER)
        .map_err(|err| format!("failed to materialize {}: {err}", target.display()))?;
    Ok(HelperFileGuard {
        path: target,
        temporary: true,
    })
}

/// Locate `helper/ahk-spy.py` beside the executable, in `CARGO_MANIFEST_DIR`,
/// or materialize the embedded helper script into a runtime/temp file.
#[cfg(target_os = "linux")]
pub fn materialize_spy_helper() -> Result<PathBuf, String> {
    let mut guard = materialize_spy_helper_guarded()?;
    guard.temporary = false;
    Ok(guard.path.clone())
}

#[cfg(target_os = "linux")]
fn hotkey_ctrl_shift_held(
    backend: &str,
    lab: &mut crate::LabDesktop,
    x11: &mut Option<crate::x11::X11Desktop>,
) -> bool {
    let keys = poll_keys_down_merged(backend, lab, x11);
    let has_ctrl = keys.iter().any(|k| {
        let lower = k.to_ascii_lowercase();
        lower == "ctrl" || lower == "control" || lower == "lcontrol" || lower == "rcontrol"
    });
    let has_shift = keys.iter().any(|k| {
        let lower = k.to_ascii_lowercase();
        lower == "shift" || lower == "lshift" || lower == "rshift"
    });
    has_ctrl && has_shift
}

#[cfg(target_os = "linux")]
fn apply_navigated_atspi_node(
    latest_snap: &Arc<Mutex<LinuxSpySnapshot>>,
    addr: &str,
    node: &crate::atspi::Node,
) {
    let mut info = crate::atspi::inspect_node(addr, node);
    if let Ok(mut guard) = latest_snap.lock() {
        // Preserve Wayland screen-space offset when the window is placed away
        // from (0, 0) and the navigated child reports window-relative extents.
        let (wx, wy, ww, wh) = guard.window_rect;
        if ww > 0
            && wh > 0
            && (wx != 0 || wy != 0)
            && info.rect.2 > 0
            && info.rect.3 > 0
            && info.rect.0 >= 0
            && info.rect.1 >= 0
            && info.rect.0 < ww
            && info.rect.1 < wh
            && (info.rect.0 < wx || info.rect.1 < wy)
        {
            info.rect.0 = info.rect.0.saturating_add(wx);
            info.rect.1 = info.rect.1.saturating_add(wy);
        }
        let cls = crate::atspi::class_for_role(&info.role)
            .unwrap_or(&info.role)
            .to_string();
        let txt = if info.text.is_empty() {
            info.name.clone()
        } else {
            info.text.clone()
        };
        guard.control_classnn = cls;
        guard.control_name = info.name.clone();
        guard.control_text = txt;
        guard.control_rect = info.rect;
        guard.atspi = Some(info);
        guard.atspi_status = "OK".to_string();
        guard.a11y_disabled = false;
    }
}

/// Run the Linux GTK3 Window Spy GUI until closed (or one full round-trip when `smoke` is true).
#[cfg(target_os = "linux")]
pub fn run_window_spy_with_options(
    theme_override: Option<ThemePref>,
    open_event_log: bool,
    smoke: bool,
) -> Result<(), String> {
    let has_display = std::env::var("WAYLAND_DISPLAY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
        || std::env::var("DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
    if !has_display {
        return Err("no interactive Wayland/X11 display detected".to_string());
    }
    let Some(python_bin) = find_gtk3_python() else {
        return Err(
            "no Python 3 interpreter with PyGObject GTK 3.0 (`gi`) found (install python3-gi / python-gobject)".to_string(),
        );
    };
    let helper_guard = materialize_spy_helper_guarded()?;
    let mut child = std::process::Command::new(python_bin)
        .arg(&helper_guard.path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|err| format!("failed to start {python_bin} {}: {err}", helper_guard.path.display()))?;
    let helper_pid = child.id();
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "window spy helper took no stdin".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "window spy helper gave no stdout".to_string())?;
    let stderr_buf = Arc::new(Mutex::new(String::new()));
    if let Some(mut stderr) = child.stderr.take() {
        let stderr_sink = Arc::clone(&stderr_buf);
        std::thread::spawn(move || {
            let mut chunk = [0u8; 1024];
            loop {
                match stderr.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Ok(mut buf) = stderr_sink.lock() {
                            buf.push_str(&String::from_utf8_lossy(&chunk[..n]));
                            if buf.len() > 4096 {
                                let drain = buf.len() - 4096;
                                buf.drain(..drain);
                            }
                        }
                    }
                }
            }
        });
    }
    let helper_stderr = || -> String {
        stderr_buf
            .lock()
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let trimmed = line.trim().to_string();
                    if !trimmed.is_empty() && cmd_tx.send(trimmed).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let mut theme_pref = theme_override.unwrap_or_else(load_saved_theme_pref);
    let mut is_dark = resolve_is_dark(theme_pref, detect_os_dark_theme());
    let backend = detect_backend();
    let compositor = detect_compositor(backend);

    let follow_mouse = Arc::new(AtomicBool::new(true));
    let manual_freeze = Arc::new(AtomicBool::new(false));
    let gui_hotkey_freeze = Arc::new(AtomicBool::new(false));
    let nav_locked = Arc::new(AtomicBool::new(false));
    let latest_snap = Arc::new(Mutex::new(LinuxSpySnapshot::default()));
    let stop_flag = Arc::new(AtomicBool::new(false));

    let init_msg = format!(
        "{{\"op\":\"init\",\"theme\":{},\"is_dark\":{},\"open_event_log\":{},\"backend\":{},\"compositor\":{},\"smoke\":{}}}\n",
        json_str(theme_pref.as_str()),
        is_dark,
        open_event_log,
        json_str(backend),
        json_str(&compositor),
        smoke,
    );
    stdin
        .write_all(init_msg.as_bytes())
        .and_then(|_| stdin.flush())
        .map_err(|err| format!("failed to send init to window spy helper: {err}"))?;

    if smoke {
        let ignore_pids = [std::process::id(), helper_pid];
        let snap = capture_snapshot(true, None, &ignore_pids);
        let ready_deadline = Instant::now() + Duration::from_secs(4);
        let mut helper_ready = false;
        while Instant::now() < ready_deadline {
            if let Ok(Some(status)) = child.try_wait() {
                let err_txt = helper_stderr();
                return Err(if err_txt.is_empty() {
                    format!("window spy helper exited early during smoke test ({status})")
                } else {
                    format!("window spy helper exited early during smoke test ({status}): {err_txt}")
                });
            }
            match cmd_rx.recv_timeout(Duration::from_millis(50)) {
                Ok(msg) => {
                    let op = parse_json_string_field(&msg, "op").unwrap_or_default();
                    if op == "ready" {
                        helper_ready = true;
                        break;
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        if !helper_ready {
            let _ = child.kill();
            let _ = child.wait();
            let err_txt = helper_stderr();
            return Err(if err_txt.is_empty() {
                "window spy helper did not report ready within 4s".to_string()
            } else {
                format!("window spy helper did not report ready within 4s: {err_txt}")
            });
        }
        let status = format!(
            "Smoke \u{2022} {} \u{2022} AT-SPI2: {}",
            snap.backend_display(),
            snap.atspi_status
        );
        let atspi_rect = snap.atspi.as_ref().map(|a| a.rect).unwrap_or((0, 0, 0, 0));
        let atspi_sel = snap
            .atspi
            .as_ref()
            .map(AtspiElementInfo::format_selector)
            .unwrap_or_else(|| snap.format_window_section());
        let snap_json = snap.to_json();
        let snap_msg = format!(
            "{{\"op\":\"snapshot\",\"frozen\":false,\"preserved_self\":false,\"a11y_disabled\":{},\"nav_locked\":false,\"status\":{},\"pixel_hex\":{},\"atspi_rect\":[{},{},{},{}],\"atspi_text\":{},\"atspi_tree\":{},\"window_text\":{},\"mouse_text\":{},\"visible_text\":{},\"ahk_snippet\":{},\"atspi_selector\":{},\"snapshot_json\":{}}}\n",
            snap.a11y_disabled,
            json_str(&status),
            json_str(&snap.pixel_hex),
            atspi_rect.0,
            atspi_rect.1,
            atspi_rect.2,
            atspi_rect.3,
            json_str(&snap.format_atspi_section()),
            json_str(&snap.format_atspi_tree_section()),
            json_str(&snap.format_window_section()),
            json_str(&snap.format_mouse_and_control_section()),
            json_str(&snap.format_visible_text_section()),
            json_str(&snap.format_ahk_snippet()),
            json_str(&atspi_sel),
            json_str(&snap_json),
        );
        let _ = stdin.write_all(snap_msg.as_bytes());
        let _ = stdin.write_all(b"{\"op\":\"smoke_quit\"}\n");
        let _ = stdin.flush();
        drop(stdin);
        let exit_deadline = Instant::now() + Duration::from_secs(4);
        let status = loop {
            if let Ok(Some(st)) = child.try_wait() {
                break st;
            }
            if Instant::now() >= exit_deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err("window spy helper did not exit after smoke_quit".to_string());
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        if !status.success() {
            let err_txt = helper_stderr();
            return Err(if err_txt.is_empty() {
                format!("window spy helper exited with {status}")
            } else {
                format!("window spy helper exited with {status}: {err_txt}")
            });
        }
        return Ok(());
    }

    let event_filter = Arc::new(LinuxEventFilter::default());
    let event_capture = LinuxEventCapture::start(Arc::clone(&event_filter), Arc::clone(&latest_snap));

    let worker_follow = Arc::clone(&follow_mouse);
    let worker_manual = Arc::clone(&manual_freeze);
    let worker_gui_hk = Arc::clone(&gui_hotkey_freeze);
    let worker_nav_locked = Arc::clone(&nav_locked);
    let worker_snap = Arc::clone(&latest_snap);
    let worker_stop = Arc::clone(&stop_flag);
    let ignore_pids = [std::process::id(), helper_pid];
    let poller = std::thread::spawn(move || {
        let mut lab = crate::LabDesktop::new();
        let mut x11 = if crate::x11_available() {
            Some(crate::x11::X11Desktop::new())
        } else {
            None
        };
        let mut cache = SpySessionCache::default();
        while !worker_stop.load(Ordering::Relaxed) {
            let key_hk = hotkey_ctrl_shift_held(backend, &mut lab, &mut x11)
                || worker_gui_hk.load(Ordering::Relaxed);
            let frozen = worker_manual.load(Ordering::Relaxed)
                || worker_nav_locked.load(Ordering::Relaxed)
                || key_hk;
            if !frozen {
                let prev = worker_snap.lock().ok().map(|g| g.clone());
                let follow = worker_follow.load(Ordering::Relaxed);
                let snap = capture_snapshot_with_desktops(
                    follow,
                    prev.as_ref(),
                    &ignore_pids,
                    &mut lab,
                    &mut x11,
                    &mut cache,
                );
                if let Ok(mut g) = worker_snap.lock() {
                    *g = snap;
                }
            }
            std::thread::sleep(Duration::from_millis(160));
        }
    });

    let mut last_snap_json = String::new();
    let mut last_event_version = u64::MAX;
    let mut last_event_status = String::new();
    let mut lab_hk = crate::LabDesktop::new();
    let mut x11_hk = if crate::x11_available() {
        Some(crate::x11::X11Desktop::new())
    } else {
        None
    };

    loop {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }

        while let Ok(msg) = cmd_rx.try_recv() {
            let op = parse_json_string_field(&msg, "op").unwrap_or_default();
            match op.as_str() {
                "quit" => {
                    stop_flag.store(true, Ordering::Relaxed);
                    event_capture.stop();
                    let _ = poller.join();
                    let _ = child.wait();
                    return Ok(());
                }
                "set_follow" => {
                    if let Some(v) = parse_json_bool_field(&msg, "value") {
                        follow_mouse.store(v, Ordering::Relaxed);
                    }
                }
                "set_freeze" => {
                    if let Some(v) = parse_json_bool_field(&msg, "value") {
                        manual_freeze.store(v, Ordering::Relaxed);
                        if !v {
                            nav_locked.store(false, Ordering::Relaxed);
                        }
                    }
                }
                "set_gui_hotkey_freeze" => {
                    if let Some(v) = parse_json_bool_field(&msg, "value") {
                        gui_hotkey_freeze.store(v, Ordering::Relaxed);
                    }
                }
                "nav_parent" | "nav_child" | "nav_prev" | "nav_next" => {
                    let cur_node = latest_snap.lock().ok().and_then(|g| {
                        g.atspi.as_ref().map(|a| crate::atspi::Node {
                            bus: a.bus.clone(),
                            path: a.path.clone(),
                        })
                    });
                    let mut toast = String::new();
                    if let (Ok(addr), Some(cur)) = (crate::atspi::cached_address(), cur_node) {
                        let next = match op.as_str() {
                            "nav_parent" => crate::atspi::parent(&addr, &cur),
                            "nav_child" => crate::atspi::node_first_child(&addr, &cur),
                            "nav_prev" => crate::atspi::node_sibling(&addr, &cur, -1),
                            "nav_next" => crate::atspi::node_sibling(&addr, &cur, 1),
                            _ => None,
                        };
                        if let Some(target) = next {
                            nav_locked.store(true, Ordering::Relaxed);
                            manual_freeze.store(true, Ordering::Relaxed);
                            apply_navigated_atspi_node(&latest_snap, &addr, &target);
                            last_snap_json.clear();
                        } else {
                            toast = match op.as_str() {
                                "nav_parent" => "AT-SPI2: already at top accessible parent".into(),
                                "nav_child" => "AT-SPI2: node has no accessible children".into(),
                                "nav_prev" => "AT-SPI2: no previous sibling".into(),
                                "nav_next" => "AT-SPI2: no next sibling".into(),
                                _ => String::new(),
                            };
                        }
                    } else {
                        toast = "AT-SPI2: no active element to navigate".into();
                    }
                    if !toast.is_empty() {
                        let payload = format!("{{\"op\":\"toast\",\"status\":{}}}\n", json_str(&toast));
                        let _ = stdin.write_all(payload.as_bytes()).and_then(|_| stdin.flush());
                    }
                }
                "nav_focus" | "nav_invoke" => {
                    let cur_node = latest_snap.lock().ok().and_then(|g| {
                        g.atspi.as_ref().map(|a| crate::atspi::Node {
                            bus: a.bus.clone(),
                            path: a.path.clone(),
                        })
                    });
                    let toast = match (crate::atspi::cached_address(), cur_node) {
                        (Ok(addr), Some(cur)) => {
                            if op == "nav_focus" {
                                match crate::atspi::node_grab_focus(&addr, &cur) {
                                    Ok(()) => "AT-SPI2: GrabFocus sent".to_string(),
                                    Err(err) => format!("AT-SPI2: {err}"),
                                }
                            } else {
                                match crate::atspi::node_do_default_action(&addr, &cur) {
                                    Ok(act) => format!("AT-SPI2: invoked action '{act}'"),
                                    Err(err) => format!("AT-SPI2: {err}"),
                                }
                            }
                        }
                        _ => "AT-SPI2: no active element".to_string(),
                    };
                    let payload = format!("{{\"op\":\"toast\",\"status\":{}}}\n", json_str(&toast));
                    let _ = stdin.write_all(payload.as_bytes()).and_then(|_| stdin.flush());
                }
                "nav_live" => {
                    nav_locked.store(false, Ordering::Relaxed);
                    manual_freeze.store(false, Ordering::Relaxed);
                    last_snap_json.clear();
                }
                "enable_atspi" => {
                    let toast = match crate::atspi::enable_a11y() {
                        Ok(()) => {
                            last_snap_json.clear();
                            "AT-SPI2 enabled (org.a11y.Status.IsEnabled=true) — refocus target app".to_string()
                        }
                        Err(err) => format!("Failed to enable AT-SPI2: {err}"),
                    };
                    let payload = format!("{{\"op\":\"toast\",\"status\":{}}}\n", json_str(&toast));
                    let _ = stdin.write_all(payload.as_bytes()).and_then(|_| stdin.flush());
                }
                "cycle_theme" => {
                    theme_pref = theme_pref.next();
                    save_theme_pref(theme_pref);
                    let os_dark = detect_os_dark_theme();
                    is_dark = resolve_is_dark(theme_pref, os_dark);
                    let status = match (theme_pref, os_dark) {
                        (ThemePref::Auto, Some(true)) => "Theme: Auto (OS Dark)",
                        (ThemePref::Auto, Some(false)) => "Theme: Auto (OS Light)",
                        (ThemePref::Auto, None) => "Theme: Auto (Dark default)",
                        (ThemePref::Dark, _) => "Theme: Dark",
                        (ThemePref::Light, _) => "Theme: Light",
                    };
                    let payload = format!(
                        "{{\"op\":\"theme\",\"pref\":{},\"is_dark\":{},\"status\":{}}}\n",
                        json_str(theme_pref.as_str()),
                        is_dark,
                        json_str(status),
                    );
                    if stdin.write_all(payload.as_bytes()).is_err() || stdin.flush().is_err() {
                        break;
                    }
                }
                "event_toggle_recording" => {
                    let cur = event_filter.recording.load(Ordering::Relaxed);
                    event_filter.recording.store(!cur, Ordering::Relaxed);
                    last_event_version = u64::MAX;
                }
                "event_set_filter" => {
                    if let (Some(key), Some(val)) = (
                        parse_json_string_field(&msg, "key"),
                        parse_json_bool_field(&msg, "value"),
                    ) {
                        event_filter.set_by_key(&key, val);
                        last_event_version = u64::MAX;
                    }
                }
                "event_clear" => {
                    event_capture.clear();
                    last_event_version = u64::MAX;
                }
                "event_request_json" => {
                    let action =
                        parse_json_string_field(&msg, "action").unwrap_or_else(|| "copy".into());
                    let path = parse_json_string_field(&msg, "path").unwrap_or_default();
                    let records = event_capture.records_snapshot();
                    let doc = events_to_json(&records);
                    let payload = format!(
                        "{{\"op\":\"events_json\",\"action\":{},\"path\":{},\"count\":{},\"json\":{}}}\n",
                        json_str(&action),
                        json_str(&path),
                        records.len(),
                        json_str(&doc),
                    );
                    if stdin.write_all(payload.as_bytes()).is_err() || stdin.flush().is_err() {
                        break;
                    }
                }
                _ => {}
            }
        }

        let key_hk = hotkey_ctrl_shift_held(backend, &mut lab_hk, &mut x11_hk)
            || gui_hotkey_freeze.load(Ordering::Relaxed);
        let is_nav = nav_locked.load(Ordering::Relaxed);
        let frozen = manual_freeze.load(Ordering::Relaxed) || is_nav || key_hk;

        if let Ok(snap) = latest_snap.lock().map(|g| g.clone()) {
            let status = if is_nav {
                "AT-SPI2 Tree Navigation (locked) \u{2014} click Live or press F9 to resume".to_string()
            } else if frozen {
                if key_hk {
                    "FROZEN (Ctrl+Shift held) \u{2014} release to resume".to_string()
                } else {
                    "FROZEN \u{2014} press F9 or uncheck Freeze to resume".to_string()
                }
            } else if snap.preserved_self {
                "Target preserved while hovering Window Spy \u{2014} ready to copy".to_string()
            } else if snap.atspi.is_some() {
                format!(
                    "Live \u{2022} AT-SPI2: OK \u{2022} {} \u{2014} Ctrl+Shift or F9 to freeze",
                    snap.backend_display()
                )
            } else {
                format!(
                    "Live \u{2022} {} \u{2022} {} \u{2014} Ctrl+Shift or F9 to freeze",
                    snap.atspi_status,
                    snap.backend_display()
                )
            };

            let atspi_rect = snap.atspi.as_ref().map(|a| a.rect).unwrap_or((0, 0, 0, 0));
            let atspi_sel = snap
                .atspi
                .as_ref()
                .map(AtspiElementInfo::format_selector)
                .unwrap_or_else(|| snap.format_window_section());
            let snap_json = snap.to_json();
            let payload = format!(
                "{{\"op\":\"snapshot\",\"frozen\":{},\"preserved_self\":{},\"a11y_disabled\":{},\"nav_locked\":{},\"status\":{},\"pixel_hex\":{},\"atspi_rect\":[{},{},{},{}],\"atspi_text\":{},\"atspi_tree\":{},\"window_text\":{},\"mouse_text\":{},\"visible_text\":{},\"ahk_snippet\":{},\"atspi_selector\":{},\"snapshot_json\":{}}}\n",
                frozen,
                snap.preserved_self,
                snap.a11y_disabled,
                is_nav,
                json_str(&status),
                json_str(&snap.pixel_hex),
                atspi_rect.0,
                atspi_rect.1,
                atspi_rect.2,
                atspi_rect.3,
                json_str(&snap.format_atspi_section()),
                json_str(&snap.format_atspi_tree_section()),
                json_str(&snap.format_window_section()),
                json_str(&snap.format_mouse_and_control_section()),
                json_str(&snap.format_visible_text_section()),
                json_str(&snap.format_ahk_snippet()),
                json_str(&atspi_sel),
                json_str(&snap_json),
            );
            if payload != last_snap_json {
                last_snap_json = payload.clone();
                if stdin.write_all(payload.as_bytes()).is_err() || stdin.flush().is_err() {
                    break;
                }
            }
        }

        let event_update = event_capture.poll_updates(&mut last_event_version);
        let records_count = event_update
            .as_ref()
            .map(|(total, _)| *total)
            .unwrap_or_else(|| event_capture.records_snapshot().len());
        let evt_status = event_filter.format_status_line(records_count);
        if event_update.is_some() || evt_status != last_event_status {
            last_event_status = evt_status.clone();
            let mut items = String::new();
            if let Some((_, slice)) = event_update {
                for (idx, rec) in slice.iter().enumerate() {
                    if idx > 0 {
                        items.push(',');
                    }
                    items.push_str(&format!(
                        "{{\"seq\":{},\"line\":{},\"inspector\":{}}}",
                        rec.seq,
                        json_str(&format_event_log_line(rec)),
                        json_str(&format_event_inspector(rec)),
                    ));
                }
            }
            let payload = format!(
                "{{\"op\":\"events\",\"recording\":{},\"status\":{},\"total\":{},\"events\":[{}]}}\n",
                event_filter.recording.load(Ordering::Relaxed),
                json_str(&evt_status),
                records_count,
                items,
            );
            if stdin.write_all(payload.as_bytes()).is_err() || stdin.flush().is_err() {
                break;
            }
        }

        std::thread::sleep(Duration::from_millis(120));
    }

    stop_flag.store(true, Ordering::Relaxed);
    event_capture.stop();
    let _ = poller.join();
    let _ = child.kill();
    let _ = child.wait();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_resolution_follows_os_and_defaults_to_dark() {
        assert!(resolve_is_dark(ThemePref::Auto, None));
        assert!(resolve_is_dark(ThemePref::Auto, Some(true)));
        assert!(!resolve_is_dark(ThemePref::Auto, Some(false)));
        assert!(resolve_is_dark(ThemePref::Dark, Some(false)));
        assert!(!resolve_is_dark(ThemePref::Light, Some(true)));
        assert!(!resolve_is_dark(ThemePref::Light, None));
    }

    #[test]
    fn theme_pref_roundtrips_and_cycles() {
        assert_eq!(ThemePref::parse("auto"), Some(ThemePref::Auto));
        assert_eq!(ThemePref::parse("SYSTEM"), Some(ThemePref::Auto));
        assert_eq!(ThemePref::parse("os"), Some(ThemePref::Auto));
        assert_eq!(ThemePref::parse("dark"), Some(ThemePref::Dark));
        assert_eq!(ThemePref::parse(" light "), Some(ThemePref::Light));
        assert_eq!(ThemePref::parse("unknown"), None);

        assert_eq!(ThemePref::Auto.as_str(), "auto");
        assert_eq!(ThemePref::Dark.as_str(), "dark");
        assert_eq!(ThemePref::Light.as_str(), "light");

        assert_eq!(ThemePref::Auto.next(), ThemePref::Dark);
        assert_eq!(ThemePref::Dark.next(), ThemePref::Light);
        assert_eq!(ThemePref::Light.next(), ThemePref::Auto);
    }

    #[test]
    fn theme_config_save_and_load_roundtrips() {
        let dir = std::env::temp_dir().join(format!("ahk-spy-conf-test-{}", std::process::id()));
        let path = dir.join("window-spy.conf");
        save_theme_pref_to(&path, ThemePref::Light).expect("save theme config");
        assert_eq!(load_theme_pref_from(&path), ThemePref::Light);
        save_theme_pref_to(&path, ThemePref::Dark).expect("save theme config dark");
        assert_eq!(load_theme_pref_from(&path), ThemePref::Dark);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn portal_and_gsettings_parsers_detect_dark_and_light() {
        assert_eq!(parse_portal_color_scheme("v v u 1\n"), Some(true));
        assert_eq!(parse_portal_color_scheme("v v u 2\n"), Some(false));
        assert_eq!(parse_portal_color_scheme("v v u 0\n"), None);
        assert_eq!(parse_portal_color_scheme(""), None);

        assert_eq!(parse_gsettings_color_scheme("'prefer-dark'\n"), Some(true));
        assert_eq!(parse_gsettings_color_scheme("'prefer-light'\n"), Some(false));
        assert_eq!(parse_gsettings_color_scheme("'default'\n"), None);

        assert_eq!(parse_gsettings_gtk_theme("'Adwaita-dark'\n"), Some(true));
        assert_eq!(parse_gsettings_gtk_theme("'Breeze-Light'\n"), Some(false));
        assert_eq!(parse_gsettings_gtk_theme("'Adwaita'\n"), None);
    }

    #[test]
    fn snapshot_formats_text_ahk_console_and_json_without_license_ui_spam() {
        let snap = LinuxSpySnapshot {
            mouse_x: 320,
            mouse_y: 240,
            win_mouse_x: 120,
            win_mouse_y: 90,
            client_mouse_x: 120,
            client_mouse_y: 90,
            pixel_hex: "#2A7AE2".to_string(),
            backend: "Wayland".to_string(),
            compositor: String::new(),
            window_id: 77,
            window_title: "Notes - Editor".to_string(),
            window_class: "org.gnome.TextEditor".to_string(),
            window_exe: "gnome-text-editor".to_string(),
            window_pid: 4321,
            window_rect: (200, 150, 900, 600),
            control_classnn: "Button".to_string(),
            control_name: "Save".to_string(),
            control_text: "Save".to_string(),
            control_rect: (250, 190, 80, 32),
            visible_text: "Save\nUntitled Document".to_string(),
            atspi: Some(AtspiElementInfo {
                role: "push button".to_string(),
                localized_role: "push button".to_string(),
                name: "Save".to_string(),
                description: "Save file".to_string(),
                text: String::new(),
                value: String::new(),
                bus: ":1.18".to_string(),
                path: "/org/a11y/atspi/accessible/9".to_string(),
                application: "gnome-text-editor".to_string(),
                toolkit: "GTK".to_string(),
                pid: 4321,
                rect: (250, 190, 80, 32),
                states: vec!["enabled".to_string(), "visible".to_string()],
                interfaces: vec!["Accessible".to_string(), "Action".to_string()],
                attributes: vec![("toolkit".to_string(), "gtk".to_string())],
                actions: vec!["click".to_string()],
                children: Vec::new(),
                ancestor_path: "frame(\"Notes\") > push button(\"Save\")".to_string(),
            }),
            atspi_status: "OK".to_string(),
            a11y_disabled: false,
            preserved_self: false,
        };

        let win_txt = snap.format_window_section();
        assert!(win_txt.contains("Notes - Editor"));
        assert!(win_txt.contains("ahk_class org.gnome.TextEditor"));
        assert!(win_txt.contains("Backend: Wayland"));

        let mouse_txt = snap.format_mouse_and_control_section();
        assert!(mouse_txt.contains("#2A7AE2"));
        assert!(mouse_txt.contains("ClassNN: Button"));

        let ahk = snap.format_ahk_snippet();
        assert!(ahk.contains("WinActivate(winTitle)"));
        assert!(!ahk.contains("Apache"));

        let report = snap.format_cli_report();
        assert!(report.contains("=== Window (Wayland) ==="));
        assert!(report.contains("=== AT-SPI2 Accessibility ==="));

        let console = snap.format_console_line();
        assert!(console.contains("320,240 Notes - Editor"));
        assert!(console.contains("AT-SPI2: push button \"Save\""));

        let json = snap.to_json();
        assert!(json.contains("\"backend\":\"Wayland\""));
        assert!(json.contains("\"pixel\":\"#2A7AE2\""));
        assert!(json.contains("\"atspi\":{"));
        assert!(json.contains("\"toolkit\":\"GTK\""));
    }

    #[test]
    fn iso_timestamp_and_events_json_roundtrip() {
        assert_eq!(format_unix_ms_iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            format_unix_ms_iso(1_700_000_000_123),
            "2023-11-14T22:13:20.123Z"
        );

        let rec = LinuxSpyEventRecord {
            seq: 1,
            timestamp_ms: 1_700_000_000_123,
            timestamp_iso: format_unix_ms_iso(1_700_000_000_123),
            elapsed_ms: 25,
            category: LinuxEventCategory::Keyboard,
            event_type: "KeyDown".to_string(),
            detail: String::new(),
            key_name: Some("Return".to_string()),
            mouse_x: 400,
            mouse_y: 300,
            win_x: Some(100),
            win_y: Some(50),
            client_x: Some(100),
            client_y: Some(50),
            window_title: Some("Terminal".to_string()),
            window_class: Some("Alacritty".to_string()),
            window_exe: Some("alacritty".to_string()),
            window_pid: Some(9001),
            atspi_role: Some("terminal".to_string()),
            atspi_name: Some("bash".to_string()),
            atspi_app: Some("alacritty".to_string()),
            atspi_path: Some("frame(\"Terminal\") > terminal(\"bash\")".to_string()),
        };

        let line = format_event_log_line(&rec);
        assert!(line.contains("#0001"));
        assert!(line.contains("[KEY"));
        assert!(line.contains("(400,300)"));

        let inspector = format_event_inspector(&rec);
        assert!(inspector.contains("[AT-SPI2]"));
        assert!(inspector.contains("alacritty"));

        let json = events_to_json(&[rec]);
        assert!(json.contains("\"category\":\"keyboard\""));
        assert!(json.contains("\"timestamp_iso\":\"2023-11-14T22:13:20.123Z\""));
        assert!(json.contains("\"atspi\":{"));
    }

    #[test]
    fn dbus_monitor_parser_handles_signals_and_methods() {
        let sig = "signal time=1700000000.123456 sender=:1.42 -> destination=(null destination) serial=9 path=/org/a11y/atspi/accessible/1; interface=org.a11y.atspi.Event.Object; member=StateChanged";
        assert_eq!(
            parse_dbus_monitor_line(sig),
            Some((
                "DBUS_SIGNAL".to_string(),
                "org.a11y.atspi.Event.Object.StateChanged (/org/a11y/atspi/accessible/1)".to_string(),
            ))
        );
    }

    #[test]
    fn json_field_parsers_handle_commands() {
        let msg = r#"{"op":"event_set_filter","key":"dbus","value":true}"#;
        assert_eq!(
            parse_json_string_field(msg, "op"),
            Some("event_set_filter".to_string())
        );
        assert_eq!(
            parse_json_string_field(msg, "key"),
            Some("dbus".to_string())
        );
        assert_eq!(parse_json_bool_field(msg, "value"), Some(true));
    }
}
