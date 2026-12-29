//! `Keyboard`, `Pointer`, and `Screen` implementations for `LabDesktop`.

use super::*;

impl ahk::desktop::Keyboard for LabDesktop {
    fn keyboard_layout_name(&mut self) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.keyboard_layout_name()
        }
        #[cfg(not(target_os = "macos"))]
        {
            // `setxkbmap -query` works on both Linux X11/XWayland and FreeBSD X11
            // (when `x11/setxkbmap` is installed).
            match std::process::Command::new("setxkbmap").arg("-query").output() {
                Ok(output) if output.status.success() => {
                    let text = String::from_utf8_lossy(&output.stdout);
                    for line in text.lines() {
                        if let Some(rest) = line.strip_prefix("layout:") {
                            let first = rest.split(',').next().unwrap_or("").trim();
                            if !first.is_empty() {
                                return Ok(first.to_string());
                            }
                        }
                    }
                    Err("the keyboard layout of the session is not readable".to_string())
                }
                Ok(_) => Err("the keyboard layout of the session is not readable".to_string()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(
                    "reading the keyboard layout requires `setxkbmap`, which is not installed \
                     on this machine."
                        .to_string(),
                ),
                Err(error) => Err(error.to_string()),
            }
        }
    }

    /// The virtual key and the scan code of a key in a layout.
    ///
    /// The codes of a machine of Linux are the ones of the kernel, and they
    /// do not change with the layout: the layout changes the characters
    /// that the keys produce, and not the keys themselves. The tree
    /// answers the code of the key of its own table.
    fn key_in_layout(&mut self, vk: u32, name: &str, _layout: &str) -> Result<(u32, u32), String> {
        let code = if name.is_empty() {
            vk
        } else {
            resolve_name(name).map_err(|error| error.to_string())? as u32
        };
        Ok((code, code))
    }

    fn lock_light(&mut self, name: &str) -> Result<Option<bool>, String> {
        // On a Mac the lock is its own light: the Caps Lock is the one lock
        // the keyboard has.
        #[cfg(target_os = "macos")]
        {
            self.mac()?.lock_light(name)
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The LED mask of `xset q`: bit 0 Caps, bit 1 Num, bit 2 Scroll.
        let Some(bit) = the_lock_bit(name) else {
            return Ok(None);
        };
        let Ok(output) = std::process::Command::new("xset").arg("q").output() else {
            return Ok(None);
        };
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("LED mask:") {
                let mask = u32::from_str_radix(rest.trim(), 16).unwrap_or(0);
                return Ok(Some(mask & (1 << bit) != 0));
            }
        }
        Ok(None)
        }
    }

    fn set_lock_light(&mut self, name: &str, on: bool) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.set_lock_light(name, on)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let key = match name.to_lowercase().as_str() {
            "capslock" | "caps" => "Caps_Lock",
            "numlock" | "num" => "Num_Lock",
            "scrolllock" | "scroll" => "Scroll_Lock",
            _ => return Err(format!("unknown lock light: {name:?}")),
        };
        let current = self.lock_light(name)?.unwrap_or(false);
        if current != on {
            let _ = std::process::Command::new("xdotool")
                .arg("key")
                .arg("--clearmodifiers")
                .arg(key)
                .output();
        }
        Ok(on)
        }
    }
    fn type_text(&mut self, text: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.type_text(text) }
        #[cfg(not(target_os = "macos"))]
        {
        if text.is_empty() {
            return Ok(String::new());
        }
        // The text goes through the keyboard of our own, one key at a
        // time. It used to go through `ydotool type`, which was measured
        // to be exact -- but the daemon behind it is not on this box any
        // more (`/usr/bin/ydotoald` is gone from the disk and the process
        // that was still running has died), and `ydotool type` without a
        // daemon writes into a socket nobody is listening on and reports
        // nothing. Our own keyboard is here, and it works.
        let mut typed = 0usize;
        let keymap = crate::keymap::ActiveKeymap::detect();
        for character in text.chars() {
            let stroke = match character {
                '\n' => Some((28, false)),
                '\t' => Some((15, false)),
                other => keymap
                    .char_to_key(other)
                    .or_else(|| ahk::keys::character_stroke(other)),
            };
            if let Some((code, shift)) = stroke {
                let modifiers: Vec<u16> = if shift { vec![42] } else { Vec::new() };
                self.keyboard()
                    .map_err(|error| error.to_string())?
                    .tap_with_modifiers(code, &modifiers)
                    .map_err(|error| error.to_string())?;
            } else {
                // Non-ASCII / Unicode character (e.g. accented letters, dead-key
                // glyphs, symbols, emojis): try `wtype` on Wayland or `xdotool`
                // on X11/XWayland, then fall back to ISO 14755 Ctrl+Shift+U via
                // the uinput keyboard.
                let ch_str = character.to_string();
                let mut sent = false;
                if wayland_session()
                    && let Ok(st) = std::process::Command::new("wtype")
                        .args(["--", &ch_str])
                        .status()
                    {
                        sent = st.success();
                    }
                if !sent && std::env::var_os("DISPLAY").is_some()
                    && let Ok(st) = std::process::Command::new("xdotool")
                        .args(["type", "--clearmodifiers", "--", &ch_str])
                        .status()
                    {
                        sent = st.success();
                    }
                if !sent {
                    self.keyboard()
                        .map_err(|error| error.to_string())?
                        .tap_unicode(character)
                        .map_err(|error| error.to_string())?;
                }
            }
            typed += 1;
        }
        Ok(format!(
            "typed {typed} characters through the uinput keyboard"
        ))
            }
    }
    fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.press_key(name, modifiers) }
        #[cfg(not(target_os = "macos"))]
        {
        let code = resolve_name(name).map_err(|error| error.to_string())?;
        // The modifiers go down first and up last, around the key.
        //
        // They do arrive: measured on the lab box, with a
        // GTK client and a keyboard of our own, ctrl+a selected the text
        // of the field and the next key replaced it. (The note that
        // "a modifier never reaches the client" was measured with the
        // `ydotool` device, whose `key 30:1` is ignored -- a property
        // of that tool, not of the box.)
        let modifier_codes: Vec<u16> = modifiers
            .iter()
            .map(|modifier| resolve_name(modifier).map_err(|error| error.to_string()))
            .collect::<Result<Vec<u16>, String>>()?;
        if modifier_codes.is_empty() {
            self.keyboard()
                .map_err(|error| error.to_string())?
                .tap(code)
                .map_err(|error| error.to_string())?;
            return Ok(format!(
                "pressed {name} (code {code}) through the uinput keyboard"
            ));
        }
        self.keyboard()
            .map_err(|error| error.to_string())?
            .tap_with_modifiers(code, &modifier_codes)
            .map_err(|error| error.to_string())?;
        let names = modifiers.join("+");
        Ok(format!(
            "pressed {names}+{name} (code {code}) through the uinput keyboard"
        ))
            }
    }
    fn key_down(&mut self, name: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.key_down(name) }
        #[cfg(not(target_os = "macos"))]
        {
        let code = resolve_name(name).map_err(|error| error.to_string())?;
        let keyboard = self.keyboard().map_err(|error| error.to_string())?;
        keyboard.down(code).map_err(|error| error.to_string())?;
        // The device of the tree announces the keys of a real keyboard, and
        // the kernel refuses the codes that it does not announce: a key
        // that the box does not have is a key that the script holds, and
        // not one that the machine receives.
        if keyboard.announces(code) {
            Ok(format!("{name} is down (code {code})"))
        } else {
            Ok(format!(
                "{name} is down for the script (code {code}), and the keyboard of this box has \
                 no key for it: the machine does not receive it"
            ))
        }
            }
    }
    fn key_up(&mut self, name: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.key_up(name) }
        #[cfg(not(target_os = "macos"))]
        {
        let code = resolve_name(name).map_err(|error| error.to_string())?;
        self.keyboard()
            .map_err(|error| error.to_string())?
            .up(code)
            .map_err(|error| error.to_string())?;
        Ok(format!("{name} is up (code {code})"))
            }
    }
    /// Whether a key is down right now.
    ///
    /// The state of the system is the state of the physical keyboard AND
    /// the state of the keys that the tree itself holds down: the device of
    /// the tree is a device of its own, and the watcher of the box reads
    /// another one, so the key that the script injected is invisible to the
    /// watcher.
    ///
    /// Measured on the binary of the v2.0.33: `Send "{F13 down}"` and then
    /// `GetKeyState("F13")` answers 1, and the mode "P" answers 1 as well.
    fn key_is_down(&mut self, name: &str) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.key_is_down(name) }
        #[cfg(not(target_os = "macos"))]
        {
        let code = resolve_name(name).map_err(|error| error.to_string())?;
        // The keys that the tree holds are known without the watcher, and
        // they are the first answer: the watcher may not be able to open
        // the device of the box, and the key that the script holds is down
        // either way.
        //
        // The keyboard is NOT opened here: asking a question must not
        // create a device of its own.
        if self
            .keyboard
            .as_ref()
            .map(|keyboard| keyboard.holds(code))
            .unwrap_or(false)
        {
            return Ok(true);
        }
        crate::hotkeys::key_is_down(name)
            }
    }

    /// The keys that are down right now.
    ///
    /// The names are the ones of the runtime: the modifiers are "ctrl",
    /// "shift", "alt" and "win", and the rest is the name of the key in
    /// lower case.
    fn keys_down(&mut self) -> Result<Vec<String>, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.keys_down() }
        #[cfg(not(target_os = "macos"))]
        {
        let mut down = crate::hotkeys::keys_down()?;
        // The keys that the tree itself holds are down as well.
        let held: Vec<u16> = self
            .keyboard
            .as_ref()
            .map(|keyboard| keyboard.held().to_vec())
            .unwrap_or_default();
        for code in held {
            let name = crate::hotkeys::name_of(code);
            if !down.contains(&name) {
                down.push(name);
            }
        }
        Ok(down)
            }
    }
    fn lock_is_on(&mut self, lock: &str) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.lock_is_on(lock)
        }
        #[cfg(not(target_os = "macos"))]
        {
            crate::locks::is_on(lock)
        }
    }
    fn set_lock(&mut self, lock: &str, on: bool) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.set_lock(lock, on)
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The state of a lock key is the LED of the keyboard, and the key is
        // what turns it: measured on the box, the compositor
        // writes the LED when the key goes through it. The key is sent only
        // when the state is not the one that is wanted -- a keyboard that
        // sends the key it already is in would turn the state away from the
        // one that was asked for.
        let now = crate::locks::is_on(lock)?;
        if now == on {
            return Ok(());
        }
        self.press_key(lock, &[])?;
        // The compositor answers the key at the pace of its own frame, and
        // the LED is what says that it did: the wait is bounded, and a state
        // that did not arrive is the reason and not a silence.
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            if crate::locks::is_on(lock)? == on {
                return Ok(());
            }
        }
        Err(format!(
            "the compositor did not change the state of the {lock}: the key was sent, and the LED \
             of the key is still the one it was."
        ))
        }
    }

    fn set_lock_always(&mut self, lock: &str, mode: Option<bool>) -> Result<(), String> {
        let key = lock.trim().to_ascii_lowercase();
        match mode {
            Some(on) => {
                self.lock_always.insert(key, on);
                let _ = self.set_lock(lock, on);
            }
            None => {
                self.lock_always.remove(&key);
            }
        }
        Ok(())
    }

    fn supports_input_hook(&mut self) -> bool {
        cfg!(any(target_os = "linux", target_os = "macos"))
    }

    fn input_hook_install(&mut self, keyboard: bool, mouse: bool) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook.install(keyboard, mouse)
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook.install(keyboard, mouse)
        }
    }

    fn input_hook_uninstall(&mut self) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook.uninstall();
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook.uninstall();
            Ok(())
        }
    }

    fn input_hook_installed(&mut self) -> (bool, bool) {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook.installed()
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook.installed()
        }
    }

    fn input_hook_poll(
        &mut self,
        timeout_ms: u64,
    ) -> Result<Vec<ahk::desktop::InputHookEvent>, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook.poll(timeout_ms)
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook.poll(timeout_ms)
        }
    }

    /// Configure per-key `InputHook` capture (`VisibleText` / `VisibleNonText` /
    /// `KeyOpt("S")`): `CGEventTap` on macOS and `evdev` `EVIOCGRAB` + `/dev/uinput`
    /// selective pass-through on Linux (works identically on both X11 and Wayland).
    fn input_hook_capture(
        &mut self,
        visible_text: bool,
        visible_non_text: bool,
        suppressed: &str,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            self.mac_input_hook
                .set_capture(visible_text, visible_non_text, suppressed)
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_hook
                .set_capture(visible_text, visible_non_text, suppressed)
        }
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
                ahk::desktop::PlayStep::Text(t) => ahk::desktop::Keyboard::type_text(self, t)?,
                ahk::desktop::PlayStep::Key { name, modifiers } => {
                    if duration > 0 {
                        for m in modifiers {
                            let _ = ahk::desktop::Keyboard::key_down(self, m);
                        }
                        let _ = ahk::desktop::Keyboard::key_down(self, name)?;
                        std::thread::sleep(std::time::Duration::from_millis(duration));
                        let _ = ahk::desktop::Keyboard::key_up(self, name)?;
                        for m in modifiers.iter().rev() {
                            let _ = ahk::desktop::Keyboard::key_up(self, m);
                        }
                        format!("played {name}")
                    } else {
                        ahk::desktop::Keyboard::press_key(self, name, modifiers)?
                    }
                }
                ahk::desktop::PlayStep::Down(name) => ahk::desktop::Keyboard::key_down(self, name)?,
                ahk::desktop::PlayStep::Up(name) => ahk::desktop::Keyboard::key_up(self, name)?,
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
        #[cfg(target_os = "macos")]
        {
            if std::env::var_os("AHK_DRY_RUN_BLOCK_INPUT").is_some() {
                return Ok(());
            }
            if on {
                self.mac_input_hook.install(true, true)?;
                self.mac_input_hook.set_capture(false, false, "{All}")
            } else {
                self.mac_input_hook.uninstall();
                Ok(())
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.input_blocker.set_blocked(on)
        }
    }
    fn type_keys(&mut self, text: &str) -> Result<String, String> {
        self.type_text(text)
    }
    fn key_is_down_physical(&mut self, name: &str) -> Result<bool, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.key_is_down(name)
        }
        #[cfg(not(target_os = "macos"))]
        {
            match crate::hotkeys::key_is_down(name) {
                Ok(down) => Ok(down),
                Err(_) => self.key_is_down(name),
            }
        }
    }
    fn joystick_state(&mut self, joystick: &ahk::keys::TheJoystick) -> Result<String, String> {
        crate::keyboard::joystick_state(joystick)
    }
}

