//! Deterministic in-memory test harness (`StatefulTestDesktop` + `ManualClock`)
//! for AutoHotkey integration and parity tests across all dialects.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use ahk::desktop::{
    Clipboard, Com, ControlAnswer, Desktop, Dialogs, Files, Hotkeys, Keyboard, Machine, Monitor,
    Native, Network, Pictures, Pointer, Processes, Screen, Sound, Timers, TitleMatch,
    WindowAnswer, WindowGeometry, WindowInfo, WindowRef, Windows, WindowsChange, WindowsRead,
};
use ahk::dialect::Dialect;
use ahk::dll::{NativeCall, NativeFailure, NativeResult};
use ahk::runtime::{Clock, Report, Runtime};

/// Deterministic manual clock that advances instantly on `sleep_ms` so timer
/// and wait tests finish in microseconds with reproducible timestamps.
#[derive(Debug, Clone)]
pub struct ManualClock {
    pub now_ms: u64,
    pub tick_origin_ms: u64,
}

impl Default for ManualClock {
    fn default() -> Self {
        Self {
            now_ms: 0,
            tick_origin_ms: 100_000,
        }
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> u64 {
        self.now_ms
    }

    fn since_the_machine_started(&self) -> Option<u64> {
        Some(self.tick_origin_ms.saturating_add(self.now_ms))
    }

    fn sleep_ms(&mut self, millis: u64) {
        self.now_ms = self.now_ms.saturating_add(millis);
    }
}

/// Synthetic window in `StatefulTestDesktop`'s in-memory window tree.
#[derive(Debug, Clone)]
pub struct TestWindow {
    pub hwnd: i64,
    pub title: String,
    pub class: String,
    pub exe: String,
    pub pid: i64,
    pub visible: bool,
    pub enabled: bool,
    pub rect: (i64, i64, i64, i64),
    pub controls: BTreeMap<String, String>,
    pub control_hwnds: BTreeMap<String, i64>,
    pub min_max: i64,
    pub transparent: Option<i64>,
}

impl TestWindow {
    pub fn new(hwnd: i64, title: impl Into<String>, class: impl Into<String>) -> Self {
        Self {
            hwnd,
            title: title.into(),
            class: class.into(),
            exe: "app.exe".to_string(),
            pid: 1000 + hwnd,
            visible: true,
            enabled: true,
            rect: (100, 100, 800, 600),
            controls: BTreeMap::new(),
            control_hwnds: BTreeMap::new(),
            min_max: 0,
            transparent: None,
        }
    }

    pub fn with_control(
        mut self,
        classnn: impl Into<String>,
        text: impl Into<String>,
        hwnd: i64,
    ) -> Self {
        let name = classnn.into();
        self.controls.insert(name.clone(), text.into());
        self.control_hwnds.insert(name, hwnd);
        self
    }

    fn as_info(&self, active_hwnd: Option<i64>) -> WindowInfo {
        let joined_text: Vec<&str> = self.controls.values().map(String::as_str).collect();
        WindowInfo {
            id: self.hwnd,
            title: self.title.clone(),
            class: self.class.clone(),
            active: active_hwnd == Some(self.hwnd),
            exe: self.exe.clone(),
            pid: self.pid,
            text: joined_text.join("\n"),
        }
    }
}

/// Stateful in-memory implementation of `ahk::Desktop` covering virtual FS,
/// windows/controls, keyboard, mouse, clipboard, sound, environment, and hotkeys.
#[derive(Debug)]
pub struct StatefulTestDesktop {
    // Virtual FS
    pub files: BTreeMap<String, Vec<u8>>,
    pub dirs: BTreeSet<String>,
    pub file_attrs: BTreeMap<String, String>,
    pub working_dir: String,
    pub initial_working_dir: String,

    // Windows & controls
    pub windows: Vec<TestWindow>,
    pub active_hwnd: Option<i64>,
    pub pointer_window: Option<(i64, i64)>,

