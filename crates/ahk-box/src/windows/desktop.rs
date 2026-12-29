//! The desktop of a Windows machine.
//!
//! The struct is the sum of the capabilities of the machine: the keyboard
//! of `user32`, the pointer, the screen, the windows, the processes, the
//! files, the clipboard, the hotkeys, the sound, the machine itself and
//! the dialogs. A capability that this wave does not carry keeps the
//! refusal of the trait, which is the reason of the tree.

use ahk::desktop::{Clipboard, Com, ComObject, ComValue, ControlAnswer, ControlEdit, ControlFlag, DebugGuiWindowInfo, Dialogs, Drive, DriveSpace, Files, Folders, Hotkeys, Idle, Keyboard, Machine, Monitor, Native, Network, PictureOptions, Pictures, Pointer, ProcessState, Processes, Screen, Sound, TheOriginOfTheMenu, ThePlaceOfTheV1, TheStyleOfTheV1, Timers, TitleMatch, WaitFor, WindowAnswer, WindowGeometry, WindowRef, Windows as WindowsCapability, WindowsChange, WindowsRead};

use super::machine;
use super::state::TheState;
use windows_sys::Win32::Foundation::{LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FlashWindow, GetClientRect, GetWindowRect, IsWindow, IsWindowVisible, SW_HIDE, SW_SHOWNA,
    SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW,
    SetWindowPos, SetWindowTextW, ShowWindow,
};

/// The desktop of a Windows machine.
#[derive(Debug, Default)]
pub struct WindowsDesktop {
    /// The state that the capabilities share.
    ///
    /// The windows of the machine are looked at through it, and the
    /// windows that the script made live in it.
    state: TheState,
    /// The modules that the machine holds in its own memory.
    ///
    /// The `MemoryLoadLibrary` of the AHK_H puts a module of a PE in here,
    /// and the family of it -- `MemoryGetProcAddress`,
    /// `MemoryFreeLibrary`, `MemoryFindResource`, `MemorySizeofResource`,
    /// `MemoryLoadResource` and `MemoryLoadString` -- reads it.
    modules: super::memory::TheModules,
    /// The endpoint of the `Script` messaging of the ks dialect, when the
    /// run listens: the pipe of this script, named by its PID.
    script_endpoint: Option<crate::script_endpoint::Endpoint>,
}

impl WindowsDesktop {
    /// The key that the window of the v2 has in the table of the windows of
    /// the script.
    ///
    /// The windows of the v1 are keyed by their names, and a name has no
    /// colon in it; the window of the v2 is keyed by the handle of the
    /// machine, behind a colon, so that no name of the v1 reaches it.
    fn the_key_of_a_window_of_the_v2(handle: u64) -> String {
        format!("v2:{handle}")
    }

    /// The window of the v2 that the family of the `gui_*` talks to: the one
    /// that was selected last.
    fn the_v2_window(&self) -> Option<&super::gui::TheWindow> {
        self.state.guis.get(&self.state.window_of_the_v2)
    }

    /// The window of the v2 that the family of the `gui_*` talks to, to be
    /// changed.
    fn the_v2_window_mut(&mut self) -> Option<&mut super::gui::TheWindow> {
        self.state.guis.get_mut(&self.state.window_of_the_v2)
    }
}

impl WindowsDesktop {
    /// The menu of the tray of the script, the one that the icon of the
    /// tray opens.
    ///
    /// The v1: the icon of the tray of the script opens the menu of the
    /// tray of the script.
    pub fn the_menu_of_the_tray(&self) -> Option<usize> {
        super::hotkeys::the_menu_of_the_tray(&self.state.hotkeys)
    }

    /// The menus of the machine that are dead are made again.
    ///
    /// The machine takes the menu of an item away when the item is
    /// deleted, and the menus that the items of a menu opened go with it.
    /// The menus of the script live as long as the script does, and the
    /// v1 makes them again when they are needed.
    ///
    /// The menus are made again the deepest first: the menu of a menu
    /// that is made again takes the menus that its items opened away
    /// with it.
    fn the_dead_menus_are_made_again(&mut self) {
        let mut order: Vec<usize> = Vec::new();
        for place in 0..self.state.menus.len() {
            self.the_dead_menus_are_collected(place, &mut order, 0);
        }
        for place in order {
            self.the_menu_is_made_again(place);
        }
    }

    /// The place of the menu, and the places of the menus that it opens,
    /// the deepest first.
    fn the_dead_menus_are_collected(
        &self,
        place: usize,
        order: &mut Vec<usize>,
        depth: usize,
    ) {
        // The menus of the script may open one another, and the walk does
        // not go on for ever.
        if depth > 16 {
            return;
        }
        let Some(menu) = self.state.menus.get(place) else {
            return;
        };
        let children: Vec<usize> = menu
            .items
            .iter()
            .filter_map(|item| item.submenu)
            .collect();
        for child in children {
            self.the_dead_menus_are_collected(child, order, depth + 1);
        }
        if order.contains(&place) {
            return;
        }
        if menu.released {
            return;
        }
        if menu.handle.is_null() || super::menu::TheMenu::the_menu_is_dead(menu) {
            order.push(place);
        }
    }

    /// The menu of the machine is made again, with the items it had.
    fn the_menu_is_made_again(&mut self, place: usize) {
        if super::sys::debug_callback_enabled()
            && self
                .state
                .menus
                .get(place)
                .map(|menu| menu.the_machine_makes_it_again())
                .unwrap_or(false)
        {
            eprintln!("the menu {place} is made again");
        }
        // The menus that the items open, and the handle they have now:
        // the popup of each of them, because the items of the menu open
        // the popup of the menu that they open.
        let children: Vec<(usize, windows_sys::Win32::UI::WindowsAndMessaging::HMENU)> = self
            .state
            .menus
            .iter()
            .enumerate()
            .map(|(place, menu)| (place, menu.handle))
            .collect();
        let Some(menu) = self.state.menus.get_mut(place) else {
            return;
        };
        let _ = menu.rebuild(&children);
        let handle = menu.handle;
        // The items that opened this menu have to open it again: the handle
        // of the machine is a new one, and the old one is gone.
        //
        // The v1 keeps the *menu* in the model of the script and reapplies
        // the link when the menu is made again; the tree keeps the handle,
        // and the link has to be put back by hand.
        for other in 0..self.state.menus.len() {
            if other == place {
                continue;
            }
            let Some(other_menu) = self.state.menus.get_mut(other) else {
                continue;
            };
            other_menu.the_submenu_is_attached_again(place, handle);
        }
    }

    /// The desktop of the machine that runs the script.
    pub fn new() -> Self {
        // The number of the thread that started the process is read here,
        // on the thread that makes the desktop, so that a worker of the run
        // cannot be the first one to ask for it.
        let _ = machine::the_main_thread_id();
        Self::default()
    }

    /// The thread of the machine that pumps the messages of the session.
    ///
    /// The thread starts when the first hotkey of the script is
    /// registered, and it is the owner of the window that the hotkeys
    /// arrive in.
    fn the_thread_of_the_hotkeys_starts(&mut self) -> Result<(), String> {
        if self.state.the_thread_of_the_hotkeys_started {
            return Ok(());
        }
        super::hotkeys::the_thread_starts(&self.state.hotkeys)?;
        self.state.the_thread_of_the_hotkeys_started = true;
        Ok(())
    }

    /// The window of the machine that owns the tray of it.
    ///
    /// The window is made the first time that the tray is used, and it
    /// is a window that only receives messages.
    fn the_window_of_the_tray(&mut self) -> Result<windows_sys::Win32::Foundation::HWND, String> {
        if let Some(window) = self.state.tray_window {
            return Ok(window);
        }
        let window = super::toplevel::a_message_window("ahk-rs-tray")?;
        self.state.tray_window = Some(window);
        Ok(window)
    }

    /// The window that the `+Owner` or the `+Parent` of a window of the
    /// v1 names.
    ///
    /// The owner is the handle of a window of the machine, or the name of
    /// another window of the script.
    ///
    /// Measured on the binary of v1.1.37.02: the handle
    /// may be written in decimal or in hexadecimal, and the two give the
    /// owner to the window; a number from 1 to 99 that is written with
    /// two characters or less is the number of a window of the script and
    /// not the handle of a window of the machine; the text that is
    /// nothing is the main window of the script, and the `+Parent` with
    /// no value is an error.
    fn the_owner_of_the_option(
        &mut self,
        owner: &str,
        parent: bool,
    ) -> Result<windows_sys::Win32::Foundation::HWND, String> {
        let text = owner.trim();
        if text.is_empty() {
            if parent {
                // The v1: the `+Parent` with no value is an error.
                return Err("Invalid or nonexistent owner or parent window.".to_string());
            }
            // The v1: the `+Owner` with no value owns the window with the
            // main window of the script, so that the window has no button
            // in the task bar.
            return self.the_window_of_the_script();
        }
        // The v1: the number is the handle of a window of the machine.
        if let Some(number) = the_number_of_the_owner(text) {
            // The v1: a number from 1 to 99 that is written with two
            // characters or less is the number of a window of the script.
            if !(1..=99).contains(&number) || text.chars().count() > 2 {
                let handle = number as windows_sys::Win32::Foundation::HWND;
                if unsafe { IsWindow(handle) } != 0 {
                    return Ok(handle);
                }
            }
        }
        // The v1: the name of another window of the script. The name is
        // matched without the case, as the v1 does.
        if let Some(other) = self
            .state
            .guis
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(text))
        {
            return Ok(other.1.handle);
        }
        // The v1: the window that the script made without a name is the
        // number one.
        if text == "1"
            && let Some(other) = self.the_v2_window() {
                return Ok(other.handle);
            }
        Err("Invalid or nonexistent owner or parent window.".to_string())
    }

    /// The window of a title, for the controls of it.
    ///
    /// The mode of the match is the one of the v2: the title of a window
    /// that a control is looked for in starts with the text.
    fn the_window_of(
        &self,
        _control: &str,
        title: &str,
    ) -> Result<Option<windows_sys::Win32::Foundation::HWND>, String> {
        super::toplevel::the_handle_of_the_title(&self.state, title, TitleMatch::Starts)
    }

    /// The window of the script itself.
    ///
    /// The window of the script is the hidden one that owns the messages
    /// of the session: the thread of the script makes it, and the
    /// handle of it is the `A_ScriptHwnd` of v2.
    ///
    /// Measured on the binary of v2.0.33: the style of the
    /// window of the script is `80674816` and its extended style is `256`.
    fn the_window_of_the_script(&mut self) -> Result<windows_sys::Win32::Foundation::HWND, String> {
        if let Some(window) = self.state.script_window {
            return Ok(window);
        }
        // The thread of the machine has to run: the procedures of the
        // windows of the session find the state of it there, and the
        // hotkeys arrive in the window of that thread.
        self.the_thread_of_the_hotkeys_starts()?;
        // The window of the script is made by the thread of the script:
        // this is the thread that runs the script, and a window belongs
        // to the thread that makes it. The v1 makes the window of the
        // script in the thread of the script too, and the `A_ScriptHwnd`
        // of the v1 is the handle of a window of that thread -- measured
        // on the binary of v1.1.37.02, the `GetCurrentThreadId` of the
        // script and the `GetWindowThreadProcessId` of the
        // `A_ScriptHwnd` are the same number.
        let window = super::hotkeys::the_script_window_is_made(&self.state.hotkeys)?;
        self.state.script_window = Some(window);
        if !self.state.script_window_title.is_empty() {
            let wide = super::sys::Wide::of(&self.state.script_window_title);
            unsafe {
                SetWindowTextW(window, wide.as_ptr());
            }
        }
        if self.state.main_window_allowed {
            // The allow does not show the window (see main_window_is_shown):
            // only the menu bar is prepared here.
            unsafe {
                super::gui::the_main_menu_bar_is_set(window);
            }
        }
        Ok(window)
    }

    /// The window of a title, for the questions of style.
    ///
    /// The mode of the match is the one that the script adjusted
    /// (`TitleMatchMode`), as in the v2: the `WinGetStyle` matches the
    /// title the way the script asked.
    fn the_window_of_the_title(
        &self,
        title: &str,
    ) -> Result<windows_sys::Win32::Foundation::HWND, String> {
        if title.trim().is_empty() {
            return Err(
                "the title is empty: the runtime asks the desktop by the title of the window \
                 that the script found last, and that window has no title."
                    .to_string(),
            );
        }
        let mode = ahk::settings::title_match_mode();
        let Some(window) = super::toplevel::the_handle_of_the_title(&self.state, title, mode)?
        else {
            return Err(format!(
                "no window of the machine has a title that matches {title:?}."
            ));
        };
        Ok(window)
    }
}

/// The desktop is the sum of the capabilities.
///
/// The trait of the sum has no method of its own: it says that the
/// desktop answers every question of the runtime.
impl ahk::desktop::Desktop for WindowsDesktop {}

impl Machine for WindowsDesktop {
    fn shutdown(&mut self, flags: i64) -> Result<(), String> {
        machine::shutdown(flags)
    }

    fn user_name(&mut self) -> Result<String, String> {
        machine::user_name()
    }

    fn computer_name(&mut self) -> Result<String, String> {
        machine::computer_name()
    }

    fn shell(&mut self) -> Result<String, String> {
        machine::shell()
    }

    fn folders(&mut self) -> Result<Folders, String> {
        machine::folders()
    }

    fn os_version(&mut self) -> Result<String, String> {
        machine::os_version()
    }

    fn language(&mut self) -> Result<String, String> {
        machine::language()
    }

    fn system_language_id(&mut self) -> Result<u16, String> {
        machine::system_language_id()
    }

    fn is_admin(&mut self) -> Result<bool, String> {
        machine::is_admin()
    }

    fn last_error(&mut self) -> Result<i64, String> {
        machine::last_error()
    }

    fn set_last_error(&mut self, code: i64) -> Result<(), String> {
        machine::set_last_error(code)
    }

    fn the_text_of_an_error(&mut self, code: i64) -> Result<String, String> {
        machine::the_text_of_an_error(code)
    }

    fn executable(&mut self) -> Result<String, String> {
        machine::executable()
    }

    fn tray_set_icon(&mut self, name: &str) -> Result<(), String> {
        // The icon of the tray belongs to the window of the script: the
        // window is in the thread of the script, so the mouse of the
        // icon arrives in it, and the `NIM_DELETE` of the end of the run
        // points at the same window and at the same number.
        let window = self.the_window_of_the_script()?;
        self.state.tray_icon = Some(name.to_string());
        super::trash::set_the_icon(window, name, &the_title_of_the_script())
    }

    fn main_window_set_icon(&mut self, name: &str, number: i64) -> Result<(), String> {
        // Measured on the source of the alpha (commit `ee94035c`,
        // `source/script.cpp:960-969`): `TraySetIcon` loads the two sizes of
        // the icon and sends `WM_SETICON` to the window of the script before
        // it gives the icon to the tray. The same file and number go to both
        // places; the number of the script counts from one.
        let window = self.the_window_of_the_script()?;
        let (small, big) = super::trash::the_icons_of_a_file(name, number);
        if small.is_null() && big.is_null() {
            return Err(format!("the file has no icon: {name}"));
        }
        const WM_SETICON: u32 = 0x0080;
        const ICON_SMALL: usize = 0;
        const ICON_BIG: usize = 1;
        unsafe {
            if !small.is_null() {
                SendMessageW(window, WM_SETICON, ICON_SMALL, small as LPARAM);
            }
            if !big.is_null() {
                SendMessageW(window, WM_SETICON, ICON_BIG, big as LPARAM);
            }
        }
        Ok(())
    }

    fn icon_of_a_file(&mut self, path: &str, number: i64) -> Result<(), String> {
        super::trash::the_icon_of_the_file_is_read(path, number)
    }

    fn the_path_of_a_module(&mut self, name: &str) -> Result<String, String> {
        super::trash::the_path_of_a_module(name)
    }

    fn v1_tray_icon_for_guis(&mut self, name: Option<&str>, number: i64) {
        if let Some((small, big)) = self.state.v1_gui_icons.take() {
            unsafe {
                if !small.is_null() {
                    windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(small);
                }
                if !big.is_null() {
                    windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(big);
                }
            }
        }
        if let Some(path) = name {
            let (small, big) = super::trash::the_icons_of_a_file(path, number);
            if !small.is_null() || !big.is_null() {
                self.state.v1_gui_icons = Some((small, big));
            }
        }
    }

    fn tray_of_the_script_is_shown(&mut self) -> Result<(), String> {
        // The window of the script is the one of the thread of the
        // script, so the mouse of the tray arrives in it.
        let window = self.the_window_of_the_script()?;
        // The icon of the tray is the one that the script gave, and the
        // one of the program of the script when it gave none.
        let icon = self.state.tray_icon.clone();
        super::trash::show_the_tray(window, &the_title_of_the_script(), icon.as_deref())
    }

    fn tray_exit_was_asked(&mut self) -> bool {
        self.state
            .hotkeys
            .lock()
            .map(|hotkeys| hotkeys.exit_asked)
            .unwrap_or(false)
    }

    fn tray_of_the_script_is_removed(&mut self) -> Result<(), String> {
        if let Some(window) = self.state.script_window {
            super::trash::remove_the_tray(window);
        }
        Ok(())
    }

    fn drive_eject(&mut self, path: &str) -> Result<(), String> {
        machine::drive_eject(path)
    }

    fn drive_lock(&mut self, path: &str) -> Result<(), String> {
        machine::drive_lock(path)
    }

    fn drive_unlock(&mut self, path: &str) -> Result<(), String> {
        machine::drive_unlock(path)
    }

    fn drive_retract(&mut self, path: &str) -> Result<(), String> {
        machine::drive_retract(path)
    }

    fn drive_set_label(&mut self, path: &str, label: &str) -> Result<(), String> {
        machine::drive_set_label(path, label)
    }

    fn drive_space(&mut self, path: &str) -> Result<Option<DriveSpace>, String> {
        machine::drive_space(path)
    }

    fn registry_value(
        &mut self,
        key: &str,
        name: &str,
    ) -> Result<Option<(String, String)>, String> {
        machine::registry_value(key, name)
    }

    fn registry_write(
        &mut self,
        key: &str,
        name: &str,
        kind: &str,
        value: &str,
    ) -> Result<(), String> {
        machine::registry_write(key, name, kind, value)
    }

    fn registry_delete(&mut self, key: &str, name: &str) -> Result<(), String> {
        machine::registry_delete(key, name)
    }

    fn registry_delete_key(&mut self, key: &str) -> Result<(), String> {
        machine::registry_delete_key(key)
    }

    fn registry_create_key(&mut self, key: &str) -> Result<(), String> {
        machine::registry_create_key(key)
    }

    fn registry_enumerate(
        &mut self,
        key: &str,
        mode: &str,
        quiet: bool,
    ) -> Result<Vec<ahk::desktop::TheRegEntry>, String> {
        machine::registry_enumerate(key, mode, quiet)
    }

    fn windows_directory(&mut self) -> Result<String, String> {
        machine::windows_directory()
    }

    fn program_files(&mut self) -> Result<String, String> {
        machine::program_files()
    }

    fn drive_label(&mut self, path: &str) -> Result<Option<String>, String> {
        machine::drive_label(path)
    }

    fn drive_serial(&mut self, path: &str) -> Result<Option<String>, String> {
        machine::drive_serial(path)
    }

    fn drive_list(&mut self) -> Result<Vec<String>, String> {
        machine::drive_list()
    }

    fn drive_status_cd(&mut self, path: &str) -> Result<Option<String>, String> {
        machine::drive_status_cd(path)
    }

    fn idle_times(&mut self) -> Result<Idle, String> {
        machine::idle_times()
    }

    fn drive_status(&mut self, path: &str) -> Result<Option<String>, String> {
        machine::drive_status(path)
    }

    fn drive_type(&mut self, path: &str) -> Result<Option<String>, String> {
        machine::drive_type(path)
    }

    fn drive(&mut self, path: &str) -> Result<Option<Drive>, String> {
        machine::drive(path)
    }

    fn output_debug(&mut self, text: &str) -> Result<(), String> {
        machine::output_debug(text)
    }

    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        machine::the_current_thread_id()
    }

    /// The number of the thread that started the process: the machine reads
    /// it once, when the desktop is made.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        machine::the_main_thread_id()
    }

    fn the_handle_of_the_module(&mut self) -> Result<i64, String> {
        machine::the_handle_of_the_module()
    }

    fn crypt_aes(
        &mut self,
        data: &mut Vec<u8>,
        password: &str,
        encrypt: bool,
        algorithm: u32,
    ) -> Result<Option<u32>, String> {
        machine::crypt_aes(data, password, encrypt, algorithm)
    }

    fn memory_load_library(&mut self, image: &[u8]) -> Result<i64, String> {
        self.modules.load(image)
    }

    fn memory_get_proc_address(
        &mut self,
        module: i64,
        name: &str,
        ordinal: Option<u16>,
    ) -> Result<i64, String> {
        self.modules
            .the_address_of_an_export(module, name, ordinal)
    }

    fn memory_free_library(&mut self, module: i64) -> Result<(), String> {
        self.modules.free(module)
    }

    fn memory_find_resource(
        &mut self,
        module: i64,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<i64, String> {
        self.modules
            .the_handle_of_a_resource(module, name, kind, language)
    }

    fn memory_size_of_resource(&mut self, module: i64, resource: i64) -> Result<u32, String> {
        self.modules.the_size_of_a_resource(module, resource)
    }

    fn memory_load_resource(&mut self, module: i64, resource: i64) -> Result<i64, String> {
        self.modules.the_address_of_a_resource(module, resource)
    }

    fn memory_load_string(
        &mut self,
        module: i64,
        id: u32,
        language: Option<u16>,
    ) -> Result<String, String> {
        self.modules.the_string_of_a_module(module, id, language)
    }

    fn create_worker_thread(
        &mut self,
        source: &str,
        dialect: &str,
        function: &str,
        args: Vec<ahk::desktop::ThreadValue>,
        globals: Vec<(String, ahk::desktop::ThreadValue)>,
        shared: Option<ahk::desktop::SharedGlobals>,
    ) -> Result<u64, String> {
        crate::workers::create(
            super::workers::a_windows_desktop,
            source,
            dialect,
            function,
            args,
            globals,
            shared,
        )
    }

    fn start_a_thread_of_the_ahk_h(
        &mut self,
        thread: std::sync::Arc<ahk::h::threads::live::TheThread>,
        script: ahk::h::threads::live::TheScript,
        dialect: &'static str,
    ) -> Result<(), String> {
        crate::threads::start(super::workers::a_windows_desktop, thread, script, dialect)
    }

    fn worker_thread_state(&mut self, id: u64) -> Result<ahk::desktop::WorkerState, String> {
        crate::workers::state(id)
    }

    fn worker_thread_list(&mut self) -> Result<Vec<(u64, String)>, String> {
        crate::workers::list()
    }
}

