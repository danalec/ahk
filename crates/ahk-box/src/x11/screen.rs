//! X11 `Screen` trait implementation, XGetImage pixel readout, and DPI helpers.

use std::ffi::{c_char, c_int, c_uchar, c_ulong, c_void};

use ahk::desktop::Screen;

use super::*;
use super::ffi;

// ---------------------------------------------------------------------------
// Pure helpers: no display, no library, no unsafe.
// ---------------------------------------------------------------------------

/// The LP64 byte offsets inside Xlib's `XImage` that this backend reads.
///
/// WHY: `XGetPixel` is a macro, so pixels have to be read from `data` by
/// hand. The offsets come from a `#[repr(C)]` mirror of Xlib's header rather
/// than from literals, so a target whose `unsigned long` is four bytes gets
/// its own correct offsets for the mask fields. The first twelve fields are
/// `int`s on every ABI, which is what the compile-time assertions below fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XImageLayout {
    /// Offset of `int width`.
    pub width: usize,
    /// Offset of `int height`.
    pub height: usize,
    /// Offset of `char *data`.
    pub data: usize,
    /// Offset of `int byte_order`.
    pub byte_order: usize,
    /// Offset of `int depth`.
    pub depth: usize,
    /// Offset of `int bytes_per_line`.
    pub bytes_per_line: usize,
    /// Offset of `int bits_per_pixel`.
    pub bpp: usize,
    /// Offset of `unsigned long red_mask`.
    pub red_mask: usize,
    /// Offset of `unsigned long green_mask`.
    pub green_mask: usize,
    /// Offset of `unsigned long blue_mask`.
    pub blue_mask: usize,
}

/// The mirror of the leading fields of Xlib's `XImage`, used only for its
/// offsets. Xlib writes the whole struct; this mirror is never passed to it.
#[repr(C)]
#[allow(dead_code)]
struct XImageHeader {
    width: c_int,
    height: c_int,
    xoffset: c_int,
    format: c_int,
    data: *const c_char,
    byte_order: c_int,
    bitmap_unit: c_int,
    bitmap_bit_order: c_int,
    bitmap_pad: c_int,
    depth: c_int,
    bytes_per_line: c_int,
    bits_per_pixel: c_int,
    red_mask: c_ulong,
    green_mask: c_ulong,
    blue_mask: c_ulong,
}

const _: () = {
    assert!(std::mem::offset_of!(XImageHeader, width) == 0);
    assert!(std::mem::offset_of!(XImageHeader, height) == 4);
    assert!(std::mem::offset_of!(XImageHeader, data) == 16);
    assert!(
        std::mem::offset_of!(XImageHeader, depth)
            < std::mem::offset_of!(XImageHeader, bytes_per_line)
    );
    assert!(
        std::mem::offset_of!(XImageHeader, bytes_per_line)
            < std::mem::offset_of!(XImageHeader, bits_per_pixel)
    );
    assert!(
        std::mem::offset_of!(XImageHeader, bits_per_pixel)
            < std::mem::offset_of!(XImageHeader, red_mask)
    );
};

/// The byte offsets of the `XImage` fields the backend reads.
///
/// WHY: a pure function so callers can see the layout the FFI uses, and so
/// the unit test can pin the LP64 numbers without opening a display.
pub fn ximage_pixel_layout() -> XImageLayout {
    use std::mem::offset_of;
    XImageLayout {
        width: offset_of!(XImageHeader, width),
        height: offset_of!(XImageHeader, height),
        data: offset_of!(XImageHeader, data),
        byte_order: offset_of!(XImageHeader, byte_order),
        depth: offset_of!(XImageHeader, depth),
        bytes_per_line: offset_of!(XImageHeader, bytes_per_line),
        bpp: offset_of!(XImageHeader, bits_per_pixel),
        red_mask: offset_of!(XImageHeader, red_mask),
        green_mask: offset_of!(XImageHeader, green_mask),
        blue_mask: offset_of!(XImageHeader, blue_mask),
    }
}

// LP64 is not the same as a 64-bit pointer: Windows x86_64 is LLP64, where
// `unsigned long` is four bytes. These are the Xlib offsets on the two hosts
// this module is compiled for, where a 64-bit pointer means a 64-bit `long`.
#[cfg(all(
    target_pointer_width = "64",
    any(target_os = "linux", target_os = "freebsd")
))]
const _: () = {
    assert!(std::mem::offset_of!(XImageHeader, depth) == 40);
    assert!(std::mem::offset_of!(XImageHeader, bytes_per_line) == 44);
    assert!(std::mem::offset_of!(XImageHeader, bits_per_pixel) == 48);
    assert!(std::mem::offset_of!(XImageHeader, red_mask) == 56);
    assert!(std::mem::offset_of!(XImageHeader, green_mask) == 64);
    assert!(std::mem::offset_of!(XImageHeader, blue_mask) == 72);
};