    // Input & Clipboard
    pub clipboard: String,
    pub mouse_pos: (i64, i64),
    pub mouse_speed: i64,
    pub mouse_delay: i64,
    pub typed_text: Vec<String>,
    pub typed_keys: Vec<String>,
    pub pressed_keys: Vec<(String, Vec<String>)>,
    pub keys_held: BTreeSet<String>,
    pub clicks: Vec<(i64, i64, String, u32)>,
    pub wheels: Vec<(Option<i64>, Option<i64>, String, u32)>,

    // Sound, hotkeys, env
    pub beeps: Vec<(f64, u64)>,
    pub env: BTreeMap<String, String>,
    pub registered_hotkeys: Vec<String>,
    pub queued_hotkeys: VecDeque<String>,
    pub last_error: i64,
    pub monitors: Vec<Monitor>,
}

impl Default for StatefulTestDesktop {
    fn default() -> Self {
        let mut dirs = BTreeSet::new();
        dirs.insert("C:\\Test".to_string());
        Self {
            files: BTreeMap::new(),
            dirs,
            file_attrs: BTreeMap::new(),
            working_dir: "C:\\Test".to_string(),
            initial_working_dir: "C:\\Test".to_string(),
            windows: Vec::new(),
            active_hwnd: None,
            pointer_window: None,
            clipboard: String::new(),
            mouse_pos: (0, 0),
            mouse_speed: 2,
            mouse_delay: 10,
            typed_text: Vec::new(),
            typed_keys: Vec::new(),
            pressed_keys: Vec::new(),
            keys_held: BTreeSet::new(),
            clicks: Vec::new(),
            wheels: Vec::new(),
            beeps: Vec::new(),
            env: BTreeMap::new(),
            registered_hotkeys: Vec::new(),
            queued_hotkeys: VecDeque::new(),
            last_error: 0,
            monitors: vec![Monitor {
                name: "DISPLAY1".to_string(),
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
                scale: 96,
            }],
        }
    }
}

impl StatefulTestDesktop {
    pub fn with_window(mut self, window: TestWindow) -> Self {
        if self.active_hwnd.is_none() {
            self.active_hwnd = Some(window.hwnd);
        }
        self.windows.push(window);
        self
    }

    pub fn add_window(&mut self, window: TestWindow) -> i64 {
        let hwnd = window.hwnd;
        if self.active_hwnd.is_none() {
            self.active_hwnd = Some(hwnd);
        }
        self.windows.push(window);
        hwnd
    }

    pub fn set_active_window(&mut self, hwnd: i64) {
        self.active_hwnd = Some(hwnd);
    }

    pub fn add_file(&mut self, path: impl AsRef<str>, content: impl AsRef<[u8]>) {
        let norm = self.resolve_path(path.as_ref());
        self.files.insert(norm.clone(), content.as_ref().to_vec());
        self.file_attrs.entry(norm).or_insert_with(|| "A".to_string());
    }

    fn resolve_path(&self, path: &str) -> String {
        let p = path.replace('/', "\\");
        if p.starts_with("\\\\") || (p.len() >= 2 && p.as_bytes()[1] == b':') || p.starts_with('\\')
        {
            p
        } else {
            format!("{}\\{}", self.working_dir.trim_end_matches('\\'), p)
        }
    }

    fn pattern_matches(pattern: &str, candidate: &str) -> bool {
        let p: Vec<char> = pattern.to_lowercase().chars().collect();
        let s: Vec<char> = candidate.to_lowercase().chars().collect();
        fn go(p: &[char], s: &[char]) -> bool {
            if p.is_empty() {
                return s.is_empty();
            }
            match p[0] {
                '*' => go(&p[1..], s) || (!s.is_empty() && go(p, &s[1..])),
                '?' => !s.is_empty() && go(&p[1..], &s[1..]),
                c => !s.is_empty() && s[0] == c && go(&p[1..], &s[1..]),
            }
        }
        go(&p, &s)
    }