/// The windows of the machine.
impl WindowsCapability for WindowsDesktop {}
impl WindowsRead for WindowsDesktop {
    fn window_active(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        super::toplevel::window_active(&self.state, title, mode)
    }
    fn window_exists(&mut self, title: &str, mode: TitleMatch) -> Result<WindowAnswer, String> {
        super::toplevel::window_exists(&self.state, title, mode)
    }
    fn active_window_title(&mut self) -> Result<Option<String>, String> {
        super::toplevel::active_window_title(&self.state)
    }
    fn matching_windows(
        &mut self,
        title: &str,
        mode: TitleMatch,
    ) -> Result<Vec<WindowRef>, String> {
        super::toplevel::matching_windows(&self.state, title, mode)
    }
    fn window_controls(&mut self, id: &str, handles: bool) -> Result<Option<String>, String> {
        // The identifier of the window is the one that the desktop names it
        // with, and the number of the handle is in it.
        let Ok(number) = id.parse::<usize>() else {
            return Ok(None);
        };
        let handle = number as windows_sys::Win32::Foundation::HWND;
        if handle.is_null() || unsafe { IsWindow(handle) } == 0 {
            return Ok(None);
        }
        Ok(unsafe { super::toplevel::the_controls_of_the_window(handle, handles) })
    }
    fn window_text(&mut self, id: &str) -> Result<Option<String>, String> {
        let Ok(number) = id.parse::<usize>() else {
            return Ok(None);
        };
        let handle = number as windows_sys::Win32::Foundation::HWND;
        if handle.is_null() || unsafe { IsWindow(handle) } == 0 {
            return Ok(None);
        }
        // The texts of the child windows of it are the text of the window:
        // the v2 enumerates them (source `lib/win.cpp:2075` of the v2.0.33).
        Ok(Some(unsafe { super::toplevel::the_texts_of_the_window(handle) }))
    }
    fn window_transparent(&mut self, id: &str) -> Result<Option<i64>, String> {
        let Ok(number) = id.parse::<usize>() else {
            return Ok(None);
        };
        let handle = number as windows_sys::Win32::Foundation::HWND;
        if handle.is_null() || unsafe { IsWindow(handle) } == 0 {
            return Ok(None);
        }
        // The alpha of the window is the one of a layered window, and a
        // window that is not layered has none: the official leaves the
        // result alone (source `lib/win.cpp:1859` of the v2.0.33).
        unsafe { super::styles::the_alpha_of(handle) }    }
    fn window_set_transparent(&mut self, id: &str, alpha: i64) -> Result<(), String> {
        let Ok(number) = id.parse::<usize>() else {
            return Err("Target window not found.".to_string());
        };
        let handle = number as windows_sys::Win32::Foundation::HWND;
        if handle.is_null() || unsafe { IsWindow(handle) } == 0 {
            return Err("Target window not found.".to_string());
        }
        unsafe { super::styles::the_alpha_is_written(handle, alpha) }
    }
    fn window_exe(&mut self, id: i64) -> String {
        super::toplevel::the_exe_of_the_window(id)
    }
    fn window_geometry(
        &mut self,
        title: &str,
        mode: TitleMatch,
    ) -> Result<Option<WindowGeometry>, String> {
        super::toplevel::window_geometry(&self.state, title, mode)
    }
    fn gui_window_geometry(
        &mut self,
        handle: u64,
        client: bool,
    ) -> Result<Option<WindowGeometry>, String> {
        let hwnd = handle as windows_sys::Win32::Foundation::HWND;
        if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
            return Ok(None);
        }
        unsafe {
            if client {
                let mut rc: RECT = std::mem::zeroed();
                let mut pt = POINT { x: 0, y: 0 };
                if GetClientRect(hwnd, &mut rc) == 0 || ClientToScreen(hwnd, &mut pt) == 0 {
                    return Ok(None);
                }
                Ok(Some(WindowGeometry {
                    x: pt.x as i64,
                    y: pt.y as i64,
                    width: (rc.right - rc.left) as i64,
                    height: (rc.bottom - rc.top) as i64,
                }))
            } else {
                let mut rc: RECT = std::mem::zeroed();
                if GetWindowRect(hwnd, &mut rc) == 0 {
                    return Ok(None);
                }
                Ok(Some(WindowGeometry {
                    x: rc.left as i64,
                    y: rc.top as i64,
                    width: (rc.right - rc.left) as i64,
                    height: (rc.bottom - rc.top) as i64,
                }))
            }
        }
    }
    fn window_min_max(&mut self, title: &str, mode: TitleMatch) -> Result<Option<i64>, String> {
        super::toplevel::window_min_max(&self.state, title, mode)
    }
    fn window_wait(
        &mut self,
        title: &str,
        mode: TitleMatch,
        what: WaitFor,
        timeout_ms: u64,
        excludes: &[String],
    ) -> Result<Option<String>, String> {
        super::toplevel::window_wait(&self.state, title, mode, what, timeout_ms, excludes)
    }
    fn window_pid(&mut self, title: &str) -> Result<Option<i64>, String> {
        super::toplevel::window_pid(&self.state, title)
    }
    /// The style of a window, or its extended style.
    ///
    /// The number is the one of bits of Windows: the `WS_*` of the style
    /// and the `WS_EX_*` of the extended style. A window that is not
    /// there is a failure, and not a zero.
    fn window_style(&mut self, title: &str, extended: bool) -> Result<i64, String> {
        let window = self.the_window_of_the_title(title)?;
        unsafe { super::styles::the_style_of(window, extended) }
    }
    /// The colour that a window lets through.
    ///
    /// The colour is the colour key of a layered window, and the text is
    /// the `0x%06X` of the RGB that the v2 writes. A window that is not
    /// layered answers the empty text.
    fn window_trans_color(&mut self, title: &str) -> Result<String, String> {
        let window = self.the_window_of_the_title(title)?;
        unsafe { super::styles::the_transparent_colour_of(window) }
    }
    /// The style of a control of a window, or its extended style.
    ///
    /// A control is a window of its own, and its style is read the same
    /// way as the one of a window.
    fn control_style(&mut self, control: &str, title: &str, extended: bool) -> Result<i64, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Err(format!(
                "no window of the machine has a title that matches {title:?}."
            ));
        };
        super::controls::control_style(window, control, extended)
    }
    fn control_hwnds_of(&mut self, window: i64) -> Result<Vec<i64>, String> {
        Ok(super::controls::control_hwnds(
            window as isize as windows_sys::Win32::Foundation::HWND,
        ))
    }
    fn control_classnn_of(&mut self, control: i64) -> Result<String, String> {
        Ok(super::controls::control_classnn(
            control as isize as windows_sys::Win32::Foundation::HWND,
        ))
    }
    fn control_style_of_hwnd(&mut self, control: i64, extended: bool) -> Result<i64, String> {
        super::controls::control_style_by_hwnd(
            control as isize as windows_sys::Win32::Foundation::HWND,
            extended,
        )
    }
    /// The number of the window of the script.
    ///
    /// The window of the script is the hidden window that carries the
    /// messages of the session: the thread of the session makes it, and
    /// its number is the `A_ScriptHwnd` of the v2.
    ///
    /// Measured on the binary of v2.0.33: the style of
    /// the window of the script is `80674816` and the extended style is
    fn script_window(&mut self) -> Result<i64, String> {
        // The thread of the session is the one that pumps the messages,
        // and the window of the script is made by it: the thread begins
        // here, if it has not begun yet.
        let window = self.the_window_of_the_script()?;
        Ok(window as i64)
    }
    fn carries_the_gui(&mut self) -> bool {
        true
    }
    fn gui_is_open(&mut self) -> bool {
        // The script has a window of the v2 while any `Gui()` of it has one.
        self.state.guis.keys().any(|key| key.starts_with("v2:"))
    }
    fn gui_font_handle(&mut self, handle: u64) -> Result<i64, String> {
        // The language names the one window of the script with the number
        // one, while the machine knows it by its own handle; either name
        // finds the window. The font is the one the tree keeps for it -- the
        // stock font of the machine, or the one written on the window
        // afterwards. A window that is not there has no font, so it answers
        // the nought handle as a desktop without windows does.
        let by_machine_handle = self
            .state
            .guis
            .values()
            .find(|window| window.handle as u64 == handle);
        let by_number = if handle == 1 {
            self.the_v2_window()
        } else {
            None
        };
        Ok(by_machine_handle
            .or(by_number)
            .and_then(|window| window.font_handle)
            .unwrap_or(0) as i64)
    }
    fn gui_control_items(&mut self, number: u64) -> Result<Vec<String>, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_items_of_a_control(control)
    }
    fn gui_control_choice(&mut self, number: u64) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_chosen_item_of_a_control(control)
    }
    fn gui_control_choices(&mut self, number: u64) -> Result<Vec<i64>, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_chosen_items_indices_of_a_control(control)
    }
    fn gui_number_named(&mut self, classnn: &str) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        if let Ok(hwnd) = classnn.trim().parse::<i64>()
            && hwnd != 0
        {
            for (index, control) in window.controls.iter().enumerate() {
                if super::gui::the_handle_of(control) == hwnd {
                    return Ok(index as i64 + 1);
                }
            }
        }
        for (index, _control) in window.controls.iter().enumerate() {
            let number = super::gui::the_classnn_of(window, index as u64 + 1);
            if number.eq_ignore_ascii_case(classnn) {
                return Ok(index as i64 + 1);
            }
        }
        // The v1 names a control by its ClassNN or by its text: measured
        // in the CHM of the v1.1.37.02, the `ControlID` can be the
        // ClassNN of the control or its text, and the text matches with
        // the mode of the title.
        if !classnn.is_empty() {
            let mode = ahk::settings::title_match_mode();
            for (index, control) in window.controls.iter().enumerate() {
                if mode.matches(&super::gui::the_text_of(control), classnn).unwrap_or(false) {
                    return Ok(index as i64 + 1);
                }
            }
        }
        Err(format!("there is no control named {classnn}"))
    }
    fn gui_classnn(&mut self, number: u64) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        if super::gui::the_control(window, number).is_none() {
            return Err(format!("there is no control with the number {number}"));
        }
        Ok(super::gui::the_classnn_of(window, number))
    }
    fn gui_handle(&mut self, number: u64) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(super::gui::the_handle_of(control))
    }
    fn gui_focused(&mut self) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(focused) = super::gui::the_focused() else {
            return Ok(String::new());
        };
        for (index, control) in window.controls.iter().enumerate() {
            if control.handle == focused {
                return Ok(super::gui::the_classnn_of(window, index as u64 + 1));
            }
        }
        Ok(String::new())
    }
    fn gui_control_pos(&mut self, number: u64) -> Result<(i64, i64, i64, i64), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        // The place of a control is the place of it in the client area
        // of the window that holds it.
        //
        // The CHM of the v1.1.37.02 says of the sub-command "Pos" of the
        // `GuiControlGet`: "The position is relative to the GUI window's
        // client area, which is the area not including title bar, menu bar,
        // and borders."
        //
        // Measured on the binary of v1.1.37.02: the
        // `GuiControlGet, Edit, Pos` of an edit that the script put in the
        // window of the script answers 10,35, and the machine has the
        // control at 10,35 of the client area of the window.
        Ok(super::gui::the_place_of_the_control_in_the_window(window, control))
    }
    fn gui_line_count(&mut self, number: u64) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(super::gui::the_number_of_lines(control))
    }
    fn gui_caret(&mut self) -> Result<Option<(i64, i64)>, String> {
        Ok(super::gui::the_place_of_the_caret())
    }
    fn gui_combo_items(&mut self, number: u64) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_items_of_a_combo(control)
    }
    fn gui_combo_choice(&mut self, number: u64) -> Result<(i64, String), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_choice_of_a_combo(control)
    }
    fn gui_combo_find(&mut self, number: u64, text: &str) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_item_of_a_combo_is_found(control, text)
    }
    fn gui_margin(
        &mut self,
        handle: u64,
        x: Option<i64>,
        y: Option<i64>,
    ) -> Result<(), String> {
        self.gui_use(handle)?;
        if let Some(window) = self.the_v2_window_mut() {
            let current = window.margin;
            super::gui::the_margin_is_written(window, x.unwrap_or(current.0), y.unwrap_or(current.1));
        }
        Ok(())
    }
    fn gui_list_count(&mut self, number: u64) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Ok(super::listview::count(control));
        }
        super::gui::the_number_of_the_items_of_a_list(control)
    }
    fn gui_list_column_count(&mut self, number: u64) -> Option<i64> {
        let window = self.the_v2_window()?;
        let control = super::gui::the_control(window, number)?;
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Some(super::listview::column_count(control));
        }
        None
    }
    fn gui_list_insert_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<i64> {
        let window = self.the_v2_window()?;
        let control = super::gui::the_control(window, number)?;
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Some(super::listview::insert_col(control, col, options, title));
        }
        None
    }
    fn gui_list_modify_col(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Option<bool> {
        let window = self.the_v2_window()?;
        let control = super::gui::the_control(window, number)?;
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Some(super::listview::modify_col(control, col, options, title));
        }
        None
    }
    fn gui_list_delete_col(&mut self, number: u64, col: i64) -> Option<bool> {
        let window = self.the_v2_window()?;
        let control = super::gui::the_control(window, number)?;
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Some(super::listview::delete_col(control, col));
        }
        None
    }
    fn gui_list_delete(&mut self, number: u64, row: i64) -> Option<bool> {
        let window = self.the_v2_window()?;
        let control = super::gui::the_control(window, number)?;
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Some(super::listview::delete(control, row));
        }
        None
    }
    fn gui_list_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Ok(super::listview::text(control, row, col.max(1)));
        }
        let text = super::gui::the_text_of_an_item_of_a_list(control, row.saturating_sub(1))?;
        // The columns of an item are apart with a tab.
        Ok(text
            .split('\t')
            .nth(col.max(0) as usize)
            .unwrap_or("")
            .to_string())
    }
    fn gui_list_content(&mut self, number: u64, selected: bool) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Ok(super::listview::content(control, selected));
        }
        if selected {
            super::gui::the_chosen_items_of_a_list(control)
        } else {
            super::gui::the_items_of_a_list(control)
        }
    }
    fn gui_list_next(&mut self, number: u64, start: i64) -> Result<i64, String> {
        self.gui_list_next_with_mode(number, start, "")
    }
    fn gui_list_next_with_mode(
        &mut self,
        number: u64,
        start: i64,
        mode: &str,
    ) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return Ok(super::listview::next(control, start, mode));
        }
        super::gui::the_next_chosen_item_of_a_list(control, start)
    }
    fn gui_tree_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(super::treeview::get(control, item, attribute))
    }
    fn gui_tree_count(&mut self, number: u64) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_number_of_the_items_of_a_tree(control)
    }
    fn gui_tree_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_text_of_an_item_of_a_tree(control, item)
    }
    fn gui_tree_relation(&mut self, number: u64, item: i64, relation: &str) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        let rel = relation.trim().to_lowercase();
        match rel.as_str() {
            "parent" | "child" | "next" | "prev" | "previous" | "nextvisible" | "firstvisible" => {
                Ok(super::treeview::relation(control, item, &rel))
            }
            other => Err(format!(
                "the machine does not know the tree relation {other}."
            )),
        }
    }
    fn gui_tree_next(&mut self, number: u64, item: i64, mode: &str) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(super::treeview::next(control, item, mode))
    }
    fn gui_tree_selection(&mut self, number: u64) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_chosen_item_of_a_tree(control)
    }
    // -- the windows of the v1 ----------------------------------------------------
    //
    // The v1 names its windows: each name is a window of its own, and the
    // controls of a window are numbered from one inside it.
    fn v1_gui_windows(&mut self) -> Result<Vec<String>, String> {
        Ok(self
            .state
            .guis
            .keys()
            .filter(|key| !key.starts_with("v2:"))
            .cloned()
            .collect())
    }
    fn v1_gui_is_open(&mut self, name: &str) -> Result<bool, String> {
        Ok(self.state.guis.contains_key(name))
    }
    fn v1_gui_number_of(&mut self, name: &str) -> Result<i64, String> {
        if !self.state.guis.contains_key(name) {
            return Err(format!("there is no window named {name}"));
        }
        // The window that has no name is the one of the number one, and the
        // other ones are numbered after it, the way the v1 numbers them.
        let mut names: Vec<String> = self
            .state
            .guis
            .keys()
            .filter(|key| !key.starts_with("v2:"))
            .cloned()
            .collect();
        names.sort();
        let place = names.iter().position(|other| other == name).unwrap_or(0);
        Ok(place as i64 + 1)
    }
    fn v1_gui_number_named(&mut self, window: &str, name: &str) -> Result<i64, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control_named(window, name) else {
            // The text of a control is the way the v1 names it when it has
            // no variable and no ClassNN that matches. The mode of the
            // title of the machine says how the texts are compared.
            let mode = ahk::settings::title_match_mode();
            let Some(control) = super::gui::the_control_with_the_text(window, name, |text, name| {
                mode.matches(text, name).unwrap_or(false)
            }) else {
                return Err(format!("there is no control named {name}"));
            };
            return Ok(window
                .controls
                .iter()
                .position(|other| other.handle == control.handle)
                .map(|index| index as i64 + 1)
                .unwrap_or(0));
        };
        Ok(window
            .controls
            .iter()
            .position(|other| other.handle == control.handle)
            .map(|index| index as i64 + 1)
            .unwrap_or(0))
    }
    fn v1_gui_classnn(&mut self, window: &str, number: u64) -> Result<String, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        if super::gui::the_control(window, number).is_none() {
            return Err(format!("there is no control with the number {number}"));
        }
        Ok(super::gui::the_classnn_of(window, number))
    }
    fn v1_gui_control_name(&mut self, window: &str, number: u64) -> Result<String, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(control.name.clone())
    }
    fn v1_gui_name_of_handle(&mut self, handle: i64) -> Result<String, String> {
        for (name, window) in &self.state.guis {
            if window.handle as i64 == handle {
                return Ok(name.clone());
            }
        }
        Err(format!("there is no window with the handle {handle}"))
    }
    fn v1_gui_handle(&mut self, window: &str, number: u64) -> Result<i64, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(super::gui::the_handle_of(control))
    }
    fn v1_gui_window_handle(&mut self, window: &str) -> Result<i64, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        Ok(window.handle as i64)
    }
    fn v1_gui_caption(&mut self, window: &str, number: u64) -> Result<String, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        // The v1: the caption of a control is the text that the machine
        // shows in it, and it is what the `GuiControlGet` with the "Text"
        // in the `Value` gives.
        Ok(super::gui::the_text_of(control))
    }
    fn v1_gui_focused(&mut self, window: &str) -> Result<String, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(focused) = super::gui::the_focused() else {
            return Ok(String::new());
        };
        for (index, control) in window.controls.iter().enumerate() {
            if control.handle == focused {
                return Ok(super::gui::the_classnn_of(window, index as u64 + 1));
            }
        }
        Ok(String::new())
    }
    fn v1_gui_control_pos(
        &mut self,
        window: &str,
        number: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(super::gui::the_place_of_the_control_in_the_window(window, control))
    }
    fn v1_gui_submit(&mut self, window: &str) -> Result<Vec<(String, String)>, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let mut answer = Vec::new();
        for control in &window.controls {
            if control.name.is_empty()
                || !matches!(
                    control.kind.as_str(),
                    "edit"
                        | "updown"
                        | "checkbox"
                        | "radio"
                        | "ddl"
                        | "dropdownlist"
                        | "combobox"
                        | "listbox"
                        | "datetime"
                        | "monthcal"
                        | "hotkey"
                        | "slider"
                        | "tab"
                        | "tab2"
                        | "tab3"
                )
            {
                continue;
            }
            answer.push((control.name.clone(), super::gui::the_contents_of_the_v1(control)));
        }
        Ok(answer)
    }
    fn v1_lv_count(&mut self, number: u64, mode: &str) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        let mode = mode.trim().to_ascii_lowercase();
        Ok(if mode.is_empty() {
            super::listview::count(control)
        } else if mode.starts_with('s') {
            super::listview::selected_count(control)
        } else if mode.starts_with("col") {
            super::listview::column_count(control)
        } else {
            0
        })
    }
    fn v1_lv_next(&mut self, number: u64, start: i64, mode: &str) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::next(control, start, mode))
    }
    fn v1_lv_text(&mut self, number: u64, row: i64, col: i64) -> Result<String, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::text(control, row, col))
    }
    fn v1_lv_firstvisible(&mut self, number: u64) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::first_visible(control))
    }
    fn v1_tv_count(&mut self, number: u64) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::count(control))
    }
    fn v1_tv_text(&mut self, number: u64, item: i64) -> Result<String, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::text(control, item))
    }
    fn v1_tv_get(&mut self, number: u64, item: i64, attribute: &str) -> Result<bool, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::get(control, item, attribute))
    }
    fn v1_tv_child(&mut self, number: u64, parent: i64) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::relation(control, parent, "child"))
    }
    fn v1_tv_parent(&mut self, number: u64, item: i64) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::relation(control, item, "parent"))
    }
    fn v1_tv_next(&mut self, number: u64, item: i64, mode: &str) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::next(control, item, mode))
    }
    fn v1_tv_prev(&mut self, number: u64, item: i64) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::relation(control, item, "prev"))
    }
    fn v1_tv_selection(&mut self, number: u64) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::selection(control))
    }
    fn gui_cursor(&mut self, number: u64) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_place_of_the_caret_of_a_control(control)
    }
    fn gui_status_text(&mut self) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        super::gui::the_status_bar_text(window)
    }
    fn window_status_bar_text(&mut self, window_hwnd: u64, part: i64) -> Result<String, String> {
        if let Some(window) = self
            .state
            .guis
            .values()
            .find(|w| w.handle as u64 == window_hwnd)
        {
            return super::gui::the_status_bar_text_part(window, part);
        }
        Err("the target window has no accessible status bar.".to_string())
    }
    fn resolve_control_hwnd(
        &mut self,
        window_hwnd: u64,
        control: &str,
    ) -> Result<Option<u64>, String> {
        Ok(super::controls::resolve_control_hwnd(
            window_hwnd as windows_sys::Win32::Foundation::HWND,
            control,
        ))
    }
    fn window_control_pos(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
    ) -> Result<(i64, i64, i64, i64), String> {
        super::controls::window_control_pos(
            window_hwnd as windows_sys::Win32::Foundation::HWND,
            control_hwnd as windows_sys::Win32::Foundation::HWND,
        )
    }
    fn window_focused_control(&mut self, window_hwnd: u64) -> Result<Option<String>, String> {
        super::controls::window_focused_control(
            window_hwnd as windows_sys::Win32::Foundation::HWND,
        )
    }
    fn menu_handle(&mut self, menu: u64) -> Result<i64, String> {
        let Some(m) = self.state.menus.get((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        Ok(m.handle as i64)
    }
    fn menu_count(&mut self, menu: u64) -> Result<i64, String> {
        let Some(m) = self.state.menus.get((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        Ok(m.count())
    }
    fn menu_is_enabled(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        let Some(m) = self.state.menus.get((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.is_enabled(name)
    }
    fn menu_is_checked(&mut self, menu: u64, name: &str) -> Result<bool, String> {
        let Some(m) = self.state.menus.get((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.is_checked(name)
    }
    fn the_origin_of_the_menu(
        &mut self,
        origin: TheOriginOfTheMenu,
    ) -> Result<(i32, i32), String> {
        super::toplevel::the_origin_of_the_menu(origin)
    }
    fn prepare_gui_events(
        &mut self,
    ) -> Option<Box<dyn FnOnce() -> Result<Vec<String>, String>>> {
        let hotkeys = self.state.hotkeys.clone();
        Some(Box::new(move || {
            let mut events = super::hotkeys::the_events(&hotkeys)?;
            let of_the_windows = super::gui::the_events_of_the_gui();
            if let Some(chosen) = super::hotkeys::the_chosen_of_the_tray(&hotkeys) {
                events.push(format!("__tray_chosen:{chosen}"));
            }
            if let Some(cmd) = super::hotkeys::the_main_menu_command(&hotkeys) {
                events.push(format!("__maincmd:{cmd}"));
            }
            events.extend(of_the_windows);
            Ok(events)
        }))
    }
    fn resolve_gui_events(&mut self, events: Vec<String>) -> Vec<String> {
        let mut resolved = Vec::with_capacity(events.len());
        for mut event in events {
            if let Some(rest) = event.strip_prefix("__tray_chosen:") {
                if let Ok(chosen) = rest.parse::<usize>()
                    && let Some(callback) = self.the_callback_of_the_tray_item(chosen)
                    && !callback.is_empty()
                {
                    resolved.push(format!("v1menu:{callback}"));
                }
                continue;
            }
            if let Some(rest) = event.strip_prefix("v1size:") {
                let mut parts = rest.split(':');
                if let Some(handle) = parts.next().and_then(|it| it.parse::<isize>().ok()) {
                    let kind = parts.next().unwrap_or("0");
                    if let Some((name, window)) = self
                        .state
                        .guis
                        .iter()
                        .find(|(_, window)| window.handle as isize == handle)
                    {
                        let label = if name.is_empty() {
                            "GuiSize".to_string()
                        } else {
                            format!("{name}GuiSize")
                        };
                        let (width, height) = super::gui::the_client_size_of(window);
                        event = format!("v1size:{label}:{kind}:{width}:{height}:{handle}");
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }
            }
            resolved.push(event);
        }
        resolved
    }
    fn gui_events(&mut self) -> Result<Vec<String>, String> {
        let mut events = super::hotkeys::the_events(&self.state.hotkeys)?;
        let mut of_the_windows = super::gui::the_events_of_the_gui();
        // The item of the menu of the tray that the user chose: the icon of
        // the tray opens the menu of the tray of the script, and the
        // callback of the item is the one that the runtime runs.
        if let Some(chosen) = super::hotkeys::the_chosen_of_the_tray(&self.state.hotkeys)
            && let Some(callback) = self.the_callback_of_the_tray_item(chosen)
                && !callback.is_empty() {
                    events.push(format!("v1menu:{callback}"));
                }
        if let Some(cmd) = super::hotkeys::the_main_menu_command(&self.state.hotkeys) {
            events.push(format!("__maincmd:{cmd}"));
        }
        // The v1: the window that is resized runs the label
        // `<name>GuiSize` of the script, with the handle of the
        // window, the kind of the change, and the size of the client
        // area of it.
        for event in of_the_windows.iter_mut() {
            let Some(rest) = event.strip_prefix("v1size:") else {
                continue;
            };
            let mut parts = rest.split(':');
            let Some(handle) = parts.next().and_then(|it| it.parse::<isize>().ok()) else {
                continue;
            };
            let kind = parts.next().unwrap_or("0");
            let Some((name, window)) = self
                .state
                .guis
                .iter()
                .find(|(_, window)| window.handle as isize == handle)
            else {
                continue;
            };
            let label = if name.is_empty() {
                "GuiSize".to_string()
            } else {
                format!("{name}GuiSize")
            };
            let (width, height) = super::gui::the_client_size_of(window);
            *event = format!(
                "v1size:{label}:{kind}:{width}:{height}:{handle}"
            );
        }
        events.extend(of_the_windows);
        Ok(events)
    }
    fn window_by_id(&mut self, id: i64) -> Option<ahk::desktop::WindowInfo> {
        super::toplevel::the_window_of_the_handle(id)
    }
    fn window_parent(&mut self, id: i64) -> Result<Option<i64>, String> {
        super::toplevel::the_parent_of_the_window(id)
    }
    fn active_window(&mut self, include_text: bool) -> Result<Option<ahk::desktop::WindowInfo>, String> {
        super::toplevel::the_active_window_of_the_machine(include_text)
    }
    fn windows(&mut self) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        // The window that the compositor has on the screen is the
        // window that the script sees: the listing and the enumeration
        // use the same criterion of the rule of the visibility.
        let mut all = super::toplevel::the_windows_of_the_machine_filtered(false)?;
        for window in &mut all {
            let handle = window.id as windows_sys::Win32::Foundation::HWND;
            window.active = super::toplevel::the_window_is_active(handle);
        }
        Ok(all)
    }
    fn windows_including_hidden(&mut self, hidden: bool) -> Result<Vec<ahk::desktop::WindowInfo>, String> {
        let mut all = super::toplevel::the_windows_of_the_machine_filtered(hidden)?;
        for window in &mut all {
            let handle = window.id as windows_sys::Win32::Foundation::HWND;
            window.active = super::toplevel::the_window_is_active(handle);
        }
        Ok(all)
    }
    fn window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<Option<bool>, String> {
        super::toplevel::the_window_is_enabled(window.id)
    }
    fn always_on_top(&mut self, window: &ahk::desktop::WindowInfo) -> Result<Option<bool>, String> {
        super::toplevel::the_window_is_always_on_top(window.id)
    }
    fn gui_selection(&mut self, number: u64) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_chosen_items_of_a_list(control)
    }
    fn the_window_at(&mut self, x: i64, y: i64) -> Result<Option<i64>, String> {
        super::toplevel::the_window_at(x, y)
    }
    fn the_window_under_the_pointer(&mut self, mode: i64) -> Result<(i64, i64), String> {
        let (x, y) = self.mouse_position()?;
        Ok(super::toplevel::the_window_and_the_control_under_the_pointer(
            x,
            y,
            mode & 0x01 != 0,
        ))
    }
    fn window_capabilities(&mut self) -> Vec<String> {
        // The names are the ones of `WinGetCapability`, and the list is the
        // part of them that this desktop carries.
        //
        // WHY the names and not the phrases of the machine: the script asks
        // for a name of this list, and a list of phrases answers `0` to
        // every name it is asked.
        vec![
            "AlwaysOnTopGet".to_string(),
            "AlwaysOnTopSet".to_string(),
            "WindowEnabledGet".to_string(),
            "ControlEnabledGet".to_string(),
            "WindowList".to_string(),
            "WindowActivate".to_string(),
            "WindowMinimize".to_string(),
            "WindowClose".to_string(),
        ]
    }
    fn control_text(&mut self, control: &str, title: &str) -> Result<ControlAnswer, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Ok(ControlAnswer::NoSuchWindow);
        };
        Ok(super::controls::control_text(window, control))
    }
    fn control_visible(&mut self, control: &str, title: &str) -> Result<ControlFlag, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Ok(ControlFlag::NoSuchWindow);
        };
        Ok(super::controls::control_visible(window, control))
    }
    fn control_enabled(&mut self, control: &str, title: &str) -> Result<ControlFlag, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Ok(ControlFlag::NoSuchWindow);
        };
        Ok(super::controls::control_enabled(window, control))
    }
    fn control_get_choice(&mut self, control: &str, title: &str) -> Result<Option<String>, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Ok(None);
        };
        let Some(ctrl) = super::controls::the_control_of(window, control) else {
            return Ok(None);
        };
        let (_, text) = super::controls::control_choice_hwnd(ctrl)?;
        Ok(Some(text))
    }
    fn control_checked_hwnd(&mut self, control_hwnd: u64) -> Result<i64, String> {
        super::controls::control_checked_hwnd(
            control_hwnd as windows_sys::Win32::Foundation::HWND,
        )
    }
    fn control_choice_hwnd(&mut self, control_hwnd: u64) -> Result<(i64, String), String> {
        super::controls::control_choice_hwnd(
            control_hwnd as windows_sys::Win32::Foundation::HWND,
        )
    }
    fn control_find_string_hwnd(
        &mut self,
        control_hwnd: u64,
        needle: &str,
    ) -> Result<i64, String> {
        super::controls::control_find_string_hwnd(
            control_hwnd as windows_sys::Win32::Foundation::HWND,
            needle,
        )
    }
}
impl WindowsChange for WindowsDesktop {
    /// The style of a window is written, or its extended style.
    ///
    /// The `style` is the new **absolute** style: the one that computes
    /// the `+`, the `-` and the `^` over the style that was there is the
    /// runtime.
    ///
    /// What the machine does is what the v2 does: the writing is
    /// checked by the reading that comes after it, the frame of the
    /// window is drawn again with the `SetWindowPos` and the window is
    /// invalidated with the `InvalidateRect`.
    fn window_set_style(&mut self, title: &str, style: i64, extended: bool) -> Result<(), String> {
        let window = self.the_window_of_the_title(title)?;
        unsafe { super::styles::the_style_is_written(window, style, extended, true) }
    }
    /// The colour that a window lets through is written.
    ///
    /// The `color` comes normalised: `0xRRGGBB` (the RGB that the
    /// script wrote) or the empty text (the colour goes away). The
    /// window becomes layered when the colour comes, and it loses the
    /// `WS_EX_LAYERED` when the colour goes away.
    fn window_set_trans_color(&mut self, title: &str, color: &str) -> Result<(), String> {
        let window = self.the_window_of_the_title(title)?;
        unsafe { super::styles::the_transparent_colour_is_written(window, color) }
    }
    /// The style of a control of a window is written, or its extended
    /// style.
    ///
    /// The `style` is the new **absolute** style: the one that computes
    /// the `+`, the `-` and the `^` over the style that was there is the
    /// runtime.
    fn control_set_style(
        &mut self,
        control: &str,
        title: &str,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Err(format!(
                "no window of the machine has a title that matches {title:?}."
            ));
        };
        super::controls::control_set_style(window, control, style, extended)
    }
    fn control_set_style_of_hwnd(
        &mut self,
        control: i64,
        style: i64,
        extended: bool,
    ) -> Result<(), String> {
        super::controls::control_set_style_by_hwnd(
            control as isize as windows_sys::Win32::Foundation::HWND,
            style,
            extended,
        )
    }
    fn gui_open(&mut self, title: &str) -> Result<u64, String> {
        // Every `Gui()` of the v2 is a window of its own, hidden until the
        // `Show`: the answer is the handle of the machine, and it is the
        // `Hwnd` of the `Gui` that asked. Measured on the binary of v2.0.33
        // (`target/probes/win/g20.ahk` and `g22.ahk`): the window that was
        // just made is of the style `0x84CA0000` and of the extended style
        // `0x100` -- the style of the window of the v1 -- and it is at 0,0,
        // of 0x0, and not on the screen.
        let window = super::gui::open_of_the_v1(title)?;
        let handle = window.handle as u64;
        super::gui::the_window_of_the_v2_is_made(window.handle as isize);
        let key = Self::the_key_of_a_window_of_the_v2(handle);
        self.state.guis.insert(key.clone(), window);
        self.state.window_of_the_v2 = key;
        Ok(handle)
    }
    fn gui_use(&mut self, handle: u64) -> Result<(), String> {
        let key = Self::the_key_of_a_window_of_the_v2(handle);
        if !self.state.guis.contains_key(&key) {
            return Err("the window of the script is not there any more.".to_string());
        }
        self.state.window_of_the_v2 = key;
        Ok(())
    }
    fn gui_add_with_options(
        &mut self,
        handle: u64,
        kind: &str,
        name: &str,
        text: &str,
        style: TheStyleOfTheV1,
        place: ThePlaceOfTheV1,
    ) -> Result<(u64, String), String> {
        self.gui_use(handle)?;
        let key = Self::the_key_of_a_window_of_the_v2(handle);
        let added = {
            let Some(window) = self.the_v2_window_mut() else {
                return Err("there is no window of the script".to_string());
            };
            super::gui::add_named(window, kind, text, name, None, style)?
        };
        // The place of the control is asked for by the `x`, the `y`, the
        // `w` and the `h` of the options, by a section, or by the image of a
        // picture -- the rule of the `Gui, Add` of the v1.
        if place.x.is_some()
            || place.y.is_some()
            || place.width.is_some()
            || place.height.is_some()
            || place.section
            || kind.eq_ignore_ascii_case("picture")
            || kind.eq_ignore_ascii_case("pic")
        {
            self.v1_gui_place(&key, added.0, place)?;
        }
        Ok(added)
    }
    fn gui_add(&mut self, _handle: u64, kind: &str, text: &str) -> Result<(u64, String), String> {
        let Some(window) = self.the_v2_window_mut() else {
            return Err("there is no window of the script".to_string());
        };
        super::gui::add(window, kind, text)
    }
    fn gui_show(&mut self, _handle: u64) -> Result<(), String> {
        let Some(window) = self.the_v2_window_mut() else {
            return Err("there is no window of the script".to_string());
        };
        super::gui::the_window_is_shown(window, true);
        Ok(())
    }
    fn gui_font(&mut self, handle: u64, options: &str, name: &str) -> Result<(), String> {
        let key = Self::the_key_of_a_window_of_the_v2(handle);
        let Some(window) = self.state.guis.get_mut(&key) else {
            return Err("the window of the script is not there any more.".to_string());
        };
        match super::gui::the_font_of_the_v1_from(window.font.as_ref(), options, name) {
            Some(font) => super::gui::the_font_is_written(window, font),
            None => super::gui::the_font_is_reset(window),
        }
        Ok(())
    }
    fn gui_control_font(
        &mut self,
        handle: u64,
        number: u64,
        options: &str,
        name: &str,
    ) -> Result<(), String> {
        let key = Self::the_key_of_a_window_of_the_v2(handle);
        let Some(window) = self.state.guis.get_mut(&key) else {
            return Err("the window of the script is not there any more.".to_string());
        };
        super::gui::the_control_font_is_written(window, number, options, name)
    }
    fn gui_back_color(&mut self, handle: u64, color: &str) -> Result<(), String> {
        let key = Self::the_key_of_a_window_of_the_v2(handle);
        let Some(window) = self.state.guis.get_mut(&key) else {
            return Err("the window of the script is not there any more.".to_string());
        };
        let colour = super::gui::the_colour_of_the_v1(color)?;
        super::gui::the_background_is_written(window, colour);
        Ok(())
    }
    fn gui_hide(&mut self) -> Result<(), String> {
        let Some(window) = self.the_v2_window_mut() else {
            return Err("there is no window of the script".to_string());
        };
        super::gui::the_window_is_shown(window, false);
        Ok(())
    }
    fn the_script_window_is_named(&mut self, title: &str) {
        self.state.script_window_title = title.to_string();
        let window = self
            .state
            .hotkeys
            .lock()
            .ok()
            .and_then(|hotkeys| hotkeys.script_window);
        if let Some(window) = window {
            let hwnd = window as windows_sys::Win32::Foundation::HWND;
            if unsafe { IsWindow(hwnd) } != 0 {
                let wide = super::sys::Wide::of(title);
                unsafe {
                    SetWindowTextW(hwnd, wide.as_ptr());
                }
            }
        }
    }
    fn main_window_is_shown(&mut self, show: bool) {
        self.state.main_window_allowed = show;
        let window = self
            .state
            .hotkeys
            .lock()
            .ok()
            .and_then(|hotkeys| hotkeys.script_window);
        let Some(window) = window else {
            return;
        };
        let hwnd = window as windows_sys::Win32::Foundation::HWND;
        if unsafe { IsWindow(hwnd) } == 0 {
            return;
        }
        if show {
            // The v2 does not put the main window on the screen when
            // `A_AllowMainWindow` becomes 1: it only allows it, and the tray
            // `Open` / the pause / the suspend are what show it. Measured on
            // the binary of v2.0.34 (`mainwin-min.ahk`, bare and with a hotkey,
            // idle through a timer, normal and hidden launcher): the
            // `IsWindowVisible` of the `A_ScriptHwnd` stays 0 after
            // `A_AllowMainWindow := 1`. The menu bar is prepared here so the
            // window has it when it is opened.
            unsafe {
                super::gui::the_main_menu_bar_is_set(hwnd);
            }
        } else {
            unsafe {
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW,
                );
            }
        }
    }
    fn gui_destroy(&mut self, handle: u64) -> Result<(), String> {
        // The window that the handle names is taken away and the other ones
        // stay: measured on the binary of v2.0.33 (`target/probes/win/g20.ahk`),
        // after the `Destroy()` of one of three windows the two others are
        // counted. A handle that names no window is not an error.
        let key = Self::the_key_of_a_window_of_the_v2(handle);
        let Some(mut window) = self.state.guis.remove(&key) else {
            return Ok(());
        };
        super::gui::the_window_of_the_v2_is_gone(window.handle as isize);
        super::gui::the_window_is_closed(&window);
        window.controls.clear();
        if self.state.window_of_the_v2 == key {
            self.state.window_of_the_v2 = self
                .state
                .guis
                .keys()
                .find(|key| key.starts_with("v2:"))
                .cloned()
                .unwrap_or_default();
        }
        Ok(())
    }
    fn dbg_gui_snapshot(&mut self) -> Vec<DebugGuiWindowInfo> {
        self.state
            .guis
            .values()
            .map(super::gui::the_window_debug_snapshot)
            .collect()
    }
    fn dbg_gui_set_visible(&mut self, hwnd: Option<u64>, show: bool) -> Vec<u64> {
        let mut updated = Vec::new();
        for window in self.state.guis.values_mut() {
            let wh = window.handle as usize as u64;
            if let Some(target) = hwnd
                && wh != target
            {
                continue;
            }
            super::gui::the_window_force_visible(window, show);
            updated.push(wh);
        }
        updated
    }
    fn gui_title(&mut self, _handle: u64, setting: Option<&str>) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        match setting {
            Some(title) => {
                super::gui::the_title_is_written(window, title);
                Ok(title.to_string())
            }
            None => Ok(super::gui::the_title_of(window)),
        }
    }
    fn gui_place(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
    ) -> Result<(), String> {
        // The `Move` of the v2 gives the size of the **window** -- the frame
        // around the client area is a part of it. Measured on the binary of
        // v2.0.33 (`target/probes/win/g24.ahk`): the `Move(,,260, 140)`
        // leaves a window of 260x140 with a client area of 244x101.
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let (frame_width, frame_height) = super::gui::the_frame_of_the_window(window);
        super::gui::the_place_is_given(
            window,
            x,
            y,
            width.map(|width| width - frame_width),
            height.map(|height| height - frame_height),
        )
    }
    fn gui_flash(&mut self, handle: u64, blink: bool) -> Result<(), String> {
        let hwnd = handle as windows_sys::Win32::Foundation::HWND;
        if !hwnd.is_null() && unsafe { IsWindow(hwnd) } != 0 {
            unsafe {
                FlashWindow(hwnd, if blink { 1 } else { 0 });
            }
        }
        Ok(())
    }
    // The nine are the ones of the trait: the place, the size, the hiding,
    // the mode and the centering of one `Show` of a window.
    #[allow(clippy::too_many_arguments)]
    fn gui_window_is_shown(
        &mut self,
        handle: u64,
        x: Option<i64>,
        y: Option<i64>,
        mut width: Option<i64>,
        mut height: Option<i64>,
        hide: bool,
        mode: &str,
        centered: (bool, bool),
    ) -> Result<(), String> {
        self.gui_use(handle)?;
        // The first show of a window that has no size gives it the size of
        // the controls it holds, and the margins of the window around them
        // -- with no control, the margins alone.
        //
        // Measured on the binary of v2.0.33 (`target/probes/win/g24.ahk`):
        // the `Show()` of a window that holds a button of 100x30 gives a
        // client area of 120x42, the `Show()` of a window that holds nothing
        // gives one of 10x6, and a `Show()` that comes after the first one
        // changes nothing.
        let first = self.the_v2_window().is_some_and(|window| !window.shown);
        if first {
            let (controls_width, controls_height) = self
                .the_v2_window()
                .map(super::gui::the_extent_of_the_controls)
                .unwrap_or((0, 0));
            let (margin_x, margin_y) = self
                .the_v2_window()
                .map(|window| window.margin)
                .unwrap_or((0, 0));
            width = width.or(Some(controls_width + margin_x));
            height = height.or(Some(controls_height + margin_y));
        }
        let key = Self::the_key_of_a_window_of_the_v2(handle);
        // The place, the size and the centering are the ones of the
        // `Gui, Show` of the v1: the size is the client one, and the first
        // show of a window that has no place puts it in the middle of the
        // work area (measured on the same binary: 1828,1039 for a window of
        // 136x81 on a work area of 3792x2160).
        self.v1_gui_window_place(
            &key,
            x,
            y,
            width,
            height,
            centered.0,
            centered.1,
        )?;
        let Some(window) = self.the_v2_window_mut() else {
            return Err("there is no window of the script".to_string());
        };
        if hide {
            // Measured on the same binary: the `Show("Hide")` gives the
            // window its place and its size and leaves it hidden.
            super::gui::the_window_is_shown(window, false);
            return Ok(());
        }
        if mode == "noactivate" {
            super::gui::the_window_is_shown_without_activating(window);
        } else {
            super::gui::the_window_is_shown(window, true);
        }
        if matches!(mode, "minimize" | "maximize" | "restore") {
            super::gui::the_option_is_applied(window, mode, true)?;
        }
        Ok(())
    }
    fn gui_value(&mut self, number: u64, setting: Option<&str>) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        match setting {
            // The text of the control is written when the setting is there,
            // and read when it is not.
            Some(text) => {
                super::gui::the_text_is_written(control, text);
                Ok(text.to_string())
            }
            None => Ok(super::gui::the_text_of(control)),
        }
    }
    fn gui_control_select(&mut self, number: u64, index: i64) -> Result<(), String> {
        let Some(window) = self.the_v2_window_mut() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_item_of_a_control_is_selected(control, index)?;
        // The tab of the script that is chosen is the page of it: the
        // controls of the page are shown with it.
        if control.class == "SysTabControl32" {
            window.current_tab_control = Some(control.handle as isize);
            window.current_tab_page = if index > 0 {
                Some(index as usize)
            } else {
                None
            };
            window.active_tab_page = index.max(0) as usize;
            window.tab_just_switched = true;
        }
        Ok(())
    }
    fn gui_focus(&mut self, number: u64) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_focus_is_given(control);
        Ok(())
    }
    fn gui_size(&mut self, number: u64, width: i64, height: i64) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_size_is_changed(control, width, height);
        Ok(())
    }
    fn gui_combo_add(&mut self, number: u64, text: &str) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_item_of_a_combo_is_added(control, text)
    }
    fn gui_combo_select(
        &mut self,
        number: u64,
        wanted: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_item_of_a_combo_is_chosen(control, wanted, by_text)
    }
    fn gui_combo_delete(&mut self, number: u64, index: &str) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_item_of_a_combo_is_removed(control, index)
    }
    fn gui_combo_dropdown(&mut self, number: u64, show: bool) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_list_of_a_combo_is_shown(control, show)
    }
    fn gui_list_add(&mut self, number: u64, cells: &[String]) -> Result<i64, String> {
        self.gui_list_add_with_options(number, "", cells)
    }
    fn gui_list_add_with_options(
        &mut self,
        number: u64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return super::listview::add(control, options, cells);
        }
        super::gui::the_item_of_a_list_is_added(control, cells)
    }
    fn gui_list_insert(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if control.class.eq_ignore_ascii_case("SysListView32") {
            return super::listview::insert(control, row, options, cells);
        }
        super::gui::the_item_of_a_list_is_added(control, cells)
    }
    fn gui_status_text_part(
        &mut self,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if super::gui::the_status_bar_text_is_written(control, text, part, style) {
            Ok(())
        } else {
            Err("Failed".to_string())
        }
    }
    fn gui_status_parts(&mut self, number: u64, widths: &[i32]) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        let hwnd = super::gui::the_status_bar_parts_are_written(control, widths);
        if hwnd == 0 {
            Err("Failed".to_string())
        } else {
            Ok(hwnd)
        }
    }
    fn gui_status_icon(
        &mut self,
        number: u64,
        filename: &str,
        icon_number: i64,
        part: i64,
    ) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_status_bar_icon_is_written(control, filename, icon_number, part)
    }
    fn gui_list_modify(&mut self, number: u64, row: i64, cells: &[String]) -> Result<i64, String> {
        self.gui_list_modify_with_options(number, row, "", cells)
    }
    fn gui_list_modify_with_options(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if control.class.eq_ignore_ascii_case("SysListView32") {
            let ok = super::listview::modify(control, row, options, cells);
            return Ok(if ok { row.max(1) } else { 0 });
        }
        super::gui::the_item_of_a_list_is_written(control, row, cells)
    }
    fn gui_tree_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_item_of_a_tree_is_added(control, text, parent, options)
    }
    fn gui_tree_modify(&mut self, number: u64, item: i64, options: &str) -> Result<i64, String> {
        self.gui_tree_modify_text(number, item, options, None)
    }
    fn gui_tree_modify_text(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        if super::treeview::modify(control, item, options, text) {
            Ok(item)
        } else {
            Ok(0)
        }
    }
    fn gui_tree_delete(&mut self, number: u64, item: i64) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_item_of_a_tree_is_removed(control, item)?;
        Ok(item)
    }
    fn v1_gui_open(&mut self, name: &str, title: &str) -> Result<String, String> {
        if self.state.guis.contains_key(name) {
            return Ok(name.to_string());
        }
        // The window of the v1 is a window of its own with the styles
        // that the v1 gives to it: the `WS_POPUP` makes it a window of
        // its own and not a control, and a script of the v1 owns
        // the windows that it paints its picture into.
        let mut window = super::gui::open_of_the_v1_with_icons(title, self.state.v1_gui_icons)?;
        window.name = name.to_string();
        super::gui::the_window_name_is_set(window.handle as isize, &window.name, &window.label);
        self.state.guis.insert(name.to_string(), window);
        Ok(name.to_string())
    }
    fn v1_gui_add(
        &mut self,
        window: &str,
        kind: &str,
        variable: &str,
        text: &str,
        style: TheStyleOfTheV1,
    ) -> Result<(u64, String), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        super::gui::add_named(window, kind, text, variable, None, style)
    }
    fn v1_gui_place(
        &mut self,
        window: &str,
        number: u64,
        place: ThePlaceOfTheV1,
    ) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        let style = super::gui::the_style_of_the_control(control);
        const UDS_AUTOBUDDY: u32 = 0x0008;
        if control.kind == "updown"
            && place.x.is_none()
            && place.y.is_none()
            && place.width.is_none()
            && place.height.is_none()
            && (style & UDS_AUTOBUDDY) != 0
            && number > 1
        {
            let updown_handle = control.handle;
            let buddy_handle = window.controls[number as usize - 2].handle;
            super::gui::attach_updown_buddy(updown_handle, buddy_handle);
            window.layout_anchor_control = Some(buddy_handle as isize);
            window.tab_just_switched = false;
            return Ok(());
        }
        let (_, _, old_width, old_height) = super::gui::the_place_of(control);
        // The place of the control is the one that the options of the v1
        // ask for, and the machine computes it from the window and from
        // the control that was added before it.
        let (x, y, req_width, mut req_height) =
            super::gui::the_place_of_a_control_is_computed(window, number, place);
        if req_height.is_none()
            && let Some(rows) = place.rows {
                req_height = Some(super::gui::the_height_of_rows(window, &control.kind, rows));
            }
        let style = super::gui::the_style_of_the_control(control);
        let (width, height) = super::gui::the_size_of_a_control(
            window,
            &control.kind,
            &control.text,
            style,
            req_width,
            req_height,
        );
        let the_place = super::gui::ThePlace {
            x,
            y,
            width: if width > 0 { width } else { old_width },
            height: if height > 0 { height } else { old_height },
        };
        super::gui::the_place_of_a_control_is_written(control, the_place);
        // The image of a picture control goes into it when the control
        // has its place: pass the requested dimensions (preserving -1 for
        // aspect-ratio scaling) so high-res icons and bitmaps scale properly.
        if control.kind == "picture" {
            super::gui::the_picture_is_loaded(control, req_width, req_height);
        }
        let is_tab = control.class == "SysTabControl32";
        // The v1: the first control of a window always begins a section,
        // and the options of a control may ask for a new one.
        //
        // Read in the source of the v1 (`script_gui.cpp:4099-4107`).
        if place.section || number <= 1 {
            window.section = Some((x, y));
            window.section_at = Some(number.max(1) as usize - 1);
        }
        if !is_tab {
            window.tab_just_switched = false;
            window.layout_anchor_control = None;
        }
        Ok(())
    }
    fn v1_gui_use_window(&mut self, window: &str) -> Result<(), String> {
        self.state.window_of_the_lists = window.to_string();
        Ok(())
    }
    fn v1_gui_window_place(
        &mut self,
        window: &str,
        x: Option<i64>,
        y: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        centered_x: bool,
        centered_y: bool,
    ) -> Result<(), String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        // The v1: the first show of the window gives it the size of the
        // controls that it holds, and puts it in the middle of the screen.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02
        // (the probe of the measurement): the `Gui, B: Show` of a window that
        // holds a button of 30x20 at 0,0 and a button of 30x20 at 40,30
        // gives a client area of 70x50, and the window is in the middle of
        // the screen. The source of the v1 (`script_gui.cpp:6763-6786` and
        // `script_gui.cpp:6815-6819`) asks `mGuiShowHasNeverBeenDone`
        // before it reads the size of the client area, and it centers the
        // window that is shown for the first time.
        let first = !window.shown;
        let (mut width, mut height) = (width, height);
        if first {
            let (control_width, control_height) = super::gui::the_size_of_the_controls(window);
            width = width.or(Some(control_width));
            height = height.or(Some(control_height));
        }
        // The v1: the window that has no size is not moved, and the one
        // that has a size is centered in the work area of the screen.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02
        // (the probe of the measurement): the `Gui, A: Show` of a window that holds no
        // control leaves the window at (-32768,-32768) with a client area
        // of 0x0 -- the window is neither moved nor resized. The tree put
        // it in the middle of the screen, and a script of the v1
        // paints its picture in a window like this one: the canvas of it
        // was in the middle of the screen instead of the corner of the
        // window of the program, and the background of the program was
        // not seen.
        let empty = width.unwrap_or(0) <= 0 && height.unwrap_or(0) <= 0;
        let mut x = x;
        let mut y = y;
        let mut centered_x = centered_x && !empty;
        let mut centered_y = centered_y && !empty;
        if !empty {
            centered_x = centered_x || (first && x.is_none());
            centered_y = centered_y || (first && y.is_none());
        }
        if centered_x || centered_y {
            // The v1 centers the window in the work area of the screen --
            // the source of the v1 (`script_gui.cpp:6863-6865`) asks for it
            // with the `SPI_GETWORKAREA` -- and it centers the window
            // itself, with the border and the caption around it.
            let (left, top, right, bottom) = super::screen::monitor_work_area(
                super::screen::primary_monitor()?,
            )?
            .unwrap_or_else(|| {
                let (width, height) = super::screen::screen_size().unwrap_or((0, 0));
                (0, 0, width, height)
            });
            if centered_x && x.is_none() {
                let (width, _) = super::gui::the_size_of_the_window(window, width, height);
                let width = width.unwrap_or_else(|| super::gui::the_width_of(window));
                x = Some(left + (right - left - width) / 2);
            }
            if centered_y && y.is_none() {
                let (_, height) = super::gui::the_size_of_the_window(window, width, height);
                let height = height.unwrap_or_else(|| super::gui::the_height_of(window));
                y = Some(top + (bottom - top - height) / 2);
            }
        }
        super::gui::the_place_is_given(window, x, y, width, height)
    }
    fn v1_gui_choose(
        &mut self,
        window: &str,
        number: u64,
        value: &str,
        by_text: bool,
    ) -> Result<i64, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_item_of_a_control_is_chosen(control, value, by_text)
    }
    fn v1_gui_tab(&mut self, window: &str, tab: i64) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        super::gui::the_tab_is_chosen(window, tab)
    }
    fn v1_gui_value(
        &mut self,
        window: &str,
        number: u64,
        setting: Option<&str>,
    ) -> Result<String, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        match setting {
            Some(text) => {
                super::gui::the_text_is_written(control, text);
                Ok(text.to_string())
            }
            // The v1: the contents of the control are the state of a check
            // box and of a radio button, the position of a bar of the
            // progress and of a field of numbers, and the text of it for
            // the others.
            //
            // Measured on the binary of v1.1.37.02: the
            // `GuiControlGet, out, , CHK` of a check box that the script
            // made checked answers "1".
            None => Ok(super::gui::the_contents_of_the_v1(control)),
        }
    }
    fn v1_gui_flag(
        &mut self,
        window: &str,
        number: u64,
        what: &str,
        setting: Option<bool>,
    ) -> Result<i64, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        match what {
            "enabled" => {
                if let Some(on) = setting {
                    super::gui::the_enabling_is_changed(control, on);
                }
                Ok(super::gui::the_control_is_enabled(control) as i64)
            }
            "visible" => {
                if let Some(on) = setting {
                    super::gui::the_visibility_is_changed(control, on);
                }
                Ok(super::gui::the_control_is_visible_on_screen(control) as i64)
            }
            other => Err(format!("the tree does not carry the {other} of a control.")),
        }
    }
    fn v1_gui_visible(&mut self, window: &str, number: u64, on: bool) -> Result<(), String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_visibility_is_changed(control, on);
        Ok(())
    }
    fn v1_gui_focus(&mut self, window: &str, number: u64) -> Result<(), String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_focus_is_given(control);
        Ok(())
    }
    fn v1_gui_show(&mut self, window: &str, title: &str) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        if !title.trim().is_empty() {
            super::gui::the_title_is_written(window, title);
        }
        super::gui::the_window_is_shown(window, true);
        Ok(())
    }
    fn v1_gui_show_without_activating(&mut self, window: &str, title: &str) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        if !title.trim().is_empty() {
            super::gui::the_title_is_written(window, title);
        }
        super::gui::the_window_is_shown_without_activating(window);
        Ok(())
    }
    fn v1_gui_auto_size(&mut self, window: &str) -> Result<(), String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        super::gui::the_window_is_sized_to_its_controls(window);
        Ok(())
    }
    fn v1_gui_hide(&mut self, window: &str) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        super::gui::the_window_is_shown(window, false);
        Ok(())
    }
    fn v1_gui_destroy(&mut self, window: &str) -> Result<(), String> {
        let Some(mut window) = self.state.guis.remove(window) else {
            return Err(format!("there is no window named {window}"));
        };
        super::gui::the_window_is_closed(&window);
        window.controls.clear();
        Ok(())
    }
    fn v1_gui_title(&mut self, window: &str, setting: Option<&str>) -> Result<String, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        match setting {
            Some(title) => {
                super::gui::the_title_is_written(window, title);
                Ok(title.to_string())
            }
            None => Ok(super::gui::the_title_of(window)),
        }
    }
    fn v1_gui_option(
        &mut self,
        window: &str,
        name: &str,
        value: Option<&str>,
        on: bool,
    ) -> Result<(), String> {
        match value {
            Some(value) => {
                let Some(window) = self.state.guis.get_mut(window) else {
                    return Err(format!("there is no window named {window}"));
                };
                super::gui::the_option_with_a_value_is_applied(window, name, value, on)
            }
            None => {
                let Some(window) = self.state.guis.get(window) else {
                    return Err(format!("there is no window named {window}"));
                };
                super::gui::the_option_is_applied(window, name, on)
            }
        }
    }
    fn v1_gui_style(
        &mut self,
        window: &str,
        extended: bool,
        style: u32,
        on: bool,
    ) -> Result<(), String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        super::gui::the_style_is_applied(window, extended, style, on)
    }
    fn v1_gui_owner(
        &mut self,
        window: &str,
        owner: Option<&str>,
        parent: bool,
    ) -> Result<(), String> {
        // The owner is the name of another window of the script, or the
        // handle of a window of the machine.
        //
        // Measured on the binary of v1.1.37.02: the
        // `+Owner` with the handle of a window of the machine gives the
        // owner to the window, and the handle may be written in decimal
        // or in hexadecimal; the `+Owner` with no value gives the owner
        // that the main window of the script has; the `+Owner` with a
        // number that is not a window of the machine and the `+Owner` with
        // a name that is not a window of the script are the error
        // "Invalid or nonexistent owner or parent window."
        let handle = match owner {
            // The v1: the `-Owner` takes the owner away from the window.
            None => None,
            Some(text) => Some(self.the_owner_of_the_option(text, parent)?),
        };
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(handle) = handle else {
            super::gui::the_owner_is_removed(window, parent);
            return Ok(());
        };
        if handle == window.handle {
            // The v1: a window cannot own itself.
            return Err("Invalid or nonexistent owner or parent window.".to_string());
        }
        super::gui::the_owner_is_written(window, handle, parent);
        Ok(())
    }
    fn v1_gui_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let colour = super::gui::the_colour_of_the_v1(color)?;
        super::gui::the_background_is_written(window, colour);
        Ok(())
    }
    fn v1_gui_control_color(&mut self, window: &str, color: &str) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let colour = super::gui::the_colour_of_the_v1(color)?;
        super::gui::the_control_color_is_written(window, colour);
        Ok(())
    }
    fn v1_gui_margin(&mut self, window: &str, x: i64, y: i64) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        super::gui::the_margin_is_written(window, x, y);
        Ok(())
    }
    fn v1_gui_font(&mut self, window: &str, options: &str, name: &str) -> Result<(), String> {
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        match super::gui::the_font_of_the_v1_from(window.font.as_ref(), options, name) {
            Some(font) => super::gui::the_font_is_written(window, font),
            None => super::gui::the_font_is_reset(window),
        }
        Ok(())
    }
    fn v1_gui_control_font(&mut self, window: &str, number: u64) -> Result<(), String> {
        let Some(window) = self.state.guis.get(window) else {
            return Err(format!("there is no window named {window}"));
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_font_of_the_control_is_written(window, control);
        Ok(())
    }
    fn v1_gui_menu_bar(
        &mut self,
        window: &str,
        name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        let bar = self.the_menu_bar_is_made(json, menu)?;
        let Some(window) = self.state.guis.get_mut(window) else {
            return Err(format!("there is no window named {window}"));
        };
        super::gui::the_menu_bar_is_written(window, name, json, bar)
    }
    fn v1_gui_menu_bar_is_updated(
        &mut self,
        name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        self.update_v1_gui_menu_bar_with_redraw(name, json, menu, true)
    }
    fn v1_gui_uses_menu_bar(&self, name: &str) -> bool {
        self.state
            .guis
            .values()
            .any(|window| window.menu_name.eq_ignore_ascii_case(name))
    }
    fn v1_gui_menu_bar_needs_json(&self, machine: Option<u64>) -> bool {
        machine.is_none()
    }
    fn v1_gui_submenu_bar_is_updated(
        &mut self,
        name: &str,
        json: &str,
        menu: u64,
    ) -> Result<(), String> {
        self.update_v1_gui_menu_bar_with_redraw(name, json, menu, false)
    }
    fn v1_gui_accept_files(&mut self, window: &str, on: bool) {
        if let Some(window) = self.state.guis.get(window) {
            unsafe {
                super::dyn_api::drag_accept_files(window.handle, i32::from(on));
            }
        }
    }
    fn v1_lv_add(&mut self, number: u64, options: &str, cells: &[String]) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        super::listview::add(control, options, cells)
    }
    fn v1_lv_insert(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        super::listview::insert(control, row, options, cells)
    }
    fn v1_lv_insertcol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: &str,
    ) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::insert_col(control, col, options, Some(title)))
    }
    fn v1_lv_deletecol(&mut self, number: u64, col: i64) -> Result<bool, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::delete_col(control, col))
    }
    fn v1_sb_set_text(
        &mut self,
        window: &str,
        number: u64,
        text: &str,
        part: i64,
        style: i64,
    ) -> Result<bool, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Ok(false);
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Ok(false);
        };
        Ok(super::gui::the_status_bar_text_is_written(
            control, text, part, style,
        ))
    }
    fn v1_sb_set_parts(
        &mut self,
        window: &str,
        number: u64,
        widths: &[i32],
    ) -> Result<i64, String> {
        let Some(window) = self.state.guis.get(window) else {
            return Ok(0);
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Ok(0);
        };
        Ok(super::gui::the_status_bar_parts_are_written(
            control, widths,
        ))
    }
    fn v1_lv_delete(&mut self, number: u64, row: i64) -> Result<bool, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::delete(control, row))
    }
    fn v1_lv_modify(
        &mut self,
        number: u64,
        row: i64,
        options: &str,
        cells: &[String],
    ) -> Result<bool, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::modify(control, row, options, cells))
    }
    fn v1_lv_modifycol(
        &mut self,
        number: u64,
        col: i64,
        options: &str,
        title: Option<&str>,
    ) -> Result<bool, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::modify_col(control, col, options, title))
    }
    fn v1_lv_setimagelist(&mut self, number: u64, list: i64, large: bool) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::listview::set_image_list(control, list, large))
    }
    fn v1_il_create(&mut self, initial: i32, grow: i32, large: bool) -> Result<i64, String> {
        Ok(super::imagelist::create(initial, grow, large))
    }
    fn v1_il_add(&mut self, list: i64, source: &str, icon_number: i64) -> Result<i64, String> {
        Ok(super::imagelist::add(list, source, icon_number))
    }
    fn v1_il_destroy(&mut self, list: i64) -> Result<bool, String> {
        Ok(super::imagelist::destroy(list))
    }
    fn v1_tv_add(
        &mut self,
        number: u64,
        text: &str,
        parent: i64,
        options: &str,
    ) -> Result<i64, String> {
        let control = self.the_v1_control(number)?;
        super::treeview::add(control, text, parent, options)
    }
    fn v1_tv_delete(&mut self, number: u64, item: i64) -> Result<bool, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::delete(control, item))
    }
    fn v1_tv_modify(
        &mut self,
        number: u64,
        item: i64,
        options: &str,
        text: Option<&str>,
    ) -> Result<bool, String> {
        let control = self.the_v1_control(number)?;
        Ok(super::treeview::modify(control, item, options, text))
    }
    fn gui_flag(&mut self, number: u64, name: &str, setting: Option<bool>) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_flag_of_a_control(control, name, setting)
    }
    fn gui_second_value(&mut self, number: u64, _setting: Option<&str>) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        Ok(super::gui::the_second_value_of_a_control(control)?.to_string())
    }
    fn gui_menu_bar(&mut self, json: &str) -> Result<(), String> {
        // The bar is made out of the items of the v1 and attached to the
        // window of the script. The callbacks of the items go to the
        // table the procedure of the window reads.
        let bar = super::menu::TheMenuBar::of_the_items(json)?;
        let Some(gui) = self.the_v2_window() else {
            return Err("there is no window of the script to attach the menu bar to".to_string());
        };
        let answer = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SetMenu(gui.handle, bar.handle)
        };
        if answer == 0 {
            return Err("the machine did not attach the menu bar to the window.".to_string());
        }
        super::gui::the_bar_callbacks_are_set(gui.handle as isize, bar.items.clone());
        self.state.menu_bar = Some(bar);
        Ok(())
    }
    fn menu_create(&mut self) -> Result<u64, String> {
        // The numbers of the items of the menus are unique in the whole of
        // the script, and the machine keeps them under 65536: the number
        // of an item is the number of the command of the click on it.
        let menu = super::menu::TheMenu::new()?;
        if let Some(place) = self.state.menus.iter().position(|existing| existing.released) {
            self.state.menus[place] = menu;
            return Ok((place + 1) as u64);
        }
        self.state.menus.push(menu);
        Ok(self.state.menus.len() as u64)
    }
    fn menu_add(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        let id = self.state.the_number_of_a_menu_item();
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.add(id, name, callback)
    }
    fn menu_update(&mut self, menu: u64, name: &str, callback: &str) -> Result<(), String> {
        let place = (menu.max(1) - 1) as usize;
        let Some(m) = self.state.menus.get(place) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        // The item that is there keeps its number, and the item that is
        // not takes a new one. A separator has an empty name and is always
        // appended with a fresh non-zero ID.
        if !name.is_empty() && m.has_item(name) {
            let Some(m) = self.state.menus.get_mut(place) else {
                return Err(format!("there is no menu with the number {menu}"));
            };
            return m.update(0, name, callback);
        }
        let id = self.state.the_number_of_a_menu_item();
        let Some(m) = self.state.menus.get_mut(place) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.add(id, name, callback)
    }
    fn menu_delete_all(&mut self, menu: u64) -> Result<(), String> {
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        let (free, had_submenu) = m.delete_all()?;
        self.state.the_menu_items_are_free(free);
        // The menus that the items opened are dead: the machine takes
        // them away with the items. They are made again only if any existed.
        if had_submenu {
            self.the_dead_menus_are_made_again();
        }
        Ok(())
    }
    fn menu_insert(
        &mut self,
        menu: u64,
        name: &str,
        callback: &str,
        above: &str,
    ) -> Result<(), String> {
        let id = self.state.the_number_of_a_menu_item();
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.insert(id, name, callback, above)
    }
    fn menu_set_submenu(
        &mut self,
        menu: u64,
        item: &str,
        submenu: u64,
    ) -> Result<(), String> {
        let Some(child) = self.state.menus.get((submenu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {submenu}"));
        };
        // The item opens the popup of the menu: the machine draws a
        // popup menu as a dropdown, and a window menu as a thin bar.
        let handle = child.handle;
        let place = (submenu.max(1) - 1) as usize;
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.set_submenu(item, place, handle)
    }
    fn menu_set_icon(
        &mut self,
        menu: u64,
        item: &str,
        icon: &str,
        number: i64,
    ) -> Result<(), String> {
        // The v1: "If FileName is omitted, any custom icon already
        // associated with the menu item will be removed" (the CHM of the
        // v1.1.37.02, `Menu.htm`). The name of the file is empty: the
        // image goes away from the item.
        //
        // Measured on the binary of the v1.1.37.02: the
        // `Menu, MyMenu, Icon, Item` of a menu whose item carries an icon
        // takes the icon away from it.
        let bitmap = if icon.trim().is_empty() {
            std::ptr::null_mut()
        } else {
            super::pictures::the_bitmap_of_the_icon_of_a_file(icon, number)
                .ok_or_else(|| format!("the file has no icon: {icon}"))?
        };
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.set_icon(item, bitmap)
    }
    fn menu_delete(&mut self, menu: u64, name: &str) -> Result<(), String> {
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        let (free, had_submenu) = m.delete(name)?;
        self.state.the_menu_items_are_free(free);
        // The menu that the item opened is dead: the machine takes it
        // away with the item. It is made again only if one was attached.
        if had_submenu {
            self.the_dead_menus_are_made_again();
        }
        Ok(())
    }
    fn menu_delete_the_menu(&mut self, menu: u64) -> Result<(), String> {
        // The v1: "As a precaution, don't allow a menu to be destroyed if
        // a window is using it as its menu bar. That might have bad
        // side-effects on some OSes, especially older ones" (the source
        // of the v1, `script_menu.cpp:1340-1345` of v1.1.37.02).
        //
        // Measured on the binary of the v1.1.37.02: the
        // `Menu, MyBar, Delete` of a bar that a window of the script
        // uses leaves the bar alone, and the menu that it opens alive.
        let place = (menu.max(1) - 1) as usize;
        let Some(held) = self.state.menus.get(place) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        let handle = held.handle;
        let used = self
            .state
            .guis
            .values()
            .any(|window| window.menu.as_ref().map(|bar| bar.handle) == Some(handle));
        if used {
            return Err("a window of the script is using the menu as its menu bar.".to_string());
        }
        let Some(m) = self.state.menus.get_mut(place) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        // The menu of the machine goes away, and the numbers of its items
        // go back to the machine: the numbers of the items are unique and
        // they stay under 65536.
        //
        // The menus that the items opened stay: they belong to the
        // script, and the v1 leaves them alone.
        //
        // Measured on the binary of the v1.1.37.02: the
        // `Menu, MyBar, Delete` of a bar that opens the menu `MyMenu`
        // leaves `MyMenu` alive, with its items.
        let free = m.destroy();
        self.state.the_menu_items_are_free(free);
        // The menus that the items opened are dead: the machine takes
        // them away with the menu. They are made again.
        self.the_dead_menus_are_made_again();
        Ok(())
    }
    fn menu_release(&mut self, menu: u64) -> Result<(), String> {
        let place = (menu.max(1) - 1) as usize;
        let Some(held) = self.state.menus.get(place) else {
            return Ok(());
        };
        if held.released {
            return Ok(());
        }
        let handle = held.handle;
        let used = !handle.is_null()
            && self
                .state
                .guis
                .values()
                .any(|window| window.menu.as_ref().map(|bar| bar.handle) == Some(handle));
        if used {
            return Err("a window of the script is using the menu as its menu bar.".to_string());
        }
        let Some(m) = self.state.menus.get_mut(place) else {
            return Ok(());
        };
        let free = m.destroy();
        m.released = true;
        self.state.the_menu_items_are_free(free);
        Ok(())
    }
    fn menu_rename(&mut self, menu: u64, name: &str, new: &str) -> Result<(), String> {
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.rename(name, new)
    }
    fn menu_enable(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.enable(name, on)
    }
    fn menu_check(&mut self, menu: u64, name: &str, on: bool) -> Result<(), String> {
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.check(name, on)
    }
    fn menu_set_default(&mut self, menu: u64, name: &str) -> Result<(), String> {
        let Some(m) = self.state.menus.get_mut((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        m.set_default(name)
    }
    fn the_menu_of_the_tray_of_the_script(&mut self, menu: u64) -> Result<(), String> {
        let place = (menu.max(1) - 1) as usize;
        let Some(m) = self.state.menus.get(place) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        super::hotkeys::the_menu_of_the_tray_is(&self.state.hotkeys, m.handle as usize)
    }
    fn launch_window_spy(&mut self) -> Result<(), String> {
        super::hotkeys::launch_window_spy();
        Ok(())
    }
    fn prepare_menu_show(
        &mut self,
        menu: u64,
        position: Option<(i32, i32)>,
    ) -> Option<Result<Box<dyn FnOnce() -> Result<Option<usize>, String>>, String>> {
        let (x, y) = match position {
            Some(pos) => pos,
            None => match super::pointer::the_place_of_the_pointer() {
                Ok((x, y)) => (x as i32, y as i32),
                Err(e) => return Some(Err(e)),
            },
        };
        let place = (menu.max(1) - 1) as usize;
        let Some(m) = self.state.menus.get(place) else {
            return Some(Err(format!("there is no menu with the number {menu}")));
        };
        let popup = m.handle as usize;
        if let Err(e) = self.the_window_of_the_script() {
            return Some(Err(e));
        }
        let hotkeys = self.state.hotkeys.clone();
        Some(Ok(Box::new(move || {
            super::hotkeys::the_menu_is_shown(&hotkeys, popup, x, y)
        })))
    }
    fn resolve_menu_chosen(&mut self, menu: u64, chosen: usize) -> Option<String> {
        let place = (menu.max(1) - 1) as usize;
        self.the_callback_of_the_item(place, chosen, 0)
    }
    fn menu_show(&mut self, menu: u64) -> Result<Option<String>, String> {
        // The popup is shown at the pointer: the window of the script is
        // the owner of it, and the thread of the session is the one that
        // shows it.
        let (x, y) = super::pointer::the_place_of_the_pointer()?;
        self.the_menu_is_shown(menu, x as i32, y as i32)
    }
    fn menu_show_at(&mut self, menu: u64, x: i32, y: i32) -> Result<Option<String>, String> {
        // The v1: the menu of the script is shown over the window of the
        // script, and the message that the machine sends when the menu
        // opens carries the handle of the menu that was shown.
        self.the_menu_is_shown(menu, x, y)
    }
    fn menu_attach(&mut self, menu: u64) -> Result<(), String> {
        let Some(m) = self.state.menus.get((menu.max(1) - 1) as usize) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        let Some(gui) = self.the_v2_window() else {
            return Err("there is no window of the script to attach the menu to".to_string());
        };
        unsafe { m.attach(gui.handle) }
    }
    fn gui_option(&mut self, name: &str, on: bool) -> Result<(), String> {
        let lower = name.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("owner") {
            let suffix = &name[name.len() - rest.len()..];
            let key = self.state.window_of_the_v2.clone();
            return self.v1_gui_owner(&key, on.then_some(suffix), false);
        }
        if let Some(rest) = lower.strip_prefix("parent") {
            let suffix = &name[name.len() - rest.len()..];
            let key = self.state.window_of_the_v2.clone();
            return self.v1_gui_owner(&key, on.then_some(suffix), true);
        }
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        super::gui::the_option_is_applied(window, name, on)
    }
    fn gui_control_state(&mut self, classnn: &str, what: &str, on: bool) -> Result<(), String> {
        // The control is the one of the window of the script itself: the
        // ClassNN gives its number, and the flag (enabled/visible) is
        // written.
        let number = self.gui_number_named(classnn)?;
        self.gui_flag(number as u64, what, Some(on))?;
        Ok(())
    }
    fn gui_on_message(
        &mut self,
        _handle: u64,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        // The monitor belongs to the window of the machine, not to the
        // number the script holds for the window of the tree.
        super::gui::the_message_handler_is_set(window.handle as isize, message, callback, on)
    }
    fn gui_set_cue(&mut self, _handle: u64, control: &str, cue: &str) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        // The name is the one of the variable of the control or its
        // ClassNN: the registry of the window knows both, and the two
        // spellings are not case sensitive.
        let Some(found) = super::gui::the_control_named(window, control) else {
            return Err(format!("there is no control named {control}"));
        };
        super::gui::the_cue_is_written(found, cue)
    }
    fn gui_control_on_message(
        &mut self,
        control: &str,
        message: i64,
        callback: &str,
        on: bool,
    ) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        // The subclass goes on the window of the control, which the ClassNN
        // names, and not on the window of the script.
        let Some(found) = super::gui::the_control_named(window, control) else {
            return Err(format!("there is no control named {control}"));
        };
        super::gui::the_message_handler_is_set(found.handle as isize, message, callback, on)
    }
    fn watch_a_message(&mut self, number: i64) -> Result<(), String> {
        // The window of the script has to exist to receive the message:
        // it is made in the thread of the script, and the thread of the
        // machine has to run for the procedures of the windows of the
        // session to find the state of it.
        self.the_thread_of_the_hotkeys_starts()?;
        self.the_window_of_the_script()?;
        super::hotkeys::watch_a_message(&self.state.hotkeys, number)
    }

    /// The `#WindowClassMain` and the `#WindowClassGui` of the AHK_H: the
    /// class of the window of the script and of the windows of its GUIs.
    fn set_the_class_of_the_windows(
        &mut self,
        main: Option<&str>,
        gui: Option<&str>,
    ) -> Result<(), String> {
        if let Some(name) = main {
            super::hotkeys::name_the_class_of_the_script(Some(name));
        }
        if let Some(name) = gui {
            super::gui::name_the_class_of_the_gui(Some(name));
        }
        Ok(())
    }
    fn post_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<(), String> {
        let answer = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                window as windows_sys::Win32::Foundation::HWND,
                message as u32,
                wparam as usize,
                lparam as isize,
            )
        };
        if answer == 0 {
            return Err("Target window not found.".to_string());
        }
        Ok(())
    }
    fn send_a_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<i64, String> {
        let answer = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(
                window as windows_sys::Win32::Foundation::HWND,
                message as u32,
                wparam as usize,
                lparam as isize,
            )
        };
        Ok(answer as i64)
    }
    fn set_always_on_top(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        super::toplevel::the_window_is_made_always_on_top(window.id, on)
    }
    fn set_window_enabled(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        on: bool,
    ) -> Result<(), String> {
        super::toplevel::the_window_is_made_enabled(window.id, on)
    }
    fn move_window(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
    ) -> Result<(), String> {
        super::toplevel::the_window_is_moved(window.id, x, y, width, height)
    }
    fn activate_window(
        &mut self,
        window: &ahk::desktop::WindowInfo,
    ) -> Result<(), String> {
        super::toplevel::the_window_is_activated(window.id)
    }
    fn set_window_title(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        title: &str,
    ) -> Result<(), String> {
        super::toplevel::the_title_of_the_window_is_written(window.id, title)
    }
    fn set_window_alpha(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        alpha: i64,
    ) -> Result<(), String> {
        let handle = window.id as windows_sys::Win32::Foundation::HWND;
        unsafe { super::styles::the_alpha_is_written(handle, alpha) }
    }
    fn set_window_region(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        region: &ahk::desktop::WindowRegion,
    ) -> Result<(), String> {
        super::toplevel::the_region_is_given(window.id, region)
    }
    fn set_window_state(
        &mut self,
        window: &ahk::desktop::WindowInfo,
        state: &str,
    ) -> Result<bool, String> {
        super::toplevel::the_state_of_the_window_is_set(window.id, state)?;
        Ok(true)
    }
    fn minimize_all_windows(&mut self, undo: bool) -> Result<(), String> {
        super::toplevel::the_windows_are_all_minimized(undo)
    }
    fn window_menu_select(&mut self, window_hwnd: u64, items: &[String]) -> Result<(), String> {
        super::toplevel::the_menu_item_is_selected(window_hwnd, items)
    }
    fn gui_visibility(&mut self, classnn: &str, on: bool) -> Result<(), String> {
        let number = self.gui_number_named(classnn)?;
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number as u64) else {
            return Err(format!("there is no control named {classnn}"));
        };
        unsafe {
            ShowWindow(control.handle, if on { SW_SHOWNA } else { SW_HIDE });
        }
        Ok(())
    }
    fn control_set_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ControlEdit, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Ok(ControlEdit::NoSuchWindow);
        };
        Ok(super::controls::control_set_text(window, control, text))
    }
    fn control_click(&mut self, control: &str, title: &str) -> Result<ControlEdit, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Ok(ControlEdit::NoSuchWindow);
        };
        Ok(super::controls::control_click(window, control))
    }
    fn control_focus(&mut self, control: &str, title: &str) -> Result<ControlEdit, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Ok(ControlEdit::NoSuchWindow);
        };
        Ok(super::controls::control_focus(window, control))
    }
    fn control_send_text(
        &mut self,
        control: &str,
        title: &str,
        text: &str,
    ) -> Result<ControlEdit, String> {
        let Some(window) = self.the_window_of(control, title)? else {
            return Ok(ControlEdit::NoSuchWindow);
        };
        Ok(super::controls::control_send_text(window, control, text))
    }
    fn control_command_hwnd(
        &mut self,
        control_hwnd: u64,
        sub_command: &str,
        value: &str,
    ) -> Result<(), String> {
        super::controls::control_command_hwnd(
            control_hwnd as windows_sys::Win32::Foundation::HWND,
            sub_command,
            value,
        )
    }
    fn control_move_hwnd(
        &mut self,
        window_hwnd: u64,
        control_hwnd: u64,
        x: Option<i64>,
        y: Option<i64>,
        w: Option<i64>,
        h: Option<i64>,
    ) -> Result<(), String> {
        super::controls::control_move_hwnd(
            window_hwnd as windows_sys::Win32::Foundation::HWND,
            control_hwnd as windows_sys::Win32::Foundation::HWND,
            x,
            y,
            w,
            h,
        )
    }
    fn control_click_pos(
        &mut self,
        window_hwnd: u64,
        x: i64,
        y: i64,
        button: &str,
        count: u32,
    ) -> Result<(), String> {
        super::controls::control_click_pos(
            window_hwnd as windows_sys::Win32::Foundation::HWND,
            x,
            y,
            button,
            count,
        )
    }
    fn control_send_text_hwnd(&mut self, control_hwnd: u64, text: &str) -> Result<(), String> {
        super::controls::control_send_text_hwnd(
            control_hwnd as windows_sys::Win32::Foundation::HWND,
            text,
        )
    }
    fn control_post_key_hwnd(
        &mut self,
        control_hwnd: u64,
        vk: u16,
        down: bool,
        up: bool,
    ) -> Result<(), String> {
        super::controls::control_post_key_hwnd(
            control_hwnd as windows_sys::Win32::Foundation::HWND,
            vk,
            down,
            up,
        )
    }
}

