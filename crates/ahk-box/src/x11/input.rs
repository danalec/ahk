//! X11 `Keyboard` and `Pointer` implementations driven through XTEST.

use std::ffi::{CString, c_int, c_uint, c_ulong, c_void};

use ahk::desktop::{Keyboard, Pointer};

use super::*;
use super::ffi;
use super::keymap::*;

impl Keyboard for X11Desktop {
    /// The layout of the keyboard of the session: the tree of the box reads
    /// the keymap of the server.
    fn keyboard_layout_name(&mut self) -> Result<String, String> {
        self.lab.keyboard_layout_name()
    }

    fn key_in_layout(&mut self, vk: u32, name: &str, _layout: &str) -> Result<(u32, u32), String> {
        // The keysym of the name (or the vk given), and the keycode the
        // current layout maps it to: the scan code of the key.
        let display = self.connection()?;
        let keysym = if !name.is_empty() {
            let c = CString::new(name).map_err(|error| error.to_string())?;
            ffi::XStringToKeysym(c.as_ptr())
        } else {
            vk as c_ulong
        };
        if keysym == 0 {
            return Err(format!("the key {name:?} is not in the layout"));
        }
        let keycode = ffi::XKeysymToKeycode(display, keysym);
        Ok((keysym as u32, keycode as u32))
    }

    fn lock_light(&mut self, name: &str) -> Result<Option<bool>, String> {
        // Read lock LED mask directly from the X server via `XGetKeyboardControl`
        // (bit 0 = CapsLock, bit 1 = NumLock, bit 2 = ScrollLock), which works
        // natively on both Linux X11 and FreeBSD X11 without `/sys/class/leds` or `xset`.
        let bit = match name.to_ascii_lowercase().as_str() {
            "capslock" | "caps" => Some(0u32),
            "numlock" | "num" => Some(1u32),
            "scrolllock" | "scroll" => Some(2u32),
            _ => None,
        };
        let Some(bit) = bit else {
            return Ok(None);
        };
        if let Ok(display) = self.connection() {
            let mut state = ffi::XKeyboardState {
                key_click_percent: 0,
                bell_percent: 0,
                bell_pitch: 0,
                bell_duration: 0,
                led_mask: 0,
                global_auto_repeat: 0,
                auto_repeats: [0; 32],
            };
            ffi::XGetKeyboardControl(display, &mut state);
            return Ok(Some((state.led_mask & (1 << bit)) != 0));
        }
        self.lab.lock_light(name)
    }