impl Screen for X11Desktop {
    fn system_metric(&mut self, metric: i32) -> Option<i64> {
        let (w, h) = self.screen_size().unwrap_or((1920, 1080));
        let dpi = self.screen_dpi().unwrap_or(96);
        let mons = self.monitors().map(|m| m.len() as i64).unwrap_or(1).max(1);
        crate::desktop::unix_system_metric(metric, w, h, dpi, mons)
    }

    fn monitor_work_area(
        &mut self,
        monitor: usize,
    ) -> Result<Option<(i64, i64, i64, i64)>, String> {
        // The `_NET_WORKAREA` of the root: four cardinals per monitor
        // (x, y, width, height), the area the panels do not take.
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let atom = Self::the_atom(display, "_NET_WORKAREA");
        if atom == 0 {
            return Ok(None);
        }
        let mut actual_type: c_ulong = 0;
        let mut actual_format: c_int = 0;
        let mut items: c_ulong = 0;
        let mut after: c_ulong = 0;
        let mut data: *mut c_uchar = std::ptr::null_mut();
        let got = ffi::XGetWindowProperty(
            display,
            root,
            atom,
            0,
            1024,
            0,
            0,
            &mut actual_type,
            &mut actual_format,
            &mut items,
            &mut after,
            &mut data,
        );
        if got != 0 || data.is_null() || actual_format != 32 {
            if !data.is_null() {
                ffi::XFree(data.cast());
            }
            return Ok(None);
        }
        let Some(index) = monitor.checked_sub(1) else {
            ffi::XFree(data.cast());
            return Ok(None);
        };
        let need = (index + 1) * 4;
        let answer = if (items as usize) >= need {
            let base = index * 4;
            let value = |at: usize| unsafe {
                std::ptr::read_unaligned(data.cast::<c_ulong>().add(at)) as i64
            };
            let x = value(base);
            let y = value(base + 1);
            let w = value(base + 2);
            let h = value(base + 3);
            Some((x, y, x + w, y + h))
        } else {
            None
        };
        ffi::XFree(data.cast());
        Ok(answer)
    }
    fn capture(
        &mut self,
        x: i64,
        y: i64,
        width: i64,
        height: i64,
        filename: &str,
    ) -> Result<String, String> {
        let (_, _, w, h) = rectangle(x, y, width, height)?;
        let rgb = self.image_rgb(x, y, width, height)?;
        let path = if filename.is_empty() {
            format!("ahk-x11-{}.png", millis())
        } else {
            filename.to_string()
        };
        let mut file = std::fs::File::create(&path)
            .map_err(|error| format!("the capture {path:?} cannot be written: {error}"))?;
        // The reader of the box writes the file too: one implementation of
        // the format, and the same CRC that a capture written here is read
        // with by the other backend.
        let picture = crate::picture::write_rgb(w as usize, h as usize, &rgb)
            .map_err(|reason| format!("the capture {path:?} cannot be written: {reason}"))?;
        std::io::Write::write_all(&mut file, &picture)
            .map_err(|error| format!("the capture {path:?} cannot be written: {error}"))?;
        Ok(path)
    }