/// The files of the machine.
impl Files for WindowsDesktop {
    super::files::the_files_of_the_desktop!();
}
/// The clipboard of the machine.
impl Clipboard for WindowsDesktop {
    fn clipboard_read(&mut self) -> Result<String, String> {
        super::clipboard::clipboard_read()
    }

    fn clipboard_write(&mut self, text: &str) -> Result<String, String> {
        super::clipboard::clipboard_write(text)
    }

    fn clipboard_read_all(&mut self) -> Result<Vec<u8>, String> {
        super::clipboard::clipboard_read_all()
    }

    fn clipboard_write_all(&mut self, data: &[u8]) -> Result<(), String> {
        super::clipboard::clipboard_write_all(data)
    }

    fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
        super::clipboard::read_the_memory(address, size)
    }
}
impl Timers for WindowsDesktop {
    fn the_menu_is_visible(&mut self) -> bool {
        super::gui::the_menu_is_visible()
    }
}
/// The hotkeys of the script.
///
/// The window that owns them is the one of a thread of the machine: the
/// thread pumps the messages of the session, and the hotkeys that fire
/// arrive in the window of it.
impl Hotkeys for WindowsDesktop {
    fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
        self.the_thread_of_the_hotkeys_starts()?;
        super::hotkeys::register(&self.state.hotkeys, name)
    }

    fn register_hotkey_ex(&mut self, name: &str, force_hook: bool) -> Result<String, String> {
        self.the_thread_of_the_hotkeys_starts()?;
        super::hotkeys::register_ex(&self.state.hotkeys, name, force_hook)
    }

    fn pending_hotif_check(&mut self) -> Option<Vec<String>> {
        super::hotkeys::take_pending_hotif(&self.state.hotkeys)
    }

    fn complete_hotif_check(&mut self, decision: Option<(String, bool)>) {
        super::hotkeys::complete_hotif(&self.state.hotkeys, decision)
    }

    fn install_keybd_hook(&mut self, install: bool, force: bool) -> Result<(), String> {
        self.the_thread_of_the_hotkeys_starts()?;
        super::inputhook::install_explicit_hook(&self.state.hotkeys, true, install, force)
    }

    fn install_mouse_hook(&mut self, install: bool, force: bool) -> Result<(), String> {
        self.the_thread_of_the_hotkeys_starts()?;
        super::inputhook::install_explicit_hook(&self.state.hotkeys, false, install, force)
    }

    fn prior_key(&self) -> Option<String> {
        super::inputhook::prior_key_name()
    }

    fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
        super::hotkeys::unregister(&self.state.hotkeys, name)
    }

    fn hotkeys(&mut self) -> Result<Vec<String>, String> {
        super::hotkeys::the_hotkeys(&self.state.hotkeys)
    }

    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        super::hotkeys::the_fired(&self.state.hotkeys)
    }

    fn the_hook_takes_the_key_of_a_hotstring(&mut self) -> bool {
        // Measured on the binary of v2.0.33 (`scripts/hook-probes/hs-send.ahk`,
        // read by `mark-of-the-send.py`): the key of the space that fires
        // the `::btw::` is taken, and the backspaces of the script are three.
        true
    }

    /// The run waits for an event of the machine.
    ///
    /// The wait is the one of the keyboard: the thread that watches the
    /// keys tells when one was pressed, and the run does not ask at
    /// every instant.
    fn wait_for_event(&mut self, timeout: u64) -> Result<bool, String> {
        super::hotkeys::an_event_is_waited(&self.state.hotkeys, timeout)
    }
}
/// The native calls of the machine.
///
/// The loader of the libraries and the trampoline of the call are the
/// ones of the crate: they are the work of the machine, and not of the
/// desktop of it.
impl Native for WindowsDesktop {
    fn prepare_native_call(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Option<Result<Box<dyn FnOnce(&mut ahk::dll::NativeCall) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure>>, ahk::dll::NativeFailure>> {
        Some(crate::native::prepare_call(&mut self.state.libraries, call))
    }

    fn prepare_native_call_at(
        &mut self,
        address: u64,
        _call: &mut ahk::dll::NativeCall,
    ) -> Option<Result<Box<dyn FnOnce(&mut ahk::dll::NativeCall) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure>>, ahk::dll::NativeFailure>> {
        Some(Ok(Box::new(move |call| crate::native::call_at(address, call))))
    }

    fn call_native(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        crate::native::call(&mut self.state.libraries, call)
    }

    fn call_native_at(
        &mut self,
        address: u64,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        crate::native::call_at(address, call)
    }

    fn load_library(&mut self, name: &str) -> Result<(), String> {
        self.state
            .libraries
            .preload(name)
            .map_err(|failure| failure.reason)
    }

    /// The machine is asked for the function of the library among the
    /// modules that are in the process, and the library is not loaded: the
    /// `DynaCall` of the AHK_H refuses the object when the machine does not
    /// find the function there.
    fn the_function_of_a_library_is_found(
        &mut self,
        library: &str,
        function: &str,
    ) -> Result<bool, String> {
        Ok(crate::native::the_function_of_a_library_is_in_the_process(
            library, function,
        ))
    }

    fn create_callback(
        &mut self,
        func: &ahk::runtime::Value,
        param_count: usize,
    ) -> Result<u64, String> {
        let address = ahk::callback::register_value(func.clone(), param_count);
        if address == 0 {
            return Err("the callback pool is full.".to_string());
        }
        Ok(address as u64)
    }

    fn free_callback(&mut self, address: u64) {
        ahk::callback::free(address as usize);
    }

    /// The bytes of the memory of the machine at an address: the `StrGet`
    /// of the v1 reads the memory that a call of the machine filled.
    fn the_bytes_of_the_memory(&mut self, address: u64, length: usize) -> Option<Vec<u8>> {
        crate::native::memory::read(address, length)
    }

    /// Write bytes into the memory of the machine at an address: the
    /// `StrPut` of the v1 writes in the memory that a call of the machine
    /// allocated.
    fn the_memory_is_written(&mut self, address: u64, bytes: &[u8]) -> bool {
        crate::native::memory::write(address, bytes)
    }

    /// The machine code of the AHK_H is placed where the machine can run
    /// it, and the block stays with the state of the desktop.
    fn the_code_is_placed(&mut self, bytes: &[u8]) -> Result<u64, String> {
        self.state.the_code_is_placed(bytes)
    }
}

/// The COM of the machine.
///
/// The COM is a thing of Windows, and this desktop is the Windows of the
/// machine: the classes are the ones of the registry of the machine, and
/// the objects are the ones that the machine makes.
impl Com for WindowsDesktop {
    fn com_object_of_the_class(
        &mut self,
        class: &str,
        interface: Option<&str>,
    ) -> Result<ComObject, String> {
        let object = super::com::the_object_of_the_class(class, interface)?;
        Ok(self.the_com_is_kept(object))
    }

