//! Shared touchpad pan and zoom gesture accumulation (r4-libraries 3).
//!
//! Platforms send smooth scroll and pinch updates as many tiny deltas. This helper turns
//! them into whole zoom steps for an app's zoom ladder, or leaves plain scroll as
//! incremental pan deltas. By default plain smooth scroll (touchpad, momentum or a
//! high-resolution wheel) pans and Ctrl+scroll or pinch zooms, which suits views with
//! scroll bars. A view with no scroll bars can opt into plain scroll zooming with
//! [`ScrollZoom::scroll_zooms`]. A pinch gesture zooms regardless of Ctrl.

use crate::input::{GesturePhase, Modifiers, MouseKind, ScrollSource};

/// Logical pixels of smooth scroll (or Command/Ctrl+scroll) that make one zoom step.
pub const ZOOM_STEP_PIXELS: f64 = 15.0;
/// Pinch scale change that makes one zoom step.
pub const PINCH_ZOOM_STEP: f64 = 0.2;

/// What a scroll or pinch event asks a zoomable view to do.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ScrollZoomAction {
    /// The event was not a scroll/pinch update, or accumulated less than one step.
    None,
    /// Pan by `x` logical pixels right and `y` away from the user (up).
    Pan {
        /// Horizontal scroll in logical pixels, positive to the right.
        x: f64,
        /// Vertical scroll in logical pixels, positive away from the user (up).
        y: f64,
    },
    /// Zoom by `steps`: positive zooms in, negative zooms out.
    Zoom {
        /// Whole zoom steps to apply, positive zooming in.
        steps: i32,
    },
}

/// Accumulates smooth touchpad scroll and pinch deltas into pan deltas and whole zoom
/// steps. Create one per view and feed it `MouseKind` events before the view handles them.
#[derive(Debug, Clone)]
pub struct ScrollZoom {
    zoom_accum: f64,
    pinch_accum: f64,
    zoom_pixels_per_step: f64,
    pinch_per_step: f64,
    scroll_zooms: bool,
}

impl Default for ScrollZoom {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollZoom {
    /// A gesture accumulator with the standard thresholds.
    pub fn new() -> Self {
        Self {
            zoom_accum: 0.0,
            pinch_accum: 0.0,
            zoom_pixels_per_step: ZOOM_STEP_PIXELS,
            pinch_per_step: PINCH_ZOOM_STEP,
            scroll_zooms: false,
        }
    }

    /// Whether plain smooth scroll zooms instead of panning. Use this for views without
    /// scroll bars (the map, Paint, previews); views with scroll bars keep the default so
    /// plain scroll scrolls and Command+scroll (Ctrl+scroll on Windows and Linux) zooms.
    pub fn scroll_zooms(mut self, yes: bool) -> Self {
        self.scroll_zooms = yes;
        self
    }

    /// Feeds one event. Only `WheelPixels` and `Zoom` are handled; notched wheel lines,
    /// buttons and pointer movement are the caller's own.
    pub fn handle(&mut self, kind: MouseKind, modifiers: Modifiers) -> ScrollZoomAction {
        match kind {
            MouseKind::WheelPixels { x, y, source } => {
                let scrolls = matches!(
                    source,
                    ScrollSource::Wheel
                        | ScrollSource::Touchpad
                        | ScrollSource::Momentum
                        | ScrollSource::Unknown
                );
                if modifiers.command() || self.scroll_zooms {
                    // A smooth mouse wheel turns like a notched one: away from the user zooms in.
                    self.add_zoom_pixels(if source == ScrollSource::Wheel { -y } else { y })
                } else if scrolls {
                    ScrollZoomAction::Pan { x, y }
                } else {
                    ScrollZoomAction::None
                }
            }
            MouseKind::Zoom { delta, phase } => match phase {
                GesturePhase::Started | GesturePhase::Ended | GesturePhase::Cancelled => {
                    self.pinch_accum = 0.0;
                    ScrollZoomAction::None
                }
                GesturePhase::Moved => {
                    if delta.abs() < f64::EPSILON {
                        return ScrollZoomAction::None;
                    }
                    self.pinch_accum += delta;
                    let mut steps = 0;
                    while self.pinch_accum >= self.pinch_per_step {
                        self.pinch_accum -= self.pinch_per_step;
                        steps += 1;
                    }
                    while self.pinch_accum <= -self.pinch_per_step {
                        self.pinch_accum += self.pinch_per_step;
                        steps -= 1;
                    }
                    if steps == 0 {
                        ScrollZoomAction::None
                    } else {
                        ScrollZoomAction::Zoom { steps }
                    }
                }
            },
            _ => ScrollZoomAction::None,
        }
    }

    fn add_zoom_pixels(&mut self, y: f64) -> ScrollZoomAction {
        self.zoom_accum += y;
        let mut steps = 0;
        while self.zoom_accum <= -self.zoom_pixels_per_step {
            self.zoom_accum += self.zoom_pixels_per_step;
            // Negative y zooms in. That is the opposite of a mouse wheel (positive, away from
            // the user, zooms in) and right for touchpads with natural scrolling, where
            // moving the fingers up gives negative y.
            steps += 1;
        }
        while self.zoom_accum >= self.zoom_pixels_per_step {
            self.zoom_accum -= self.zoom_pixels_per_step;
            steps -= 1;
        }
        if steps == 0 {
            ScrollZoomAction::None
        } else {
            ScrollZoomAction::Zoom { steps }
        }
    }
}
