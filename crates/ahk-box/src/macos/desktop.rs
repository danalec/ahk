//! The machine of a Mac: the events it receives and the displays it has.
//!
//! The keyboard and the pointer of a Mac are not devices of our own -- the
//! uinput of the box does not exist here -- and are the events of the
//! CoreGraphics: the tree makes a `CGEvent` and posts it at the stream of
//! the machine. The person who started the process has to have given it the
//! Accessibility permission, and a process without it says so with the
//! reason of the machine and not with a false answer.
//!
//! The state of the events is kept here: the keys the script holds down and
//! the buttons it holds down are released when the desktop goes away, the
//! same way the box releases the keys of its device. A key that the person
//! pressed is read out of the state of the machine, and the one the script
//! holds is read out of the state we keep.

use ahk::desktop::Monitor;

use super::ffi as f;
use super::keys::{TheModifier, the_modifier_as_meant, the_modifiers_are_swapped};

/// The machine of the Mac of a run.
pub struct TheMachine {
    /// The source of the events the script makes. It is a CoreFoundation
    /// object, and it is released with it.
    source: f::CGEventSourceRef,
    /// The virtual keys the script holds down, in the order it pressed them.
    held: Vec<u16>,
    /// The buttons the script holds down.
    buttons: Vec<u32>,
}

impl TheMachine {
    /// Open the source of events of the machine.
    ///
    /// The source is the combined one: the state it reports holds the events
    /// of the person and the ones the tree posts, the way the official of
    /// v2 counts the key that a script holds down.
    pub fn new() -> Result<Self, String> {
        let source = unsafe { f::CGEventSourceCreate(f::STATE_COMBINED) };
        if source.is_null() {
            return Err("the events of the machine have no source".to_string());
        }
        Ok(Self {
            source,
            held: Vec::new(),
            buttons: Vec::new(),
        })
    }

    /// Why the tree cannot post an event when the person did not allow it.
    fn the_permission() -> String {
        "the events of a Mac need the Accessibility permission: give it to this process in \
         System Settings > Privacy & Security > Accessibility, and run the script again"
            .to_string()
    }

    /// Whether the person allowed the process to post events.
    fn is_trusted() -> bool {
        unsafe { f::AXIsProcessTrusted() != 0 }
    }