    fn com_object_of_the_running(&mut self, class: &str) -> Result<ComObject, String> {
        let object = super::com::the_object_of_the_running(class)?;
        Ok(self.the_com_is_kept(object))
    }

    fn com_object_of_the_dll(
        &mut self,
        module: u64,
        class: &str,
        interface: Option<&str>,
    ) -> Result<ComObject, String> {
        let object = super::com::the_object_of_the_dll(module, class, interface)?;
        Ok(self.the_com_is_kept(object))
    }

    fn com_object_of_the_name(&mut self, name: &str) -> Result<ComObject, String> {
        let object = super::com::the_object_of_the_name(name)?;
        Ok(self.the_com_is_kept(object))
    }

    fn com_object_is_queried(
        &mut self,
        object: &ComObject,
        interface: &str,
    ) -> Result<ComObject, String> {
        let found = super::com::the_object_is_queried(
            &super::com::TheCom::of_the_pointer(object.pointer, object.kind),
            interface,
        )?;
        Ok(self.the_com_is_kept(found))
    }

    fn com_type_of_the_object(&mut self, object: &ComObject, what: &str) -> Result<String, String> {
        super::com::the_type_of_the_object(
            &super::com::TheCom::of_the_pointer(object.pointer, object.kind),
            what,
        )
    }

