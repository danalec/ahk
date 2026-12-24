//! Shared state for the Windows desktop backend.

use std::collections::BTreeMap;

use super::files::TheFiles;
use crate::pictures::Picture;

#[derive(Debug)]
pub struct TheState {
    pub windows: BTreeMap<u64, u64>,
    pub pictures: Vec<Picture>,
    pub files: TheFiles,
    pub libraries: crate::native::Libraries,
    /// Hidden message-only window owning the tray icon (created on first use).
    pub tray_window: Option<windows_sys::Win32::Foundation::HWND>,
    pub tray_icon: Option<String>,
    /// Custom small/big icon pair set via `Menu, Tray, Icon, File, Number`,
    /// inherited by subsequent v1 GUIs (`v1.1.37.02`).
    pub v1_gui_icons: Option<(
        windows_sys::Win32::UI::WindowsAndMessaging::HICON,
        windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    )>,
    /// Hidden main script window (`A_ScriptHwnd`), created lazily.
    pub script_window: Option<windows_sys::Win32::Foundation::HWND>,
    /// Deferred `A_AllowMainWindow` until `script_window` is created.
    pub main_window_allowed: bool,
    /// Deferred `script_window` title until the window is created.
    pub script_window_title: String,
    /// Script GUIs keyed by name (v1) or `v2:<hwnd>` (v2).
    pub guis: std::collections::BTreeMap<String, super::gui::TheWindow>,
    /// Active v2 GUI key for `gui_*` operations.
    pub window_of_the_v2: String,
    /// Default v1 GUI key for `LV_*` / `TV_*`.
    pub window_of_the_lists: String,
    pub menus: Vec<super::menu::TheMenu>,
    /// Monotonic command ID counter for Win32 menu items (must stay < 65536).
    /// v1.1.37.02 starts the first item at 11003 (`0x2AFB`; here `0x1000` base).
    pub next_menu_item: usize,
    /// Recycled menu item IDs.
    pub free_menu_items: Vec<usize>,
    pub menu_bar: Option<super::menu::TheMenuBar>,
    pub tip: Option<windows_sys::Win32::Foundation::HWND>,
    /// Shared with the hotkey message-pump thread.
    pub hotkeys: super::hotkeys::TheShared,
    pub the_thread_of_the_hotkeys_started: bool,
    /// Owned COM interface pointers released on drop.
    pub com: Vec<*mut core::ffi::c_void>,
    /// COM event queue written by event sinks and drained between statements.
    pub events: std::sync::Arc<std::sync::Mutex<Vec<super::events::TheEvent>>>,
    /// Placed executable code blocks (`MCodeH`, `#DllImport`), retained until drop.
    pub code: Vec<(Vec<u8>, u64)>,
    /// `BSTR` strings allocated by `ComValue(8, ...)` and freed on drop.
    pub bstrs: Vec<*const u16>,
}

impl Drop for TheState {
    fn drop(&mut self) {
        // Detach/destroy GUIs BEFORE `menus` and `menu_bar` fields drop so
        // `SetMenu(hwnd, null)` detaches shared menu bars before `DestroyMenu`.
        for (_, window) in core::mem::take(&mut self.guis) {
            super::gui::the_window_is_closed(&window);
            drop(window);
        }
        if let Some((small, big)) = self.v1_gui_icons.take() {
            unsafe {
                if !small.is_null() {
                    windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(small);
                }
                if !big.is_null() {
                    windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(big);
                }
            }
        }
        if let Some(script_wnd) = self.script_window.take() {
            if let Ok(mut hotkeys) = self.hotkeys.lock() {
                hotkeys.script_window = None;
            }
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(script_wnd);
            }
        }
        if let Some(tray_wnd) = self.tray_window.take() {
            super::trash::remove_the_tray(tray_wnd);
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(tray_wnd);
            }
        }
        for pointer in &self.com {
            unsafe { super::com::the_object_is_released(*pointer) };
        }
        for bstr in self.bstrs.drain(..) {
            if !bstr.is_null() {
                unsafe { windows_sys::Win32::Foundation::SysFreeString(bstr) };
            }
        }
        for (_, address) in self.code.drain(..) {
            unsafe {
                super::dyn_api::virtual_free(
                    address as *mut core::ffi::c_void,
                    0,
                    windows_sys::Win32::System::Memory::MEM_RELEASE,
                );
            }
        }
        if let Some(tip) = self.tip.take() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(tip);
            }
        }
    }
}

impl TheState {
    pub fn the_com_is_kept(&mut self, object: &super::com::TheCom) {
        self.com
            .push(object.the_pointer() as *mut core::ffi::c_void);
    }

    /// Allocate a Win32 menu command ID (must stay < 65536).
    pub fn the_number_of_a_menu_item(&mut self) -> usize {
        if let Some(number) = self.free_menu_items.pop() {
            return number;
        }
        let number = self.next_menu_item;
        self.next_menu_item += 1;
        number
    }

    pub fn the_menu_items_are_free(&mut self, numbers: Vec<usize>) {
        for number in numbers {
            if number != 0 {
                self.free_menu_items.push(number);
            }
        }
    }

    /// Deduplicate and allocate executable RWX memory for `bytes`.
    pub fn the_code_is_placed(&mut self, bytes: &[u8]) -> Result<u64, String> {
        if let Some((_, address)) = self.code.iter().find(|(placed, _)| placed == bytes) {
            return Ok(*address);
        }
        use super::dyn_api;
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE,
        };
        // A body of no bytes still owns a block: the `Buffer(0)` of the fork
        // holds an address, and `MCodeH("", def)` answers an object over it
        // (measured on the v2-H). `VirtualAlloc` of no bytes answers null,
        // so the ask is of one byte when the body has none.
        // SAFETY: the block is asked of the machine with the flags that
        // make it memory the machine can run, and the answer is checked.
        let address = unsafe {
            dyn_api::virtual_alloc(
                core::ptr::null_mut(),
                bytes.len().max(1),
                MEM_COMMIT | MEM_RESERVE,
                PAGE_EXECUTE_READWRITE,
            )
        } as u64;
        if address == 0 {
            return Err(format!(
                "VirtualAlloc refused the block: {}",
                std::io::Error::last_os_error()
            ));
        }
        // SAFETY: the block is `bytes.len()` bytes long and was just made.
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len());
        }
        self.code.push((bytes.to_vec(), address));
        Ok(address)
    }
}

impl Default for TheState {
    fn default() -> Self {
        Self {
            windows: BTreeMap::new(),
            pictures: Vec::new(),
            files: TheFiles::new(),
            libraries: crate::native::Libraries::new(),
            tray_window: None,
            tray_icon: None,
            v1_gui_icons: None,
            script_window: None,
            main_window_allowed: false,
            script_window_title: String::new(),
            hotkeys: std::sync::Arc::new(std::sync::Mutex::new(
                super::hotkeys::TheHotkeys::default(),
            )),
            the_thread_of_the_hotkeys_started: false,
            guis: std::collections::BTreeMap::new(),
            window_of_the_v2: String::new(),
            window_of_the_lists: String::new(),
            menus: Vec::new(),
            next_menu_item: 0x1_000,
            free_menu_items: Vec::new(),
            menu_bar: None,
            tip: None,
            com: Vec::new(),
            events: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            code: Vec::new(),
            bstrs: Vec::new(),
        }
    }
}
