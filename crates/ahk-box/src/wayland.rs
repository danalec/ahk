//! Native Wayland window/monitor client (`ext-foreign-toplevel-list-v1`,
//! `zcosmic-toplevel-info-v1`/`manager`, `zwlr-foreign-toplevel-management-unstable-v1`),
//! compositor IPC helpers, and XWayland/portal bridges.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Client;

#[cfg(target_os = "linux")]
mod protocols;

#[cfg(target_os = "linux")]
pub mod compositor;

#[cfg(target_os = "linux")]
pub mod bridge;

#[cfg(not(target_os = "linux"))]
mod other;
#[cfg(not(target_os = "linux"))]
pub use other::Client;

/// A window reported by a Wayland compositor.
#[derive(Debug, Clone, Default)]
pub struct Window {
    pub identifier: Option<String>,
    pub title: String,
    pub app_id: String,
    pub active: bool,
    pub maximized: bool,
    pub minimized: bool,
    pub fullscreen: bool,
    pub sticky: bool,
    /// Window rectangle when provided by the compositor (`None` means unknown, not zero).
    pub geometry: Option<Geometry>,
}

/// Top-left-origin window rectangle in screen coordinates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Geometry {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