    fn match_text(title: &str, wanted: &str, mode: TitleMatch) -> bool {
        if wanted.is_empty() {
            return true;
        }
        match mode {
            TitleMatch::Starts => title.starts_with(wanted),
            TitleMatch::Contains => title.contains(wanted),
            TitleMatch::Exact => title == wanted,
            TitleMatch::Pattern => title.contains(wanted),
        }
    }

    fn find_window_index(&self, criteria: &str, mode: TitleMatch) -> Option<usize> {
        let trimmed = criteria.trim();
        if trimmed == "A" {
            return self
                .active_hwnd
                .and_then(|hwnd| self.windows.iter().position(|w| w.hwnd == hwnd));
        }
        if let Some(rest) = trimmed.strip_prefix("ahk_id ") {
            let wanted = parse_int_token(rest.trim());
            return wanted.and_then(|id| self.windows.iter().position(|w| w.hwnd == id));
        }
        if let Some(rest) = trimmed.strip_prefix("ahk_pid ") {
            let wanted = parse_int_token(rest.trim());
            return wanted.and_then(|pid| self.windows.iter().position(|w| w.pid == pid));
        }
        if let Some(rest) = trimmed.strip_prefix("ahk_class ") {
            let cls = rest.trim();
            return self
                .windows
                .iter()
                .position(|w| Self::match_text(&w.class, cls, mode));
        }
        if let Some(rest) = trimmed.strip_prefix("ahk_exe ") {
            let exe = rest.trim();
            return self
                .windows
                .iter()
                .position(|w| w.exe.eq_ignore_ascii_case(exe));
        }
        self.windows
            .iter()
            .position(|w| Self::match_text(&w.title, criteria, mode))
    }

    fn find_window_by_title_or_id(&self, criteria: &str) -> Option<usize> {
        self.find_window_index(criteria, TitleMatch::Contains)
    }
}

fn parse_int_token(s: &str) -> Option<i64> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<i64>().ok()
    }
}

impl Clipboard for StatefulTestDesktop {
    fn clipboard_read(&mut self) -> Result<String, String> {
        Ok(self.clipboard.clone())
    }

    fn clipboard_write(&mut self, text: &str) -> Result<String, String> {
        self.clipboard = text.to_string();
        Ok(String::new())
    }
}

impl Com for StatefulTestDesktop {}
impl Desktop for StatefulTestDesktop {}
impl Dialogs for StatefulTestDesktop {}

impl Files for StatefulTestDesktop {
    fn set_working_directory(&mut self, directory: &str) -> Result<String, String> {
        self.working_dir = self.resolve_path(directory);
        self.dirs.insert(self.working_dir.clone());
        Ok(self.working_dir.clone())
    }

    fn initial_working_directory(&mut self) -> Result<String, String> {
        Ok(self.initial_working_dir.clone())
    }

    fn working_directory(&mut self) -> Result<String, String> {
        Ok(self.working_dir.clone())
    }

    fn read_file(&mut self, path: &str) -> Result<Vec<String>, String> {
        let resolved = self.resolve_path(path);
        let bytes = self
            .files
            .get(&resolved)
            .ok_or_else(|| format!("file not found: {resolved}"))?;
        let text = String::from_utf8_lossy(bytes);
        Ok(text.lines().map(ToString::to_string).collect())
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        let resolved = self.resolve_path(path);
        self.files
            .get(&resolved)
            .cloned()
            .ok_or_else(|| format!("file not found: {resolved}"))
    }

    fn write_file(&mut self, path: &str, text: &str) -> Result<String, String> {
        let resolved = self.resolve_path(path);
        self.files.insert(resolved.clone(), text.as_bytes().to_vec());
        self.file_attrs
            .entry(resolved)
            .or_insert_with(|| "A".to_string());
        Ok(String::new())
    }

    fn append_file(&mut self, path: &str, bytes: &[u8], _mark: &[u8]) -> Result<String, String> {
        let resolved = self.resolve_path(path);
        let entry = self.files.entry(resolved.clone()).or_default();
        entry.extend_from_slice(bytes);
        self.file_attrs
            .entry(resolved)
            .or_insert_with(|| "A".to_string());
        Ok(String::new())
    }

