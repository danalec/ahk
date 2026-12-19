//! A keyboard of our own, for the keys `ydotool type` cannot express.
//!
//! A port of `src/ahk/keyboard.py` from the archived Python implementation.
//!
//! `ydotool type` is exact, and it is enough for text: it types every
//! character once, in order. It cannot press Return, Backspace, Tab,
//! Escape, or any key with a modifier -- and on the lab box the
//! alternative is broken in a way that is worse than "not implemented":
//!
//! * `ydotool key "Return"` is a **silent no-op** on ydotool 1.x, which
//!   takes numeric keycodes and reads a name as zero.
//! * `ydotool key 28` presses the key but releases it late enough that
//!   the compositor's auto-repeat fires: one call for the letter `u`
//!   produced about a hundred and thirty `u`s and left the key held.
//! * `ydotool key 30:1` (ctrl+a) is not understood at all: the suffix is
//!   ignored and the bare key repeats instead.
//!
//! So the modifier-carrying and the named keys go through a device of our
//! own, the same way the pointer does: one uinput node that reports key
//! events, with an explicit keydown and an explicit keyup, a few
//! milliseconds apart. The compositor's auto-repeat only fires while a key
//! is *held*, and this device never holds one.
//!
//! Creating the device needs `/dev/uinput`, which is group-writable by
//! `input` on the box this targets, and no privileges beyond that. The
//! device is Linux-only: on another platform `Keyboard::open` says so
//! instead of pretending.

use std::fs::File;
use std::io::Write;
#[cfg(target_os = "linux")]
use std::os::unix::io::AsRawFd;
use std::time::Duration;

// -- the kernel ABI --------------------------------------------------------------

/// The numbers of the kernel ABI.
///
/// They are the same everywhere; only the calls are Linux-only, so the
/// module is compiled everywhere and the constants stay readable.
#[allow(dead_code)]
mod abi {
    pub const UINPUT_IOCTL_BASE: u8 = b'U';

    /// `_IO('U', n)`: dir<<30 | size<<16 | type<<8 | nr
    pub const fn io(nr: u8) -> u64 {
        ((UINPUT_IOCTL_BASE as u64) << 8) | nr as u64
    }

    /// `_IOW('U', n, size)`: the size is part of the request number.
    pub const fn iow(nr: u8, size: usize) -> u64 {
        (1u64 << 30) | ((size as u64) << 16) | ((UINPUT_IOCTL_BASE as u64) << 8) | nr as u64
    }

    pub const UI_SET_EVBIT: u64 = iow(100, 4);
    pub const UI_SET_KEYBIT: u64 = iow(101, 4);
    pub const UI_SET_RELBIT: u64 = iow(102, 4);
    pub const UI_SET_MSCBIT: u64 = iow(104, 4);
    pub const UI_DEV_SETUP: u64 = iow(3, 92);
    pub const UI_DEV_CREATE: u64 = io(1);

    pub const EV_SYN: u16 = 0x00;
    pub const EV_KEY: u16 = 0x01;
    pub const EV_REL: u16 = 0x02;
    pub const EV_MSC: u16 = 0x04;
    pub const SYN_REPORT: u16 = 0x00;

    pub const REL_X: u16 = 0x00;
    pub const REL_Y: u16 = 0x01;
    pub const REL_RY: u16 = 0x04;
    pub const REL_DIAL: u16 = 0x07;

    pub const MSC_TIMESTAMP: u16 = 0x01;
    pub const MSC_SCAN: u16 = 0x04;
}

#[allow(unused_imports)]
use abi::{
    EV_KEY, EV_MSC, EV_REL, EV_SYN, MSC_SCAN, MSC_TIMESTAMP, REL_DIAL, REL_RY, REL_X, REL_Y,
    SYN_REPORT, UI_DEV_CREATE, UI_DEV_SETUP, UI_SET_EVBIT, UI_SET_KEYBIT, UI_SET_MSCBIT,
    UI_SET_RELBIT,
};

/// How long a key stays down.
///
/// Long enough for the compositor to see the press, short enough that the
/// auto-repeat never starts: the kernel's repeat delay is half a second.
pub const KEY_HOLD: Duration = Duration::from_millis(20);

