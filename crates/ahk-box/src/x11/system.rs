//! X11 `Desktop` supporting traits (Clipboard, Hotkeys, Native, Machine, Dialogs, etc.).

use std::ffi::{c_char, c_int, c_long, c_uchar, c_ulong, c_void};

use ahk::desktop::{
    Clipboard, Com, Dialogs, Files, Hotkeys, Keyboard, Machine, Native, Network, Pictures,
    Processes, Sound, Timers,
};

use super::*;
use super::ffi;


// The remaining faces of a `Desktop`. An X11 desktop is a keyboard, a
// pointer, a screen and its windows; the process, file, clipboard and
// timer faces are the box's own, and the trait's defaults say honestly
// what this desktop cannot answer rather than pretending it can. `run` is
// the one method a `Desktop` must have, and it runs on the box itself —
// a script that says `Run` means the machine, not the X server.
impl Processes for X11Desktop {
    fn the_current_process_id(&mut self) -> Result<u32, String> {
        self.lab.the_current_process_id()
    }

    fn the_process_start_ticks(&mut self, pid: u32) -> Result<i64, String> {
        self.lab.the_process_start_ticks(pid)
    }

    fn start_script_endpoint(&mut self, script_full_path: &str) -> Result<(), String> {
        self.lab.start_script_endpoint(script_full_path)
    }

    fn stop_script_endpoint(&mut self) {
        self.lab.stop_script_endpoint();
    }

    fn the_running_scripts(&mut self) -> Result<Vec<ahk::desktop::ScriptPeer>, String> {
        self.lab.the_running_scripts()
    }

    fn the_script_peer(&mut self, pid: u32) -> Result<Option<ahk::desktop::ScriptPeer>, String> {
        self.lab.the_script_peer(pid)
    }

    fn begin_script_request(
        &mut self,
        pid: u32,
        expected_ticks: i64,
        frame: Vec<u8>,
        timeout_ms: u64,
    ) -> Result<u64, String> {
        self.lab.begin_script_request(pid, expected_ticks, frame, timeout_ms)
    }

    fn poll_script_request(&mut self, handle: u64) -> ahk::desktop::ScriptRequestState {
        self.lab.poll_script_request(handle)
    }

    fn cancel_script_request(&mut self, handle: u64) {
        self.lab.cancel_script_request(handle);
    }

    fn take_script_messages(&mut self) -> Vec<ahk::desktop::ScriptMessage> {
        self.lab.take_script_messages()
    }

    fn reply_script_message(&mut self, id: u64, frame: Vec<u8>) {
        self.lab.reply_script_message(id, frame);
    }

    fn take_script_exit_requests(&mut self) -> Vec<u8> {
        self.lab.take_script_exit_requests()
    }

    fn set_run_as(&mut self, user: &str, password: &str, domain: &str) -> Result<(), String> {
        self.lab.set_run_as(user, password, domain)
    }

    fn run(&mut self, command: &str, window: &str) -> Result<(i32, String, String), String> {
        self.lab.run(command, window)
    }

    fn run_with_pid(
        &mut self,
        command: &str,
        window: &str,
    ) -> Result<(i32, String, String, u32), String> {
        self.lab.run_with_pid(command, window)
    }

    // The processes of the machine are the same ones whatever the display
    // server is: the reading is the `/proc` one of `crate::process`, and the
    // shape of the answers is the one of the binary, measured.

    fn process_exist(&mut self, which: Option<&str>) -> Result<u32, String> {
        crate::process::exist(which)
    }

    fn process_name(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        crate::process::name(which)
    }

    fn process_path(&mut self, which: Option<&str>) -> Result<Option<String>, String> {
        crate::process::path(which)
    }

    fn process_parent(&mut self, which: Option<&str>) -> Result<u32, String> {
        crate::process::parent(which)
    }

    fn process_close(&mut self, which: &str) -> Result<u32, String> {
        crate::process::close(which)
    }

    fn process_wait(&mut self, which: &str, timeout: Option<f64>) -> Result<u32, String> {
        crate::process::wait(which, timeout)
    }

    fn process_wait_close(&mut self, which: &str, timeout: Option<f64>) -> Result<u32, String> {
        crate::process::wait_close(which, timeout)
    }

    fn process_set_priority(
        &mut self,
        priority: &str,
        which: Option<&str>,
    ) -> Result<Option<u32>, String> {
        crate::process::set_priority(priority, which)
    }

    /// server is: the tree of the box runs them.
    fn env_get(&mut self, name: &str) -> Result<Option<String>, String> {
        self.lab.env_get(name)
    }

    fn env_set(&mut self, name: &str, value: &str) -> Result<String, String> {
        self.lab.env_set(name, value)
    }

    /// The environment of the machine is the same one whatever the display
    /// server is.
    fn env_all(&mut self) -> Result<Vec<(String, String)>, String> {
        self.lab.env_all()
    }

    /// The table of the messages of the kernel is the same one whatever the
    /// display server is.
    fn the_message_of_the_system(&mut self, code: u32) -> Result<String, String> {
        self.lab.the_message_of_the_system(code)
    }

    /// server is: the tree of the box starts them.
    fn launch(&mut self, command: &str, working_dir: &str) -> Result<u32, String> {
        self.lab.launch(command, working_dir)
    }