    /// The flags of the modifiers the script named.
    ///
    /// The tree sends the modifier the script wrote, by default, and
    /// `AHK_MAC_MODIFIERS=swap` says the script means the Mac: the Control
    /// of the script is then the Command of the machine and the Win of the
    /// script is its Control. The two are swapped and not merged, so every
    /// key of the Mac stays reachable from the script.
    fn the_flags_of(modifiers: &[String]) -> f::CGEventFlags {
        let swapped = the_modifiers_are_swapped();
        let mut flags = 0;
        for name in modifiers {
            let role = match name.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "^" | "leftctrl" | "rightctrl" => {
                    Some(TheModifier::Control)
                }
                "alt" | "option" | "!" | "leftalt" | "rightalt" => Some(TheModifier::Option),
                "shift" | "+" | "leftshift" | "rightshift" => Some(TheModifier::Shift),
                "win" | "meta" | "#" | "leftmeta" | "rightmeta" => Some(TheModifier::Command),
                _ => None,
            };
            let Some(role) = role else { continue };
            flags |= match the_modifier_as_meant(role, swapped) {
                TheModifier::Shift => f::FLAG_SHIFT,
                TheModifier::Control => f::FLAG_CONTROL,
                TheModifier::Option => f::FLAG_OPTION,
                TheModifier::Command => f::FLAG_COMMAND,
            };
        }
        flags
    }

    /// Post one event of a key, and let the system take it.
    fn post_a_key(&self, code: u16, down: bool, flags: f::CGEventFlags, text: Option<char>) {
        unsafe {
            let event = f::CGEventCreateKeyboardEvent(self.source, code, u8::from(down));
            if event.is_null() {
                return;
            }
            f::CGEventSetIntegerValueField(
                event,
                f::FIELD_EVENT_SOURCE_USER_DATA,
                f::AHK_SYNTHETIC_USER_DATA,
            );
            if flags != 0 {
                f::CGEventSetFlags(event, flags);
            }
            if let Some(character) = text {
                // The characters of the toolchain are written into a block
                // of two words: a character above the basic plane takes the
                // two of a surrogate pair, and the others take one.
                let mut letters = [0u16; 2];
                let used = character.encode_utf16(&mut letters).len();
                f::CGEventKeyboardSetUnicodeString(event, used as u64, letters.as_ptr());
            }
            f::CGEventPost(f::TAP_HID, event);
            f::CFRelease(event);
        }
    }

    /// Put a key down and leave it down.
    pub fn key_down(&mut self, name: &str) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        let code = super::keys::code_of(name)
            .ok_or_else(|| format!("the Mac has no key named {name:?}"))?;
        if !self.held.contains(&code) {
            self.held.push(code);
        }
        self.post_a_key(code, true, 0, None);
        Ok(format!("put the key {name} down"))
    }

    /// Let a key come up.
    pub fn key_up(&mut self, name: &str) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        let code = super::keys::code_of(name)
            .ok_or_else(|| format!("the Mac has no key named {name:?}"))?;
        self.held.retain(|held| *held != code);
        self.post_a_key(code, false, 0, None);
        Ok(format!("let the key {name} up"))
    }

    /// Press a key, with its modifiers, and let it come up again.
    pub fn press_key(&mut self, name: &str, modifiers: &[String]) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        let code = super::keys::code_of(name)
            .ok_or_else(|| format!("the Mac has no key named {name:?}"))?;
        let flags = Self::the_flags_of(modifiers);
        self.post_a_key(code, true, flags, None);
        std::thread::sleep(std::time::Duration::from_millis(
            crate::keyboard::KEY_HOLD.as_millis().try_into().unwrap_or(15),
        ));
        self.post_a_key(code, false, flags, None);
        Ok(format!("pressed {name}"))
    }

    /// Type a text, character by character.
    ///
    /// The character goes in the unicode string of the event, and not in a
    /// keycode: the layout of the person writes it, whatever keys they have.
    pub fn type_text(&mut self, text: &str) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        for character in text.chars() {
            self.post_a_key(0, true, 0, Some(character));
            self.post_a_key(0, false, 0, Some(character));
        }
        Ok(format!("typed {text:?}"))
    }

    /// Whether a key is down now.
    ///
    /// The state of the machine counts the keys of the person and the ones
    /// the tree posted with the combined source. The keys the tree is
    /// holding are counted as well, because a source that was not trusted
    /// cannot know them.
    pub fn key_is_down(&self, name: &str) -> Result<bool, String> {
        let code = super::keys::code_of(name)
            .ok_or_else(|| format!("the Mac has no key named {name:?}"))?;
        let down = unsafe { f::CGEventSourceKeyState(f::STATE_COMBINED, code) } != 0;
        Ok(down || self.held.contains(&code))
    }

    /// The names of the keys the script holds down.
    pub fn keys_down(&self) -> Result<Vec<String>, String> {
        Ok(self
            .held
            .iter()
            .filter_map(|code| super::keys::the_runtime_name_of(*code))
            .collect())
    }

    /// Put the pointer at a place.
    pub fn move_pointer(&mut self, x: i64, y: i64) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        let point = f::CGPoint {
            x: x as f64,
            y: y as f64,
        };
        let error = unsafe { f::CGWarpMouseCursorPosition(point) };
        if error != 0 {
            return Err(format!("the pointer did not move: CoreGraphics answered {error}"));
        }
        Ok(format!("moved the pointer to {x},{y}"))
    }

    /// Where the pointer is.
    pub fn mouse_position(&self) -> Result<(i64, i64), String> {
        unsafe {
            let event = f::CGEventCreate(self.source);
            if event.is_null() {
                return Err("the position of the pointer is not readable".to_string());
            }
            let point = f::CGEventGetLocation(event);
            f::CFRelease(event);
            Ok((point.x as i64, point.y as i64))
        }
    }

    /// The event of a button of the mouse at a place.
    fn a_button_event(&self, x: i64, y: i64, button: &str, down: bool, clicks: u32) -> f::CGEventRef {
        let (kind, number) = match button.to_ascii_lowercase().as_str() {
            "right" => {
                if down {
                    (f::RIGHT_MOUSE_DOWN, 1)
                } else {
                    (f::RIGHT_MOUSE_UP, 1)
                }
            }
            "middle" => {
                if down {
                    (f::OTHER_MOUSE_DOWN, 2)
                } else {
                    (f::OTHER_MOUSE_UP, 2)
                }
            }
            _ => {
                if down {
                    (f::LEFT_MOUSE_DOWN, 0)
                } else {
                    (f::LEFT_MOUSE_UP, 0)
                }
            }
        };
        unsafe {
            let event = f::CGEventCreateMouseEvent(
                self.source,
                kind,
                f::CGPoint {
                    x: x as f64,
                    y: y as f64,
                },
                number,
            );
            if !event.is_null() && clicks > 1 {
                f::CGEventSetIntegerValueField(event, f::FIELD_CLICK_STATE, clicks as i64);
            }
            event
        }
    }

    /// Click at a place.
    pub fn click(&mut self, x: i64, y: i64, button: &str, count: u32) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        let event = self.a_button_event(x, y, button, true, count);
        if event.is_null() {
            return Err("the click of the mouse has no event".to_string());
        }
        unsafe {
            f::CGEventPost(f::TAP_HID, event);
            f::CFRelease(event);
        }
        std::thread::sleep(std::time::Duration::from_millis(
            crate::pointer::PRESS_HOLD.as_millis().try_into().unwrap_or(10),
        ));
        let event = self.a_button_event(x, y, button, false, count);
        if event.is_null() {
            return Err("the click of the mouse has no event".to_string());
        }
        unsafe {
            f::CGEventPost(f::TAP_HID, event);
            f::CFRelease(event);
        }
        Ok(format!("clicked {button} at {x},{y}"))
    }

    /// Put a button down and leave it down.
    pub fn mouse_down(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        let (x, y) = self.place(x, y)?;
        let event = self.a_button_event(x, y, button, true, 1);
        if event.is_null() {
            return Err("the button of the mouse has no event".to_string());
        }
        unsafe {
            f::CGEventPost(f::TAP_HID, event);
            f::CFRelease(event);
        }
        self.buttons.push(Self::the_button_of(button));
        Ok(format!("put the {button} button down"))
    }

    /// Let a button come up.
    pub fn mouse_up(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        button: &str,
    ) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        let (x, y) = self.place(x, y)?;
        let event = self.a_button_event(x, y, button, false, 1);
        if event.is_null() {
            return Err("the button of the mouse has no event".to_string());
        }
        unsafe {
            f::CGEventPost(f::TAP_HID, event);
            f::CFRelease(event);
        }
        self.buttons.retain(|held| *held != Self::the_button_of(button));
        Ok(format!("let the {button} button up"))
    }

    /// Turn the wheel of the mouse.
    pub fn mouse_wheel(
        &mut self,
        x: Option<i64>,
        y: Option<i64>,
        direction: &str,
        amount: u32,
    ) -> Result<String, String> {
        if !Self::is_trusted() {
            return Err(Self::the_permission());
        }
        let (x, y) = self.place(x, y)?;
        unsafe {
            f::CGWarpMouseCursorPosition(f::CGPoint {
                x: x as f64,
                y: y as f64,
            });
        }
        // The wheels of the event are the vertical one and the horizontal
        // one, and the count says how many of them the event carries. A
        // wheel that turns to the side carries the vertical at zero: an
        // event with the vertical in it scrolls the window up while it
        // scrolls it to the side.
        let (wheels, vertical, horizontal) = match direction.to_ascii_lowercase().as_str() {
            "down" | "wheeldown" => (1, -(amount as i32), 0),
            "left" | "wheelleft" => (2, 0, -(amount as i32)),
            "right" | "wheelright" => (2, 0, amount as i32),
            _ => (1, amount as i32, 0),
        };
        unsafe {
            let event = if wheels == 2 {
                f::CGEventCreateScrollWheelEvent(
                    self.source,
                    f::SCROLL_LINE,
                    2,
                    vertical,
                    horizontal,
                )
            } else {
                f::CGEventCreateScrollWheelEvent(self.source, f::SCROLL_LINE, 1, vertical)
            };
            if event.is_null() {
                return Err("the wheel of the mouse has no event".to_string());
            }
            f::CGEventPost(f::TAP_HID, event);
            f::CFRelease(event);
        }
        Ok(format!("turned the wheel {direction} {amount} teeth"))
    }

    /// The place of a pointer action: the one given, or the one it is at.
    fn place(&self, x: Option<i64>, y: Option<i64>) -> Result<(i64, i64), String> {
        match (x, y) {
            (Some(x), Some(y)) => Ok((x, y)),
            _ => self.mouse_position(),
        }
    }

    fn the_button_of(button: &str) -> u32 {
        match button.to_ascii_lowercase().as_str() {
            "right" => 1,
            "middle" => 2,
            _ => 0,
        }
    }

    /// The monitors the machine has, as CoreGraphics lists them.
    ///
    /// The rectangle is in points, and the scale of each one is its own: the
    /// reading is the one of [`super::screen`].
    pub fn monitors(&self) -> Result<Vec<Monitor>, String> {
        super::screen::monitors()
    }

    /// Which of the monitors is the main one.
    pub fn primary_monitor(&self) -> Result<usize, String> {
        super::screen::primary_monitor()
    }

    /// The size of the main screen, in points.
    ///
    /// WHY points and not pixels: the windows and the pointer of a Mac live
    /// in points, and a screen of a high density has two pixels for every
    /// point of a side. A size in pixels would answer the double of the
    /// space where `MouseMove` and `WinGetPos` put things.
    pub fn screen_size(&self) -> Result<(i64, i64), String> {
        super::screen::screen_size()
    }

    /// The dots per inch of the main screen.
    pub fn screen_dpi(&self) -> Result<i64, String> {
        super::screen::screen_dpi()
    }

    /// How long the machine has been idle.
    ///
    /// The times come from the state of the devices of the person for the
    /// three readings of the machine, and from the combined state for the
    /// one that counts the events of the script too.
    pub fn idle_times(&self) -> ahk::desktop::Idle {
        // `kCGAnyInputEventType` is every kind of event at once.
        const ANY: u32 = u32::MAX;
        let since = |state: std::ffi::c_int, kind: u32| unsafe {
            f::CGEventSourceSecondsSinceLastEventType(state, kind)
        };
        let millis = |seconds: f64| (seconds.max(0.0) * 1000.0) as u64;
        ahk::desktop::Idle {
            any: millis(since(f::STATE_COMBINED, ANY)),
            physical: millis(since(f::STATE_HID, ANY)),
            keyboard: millis(since(f::STATE_HID, f::KEY_DOWN)),
            mouse: millis(since(f::STATE_HID, f::MOUSE_MOVED)),
        }
    }

    /// The virtual key of a lock key, and the reason when the Mac has no
    /// such key.
    fn the_lock_key(lock: &str) -> Result<u16, String> {
        super::keys::the_lock_code_of(lock)
            .ok_or_else(|| format!("the keyboard of a Mac has no {lock} key: only the Caps Lock is one."))
    }

    /// Whether a lock key is on.
    ///
    /// The state is read from the combined state: the lock that the script
    /// turned is the lock it reads back, the way the official does.
    pub fn lock_is_on(&self, lock: &str) -> Result<bool, String> {
        let code = Self::the_lock_key(lock)?;
        Ok(unsafe { f::CGEventSourceKeyState(f::STATE_COMBINED, code) } != 0)
    }

    /// The state of a lock light: `None` is a name that is not a lock of a
    /// keyboard, and a lock of a Mac is its own light.
    pub fn lock_light(&self, name: &str) -> Result<Option<bool>, String> {
        if super::keys::the_lock_code_of(name).is_none() {
            return Ok(None);
        }
        Ok(Some(self.lock_is_on(name)?))
    }

    /// Turn a lock key on or off.
    ///
    /// The key is sent only when the state is not the one that is wanted --
    /// a lock is a switch, and a key that is sent twice turns it back.
    pub fn set_lock(&mut self, lock: &str, on: bool) -> Result<(), String> {
        if self.lock_is_on(lock)? == on {
            return Ok(());
        }
        let code = Self::the_lock_key(lock)?;
        self.post_a_key(code, true, 0, None);
        self.post_a_key(code, false, 0, None);
        // The system turns the lock when the event goes through it, and the
        // state is what says that it did.
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            if self.lock_is_on(lock)? == on {
                return Ok(());
            }
        }
        Err(format!(
            "the Mac did not turn the {lock}: the key was sent, and the lock is still the one it \
             was."
        ))
    }

    /// Turn a lock light on or off, and say whether it is on now.
    pub fn set_lock_light(&mut self, name: &str, on: bool) -> Result<bool, String> {
        self.set_lock(name, on)?;
        self.lock_is_on(name)
    }

    /// Read the active macOS keyboard input source ID via Carbon Text Input
    /// Sources (e.g. `"com.apple.keylayout.US"` -> `"US"`).
    pub fn keyboard_layout_name(&self) -> Result<String, String> {
        unsafe {
            let source = f::TISCopyCurrentKeyboardInputSource();
            if source.is_null() {
                return Err("macOS reported no current keyboard input source".to_string());
            }
            let prop = f::TISGetInputSourceProperty(source, f::kTISPropertyInputSourceID);
            if prop.is_null() {
                f::CFRelease(source);
                return Err("the current macOS input source has no identifier".to_string());
            }
            let cf_str = prop.cast::<f::CFString>();
            let len = f::CFStringGetLength(cf_str);
            let mut units = vec![0u16; len.max(0) as usize];
            if len > 0 {
                f::CFStringGetCharacters(
                    cf_str,
                    f::CFRange {
                        location: 0,
                        length: len,
                    },
                    units.as_mut_ptr(),
                );
            }
            f::CFRelease(source);
            let id = String::from_utf16_lossy(&units);
            Ok(crate::macos::tools::the_layout_short_name(&id))
        }
    }
}