/// How long the gap between one key and the next is.
///
/// A client coalesces a burst of key events: a hundred backspaces that
/// arrive back to back are counted as a handful, not as a hundred.
/// Measured on the lab box, a client lost most of a burst of
/// 320 backspaces; with this gap between the release and the next press,
/// every one of them counts.
pub const KEY_GAP: Duration = Duration::from_millis(20);

/// How long the compositor needs to notice a freshly created device.
///
/// libinput enumerates it through udev, and a key pressed before that
/// lands on nothing. Measured on the lab box: four seconds is enough.
pub const ENUMERATION_WAIT: Duration = Duration::from_secs(4);

/// The device could not be created or driven.
#[derive(Debug)]
pub enum KeyboardError {
    NotLinux,
    CannotOpen(String),
    Ioctl(u64, String),
    Setup(String),
}

impl std::fmt::Display for KeyboardError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyboardError::NotLinux => {
                write!(
                    formatter,
                    "the keyboard is a Linux uinput device; this is not Linux"
                )
            }
            KeyboardError::CannotOpen(reason) => write!(
                formatter,
                "cannot open /dev/uinput: {reason}. The user needs to be in the `input` group."
            ),
            KeyboardError::Ioctl(request, reason) => {
                write!(formatter, "ioctl 0x{request:x} failed: {reason}")
            }
            KeyboardError::Setup(reason) => write!(formatter, "UI_DEV_SETUP failed: {reason}"),
        }
    }
}

impl std::error::Error for KeyboardError {}

/// A keyboard that presses what it is told, once.
///
/// The device is created on construction and destroyed when the object is
/// dropped. Creating it twice is harmless: the kernel gives each node its
/// own event number, and the compositor picks up the new one by hotplug.
pub struct Keyboard {
    file: File,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    codes: Vec<u16>,
    /// The keys that this device is holding down right now.
    ///
    /// WHY they are remembered: the device of the tree is not the device
    /// that the watcher of the box reads, so the key that the script holds
    /// down is invisible to the watcher. The tree knows them, and the state
    /// of the keyboard is the state of the box AND the state of the keys
    /// that the tree itself holds.
    ///
    /// Measured on the binary of the v2.0.33: `Send "{F13 down}"` and then
    /// `GetKeyState("F13")` answers 1, and the mode "P" answers 1 as well
    /// -- the state of the system counts the key that the script injected.
    held: Vec<u16>,
}

impl Keyboard {
    /// Create the device and announce it to the compositor.
    pub fn open(codes: Vec<u16>) -> Result<Self, KeyboardError> {
        Self::open_named(codes, b"ahk keyboard")
    }

    /// Create a virtual pass-through keyboard announcing the full standard
    /// Linux `evdev` key range (`1..=248`), used by selective `InputHook`
    /// capture to forward non-suppressed keys while `EVIOCGRAB` is active.
    pub fn open_passthrough() -> Result<Self, KeyboardError> {
        let codes: Vec<u16> = (1..=248).collect();
        let kb = Self::open_named(codes, b"ahk passthrough")?;
        #[cfg(target_os = "linux")]
        std::thread::sleep(Duration::from_millis(50));
        Ok(kb)
    }

