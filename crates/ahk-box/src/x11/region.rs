//! X11 SHAPE extension rectangles and window region hit-testing.

use std::ffi::{c_int, c_short, c_ushort};

// ---------------------------------------------------------------------------

/// A rectangle of the X11, in the shape the protocol carries it.
///
/// WHY it is declared here and not in the table of the symbols: it is a
/// STRUCT, not a call, and the calls of the extension take a pointer to it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct XRectangle {
    pub x: c_short,
    pub y: c_short,
    pub width: c_ushort,
    pub height: c_ushort,
}

pub(crate) const SHAPE_BOUNDING: c_int = 0;
pub(crate) const SHAPE_SET: c_int = 0;
pub(crate) const UNSORTED: c_int = 0;

/// Window shape returned by the X11 SHAPE extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TheShapeOfTheServer {
    pub shaped: bool,
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

impl TheShapeOfTheServer {
    /// The shape, as the text of a reason.
    pub fn answer(&self) -> String {
        if !self.shaped {
            return "no shape at all".to_string();
        }
        format!("{},{} {}x{}", self.x, self.y, self.width, self.height)
    }
}


/// The shape of a region, and the place of it in the window.
///
/// WHY rectangles and not a mask of pixels: the SHAPE extension takes the
/// region of a window as a list of rectangles, and a rounded corner, an
/// ellipse and a polygon are all a list of the rows of pixels that they
/// hold. The mask of pixels is the other way of the extension, and it
/// needs a bitmap whose layout the tree would have to guess -- measured on
/// the box (pod158c), the layout that `XCreateBitmapFromData` builds is
/// not the one that the server reads, and the rows of the mask land
/// shifted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TheShapeOfARegion {
    /// The rows of pixels that the shape holds, one rectangle for each of
    /// them, in the coordinates of the window.
    pub rectangles: Vec<XRectangle>,
    /// The box of the pixels that the shape holds, in the coordinates of
    /// the window.
    ///
    /// WHY it is not the box of the region: the server reads back the box
    /// of the pixels that are INSIDE the shape, and a shape that is flat --
    /// an ellipse of two pixels of height, say -- does not reach the sides
    /// of the box that was asked for.
    pub held: TheBox,
}

/// A box of a shape: the place and the size of it, in the coordinates of
/// the window that carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TheBox {
    /// The left of the box.
    pub left: i64,
    /// The top of the box.
    pub top: i64,
    /// How wide the box is.
    pub width: i64,
    /// How tall the box is.
    pub height: i64,
}