    fn delete_file(&mut self, path: &str) -> Result<String, String> {
        let resolved = self.resolve_path(path);
        if self.files.remove(&resolved).is_some() {
            self.file_attrs.remove(&resolved);
            Ok(String::new())
        } else {
            Err(format!("file not found: {resolved}"))
        }
    }

    fn create_dir(&mut self, path: &str) -> Result<String, String> {
        let resolved = self.resolve_path(path);
        self.dirs.insert(resolved);
        Ok(String::new())
    }

    fn dir_delete(&mut self, path: &str, recurse: bool) -> Result<String, String> {
        let resolved = self.resolve_path(path);
        if !self.dirs.contains(&resolved) {
            return Err(format!("directory not found: {resolved}"));
        }
        if recurse {
            let prefix = format!("{}\\", resolved.trim_end_matches('\\'));
            self.files.retain(|k, _| !k.starts_with(&prefix));
            self.dirs
                .retain(|d| *d != resolved && !d.starts_with(&prefix));
        } else {
            self.dirs.remove(&resolved);
        }
        Ok(String::new())
    }

    fn attributes_of_the_pattern(
        &mut self,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        let resolved = self.resolve_path(pattern);
        if !mode.eq_ignore_ascii_case("D") {
            for path in self.files.keys() {
                if Self::pattern_matches(&resolved, path) {
                    let attrs = self
                        .file_attrs
                        .get(path)
                        .cloned()
                        .unwrap_or_else(|| "A".to_string());
                    return Ok(attrs.chars().map(|c| c.to_string()).collect());
                }
            }
        }
        for dir in &self.dirs {
            if Self::pattern_matches(&resolved, dir) {
                return Ok(vec!["D".to_string()]);
            }
        }
        Ok(Vec::new())
    }

    fn file_attributes(&mut self, path: &str) -> Result<Vec<String>, String> {
        let resolved = self.resolve_path(path);
        if let Some(a) = self.file_attrs.get(&resolved) {
            return Ok(a.chars().map(|c| c.to_string()).collect());
        }
        if self.files.contains_key(&resolved) {
            return Ok(vec!["A".to_string()]);
        }
        if self.dirs.contains(&resolved) {
            return Ok(vec!["D".to_string()]);
        }
        Err(format!("file not found: {resolved}"))
    }

    fn the_size_of_a_file(&mut self, path: &str) -> Result<i64, String> {
        let resolved = self.resolve_path(path);
        self.files
            .get(&resolved)
            .map(|b| b.len() as i64)
            .ok_or_else(|| format!("file not found: {resolved}"))
    }

    fn copy_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        let src = self.resolve_path(from);
        let dst = self.resolve_path(to);
        let bytes = self
            .files
            .get(&src)
            .cloned()
            .ok_or_else(|| format!("file not found: {src}"))?;
        if !overwrite && self.files.contains_key(&dst) {
            return Err(format!("destination exists: {dst}"));
        }
        self.files.insert(dst.clone(), bytes);
        self.file_attrs
            .entry(dst)
            .or_insert_with(|| "A".to_string());
        Ok(String::new())
    }

    fn move_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        let src = self.resolve_path(from);
        let dst = self.resolve_path(to);
        if !self.files.contains_key(&src) {
            return Err(format!("file not found: {src}"));
        }
        if !overwrite && self.files.contains_key(&dst) {
            return Err(format!("destination exists: {dst}"));
        }
        let bytes = self.files.remove(&src).unwrap();
        let attrs = self.file_attrs.remove(&src).unwrap_or_else(|| "A".to_string());
        self.files.insert(dst.clone(), bytes);
        self.file_attrs.insert(dst, attrs);
        Ok(String::new())
    }

    fn list_files(
        &mut self,
        folder: &str,
        pattern: &str,
        _mode: &str,
    ) -> Result<Vec<String>, String> {
        let base = self.resolve_path(folder);
        let prefix = format!("{}\\", base.trim_end_matches('\\'));
        let pat = format!("{prefix}{pattern}");
        let mut out = Vec::new();
        for path in self.files.keys() {
            if path.starts_with(&prefix) && Self::pattern_matches(&pat, path) {
                out.push(path.clone());
            }
        }
        Ok(out)
    }
}