    fn open_named(codes: Vec<u16>, name: &[u8]) -> Result<Self, KeyboardError> {
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (codes, name);
            Err(KeyboardError::NotLinux)
        }
        #[cfg(target_os = "linux")]
        {
            let file = open_uinput()?;
            let keyboard = Self {
                file,
                codes,
                held: Vec::new(),
            };
            keyboard.configure_named(name)?;
            Ok(keyboard)
        }
    }

    /// Forward a raw `EV_KEY` transition (`value`: `0` = up, `1` = down, `2` = repeat)
    /// through the virtual keyboard, keeping `held` in sync so keys are released
    /// cleanly if capture ends or the device is dropped.
    pub fn emit_raw(&mut self, code: u16, value: i32) -> Result<(), KeyboardError> {
        match value {
            1 => self.down(code),
            0 => self.up(code),
            2 => self.emit(EV_KEY, code, 2),
            _ => Ok(()),
        }
    }

    /// Release every key currently held down on this virtual keyboard.
    pub fn release_all_held(&mut self) {
        let held = std::mem::take(&mut self.held);
        for code in held {
            let _ = self.emit(EV_KEY, code, 0);
        }
    }

    /// Press a key.
    ///
    /// The scan code goes first, the way a keyboard sends it: the
    /// compositor reads the key through the scan code, and a key that
    /// arrives without one is reported with the key code -1, which a
    /// client cannot use.
    pub fn down(&mut self, code: u16) -> Result<(), KeyboardError> {
        self.write(EV_MSC, MSC_SCAN, code as i32)?;
        self.emit(EV_KEY, code, 1)?;
        if !self.held.contains(&code) {
            self.held.push(code);
        }
        Ok(())
    }

    /// Release a key.
    pub fn up(&mut self, code: u16) -> Result<(), KeyboardError> {
        self.emit(EV_KEY, code, 0)?;
        self.held.retain(|held| *held != code);
        Ok(())
    }

    /// Whether this device is holding a key down.
    pub fn holds(&self, code: u16) -> bool {
        self.held.contains(&code)
    }

    /// The keys that this device is holding down.
    pub fn held(&self) -> &[u16] {
        &self.held
    }

    /// Whether this device can report a key at all.
    ///
    /// WHY: the device announces the keys of a real keyboard, and the
    /// kernel refuses the codes that it does not announce: the key event
    /// arrives at the compositor with the key code -1, which a client
    /// cannot use. A key that the box does not have is a key that the
    /// script can hold, but not one that the machine receives.
    pub fn announces(&self, code: u16) -> bool {
        self.codes.contains(&code)
    }

    /// Press and release a key, once.
    pub fn tap(&mut self, code: u16) -> Result<(), KeyboardError> {
        self.down(code)?;
        std::thread::sleep(KEY_HOLD);
        self.up(code)?;
        std::thread::sleep(KEY_GAP);
        Ok(())
    }

    /// Press a key with modifiers held down around it.
    ///
    /// The modifiers go down first and up last, which is the order a
    /// keyboard delivers them in, and the whole thing is shorter than the
    /// auto-repeat delay so nothing repeats.
    pub fn tap_with_modifiers(
        &mut self,
        code: u16,
        modifiers: &[u16],
    ) -> Result<(), KeyboardError> {
        for modifier in modifiers {
            self.down(*modifier)?;
        }
        std::thread::sleep(KEY_HOLD);
        self.down(code)?;
        std::thread::sleep(KEY_HOLD);
        self.up(code)?;
        for modifier in modifiers.iter().rev() {
            self.up(*modifier)?;
        }
        std::thread::sleep(KEY_GAP);
        Ok(())
    }

    /// Type an arbitrary Unicode scalar value using the ISO 14755 sequence
    /// (`Ctrl+Shift+U`, hex codepoint digits, `Enter`), supported by GTK, Qt,
    /// Electron, Firefox, Chrome, IBus, and Wayland toolkits.
    pub fn tap_unicode(&mut self, ch: char) -> Result<(), KeyboardError> {
        for (code, mods) in unicode_input_sequence(ch) {
            if mods.is_empty() {
                self.tap(code)?;
            } else {
                self.tap_with_modifiers(code, &mods)?;
            }
        }
        Ok(())
    }

    /// The sync event that closes a frame.
    pub fn sync(&mut self) -> Result<(), KeyboardError> {
        self.emit(EV_SYN, SYN_REPORT, 0)
    }

    fn emit(&mut self, event_type: u16, code: u16, value: i32) -> Result<(), KeyboardError> {
        self.write(event_type, code, value)?;
        // The frame has to be closed. Without the SYN_REPORT the event
        // sits in the compositor's buffer and is never delivered: the
        // keyboard is alive, the device is enumerated, and nothing the
        // client sends arrives.
        self.write(EV_SYN, SYN_REPORT, 0)
    }

    /// Write one event, without closing the frame.
    fn write(&mut self, event_type: u16, code: u16, value: i32) -> Result<(), KeyboardError> {
        // struct input_event { struct timeval time; __u16 type; __u16 code; __s32 value; }
        // timeval is two longs on 64-bit Linux, so the struct is 24 bytes.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let mut event = [0u8; 24];
        event[0..8].copy_from_slice(&(now.as_secs() as i64).to_ne_bytes());
        // The timeval's second field is MICROSECONDS. Nanoseconds there
        // are a thousand times too large, and the compositor sees an event
        // from the far future.
        event[8..16].copy_from_slice(&(now.subsec_micros() as i64).to_ne_bytes());
        event[16..18].copy_from_slice(&event_type.to_ne_bytes());
        event[18..20].copy_from_slice(&code.to_ne_bytes());
        event[20..24].copy_from_slice(&value.to_ne_bytes());
        self.file
            .write_all(&event)
            .map_err(|error| KeyboardError::Ioctl(0, error.to_string()))
    }

    #[cfg(target_os = "linux")]
    fn configure_named(&self, device_name: &[u8]) -> Result<(), KeyboardError> {
        let fd = self.file.as_raw_fd();
        self.ioctl(UI_SET_EVBIT, EV_KEY as crate::sys::Int)?;
        self.ioctl(UI_SET_EVBIT, EV_REL as crate::sys::Int)?;
        self.ioctl(UI_SET_EVBIT, EV_MSC as crate::sys::Int)?;
        self.ioctl(UI_SET_EVBIT, EV_SYN as crate::sys::Int)?;
        for code in &self.codes {
            self.ioctl(UI_SET_KEYBIT, *code as crate::sys::Int)?;
        }
        // The relative axes and the scan codes are what the working
        // `ydotool` device on this box announces. They are announced for
        // the same reason: libinput builds the keymap of a device from
        // what the device says it can do, and a keyboard that announces
        // nothing but keys is announced to libinput as a keyboard whose
        // keys it cannot map -- the key events arrive and are reported
        // with the key code -1, which a client cannot use.
        for code in [REL_X, REL_Y, REL_RY, REL_DIAL] {
            self.ioctl(UI_SET_RELBIT, code as crate::sys::Int)?;
        }
        for code in [MSC_SCAN, MSC_TIMESTAMP] {
            self.ioctl(UI_SET_MSCBIT, code as crate::sys::Int)?;
        }
        // struct uinput_setup { struct input_id id; char name[80]; __u32 ff_effects_max; }
        let mut setup = [0u8; 92];
        setup[0..2].copy_from_slice(&0x06u16.to_ne_bytes()); // BUS_VIRTUAL
        setup[2..4].copy_from_slice(&0x2333u16.to_ne_bytes()); // the ydotool vendor
        setup[4..6].copy_from_slice(&0x6666u16.to_ne_bytes()); // the ydotool product
        setup[6..8].copy_from_slice(&0x0001u16.to_ne_bytes());
        let len = device_name.len().min(79);
        setup[8..8 + len].copy_from_slice(&device_name[..len]);
        let result = unsafe { crate::sys::ioctl(fd, UI_DEV_SETUP, setup.as_ptr() as *mut _) };
        if result < 0 {
            return Err(KeyboardError::Setup(
                std::io::Error::last_os_error().to_string(),
            ));
        }
        self.ioctl(UI_DEV_CREATE, 0)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn ioctl(&self, request: u64, argument: crate::sys::Int) -> Result<(), KeyboardError> {
        let fd = self.file.as_raw_fd();
        let result = unsafe { crate::sys::ioctl_number(fd, request, argument) };
        if result < 0 {
            return Err(KeyboardError::Ioctl(
                request,
                std::io::Error::last_os_error().to_string(),
            ));
        }
        Ok(())
    }
}

