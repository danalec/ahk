//! The pictures of the box.
//!
//! The box reads the images of the machine with the `png` crate: it
//! reads the pixels of a file, and it looks for them on the screen with
//! a capture of `grim`.
//!
//! The pictures that are loaded are kept: the number that identifies
//! one is the place of the picture in the table of the desktop, and the
//! tree asks for them by that number.

use std::path::Path;

use ahk::desktop::{Image, ImageOptions, ImageSearch, PictureOptions, Screen};

use crate::desktop::LabDesktop;

/// A picture that was loaded: the red, the green and the blue of every
/// pixel, one after the other.
#[derive(Debug, Clone)]
pub struct Picture {
    /// The pixels of the picture: three bytes for every pixel.
    pub pixels: Vec<u8>,
    /// The width of the picture, in pixels.
    pub width: usize,
    /// The height of the picture, in pixels.
    pub height: usize,
}

/// Read the pixels of a picture of a file.
pub fn read(path: &str) -> Result<Picture, String> {
    let bytes = std::fs::read(Path::new(path)).map_err(|error| error.to_string())?;
    let image = crate::picture::read(&bytes)?;
    let width = image.width;
    let height = image.height;
    let mut pixels = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            let (red, green, blue) = image
                .colour_at(x, y)
                .ok_or_else(|| "the picture is shorter than its size".to_string())?;
            pixels.push(red);
            pixels.push(green);
            pixels.push(blue);
        }
    }
    Ok(Picture {
        pixels,
        width,
        height,
    })
}

/// The picture at the size that was asked for.
///
/// The size of v2: a dimension that is left out, or that is zero, is the
/// size the picture has, and a dimension that is minus one is the other
/// one, with the proportion of the picture kept.
pub fn resized(picture: Picture, width: Option<i64>, height: Option<i64>) -> Picture {
    let original_width = picture.width as i64;
    let original_height = picture.height as i64;
    if original_width <= 0 || original_height <= 0 {
        return picture;
    }
    let width = match width {
        None | Some(0) => original_width,
        Some(-1) => match height {
            Some(height) if height > 0 => original_width * height / original_height,
            _ => original_width,
        },
        Some(width) => width,
    };
    let height = match height {
        None | Some(0) => original_height,
        Some(-1) => original_height * width / original_width,
        Some(height) => height,
    };
    if width <= 0 || height <= 0 {
        return picture;
    }
    let (width, height) = (width as usize, height as usize);
    if width == picture.width && height == picture.height {
        return picture;
    }
    let mut pixels = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        let source_y = y * picture.height / height;
        for x in 0..width {
            let source_x = x * picture.width / width;
            let at = (source_y * picture.width + source_x) * 3;
            if at + 2 >= picture.pixels.len() {
                break;
            }
            pixels.push(picture.pixels[at]);
            pixels.push(picture.pixels[at + 1]);
            pixels.push(picture.pixels[at + 2]);
        }
    }
    Picture {
        pixels,
        width,
        height,
    }
}

