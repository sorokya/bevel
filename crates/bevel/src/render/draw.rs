//! The backend-independent draw list (DESIGN.md §6.1).
//!
//! Painting code works in logical pixels; the draw list multiplies by the whole-number
//! `ui_scale`, so one logical pixel becomes an exact `scale × scale` block of device pixels.
//! Every quad samples the atlas: solid fills use its white texel.

use super::atlas::Atlas;
use crate::{
    color::Color,
    geometry::{Point, Rect},
};

/// A vertex in device pixels with atlas coordinates and an sRGB color.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

/// A run of indices drawn with one scissor rectangle (in device pixels) and one texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Batch {
    pub clip: Option<Rect>,
    pub indices: std::ops::Range<u32>,
    /// A viewport's texture (`Viewport`), or `None` for the atlas.
    pub texture: Option<u64>,
}

pub(crate) struct DrawList {
    scale: i32,
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) indices: Vec<u32>,
    batches: Vec<Batch>,
    /// Active clips in logical pixels, innermost last (already intersected).
    clips: Vec<Rect>,
    /// The viewports drawn this frame and their sizes in device pixels.
    viewports: Vec<(u64, (u32, u32))>,
}

impl DrawList {
    pub fn new() -> Self {
        Self {
            scale: 1,
            vertices: Vec::new(),
            indices: Vec::new(),
            batches: Vec::new(),
            clips: Vec::new(),
            viewports: Vec::new(),
        }
    }

    /// Empties the list for a new frame, keeping its allocations.
    pub fn reset(&mut self, scale: i32) {
        self.scale = scale.max(1);
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();
        self.clips.clear();
        self.viewports.clear();
    }

    /// The viewports drawn this frame, with their sizes in device pixels.
    pub fn viewports(&self) -> &[(u64, (u32, u32))] {
        &self.viewports
    }

    /// The scale from logical to device pixels.
    pub fn scale(&self) -> i32 {
        self.scale
    }

    /// Draws the whole of viewport `texture` over `dest`, one texel per device pixel, and
    /// records that it needs a `dest`-sized texture.
    pub fn viewport(&mut self, dest: Rect, texture: u64) {
        if dest.is_empty() {
            return;
        }
        let s = self.scale;
        let size = ((dest.width * s) as u32, (dest.height * s) as u32);
        if !self.viewports.iter().any(|(id, _)| *id == texture) {
            self.viewports.push((texture, size));
        }
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        self.quad_in(dest, uvs, [Color::rgb(0xffffff); 4], Some(texture));
    }

    /// Restricts drawing to `rect` (intersected with any enclosing clip) until `pop_clip`.
    pub fn push_clip(&mut self, rect: Rect) {
        let rect = match self.clips.last() {
            Some(outer) => intersect(*outer, rect),
            None => rect,
        };
        self.clips.push(rect);
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    /// The batches to draw, in order.
    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        let uv = Atlas::white_uv();
        self.quad(rect, [uv; 4], [color; 4]);
    }

    pub fn hline(&mut self, x: i32, y: i32, width: i32, color: Color) {
        self.fill_rect(Rect::new(x, y, width, 1), color);
    }

    /// Fills `rect` with a left-to-right gradient, interpolated in sRGB like Win32's
    /// `GradientFill`.
    pub fn fill_gradient_h(&mut self, rect: Rect, left: Color, right: Color) {
        let uv = Atlas::white_uv();
        self.quad(rect, [uv; 4], [left, right, right, left]);
    }