    fn set_lock_light(&mut self, name: &str, on: bool) -> Result<bool, String> {
        self.lab.set_lock_light(name, on)
    }
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        if text.is_empty() {
            return Ok(String::new());
        }
        let display = self.connection()?;
        let shift = self.keycode(display, "Shift_L")?;
        let mut typed = 0usize;
        for character in text.chars() {
            let (keysym, shifted) = character_stroke(character)
                .ok_or_else(|| format!("the X11 keyboard has no keysym for {character:?}"))?;
            let code = self.keycode(display, keysym)?;
            if shifted {
                ffi::XTestFakeKeyEvent(display, shift as c_uint, 1, 0);
            }
            ffi::XTestFakeKeyEvent(display, code as c_uint, 1, 0);
            ffi::XTestFakeKeyEvent(display, code as c_uint, 0, 0);
            if shifted {
                ffi::XTestFakeKeyEvent(display, shift as c_uint, 0, 0);
            }
            ffi::XFlush(display);
            typed += 1;
        }
        Ok(format!(
            "typed {typed} characters through XTEST on {}",
            display_name()
        ))
    }

    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        let display = self.connection()?;
        let main = self.named_keycode(display, name)?;
        let mut held = Vec::new();
        for modifier in modifiers {
            let code = self.named_keycode(display, modifier)?;
            ffi::XTestFakeKeyEvent(display, code as c_uint, 1, 0);
            held.push(code);
        }
        ffi::XFlush(display);
        ffi::XTestFakeKeyEvent(display, main as c_uint, 1, 0);
        ffi::XTestFakeKeyEvent(display, main as c_uint, 0, 0);
        for code in held.iter().rev() {
            ffi::XTestFakeKeyEvent(display, *code as c_uint, 0, 0);
        }
        ffi::XFlush(display);
        let spelling = if modifiers.is_empty() {
            name.to_string()
        } else {
            format!("{}+{name}", modifiers.join("+"))
        };
        Ok(format!("pressed {spelling} through XTEST"))
    }

    fn key_down(&mut self, name: &str) -> Result<String, String> {
        let display = self.connection()?;
        let code = self.named_keycode(display, name)?;
        ffi::XTestFakeKeyEvent(display, code as c_uint, 1, 0);
        ffi::XFlush(display);
        if !self.held.iter().any(|held| held.code == code) {
            self.held.push(HeldKey {
                code,
                name: the_name_of_the_key(name),
            });
        }
        Ok(format!("{name} is down (keycode {code})"))
    }

    fn key_up(&mut self, name: &str) -> Result<String, String> {
        let display = self.connection()?;
        let code = self.named_keycode(display, name)?;
        ffi::XTestFakeKeyEvent(display, code as c_uint, 0, 0);
        ffi::XFlush(display);
        self.held.retain(|held| held.code != code);
        Ok(format!("{name} is up (keycode {code})"))
    }

    /// Whether a key is down right now.
    ///
    /// The state of the system is the state of the physical keyboard AND
    /// the state of the keys that the tree itself holds down.
    ///
    /// WHY the two: the keyboard of the box is read from the kernel, and it
    /// is the truth about the keys that a person pressed. The keys that the
    /// tree presses with XTEST are the ones that the tree knows, because
    /// XTEST does not touch the state of the server: measured on the box
    /// (pod158c), the keymap that the server answers does not move when
    /// XTEST presses F1.
    ///
    /// The keymap of the server is the third reading, and it is the one that
    /// is left when the keyboard of the box cannot be read: the server
    /// keeps the keys that it received as real events. It is not the state
    /// of the machine under a Wayland session, where the compositor owns
    /// the physical keyboard, and a key that the server kept by mistake
    /// (the box has one: the compositor forwarded a press and never the
    /// release) is in it while the keyboard of the box says that the key is
    /// up.
    ///
    /// Measured on the binary of the v2.0.33: `Send "{F13 down}"` and then
    /// `GetKeyState("F13")` answers 1, and the mode "P" answers 1 as well
    /// -- the state of the system counts the key that the script injected.
    fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
        let display = self.connection()?;
        let code = self.named_keycode(display, name)?;
        // The key that the tree itself holds down.
        if self.held.iter().any(|held| held.code == code) {
            return Ok(true);
        }
        // The keyboard of the box: the truth about the keys that a person
        // pressed.
        match self.lab.key_is_down(name) {
            Ok(true) => Ok(true),
            Ok(false) => {
                // The keyboard of the box says that the key is up. A box
                // that cannot watch its own keyboard does not know it: the
                // keymap of the server is the reading that is left.
                if self.the_box_watches_its_own_keyboard() {
                    return Ok(false);
                }
                let keys = self.the_keys_that_are_down(display);
                Ok(keys[(code / 8) as usize] & (1u8 << (code % 8)) != 0)
            }
            Err(reason) => {
                // The keymap of the server is what is left.
                let keys = self.the_keys_that_are_down(display);
                if keys[(code / 8) as usize] & (1u8 << (code % 8)) != 0 {
                    return Ok(true);
                }
                if crate::desktop::wayland_session() {
                    Err(format!(
                        "the compositor of this session owns the physical keyboard, and it cannot \
                         be read: {reason}"
                    ))
                } else {
                    Ok(false)
                }
            }
        }
    }

    /// The keys that are down right now.
    ///
    /// The names are the ones of the runtime: the modifiers are "ctrl",
    /// "shift", "alt" and "win", and the rest is the name of the key in
    /// lower case.
    ///
    /// WHY the two readings: the keys that the tree pressed with XTEST are
    /// the ones that the tree holds, and the keys that a person pressed are
    /// the ones that the keyboard of the box has. The keymap of the server
    /// is the reading that is left when the keyboard of the box cannot be
    /// read.
    fn keys_down(&mut self) -> Result<Vec<String>, String> {
        let mut down = Vec::new();
        // The keys that the tree itself holds down.
        for held in &self.held {
            if !down.contains(&held.name) {
                down.push(held.name.clone());
            }
        }
        // The keyboard of the box.
        match self.lab.keys_down() {
            Ok(names) => {
                for name in names {
                    if !down.contains(&name) {
                        down.push(name);
                    }
                }
                Ok(down)
            }
            Err(reason) => {
                if crate::desktop::wayland_session() {
                    Err(format!(
                        "the compositor of this session owns the physical keyboard, and it cannot \
                         be read: {reason}"
                    ))
                } else {
                    // The keymap of the server is what is left.
                    let display = self.connection()?;
                    let keys = self.the_keys_that_are_down(display);
                    for (_name, code) in ahk::keys::EVDEV {
                        let Some(keysym) = keysym_of_the_code(*code) else {
                            continue;
                        };
                        let Ok(keycode) = self.keycode(display, keysym) else {
                            continue;
                        };
                        if keys[(keycode / 8) as usize] & (1u8 << (keycode % 8)) != 0 {
                            let name = crate::hotkeys::name_of(*code);
                            if !down.contains(&name) {
                                down.push(name);
                            }
                        }
                    }
                    Ok(down)
                }
            }
        }
    }

    fn lock_is_on(&mut self, lock: &str) -> Result<bool, String> {
        // On Linux with `/sys/class/leds`, read the kernel LED; otherwise
        // (FreeBSD X11, Xvfb, virtual keyboards) read the X server's LED mask
        // directly via `XGetKeyboardControl`.
        if let Ok(on) = crate::locks::is_on(lock) {
            return Ok(on);
        }
        match self.lock_light(lock)? {
            Some(on) => Ok(on),
            None => crate::locks::is_on(lock),
        }
    }

    fn set_lock(&mut self, lock: &str, on: bool) -> Result<(), String> {
        let now = self.lock_is_on(lock)?;
        if now == on {
            return Ok(());
        }
        self.press_key(lock, &[])?;
        // The server answers the key at the pace of its own frame, and the
        // LED is what says that it did.
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            if self.lock_is_on(lock)? == on {
                return Ok(());
            }
        }
        Err(format!(
            "the X server did not change the state of the {lock}: the key was sent, and the LED of \
             the key is still the one it was."
        ))
    }

    fn set_lock_always(&mut self, lock: &str, mode: Option<bool>) -> Result<(), String> {
        self.lab.set_lock_always(lock, mode)
    }

    fn supports_input_hook(&mut self) -> bool {
        self.lab.supports_input_hook() || ffi::available()
    }

    fn input_hook_install(&mut self, keyboard: bool, mouse: bool) -> Result<(), String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.input_hook_install(keyboard, mouse);
        }
        let display = self.connection()?;
        self.ensure_xi2_raw_events(display)?;
        if keyboard {
            self.hook_state.hook_keyboard = true;
        }
        if mouse {
            self.hook_state.hook_mouse = true;
        }
        Ok(())
    }

    fn input_hook_uninstall(&mut self) -> Result<(), String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.input_hook_uninstall();
        }
        if self.x11_keyboard_grabbed && !self.display.is_null() {
            ffi::XUngrabKeyboard(self.display, CURRENT_TIME);
            ffi::XFlush(self.display);
            self.x11_keyboard_grabbed = false;
        }
        self.hook_state.capture = crate::hotkeys::CaptureRules::default();
        self.hook_state.hook_keyboard = false;
        self.hook_state.hook_mouse = false;
        self.hook_state.hook_events.clear();
        Ok(())
    }

    fn input_hook_installed(&mut self) -> (bool, bool) {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.input_hook_installed();
        }
        (self.hook_state.hook_keyboard, self.hook_state.hook_mouse)
    }

    fn input_hook_poll(
        &mut self,
        timeout_ms: u64,
    ) -> Result<Vec<ahk::desktop::InputHookEvent>, String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.input_hook_poll(timeout_ms);
        }
        let display = self.connection()?;
        let start = std::time::Instant::now();
        loop {
            if ffi::XPending(display) > 0 {
                self.read_the_events(display);
            }
            if !self.hook_state.hook_events.is_empty() {
                return Ok(std::mem::take(&mut self.hook_state.hook_events));
            }
            if start.elapsed().as_millis() as u64 >= timeout_ms {
                return Ok(Vec::new());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn input_hook_capture(
        &mut self,
        visible_text: bool,
        visible_non_text: bool,
        suppressed: &str,
    ) -> Result<(), String> {
        if self.the_box_watches_its_own_keyboard() {
            return self
                .lab
                .input_hook_capture(visible_text, visible_non_text, suppressed);
        }
        self.hook_state
            .capture
            .update(visible_text, visible_non_text, suppressed);
        let display = self.connection()?;
        if self.hook_state.capture.needs_grab() {
            if !self.x11_keyboard_grabbed {
                let root = ffi::XDefaultRootWindow(display);
                self.select_the_events_of_the_hotkeys(display, true);
                let status = ffi::XGrabKeyboard(
                    display,
                    root,
                    0,
                    GRAB_MODE_ASYNC,
                    GRAB_MODE_ASYNC,
                    CURRENT_TIME,
                );
                ffi::XFlush(display);
                if status != 0 {
                    return Err(format!(
                        "XGrabKeyboard failed with status {status} while enabling selective InputHook capture"
                    ));
                }
                self.x11_keyboard_grabbed = true;
            }
        } else if self.x11_keyboard_grabbed {
            ffi::XUngrabKeyboard(display, CURRENT_TIME);
            ffi::XFlush(display);
            self.x11_keyboard_grabbed = false;
            self.hook_state.capture.clear_held();
        }
        Ok(())
    }

    fn send_play(
        &mut self,
        steps: &[ahk::desktop::PlayStep],
        delay_ms: i64,
        duration_ms: i64,
    ) -> Result<String, String> {
        let delay = delay_ms.max(0) as u64;
        let duration = duration_ms.max(0) as u64;
        let mut out = String::new();
        for step in steps {
            let said = match step {
                ahk::desktop::PlayStep::Text(t) => Keyboard::type_text(self, t)?,
                ahk::desktop::PlayStep::Key { name, modifiers } => {
                    if duration > 0 {
                        for m in modifiers {
                            let _ = Keyboard::key_down(self, m);
                        }
                        let _ = Keyboard::key_down(self, name)?;
                        std::thread::sleep(std::time::Duration::from_millis(duration));
                        let _ = Keyboard::key_up(self, name)?;
                        for m in modifiers.iter().rev() {
                            let _ = Keyboard::key_up(self, m);
                        }
                        format!("played {name}")
                    } else {
                        Keyboard::press_key(self, name, modifiers)?
                    }
                }
                ahk::desktop::PlayStep::Down(name) => Keyboard::key_down(self, name)?,
                ahk::desktop::PlayStep::Up(name) => Keyboard::key_up(self, name)?,
                ahk::desktop::PlayStep::Pause(millis) => {
                    if *millis > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(*millis));
                    }
                    String::new()
                }
            };
            out.push_str(&said);
            if delay > 0 {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
        }
        Ok(out)
    }

    fn block_input(&mut self, on: bool) -> Result<(), String> {
        if self.the_box_watches_its_own_keyboard() {
            return self.lab.block_input(on);
        }
        if std::env::var_os("AHK_DRY_RUN_BLOCK_INPUT").is_some() {
            return Ok(());
        }
        let display = self.connection()?;
        if on {
            let root = ffi::XDefaultRootWindow(display);
            let kb = ffi::XGrabKeyboard(
                display,
                root,
                0,
                GRAB_MODE_ASYNC,
                GRAB_MODE_ASYNC,
                CURRENT_TIME,
            );
            let ptr = ffi::XGrabPointer(
                display,
                root,
                0,
                0,
                GRAB_MODE_ASYNC,
                GRAB_MODE_ASYNC,
                0,
                0,
                CURRENT_TIME,
            );
            ffi::XFlush(display);
            if kb == 0 {
                self.x11_keyboard_grabbed = true;
            }
            if ptr == 0 {
                self.x11_pointer_grabbed = true;
            }
            if kb == 0 || ptr == 0 {
                return Ok(());
            }
            return Err(format!(
                "XGrabKeyboard/XGrabPointer failed (status {kb}/{ptr}) while enabling BlockInput"
            ));
        }
        if self.x11_pointer_grabbed {
            ffi::XUngrabPointer(display, CURRENT_TIME);
            self.x11_pointer_grabbed = false;
        }
        if self.x11_keyboard_grabbed && !self.hook_state.capture.needs_grab() {
            ffi::XUngrabKeyboard(display, CURRENT_TIME);
            self.x11_keyboard_grabbed = false;
        }
        ffi::XFlush(display);
        Ok(())
    }
    fn key_is_down_physical(&mut self, name: &str) -> Result<bool, String> {
        if self.the_box_watches_its_own_keyboard()
            && let Ok(down) = crate::hotkeys::key_is_down(name)
        {
            return Ok(down);
        }
        let display = self.connection()?;
        let code = self.named_keycode(display, name)?;
        let keys = self.the_keys_that_are_down(display);
        Ok(keys[(code / 8) as usize] & (1u8 << (code % 8)) != 0)
    }
    fn type_keys(&mut self, text: &str) -> Result<String, String> {
        self.type_text(text)
    }
    fn joystick_state(&mut self, joystick: &ahk::keys::TheJoystick) -> Result<String, String> {
        self.lab.joystick_state(joystick)
    }
}