/// The rows of pixels that a shape holds, one rectangle for each of them.
///
/// WHY the rows and not the pixels: the SHAPE extension takes the region
/// of a window as rectangles, and a row of pixels that the shape holds is
/// a rectangle. The shape that the server draws is the same one that the
/// tree holds.
pub(super) fn the_rectangles_of_a_shape(
    width: i64,
    height: i64,
    mut inside: impl FnMut(i64, i64) -> bool,
) -> (Vec<XRectangle>, Option<TheBox>) {
    let mut rectangles: Vec<XRectangle> = Vec::new();
    let mut left = width;
    let mut top = height;
    let mut right: i64 = -1;
    let mut bottom: i64 = -1;
    for y in 0..height {
        let mut x = 0;
        while x < width {
            if !inside(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < width && inside(x, y) {
                x += 1;
            }
            // The rectangle that the row holds, in the coordinates of the
            // shape.
            let rectangle = XRectangle {
                x: start as c_short,
                y: y as c_short,
                width: (x - start) as c_ushort,
                height: 1,
            };
            // WHY the merge with the row above: two rows that hold the
            // same run of pixels are one rectangle that is one pixel
            // taller, and the list of the rectangles stays short enough
            // for the request of the server.
            let merged = match rectangles.last_mut() {
                Some(last)
                    if last.x == rectangle.x
                        && last.width == rectangle.width
                        && last.y as i64 + last.height as i64 == y =>
                {
                    last.height += 1;
                    true
                }
                _ => false,
            };
            if !merged {
                rectangles.push(rectangle);
            }
            left = left.min(start);
            top = top.min(y);
            right = right.max(x - 1);
            bottom = bottom.max(y);
        }
    }
    // The box of the pixels that the shape holds: it is the shape that the
    // server reads back.
    let held = if right < 0 {
        None
    } else {
        Some(TheBox {
            left,
            top,
            width: right - left + 1,
            height: bottom - top + 1,
        })
    };
    (rectangles, held)
}

/// Whether a pixel is inside the ellipse that a box inscribes.
///
/// WHY the middle of the pixel and not its corner: a pixel is inside the
/// shape when the middle of it is, and that is what the machine of Windows
/// does with the region it draws.
pub(super) fn the_ellipse_holds(x: i64, y: i64, box_of: &TheBox) -> bool {
    if box_of.width <= 0 || box_of.height <= 0 {
        return false;
    }
    let radius_x = box_of.width as f64 / 2.0;
    let radius_y = box_of.height as f64 / 2.0;
    let centre_x = box_of.left as f64 + radius_x;
    let centre_y = box_of.top as f64 + radius_y;
    let px = x as f64 + 0.5 - centre_x;
    let py = y as f64 + 0.5 - centre_y;
    (px * px) / (radius_x * radius_x) + (py * py) / (radius_y * radius_y) <= 1.0
}

/// Whether a pixel is inside a rectangle with rounded corners.
///
/// WHY the corners are ellipses: that is the shape that the machine of
/// Windows draws with `CreateRoundRectRgn`, and the region of the v1 asks
/// for it with the "R<w>-<h>" of its text.
pub(super) fn the_rounded_rectangle_holds(
    x: i64,
    y: i64,
    box_of: &TheBox,
    radius_x: i64,
    radius_y: i64,
) -> bool {
    let (left, top, width, height) = (box_of.left, box_of.top, box_of.width, box_of.height);
    if width <= 0 || height <= 0 {
        return false;
    }
    let right = left + width;
    let bottom = top + height;
    if x < left || x >= right || y < top || y >= bottom {
        return false;
    }
    // The corner that the pixel is in, and the ellipse of that corner.
    let radius_x = radius_x.clamp(0, width / 2);
    let radius_y = radius_y.clamp(0, height / 2);
    if radius_x == 0 || radius_y == 0 {
        return true;
    }
    let (centre_x, centre_y) = if x < left + radius_x {
        if y < top + radius_y {
            (left + radius_x, top + radius_y)
        } else if y >= bottom - radius_y {
            (left + radius_x, bottom - radius_y)
        } else {
            return true;
        }
    } else if x >= right - radius_x {
        if y < top + radius_y {
            (right - radius_x, top + radius_y)
        } else if y >= bottom - radius_y {
            (right - radius_x, bottom - radius_y)
        } else {
            return true;
        }
    } else {
        return true;
    };
    let px = x as f64 + 0.5 - centre_x as f64;
    let py = y as f64 + 0.5 - centre_y as f64;
    (px * px) / ((radius_x * radius_x) as f64) + (py * py) / ((radius_y * radius_y) as f64) <= 1.0
}

/// Whether a pixel is inside a polygon.
///
/// WHY the winding rule and the rule of the alternate areas: the region of
/// the v1 asks for the winding rule with the "Wind" of its text, and the
/// other rule is the one that the machine of Windows uses when the text
/// does not ask for it.
pub(super) fn the_polygon_holds(x: i64, y: i64, points: &[(i64, i64)], winding: bool) -> bool {
    let px = x as f64 + 0.5;
    let py = y as f64 + 0.5;
    let mut crossings = 0;
    let mut turns = 0;
    for (index, first) in points.iter().enumerate() {
        let second = points[(index + 1) % points.len()];
        let (x1, y1) = (first.0 as f64, first.1 as f64);
        let (x2, y2) = (second.0 as f64, second.1 as f64);
        // The pixel is ON an edge of the polygon: it is inside it.
        let on_edge = ((x2 - x1) * (py - y1) - (y2 - y1) * (px - x1)).abs() < f64::EPSILON
            && px >= x1.min(x2)
            && px <= x1.max(x2)
            && py >= y1.min(y2)
            && py <= y1.max(y2);
        if on_edge {
            return true;
        }
        // The edge crosses the line of the pixel.
        if (y1 > py) != (y2 > py) {
            let at = (x2 - x1) * (py - y1) / (y2 - y1) + x1;
            if px < at {
                crossings += 1;
                if y2 > y1 {
                    turns += 1;
                } else {
                    turns -= 1;
                }
            }
        }
    }
    if winding {
        turns != 0
    } else {
        crossings % 2 == 1
    }
}

/// The box that holds a polygon.
fn the_box_of_a_polygon(points: &[(i64, i64)]) -> Option<TheBox> {
    let first = points.first()?;
    let mut left = first.0;
    let mut right = first.0;
    let mut top = first.1;
    let mut bottom = first.1;
    for (x, y) in points {
        left = left.min(*x);
        right = right.max(*x);
        top = top.min(*y);
        bottom = bottom.max(*y);
    }
    Some(TheBox {
        left,
        top,
        width: right - left,
        height: bottom - top,
    })
}

/// The box of a region: the place and the size of the shape it asks for.
pub(crate) fn the_box_of_a_region(
    region: &ahk::desktop::WindowRegion,
) -> Option<TheBox> {
    match region.kind {
        ahk::desktop::WindowRegionKind::Rectangle
        | ahk::desktop::WindowRegionKind::RoundedRectangle
        | ahk::desktop::WindowRegionKind::Ellipse => Some(TheBox {
            left: region.x,
            top: region.y,
            width: region.width,
            height: region.height,
        }),
        ahk::desktop::WindowRegionKind::Polygon => the_box_of_a_polygon(&region.points),
        ahk::desktop::WindowRegionKind::None => None,
    }
}

/// The box of a region, cut by the window that carries it.
///
/// WHY the cut: the region of the machine of Windows is cut by the window
/// too, and the part of a shape that is outside of the window is never
/// seen. It also keeps the memory of a mask the size of the window.
pub(crate) fn the_box_of_a_region_in_the_window(
    region: &ahk::desktop::WindowRegion,
    window_width: i64,
    window_height: i64,
) -> Option<TheBox> {
    let box_of = the_box_of_a_region(region)?;
    let left = box_of.left.max(0);
    let top = box_of.top.max(0);
    let width = box_of.width.min(window_width - left);
    let height = box_of.height.min(window_height - top);
    if width <= 0 || height <= 0 {
        return None;
    }
    Some(TheBox {
        left,
        top,
        width,
        height,
    })
}

/// The shape of a region, as the rows of pixels that it holds.
///
/// The rectangle is not here: the extension takes it as a rectangle, and a
/// list of rows of it would be the same shape with more work.
pub(crate) fn the_shape_of_a_region(
    region: &ahk::desktop::WindowRegion,
    window_width: i64,
    window_height: i64,
) -> Option<TheShapeOfARegion> {
    let box_of = the_box_of_a_region_in_the_window(region, window_width, window_height)?;
    let radius_x = region.radius_x;
    let radius_y = region.radius_y;
    let winding = region.winding;
    let points = region.points.clone();
    let kind = region.kind;
    let (mut rectangles, held_in_the_shape) = the_rectangles_of_a_shape(
        box_of.width,
        box_of.height,
        |x, y| {
            let absolute_x = box_of.left + x;
            let absolute_y = box_of.top + y;
            match kind {
                ahk::desktop::WindowRegionKind::RoundedRectangle => {
                    the_rounded_rectangle_holds(absolute_x, absolute_y, &box_of, radius_x, radius_y)
                }
                ahk::desktop::WindowRegionKind::Ellipse => {
                    the_ellipse_holds(absolute_x, absolute_y, &box_of)
                }
                ahk::desktop::WindowRegionKind::Polygon => {
                    the_polygon_holds(absolute_x, absolute_y, &points, winding)
                }
                _ => false,
            }
        },
    );
    // The rows are in the coordinates of the shape; the shape is in the
    // coordinates of the window.
    for rectangle in rectangles.iter_mut() {
        rectangle.x += box_of.left as c_short;
        rectangle.y += box_of.top as c_short;
    }
    // The box of the pixels that the shape holds, in the coordinates of the
    // window: it is what the server reads back. A shape with no pixel
    // inside it is the shape of nothing, and the server says so with a
    // box of no size.
    let held = held_in_the_shape.map_or(
        TheBox {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
        },
        |held| TheBox {
            left: held.left + box_of.left,
            top: held.top + box_of.top,
            width: held.width,
            height: held.height,
        },
    );
    Some(TheShapeOfARegion { rectangles, held })
}