/// The keys that the device holds are released when it goes away.
///
/// WHY: a key that the script holds down and never releases stays down in
/// the compositor when the script ends, and the machine is left with a key
/// pressed that nobody pressed. The official does the same: measured on the
/// binary of the v2.0.33, the script that sends `{F13 down}` and ends
/// leaves the key up -- the next script asks `GetKeyState("F13")` and the
/// answer is 0.
impl Drop for Keyboard {
    fn drop(&mut self) {
        let held = std::mem::take(&mut self.held);
        for code in held {
            let _ = self.emit(EV_KEY, code, 0);
        }
    }
}

/// Open the device file, with the flags the ioctls want.
#[cfg(target_os = "linux")]
fn open_uinput() -> Result<File, KeyboardError> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(crate::sys::O_NONBLOCK)
        .open("/dev/uinput")
        .map_err(|error| KeyboardError::CannotOpen(error.to_string()))
}

/// Build the Linux ISO 14755 (`Ctrl+Shift+U` + hex digits + `Enter`) `evdev`
/// keystroke sequence for an arbitrary Unicode scalar value.
pub fn unicode_input_sequence(ch: char) -> Vec<(u16, Vec<u16>)> {
    const KEY_LCTRL: u16 = 29;
    const KEY_LSHIFT: u16 = 42;
    const KEY_U: u16 = 22;
    const KEY_ENTER: u16 = 28;
    let mut seq = Vec::new();
    seq.push((KEY_U, vec![KEY_LCTRL, KEY_LSHIFT]));
    let hex = format!("{:x}", ch as u32);
    for digit in hex.chars() {
        let code = match digit {
            '0' => 11,
            '1' => 2,
            '2' => 3,
            '3' => 4,
            '4' => 5,
            '5' => 6,
            '6' => 7,
            '7' => 8,
            '8' => 9,
            '9' => 10,
            'a' => 30,
            'b' => 48,
            'c' => 46,
            'd' => 32,
            'e' => 18,
            'f' => 33,
            _ => continue,
        };
        seq.push((code, Vec::new()));
    }
    seq.push((KEY_ENTER, Vec::new()));
    seq
}