impl Pointer for X11Desktop {
    fn cursor_shape(&mut self) -> Result<String, String> {
        let display = self.connection()?;
        let text = ffi::xlib::xfixes_cursor_name_on(display)?;
        // The name of the X server is the name of the font of the
        // cursor, and the dialect names the shape the way the Windows
        // does.
        match crate::desktop::the_shape_of_the_cursor(&text) {
                Some(shape) => Ok(shape.to_string()),
                None => {
                    #[cfg(target_os = "linux")]
                    if let Ok((x, y)) = self.mouse_position()
                        && let Ok(address) = crate::atspi::address()
                            && let Some(role) = crate::atspi::role_at(&address, x, y) {
                                return Ok(
                                    crate::wayland::bridge::cursor_shape_from_atspi_role(&role)
                                        .to_string(),
                                );
                            }
                    Err(crate::desktop::THE_X_SERVER_HAS_NO_NAME.to_string())
                }
        }
    }

    fn clip_cursor(&mut self, rect: Option<(i64, i64, i64, i64)>) -> Result<(), String> {
        let display = self.connection()?;
        let prev_win = self.clip_confine_window;
        if prev_win != 0 {
            ffi::XUngrabPointer(display, CURRENT_TIME);
            ffi::XDestroyWindow(display, prev_win);
            self.clip_confine_window = 0;
        }
        let Some((x, y, w, h)) = rect else {
            if prev_win == 0 {
                ffi::XUngrabPointer(display, CURRENT_TIME);
            }
            ffi::XFlush(display);
            return Ok(());
        };
        let root = ffi::XDefaultRootWindow(display);
        // InputOnly = 2, CopyFromParent visual = 0, depth 0.
        let win = ffi::XCreateWindow(
            display,
            root,
            x as c_int,
            y as c_int,
            w.max(1) as c_uint,
            h.max(1) as c_uint,
            0,
            0,
            2,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
        );
        if win == 0 {
            return Err("this desktop cannot confine the pointer".to_string());
        }
        ffi::XMapWindow(display, win);
        let status = ffi::XGrabPointer(
            display,
            root,
            0,
            0,
            GRAB_MODE_ASYNC,
            GRAB_MODE_ASYNC,
            win,
            0,
            CURRENT_TIME,
        );
        if status != 0 {
            ffi::XDestroyWindow(display, win);
            ffi::XFlush(display);
            return Err(format!("XGrabPointer failed with status {status}"));
        }
        self.clip_confine_window = win;
        ffi::XFlush(display);
        Ok(())
    }
    fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
        let (x, y) = position(x, y)?;
        let number =
            button_number(button).ok_or_else(|| format!("unknown X11 mouse button: {button:?}"))?;
        let display = self.connection()?;
        let times = count.max(1);
        // XTEST's motion takes a screen number; -1 means the current screen,
        // which is the one the pointer is on.
        ffi::XTestFakeMotionEvent(display, -1, x, y, 0);
        for index in 0..times {
            ffi::XTestFakeButtonEvent(display, number, 1, 0);
            ffi::XTestFakeButtonEvent(display, number, 0, 0);
            ffi::XFlush(display);
            if index + 1 < times {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
        }
        let suffix = if times == 1 {
            String::new()
        } else {
            format!(" {times} times")
        };
        Ok(format!(
            "clicked ({x}, {y}){suffix} with button {number} through XTEST"
        ))
    }