impl Hotkeys for StatefulTestDesktop {
    fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
        if !self.registered_hotkeys.iter().any(|h| h == name) {
            self.registered_hotkeys.push(name.to_string());
        }
        Ok(name.to_string())
    }

    fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
        self.registered_hotkeys.retain(|h| h != name);
        Ok(name.to_string())
    }

    fn hotkeys(&mut self) -> Result<Vec<String>, String> {
        Ok(self.registered_hotkeys.clone())
    }

    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        Ok(self.queued_hotkeys.pop_front())
    }
}

impl Keyboard for StatefulTestDesktop {
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        self.typed_text.push(text.to_string());
        Ok(String::new())
    }

    fn type_keys(&mut self, text: &str) -> Result<String, String> {
        self.typed_keys.push(text.to_string());
        Ok(String::new())
    }

    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        self.pressed_keys
            .push((name.to_string(), modifiers.to_vec()));
        Ok(String::new())
    }

    fn key_down(&mut self, name: &str) -> Result<String, String> {
        self.keys_held.insert(name.to_lowercase());
        Ok(String::new())
    }

    fn key_up(&mut self, name: &str) -> Result<String, String> {
        self.keys_held.remove(&name.to_lowercase());
        Ok(String::new())
    }

    fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
        Ok(self.keys_held.contains(&name.to_lowercase()))
    }
}

impl Machine for StatefulTestDesktop {
    fn last_error(&mut self) -> Result<i64, String> {
        Ok(self.last_error)
    }

    fn set_last_error(&mut self, code: i64) -> Result<(), String> {
        self.last_error = code;
        Ok(())
    }
}

impl Native for StatefulTestDesktop {
    fn call_native(&mut self, _call: &mut NativeCall) -> Result<NativeResult, NativeFailure> {
        Err(NativeFailure::no_function("Call to nonexistent function."))
    }
}

impl Network for StatefulTestDesktop {}
impl Pictures for StatefulTestDesktop {}

impl Pointer for StatefulTestDesktop {
    fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
        self.mouse_pos = (x, y);
        self.clicks.push((x, y, button.to_string(), count));
        Ok(String::new())
    }

    fn mouse_down(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        if let (Some(px), Some(py)) = (x, y) {
            self.mouse_pos = (px, py);
        }
        self.keys_held.insert(button.to_lowercase());
        Ok(String::new())
    }

    fn mouse_up(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        if let (Some(px), Some(py)) = (x, y) {
            self.mouse_pos = (px, py);
        }
        self.keys_held.remove(&button.to_lowercase());
        Ok(String::new())
    }

    fn mouse_wheel(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        direction: &str,
        amount: u32,
    ) -> Result<String, String> {
        self.wheels.push((x, y, direction.to_string(), amount));
        Ok(String::new())
    }

    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        self.mouse_pos = (x, y);
        Ok(String::new())
    }

    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        Ok(self.mouse_pos)
    }

    fn set_mouse_speed(&mut self, speed: i64) -> Result<String, String> {
        self.mouse_speed = speed;
        Ok(String::new())
    }

    fn set_mouse_delay(&mut self, delay: i64) -> Result<String, String> {
        self.mouse_delay = delay;
        Ok(String::new())
    }
}

impl Processes for StatefulTestDesktop {
    fn run(&mut self, _command: &str, _window: &str) -> Result<(i32, String, String), String> {
        Ok((0, String::new(), String::new()))
    }

    fn env_get(&mut self, name: &str) -> Result<Option<String>, String> {
        let key = name.to_lowercase();
        Ok(self
            .env
            .iter()
            .find(|(k, _)| k.to_lowercase() == key)
            .map(|(_, v)| v.clone()))
    }