    fn launch_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        options: &str,
    ) -> Result<u32, String> {
        self.lab.launch_shown(command, working_dir, options)
    }

    fn run_and_wait_shown(
        &mut self,
        command: &str,
        working_dir: &str,
        options: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.lab.run_and_wait_shown(command, working_dir, options)
    }

    /// server is: the tree of the box waits for them.
    fn run_and_wait(
        &mut self,
        command: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.lab.run_and_wait(command, working_dir)
    }

    /// server is: the tree of the box stops them.
    fn kill_a_process(&mut self, pid: u32) -> Result<(), String> {
        self.lab.kill_a_process(pid)
    }

    /// server is: the tree of the box reads their state.
    fn the_state_of_a_process(
        &mut self,
        pid: u32,
    ) -> Result<Option<ahk::desktop::ProcessState>, String> {
        self.lab.the_state_of_a_process(pid)
    }

    /// server is: the tree of the box keeps the handle of a process.
    fn open_process(&mut self, pid: u32) -> Result<Option<i64>, String> {
        self.lab.open_process(pid)
    }

    /// server is: the tree of the box reads the state through the handle.
    fn the_state_of_a_process_handle(
        &mut self,
        handle: i64,
    ) -> Result<ahk::desktop::ProcessState, String> {
        self.lab.the_state_of_a_process_handle(handle)
    }

    /// server is: the tree of the box releases the handle.
    fn close_process(&mut self, handle: i64) -> Result<(), String> {
        self.lab.close_process(handle)
    }

    /// The command line of a process is the same one whatever the display
    /// server is.
    fn process_command_line(&mut self, pid: u32) -> Result<Option<String>, String> {
        self.lab.process_command_line(pid)
    }

    /// The working directory of a process is the same one whatever the
    /// display server is.
    fn process_working_dir(&mut self, pid: u32) -> Result<Option<String>, String> {
        self.lab.process_working_dir(pid)
    }

    fn run_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<(u32, i32, String, String), String> {
        self.lab.run_with_stdin(program, arguments, standard_input, working_dir)
    }

    fn launch_with_stdin(
        &mut self,
        program: &str,
        arguments: &[String],
        standard_input: &str,
        working_dir: &str,
    ) -> Result<u32, String> {
        self.lab.launch_with_stdin(program, arguments, standard_input, working_dir)
    }

    fn run_binary(
        &mut self,
        image: &[u8],
        arguments: &[String],
        hide: bool,
        host_exe: Option<&str>,
    ) -> Result<u32, String> {
        self.lab.run_binary(image, arguments, hide, host_exe)
    }
}
impl Files for X11Desktop {
    fn recycle(&mut self, pattern: &str) -> Result<(), String> {
        crate::trash::recycle(pattern)
    }
    fn empty_trash(&mut self, _drive: Option<&str>) -> Result<(), String> {
        crate::trash::empty()
    }
    fn resource_exists(
        &mut self,
        path: &str,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<bool, String> {
        self.lab.resource_exists(path, name, kind, language)
    }
    fn resource_read(
        &mut self,
        path: &str,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<ahk::desktop::TheResourceOfAFile, String> {
        self.lab.resource_read(path, name, kind, language)
    }
    fn resource_write(
        &mut self,
        path: &str,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: u16,
        data: Option<&[u8]>,
    ) -> Result<bool, String> {
        self.lab.resource_write(path, name, kind, language, data)
    }
    fn resource_discard(&mut self, path: &str) -> Result<bool, String> {
        self.lab.resource_discard(path)
    }
    fn canonical_path(&mut self, path: &str) -> Result<String, String> {
        self.lab.canonical_path(path)
    }

    fn short_path_of(&mut self, path: &str) -> Result<String, String> {
        self.lab.short_path_of(path)
    }

    fn open_file(&mut self, path: &str, mode: &str) -> Result<i64, String> {
        self.lab.open_file(path, mode)
    }

    fn read_file_at(&mut self, handle: i64, pos: i64, count: i64) -> Result<Vec<u8>, String> {
        self.lab.read_file_at(handle, pos, count)
    }

    fn write_file_at(&mut self, handle: i64, pos: i64, bytes: &[u8]) -> Result<usize, String> {
        self.lab.write_file_at(handle, pos, bytes)
    }

    fn file_size(&mut self, handle: i64) -> Result<i64, String> {
        self.lab.file_size(handle)
    }

    fn set_file_length(&mut self, handle: i64, size: i64) -> Result<(), String> {
        self.lab.set_file_length(handle, size)
    }

    fn close_file(&mut self, handle: i64) -> Result<(), String> {
        self.lab.close_file(handle)
    }

    fn delete_file(&mut self, path: &str) -> Result<String, String> {
        self.lab.delete_file(path)
    }

    fn create_dir(&mut self, path: &str) -> Result<String, String> {
        self.lab.create_dir(path)
    }

    fn dir_delete(&mut self, path: &str, recurse: bool) -> Result<String, String> {
        self.lab.dir_delete(path, recurse)
    }

    fn set_working_directory(&mut self, directory: &str) -> Result<String, String> {
        self.lab.set_working_directory(directory)
    }

    fn working_directory(&mut self) -> Result<String, String> {
        self.lab.working_directory()
    }

    fn initial_working_directory(&mut self) -> Result<String, String> {
        self.lab.initial_working_directory()
    }

    fn list_files(
        &mut self,
        folder: &str,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.lab.list_files(folder, pattern, mode)
    }

    fn read_file(&mut self, path: &str) -> Result<Vec<String>, String> {
        self.lab.read_file(path)
    }

    fn read_the_bytes_of_a_file(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.lab.read_the_bytes_of_a_file(path)
    }

    fn write_file(&mut self, path: &str, text: &str) -> Result<String, String> {
        self.lab.write_file(path, text)
    }

    fn append_file(&mut self, path: &str, bytes: &[u8], mark: &[u8]) -> Result<String, String> {
        self.lab.append_file(path, bytes, mark)
    }

    fn copy_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.lab.copy_file(from, to, overwrite)
    }

    fn move_file(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.lab.move_file(from, to, overwrite)
    }

    fn copy_dir(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.lab.copy_dir(from, to, overwrite)
    }

    fn move_dir(&mut self, from: &str, to: &str, overwrite: bool) -> Result<String, String> {
        self.lab.move_dir(from, to, overwrite)
    }

    fn move_dir_of_the_v1(
        &mut self,
        from: &str,
        to: &str,
        overwrite_mode: u8,
    ) -> Result<String, String> {
        self.lab.move_dir_of_the_v1(from, to, overwrite_mode)
    }

    fn attributes_of_the_pattern(
        &mut self,
        pattern: &str,
        mode: &str,
    ) -> Result<Vec<String>, String> {
        self.lab.attributes_of_the_pattern(pattern, mode)
    }

    fn file_attributes(&mut self, path: &str) -> Result<Vec<String>, String> {
        self.lab.file_attributes(path)
    }

    fn the_size_of_a_file(&mut self, path: &str) -> Result<i64, String> {
        self.lab.the_size_of_a_file(path)
    }

    fn set_file_attributes(&mut self, path: &str, attributes: &[String]) -> Result<String, String> {
        self.lab.set_file_attributes(path, attributes)
    }

    fn file_times(&mut self, path: &str) -> Result<(i64, i64, i64), String> {
        self.lab.file_times(path)
    }

    fn set_file_times(
        &mut self,
        path: &str,
        created: Option<i64>,
        modified: Option<i64>,
        accessed: Option<i64>,
    ) -> Result<String, String> {
        self.lab.set_file_times(path, created, modified, accessed)
    }

    fn ini_read(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        default: &str,
    ) -> Result<String, String> {
        self.lab.ini_read(path, section, key, default)
    }

    fn ini_write(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<String, String> {
        self.lab.ini_write(path, section, key, value)
    }

    fn ini_write_in(
        &mut self,
        path: &str,
        section: &str,
        key: &str,
        value: &str,
        encoding: &str,
        ending: &str,
    ) -> Result<String, String> {
        self.lab.ini_write_in(path, section, key, value, encoding, ending)
    }

    fn ini_delete(&mut self, path: &str, section: &str, key: &str) -> Result<String, String> {
        self.lab.ini_delete(path, section, key)
    }

    fn create_shortcut(
        &mut self,
        target: &str,
        shortcut: &str,
        working_directory: &str,
        arguments: &str,
        description: &str,
        icon: &str,
        shortcut_key: &str,
        icon_number: i64,
        run_state: i64,
    ) -> Result<(), String> {
        self.lab.create_shortcut(
            target,
            shortcut,
            working_directory,
            arguments,
            description,
            icon,
            shortcut_key,
            icon_number,
            run_state,
        )
    }

    fn full_path(&mut self, path: &str) -> Result<String, String> {
        self.lab.full_path(path)
    }

    fn create_temp_file(&mut self) -> Result<String, String> {
        self.lab.create_temp_file()
    }

    fn read_shortcut(
        &mut self,
        shortcut: &str,
    ) -> Result<(String, String, String, String, String, String, String), String> {
        self.lab.read_shortcut(shortcut)
    }

    fn empty_the_trash(&mut self) -> Result<(), String> {
        self.lab.empty_the_trash()
    }

    fn edit_with_the_default_editor(&mut self, path: &str) -> Result<(), String> {
        self.lab.edit_with_the_default_editor(path)
    }

    fn recycle_a_file(&mut self, path: &str) -> Result<(), String> {
        self.lab.recycle_a_file(path)
    }

    fn open_with_the_default_program(&mut self, path: &str) -> Result<(), String> {
        self.lab.open_with_the_default_program(path)
    }
}
impl X11Desktop {
    /// The atom of a name of the X server.
    pub(super) fn the_client_message(
        &mut self,
        window: i64,
        message: i64,
        wparam: i64,
        lparam: i64,
    ) -> Result<(), String> {
        #[repr(C)]
        struct ClientMessage {
            type_: c_int,
            serial: c_ulong,
            send_event: c_int,
            display: *mut c_void,
            window: c_ulong,
            message_type: c_ulong,
            format: c_int,
            l: [c_long; 5],
        }
        let display = self.connection()?;
        let mut event = ClientMessage {
            type_: 33,
            serial: 0,
            send_event: 1,
            display,
            window: window as c_ulong,
            message_type: message as c_ulong,
            format: 32,
            l: [wparam as c_long, lparam as c_long, 0, 0, 0],
        };
        let mask: c_long = (1 << 19) | (1 << 20);
        ffi::XSendEvent(
            display,
            window as c_ulong,
            0,
            mask,
            (&mut event as *mut ClientMessage).cast(),
        );
        ffi::XFlush(display);
        Ok(())
    }

    pub(super) fn atom_cache() -> &'static std::sync::Mutex<std::collections::HashMap<(usize, String), c_ulong>> {
        static CACHE: std::sync::OnceLock<
            std::sync::Mutex<std::collections::HashMap<(usize, String), c_ulong>>,
        > = std::sync::OnceLock::new();
        CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
    }

    pub(super) fn invalidate_atoms(display: *mut c_void) {
        let key = display as usize;
        if let Ok(mut guard) = Self::atom_cache().lock() {
            guard.retain(|(d, _), _| *d != key);
        }
    }

    pub(super) fn the_atom(display: *mut c_void, name: &str) -> c_ulong {
        let dkey = display as usize;
        if let Ok(guard) = Self::atom_cache().lock()
            && let Some(&atom) = guard.get(&(dkey, name.to_string()))
        {
            return atom;
        }
        let atom = if name.len() < 64 {
            let mut buf = [0u8; 64];
            buf[..name.len()].copy_from_slice(name.as_bytes());
            ffi::XInternAtom(display, buf.as_ptr().cast::<c_char>(), 0)
        } else {
            let mut bytes = name.as_bytes().to_vec();
            bytes.push(0);
            ffi::XInternAtom(display, bytes.as_ptr().cast::<c_char>(), 0)
        };
        if atom != 0
            && let Ok(mut guard) = Self::atom_cache().lock()
        {
            guard.insert((dkey, name.to_string()), atom);
        }
        atom
    }

    /// The window of the script that owns the clipboard of the session.
    ///
    /// WHY a window of its own: the owner of a selection is a WINDOW, and
    /// the root window of the screen is not one.
    pub(super) fn the_clipboard_window(&mut self, display: *mut c_void) -> Result<c_ulong, String> {
        if self.clipboard_window != 0 {
            return Ok(self.clipboard_window);
        }
        let root = ffi::XDefaultRootWindow(display);
        let window = ffi::XCreateSimpleWindow(display, root, 0, 0, 1, 1, 0, 0, 0);
        if window == 0 {
            return Err("the X server did not give a window to the script".to_string());
        }
        // The window is shown: the X server accepts the ownership of a
        // selection only from a VIEWABLE window, and it refuses an
        // unmapped one with a `BadWindow` -- the clipboard would then have
        // no owner at all, and every read of it would answer nothing.
        ffi::XMapWindow(display, window);
        ffi::XFlush(display);
        self.clipboard_window = window;
        Ok(window)
    }

    /// Answer a request of the clipboard, with the text the script owns.
    ///
    /// WHY the answer is sent and not left to the server: the owner of a
    /// selection is the client itself, and the client is this tree.
    pub(super) fn serve_the_selection(&mut self, display: *mut c_void, request: &XSelectionRequestEvent) {
        let Some(text) = self.clipboard_text.clone() else {
            return;
        };
        let utf8 = Self::the_atom(display, "UTF8_STRING");
        let targets = Self::the_atom(display, "TARGETS");
        let mut property = if request.property == 0 {
            request.target
        } else {
            request.property
        };
        if request.target == utf8 {
            let bytes = text.as_bytes();
            ffi::XChangeProperty(
                display,
                request.requestor,
                property,
                utf8,
                8,
                0,
                bytes.as_ptr().cast::<c_uchar>(),
                bytes.len() as c_int,
            );
        } else if request.target == targets {
            let mut list = [targets, utf8];
            ffi::XChangeProperty(
                display,
                request.requestor,
                property,
                4,
                32,
                0,
                list.as_mut_ptr().cast::<c_uchar>(),
                list.len() as c_int,
            );
        } else {
            // A target the script does not carry: the property is None,
            // and that is how an owner says "no".
            property = 0;
        }
        let notify = XSelectionEvent {
            kind: SELECTION_NOTIFY,
            serial: 0,
            send_event: 1,
            display,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property,
            time: request.time,
        };
        let mut raw = [0u64; EVENT_WORDS];
        unsafe {
            std::ptr::copy_nonoverlapping(
                (&notify as *const XSelectionEvent).cast::<u8>(),
                raw.as_mut_ptr().cast::<u8>(),
                std::mem::size_of::<XSelectionEvent>(),
            );
        }
        ffi::XSendEvent(
            display,
            request.requestor,
            0,
            0,
            raw.as_mut_ptr().cast::<c_void>(),
        );
        ffi::XFlush(display);
    }

    /// The text of a property of the window of the script.
    fn the_text_of_the_property(
        &self,
        display: *mut c_void,
        window: c_ulong,
        property: c_ulong,
    ) -> String {
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut items: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut data: *mut c_uchar = std::ptr::null_mut();
        let got = ffi::XGetWindowProperty(
            display,
            window,
            property,
            0,
            1_048_575,
            0,
            0,
            &mut actual_type,
            &mut actual_format,
            &mut items,
            &mut after,
            &mut data,
        );
        if got != 0 || data.is_null() {
            return String::new();
        }
        let length = match actual_format {
            8 => items as usize,
            16 => items as usize * 2,
            32 => items as usize * 4,
            _ => 0,
        };
        let bytes = unsafe { std::slice::from_raw_parts(data, length) };
        let text = String::from_utf8_lossy(bytes).into_owned();
        ffi::XFree(data.cast::<c_void>());
        text
    }

    /// The text of the clipboard of the session.
    fn read_the_clipboard(&mut self, display: *mut c_void) -> Result<String, String> {
        let window = self.the_clipboard_window(display)?;
        let clipboard = Self::the_atom(display, "CLIPBOARD");
        let utf8 = Self::the_atom(display, "UTF8_STRING");
        let property = Self::the_atom(display, "AHK_CLIPBOARD");
        // Nobody owns the clipboard: there is nothing to read, and that
        // is not a failure.
        if ffi::XGetSelectionOwner(display, clipboard) == 0 {
            return Ok(String::new());
        }
        ffi::XConvertSelection(display, clipboard, utf8, property, window, CURRENT_TIME);
        ffi::XFlush(display);
        // The owner answers with an EVENT, and the event arrives in the
        // queue of the connection: the wait is bounded, because a client
        // that never answers must not take the run with it.
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        loop {
            while ffi::XPending(display) > 0 {
                let mut event = [0u64; EVENT_WORDS];
                ffi::XNextEvent(display, event.as_mut_ptr().cast::<c_void>());
                let kind = event[0] as c_int;
                if kind == SELECTION_REQUEST {
                    let request = unsafe { &*(event.as_ptr().cast::<XSelectionRequestEvent>()) };
                    self.serve_the_selection(display, request);
                    continue;
                }
                if kind == SELECTION_NOTIFY {
                    let notify = unsafe { &*(event.as_ptr().cast::<XSelectionEvent>()) };
                    if notify.property == 0 {
                        // The owner refused the request.
                        return Ok(String::new());
                    }
                    return Ok(self.the_text_of_the_property(display, window, notify.property));
                }
                // The event is another one: a key of a hotkey of the
                // script is one of them, and the queue of the hotkeys
                // takes it even while the clipboard is read.
                self.take_the_key_event(&event);
            }
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Err("the owner of the clipboard did not answer in time".to_string())
    }
}
impl Clipboard for X11Desktop {
    /// The bytes of the memory of the process at an address.
    ///
    /// WHY the reason of the X11: the memory of the process is read
    /// through `/proc/self/mem`, and a FreeBSD has no `/proc` unless the
    /// procfs is mounted -- the reason of the box says that the machine
    /// has no `/proc` and not only that the read did not happen.
    fn read_memory(&mut self, address: i64, size: i64) -> Result<Vec<u8>, String> {
        match self.lab.read_memory(address, size) {
            Ok(bytes) => Ok(bytes),
            Err(reason) => {
                if std::path::Path::new("/proc/self/mem").exists() {
                    return Err(reason);
                }
                Err(format!(
                    "the memory of the process is read through /proc/self/mem, and this machine \
                     has no /proc: {reason}"
                ))
            }
        }
    }
    /// The text of the clipboard of the session.
    ///
    /// WHY the protocol of the selections: the clipboard of an X11
    /// session is a SELECTION, and it is asked of the window that owns
    /// it. The tree of the box uses `wl-paste`, and that speaks
    /// Wayland.
    fn clipboard_read(&mut self) -> Result<String, String> {
        let display = self.connection()?;
        self.read_the_clipboard(display)
    }

    /// Put a text in the clipboard of the session.
    ///
    /// WHY the script owns it: the owner of a selection is a WINDOW, and
    /// the script needs a window of its own to be one. The text is
    /// answered when another client asks for it.
    fn clipboard_write(&mut self, text: &str) -> Result<String, String> {
        let display = self.connection()?;
        let window = self.the_clipboard_window(display)?;
        let clipboard = Self::the_atom(display, "CLIPBOARD");
        self.clipboard_text = Some(text.to_string());
        let owned = ffi::XSetSelectionOwner(display, clipboard, window, CURRENT_TIME);
        ffi::XFlush(display);
        if owned == 0 {
            return Err("the X server did not accept the ownership of the clipboard".to_string());
        }
        Ok(format!("the clipboard of the session holds {text:?}"))
    }

    /// The whole clipboard of the session, in bytes.
    ///
    /// The clipboard of a Linux session carries text targets, and the
    /// "all formats" of the v2 is the bytes of that text: the tree of the
    /// box reads the clipboard the way the session holds it.
    fn clipboard_read_all(&mut self) -> Result<Vec<u8>, String> {
        self.lab.clipboard_read_all()
    }

    /// Put the bytes of every format back on the clipboard.
    fn clipboard_write_all(&mut self, data: &[u8]) -> Result<(), String> {
        self.lab.clipboard_write_all(data)
    }
}
impl Timers for X11Desktop {
    fn takes_over_timers(&mut self) -> bool {
        false
    }
}
impl Hotkeys for X11Desktop {
    /// The wait of an event of the keyboard.
    ///
    /// WHY the events are read here: the hotkeys that the X11 grabs are
    /// events of the display, and the events that are waiting are read
    /// before the wait begins.
    fn wait_for_event(&mut self, timeout: u64) -> Result<bool, String> {
        let display = self.connection()?;
        let start = std::time::Instant::now();
        loop {
            if ffi::XPending(display) > 0 {
                self.read_the_events(display);
                return Ok(true);
            }
            if !self.fired.is_empty() {
                return Ok(true);
            }
            if start.elapsed().as_millis() as u64 >= timeout {
                return Ok(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    /// The hotkeys of the script: the watcher of the keyboard of the
    /// machine answers for them, and the X11 takes the keys of them on a
    /// box that has no keyboard of its own to watch.
    fn register_hotkey(&mut self, name: &str) -> Result<String, String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.register_hotkey(name);
        }
        self.register_the_x11_hotkey(name)
    }
    fn register_hotkey_ex(&mut self, name: &str, _force_hook: bool) -> Result<String, String> {
        self.register_hotkey(name)
    }
    fn install_keybd_hook(&mut self, install: bool, _force: bool) -> Result<(), String> {
        let (kb, mouse) = self.input_hook_installed();
        if install {
            if !kb {
                let _ = self.input_hook_install(true, mouse);
            }
        } else if mouse {
            let _ = self.input_hook_uninstall();
            let _ = self.input_hook_install(false, true);
        } else if kb {
            let _ = self.input_hook_uninstall();
        }
        Ok(())
    }
    fn install_mouse_hook(&mut self, install: bool, _force: bool) -> Result<(), String> {
        let (kb, mouse) = self.input_hook_installed();
        if install {
            if !mouse {
                let _ = self.input_hook_install(kb, true);
            }
        } else if kb {
            let _ = self.input_hook_uninstall();
            let _ = self.input_hook_install(true, false);
        } else if mouse {
            let _ = self.input_hook_uninstall();
        }
        Ok(())
    }
    fn prior_key(&self) -> Option<String> {
        crate::hotkeys::prior_key()
    }
    fn unregister_hotkey(&mut self, name: &str) -> Result<String, String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.unregister_hotkey(name);
        }
        self.unregister_the_x11_hotkey(name)
    }
    /// The hotkeys that are registered: the ones of the watcher of the
    /// keyboard of the machine, and the ones that the X11 took when the
    /// box has no keyboard to watch.
    fn hotkeys(&mut self) -> Result<Vec<String>, String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.hotkeys();
        }
        let mut names: Vec<String> = self
            .hotkeys
            .iter()
            .map(|hotkey| hotkey.name.clone())
            .collect();
        names.extend(self.hook_state.hook_hotkeys.list());
        names.extend(self.hook_state.hotstrings.list());
        Ok(names)
    }
    /// The hotkey that was pressed since the last question.
    ///
    /// WHY the queue of the X11 comes first: the hotkeys of a box that
    /// has no keyboard to watch are the events of the display, and the
    /// watcher of the keyboard of the machine has nothing to say about
    /// them.
    fn fired_hotkey(&mut self) -> Result<Option<String>, String> {
        if let Ok(display) = self.connection() {
            self.read_the_events(display);
        }
        if let Some(name) = self.fired.pop_front() {
            return Ok(Some(name));
        }
        if !self.the_box_watches_its_own_keyboard() {
            // The keyboard of the box cannot be watched, and the queue of
            // the X11 is the whole of the answer.
            return Ok(None);
        }
        self.lab.fired_hotkey()
    }
}
impl Native for X11Desktop {
    fn prepare_native_call(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Option<Result<Box<dyn FnOnce(&mut ahk::dll::NativeCall) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure>>, ahk::dll::NativeFailure>> {
        self.lab.prepare_native_call(call)
    }

    fn prepare_native_call_at(
        &mut self,
        address: u64,
        call: &mut ahk::dll::NativeCall,
    ) -> Option<Result<Box<dyn FnOnce(&mut ahk::dll::NativeCall) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure>>, ahk::dll::NativeFailure>> {
        self.lab.prepare_native_call_at(address, call)
    }

    /// The call of a library: the raven answers for the libraries of
    /// Windows, and the machine answers for the ones of the machine.
    fn call_native(
        &mut self,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        self.lab.call_native(call)
    }

    /// A call to an address of the machine: the trampoline of the crate
    /// calls the place itself.
    fn call_native_at(
        &mut self,
        address: u64,
        call: &mut ahk::dll::NativeCall,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        self.lab.call_native_at(address, call)
    }

    /// Preload a library: the loader of the crate loads it.
    fn load_library(&mut self, name: &str) -> Result<(), String> {
        self.lab.load_library(name)
    }

    /// The box does not tell whether a library that is in the process
    /// carries a function; the `DynaCall` keeps the answer of the first
    /// call.
    fn the_function_of_a_library_is_found(
        &mut self,
        library: &str,
        function: &str,
    ) -> Result<bool, String> {
        self.lab
            .the_function_of_a_library_is_found(library, function)
    }

    fn the_bytes_of_the_memory(&mut self, address: u64, length: usize) -> Option<Vec<u8>> {
        self.lab.the_bytes_of_the_memory(address, length)
    }

    fn the_memory_is_written(&mut self, address: u64, bytes: &[u8]) -> bool {
        self.lab.the_memory_is_written(address, bytes)
    }

    /// `CallbackCreate`: the address of a trampoline of the pool of the
    /// runtime.
    fn create_callback(
        &mut self,
        func: &ahk::runtime::Value,
        param_count: usize,
    ) -> Result<u64, String> {
        self.lab.create_callback(func, param_count)
    }

    fn free_callback(&mut self, address: u64) {
        self.lab.free_callback(address);
    }

    /// The machine code of the AHK_H is not placed on this session: the
    /// box refuses it with its reason.
    fn the_code_is_placed(&mut self, bytes: &[u8]) -> Result<u64, String> {
        self.lab.the_code_is_placed(bytes)
    }
}
impl Com for X11Desktop {
    fn com_object_of_the_name(&mut self, name: &str) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_of_the_name(name)
    }
    fn com_object_of_the_class(
        &mut self,
        class: &str,
        interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_of_the_class(class, interface)
    }
    fn com_object_of_the_running(&mut self, class: &str) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_of_the_running(class)
    }
    fn com_object_of_the_dll(
        &mut self,
        module: u64,
        class: &str,
        interface: Option<&str>,
    ) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_of_the_dll(module, class, interface)
    }
    fn com_object_is_queried(
        &mut self,
        object: &ahk::desktop::ComObject,
        interface: &str,
    ) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_object_is_queried(object, interface)
    }
    fn com_type_of_the_object(
        &mut self,
        object: &ahk::desktop::ComObject,
        what: &str,
    ) -> Result<String, String> {
        self.lab.com_type_of_the_object(object, what)
    }
    fn com_member(
        &mut self,
        object: &ahk::desktop::ComObject,
        what: ahk::desktop::MemberWhat,
        name: &str,
        arguments: &[ahk::desktop::ComValue],
    ) -> Result<ahk::desktop::ComAnswer, String> {
        self.lab.com_member(object, what, name, arguments)
    }
    fn com_value_is_made(
        &mut self,
        kind: i64,
        value: ahk::desktop::ComValue,
    ) -> Result<ahk::desktop::ComObject, String> {
        self.lab.com_value_is_made(kind, value)
    }
    fn com_pointer_is_counted(&mut self, pointer: u64) -> Result<u64, String> {
        self.lab.com_pointer_is_counted(pointer)
    }
    fn com_pointer_is_released(&mut self, pointer: u64) -> Result<u64, String> {
        self.lab.com_pointer_is_released(pointer)
    }
    fn com_default_is_written(
        &mut self,
        object: &ahk::desktop::ComObject,
        value: ahk::desktop::ComValue,
    ) -> Result<(), String> {
        self.lab.com_default_is_written(object, value)
    }
    fn com_object_is_connected(
        &mut self,
        object: &ahk::desktop::ComObject,
        prefix: &str,
    ) -> Result<(), String> {
        self.lab.com_object_is_connected(object, prefix)
    }
    fn prepare_com_events_pump(&mut self, wait_ms: u64) -> Option<Box<dyn FnOnce()>> {
        self.lab.prepare_com_events_pump(wait_ms)
    }
    fn drain_com_events(&mut self) -> Vec<ahk::desktop::ComEvent> {
        self.lab.drain_com_events()
    }
    fn com_events_are_taken(&mut self, wait_ms: u64) -> Vec<ahk::desktop::ComEvent> {
        self.lab.com_events_are_taken(wait_ms)
    }
    fn com_enum_items(
        &mut self,
        object: &ahk::desktop::ComObject,
    ) -> Result<Option<Vec<(ahk::desktop::ComAnswer, i64)>>, String> {
        self.lab.com_enum_items(object)
    }
    /// The call of a method of the object, by its place in the table: the
    /// table of an object of the bus is the list of the methods of its
    /// interface, and the tree of the box asks the bus for it.
    fn com_method_is_called(
        &mut self,
        object: &ahk::desktop::ComObject,
        index: usize,
        arguments: &mut [ahk::dll::NativeArg],
        returns: ahk::dll::NativeType,
        failure_is_an_error: bool,
    ) -> Result<ahk::dll::NativeResult, ahk::dll::NativeFailure> {
        self.lab
            .com_method_is_called(object, index, arguments, returns, failure_is_an_error)
    }
}
impl Sound for X11Desktop {
    fn sound_control(
        &mut self,
        component: &str,
        control: &str,
        device: &str,
    ) -> Result<ahk::desktop::SoundControl, ahk::desktop::SoundFailure> {
        self.lab.sound_control(component, control, device)
    }
    fn sound_control_is_set(
        &mut self,
        component: &str,
        control: &str,
        value: f64,
        device: &str,
    ) -> Result<(), ahk::desktop::SoundFailure> {
        self.lab.sound_control_is_set(component, control, value, device)
    }
    fn sound_interface_of_the_device(&mut self, device: &str, interface: &str) -> Result<u64, String> {
        self.lab.sound_interface_of_the_device(device, interface)
    }
    /// The sound of the machine: `pactl` answers for the devices.
    fn sound_play(&mut self, path: &str) -> Result<String, String> {
        self.lab.sound_play(path)
    }
    /// The tone of the machine: the speaker of the box, which is not about
    /// X11 at all.
    fn sound_beep(&mut self, frequency: f64, duration_ms: u64) -> Result<String, String> {
        self.lab.sound_beep(frequency, duration_ms)
    }
    fn sound_device_named(&mut self, device: &str) -> Result<Option<String>, String> {
        self.lab.sound_device_named(device)
    }
    fn sound_device_names(&mut self) -> Result<(String, String), String> {
        self.lab.sound_device_names()
    }
    fn sound_volume(&mut self, device: &str, component: &str) -> Result<f64, String> {
        self.lab.sound_volume(device, component)
    }
    fn sound_set_volume(&mut self, device: &str, component: &str, volume: f64) -> Result<(), String> {
        self.lab.sound_set_volume(device, component, volume)
    }
    fn sound_muted(&mut self, device: &str, component: &str) -> Result<bool, String> {
        self.lab.sound_muted(device, component)
    }
    fn sound_set_muted(&mut self, device: &str, component: &str, muted: bool) -> Result<(), String> {
        self.lab.sound_set_muted(device, component, muted)
    }
}
/// The factory of the desktop of a worker on X11: the display opens
/// lazily, so the worker makes it on its own thread.
fn an_x11_desktop() -> Box<dyn ahk::desktop::Desktop> {
    Box::new(X11Desktop::new())
}