impl ahk::desktop::Pointer for LabDesktop {
    /// The wheel of the machine: the node of the pointer carries the two
    /// relative axes of it, and the compositor reads them the way it reads
    /// the ones of a mouse.
    fn mouse_wheel(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        direction: &str,
        amount: u32,
    ) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.mouse_wheel(x, y, direction, amount) }
        #[cfg(not(target_os = "macos"))]
        {
        if let (Some(x), Some(y)) = (x, y) {
            self.move_pointer(x, y)?;
        }
        self.pointer()
            .map_err(|error| error.to_string())?
            .wheel(direction, amount)
            .map_err(|error| error.to_string())?;
        Ok(String::new())
            }
    }

    fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            let (x, y) = self.clamp_pointer(x, y);
            self.mac()?.click(x, y, button, count)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let (x, y) = self.clamp_pointer(x, y);
        // The absolute pointer is the path that lands where it is aimed:
        // ydotool's device is relative, so its click lands wherever the
        // pointer happened to be.
        let size = self.pointer().map_err(|error| error.to_string())?.size();
        let count = count.max(1);
        for index in 0..count {
            self.pointer()
                .map_err(|error| error.to_string())?
                .click(x, y, button)
                .map_err(|error| error.to_string())?;
            if index + 1 < count {
                // The gap between the two clicks of a double click.
                std::thread::sleep(Duration::from_millis(60));
            }
        }
        let times = if count == 1 {
            String::new()
        } else {
            format!(" {count} times")
        };
        Ok(format!(
            "clicked ({x}, {y}){times} through the absolute pointer (screen {width}x{height})",
            width = size.0,
            height = size.1
        ))
            }
    }
    fn mouse_down(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            let (x, y) = self.clamp_the_place(x, y);
            self.mac()?.mouse_down(x, y, button)
        }
        #[cfg(not(target_os = "macos"))]
        {
        if let (Some(x), Some(y)) = (x, y) {
            let (x, y) = self.clamp_pointer(x, y);
            self.pointer()
                .map_err(|error| error.to_string())?
                .move_to(x, y)
                .map_err(|error| error.to_string())?;
            std::thread::sleep(PRESS_SETTLE);
        }
        self.pointer()
            .map_err(|error| error.to_string())?
            .button_down(button)
            .map_err(|error| error.to_string())?;
        Ok(format!("the {button} button is down"))
            }
    }
    fn mouse_up(&mut self, x: Option<i64>, y: Option<i64>, button: &str) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            let (x, y) = self.clamp_the_place(x, y);
            self.mac()?.mouse_up(x, y, button)
        }
        #[cfg(not(target_os = "macos"))]
        {
        if let (Some(x), Some(y)) = (x, y) {
            let (x, y) = self.clamp_pointer(x, y);
            self.pointer()
                .map_err(|error| error.to_string())?
                .move_to(x, y)
                .map_err(|error| error.to_string())?;
            std::thread::sleep(PRESS_SETTLE);
        }
        self.pointer()
            .map_err(|error| error.to_string())?
            .button_up(button)
            .map_err(|error| error.to_string())?;
        Ok(format!("the {button} button is up"))
            }
    }
    fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        #[cfg(target_os = "macos")]
        {
            let (x, y) = self.clamp_pointer(x, y);
            self.mac()?.move_pointer(x, y)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let (x, y) = self.clamp_pointer(x, y);
        self.pointer()
            .map_err(|error| error.to_string())?
            .move_to(x, y)
            .map_err(|error| error.to_string())?;
        Ok(format!("moved the pointer to ({x}, {y})"))
            }
    }
    fn mouse_position(&mut self) -> Result<(i64, i64), String> {
        #[cfg(target_os = "macos")]
        { self.mac()?.mouse_position() }
        #[cfg(not(target_os = "macos"))]
        {
        // The pointer this runtime drives is an absolute device, so its
        // position can be read back from the kernel. The physical mouse on
        // this box is a relative device, so *its* position cannot be read
        // at all: the number below is the position of the pointer this
        // tool controls, which is the pointer the compositor is showing.
        let read = match self.pointer() {
            Ok(pointer) => pointer.position().map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        match read {
            Ok(position) => Ok(position),
            Err(error) => {
                // The kernel would not answer: the event node of the
                // device had not been opened up to the group yet. The
                // position the runtime put the pointer at is still the
                // truth about what it did, and the report says which of
                // the two this is.
                let last = self
                    .pointer()
                    .map(|pointer| pointer.last_position())
                    .unwrap_or((0, 0));
                self.notes.push(format!(
                    "the kernel did not say where the pointer is ({error}); this is the position \
                     the runtime put it at"
                ));
                Ok(last)
            }
        }
            }
    }
    fn set_mouse_speed(&mut self, speed: i64) -> Result<String, String> {
        // The speed of v2 is the number of steps of a movement, and the
        // pointer of the box moves in steps.
        //
        // WHY the setting is kept on a Mac and not refused: the official of
        // the v2.0.33 keeps the setting and answers, and the `SendInput`
        // that the tree sends with ignores it -- the way the own
        // `MouseMove` of the v2 says ("Mouse speed (aSpeed) is ignored
        // for SendInput/Play mode"), (`source/keyboard_mouse.cpp`). The
        // tree of every host keeps it and answers, and a Mac is no
        // different.
        crate::pointer::set_speed(speed);
        Ok(format!("the speed of the pointer is {speed}"))
    }
    fn set_mouse_delay(&mut self, delay: i64) -> Result<String, String> {
        // WHY the setting is kept on a Mac and not refused: the official
        // keeps it and the `DoMouseDelay()` of the same source does
        // nothing in the `SendInput` mode.
        crate::pointer::set_delay(delay);
        Ok(format!("the delay of the pointer is {delay}ms"))
    }

    /// The shape of the pointer.
    ///
    /// WHY the refusal: the compositor of a Wayland session draws the
    /// pointer, and it does not publish the shape that it is drawing: the
    /// shape is a thing that a client asks for with the protocol of the
    /// cursor shape, and the session has no way to ask which one is on the
    /// screen. The X11 reads it with XFixes, and the box has no XFixes.
    fn cursor_shape(&mut self) -> Result<String, String> {
        // WHY the reason is the one of the X server: the XFixes of the
        // session answers the name of the cursor, and a server that has no
        // name for it says so -- and the backend of the X11 says the same.
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_some() {
            return match linux_xfixes_cursor_shape() {
                Ok(Some(shape)) => Ok(shape),
                Ok(None) => Err(THE_X_SERVER_HAS_NO_NAME.to_string()),
                Err(reason) => Err(reason),
            };
        }
        #[cfg(target_os = "macos")]
        {
            crate::macos::desktop::cursor_shape()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err("the compositor of this session does not publish the shape of the pointer: the shape \
                 is a thing that a client asks for, and the session cannot say which one is drawn."
                .to_string())
        }
    }

    /// Confine the pointer to a rectangle of the screen.
    ///
    /// WHY the refusal: a session of Wayland has no protocol that confines
    /// the pointer: the compositor owns the pointer, and a client cannot
    /// take it away from the others. The X11 confines it with a grab.
    fn clip_cursor(&mut self, rect: Option<(i64, i64, i64, i64)>) -> Result<(), String> {
        self.cursor_clip = rect;
        Ok(())
    }
}