    fn env_set(&mut self, name: &str, value: &str) -> Result<String, String> {
        self.env.retain(|k, _| !k.eq_ignore_ascii_case(name));
        if !value.is_empty() {
            self.env.insert(name.to_string(), value.to_string());
        }
        Ok(value.to_string())
    }

    fn env_all(&mut self) -> Result<Vec<(String, String)>, String> {
        Ok(self
            .env
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect())
    }
}

impl Screen for StatefulTestDesktop {
    fn capture(
        &mut self,
        _x: i64,
        _y: i64,
        _width: i64,
        _height: i64,
        _filename: &str,
    ) -> Result<String, String> {
        Ok(String::new())
    }

    fn pixel(&mut self, _x: i64, _y: i64) -> Result<String, String> {
        Ok("#000000".to_string())
    }

    fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
        Ok(self.monitors.clone())
    }
}

impl Sound for StatefulTestDesktop {
    fn sound_beep(&mut self, frequency: f64, duration_ms: u64) -> Result<String, String> {
        self.beeps.push((frequency, duration_ms));
        Ok(String::new())
    }
}

impl Timers for StatefulTestDesktop {}
impl Windows for StatefulTestDesktop {}

impl WindowsRead for StatefulTestDesktop {
    fn window_active(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        match self.find_window_index(title, mode) {
            Some(idx) if Some(self.windows[idx].hwnd) == self.active_hwnd => {
                Ok(WindowAnswer::Active)
            }
            Some(_) => Ok(WindowAnswer::NotActive),
            None => Ok(WindowAnswer::Absent),
        }
    }

    fn window_exists(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        match self.find_window_index(title, mode) {
            Some(idx) if Some(self.windows[idx].hwnd) == self.active_hwnd => {
                Ok(WindowAnswer::Active)
            }
            Some(_) => Ok(WindowAnswer::NotActive),
            None => Ok(WindowAnswer::Absent),
        }
    }

    fn active_window(&mut self, _include_text: bool) -> Result<Option<WindowInfo>, String> {
        Ok(self
            .active_hwnd
            .and_then(|hwnd| self.windows.iter().find(|w| w.hwnd == hwnd))
            .map(|w| w.as_info(self.active_hwnd)))
    }

    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        Ok(self
            .active_hwnd
            .and_then(|hwnd| self.windows.iter().find(|w| w.hwnd == hwnd))
            .map(|w| w.title.clone()))
    }

    fn matching_windows(
        &mut self,
        title: &str,
        mode: TitleMatch,
    ) -> Result<Vec<WindowRef>, String> {
        Ok(self
            .windows
            .iter()
            .filter(|w| Self::match_text(&w.title, title, mode))
            .map(|w| WindowRef {
                id: w.hwnd.to_string(),
                class: w.class.clone(),
            })
            .collect())
    }

    fn window_geometry(
        &mut self,
        title: &str,
        mode: TitleMatch,
    ) -> Result<Option<WindowGeometry>, String> {
        Ok(self.find_window_index(title, mode).map(|idx| {
            let (x, y, width, height) = self.windows[idx].rect;
            WindowGeometry {
                x,
                y,
                width,
                height,
            }
        }))
    }

    fn control_text(&mut self, control: &str, title: &str) -> Result<ControlAnswer, String> {
        let Some(idx) = self.find_window_by_title_or_id(title) else {
            return Ok(ControlAnswer::NoSuchWindow);
        };
        match self.windows[idx].controls.get(control) {
            Some(text) => Ok(ControlAnswer::Found(text.clone())),
            None => Ok(ControlAnswer::NoSuchControl),
        }
    }

    fn control_classnn_of(&mut self, control: i64) -> Result<String, String> {
        for win in &self.windows {
            for (name, hwnd) in &win.control_hwnds {
                if *hwnd == control {
                    return Ok(name.clone());
                }
            }
        }
        Ok(String::new())
    }

    fn windows(&mut self) -> Result<Vec<WindowInfo>, String> {
        Ok(self
            .windows
            .iter()
            .map(|w| w.as_info(self.active_hwnd))
            .collect())
    }

    fn windows_including_hidden(&mut self, hidden: bool) -> Result<Vec<WindowInfo>, String> {
        Ok(self
            .windows
            .iter()
            .filter(|w| hidden || w.visible)
            .map(|w| w.as_info(self.active_hwnd))
            .collect())
    }

    fn window_by_id(&mut self, id: i64) -> Option<WindowInfo> {
        self.windows
            .iter()
            .find(|w| w.hwnd == id)
            .map(|w| w.as_info(self.active_hwnd))
    }

    fn the_window_under_the_pointer(&mut self, _mode: i64) -> Result<(i64, i64), String> {
        Ok(self.pointer_window.unwrap_or_else(|| {
            let win_hwnd = self.active_hwnd.unwrap_or(0);
            (win_hwnd, 0)
        }))
    }
}

