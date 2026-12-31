//! X11 bounding shapes for the rounded XP/Vista caption corners (DESIGN.md §5.1).
//!
//! Native windows are created transparent so compositors can show the desktop through the
//! transparent caption corner texels. A non-composited X11 server ignores the alpha channel
//! and shows those pixels black, so on X11 we also set the window's SHAPE bounding region to
//! the same corner geometry the frame art uses (Win32's `SetWindowRgn` equivalent). The
//! connection is a pure-Rust `RustConnection` to the same `DISPLAY`, separate from winit's,
//! and no unsafe code is involved.

use winit::window::Window;
use x11rb::{
    protocol::{
        shape::{self, ConnectionExt as _},
        xproto::{self, ClipOrdering, ConnectionExt as _},
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

use crate::geometry::Rect;

/// Where the X11 SHAPE bounding region is updated.
pub(crate) struct X11Shape {
    connection: Option<RustConnection>,
    /// Whether connecting was already tried and failed, so we do not retry every frame.
    unavailable: bool,
}

impl X11Shape {
    pub(crate) fn new() -> Self {
        Self {
            connection: None,
            unavailable: false,
        }
    }

    /// The X11 window id behind a winit window, or `None` on Wayland and other backends.
    pub(crate) fn window_id(window: &dyn Window) -> Option<u32> {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let handle = window.window_handle().ok()?.as_raw();
        match handle {
            RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok(),
            RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
            _ => None,
        }
    }

    fn connection(&mut self) -> Option<&RustConnection> {
        if self.connection.is_none() && !self.unavailable {
            match RustConnection::connect(None) {
                Ok((connection, _screen)) => {
                    log::debug!("X11 SHAPE: connected to the display");
                    self.connection = Some(connection);
                }
                Err(error) => {
                    log::debug!("X11 SHAPE: could not connect to the display: {error}");
                    self.unavailable = true;
                }
            }
        }
        self.connection.as_ref()
    }

    /// Sets the window's bounding shape to `rectangles` (device pixels), or resets it to the
    /// default rectangular shape when `None`.
    pub(crate) fn apply(&mut self, window: u32, rectangles: Option<&[Rect]>) {
        let Some(connection) = self.connection() else {
            return;
        };
        log::debug!(
            "X11 SHAPE: window {window:#x} -> {:?}",
            rectangles.map(<[Rect]>::len)
        );
        let cookie = match rectangles {
            Some(rectangles) => {
                let rectangles: Vec<xproto::Rectangle> = rectangles
                    .iter()
                    .filter_map(|rect| {
                        if rect.width <= 0 || rect.height <= 0 {
                            return None;
                        }
                        Some(xproto::Rectangle {
                            x: i16::try_from(rect.x).ok()?,
                            y: i16::try_from(rect.y).ok()?,
                            width: u16::try_from(rect.width).ok()?,
                            height: u16::try_from(rect.height).ok()?,
                        })
                    })
                    .collect();
                connection.shape_rectangles(
                    shape::SO::SET,
                    shape::SK::BOUNDING,
                    ClipOrdering::YX_BANDED,
                    window,
                    0,
                    0,
                    &rectangles,
                )
            }
            // ShapeMask with source_bitmap None resets the bounding region to the window's
            // default rectangle.
            None => connection.shape_mask(
                shape::SO::SET,
                shape::SK::BOUNDING,
                window,
                0,
                0,
                xproto::Pixmap::from(0u32),
            ),
        };
        match cookie {
            Ok(cookie) => {
                if let Err(error) = cookie.check() {
                    log::debug!("X11 SHAPE: updating window {window:#x} failed: {error}");
                }
            }
            Err(error) => log::debug!("X11 SHAPE: request for window {window:#x} failed: {error}"),
        }
    }

    /// Makes `window` a transient dialog of `owner` with ICCCM's `WM_TRANSIENT_FOR`, so
    /// the window manager keeps it above its owner. Called before the window is mapped.
    pub(crate) fn set_transient_for(&mut self, window: u32, owner: u32) {
        let Some(connection) = self.connection() else {
            return;
        };
        let cookie = connection.change_property32(
            xproto::PropMode::REPLACE,
            window,
            xproto::AtomEnum::WM_TRANSIENT_FOR,
            xproto::AtomEnum::WINDOW,
            &[owner],
        );
        match cookie {
            Ok(cookie) => {
                if let Err(error) = cookie.check() {
                    log::debug!("X11 TRANSIENT: setting {window:#x} -> {owner:#x} failed: {error}");
                }
            }
            Err(error) => {
                log::debug!("X11 TRANSIENT: request for window {window:#x} failed: {error}")
            }
        }
    }

    /// Removes `WM_TRANSIENT_FOR` from `window` when it no longer has an owner.
    pub(crate) fn clear_transient_for(&mut self, window: u32) {
        let Some(connection) = self.connection() else {
            return;
        };
        let cookie =
            connection.delete_property(window, u32::from(xproto::AtomEnum::WM_TRANSIENT_FOR));
        match cookie {
            Ok(cookie) => {
                if let Err(error) = cookie.check() {
                    log::debug!("X11 TRANSIENT: clearing window {window:#x} failed: {error}");
                }
            }
            Err(error) => {
                log::debug!("X11 TRANSIENT: request for window {window:#x} failed: {error}")
            }
        }
    }
}