    fn com_value_is_made(&mut self, kind: i64, value: ComValue) -> Result<ComObject, String> {
        let made = super::com::the_value_is_made(kind, value)?;
        if kind == 8 && made.the_pointer() != 0 {
            self.state.bstrs.push(made.the_pointer() as *const u16);
        }
        Ok(ComObject {
            pointer: made.the_pointer(),
            kind: made.the_kind(),
        })
    }

    fn com_pointer_is_counted(&mut self, pointer: u64) -> Result<u64, String> {
        super::com::the_pointer_is_counted(pointer)
    }

    fn com_pointer_is_released(&mut self, pointer: u64) -> Result<u64, String> {
        super::com::the_pointer_is_released(pointer)
    }

    fn com_default_is_written(
        &mut self,
        object: &ComObject,
        value: ComValue,
    ) -> Result<(), String> {
        super::com::the_default_is_written(
            &super::com::TheCom::of_the_pointer(object.pointer, object.kind),
            value,
        )
    }

    fn com_method_is_called(
        &mut self,
        object: &ComObject,
        index: usize,
        arguments: &mut [ahk::dll::NativeArg],
        returns: ahk::dll::NativeType,
        failure_is_an_error: bool,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        super::com::the_method_is_called(
            &super::com::TheCom::of_the_pointer(object.pointer, object.kind),
            index,
            arguments,
            returns,
            failure_is_an_error,
        )
    }