/// Query the current macOS pointer shape (`A_Cursor`) via AppKit `NSCursor`
/// (`currentSystemCursor`, falling back to `currentCursor`), comparing against
/// standard AppKit cursor singletons.
pub fn cursor_shape() -> Result<String, String> {
    unsafe {
        let cls = f::objc_getClass(c"NSCursor".as_ptr());
        if cls.is_null() {
            return Ok("Unknown".to_string());
        }
        let dispatch: unsafe extern "C" fn() = f::objc_msgSend;
        type Msg0 = unsafe extern "C" fn(f::ObjObject, f::ObjSelector) -> f::ObjObject;
        type MsgEq = unsafe extern "C" fn(f::ObjObject, f::ObjSelector, f::ObjObject) -> bool;
        let msg0: Msg0 = std::mem::transmute::<unsafe extern "C" fn(), Msg0>(dispatch);
        let msg_eq: MsgEq = std::mem::transmute::<unsafe extern "C" fn(), MsgEq>(dispatch);
        let sel_sys = f::sel_registerName(c"currentSystemCursor".as_ptr());
        let sel_cur = f::sel_registerName(c"currentCursor".as_ptr());
        let sel_is_equal = f::sel_registerName(c"isEqual:".as_ptr());

        let mut current = msg0(cls, sel_sys);
        if current.is_null() {
            current = msg0(cls, sel_cur);
        }
        if current.is_null() {
            return Ok("Unknown".to_string());
        }
        for &selector_name in crate::macos::tools::MACOS_CURSOR_SELECTORS {
            let Ok(c_sel) = std::ffi::CString::new(selector_name) else {
                continue;
            };
            let sel = f::sel_registerName(c_sel.as_ptr());
            let std_cursor = msg0(cls, sel);
            if !std_cursor.is_null()
                && (std_cursor == current || msg_eq(current, sel_is_equal, std_cursor))
            {
                return Ok(crate::macos::tools::cursor_shape_from_selector(selector_name).to_string());
            }
        }
        Ok("Unknown".to_string())
    }
}