/// Look for a picture on the screen.
///
/// The answer is the place of the picture on the screen, and it is
/// nothing when the picture is not there.
pub fn search(
    desktop: &mut LabDesktop,
    x1: i64,
    y1: i64,
    x2: i64,
    y2: i64,
    picture: &Picture,
    options: &ImageOptions,
) -> Option<(i64, i64)> {
    let (left, top, width, height) = the_region(x1, y1, x2, y2);
    let path = desktop
        .capture(
            left,
            top,
            width as i64,
            height as i64,
            &format!("ahk-image-{}", millis()),
        )
        .ok()?;
    let screen = read(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let inside = search_in(picture, &screen, options)?;
    Some((inside.0 + left, inside.1 + top))
}

/// The region of the screen that a search covers.
///
/// WHY it is its own function: the two backends of the capture -- `grim`
/// on the box and `XGetImage` on an X11 session -- need the same
/// region, and the two must agree about what a region is.
pub fn the_region(x1: i64, y1: i64, x2: i64, y2: i64) -> (i64, i64, usize, usize) {
    let (left, top) = (x1.min(x2), y1.min(y2));
    let (right, bottom) = (x2.max(x1), y2.max(y1));
    let width = right - left + 1;
    let height = bottom - top + 1;
    (left, top, width.max(0) as usize, height.max(0) as usize)
}

/// Look for a picture in a picture of the screen.
///
/// WHY it is separate from `search`: the capture of the screen is the
/// business of the backend -- `grim` on the box, `XGetImage` on an X11
/// session -- and the MATCHING of the picture is the same either way.
///
/// The answer is the place of the picture INSIDE the picture of the
/// screen: the caller adds the place of the screen itself.
pub fn search_in(
    picture: &Picture,
    screen: &Picture,
    options: &ImageOptions,
) -> Option<(i64, i64)> {
    let transparent = options.transparent.as_deref().and_then(parse_colour);
    let variation = options.variation.clamp(0, 255) as i32;
    if picture.width > screen.width || picture.height > screen.height {
        return None;
    }
    if picture.width == 0 || picture.height == 0 {
        return Some((0, 0));
    }
    let pic_needed = picture.width * picture.height * 3;
    let scr_needed = screen.width * screen.height * 3;
    if picture.pixels.len() < pic_needed || screen.pixels.len() < scr_needed {
        return None;
    }
    let max_x = screen.width - picture.width;
    let max_y = screen.height - picture.height;
    let pic_stride = picture.width * 3;
    let scr_stride = screen.width * 3;

    if variation == 0 && transparent.is_none() {
        let p0 = [picture.pixels[0], picture.pixels[1], picture.pixels[2]];
        for y in 0..=max_y {
            let mut row_off = y * scr_stride;
            for x in 0..=max_x {
                if screen.pixels[row_off] == p0[0]
                    && screen.pixels[row_off + 1] == p0[1]
                    && screen.pixels[row_off + 2] == p0[2]
                {
                    let mut matched = true;
                    for row in 0..picture.height {
                        let p_start = row * pic_stride;
                        let s_start = (y + row) * scr_stride + x * 3;
                        if screen.pixels[s_start..s_start + pic_stride]
                            != picture.pixels[p_start..p_start + pic_stride]
                        {
                            matched = false;
                            break;
                        }
                    }
                    if matched {
                        return Some((x as i64, y as i64));
                    }
                }
                row_off += 3;
            }
        }
        return None;
    }

    // Find the first non-transparent anchor pixel to prune mismatches in O(1).
    let anchor = (0..picture.height).find_map(|row| {
        (0..picture.width).find_map(|col| {
            let at = row * pic_stride + col * 3;
            let rgb = [
                picture.pixels[at],
                picture.pixels[at + 1],
                picture.pixels[at + 2],
            ];
            if transparent == Some(rgb) {
                None
            } else {
                Some((col, row, rgb))
            }
        })
    });
    let Some((ax, ay, ar)) = anchor else {
        // Every pixel of the picture is transparent.
        return Some((0, 0));
    };

    for y in 0..=max_y {
        let anchor_row_off = (y + ay) * scr_stride + ax * 3;
        for x in 0..=max_x {
            let a_at = anchor_row_off + x * 3;
            if (ar[0] as i32 - screen.pixels[a_at] as i32).abs() > variation
                || (ar[1] as i32 - screen.pixels[a_at + 1] as i32).abs() > variation
                || (ar[2] as i32 - screen.pixels[a_at + 2] as i32).abs() > variation
            {
                continue;
            }
            if the_picture_is_there(screen, picture, x, y, variation, transparent) {
                return Some((x as i64, y as i64));
            }
        }
    }
    None
}

/// The picture of a file, or the picture of one that was loaded.
///
/// WHY it is its own function: the pictures that were loaded live in
/// the desktop that loaded them, and a backend that borrows that
/// desktop asks for the picture here.
pub fn the_picture_of(desktop: &LabDesktop, image: &Image) -> Result<Picture, ImageSearch> {
    match image {
        Image::File(name) => {
            if !Path::new(name).exists() {
                return Err(ImageSearch::NotLoadable);
            }
            read(name).map_err(|_| ImageSearch::NotLoadable)
        }
        Image::Loaded(handle) => {
            let handle = *handle as usize;
            match desktop.pictures.get(handle.wrapping_sub(1)) {
                Some(picture) => Ok(Picture {
                    pixels: picture.pixels.clone(),
                    width: picture.width,
                    height: picture.height,
                }),
                None => Err(ImageSearch::NotLoadable),
            }
        }
    }
}

/// Whether the picture is at this place of the screen.
fn the_picture_is_there(
    screen: &Picture,
    picture: &Picture,
    x: usize,
    y: usize,
    variation: i32,
    transparent: Option<[u8; 3]>,
) -> bool {
    for row in 0..picture.height {
        for column in 0..picture.width {
            let at = (row * picture.width + column) * 3;
            let there = (y + row) * screen.width + (x + column);
            let at_there = there * 3;
            if at + 2 >= picture.pixels.len() || at_there + 2 >= screen.pixels.len() {
                return false;
            }
            let one = [
                picture.pixels[at],
                picture.pixels[at + 1],
                picture.pixels[at + 2],
            ];
            let other = [
                screen.pixels[at_there],
                screen.pixels[at_there + 1],
                screen.pixels[at_there + 2],
            ];
            // The transparent colour of the picture matches any colour
            // of the screen.
            if let Some(colour) = transparent
                && one == colour {
                    continue;
                }
            for channel in 0..3 {
                if (one[channel] as i32 - other[channel] as i32).abs() > variation {
                    return false;
                }
            }
        }
    }
    true
}

/// The pictures of the desktop.
impl ahk::desktop::Pictures for LabDesktop {
    fn load_picture(
        &mut self,
        filename: &str,
        options: &PictureOptions,
    ) -> Result<Option<u32>, String> {
        // A file that is not there is not a failure: v2 answers zero.
        if !Path::new(filename).exists() {
            return Ok(None);
        }
        let picture = read(filename)?;
        let picture = resized(picture, options.width, options.height);
        self.pictures.push(picture);
        Ok(Some(self.pictures.len() as u32))
    }

    fn image_search(
        &mut self,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        image: &Image,
        options: &ImageOptions,
    ) -> Result<ImageSearch, String> {
        let picture = match image {
            Image::File(name) => {
                if !Path::new(name).exists() {
                    return Ok(ImageSearch::NotLoadable);
                }
                read(name).map_err(|_| String::new())?
            }
            Image::Loaded(handle) => {
                let handle = *handle as usize;
                match self.pictures.get(handle.wrapping_sub(1)) {
                    Some(picture) => Picture {
                        pixels: picture.pixels.clone(),
                        width: picture.width,
                        height: picture.height,
                    },
                    None => return Ok(ImageSearch::NotLoadable),
                }
            }
        };
        let picture = resized(picture, options.width, options.height);
        Ok(match search(self, x1, y1, x2, y2, &picture, options) {
            Some((x, y)) => ImageSearch::Found(x, y),
            None => ImageSearch::NotFound,
        })
    }
}

/// The colour of a transparent pixel, when v2 named one.
///
/// The colour is a number of v2: "#rrggbb", "0xrrggbb" or the name of
/// the colour.
fn parse_colour(colour: &str) -> Option<[u8; 3]> {
    let text = colour.trim();
    let text = text.strip_prefix('#').unwrap_or(text);
    let text = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    if text.len() == 6 && text.is_ascii() {
        let red = u8::from_str_radix(&text[0..2], 16).ok()?;
        let green = u8::from_str_radix(&text[2..4], 16).ok()?;
        let blue = u8::from_str_radix(&text[4..6], 16).ok()?;
        return Some([red, green, blue]);
    }
    match text.to_ascii_lowercase().as_str() {
        "black" => Some([0, 0, 0]),
        "white" => Some([255, 255, 255]),
        "red" => Some([255, 0, 0]),
        "green" => Some([0, 255, 0]),
        "blue" => Some([0, 0, 255]),
        "gray" | "grey" => Some([128, 128, 128]),
        "yellow" => Some([255, 255, 0]),
        "cyan" => Some([0, 255, 255]),
        "magenta" => Some([255, 0, 255]),
        _ => None,
    }
}

/// The milliseconds since the epoch, for the scratch file names.
fn millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|moment| moment.as_millis())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_uses_y_coordinates_for_top() {
        assert_eq!(the_region(100, 200, 50, 300), (50, 200, 51, 101));
        assert_eq!(the_region(10, 50, 30, 20), (10, 20, 21, 31));
    }

    #[test]
    fn search_in_finds_exact_variation_and_transparent() {
        let mut screen_pixels = vec![0u8; 4 * 4 * 3];
        // Place a 2x2 patch at (2, 1): [(10,20,30), (40,50,60); (70,80,90), (100,110,120)]
        let set_px = |buf: &mut [u8], w: usize, x: usize, y: usize, rgb: [u8; 3]| {
            let at = (y * w + x) * 3;
            buf[at..at + 3].copy_from_slice(&rgb);
        };
        set_px(&mut screen_pixels, 4, 2, 1, [10, 20, 30]);
        set_px(&mut screen_pixels, 4, 3, 1, [40, 50, 60]);
        set_px(&mut screen_pixels, 4, 2, 2, [70, 80, 90]);
        set_px(&mut screen_pixels, 4, 3, 2, [100, 110, 120]);
        let screen = Picture {
            pixels: screen_pixels,
            width: 4,
            height: 4,
        };
        let pic = Picture {
            pixels: vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120],
            width: 2,
            height: 2,
        };
        assert_eq!(
            search_in(&pic, &screen, &ImageOptions::default()),
            Some((2, 1))
        );

        let pic_trans = Picture {
            pixels: vec![255, 0, 255, 42, 50, 60, 70, 80, 90, 100, 110, 120],
            width: 2,
            height: 2,
        };
        let opts = ImageOptions {
            transparent: Some("#ff00ff".to_string()),
            variation: 2,
            ..ImageOptions::default()
        };
        assert_eq!(search_in(&pic_trans, &screen, &opts), Some((2, 1)));
        assert_eq!(
            search_in(&pic_trans, &screen, &ImageOptions::default()),
            None
        );
    }

    #[test]
    fn parse_colour_accepts_uppercase_0x_and_rejects_non_ascii_6byte_strings() {
        assert_eq!(parse_colour("0X112233"), Some([0x11, 0x22, 0x33]));
        assert_eq!(parse_colour("ééé"), None);
    }
}