    fn com_object_is_connected(&mut self, object: &ComObject, prefix: &str) -> Result<(), String> {
        let events = self.state.events.clone();
        super::com::the_object_is_connected(
            &super::com::TheCom::of_the_pointer(object.pointer, object.kind),
            prefix,
            events,
        )
    }

    fn prepare_com_events_pump(&mut self, wait_ms: u64) -> Option<Box<dyn FnOnce()>> {
        Some(Box::new(move || super::com::the_messages_are_pumped(wait_ms)))
    }

    fn drain_com_events(&mut self) -> Vec<ahk::desktop::ComEvent> {
        let mut taken = Vec::new();
        if let Ok(mut events) = self.state.events.lock() {
            taken = events.drain(..).collect();
        }
        taken
            .into_iter()
            .map(|event| ahk::desktop::ComEvent {
                name: event.name,
                object: event.object,
                kind: event.kind,
                arguments: event.arguments,
            })
            .collect()
    }

    fn com_events_are_taken(&mut self, wait_ms: u64) -> Vec<ahk::desktop::ComEvent> {
        // The machine calls the script by the queue of the thread of the
        // apartment, and the queue only moves when the thread looks at
        // it.
        super::com::the_messages_are_pumped(wait_ms);
        let mut taken = Vec::new();
        if let Ok(mut events) = self.state.events.lock() {
            taken = events.drain(..).collect();
        }
        taken
            .into_iter()
            .map(|event| ahk::desktop::ComEvent {
                name: event.name,
                object: event.object,
                kind: event.kind,
                arguments: event.arguments,
            })
            .collect()
    }

    fn com_enum_items(
        &mut self,
        object: &ComObject,
    ) -> Result<Option<Vec<(ahk::desktop::ComAnswer, i64)>>, String> {
        let Some(items) = super::com::the_items_of_the_enum(
            &super::com::TheCom::of_the_pointer(object.pointer, object.kind),
        )?
        else {
            return Ok(None);
        };
        for (answer, _) in &items {
            the_com_answer_is_kept(&mut self.state, answer);
        }
        Ok(Some(items))
    }

    fn com_member(
        &mut self,
        object: &ComObject,
        what: ahk::desktop::MemberWhat,
        name: &str,
        arguments: &[ComValue],
    ) -> Result<ahk::desktop::ComAnswer, String> {
        let answer = super::com::the_member_of_the_object(
            &super::com::TheCom::of_the_pointer(object.pointer, object.kind),
            what,
            name,
            arguments,
        )?;
        // An object that the machine gave stays in the desktop, and the
        // desktop gives it back when the program ends.
        the_com_answer_is_kept(&mut self.state, &answer);
        Ok(answer)
    }
}

fn the_com_answer_is_kept(state: &mut super::state::TheState, answer: &ahk::desktop::ComAnswer) {
    match answer {
        ahk::desktop::ComAnswer::Object { pointer, .. } if *pointer != 0 => {
            state.com.push(*pointer as *mut core::ffi::c_void);
        }
        ahk::desktop::ComAnswer::Array { items, .. } => {
            for item in items {
                the_com_answer_is_kept(state, item);
            }
        }
        _ => {}
    }
}

impl WindowsDesktop {
    /// The control of the script by its number, for the `LV_*` and the
    /// `TV_*` of the v1.
    ///
    /// The v1 numbers the controls of each of its windows from one, and
    /// the window that the list view and the tree view are in is the one
    /// that the last `Gui, Name: ListView` named.
    fn the_v1_control(&self, number: u64) -> Result<&super::gui::TheControl, String> {
        let Some(window) = self.state.guis.get(&self.state.window_of_the_lists) else {
            return Err("there is no window of the script".to_string());
        };
        super::gui::the_control(window, number)
            .ok_or_else(|| format!("there is no control with the number {number}"))
    }

    fn update_v1_gui_menu_bar_with_redraw(
        &mut self,
        name: &str,
        json: &str,
        menu: u64,
        redraw: bool,
    ) -> Result<(), String> {
        let names: Vec<String> = self
            .state
            .guis
            .iter()
            .filter(|(_, window)| window.menu_name.eq_ignore_ascii_case(name))
            .map(|(name, _)| name.clone())
            .collect();
        for window in names {
            let bar = self.the_menu_bar_is_made(json, menu)?;
            let Some(window) = self.state.guis.get_mut(&window) else {
                continue;
            };
            super::gui::the_menu_bar_is_written_ex(window, name, json, bar, redraw)?;
        }
        Ok(())
    }

    /// The bar of the menu of a window of the v1 is made.
    ///
    /// The bar is the menu of the machine when the machine has one: the
    /// items of the bar are the items of that menu, and the dropdowns of
    /// the bar are the menus that the script made.
    ///
    /// The bar that is made of the JSON of the script is the bar of a
    /// machine that cannot make a menu: its items open menus that it
    /// made itself, and the script does not know them.
    fn the_menu_bar_is_made(
        &mut self,
        json: &str,
        menu: u64,
    ) -> Result<super::menu::TheMenuBar, String> {
        if menu == 0 {
            return super::menu::TheMenuBar::of_the_items(json);
        }
        let place = (menu.max(1) - 1) as usize;
        if place >= self.state.menus.len() {
            return super::menu::TheMenuBar::of_the_items(json);
        }
        // The menu of the script is the bar of the window: the bar of a
        // window has to be a window menu, and the machine refuses a
        // popup menu as the bar of a window.
        //
        // The v1: "menu->Create(MENU_TYPE_BAR); SetMenu(gui.mHwnd, menu
        // ? menu->mMenu : NULL)" (`script_gui.cpp:458-461` of
        // v1.1.37.02). The menu of the script is turned into a window
        // menu in place, and the window keeps the handle of it: the
        // window that takes another bar does not destroy the menus of
        // the script.
        self.the_menu_becomes_a_bar(place);
        // The callbacks of every item of the bar and of the menus that it
        // opens: the click on an item of a dropdown is a command with
        // the number of the item, and the procedure of the window looks
        // the number up in the table of the callbacks.
        let mut items = Vec::new();
        self.the_callbacks_are_collected(place, &mut items, 0);
        let held = &self.state.menus[place];
        Ok(super::menu::TheMenuBar::of_the_menu(held, items))
    }

    /// The menu of the script becomes the bar of a window.
    ///
    /// The bar of a window has to be a window menu, and the machine
    /// refuses a popup menu as the bar of a window. The v1 turns the menu
    /// of the script into a window menu when the script attaches it to a
    /// window, and it keeps the handle of the menu in the window.
    ///
    /// The machine takes the menus that the popup opens with it: "This
    /// seems to indicate that submenus are destroyed whenever a parent
    /// menu is destroyed" (the source of the v1, `script_menu.cpp:1329`
    /// of v1.1.37.02). The menus that the popup opened are made again,
    /// and the items of the bar open them.
    fn the_menu_becomes_a_bar(&mut self, place: usize) {
        // The menu is a window menu from now on.
        self.state.menus[place].becomes_a_bar();
        // The menus that are dead are made again FIRST: they are the menus
        // that the machine took away with the items of the menu that is
        // gone, and the bar is written with the handles that its items
        // have NOW -- a bar that opens a menu that is dead opens nothing.
        self.the_dead_menus_are_made_again();
        // The menu of the machine is made again as a window menu: the
        // items go with `RemoveMenu`, and the menus that they open keep
        // their handle.
        //
        // Measured on the binary of AutoHotkey v1.1.37.02: the handle of
        // the menu that the bar opens does not change when the bar is
        // attached to the window, and the script holds that handle: the
        // map of the dropdowns of the script is keyed by it,
        // and the dropdown is built when it opens.
        self.the_menu_is_made_again(place);
    }

    /// The callbacks of the items of a menu and of the menus that it opens.
    ///
    /// The v1: the item of a dropdown of the bar runs the label of it, the
    /// way the item of the bar itself does.
    ///
    /// Measured on the binary of the v1.1.37.02: the click
    /// on an item of a dropdown of the bar of a script of the v1 runs
    /// its label.
    fn the_callbacks_are_collected(
        &self,
        menu: usize,
        out: &mut Vec<(usize, String)>,
        depth: usize,
    ) {
        // The menus of the script may open one another, and the search
        // does not go on for ever.
        if depth > 16 {
            return;
        }
        let Some(held) = self.state.menus.get(menu) else {
            return;
        };
        for (idx, item) in held.items.iter().enumerate() {
            if !item.callback.is_empty() {
                out.push((
                    item.id,
                    format!("{}\x1f{}\x1f{}\x1f{}", item.callback, item.name, idx + 1, menu + 1),
                ));
            }
            if let Some(child) = item.submenu {
                self.the_callbacks_are_collected(child, out, depth + 1);
            }
        }
    }

    /// The menu of the machine is shown at a place, and the callback of
    /// the item that was chosen is the answer.
    ///
    /// The item that was chosen may be an item of a menu that the menu
    /// opens: the number of the item is the number of the item of the
    /// menu of the machine, and the menus of the machine share the
    /// numbers of their items.
    ///
    /// The tracking of the menu happens in the thread of the script: the
    /// window of the script belongs to that thread, and the
    /// `TrackPopupMenu` of the machine belongs to the thread that owns
    /// the window of the owner. A call from another thread fails at once,
    /// and the menu never appears.
    fn the_menu_is_shown(
        &mut self,
        menu: u64,
        x: i32,
        y: i32,
    ) -> Result<Option<String>, String> {
        let place = (menu.max(1) - 1) as usize;
        let Some(m) = self.state.menus.get(place) else {
            return Err(format!("there is no menu with the number {menu}"));
        };
        // The popup of the menu: the machine shows a menu as a popup only
        // when the menu is a popup menu, and the menus of the script are
        // window menus, because the bar of a window has to be one.
        let popup = m.handle as usize;
        // The window of the script has to exist: it is the window of the
        // owner of the menu, and the owner has to belong to the thread
        // that shows the menu.
        self.the_window_of_the_script()?;
        let chosen = super::hotkeys::the_menu_is_shown(&self.state.hotkeys, popup, x, y)?;
        let Some(chosen) = chosen else {
            return Ok(None);
        };
        Ok(self.the_callback_of_the_item(place, chosen, 0))
    }

    /// The callback of the item of the menu of the tray that the user
    /// chose.
    ///
    /// The numbers of the items of the machine are unique in the whole of
    /// the script, and the item that the user chose is in the menu of the
    /// tray of the script.
    fn the_callback_of_the_tray_item(&self, id: usize) -> Option<String> {
        for place in 0..self.state.menus.len() {
            if let Some(callback) = self.the_callback_of_the_item(place, id, 0) {
                return Some(callback);
            }
        }
        None
    }

    /// The callback of the item of a number, in the menu of the machine
    /// and in the menus that it opens.
    fn the_callback_of_the_item(
        &self,
        menu: usize,
        id: usize,
        depth: usize,
    ) -> Option<String> {
        if depth > 16 {
            return None;
        }
        let held = self.state.menus.get(menu)?;
        if let Some((idx, item)) = held.items.iter().enumerate().find(|(_, item)| item.id == id) {
            if item.callback.is_empty() {
                return None;
            }
            return Some(format!(
                "{}\x1f{}\x1f{}\x1f{}",
                item.callback,
                item.name,
                idx + 1,
                menu + 1
            ));
        }
        for item in held.items.iter() {
            let Some(child) = item.submenu else { continue };
            if let Some(found) = self.the_callback_of_the_item(child, id, depth + 1) {
                return Some(found);
            }
        }
        None
    }

    /// The object of the COM is kept for the machine, and the machine
    /// gets it back when the program ends.
    fn the_com_is_kept(&mut self, object: super::com::TheCom) -> ComObject {
        self.state.the_com_is_kept(&object);
        ComObject {
            pointer: object.the_pointer(),
            kind: object.the_kind(),
        }
    }
}

/// The sound of the machine.
impl Sound for WindowsDesktop {
    fn sound_play(&mut self, path: &str) -> Result<String, String> {
        super::sound::a_file_is_played(path)
    }

    fn sound_device_names(&mut self) -> Result<(String, String), String> {
        super::audio::the_names_of_the_devices()
    }

    fn sound_device_named(&mut self, device: &str) -> Result<Option<String>, String> {
        super::audio::the_name_of_the_device_of_the_name(device)
    }

    fn sound_volume(&mut self, device: &str, component: &str) -> Result<f64, String> {
        super::audio::the_volume_of_the_component(device, component)
    }

    fn sound_set_volume(
        &mut self,
        device: &str,
        component: &str,
        volume: f64,
    ) -> Result<(), String> {
        super::audio::the_volume_of_the_component_is_set(device, component, volume)
    }

    fn sound_muted(&mut self, device: &str, component: &str) -> Result<bool, String> {
        super::audio::the_mute_of_the_component(device, component)
    }

    fn sound_set_muted(
        &mut self,
        device: &str,
        component: &str,
        muted: bool,
    ) -> Result<(), String> {
        super::audio::the_mute_of_the_component_is_set(device, component, muted)
    }

    fn sound_interface_of_the_device(
        &mut self,
        device: &str,
        interface: &str,
    ) -> Result<u64, String> {
        super::audio::the_interface_of_the_device(device, interface)
    }

    fn sound_control(
        &mut self,
        component: &str,
        control: &str,
        device: &str,
    ) -> Result<ahk::desktop::SoundControl, ahk::desktop::SoundFailure> {
        super::audio::the_control_of_a_component(component, control, device)
    }

    fn sound_control_is_set(
        &mut self,
        component: &str,
        control: &str,
        value: f64,
        device: &str,
    ) -> Result<(), ahk::desktop::SoundFailure> {
        super::audio::the_control_of_a_component_is_set(component, control, value, device)
    }

    fn sound_beep(&mut self, frequency: f64, duration_ms: u64) -> Result<String, String> {
        super::sound::sound_beep(frequency, duration_ms)
    }
}
/// The dialogs of the machine.
///
/// The box of the text is a window of the machine; the pickers of the
/// files are the shell of the machine, and they are the COM of it.
impl Dialogs for WindowsDesktop {
    fn input_box(
        &mut self,
        prompt: &str,
        title: &str,
        options: &ahk::desktop::InputOptions,
        default: &str,
    ) -> Result<ahk::desktop::InputAnswer, String> {
        super::dialogs::input_box(prompt, title, options, default)
    }

    fn file_select(
        &mut self,
        options: &ahk::desktop::FileOptions,
        root: &str,
        title: &str,
        filter: &str,
    ) -> Result<ahk::desktop::FileAnswer, String> {
        super::dialogs::file_select(options, root, title, filter)
    }

    fn dir_select(&mut self, starting: &str, options: i64, prompt: &str) -> Result<String, String> {
        super::dialogs::dir_select(starting, options, prompt)
    }

    fn notify(&mut self, title: &str, text: &str) -> Result<(), String> {
        let window = self.the_window_of_the_tray()?;
        super::trash::notify(window, title, text)
    }

    fn msg_box(&mut self, text: &str, title: &str, options: i64) -> Result<String, String> {
        super::dialogs::msg_box(text, title, options)
    }

    fn prepare_msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Option<Box<dyn FnOnce() -> Result<String, String>>> {
        let text = text.to_string();
        let title = title.to_string();
        Some(Box::new(move || {
            super::dialogs::msg_box_with_the_timeout(&text, &title, options, timeout)
        }))
    }

    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        super::dialogs::msg_box_with_the_timeout(text, title, options, timeout)
    }
}
/// The network of the machine.
impl Network for WindowsDesktop {
    fn ip_addresses(&mut self) -> Result<Vec<String>, String> {
        super::network::ip_addresses()
    }

    fn send_mail(&mut self, message: &ahk::desktop::MailMessage) -> Result<(), String> {
        super::network::send_mail(message)
    }

    fn download(&mut self, url: &str, file: &str) -> Result<String, String> {
        super::network::download(url, file)
    }
}

/// The keyboard of the machine.
impl Keyboard for WindowsDesktop {
    fn type_keys(&mut self, text: &str) -> Result<String, String> {
        super::keyboard::type_keys(text)
    }

    fn type_text(&mut self, text: &str) -> Result<String, String> {
        super::keyboard::type_text(text)
    }

    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        super::keyboard::press_key(name, modifiers)
    }

    fn key_down(&mut self, name: &str) -> Result<String, String> {
        super::keyboard::key_down(name)
    }

    fn key_up(&mut self, name: &str) -> Result<String, String> {
        super::keyboard::key_up(name)
    }

    fn keyboard_layout_name(&mut self) -> Result<String, String> {
        super::keyboard::the_layout_of_the_keyboard()
    }

    fn joystick_state(&mut self, joystick: &ahk::keys::TheJoystick) -> Result<String, String> {
        super::keyboard::joystick_state(joystick)
    }

    fn key_in_layout(&mut self, vk: u32, name: &str, layout: &str) -> Result<(u32, u32), String> {
        super::keyboard::the_key_in_the_layout(vk, name, layout)
    }

    fn lock_light(&mut self, name: &str) -> Result<Option<bool>, String> {
        super::keyboard::the_light_of_a_lock(name)
    }

    fn set_lock(&mut self, lock: &str, on: bool) -> Result<(), String> {
        super::keyboard::set_lock_light(lock, on)?;
        Ok(())
    }

    fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
        super::keyboard::key_is_down(name)
    }

    fn key_is_down_physical(&mut self, name: &str) -> Result<bool, String> {
        super::keyboard::key_is_down_physical(name)
    }

    fn set_lock_always(&mut self, lock: &str, mode: Option<bool>) -> Result<(), String> {
        super::inputhook::set_lock_always(lock, mode);
        Ok(())
    }

    fn keys_down(&mut self) -> Result<Vec<String>, String> {
        super::keyboard::keys_down()
    }

    fn lock_is_on(&mut self, lock: &str) -> Result<bool, String> {
        super::keyboard::lock_is_on(lock)
    }

    fn set_lock_light(&mut self, name: &str, on: bool) -> Result<bool, String> {
        super::keyboard::set_lock_light(name, on)
    }

    /// The machine has the hook of the input: the low-level hook of the
    /// keyboard and the one of the mouse.
    ///
    /// The hook is called in the thread that pumps the messages of the
    /// machine, and the thread of the hotkeys is that one.
    fn supports_input_hook(&mut self) -> bool {
        true
    }

    fn input_hook_install(&mut self, keyboard: bool, mouse: bool) -> Result<(), String> {
        self.the_thread_of_the_hotkeys_starts()?;
        super::inputhook::install(&self.state.hotkeys, keyboard, mouse)
    }

    fn input_hook_uninstall(&mut self) -> Result<(), String> {
        super::inputhook::uninstall(&self.state.hotkeys)
    }

    fn input_hook_installed(&mut self) -> (bool, bool) {
        super::inputhook::the_hook_is_installed_now()
    }

    fn input_hook_poll(
        &mut self,
        timeout_ms: u64,
    ) -> Result<Vec<ahk::desktop::InputHookEvent>, String> {
        super::inputhook::the_events(timeout_ms)
    }
    /// The rules of the capture of the hook: the keys that write text, and
    /// the keys that do not, are seen by the window that has the focus.
    ///
    /// The machine can take a key away: the hook of the low level of
    /// user32 takes it and does not pass it on.
    fn input_hook_capture(
        &mut self,
        visible_text: bool,
        visible_non_text: bool,
        suppressed: &str,
    ) -> Result<(), String> {
        super::inputhook::the_capture_is_set(visible_text, visible_non_text, suppressed)
    }

    fn send_play(
        &mut self,
        steps: &[ahk::desktop::PlayStep],
        delay_ms: i64,
        duration_ms: i64,
    ) -> Result<String, String> {
        super::keyboard::send_play(steps, delay_ms, duration_ms)
    }

    fn block_input(&mut self, on: bool) -> Result<(), String> {
        super::keyboard::block_input(on)
    }
}