impl Drop for TheMachine {
    fn drop(&mut self) {
        // A key or a button the script held must not be held after it ends:
        // the official releases them, and so does this desktop.
        for code in self.held.clone() {
            self.post_a_key(code, false, 0, None);
        }
        for number in self.buttons.clone() {
            unsafe {
                // `the_button_of` stores 0 = left, 1 = right, 2 = middle.
                let kind = match number {
                    1 => f::RIGHT_MOUSE_UP,
                    2 => f::OTHER_MOUSE_UP,
                    _ => f::LEFT_MOUSE_UP,
                };
                let event =
                    f::CGEventCreateMouseEvent(self.source, kind, f::CGPoint::default(), number);
                if !event.is_null() {
                    f::CGEventPost(f::TAP_HID, event);
                    f::CFRelease(event);
                }
            }
        }
        unsafe { f::CFRelease(self.source) };
    }
}

#[cfg(test)]
mod tests {
    /// The swap of `AHK_MAC_MODIFIERS` changes Control and Command only.
    #[test]
    fn the_swapping_of_the_modifiers_is_a_swap_and_not_a_merge() {
        use super::{TheModifier, the_modifier_as_meant};
        assert_eq!(
            the_modifier_as_meant(TheModifier::Control, true),
            TheModifier::Command
        );
        assert_eq!(
            the_modifier_as_meant(TheModifier::Command, true),
            TheModifier::Control
        );
        assert_eq!(
            the_modifier_as_meant(TheModifier::Option, true),
            TheModifier::Option
        );
    }
}
