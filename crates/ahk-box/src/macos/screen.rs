//! The screen of a Mac: the capture of it, and the pixels of the capture.
//!
//! WHY `screencapture`: it is the tool of the system -- the one behind
//! Command-Shift-3 -- and it writes a PNG of a region of the screen. The tree
//! shells out to it the way the box shells out to `grim`, and the `png` of
//! the tree reads the file back.
//!
//! # Points and pixels
//!
//! The screen of a Mac has two spaces: the pixels of the display, and the
//! points where the windows and the pointer live. A screen of a high density
//! has two pixels for every point of a side -- four for every point -- and
//! the script speaks in points, the way `MouseMove` and `WinGetPos` do. The
//! capture is read back one point at a time: the pixel at the corner of each
//! point stands for the point, and a `PixelSearch` of a region of the script
//! answers a place in the space of the script.
//!
//! # The permission
//!
//! The capture goes through the permission of the recording of the screen.
//! Without it the tool still answers a file -- the desktop and the windows
//! of this process alone, and nothing of the other programs -- and a pixel
//! read out of it would be a pixel of the wallpaper where the script expects
//! a window. The tree asks for the permission before it captures, and it
//! refuses with the reason.
//!
//! Nothing here has run on a Mac.

use std::process::Command;

use ahk::desktop::Monitor;

use super::ffi as f;
use super::tools;

/// The next number of a capture of the process: two captures of the same
/// instant never share a file.
static THE_NEXT_CAPTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Whether the person allowed this process to record the screen, and the
/// reason when not.
pub fn the_person_allows_the_capture() -> Result<(), String> {
    if unsafe { f::CGPreflightScreenCaptureAccess() } != 0 {
        Ok(())
    } else {
        Err(
            "this process is not allowed to record the screen of macOS, and a capture shows \
             the desktop and the windows of this process alone: System Settings, Privacy & \
             Security, Screen Recording, and the program that runs the script has to be \
             allowed there."
                .to_string(),
        )
    }
}

/// A rectangle of the screen, in points. The place may be before the corner
/// of the main display -- a second display to the left of it is there -- and
/// the size is a whole number of points.
fn the_rectangle(x: i64, y: i64, width: i64, height: i64) -> Result<(i64, i64, i64, i64), String> {
    if width <= 0 || height <= 0 {
        return Err(format!(
            "the size of a capture of the screen is {width}x{height} points, and a capture has \
             at least one point of a side."
        ));
    }
    Ok((x, y, width, height))
}

/// Capture a region of the screen into a file of PNG, and answer the path.
///
/// An empty name asks for a file of the temporary folder of the machine.
pub fn capture(x: i64, y: i64, width: i64, height: i64, filename: &str) -> Result<String, String> {
    the_person_allows_the_capture()?;
    let (x, y, width, height) = the_rectangle(x, y, width, height)?;
    let path = if filename.is_empty() {
        let number = THE_NEXT_CAPTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        format!(
            "{}/ahk-mac-{}-{number}.png",
            std::env::temp_dir().to_string_lossy(),
            std::process::id()
        )
    } else {
        filename.to_string()
    };
    // `-x` is the silence: no sound of a camera, and no flash of the screen.
    // `-R` is the region, in points of the global display.
    let output = Command::new("screencapture")
        .arg("-x")
        .arg("-R")
        .arg(format!("{x},{y},{width},{height}"))
        .arg(&path)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "the screen cannot be captured: there is no `screencapture` on this machine, and \
                 a Mac has no other capture."
                    .to_string()
            } else {
                format!("the screen cannot be captured: {error}")
            }
        })?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if reason.is_empty() {
            format!(
                "the screen cannot be captured: screencapture answered {}",
                output.status.code().unwrap_or(-1)
            )
        } else {
            format!("the screen cannot be captured: {reason}")
        });
    }
    Ok(path)
}

/// The pixels of a region of the screen: the red, the green and the blue of
/// every point, one after the other.
pub fn the_pixels_of(x: i64, y: i64, width: i64, height: i64) -> Result<crate::pictures::Picture, String> {
    let path = capture(x, y, width, height, "")?;
    let read = crate::pictures::read(&path);
    let _ = std::fs::remove_file(&path);
    let picture = read?;
    let (width, height) = (width as usize, height as usize);
    // The pixels are a whole number for every point of a side, and the same
    // number on the two of them: a screen of a density that is not a whole
    // one is not a screen this reading knows.
    let scale = picture.width / width;
    if scale == 0 || picture.width % width != 0 || picture.height != height * scale {
        return Err(format!(
            "the capture of {width}x{height} points is {}x{} pixels, and the pixels are not a \
             whole number for every point of it.",
            picture.width, picture.height
        ));
    }
    if scale == 1 {
        return Ok(picture);
    }
    let mut pixels = Vec::with_capacity(width * height * 3);
    for row in 0..height {
        for column in 0..width {
            let at = (row * scale * picture.width + column * scale) * 3;
            pixels.extend_from_slice(&picture.pixels[at..at + 3]);
        }
    }
    Ok(crate::pictures::Picture {
        pixels,
        width,
        height,
    })
}