impl ahk::desktop::Screen for LabDesktop {
    fn system_metric(&mut self, metric: i32) -> Option<i64> {
        let (w, h) = self.screen_size().unwrap_or((1920, 1080));
        let dpi = self.screen_dpi().unwrap_or(96);
        let mons = self.monitors().map(|m| m.len() as i64).unwrap_or(1).max(1);
        unix_system_metric(metric, w, h, dpi, mons)
    }

    // ---- screen_dpi
    fn screen_dpi(&mut self) -> Result<i64, String> {
        // On a Mac the scale is the one of the main display: the 96 of an
        // ordinary screen with the density of it applied.
        #[cfg(target_os = "macos")]
        {
            crate::macos::screen::screen_dpi()
        }
        #[cfg(not(target_os = "macos"))]
        {
        // The scale is a question for the toolkit, which is the helper's, and it
        // needs no window: the session's scale is the monitor's.
        if self.gui.is_none() {
            if ahk::dialogs::the_gui_is_headless() {
                self.gui = Some(crate::gui::TheWindow::open_headless());
            } else {
                let helper = the_helper_of_the_window()?;
                self.gui = Some(crate::gui::TheWindow::open(&helper)?);
            }
        }
        let window = self
            .gui
            .as_mut()
            .ok_or("the helper of the window did not start")?;
        let answer = window.send("{\"op\": \"scale\"}")?;
        let factor = the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the session gave no scale: {answer}"))?;
        // The toolkit answers the scale of the output as a factor -- one is the
        // ordinary one, two is the double-dense -- and v2 answers the dots per
        // inch, which is the 96 of the ordinary session with that factor put on
        // it.
        Ok(96 * factor)
        }
    }