/// The pointer of the machine.
impl Pointer for WindowsDesktop {
    fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
        super::pointer::click(x, y, button, count)
    }

    fn mouse_down(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        super::pointer::mouse_down(x, y, button)
    }

    fn mouse_up(&mut self, x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
        super::pointer::mouse_up(x, y, button)
    }

    fn mouse_wheel(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        direction: &str,
        amount: u32,
    ) -> Result<String, String> {
        super::pointer::mouse_wheel(x, y, direction, amount)
    }

    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        super::pointer::move_pointer(x, y)
    }

    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        super::pointer::the_place_of_the_pointer()
    }

    fn set_mouse_speed(&mut self, speed: i64) -> Result<String, String> {
        // The setting is kept, the way the v2.0.33 keeps
        // `g->DefaultMouseSpeed`, and the machine answers: the `SendInput`
        // that the tree sends with ignores it, the way the v2's own
        // `MouseMove` says -- "Mouse speed (aSpeed) is ignored for
        // SendInput/Play mode: the mouse always moves instantaneously"
        // (`source/keyboard_mouse.cpp`).
        crate::pointer::set_speed(speed);
        Ok(format!("the speed of the pointer is {speed}"))
    }

    fn set_mouse_delay(&mut self, delay: i64) -> Result<String, String> {
        // The setting is kept, the way the v2.0.33 keeps `g->MouseDelay`,
        // and `DoMouseDelay()` of the same source does nothing in the
        // `SendInput` mode: the tree sends with `SendInput`.
        crate::pointer::set_delay(delay);
        Ok(format!("the delay of the pointer is {delay}ms"))
    }

    fn clip_cursor(&mut self, rectangle: Option<(i64, i64, i64, i64)>) -> Result<(), String> {
        super::pointer::clip_cursor(rectangle)
    }

    fn cursor_shape(&mut self) -> Result<String, String> {
        super::pointer::the_shape_of_the_cursor()
    }
}

/// The screen of the machine.
impl Screen for WindowsDesktop {
    fn capture(
        &mut self,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        filename: &str,
    ) -> Result<String, String> {
        super::screen::capture(x, y, width, height, filename)
    }

    fn pixel(&mut self, x: i64, y: i64) -> Result<String, String> {
        super::screen::pixel(x, y)
    }

    fn the_pixel_read(
        &mut self,
        x: i64,
        y: i64,
    ) -> Result<ahk::desktop::PixelRead, String> {
        super::screen::the_pixel_read(x, y)
    }

    fn the_pixel_of_a_capture(&mut self, x: i64, y: i64) -> Result<String, String> {
        super::screen::pixel_of_a_capture(x, y)
    }

    fn pixel_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        colour: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        let Some(target) = super::pictures::the_colour_of(colour) else {
            return Err(format!("the machine has no colour named {colour}."));
        };
        let (left, top) = (x1.min(x2), y1.min(y2));
        let (right, bottom) = (x1.max(x2), y1.max(y2));
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width <= 0 || height <= 0 {
            return Ok(None);
        }
        Ok(super::screen::pixel_search(left, top, width, height, target, 0)?
            .map(|(x, y)| (x + left, y + top)))
    }

    fn gui_opacity(&mut self, setting: Option<i64>) -> Result<Option<i64>, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        match setting {
            // The transparency of the window of the script is the alpha of
            // a layered window: `SetLayeredWindowAttributes`.
            Some(alpha) => {
                unsafe { super::styles::the_alpha_is_written(window.handle, alpha)? };
                Ok(Some(alpha))
            }
            None => unsafe { super::styles::the_alpha_of(window.handle) },
        }
    }

    fn window_move(&mut self, x: i64, y: i64, width: i64, height: i64) -> Result<(), String> {
        super::toplevel::the_window_of_the_focus_is_moved(x, y, width, height)
    }

    fn tooltip_show(&mut self, text: &str, x: i64, y: i64) -> Result<i64, String> {
        if text.is_empty() {
            // The tip goes away: the window of it is destroyed.
            if let Some(tip) = self.state.tip.take() {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(tip);
                }
            }
            return Ok(0);
        }
        // The tip is a layered window of the machine, and it lives while
        // the script shows it.
        let handle = match self.state.tip {
            Some(handle) => handle,
            None => {
                let handle = super::tooltip::the_tip_is_made()?;
                self.state.tip = Some(handle);
                handle
            }
        };
        unsafe { super::tooltip::the_tip_is_written(handle, text, x, y)? };
        // The number that the tip answers is the identity of it: the
        // handle of the window, as v2 answers.
        Ok(handle as i64)
    }

    fn screen_size(&mut self) -> Result<(i64, i64), String> {
        super::screen::screen_size()
    }
    fn gui_checked(&mut self, number: u64, setting: Option<bool>) -> Result<i64, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        match setting {
            Some(checked) => {
                super::gui::the_check_is_written(control, checked);
                Ok(if checked { 1 } else { 0 })
            }
            None => Ok(super::gui::the_check_of(control)),
        }
    }

    fn gui_paste(&mut self, number: u64, text: &str) -> Result<(), String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let Some(control) = super::gui::the_control(window, number) else {
            return Err(format!("there is no control with the number {number}"));
        };
        super::gui::the_text_is_inserted(control, text);
        Ok(())
    }

    fn gui_controls(&mut self) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        let mut names = Vec::new();
        for index in 0..window.controls.len() {
            names.push(super::gui::the_classnn_of(window, index as u64 + 1));
        }
        Ok(names.join("\n"))
    }

    fn gui_all_text(&mut self) -> Result<String, String> {
        let Some(window) = self.the_v2_window() else {
            return Err("there is no window of the script".to_string());
        };
        // Every control that has text contributes the text followed by a
        // line break (CRLF); a control whose text is empty contributes
        // nothing. Measured on the v1.1.37.02 and the v2.0.34 binaries: a
        // window with a button and a label answers "a button\r\nsome
        // text\r\n", and the source of the v1 (`lib/win.cpp`,
        // `EnumChildGetText`) appends "\r\n" after each text that is not
        // empty and skips a hidden control while `DetectHiddenText` is off.
        let detect_hidden = ahk::settings::detect_hidden_text();
        let mut all = String::new();
        for control in &window.controls {
            if !detect_hidden && unsafe { IsWindowVisible(control.handle) } == 0 {
                continue;
            }
            let text = super::gui::the_text_of(control);
            if !text.is_empty() {
                all.push_str(&text);
                all.push_str("\r\n");
            }
        }
        Ok(all)
    }

    fn screen_dpi(&mut self) -> Result<i64, String> {
        super::screen::screen_dpi()
    }

    fn monitors(&mut self) -> Result<Vec<Monitor>, String> {
        super::screen::monitors()
    }

    fn monitor_work_area(
        &mut self,
        monitor: usize,
    ) -> Result<Option<(i64, i64, i64, i64)>, String> {
        super::screen::monitor_work_area(monitor)
    }

    fn primary_monitor(&mut self) -> Result<usize, String> {
        super::screen::primary_monitor()
    }

    fn system_metric(&mut self, metric: i32) -> Option<i64> {
        Some(super::screen::system_metric(metric))
    }
}

/// The pictures of the machine.
impl Pictures for WindowsDesktop {
    fn load_picture(
        &mut self,
        filename: &str,
        options: &PictureOptions,
    ) -> Result<Option<u32>, String> {
        // Measured on the binary of v2.0.33: a file that is not there gives
        // the handle zero, and not an error: the answer of LoadPicture is 0.
        let trimmed = filename.trim();
        let is_handle = trimmed
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case("hicon:"))
            || trimmed
                .get(..8)
                .is_some_and(|p| p.eq_ignore_ascii_case("hbitmap:"));
        if !is_handle && !std::path::Path::new(filename).exists() {
            return Ok(None);
        }
        let handle = super::pictures::load_picture(&mut self.state.pictures, filename, options)?;
        Ok(Some(handle))
    }

    fn image_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        image: &ahk::desktop::Image,
        options: &ahk::desktop::ImageOptions,
    ) -> Result<ahk::desktop::ImageSearch, String> {
        super::pictures::image_search(&self.state.pictures, x1, y1, x2, y2, image, options)
    }
}

/// The processes of the machine.
impl Processes for WindowsDesktop {
    fn the_current_process_id(&mut self) -> Result<u32, String> {
        Ok(crate::script_endpoint::the_current_pid())
    }

    fn the_process_start_ticks(&mut self, pid: u32) -> Result<i64, String> {
        crate::script_endpoint::the_start_ticks(pid)
    }

    fn start_script_endpoint(&mut self, script_full_path: &str) -> Result<(), String> {
        crate::script_endpoint::start(&mut self.script_endpoint, script_full_path)
    }

    fn stop_script_endpoint(&mut self) {
        crate::script_endpoint::stop(&mut self.script_endpoint);
    }

    fn the_running_scripts(&mut self) -> Result<Vec<ahk::desktop::ScriptPeer>, String> {
        crate::script_endpoint::running_scripts()
    }

    fn the_script_peer(&mut self, pid: u32) -> Result<Option<ahk::desktop::ScriptPeer>, String> {
        Ok(crate::script_endpoint::query_peer(pid))
    }

    fn begin_script_request(
        &mut self,
        pid: u32,
        expected_ticks: i64,
        frame: Vec<u8>,
        timeout_ms: u64,
    ) -> Result<u64, String> {
        crate::script_endpoint::begin(&self.script_endpoint, pid, expected_ticks, frame, timeout_ms)
    }

    fn poll_script_request(&mut self, handle: u64) -> ahk::desktop::ScriptRequestState {
        crate::script_endpoint::poll(&self.script_endpoint, handle)
    }

    fn cancel_script_request(&mut self, handle: u64) {
        crate::script_endpoint::cancel(&self.script_endpoint, handle);
    }

    fn take_script_messages(&mut self) -> Vec<ahk::desktop::ScriptMessage> {
        crate::script_endpoint::messages(&self.script_endpoint)
    }

    fn reply_script_message(&mut self, id: u64, frame: Vec<u8>) {
        crate::script_endpoint::reply(&self.script_endpoint, id, frame);
    }

    fn take_script_exit_requests(&mut self) -> Vec<u8> {
        crate::script_endpoint::exits(&self.script_endpoint)
    }

    fn run(&mut self, command: &str, window: &str) -> Result<(i32, String, String), String> {
        super::processes::run(command, window)
    }

    fn run_with_pid(
        &mut self,
        command: &str,
        window: &str,
    ) -> Result<(i32, String, String, u32), String> {
        super::processes::run_with_pid(command, window)
    }

    fn launch(&mut self, command: &str, working_dir: &str) -> Result<u32, String> {
        super::processes::launch(command, working_dir)
    }

    fn launch_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        options: &str,
    ) -> Result<u32, String> {
        super::processes::launch_shown(command, working_dir, options)
    }

    fn run_and_wait_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        super::processes::run_and_wait_shown(command, working_dir, options)
    }

    fn run_and_wait(
        &mut self,
        command: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        super::processes::run_and_wait(command, working_dir)
    }

    fn set_run_as(&mut self, user: &str, password: &str, domain: &str) -> Result<(), String> {
        super::processes::set_run_as(user, password, domain)
    }

    fn env_get(&mut self, name: &str) -> Result<Option<String>, String> {
        super::processes::env_get(name)
    }

    fn env_set(&mut self, name: &str, value: &str) -> Result<String, String> {
        super::processes::env_set(name, value)
    }

    /// Every variable of the environment: the `GetEnv` of the AHK_H.
    ///
    /// The value that is not a text of the Unicode is read with the loss:
    /// the reading of the environment may not stop a run.
    fn env_all(&mut self) -> Result<Vec<(String, String)>, String> {
        Ok(std::env::vars_os()
            .map(|(name, value)| {
                (
                    name.to_string_lossy().into_owned(),
                    value.to_string_lossy().into_owned(),
                )
            })
            .collect())
    }

    /// The text of a message of the system's table: `FormatMessageW`.
    fn the_message_of_the_system(&mut self, code: u32) -> Result<String, String> {
        let text = super::sys::the_text_of_the_message(code);
        if text.is_empty() {
            return Err(format!(
                "the message table of the system has no message {code}."
            ));
        }
        Ok(text)
    }

    fn process_exist(&mut self, which: Option<&str>) -> Result<u32, String> {
        super::processes::process_exist(which)
    }

    fn process_name(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        super::processes::process_name(which)
    }

    fn process_path(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        super::processes::process_path(which)
    }

    fn process_parent(&mut self, which: Option<&str>) -> Result<u32, String> {
        super::processes::process_parent(which)
    }

    fn process_close(&mut self, which: &str) -> Result<u32, String> {
        super::processes::process_close(which)
    }

    fn process_wait(&mut self, which: &str, timeout: Option<f64>) -> Result<u32, String> {
        super::processes::process_wait(which, timeout)
    }

    fn process_wait_close(&mut self, which: &str, timeout: Option<f64>) -> Result<u32, String> {
        super::processes::process_wait_close(which, timeout)
    }

    fn process_set_priority(
        &mut self,
        priority: &str,
        which: Option<&str>,
    ) -> Result<Option<u32>, String> {
        super::processes::process_set_priority(priority, which)
    }

    fn kill_a_process(&mut self, pid: u32) -> Result<(), String> {
        super::processes::kill_a_process(pid)
    }

    fn the_state_of_a_process(&mut self, pid: u32) -> Result<Option<ProcessState>, String> {
        super::processes::the_state_of_a_process(pid)
    }

    fn open_process(&mut self, pid: u32) -> Result<Option<i64>, String> {
        super::processes::open_process(pid)
    }

    fn the_state_of_a_process_handle(&mut self, handle: i64) -> Result<ProcessState, String> {
        super::processes::the_state_of_a_process_handle(handle)
    }

    fn close_process(&mut self, handle: i64) -> Result<(), String> {
        super::processes::close_process(handle)
    }

    /// The command line of a process: `NtQueryInformationProcess` of the
    /// kernel, behind `GetProcessParameter` of the AHK_H.
    fn process_command_line(&mut self, pid: u32) -> Result<Option<String>, String> {
        super::processes::process_command_line(pid)
    }

    /// The working directory of a process: the kernel has no class for it,
    /// and the name says why.
    fn process_working_dir(&mut self, pid: u32) -> Result<Option<String>, String> {
        super::processes::process_working_dir(pid)
    }

    fn run_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        super::processes::run_with_stdin(program, arguments, standard_input, working_dir)
    }

    fn launch_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<u32, String> {
        super::processes::launch_with_stdin(program, arguments, standard_input, working_dir)
    }

    fn run_binary(
        &mut self,
        image: &[u8],
        arguments: &[String],
        hide: bool,
        host_exe: Option<&str>,
    ) -> Result<u32, String> {
        super::processes::run_binary(image, arguments, hide, host_exe)
    }
}

/// The number that the text of the owner of a window of the v1 names.
///
/// The v1 writes the handle of a window of the machine with the "0x" in
/// front of it, and the script may write it as a decimal number too.
///
/// Measured on the binary of v1.1.37.02: the `+Owner0x...`
/// and the `+Owner<decimal>` of a window that exists both give the owner
/// to the window.
fn the_number_of_the_owner(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return i64::from_str_radix(hex, 16).ok();
    }
    if let Some(digits) = text.strip_prefix('-') {
        return digits.parse::<i64>().ok().map(|number| -number);
    }
    if !text.is_empty() && text.chars().all(|character| character.is_ascii_digit()) {
        return text.parse::<i64>().ok();
    }
    None
}

/// The title of the script, the way the tray of the v1 shows it.
///
/// The v1 shows the name of the file of the script in the tip of the
/// icon of the tray.
///
/// Measured on the binary of the v1.1.37.02: the tip of the icon of a
/// script called `agentB-e9.ahk` is `agentB-e9.ahk`, and it is the name
/// of the file with the tip of the script after it when the script gave
/// one (`agentB-e8.ahk QQQ`). The title of the window of the v1 is
/// another thing (`agentB-e8.ahk - AutoHotkey v1.1.37.02`), and the icon
/// of the tray does not follow it.
///
/// The name of the script is the first argument of the runner that is
/// not a flag: the runner reads the file of the script the same way, and
/// the desktop of the machine has no other place where the name of the
/// script lives. A script that came on the standard input has no file,
/// and the tip is the name of the program of the tree.
fn the_title_of_the_script() -> String {
    use std::sync::OnceLock;
    static THE_TITLE: OnceLock<String> = OnceLock::new();
    THE_TITLE
        .get_or_init(|| {
            let file = std::env::args_os()
                .skip(1)
                .find(|argument| !argument.to_string_lossy().starts_with('-'))
                .map(std::path::PathBuf::from);
            match file {
                Some(path) => path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "ahk".to_string()),
                None => "ahk".to_string(),
            }
        })
        .clone()
}

/// The icon of the tray of the script goes with the run.
///
/// The v1 takes the icon of the tray away when the script ends, and the
/// program may go on after it: the server of the MCP runs one script
/// after another in the same process, and the icon of the script of the
/// last run must not be the icon of the next one.
impl Drop for WindowsDesktop {
    fn drop(&mut self) {
        super::keyboard::release_block_input_if_held();
        // The window of the script is the one that owns the icon: the
        // `NIM_DELETE` points at it, and the shell takes the icon away.
        if let Some(window) = self.state.script_window {
            super::trash::remove_the_tray(window);
        }
    }
}