impl WindowsChange for StatefulTestDesktop {
    fn activate_window(&mut self, window: &WindowInfo) -> Result<(), String> {
        self.active_hwnd = Some(window.id);
        Ok(())
    }

    fn move_window(
        &mut self,
        window: &WindowInfo,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
    ) -> Result<(), String> {
        if let Some(win) = self.windows.iter_mut().find(|w| w.hwnd == window.id) {
            win.rect = (x, y, width, height);
            Ok(())
        } else {
            Err("window not found".to_string())
        }
    }

    fn set_window_title(&mut self, window: &WindowInfo, title: &str) -> Result<(), String> {
        if let Some(win) = self.windows.iter_mut().find(|w| w.hwnd == window.id) {
            win.title = title.to_string();
            Ok(())
        } else {
            Err("window not found".to_string())
        }
    }

    fn set_window_state(&mut self, window: &WindowInfo, state: &str) -> Result<bool, String> {
        let mut found = false;
        let mut activate_hwnd = None;
        if let Some(win) = self.windows.iter_mut().find(|w| w.hwnd == window.id) {
            found = true;
            match state.to_lowercase().as_str() {
                "activate" => {
                    win.visible = true;
                    activate_hwnd = Some(win.hwnd);
                }
                "hide" => win.visible = false,
                "show" => win.visible = true,
                "minimize" => win.min_max = -1,
                "maximize" => win.min_max = 1,
                "restore" => win.min_max = 0,
                _ => {}
            }
        }
        if let Some(hwnd) = activate_hwnd {
            self.active_hwnd = Some(hwnd);
        }
        Ok(found)
    }

    fn set_window_enabled(&mut self, window: &WindowInfo, on: bool) -> Result<(), String> {
        if let Some(win) = self.windows.iter_mut().find(|w| w.hwnd == window.id) {
            win.enabled = on;
        }
        Ok(())
    }
}

/// Parse `source` under `dialect` and execute it against a fresh `StatefulTestDesktop`
/// and `ManualClock`.
pub fn run_in(
    source: &str,
    dialect: &'static dyn Dialect,
) -> Result<(Report, StatefulTestDesktop), String> {
    let mut desktop = StatefulTestDesktop::default();
    let report = run_with_desktop(source, dialect, &mut desktop)?;
    Ok((report, desktop))
}

/// Parse `source` under `dialect` and execute it against a caller-configured
/// `StatefulTestDesktop` using `ManualClock`.
pub fn run_with_desktop(
    source: &str,
    dialect: &'static dyn Dialect,
    desktop: &mut StatefulTestDesktop,
) -> Result<Report, String> {
    let statements = ahk::parse_with(source, dialect).map_err(|err| err.to_string())?;
    let mut clock = ManualClock::default();
    let report = Runtime::with_clock(desktop, &mut clock, Duration::from_secs(10))
        .with_dialect(dialect)
        .run(&statements);
    Ok(report)
}