    // ---- tooltip_show
    fn tooltip_show(&mut self, text: &str, x: i64, y: i64) -> Result<i64, String> {
        let command = format!(
            "{{\"op\": \"tooltip\", \"text\": {}, \"x\": {}, \"y\": {}}}",
            quoted(text),
            x,
            y
        );
        // A tooltip needs no window of the script, so it has a helper of its own
        // and is started the first time one is shown. Measured on the binary of
        // v2.0.19: showing one answers a number even with no Gui.
        if self.tooltip.is_none() {
            if ahk::dialogs::the_gui_is_headless() {
                self.tooltip = Some(crate::gui::TheWindow::open_headless());
            } else {
                let helper = the_helper_of_the_window()?;
                self.tooltip = Some(crate::gui::TheWindow::open(&helper)?);
            }
        }
        let window = self
            .tooltip
            .as_mut()
            .ok_or("the helper of the tooltip did not start")?;
        let said = window.send(&command)?;
        if !said.contains("\"ok\": true") {
            return Err(format!("the tooltip was not shown: {said}"));
        }
        the_number_in(&said, "\"value\": ").ok_or_else(|| "the tooltip gave no number".to_string())
    }

    // ---- window_move
    fn window_move(&mut self, x: i64, y: i64, width: i64, height: i64) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"window-move\", \"x\": {}, \"y\": {}, \"w\": {}, \"h\": {}}}",
            x, y, width, height
        );
        self.the_gui_says(&command).map(|_| ())
    }

    // ---- gui_controls
    fn gui_controls(&mut self) -> Result<String, String> {
        let answer = self.the_gui_says("{\"op\": \"controls\"}")?;
        Ok(the_text_in(&answer, "\"value\": ").unwrap_or_default())
    }

    // ---- gui_all_text
    fn gui_all_text(&mut self) -> Result<String, String> {
        let answer = self.the_gui_says("{\"op\": \"all-text\"}")?;
        Ok(the_text_in(&answer, "\"value\": ").unwrap_or_default())
    }

    // ---- gui_opacity
    fn gui_opacity(&mut self, setting: Option<i64>) -> Result<Option<i64>, String> {
        let command = match setting {
            Some(on) => format!("{{\"op\": \"opacity\", \"on\": {}}}", on),
            None => "{\"op\": \"opacity\"}".to_string(),
        };
        let answer = self.the_gui_says(&command)?;
        Ok(the_number_in(&answer, "\"value\": "))
    }

    // ---- gui_paste
    fn gui_paste(&mut self, number: u64, text: &str) -> Result<(), String> {
        let command = format!(
            "{{\"op\": \"paste\", \"id\": {}, \"text\": {}}}",
            number,
            quoted(text)
        );
        let answer = self.the_gui_says(&command)?;
        if answer.contains("\"ok\": true") {
            Ok(())
        } else {
            Err(format!("the text was not put into the control: {answer}"))
        }
    }

    fn capture(
        &mut self,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        filename: &str,
    ) -> Result<String, String> {
        // The capture of a Mac is the tool of the system, and it asks for
        // the permission of the recording of the screen first.
        #[cfg(target_os = "macos")]
        {
            crate::macos::screen::capture(x, y, width, height, filename)
        }
        #[cfg(not(target_os = "macos"))]
        {
        let name = if filename.is_empty() {
            format!("ahk-{}.png", millis())
        } else {
            filename.to_string()
        };
        let path = PathBuf::from(&name);
        #[cfg(target_os = "macos")]
        {
            // The tool of the system is `screencapture`, and the region is
            // the `-R` of it: the four numbers, and no space between them.
            // The `-x` is the silence: the capture of a screen has no sound.
            let region = format!("{x},{y},{width},{height}");
            let output = Command::new("screencapture")
                .arg("-x")
                .arg("-R")
                .arg(&region)
                .arg(&path)
                .output()
                .map_err(|error| format!("the screen could not be captured: {error}"))?;
            if !output.status.success() || !path.exists() {
                let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(if reason.is_empty() {
                    "the screen could not be captured: screencapture failed".to_string()
                } else {
                    format!("the screen could not be captured: {reason}")
                });
            }
            Ok(path.to_string_lossy().to_string())
        }
        #[cfg(not(target_os = "macos"))]
        {
            linux_capture_screen(&path, Some((x, y, width, height)))?;
            Ok(path.to_string_lossy().to_string())
        }
        }
    }
    fn screen_size(&mut self) -> Result<(i64, i64), String> {
        LabDesktop::screen_size(self).map_err(|error| error.to_string())
    }
    fn monitors(&mut self) -> Result<Vec<ahk::desktop::Monitor>, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.monitors()
        }
        #[cfg(not(target_os = "macos"))]
        {
            #[cfg(target_os = "linux")]
            {
                self.ensure_session_env();
                match self.wayland().and_then(|w| w.monitors()) {
                    Ok(list) if !list.is_empty() => Ok(list),
                    Ok(_) | Err(_) => {
                        if let Some(Ok(list)) = crate::wayland::compositor::list_monitors()
                            && !list.is_empty()
                        {
                            return Ok(list);
                        }
                        self.wayland()?.monitors()
                    }
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                Err(
                    "the monitors of this desktop are the outputs of a Wayland compositor, and \
                     this machine has none."
                        .to_string(),
                )
            }
        }
    }

    fn primary_monitor(&mut self) -> Result<usize, String> {
        #[cfg(target_os = "macos")]
        {
            self.mac()?.primary_monitor()
        }
        #[cfg(not(target_os = "macos"))]
        {
            #[cfg(target_os = "linux")]
            {
                let monitors = ahk::desktop::Screen::monitors(self)?;
                match monitors.len() {
                    0 => Err(
                        "the compositor published no monitor, so there is no primary one."
                            .to_string(),
                    ),
                    1 => Ok(1),
                    count => {
                        if let Some(idx) =
                            crate::wayland::compositor::primary_monitor_index(&monitors)
                        {
                            return Ok(idx);
                        }
                        Err(format!(
                            "the compositor published {count} monitors, and it does not say which \
                             one is the primary one."
                        ))
                    }
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                Err(
                    "the primary monitor of this desktop is one of the outputs of a Wayland \
                     compositor, and this machine has none."
                        .to_string(),
                )
            }
        }
    }
    fn pixel(&mut self, x: i64, y: i64) -> Result<String, String> {
        // A point of a Mac is read out of a capture of that point alone.
        #[cfg(target_os = "macos")]
        {
            crate::macos::screen::pixel(x, y)
        }
        #[cfg(not(target_os = "macos"))]
        {
            if let Some(pic) = grim_capture_rgb((x, y, 1, 1))
                && pic.pixels.len() >= 3
            {
                return Ok(format!(
                    "#{:02x}{:02x}{:02x}",
                    pic.pixels[0], pic.pixels[1], pic.pixels[2]
                ));
            }
            let path = self.capture(x, y, 1, 1, &format!("ahk-pixel-{}.png", millis()))?;
            let colour = read_pixel(&path)?;
            let _ = std::fs::remove_file(&path);
            Ok(colour)
        }
    }
    fn pixel_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        colour: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        // The search of a Mac reads the points of the region, and the first
        // of the colour is the one nearest the top left corner.
        #[cfg(target_os = "macos")]
        {
            crate::macos::screen::pixel_search(x1, y1, x2, y2, colour)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let target = parse_colour(colour)?;
            let (left, top) = (x1.min(x2), y1.min(y2));
            let (right, bottom) = (x1.max(x2), y1.max(y2));
            let width = right - left + 1;
            let height = bottom - top + 1;
            if width <= 0 || height <= 0 {
                return Ok(None);
            }
            if let Some(pic) = grim_capture_rgb((left, top, width, height)) {
                let found = search_rgb_pixel(&pic.pixels, pic.width, target);
                return Ok(found.map(|(x, y)| (x + left, y + top)));
            }
            let path = self.capture(
                left,
                top,
                width,
                height,
                &format!("ahk-search-{}.png", millis()),
            )?;
            let found = search_pixel(&path, target);
            let _ = std::fs::remove_file(&path);
            Ok(found.map(|(x, y)| (x + left, y + top)))
        }
    }

    // ---- gui_checked
    fn gui_checked(&mut self, number: u64, setting: Option<bool>) -> Result<i64, String> {
        let command = match setting {
            Some(on) => format!(
                "{{\"op\": \"checked\", \"id\": {}, \"on\": {}}}",
                number,
                if on { "true" } else { "false" }
            ),
            None => format!("{{\"op\": \"checked\", \"id\": {}}}", number),
        };
        let answer = self.the_gui_says(&command)?;
        the_number_in(&answer, "\"value\": ")
            .ok_or_else(|| format!("the check box of the script gave no tick: {answer}"))
    }

    /// The area of a monitor that panels do not take.
    ///
    /// Queries Hyprland (`hyprctl monitors -j` subtracting `reserved`), Sway
    /// (`swaymsg -t get_outputs`), or X11/XWayland `_NET_WORKAREA` when
    /// available; returns `Ok(None)` when the active compositor does not
    /// publish panel insets.
    fn monitor_work_area(
        &mut self,
        monitor: usize,
    ) -> Result<Option<(i64, i64, i64, i64)>, String> {
        #[cfg(target_os = "linux")]
        if let Some(area) = linux_monitor_work_area(monitor) {
            return Ok(Some(area));
        }
        let _ = monitor;
        self.notes.push(
            "the compositor of this session publishes the outputs and not the panels: the work \
             area of a monitor is not known."
                .to_string(),
        );
        Ok(None)
    }
}


