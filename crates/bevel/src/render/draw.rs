//! The backend-independent draw list (DESIGN.md §6.1).
//!
//! Painting code works in logical pixels; the draw list multiplies by the whole-number
//! `ui_scale`, so one logical pixel becomes an exact `scale × scale` block of device pixels.

use crate::{
    color::Color,
    geometry::{Point, Rect},
};

/// A vertex in device pixels with an sRGB color.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex {
    pub position: [f32; 2],
    pub color: [u8; 4],
}

pub(crate) struct DrawList {
    scale: i32,
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) indices: Vec<u32>,
}

impl DrawList {
    pub fn new() -> Self {
        Self {
            scale: 1,
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }

    /// Empties the list for a new frame, keeping its allocations.
    pub fn reset(&mut self, scale: i32) {
        self.scale = scale.max(1);
        self.vertices.clear();
        self.indices.clear();
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.quad(rect, [color; 4]);
    }

    /// Fills `rect` with a left-to-right gradient, interpolated in sRGB like Win32's
    /// `GradientFill`.
    pub fn fill_gradient_h(&mut self, rect: Rect, left: Color, right: Color) {
        self.quad(rect, [left, right, right, left]);
    }

    /// Draws a pixel pattern, where `#` marks a pixel in `color`. Runs of pixels on a row become
    /// one quad.
    pub fn pattern(&mut self, origin: Point, rows: &[&str], color: Color) {
        for (y, row) in rows.iter().enumerate() {
            let bytes = row.as_bytes();
            let mut x = 0;
            while x < bytes.len() {
                if bytes[x] != b'#' {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < bytes.len() && bytes[x] == b'#' {
                    x += 1;
                }
                let rect = Rect::new(start as i32, y as i32, (x - start) as i32, 1);
                self.fill_rect(rect.translate(origin), color);
            }
        }
    }

    /// Adds a quad with per-corner colors: top-left, top-right, bottom-right, bottom-left.
    fn quad(&mut self, rect: Rect, colors: [Color; 4]) {
        if rect.is_empty() {
            return;
        }

        let s = self.scale;
        let (left, top) = ((rect.x * s) as f32, (rect.y * s) as f32);
        let (right, bottom) = ((rect.right() * s) as f32, (rect.bottom() * s) as f32);
        let base = self.vertices.len() as u32;
        let corners = [[left, top], [right, top], [right, bottom], [left, bottom]];
        for (position, color) in corners.into_iter().zip(colors) {
            self.vertices.push(Vertex {
                position,
                color: [color.r, color.g, color.b, color.a],
            });
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rects_are_scaled_to_whole_device_pixels() {
        let mut list = DrawList::new();
        list.reset(2);
        list.fill_rect(Rect::new(1, 2, 3, 4), Color::rgb(0xff0000));
        let positions: Vec<_> = list.vertices.iter().map(|v| v.position).collect();
        assert_eq!(
            positions,
            [[2.0, 4.0], [8.0, 4.0], [8.0, 12.0], [2.0, 12.0]]
        );
        assert_eq!(list.indices, [0, 1, 2, 0, 2, 3]);
    }

    #[test]
    fn pattern_merges_runs_into_quads() {
        let mut list = DrawList::new();
        list.reset(1);
        list.pattern(Point::new(0, 0), &["##.#", "...."], Color::rgb(0));
        assert_eq!(
            list.vertices.len(),
            8,
            "two runs on the first row, none on the second"
        );
    }

    #[test]
    fn empty_rects_are_skipped() {
        let mut list = DrawList::new();
        list.reset(1);
        list.fill_rect(Rect::new(0, 0, 0, 5), Color::rgb(0));
        assert!(list.vertices.is_empty());
    }
}