    fn pixel(&mut self, x: i64, y: i64) -> Result<String, String> {
        let rgb = self.image_rgb(x, y, 1, 1)?;
        if rgb.len() < 3 {
            return Err("XGetImage answered no pixel".to_string());
        }
        Ok(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]))
    }

    /// The monitors of the session: the tree of the box reads them, and it
    /// is not about X11 at all.
    ///
    /// WHY the server answers too: the outputs of the screens of a box
    /// that has no compositor to publish them are in the RandR extension
    /// of the server, and a FreeBSD is such a box.
    fn monitors(&mut self) -> Result<Vec<ahk::desktop::Monitor>, String> {
        match self.lab.monitors() {
            Ok(monitors) => Ok(monitors),
            Err(reason) => match self.the_monitors_of_the_server() {
                Ok(monitors) => Ok(monitors
                    .into_iter()
                    .map(|monitor| monitor.monitor)
                    .collect()),
                Err(of_the_server) => Err(format!(
                    "{of_the_server}; the monitors of the box cannot be read either: {reason}"
                )),
            },
        }
    }

    /// The monitor that is the primary one: the tree of the box reads it,
    ///
    /// WHY the server answers too: the server says which of its monitors is
    /// the primary one, and the index is counted from one, the way the v2
    /// counts it.
    fn primary_monitor(&mut self) -> Result<usize, String> {
        match self.lab.primary_monitor() {
            Ok(index) => Ok(index),
            Err(reason) => {
                let monitors = self.the_monitors_of_the_server()?;
                if let Some(at) = monitors.iter().position(|monitor| monitor.primary) {
                    return Ok(at + 1);
                }
                match monitors.len() {
                    0 => Err(
                        "the server of the X11 published no monitor, and there is no primary one."
                            .to_string(),
                    ),
                    1 => Ok(1),
                    count => {
                        let display = self.connection()?;
                        let root = ffi::XDefaultRootWindow(display);
                        let primary = ffi::XRRGetOutputPrimary(display, root);
                        if primary == 0 {
                            Err(format!(
                                "the server of the X11 published {count} monitors, and it does not \
                                 say which one is the primary one: {reason}"
                            ))
                        } else {
                            Err(format!(
                                "the server of the X11 published {count} monitors, and the primary \
                                 one is the output {primary} of the server, which is not one of \
                                 the monitors that it published: {reason}"
                            ))
                        }
                    }
                }
            }
        }
    }

    /// The tick of a check box of the script: the tree of the box keeps it,
    fn gui_checked(&mut self, number: u64, setting: Option<bool>) -> Result<i64, String> {
        self.lab.gui_checked(number, setting)
    }

    fn screen_size(&mut self) -> Result<(i64, i64), String> {
        let display = self.connection()?;
        let root = ffi::XDefaultRootWindow(display);
        let mut attrs = [0u8; ATTRS_BYTES];
        if ffi::XGetWindowAttributes(display, root, attrs.as_mut_ptr().cast::<c_void>()) == 0 {
            return Err("XGetWindowAttributes failed on the root window".to_string());
        }
        // XWindowAttributes starts with `int x, y, width, height;`.
        let width = c_int::from_ne_bytes(attrs[8..12].try_into().expect("four bytes"));
        let height = c_int::from_ne_bytes(attrs[12..16].try_into().expect("four bytes"));
        if width <= 0 || height <= 0 {
            return Err("the X11 root window has no size".to_string());
        }
        Ok((width as i64, height as i64))
    }

    fn pixel_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        colour: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        let target = parse_colour(colour)?;
        let (left, top) = (x1.min(x2), y1.min(y2));
        let (right, bottom) = (x1.max(x2), y1.max(y2));
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width <= 0 || height <= 0 {
            return Ok(None);
        }
        let rgb = self.image_rgb(left, top, width, height)?;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let at = (y * width as usize + x) * 3;
                if at + 2 < rgb.len()
                    && rgb[at] == target[0]
                    && rgb[at + 1] == target[1]
                    && rgb[at + 2] == target[2]
                {
                    return Ok(Some((left + x as i64, top + y as i64)));
                }
            }
        }
        Ok(None)
    }
    /// Screen dots per inch: read directly from Xlib `XDisplayWidth`/`XDisplayWidthMM`
    /// so Linux X11 and FreeBSD X11 answer without requiring the Python/GTK helper.
    fn screen_dpi(&mut self) -> Result<i64, String> {
        if let Ok(display) = self.connection() {
            let screen = ffi::XDefaultScreen(display);
            let width_px = ffi::XDisplayWidth(display, screen);
            let width_mm = ffi::XDisplayWidthMM(display, screen);
            return Ok(dpi_from_screen_dimensions(width_px, width_mm));
        }
        self.lab.screen_dpi()
    }
    /// The text that a tip shows.
    fn tooltip_show(&mut self, text: &str, x: i64, y: i64) -> Result<i64, String> {
        self.lab.tooltip_show(text, x, y)
    }
    /// The place and the size of a window of the script.
    fn window_move(&mut self, x: i64, y: i64, width: i64, height: i64) -> Result<(), String> {
        self.lab.window_move(x, y, width, height)
    }
    /// The controls of the window of the script.
    fn gui_controls(&mut self) -> Result<String, String> {
        self.lab.gui_controls()
    }
    /// The text of every control of the window of the script.
    fn gui_all_text(&mut self) -> Result<String, String> {
        self.lab.gui_all_text()
    }
    /// The opacity of the window of the script.
    fn gui_opacity(&mut self, setting: Option<i64>) -> Result<Option<i64>, String> {
        self.lab.gui_opacity(setting)
    }
    /// The paste of a text into a control of the window of the script.
    fn gui_paste(&mut self, number: u64, text: &str) -> Result<(), String> {
        self.lab.gui_paste(number, text)
    }
}

/// Parse `#rrggbb`, `#rgb` or `rrggbb` into three bytes.
pub(super) fn parse_colour(colour: &str) -> Result<[u8; 3], String> {
    let text = colour
        .trim()
        .trim_start_matches('#')
        .trim_start_matches("0x");
    if !text.is_ascii() {
        return Err(format!("{colour:?} is not a colour: write it as #rrggbb"));
    }
    let byte = |part: &str| u8::from_str_radix(part, 16).map_err(|error| error.to_string());
    match text.len() {
        6 => Ok([byte(&text[0..2])?, byte(&text[2..4])?, byte(&text[4..6])?]),
        3 => Ok([
            byte(&text[0..1])? * 17,
            byte(&text[1..2])? * 17,
            byte(&text[2..3])? * 17,
        ]),
        _ => Err(format!("{colour:?} is not a colour: write it as #rrggbb")),
    }
}


/// Compute screen DPI from Xlib pixel width and physical millimeter width,
/// defaulting to 96 DPI when physical dimensions are unavailable or implausible.
pub(super) fn dpi_from_screen_dimensions(width_px: i32, width_mm: i32) -> i64 {
    if width_px <= 0 || width_mm <= 0 {
        return 96;
    }
    let raw = (width_px as f64 * 25.4 / width_mm as f64).round() as i64;
    if (48..=384).contains(&raw) {
        raw
    } else {
        96
    }
}