impl Machine for X11Desktop {
    fn shutdown(&mut self, flags: i64) -> Result<(), String> {
        self.lab.shutdown(flags)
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
        crate::workers::create(an_x11_desktop, source, dialect, function, args, globals, shared)
    }

    fn start_a_thread_of_the_ahk_h(
        &mut self,
        thread: std::sync::Arc<ahk::h::threads::live::TheThread>,
        script: ahk::h::threads::live::TheScript,
        dialect: &'static str,
    ) -> Result<(), String> {
        crate::threads::start(an_x11_desktop, thread, script, dialect)
    }

    fn worker_thread_state(&mut self, id: u64) -> Result<ahk::desktop::WorkerState, String> {
        crate::workers::state(id)
    }

    fn worker_thread_list(&mut self) -> Result<Vec<(u64, String)>, String> {
        crate::workers::list()
    }

    fn drive_space(&mut self, path: &str) -> Result<Option<ahk::desktop::DriveSpace>, String> {
        crate::desktop::LabDesktop::new().drive_space(path)
    }
    fn drive_label(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_label(path)
    }
    fn drive_serial(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_serial(path)
    }
    fn drive_list(&mut self) -> Result<Vec<String>, String> {
        crate::desktop::LabDesktop::new().drive_list()
    }
    fn drive_status_cd(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_status_cd(path)
    }
    fn drive_eject(&mut self, path: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_eject(path)
    }
    fn drive_lock(&mut self, path: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_lock(path)
    }
    fn drive_unlock(&mut self, path: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_unlock(path)
    }
    fn drive_retract(&mut self, path: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_retract(path)
    }
    fn drive_set_label(&mut self, path: &str, label: &str) -> Result<(), String> {
        crate::desktop::LabDesktop::new().drive_set_label(path, label)
    }
    fn output_debug(&mut self, text: &str) -> Result<(), String> {
        // The debugger of the machine is the standard error of the process,
        // and the report of the runner is the standard output.
        eprintln!("{text}");
        Ok(())
    }
    fn drive(&mut self, path: &str) -> Result<Option<ahk::desktop::Drive>, String> {
        crate::drives::drive(path)
    }
    fn drive_type(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_type(path)
    }
    fn drive_status(&mut self, path: &str) -> Result<Option<String>, String> {
        crate::desktop::LabDesktop::new().drive_status(path)
    }
    fn icon_of_a_file(&mut self, path: &str, number: i64) -> Result<(), String> {
        self.lab.icon_of_a_file(path, number)
    }
    fn the_path_of_a_module(&mut self, name: &str) -> Result<String, String> {
        self.lab.the_path_of_a_module(name)
    }
    /// The code of the last error of the machine: the tree of the box reads
    /// the `errno` of the thread, and it is not about X11 at all.
    fn last_error(&mut self) -> Result<i64, String> {
        self.lab.last_error()
    }
    /// The error of the machine is told: the tree of the box writes the
    /// `errno` of the thread, and it is not about X11 at all.
    fn set_last_error(&mut self, code: i64) -> Result<(), String> {
        self.lab.set_last_error(code)
    }
    /// The text that the machine says about the code of an error: the tree
    /// of the box knows it, and it is not about X11 at all.
    fn the_text_of_an_error(&mut self, code: i64) -> Result<String, String> {
        self.lab.the_text_of_an_error(code)
    }
    /// The items of a key of the registry: the tree of the box reads the
    /// store of the user, and it is not about X11 at all.
    fn registry_enumerate(
        &mut self,
        key: &str,
        mode: &str,
        quiet: bool,
    ) -> Result<Vec<ahk::desktop::TheRegEntry>, String> {
        self.lab.registry_enumerate(key, mode, quiet)
    }
    /// The number of the thread of the script: the tree of the box asks
    /// the kernel of the machine, and it is not about X11 at all.
    fn the_current_thread_id(&mut self) -> Result<i64, String> {
        self.lab.the_current_thread_id()
    }
    /// The number of the thread that started the process: the tree of the
    /// box asks the kernel of the machine, and it is not about X11 at all.
    fn the_main_thread_id(&mut self) -> Result<i64, String> {
        self.lab.the_main_thread_id()
    }
    /// The handle of the module of the executable that runs the script:
    /// the box refuses it with its reason, and it is not about X11 at all.
    fn the_handle_of_the_module(&mut self) -> Result<i64, String> {
        self.lab.the_handle_of_the_module()
    }
    /// The cipher of the `CryptAES`: the box refuses it with its reason, and
    /// it is not about X11 at all.
    fn crypt_aes(
        &mut self,
        data: &mut Vec<u8>,
        password: &str,
        encrypt: bool,
        algorithm: u32,
    ) -> Result<Option<u32>, String> {
        self.lab.crypt_aes(data, password, encrypt, algorithm)
    }
    /// The module of the memory of the fork is a PE of Windows: the box
    /// refuses it with its reason, and it is not about X11 at all.
    fn memory_load_library(&mut self, _image: &[u8]) -> Result<i64, String> {
        self.lab.memory_load_library(_image)
    }
    /// The exports of a module of the memory are the exports of a PE of
    /// Windows: the box refuses them with its reason, and it is not about
    /// X11 at all.
    fn memory_get_proc_address(
        &mut self,
        module: i64,
        name: &str,
        ordinal: Option<u16>,
    ) -> Result<i64, String> {
        self.lab.memory_get_proc_address(module, name, ordinal)
    }
    /// The release of a module of the memory is the release of a PE of
    /// Windows: the box refuses it with its reason, and it is not about X11
    /// at all.
    fn memory_free_library(&mut self, module: i64) -> Result<(), String> {
        self.lab.memory_free_library(module)
    }
    /// The resources of a module of the memory are the resources of a PE of
    /// Windows: the box refuses them with its reason, and it is not about
    /// X11 at all.
    fn memory_find_resource(
        &mut self,
        module: i64,
        name: &ahk::desktop::TheNameOfAResource,
        kind: &ahk::desktop::TheNameOfAResource,
        language: Option<u16>,
    ) -> Result<i64, String> {
        self.lab.memory_find_resource(module, name, kind, language)
    }
    /// The measure of a resource of a module of the memory is the measure of
    /// a resource of a PE of Windows: the box refuses it with its reason,
    fn memory_size_of_resource(&mut self, module: i64, resource: i64) -> Result<u32, String> {
        self.lab.memory_size_of_resource(module, resource)
    }
    /// The reading of a resource of a module of the memory is the reading of
    /// a resource of a PE of Windows: the box refuses it with its reason,
    fn memory_load_resource(&mut self, module: i64, resource: i64) -> Result<i64, String> {
        self.lab.memory_load_resource(module, resource)
    }
    /// The strings of a module of the memory are the strings of a PE of
    /// Windows: the box refuses them with its reason, and it is not about
    /// X11 at all.
    fn memory_load_string(
        &mut self,
        module: i64,
        id: u32,
        language: Option<u16>,
    ) -> Result<String, String> {
        self.lab.memory_load_string(module, id, language)
    }
    /// The icon of the script in the tray: the tree of the box shows it,
    fn tray_of_the_script_is_shown(&mut self) -> Result<(), String> {
        self.lab.tray_of_the_script_is_shown()
    }
    fn tray_exit_was_asked(&mut self) -> bool {
        self.lab.tray_exit_was_asked()
    }
    fn tray_of_the_script_is_removed(&mut self) -> Result<(), String> {
        self.lab.tray_of_the_script_is_removed()
    }
    fn main_window_set_icon(&mut self, name: &str, number: i64) -> Result<(), String> {
        self.lab.main_window_set_icon(name, number)
    }
    /// The name of the user of the machine.
    fn user_name(&mut self) -> Result<String, String> {
        self.lab.user_name()
    }
    /// The name of the machine.
    fn computer_name(&mut self) -> Result<String, String> {
        self.lab.computer_name()
    }
    /// The shell of the user.
    fn shell(&mut self) -> Result<String, String> {
        self.lab.shell()
    }
    /// The folders of the machine.
    fn folders(&mut self) -> Result<ahk::desktop::Folders, String> {
        self.lab.folders()
    }
    /// The version of the system of the machine.
    fn os_version(&mut self) -> Result<String, String> {
        self.lab.os_version()
    }
    /// The language of the machine.
    fn language(&mut self) -> Result<String, String> {
        self.lab.language()
    }
    /// The system UI language identifier of the machine.
    fn system_language_id(&mut self) -> Result<u16, String> {
        self.lab.system_language_id()
    }
    /// Whether the machine is an administrator one.
    fn is_admin(&mut self) -> Result<bool, String> {
        self.lab.is_admin()
    }
    /// The times the machine has been idle.
    fn idle_times(&mut self) -> Result<ahk::desktop::Idle, String> {
        self.lab.idle_times()
    }
    /// The path of the program that runs the script.
    fn executable(&mut self) -> Result<String, String> {
        self.lab.executable()
    }
    /// The icon of the script in the tray of the session.
    fn tray_set_icon(&mut self, name: &str) -> Result<(), String> {
        self.lab.tray_set_icon(name)
    }
    /// The directory of the programs of the user.
    fn program_files(&mut self) -> Result<String, String> {
        self.lab.program_files()
    }
    /// The directory of the Windows of the machine.
    fn windows_directory(&mut self) -> Result<String, String> {
        self.lab.windows_directory()
    }
    /// The registry of the machine: the store of the box.
    fn registry_create_key(&mut self, key: &str) -> Result<(), String> {
        self.lab.registry_create_key(key)
    }
    fn registry_delete_key(&mut self, key: &str) -> Result<(), String> {
        self.lab.registry_delete_key(key)
    }
    fn registry_delete(&mut self, key: &str, name: &str) -> Result<(), String> {
        self.lab.registry_delete(key, name)
    }
    fn registry_write(
        &mut self,
        key: &str,
        name: &str,
        kind: &str,
        value: &str,
    ) -> Result<(), String> {
        self.lab.registry_write(key, name, kind, value)
    }
    fn registry_value(
        &mut self,
        key: &str,
        name: &str,
    ) -> Result<Option<(String, String)>, String> {
        self.lab.registry_value(key, name)
    }
}
impl Dialogs for X11Desktop {
    fn msg_box(&mut self, text: &str, title: &str, options: i64) -> Result<String, String> {
        self.lab.msg_box(text, title, options)
    }
    fn msg_box_with_the_timeout(
        &mut self,
        text: &str,
        title: &str,
        options: i64,
        timeout: Option<f64>,
    ) -> Result<String, String> {
        self.lab.msg_box_with_the_timeout(text, title, options, timeout)
    }
    /// A notification of the session: the box answers with
    /// `notify-send`, and the failure is the reason of the desktop.
    fn notify(&mut self, title: &str, text: &str) -> Result<(), String> {
        self.lab.notify(title, text)
    }
    /// The question of the user: `zenity` opens it on the display
    /// of the session.
    fn input_box(
        &mut self,
        prompt: &str,
        title: &str,
        options: &ahk::desktop::InputOptions,
        default: &str,
    ) -> Result<ahk::desktop::InputAnswer, String> {
        self.lab.input_box(prompt, title, options, default)
    }
    /// The choice of a file.
    fn file_select(
        &mut self,
        options: &ahk::desktop::FileOptions,
        root: &str,
        title: &str,
        filter: &str,
    ) -> Result<ahk::desktop::FileAnswer, String> {
        self.lab.file_select(options, root, title, filter)
    }
    /// The choice of a folder.
    fn dir_select(&mut self, starting: &str, options: i64, prompt: &str) -> Result<String, String> {
        self.lab.dir_select(starting, options, prompt)
    }
}
impl Network for X11Desktop {
    fn send_mail(&mut self, message: &ahk::desktop::MailMessage) -> Result<(), String> {
        self.lab.send_mail(message)
    }
    /// The download is the machine's, and the machine is the box.
    fn download(&mut self, url: &str, file: &str) -> Result<String, String> {
        self.lab.download(url, file)
    }