    /// Draws the atlas texels `source` stretched over `dest` (logical pixels), multiplied by
    /// `tint`.
    pub fn image(&mut self, dest: Rect, source: Rect, tint: Color) {
        let top_left = Atlas::uv(source.x, source.y);
        let bottom_right = Atlas::uv(source.right(), source.bottom());
        let uvs = [
            top_left,
            [bottom_right[0], top_left[1]],
            bottom_right,
            [top_left[0], bottom_right[1]],
        ];
        self.quad(dest, uvs, [tint; 4]);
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

    /// Adds a quad with per-corner atlas coordinates and colors: top-left, top-right,
    /// bottom-right, bottom-left.
    fn quad(&mut self, rect: Rect, uvs: [[f32; 2]; 4], colors: [Color; 4]) {
        self.quad_in(rect, uvs, colors, None);
    }

    /// [`quad`](Self::quad) sampling `texture` (a viewport's) instead of the atlas.
    fn quad_in(
        &mut self,
        rect: Rect,
        uvs: [[f32; 2]; 4],
        colors: [Color; 4],
        texture: Option<u64>,
    ) {
        if rect.is_empty() {
            return;
        }
        let clip = self.clips.last().copied();
        if clip.is_some_and(|clip| intersect(clip, rect).is_empty()) {
            return;
        }
        let s = self.scale;
        let (left, top) = ((rect.x * s) as f32, (rect.y * s) as f32);
        let (right, bottom) = ((rect.right() * s) as f32, (rect.bottom() * s) as f32);
        let base = self.vertices.len() as u32;
        let corners = [[left, top], [right, top], [right, bottom], [left, bottom]];
        for ((position, uv), color) in corners.into_iter().zip(uvs).zip(colors) {
            self.vertices.push(Vertex {
                position,
                uv,
                color: [color.r, color.g, color.b, color.a],
            });
        }
        let start = self.indices.len() as u32;
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        let end = self.indices.len() as u32;

        let device_clip =
            clip.map(|clip| Rect::new(clip.x * s, clip.y * s, clip.width * s, clip.height * s));
        match self.batches.last_mut() {
            Some(batch)
                if batch.clip == device_clip
                    && batch.texture == texture
                    && batch.indices.end == start =>
            {
                batch.indices.end = end;
            }
            _ => self.batches.push(Batch {
                clip: device_clip,
                indices: start..end,
                texture,
            }),
        }
    }
}

pub(crate) fn intersect(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    Rect::new(x, y, (right - x).max(0), (bottom - y).max(0))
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

    #[test]
    fn quads_with_the_same_clip_share_a_batch() {
        let mut list = DrawList::new();
        list.reset(2);
        list.fill_rect(Rect::new(0, 0, 4, 4), Color::rgb(0));
        list.fill_rect(Rect::new(4, 0, 4, 4), Color::rgb(0));
        list.push_clip(Rect::new(1, 1, 10, 10));
        list.fill_rect(Rect::new(0, 0, 4, 4), Color::rgb(0));
        list.push_clip(Rect::new(5, 5, 20, 20));
        list.fill_rect(Rect::new(6, 6, 2, 2), Color::rgb(0));
        list.pop_clip();
        list.pop_clip();
        assert_eq!(
            list.batches(),
            [
                Batch {
                    clip: None,
                    indices: 0..12,
                    texture: None,
                },
                Batch {
                    clip: Some(Rect::new(2, 2, 20, 20)),
                    indices: 12..18,
                    texture: None,
                },
                // Nested clips intersect: (5,5)-(11,11) logical.
                Batch {
                    clip: Some(Rect::new(10, 10, 12, 12)),
                    indices: 18..24,
                    texture: None,
                },
            ]
        );
    }

    #[test]
    fn a_viewport_gets_its_own_batch_and_device_size() {
        let mut list = DrawList::new();
        list.reset(2);
        list.fill_rect(Rect::new(0, 0, 4, 4), Color::rgb(0));
        list.viewport(Rect::new(10, 10, 30, 20), 7);
        list.fill_rect(Rect::new(0, 0, 4, 4), Color::rgb(0));
        let textures: Vec<Option<u64>> = list.batches().iter().map(|b| b.texture).collect();
        assert_eq!(textures, [None, Some(7), None]);
        assert_eq!(list.viewports(), [(7, (60, 40))]);
    }

    #[test]
    fn fully_clipped_quads_are_dropped() {
        let mut list = DrawList::new();
        list.reset(1);
        list.push_clip(Rect::new(0, 0, 10, 10));
        list.fill_rect(Rect::new(20, 20, 5, 5), Color::rgb(0));
        assert!(list.vertices.is_empty());
    }
}