    fn mouse_wheel(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        direction: &str,
        amount: u32,
    ) -> Result<String, String> {
        // The wheel is buttons 4..7 of the X server: up, down, left, right.
        let number = match direction.to_lowercase().as_str() {
            "up" => 4,
            "down" => 5,
            "left" => 6,
            "right" => 7,
            _ => return Err(format!("unknown wheel direction: {direction:?}")),
        };
        let display = self.connection()?;
        if let (Some(x), Some(y)) = (x, y) {
            let (x, y) = position(x, y)?;
            ffi::XTestFakeMotionEvent(display, -1, x, y, 0);
        }
        let times = amount.max(1);
        for _ in 0..times {
            ffi::XTestFakeButtonEvent(display, number, 1, 0);
            ffi::XTestFakeButtonEvent(display, number, 0, 0);
        }
        ffi::XFlush(display);
        Ok(format!("turned the wheel {direction} {times} times through XTEST"))
    }

    fn mouse_down(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        let display = self.connection()?;
        self.press_button(display, x, y, button, 1)
    }

    fn mouse_up(&mut self, x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
        let display = self.connection()?;
        self.press_button(display, x, y, button, 0)
    }

    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        let (x, y) = position(x, y)?;
        let display = self.connection()?;
        ffi::XTestFakeMotionEvent(display, -1, x, y, 0);
        ffi::XFlush(display);
        Ok(format!("moved the pointer to ({x}, {y}) through XTEST"))
    }

    /// The speed of the pointer: the tree of the box keeps it, and it is not
    /// about X11 at all.
    fn set_mouse_speed(&mut self, speed: i64) -> Result<String, String> {
        self.lab.set_mouse_speed(speed)
    }

    fn set_mouse_delay(&mut self, delay: i64) -> Result<String, String> {
        self.lab.set_mouse_delay(delay)
    }

    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        // The X server knows where the pointer is, and it says it with
        // `XQueryPointer`: XTEST only WRITES places.
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let mut root_return: c_ulong = 0;
        let mut child_return: c_ulong = 0;
        let mut root_x: c_int = 0;
        let mut root_y: c_int = 0;
        let mut win_x: c_int = 0;
        let mut win_y: c_int = 0;
        let mut mask: c_uint = 0;
        let asked = ffi::XQueryPointer(
            display,
            root,
            &mut root_return,
            &mut child_return,
            &mut root_x,
            &mut root_y,
            &mut win_x,
            &mut win_y,
            &mut mask,
        );
        if asked == 0 {
            return Err("XQueryPointer answered nothing about the pointer".to_string());
        }
        Ok((root_x as i64, root_y as i64))
    }
}

impl X11Desktop {
    /// One half of a button press, with an optional move first.
    ///
    /// WHY: `mouse_down` and `mouse_up` share the move-then-button shape of
    /// the uinput backend, so the shape lives once here.
    pub(super) fn press_button(
        &mut self,
        display: *mut c_void,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
        is_press: c_int,
    ) -> Result<String, String> {
        let number =
            button_number(button).ok_or_else(|| format!("unknown X11 mouse button: {button:?}"))?;
        if let (Some(x), Some(y)) = (x, y) {
            let (x, y) = position(x, y)?;
            ffi::XTestFakeMotionEvent(display, -1, x, y, 0);
        }
        ffi::XTestFakeButtonEvent(display, number, is_press, 0);
        ffi::XFlush(display);
        let state = if is_press == 1 { "down" } else { "up" };
        Ok(format!("the {button} button is {state} through XTEST"))
    }
}