    fn ip_addresses(&mut self) -> Result<Vec<String>, String> {
        crate::network::ip_addresses()
    }
}
impl Pictures for X11Desktop {
    /// The picture of a file: the `png` crate reads it, and it is
    /// not about X11 at all.
    fn load_picture(
        &mut self,
        filename: &str,
        options: &ahk::desktop::PictureOptions,
    ) -> Result<Option<u32>, String> {
        self.lab.load_picture(filename, options)
    }
    /// The look for a picture on the screen: the capture is the
    /// X11 one (`XGetImage`), and the matching is the one of the box.
    fn image_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        image: &ahk::desktop::Image,
        options: &ahk::desktop::ImageOptions,
    ) -> Result<ahk::desktop::ImageSearch, String> {
        let picture = match crate::pictures::the_picture_of(&self.lab, image) {
            Ok(picture) => picture,
            Err(answer) => return Ok(answer),
        };
        let picture = crate::pictures::resized(picture, options.width, options.height);
        let (left, top, width, height) = crate::pictures::the_region(x1, y1, x2, y2);
        if width == 0 || height == 0 {
            return Ok(ahk::desktop::ImageSearch::NotFound);
        }
        let pixels = self.image_rgb(left, top, width as i64, height as i64)?;
        let screen = crate::pictures::Picture {
            pixels,
            width,
            height,
        };
        Ok(
            match crate::pictures::search_in(&picture, &screen, options) {
                Some((x, y)) => ahk::desktop::ImageSearch::Found(x + left, y + top),
                None => ahk::desktop::ImageSearch::NotFound,
            },
        )
    }
}