/// The windows of the tests are never on the desktop of the user.
///
/// WHY: the window of a test has to be **visible** -- the search by the
/// title of the machine finds only the windows that are visible, and the
/// style that the tests pin is the style of a visible window -- and a
/// visible window of the desktop of the user is a window that the user
/// sees, that takes the focus of the user and that writes in it. The thread
/// of the test is put on a desktop of its own **before** it makes the
/// window: the window is visible for every call of the machine, and it is
/// not on the desktop of the user at all.
///
/// Measured on the machine of the tree (Windows 11, the window station
/// `WinSta0`):
///
/// * `CreateDesktopExW` makes the desktop and `SetThreadDesktop` puts the
///   thread on it. The window that is made there answers what a window of
///   the interactive desktop answers: the style is 349110272, the search by
///   the title finds it, the colour of transparency is read and written and
///   the controls of it are read and written.
/// * The window is **not** one of the windows of the interactive desktop
///   (`OpenInputDesktop` and `EnumDesktopWindows`), and it never becomes
///   the foreground window of it -- measured every two milliseconds while
///   the tests ran.
/// * `CreateDesktopW` is not used: measured, it answers the error 998
///   (`ERROR_NOACCESS`) on this machine, and it took the process down with
///   an access violation in some of the runs.
/// * `SetThreadDesktop` refuses a thread that owns a window (the error 170,
///   `ERROR_BUSY`), so the desktop is taken before the window is made. The
///   thread that cannot be moved falls back to a window that is out of the
///   screen and that is shown without activating it.
///
/// The module is compiled for the tests of the crate (`cfg(test)`) and for
/// the tests of `tests/`, which are compiled against the crate as a library
/// and have no `cfg(test)` of their own: the feature `the-windowless-tests`
/// of the crate is what turns it on there, and the dev-dependency of the
/// crate on itself is what turns that feature on for the test targets.
#[cfg(any(test, feature = "the-windowless-tests"))]
pub mod windowless {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};

    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
    // The calls of the rectangle of a window are the ones of the tests of
    // the crate alone: the helpers that read it are behind `cfg(test)`.
    #[cfg(test)]
    use windows_sys::Win32::Foundation::RECT;
    #[cfg(test)]
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, GetWindowRect, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    use crate::windows::sys::Wide;

    /// The handle of a desktop of the machine.
    type TheDesktop = isize;

    /// Every right of a desktop: the `DESKTOP_*` of the machine.
    const DESKTOP_ALL_ACCESS: u32 = 0x0000_01FF;
    /// The rights that read the windows of a desktop.
    const DESKTOP_READOBJECTS: u32 = 0x0000_0001;
    const DESKTOP_ENUMERATE: u32 = 0x0000_0040;

    /// The calls of the desktops.
    ///
    /// The crate has no binding for them: the feature of `windows-sys` that
    /// carries them is not one of the features of the crate, and the tree
    /// resolves the calls it has no binding for at runtime (the `dwmapi` of
    /// `toplevel.rs` is the same).
    type CreateDesktopEx = unsafe extern "system" fn(
        *const u16,
        *const u16,
        *mut core::ffi::c_void,
        u32,
        u32,
        *mut core::ffi::c_void,
        u32,
        *mut core::ffi::c_void,
    ) -> TheDesktop;
    type SetThreadDesktop = unsafe extern "system" fn(TheDesktop) -> i32;
    type GetThreadDesktop = unsafe extern "system" fn(u32) -> TheDesktop;
    type OpenInputDesktop = unsafe extern "system" fn(u32, i32, u32) -> TheDesktop;
    type EnumDesktopWindows = unsafe extern "system" fn(
        TheDesktop,
        Option<unsafe extern "system" fn(HWND, LPARAM) -> i32>,
        LPARAM,
    ) -> i32;

    /// The call of `user32` of a name, when the machine has it.
    unsafe fn the_call<T>(name: &[u8]) -> Option<T> {
        unsafe {
            let library = GetModuleHandleW(Wide::of("user32.dll").as_ptr());
            let address = GetProcAddress(library, name.as_ptr())?;
            Some(std::mem::transmute_copy(&address))
        }
    }

    /// The interactive desktop -- the desktop of the user -- opened once.
    static THE_INPUT_DESKTOP: OnceLock<Option<TheDesktop>> = OnceLock::new();

    /// The interactive desktop, when the machine opens it.
    fn the_input_desktop() -> Option<TheDesktop> {
        *THE_INPUT_DESKTOP.get_or_init(|| unsafe {
            let call: OpenInputDesktop = the_call(b"OpenInputDesktop\0")?;
            let desktop = call(0, 0, DESKTOP_READOBJECTS | DESKTOP_ENUMERATE);
            if desktop == 0 { None } else { Some(desktop) }
        })
    }

    thread_local! {
        /// The desktop of the thread of the test, when the machine made it.
        static THE_DESKTOP_OF_THE_THREAD: Cell<Option<TheDesktop>> = const { Cell::new(None) };
        /// Whether the thread of the test is on its desktop.
        static ON_THE_DESKTOP: Cell<bool> = const { Cell::new(false) };
    }

    /// The desktop of the thread of the test, when the machine makes it.
    ///
    /// Every thread of the tests has a desktop of its own. Measured: the
    /// heap of a desktop is small, and the windows that several threads
    /// make at the same time on the same desktop take the answer `8`
    /// (`ERROR_NOT_ENOUGH_MEMORY`) of the machine.
    fn the_desktop_of_the_thread() -> Option<TheDesktop> {
        THE_DESKTOP_OF_THE_THREAD.with(|cell| {
            if let Some(desktop) = cell.get() {
                return Some(desktop);
            }
            let made = unsafe {
                let call: CreateDesktopEx = the_call(b"CreateDesktopExW\0")?;
                // The name carries the numbers of the process and of the
                // thread: no two desktops of the tests share a name.
                let name = Wide::of(&format!(
                    "ahk-rs-tests-{}-{}",
                    GetCurrentProcessId(),
                    GetCurrentThreadId()
                ));
                let desktop = call(
                    name.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    0,
                    DESKTOP_ALL_ACCESS,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                );
                if desktop == 0 { None } else { Some(desktop) }
            };
            cell.set(made);
            made
        })
    }

    /// Whether the thread of the test is on the desktop of the tests.
    ///
    /// The thread is moved once, and it stays there until the thread ends:
    /// the machine refuses to move a thread that owns a window, and the
    /// window of the test is made after this.
    pub fn the_thread_is_on_the_desktop_of_the_tests() -> bool {
        if ON_THE_DESKTOP.get() {
            return true;
        }
        let Some(desktop) = the_desktop_of_the_thread() else {
            return false;
        };
        let Some(call) = (unsafe { the_call::<SetThreadDesktop>(b"SetThreadDesktop\0") }) else {
            return false;
        };
        if unsafe { call(desktop) } == 0 {
            return false;
        }
        ON_THE_DESKTOP.set(true);
        true
    }

    /// The windows of a desktop of the machine.
    unsafe fn the_windows_of(desktop: TheDesktop) -> Vec<HWND> {
        unsafe extern "system" fn collect(window: HWND, parameter: LPARAM) -> i32 {
            if window.is_null() {
                return 1;
            }
            let windows = unsafe { &mut *(parameter as *mut Vec<HWND>) };
            windows.push(window);
            1
        }
        let Some(call) = (unsafe { the_call::<EnumDesktopWindows>(b"EnumDesktopWindows\0") })
        else {
            return Vec::new();
        };
        let mut windows: Vec<HWND> = Vec::new();
        unsafe {
            call(
                desktop,
                Some(collect),
                &mut windows as *mut Vec<HWND> as LPARAM,
            )
        };
        windows
    }

    /// The windows of the interactive desktop -- the desktop of the user.
    pub fn the_windows_of_the_interactive_desktop() -> Vec<HWND> {
        let Some(desktop) = the_input_desktop() else {
            return Vec::new();
        };
        unsafe { the_windows_of(desktop) }
    }

    /// The windows of the desktop of the thread that asks.
    pub fn the_windows_of_the_desktop_of_the_thread() -> Vec<HWND> {
        let Some(call) = (unsafe { the_call::<GetThreadDesktop>(b"GetThreadDesktop\0") }) else {
            return Vec::new();
        };
        let desktop = unsafe { call(GetCurrentThreadId()) };
        if desktop == 0 {
            return Vec::new();
        }
        unsafe { the_windows_of(desktop) }
    }

    /// The class of a window, the way the machine spells it.
    fn the_class_of(window: HWND) -> String {
        let mut buffer = [0u16; 256];
        let read = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..read.max(0) as usize])
    }

    /// The rectangle of a window, in the coordinates of the screen.
    ///
    /// The helper is one of the tests of the crate alone: the raw pointer of
    /// a window is dereferenced here, and a caller outside of the crate would
    /// have to be told so.
    #[cfg(test)]
    pub(crate) fn the_rect_of(window: HWND) -> RECT {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe { GetWindowRect(window, &mut rect) };
        rect
    }

    /// Whether the rectangle of a window is out of the screen of the machine.
    ///
    /// The screen of the machine is the virtual one: the whole of every
    /// monitor that is there.
    ///
    /// The helper is one of the tests of the crate alone, with the one that
    /// reads the rectangle.
    #[cfg(test)]
    pub(crate) fn the_rect_is_out_of_the_screen(window: HWND) -> bool {
        let rect = the_rect_of(window);
        let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let top = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let right = left + unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
        let bottom = top + unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };
        rect.right <= left || rect.left >= right || rect.bottom <= top || rect.top >= bottom
    }

    /// What the watcher of the desktop of the user saw.
    pub struct TheWatcherOfTheUser {
        stop: Arc<AtomicBool>,
        on_the_desktop: Arc<Mutex<Vec<isize>>>,
        the_foreground: Arc<Mutex<Vec<isize>>>,
    }

    /// The watcher of the desktop of the user.
    ///
    /// The thread of the watcher is on the desktop that the thread of the
    /// test has when the watcher starts -- the interactive one -- and it
    /// looks at it every two milliseconds: it keeps the handles of the
    /// windows of the class that are one of the windows of the interactive
    /// desktop, and the handles of the ones that are the foreground window
    /// of the desktop of the watcher. The watcher reads and nothing else:
    /// it makes no window.
    pub fn the_watcher_of_the_user(class: &str) -> TheWatcherOfTheUser {
        let stop = Arc::new(AtomicBool::new(false));
        let on_the_desktop = Arc::new(Mutex::new(Vec::new()));
        let the_foreground = Arc::new(Mutex::new(Vec::new()));
        let (of_stop, of_desktop, of_foreground) =
            (stop.clone(), on_the_desktop.clone(), the_foreground.clone());
        let class = class.to_string();
        std::thread::spawn(move || {
            while !of_stop.load(Ordering::Relaxed) {
                let foreground = unsafe { GetForegroundWindow() };
                if !foreground.is_null() && the_class_of(foreground) == class {
                    let mut seen = of_foreground
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let handle = foreground as isize;
                    if !seen.contains(&handle) {
                        seen.push(handle);
                    }
                }
                let mut seen = of_desktop
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                for window in the_windows_of_the_interactive_desktop() {
                    if the_class_of(window) == class {
                        let handle = window as isize;
                        if !seen.contains(&handle) {
                            seen.push(handle);
                        }
                    }
                }
                drop(seen);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        });
        TheWatcherOfTheUser {
            stop,
            on_the_desktop,
            the_foreground,
        }
    }

    impl TheWatcherOfTheUser {
        /// Whether the window was ever one of the windows of the interactive
        /// desktop.
        pub fn the_window_was_on_the_desktop_of_the_user(&self, window: HWND) -> bool {
            self.on_the_desktop
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .contains(&(window as isize))
        }

        /// Whether the window was ever the foreground window of the desktop
        /// of the watcher.
        pub fn the_window_was_the_foreground(&self, window: HWND) -> bool {
            self.the_foreground
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .contains(&(window as isize))
        }

        /// The watcher stops.
        pub fn stop(&self) {
            self.stop.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, IsWindowVisible, RegisterClassExW,
        SW_SHOW, SW_SHOWNA, WNDCLASSEXW, WS_CHILD, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW,
        WS_VISIBLE,
    };

    use crate::windows::sys::Wide;

    /// The window of the test, with a button inside it.
    ///
    /// The window has the title that the test looks for, and the button
    /// is a real control: the test writes its style and reads it again.
    /// Each test has its own title, because the machine finds the window
    /// by the title and the tests run at the same time.
    fn a_window_with_a_button(title: &str) -> (HWND, HWND) {
        unsafe {
            let module: HINSTANCE = GetModuleHandleW(std::ptr::null());
            let class = Wide::of("ahk-rs-test-desktop");
            let window_class = WNDCLASSEXW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: module,
                lpszClassName: class.as_ptr(),
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                ..std::mem::zeroed()
            };
            // The class is registered once: the second registration of
            // the same class is refused with the number `1410`, and the
            // window is made with the class that is already there.
            RegisterClassExW(&window_class);
            // The thread of the test goes to the desktop of the tests
            // **before** the window is made: the machine refuses to move a
            // thread that owns a window, and the window that is made on
            // the desktop of the tests is never on the desktop of the user.
            let on_the_desktop_of_the_tests =
                windowless::the_thread_is_on_the_desktop_of_the_tests();
            // The thread that could not be moved makes the window out of
            // the screen: the `WS_EX_TOOLWINDOW` keeps it out of the task
            // bar and out of the Alt+Tab of the user.
            let (exstyle, x, y) = if on_the_desktop_of_the_tests {
                (0, 0, 0)
            } else {
                (WS_EX_TOOLWINDOW, -32_000, -32_000)
            };
            let title = Wide::of(title);
            let class = Wide::of("ahk-rs-test-desktop");
            let window = CreateWindowExW(
                exstyle,
                class.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                x,
                y,
                320,
                240,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                module,
                std::ptr::null(),
            );
            assert!(!window.is_null(), "the window of the test is there");
            // The window of the test is **visible**. Measured on the
            // binary of v2.0.33: with `DetectHiddenWindows`
            // off -- the state of the beginning -- a window that exists
            // and is not visible is not found by the title, and the
            // machine answers `Target window not found.`. The test of
            // the colour and the one of the style look for the window
            // by the title, and this is why the window of the test has to
            // be visible.
            //
            // The window of the desktop of the tests is shown the way a
            // window is shown; the window that is out of the screen is
            // shown without activating it, so that it never takes the
            // focus. Measured: the style of the window is 349110272 in
            // both of them, and the foreground window of the interactive
            // desktop does not change.
            ShowWindow(
                window,
                if on_the_desktop_of_the_tests {
                    SW_SHOW
                } else {
                    SW_SHOWNA
                },
            );
            let button_class = Wide::of("BUTTON");
            let button_text = Wide::of("the button of the test");
            let button = CreateWindowExW(
                0,
                button_class.as_ptr(),
                button_text.as_ptr(),
                WS_CHILD | WS_VISIBLE,
                10,
                10,
                120,
                30,
                window,
                std::ptr::null_mut(),
                module,
                std::ptr::null(),
            );
            assert!(
                !button.is_null(),
                "the button of the test is there: error {}, own desktop {}",
                windows_sys::Win32::Foundation::GetLastError(),
                on_the_desktop_of_the_tests
            );
            (window, button)
        }
    }

    /// The window of the test is not on the desktop of the user.
    ///
    /// The window is visible for the machine -- the style of a visible
    /// window, and the search by the title finds it -- and it is not on the
    /// desktop of the user: it is not one of the windows of the interactive
    /// desktop, and it never has the focus of it. The watcher looks at the
    /// interactive desktop every two milliseconds while the test runs, so
    /// the window cannot have been there for an instant without the test
    /// knowing it.
    #[test]
    fn the_window_of_the_test_is_not_on_the_desktop_of_the_user() {
        let title = "the window of the test of the desktop of the user";
        // The watcher is on the desktop that the thread of the test has
        // when the test begins, and it reads and nothing else.
        let watcher = windowless::the_watcher_of_the_user("ahk-rs-test-desktop");
        let (window, button) = a_window_with_a_button(title);
        // The window is visible for the machine, and the machine finds it
        // by the title.
        assert_ne!(
            unsafe { IsWindowVisible(window) },
            0,
            "the window of the test is visible"
        );
        assert_ne!(
            unsafe { IsWindowVisible(button) },
            0,
            "the button of the test is visible"
        );
        assert_eq!(
            unsafe { crate::windows::styles::the_style_of(window, false) }
                .expect("the style is read"),
            349110272
        );
        let mut desktop = WindowsDesktop::new();
        assert_eq!(
            desktop.window_style(title, false).expect("the style is read"),
            349110272
        );
        // The window is on the desktop of the thread of the test...
        assert!(
            windowless::the_windows_of_the_desktop_of_the_thread().contains(&window),
            "the window of the test is on the desktop of the tests"
        );
        let on_the_desktop_of_the_tests = windowless::the_thread_is_on_the_desktop_of_the_tests();
        if on_the_desktop_of_the_tests {
            // ... and it is not one of the windows of the desktop of the user.
            assert!(
                !windowless::the_windows_of_the_interactive_desktop().contains(&window),
                "the window of the test is not one of the windows of the interactive desktop"
            );
        } else {
            // The thread could not be moved: the window is out of the
            // screen of the machine, and it has no button on the task bar.
            assert!(
                windowless::the_rect_is_out_of_the_screen(window),
                "the window of the test is out of the screen"
            );
            assert!(
                windowless::the_rect_is_out_of_the_screen(button),
                "the button of the test is out of the screen"
            );
        }
        // The window of the test never has the focus, and it was never on
        // the desktop of the user while the test ran.
        std::thread::sleep(std::time::Duration::from_millis(40));
        assert!(
            !watcher.the_window_was_the_foreground(window),
            "the window of the test never has the focus of the desktop of the user"
        );
        if on_the_desktop_of_the_tests {
            assert!(
                !watcher.the_window_was_on_the_desktop_of_the_user(window),
                "the window of the test was never on the desktop of the user"
            );
        }
        watcher.stop();
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn window_style_is_read_and_written() {
        let mut desktop = WindowsDesktop::new();
        let title = "the window of the test of the style";
        let (window, _button) = a_window_with_a_button(title);
        // Measured on the binary of v2.0.33: the style of
        // a **visible** top-level window is 349110272, and the one of the
        // same hidden window is 80674816. The difference is the
        // `WS_VISIBLE` bit, and nothing else: the machine puts the
        // `WS_CLIPSIBLINGS` on its own.
        let style = desktop.window_style(title, false).expect("the style is read");
        assert_eq!(style, 349110272);
        // The new style is the absolute style: the window stays without
        // the frame that the mouse resizes.
        let wanted = style & !(0x0004_0000);
        desktop
            .window_set_style(title, wanted, false)
            .expect("the style is written");
        assert_eq!(
            desktop.window_style(title, false).expect("the style is read"),
            wanted
        );
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn window_trans_color_is_written_and_read_back() {
        let mut desktop = WindowsDesktop::new();
        let title = "the window of the test of the colour";
        let (window, _button) = a_window_with_a_button(title);
        // A window that is not layered has no colour at all.
        assert_eq!(
            desktop.window_trans_color(title).expect("the colour is read"),
            String::new()
        );
        desktop
            .window_set_trans_color(title, "0xFF0000")
            .expect("the colour is written");
        assert_eq!(
            desktop.window_trans_color(title).expect("the colour is read"),
            "0xFF0000"
        );
        // The colour that is gone takes the key colour with it.
        desktop
            .window_set_trans_color(title, "")
            .expect("the colour is written");
        assert_eq!(
            desktop.window_trans_color(title).expect("the colour is read"),
            String::new()
        );
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn control_style_is_read_and_written() {
        let mut desktop = WindowsDesktop::new();
        let title = "the window of the test of the control";
        let (window, button) = a_window_with_a_button(title);
        let style = desktop
            .control_style("Button1", title, false)
            .expect("the style of the control is read");
        assert!(style != 0, "the button has a style");
        // The new style is the absolute style, and the control is a
        // control: the `SetWindowPos` of the top-level windows is not
        // called for it.
        let wanted = style | 0x0000_0080; // BS_AUTOCHECKBOX
        desktop
            .control_set_style("Button1", title, wanted, false)
            .expect("the style of the control is written");
        assert_eq!(
            desktop
                .control_style("Button1", title, false)
                .expect("the style of the control is read"),
            wanted
        );
        let _ = button;
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn missing_control_is_refused() {
        let mut desktop = WindowsDesktop::new();
        let title = "the window of the test of the missing control";
        let (window, _button) = a_window_with_a_button(title);
        assert!(desktop.control_style("Edit9", title, false).is_err());
        assert!(desktop.control_set_style("Edit9", title, 0, false).is_err());
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn the_main_window_of_the_script_takes_the_icon_of_the_script() {
        // Measured on the source of the alpha (commit `ee94035c`,
        // `source/script.cpp:966-967`): the two sizes of the icon go to the
        // main window of the script, each with its own `WM_SETICON`.
        let mut desktop = WindowsDesktop::new();
        let window = desktop
            .script_window()
            .expect("the window of the script is made") as HWND;
        const WM_GETICON: u32 = 0x007F;
        const ICON_SMALL: usize = 0;
        const ICON_BIG: usize = 1;
        unsafe {
            assert_eq!(
                SendMessageW(window, WM_GETICON, ICON_SMALL, 0),
                0,
                "the window has no icon at the beginning"
            );
            assert_eq!(SendMessageW(window, WM_GETICON, ICON_BIG, 0), 0);
        }
        // The file of icons of the machine is the one the test can always
        // read; its first icon is enough for the two sizes.
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let file = format!("{root}\\System32\\shell32.dll");
        desktop
            .main_window_set_icon(&file, 1)
            .expect("the icon is put on the window");
        unsafe {
            assert_ne!(
                SendMessageW(window, WM_GETICON, ICON_SMALL, 0),
                0,
                "the small icon is on the window"
            );
            assert_ne!(
                SendMessageW(window, WM_GETICON, ICON_BIG, 0),
                0,
                "the big icon is on the window"
            );
        }
        // A file that carries no icon is a refusal of the backend; the
        // icons the window already has stay where they are.
        assert!(desktop.main_window_set_icon("no-such-icon.ico", 1).is_err());
        unsafe {
            assert_ne!(SendMessageW(window, WM_GETICON, ICON_SMALL, 0), 0);
        }
    }

    #[test]
    fn the_font_handle_of_a_gui_is_the_one_the_tree_tracks() {
        // `Gui.FontHandle` of the alpha answers the `hfont` of the window
        // (source/script_gui.cpp:467-470). The tree keeps that handle in
        // `TheWindow.font_handle`, and the backend answers it for the number
        // of the window the language uses as well as for its machine handle.
        let mut desktop = WindowsDesktop::new();
        let handle = desktop.gui_open("").expect("the window is made");
        let (window, font) = {
            // The windows of the v2 are kept by the handle of the machine,
            // and not by the title that the v1 uses as the name of one.
            let key = WindowsDesktop::the_key_of_a_window_of_the_v2(handle);
            let gui = desktop.state.guis.get(&key).expect("the window is there");
            (
                gui.handle as u64,
                gui.font_handle.expect("the window has a font"),
            )
        };
        assert_ne!(font, 0, "the machine gives the window a font");
        assert_eq!(
            desktop.gui_font_handle(window).expect("the font is read"),
            font as i64
        );
        assert_eq!(
            desktop.gui_font_handle(1).expect("the font is read"),
            font as i64
        );
        assert_eq!(
            desktop.gui_font_handle(0).expect("a missing window has no font"),
            0
        );
        desktop.gui_destroy(1).expect("the window is closed");
    }

    #[test]
    fn script_window_has_the_script_style() {
        let mut desktop = WindowsDesktop::new();
        let window = desktop.script_window().expect("the script window is created");
        assert!(window != 0, "the window of the script has a number");
        let handle = window as HWND;
        // Measured on the binary of v2.0.33: the style of
        // the window of the script is 80674816 and the extended style is
        // 256 (the WS_EX_TOOLWINDOW).
        assert_eq!(
            unsafe {
                crate::windows::styles::the_style_of(handle, false).expect("the style is read")
            },
            80674816
        );
        assert_eq!(
            unsafe {
                crate::windows::styles::the_style_of(handle, true).expect("the style is read")
            },
            256
        );
        // The window of the script has no colour at all.
        assert_eq!(
            unsafe {
                crate::windows::styles::the_transparent_colour_of(handle).expect("the colour is read")
            },
            String::new()
        );
    }

    #[test]
    fn v1_gui_submit_skips_display_only_controls() {
        let mut desktop = WindowsDesktop::new();
        desktop
            .v1_gui_open("SubmitFilterTest", "Submit Filter")
            .expect("open gui");
        desktop
            .v1_gui_add("SubmitFilterTest", "Button", "btnVar", "Click", Default::default())
            .expect("add button");
        desktop
            .v1_gui_add("SubmitFilterTest", "Text", "txtVar", "StaticLabel", Default::default())
            .expect("add text");
        desktop
            .v1_gui_add("SubmitFilterTest", "Progress", "prgVar", "50", Default::default())
            .expect("add progress");
        desktop
            .v1_gui_add("SubmitFilterTest", "Edit", "edtVar", "UserVal", Default::default())
            .expect("add edit");
        desktop
            .v1_gui_add("SubmitFilterTest", "Checkbox", "chkVar", "Option", Default::default())
            .expect("add checkbox");
        let submitted = desktop
            .v1_gui_submit("SubmitFilterTest")
            .expect("gui submit");
        assert_eq!(
            submitted,
            vec![
                ("edtVar".to_string(), "UserVal".to_string()),
                ("chkVar".to_string(), "0".to_string()),
            ]
        );
        desktop.gui_destroy(1).ok();
    }
}