/// Read the state of a Linux joystick device (`/dev/input/js<N>`) for
/// `GetKeyState("Joy...")` / `GetKeyState("1Joy...")`.
///
/// Returns `Ok(String::new())` when no joystick exists at that 0-based index,
/// matching Windows `GetKeyState` parity.
pub fn joystick_state(joystick: &ahk::keys::TheJoystick) -> Result<String, String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = joystick;
        Ok(String::new())
    }
    #[cfg(target_os = "linux")]
    {
        use ahk::keys::TheJoystick;
        use std::fs::OpenOptions;
        use std::io::Read;
        use std::os::unix::fs::OpenOptionsExt;
        use std::os::unix::io::AsRawFd;

        let idx = match *joystick {
            TheJoystick::Button { joystick, .. }
            | TheJoystick::Axis { joystick, .. }
            | TheJoystick::Pov { joystick }
            | TheJoystick::Name { joystick }
            | TheJoystick::Buttons { joystick }
            | TheJoystick::Axes { joystick }
            | TheJoystick::Info { joystick } => joystick,
        };
        let path = format!("/dev/input/js{idx}");
        let Ok(mut file) = OpenOptions::new()
            .read(true)
            .custom_flags(crate::sys::O_NONBLOCK)
            .open(&path)
        else {
            return Ok(String::new());
        };

        let fd = file.as_raw_fd();
        let mut num_axes: u8 = 0;
        let mut num_buttons: u8 = 0;
        let mut name_buf = [0u8; 128];
        // JSIOCGAXES = _IOR('j', 0x11, u8)
        const JSIOCGAXES: u64 = 0x8001_6a11;
        // JSIOCGBUTTONS = _IOR('j', 0x12, u8)
        const JSIOCGBUTTONS: u64 = 0x8001_6a12;
        // JSIOCGNAME(128) = _IOR('j', 0x13, [u8; 128])
        const JSIOCGNAME_128: u64 = 0x8080_6a13;
        unsafe {
            let _ = crate::sys::ioctl(fd, JSIOCGAXES, (&mut num_axes as *mut u8).cast());
            let _ = crate::sys::ioctl(fd, JSIOCGBUTTONS, (&mut num_buttons as *mut u8).cast());
            let _ = crate::sys::ioctl(fd, JSIOCGNAME_128, name_buf.as_mut_ptr().cast());
        }

        // Drain queued initial/current `js_event` records (8 bytes each:
        // u32 time, i16 value, u8 type, u8 number).
        let mut axes = [0i16; 8];
        let mut buttons = 0u64;
        let mut buf = [0u8; 8 * 64];
        for _ in 0..8 {
            match file.read(&mut buf) {
                Ok(n) if n >= 8 => {
                    let (chunks, _) = buf[..n].as_chunks::<8>();
                    for chunk in chunks {
                        let value = i16::from_le_bytes([chunk[4], chunk[5]]);
                        let ev_type = chunk[6] & 0x7F;
                        let number = chunk[7] as usize;
                        if ev_type == 1 && number < 64 {
                            if value != 0 {
                                buttons |= 1u64 << number;
                            } else {
                                buttons &= !(1u64 << number);
                            }
                        } else if ev_type == 2 && number < axes.len() {
                            axes[number] = value;
                        }
                    }
                }
                _ => break,
            }
        }

        let norm = |raw: i16| -> String {
            let pct = ((f64::from(raw) + 32768.0) / 65535.0 * 100.0).clamp(0.0, 100.0);
            format!("{pct:.3}")
        };

        Ok(match *joystick {
            TheJoystick::Button { button, .. } => {
                let b = usize::from(button.saturating_sub(1));
                let down = b < 64 && (buttons & (1u64 << b)) != 0;
                if down { "1" } else { "0" }.to_string()
            }
            TheJoystick::Axis { axis, .. } => match axis {
                'x' => norm(axes[0]),
                'y' => norm(axes[1]),
                'z' => norm(axes[2]),
                'r' => norm(axes[3]),
                'u' => norm(axes[4]),
                'v' => norm(axes[5]),
                _ => String::new(),
            },
            TheJoystick::Pov { .. } => {
                let hx = axes[6];
                let hy = axes[7];
                if hx == 0 && hy == 0 {
                    "-1".to_string()
                } else {
                    let deg = match (hx.signum(), hy.signum()) {
                        (0, -1) => 0,
                        (1, -1) => 4500,
                        (1, 0) => 9000,
                        (1, 1) => 13500,
                        (0, 1) => 18000,
                        (-1, 1) => 22500,
                        (-1, 0) => 27000,
                        (-1, -1) => 31500,
                        _ => -1,
                    };
                    deg.to_string()
                }
            }
            TheJoystick::Name { .. } => {
                let end = name_buf
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(name_buf.len());
                String::from_utf8_lossy(&name_buf[..end]).into_owned()
            }
            TheJoystick::Buttons { .. } => num_buttons.to_string(),
            TheJoystick::Axes { .. } => num_axes.to_string(),
            TheJoystick::Info { .. } => {
                let mut s = String::new();
                if num_axes >= 3 {
                    s.push('Z');
                }
                if num_axes >= 4 {
                    s.push('R');
                }
                if num_axes >= 5 {
                    s.push('U');
                }
                if num_axes >= 6 {
                    s.push('V');
                }
                if num_axes >= 7 {
                    s.push('P');
                }
                s
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::unicode_input_sequence;

    #[test]
    fn unicode_input_sequence_emits_iso_14755_ctrl_shift_u_hex_enter() {
        // 'ç' = U+00E7 -> Ctrl+Shift+U, 'e'(18), '7'(8), Enter(28)
        let seq = unicode_input_sequence('ç');
        assert_eq!(
            seq,
            vec![
                (22, vec![29, 42]),
                (18, vec![]),
                (8, vec![]),
                (28, vec![]),
            ]
        );
        // '😀' = U+1F600 -> Ctrl+Shift+U, 1(2), f(33), 6(7), 0(11), 0(11), Enter(28)
        let emoji = unicode_input_sequence('😀');
        assert_eq!(emoji.len(), 7);
        assert_eq!(emoji[0], (22, vec![29, 42]));
        assert_eq!(emoji[6], (28, vec![]));
    }
}