/// The colour of a point of the screen, as `#rrggbb`.
pub fn pixel(x: i64, y: i64) -> Result<String, String> {
    let picture = the_pixels_of(x, y, 1, 1)?;
    if picture.pixels.len() < 3 {
        return Err("the capture of the screen answered no pixel".to_string());
    }
    Ok(format!(
        "#{:02x}{:02x}{:02x}",
        picture.pixels[0], picture.pixels[1], picture.pixels[2]
    ))
}

/// The first point of a colour inside a region, reading row by row from the
/// top left corner of it.
pub fn pixel_search(
    x1: i64,
    y1: i64,
    x2: i64,
    y2: i64,
    colour: &str,
) -> Result<Option<(i64, i64)>, String> {
    let colour = tools::the_colour_in(colour)?;
    let (left, top, width, height) = tools::the_region_of(x1, y1, x2, y2);
    let picture = the_pixels_of(left, top, width, height)?;
    Ok(tools::the_first_of_a_colour(&picture.pixels, picture.width, colour)
        .map(|(column, row)| (left + column as i64, top + row as i64)))
}

/// The displays that are on.
fn the_displays() -> Result<Vec<f::CGDirectDisplayID>, String> {
    let mut ids = [0u32; 32];
    let mut count = 0u32;
    let error = unsafe { f::CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
    if error != 0 {
        return Err(format!(
            "the displays of the machine are not readable: CoreGraphics answered {error}"
        ));
    }
    Ok(ids.into_iter().take(count.min(ids.len() as u32) as usize).collect())
}

/// The dots per inch of a display, as the session reports them: the 96 of an
/// ordinary screen with the density of the display applied -- 192 on a
/// screen with two pixels for every point.
fn the_dpi_of(display: f::CGDirectDisplayID) -> i64 {
    let points = unsafe { f::CGDisplayBounds(display) }.size.width;
    let pixels = unsafe { f::CGDisplayPixelsWide(display) } as f64;
    if points <= 0.0 || pixels <= 0.0 {
        return 96;
    }
    (96.0 * pixels / points).round() as i64
}

/// The dots per inch of the main screen.
pub fn screen_dpi() -> Result<i64, String> {
    let display = unsafe { f::CGMainDisplayID() };
    if display == 0 {
        return Err("the machine has no main display, and its screen has no scale.".to_string());
    }
    Ok(the_dpi_of(display))
}

/// The size of the main screen, in points.
pub fn screen_size() -> Result<(i64, i64), String> {
    let display = unsafe { f::CGMainDisplayID() };
    let size = unsafe { f::CGDisplayBounds(display) }.size;
    if display == 0 || size.width <= 0.0 || size.height <= 0.0 {
        return Err("the machine has no main display, and its screen has no size.".to_string());
    }
    Ok((size.width.round() as i64, size.height.round() as i64))
}

/// The monitors of the machine, in the order CoreGraphics lists them.
pub fn monitors() -> Result<Vec<Monitor>, String> {
    the_displays()?
        .into_iter()
        .map(|display| {
            let bounds = unsafe { f::CGDisplayBounds(display) };
            Ok(Monitor {
                name: String::new(),
                left: bounds.origin.x.round() as i64,
                top: bounds.origin.y.round() as i64,
                right: (bounds.origin.x + bounds.size.width).round() as i64,
                bottom: (bounds.origin.y + bounds.size.height).round() as i64,
                scale: the_dpi_of(display),
            })
        })
        .collect()
}

/// The place of the main monitor, counted from one, among the monitors.
///
/// A machine with one display has no choice, and the one is the main one; a
/// machine with several answers the one CoreGraphics names, or says that it
/// names none.
pub fn primary_monitor() -> Result<usize, String> {
    let displays = the_displays()?;
    match displays.len() {
        0 => Err("the machine has no monitor, so there is no primary one.".to_string()),
        1 => Ok(1),
        _ => displays
            .iter()
            .position(|display| unsafe { f::CGDisplayIsMain(*display) } != 0)
            .map(|at| at + 1)
            .ok_or_else(|| {
                "the machine does not say which of its monitors is the primary one.".to_string()
            }),
    }
}
