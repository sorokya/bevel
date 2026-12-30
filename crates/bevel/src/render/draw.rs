//! The backend-independent draw list (DESIGN.md §6.1).
//!
//! Painting code works in logical pixels; the draw list multiplies by the whole-number
//! `ui_scale`, so one logical pixel becomes an exact `scale × scale` block of device pixels.
//! Every quad samples the atlas: solid fills use its white texel.

use super::atlas::Atlas;
use crate::{
    color::Color,
    geometry::{Point, Rect},
    text::TextRotation,
    theme::PartMargins,
};

/// The tint theme art is drawn with: unmodified.
#[allow(dead_code)] // Used by the 9-slice path items 6–9 switch widgets to.
const WHITE: Color = Color::rgb(0xffffff);

/// A vertex in device pixels with atlas coordinates and an sRGB color.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

/// The texture a batch samples. The shader and bind group layout are the same for all of
/// them; only the bound texture differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextureSource {
    /// The shared glyph, image and solid-fill atlas.
    Atlas,
    /// The active theme's atlas (DESIGN.md §6.1, §7.1).
    #[allow(dead_code)] // Item 3 draws with it through `PaintCx`; items 6–9 wire widgets up.
    Theme,
    /// A viewport's render target, by the viewport's texture id.
    Viewport(u64),
}

/// A run of indices drawn with one scissor rectangle (in device pixels) and one texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Batch {
    pub clip: Option<Rect>,
    pub indices: std::ops::Range<u32>,
    pub texture: TextureSource,
}

pub(crate) struct DrawList {
    scale: i32,
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) indices: Vec<u32>,
    batches: Vec<Batch>,
    /// Active clips in logical pixels, innermost last (already intersected).
    clips: Vec<Rect>,
    /// A widget view transform on top of `scale`: screen = origin + point * zoom, in logical
    /// host pixels. Empty when no transformed view is active.
    transforms: Vec<(Point, f32)>,
    /// The viewports drawn this frame and their sizes in device pixels.
    viewports: Vec<(u64, (u32, u32))>,
    /// The active theme atlas's size in texels, for [`TextureSource::Theme`] UVs; `(0, 0)`
    /// when Classic draws and there is no theme texture.
    theme_size: (u32, u32),
}

impl DrawList {
    pub fn new() -> Self {
        Self {
            scale: 1,
            vertices: Vec::new(),
            indices: Vec::new(),
            batches: Vec::new(),
            clips: Vec::new(),
            transforms: Vec::new(),
            viewports: Vec::new(),
            theme_size: (0, 0),
        }
    }

    /// Empties the list for a new frame, keeping its allocations.
    pub fn reset(&mut self, scale: i32) {
        self.scale = scale.max(1);
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();
        self.clips.clear();
        self.transforms.clear();
        self.viewports.clear();
        self.theme_size = (0, 0);
    }

    /// The size in texels of the active theme's atlas, which [`TextureSource::Theme`] quads
    /// are drawn from. `(0, 0)` when there is no theme texture.
    pub fn set_theme_size(&mut self, size: (u32, u32)) {
        self.theme_size = size;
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
        self.quad_in(
            dest,
            uvs,
            [Color::rgb(0xffffff); 4],
            TextureSource::Viewport(texture),
        );
    }

    /// Starts a view transform for the following drawing: a logical point `p` lands at
    /// `origin + p * scale` in the host's logical pixels. Clips and quads both follow it;
    /// images stay nearest-neighbour, so a whole-number zoom gives hard pixels. A
    /// fractional scale (1.0 is 100 %, 0.75 is 75 %) gives the designer's smooth fit zoom.
    pub(crate) fn push_zoom_scaled(&mut self, origin: Point, scale: f32) {
        if scale.is_finite() && scale > 0.0 {
            self.transforms.push((origin, scale));
        }
    }

    /// Ends the last zoom transform. Unmatched pops are ignored.
    pub(crate) fn pop_zoom(&mut self) {
        self.transforms.pop();
    }

    fn transform_rect(&self, rect: Rect) -> Rect {
        match self.transforms.last() {
            Some(&(origin, zoom)) => {
                let left = (origin.x as f32 + rect.x as f32 * zoom).round() as i32;
                let top = (origin.y as f32 + rect.y as f32 * zoom).round() as i32;
                let right = (origin.x as f32 + (rect.x + rect.width) as f32 * zoom).round() as i32;
                let bottom =
                    (origin.y as f32 + (rect.y + rect.height) as f32 * zoom).round() as i32;
                Rect::new(left, top, (right - left).max(0), (bottom - top).max(0))
            }
            None => rect,
        }
    }

    /// Restricts drawing to `rect` (intersected with any enclosing clip) until `pop_clip`.
    pub fn push_clip(&mut self, rect: Rect) {
        let rect = self.transform_rect(rect);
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

    /// The allocated sizes of the vertex, index and batch buffers. Tests use it to prove
    /// that frames reuse their allocations.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn capacity(&self) -> (usize, usize, usize) {
        (
            self.vertices.capacity(),
            self.indices.capacity(),
            self.batches.capacity(),
        )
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

    /// Fills `rect` with a top-to-bottom gradient, interpolated in sRGB like Win32's
    /// `GradientFill`. XP's tab page ramps from white to the face colour this way.
    pub fn fill_gradient_v(&mut self, rect: Rect, top: Color, bottom: Color) {
        let uv = Atlas::white_uv();
        self.quad(rect, [uv; 4], [top, top, bottom, bottom]);
    }

    /// Draws the atlas texels `source` stretched over `dest` (logical pixels), multiplied by
    /// `tint`.
    pub fn image(&mut self, dest: Rect, source: Rect, tint: Color) {
        let uvs = image_uvs(source);
        self.quad(dest, uvs, [tint; 4]);
    }

    /// Draws the atlas texels `source` over `dest` in device pixels, multiplied by `tint`.
    ///
    /// Unlike [`image`](Self::image), `dest` is not multiplied by the list's `ui_scale`. Text
    /// uses this to place a 2× strike on exact device pixels.
    pub fn image_device(&mut self, dest: Rect, source: Rect, tint: Color) {
        let uvs = image_uvs(source);
        self.quad_at(dest, uvs, [tint; 4], TextureSource::Atlas, false);
    }

    /// Draws the texels `source` into `dest`, rotated by a quarter turn: [`TextRotation`]
    /// chooses 90° clockwise (the first texel column ends up along the top edge), 90°
    /// counter-clockwise, or no turn. Quarter turns swap the bitmap's axes exactly, so
    /// glyphs stay pixel-exact at every `ui_scale`.
    pub(crate) fn image_device_rotated(
        &mut self,
        dest: Rect,
        source: Rect,
        tint: Color,
        rotation: TextRotation,
    ) {
        let [tl, tr, br, bl] = image_uvs(source);
        // The destination's top-left, top-right, bottom-right and bottom-left sample the
        // source's corners in rotated order.
        let uvs = match rotation {
            TextRotation::None => [tl, tr, br, bl],
            TextRotation::Cw90 => [bl, tl, tr, br],
            TextRotation::Ccw90 => [tr, br, bl, tl],
        };
        self.quad_at(dest, uvs, [tint; 4], TextureSource::Atlas, false);
    }

    /// Fills `rect` in device pixels, without multiplying by the list's `ui_scale`.
    pub fn fill_rect_device(&mut self, rect: Rect, color: Color) {
        let uv = Atlas::white_uv();
        self.quad_at(rect, [uv; 4], [color; 4], TextureSource::Atlas, false);
    }

    /// Draws the texels `source` of `texture` stretched over `dest` (logical pixels): one
    /// quad, no slicing.
    ///
    /// `source` is in the texture's texels and `dest` in logical pixels at 96 DPI; both are
    /// snapped to whole device pixels by the list's `ui_scale`.
    #[allow(dead_code)] // Items 6–9 draw widgets with this; `PaintCx` wraps it.
    pub fn nine_slice(
        &mut self,
        dest: Rect,
        source: Rect,
        margins: PartMargins,
        texture: TextureSource,
    ) {
        if dest.is_empty() || source.is_empty() {
            return;
        }
        if margins == PartMargins::default() {
            self.quad_in(dest, self.full_uvs(source, texture), [WHITE; 4], texture);
            return;
        }
        // The corners keep their source texels and grow by `ui_scale` only; edges stretch
        // along one axis and the centre along both. When the destination or the source cannot
        // hold both margins, shrink the near margin first so the far (right/bottom) border
        // survives a window smaller than its top glow, and no slice is inverted.
        let (left, right) = fit_margins(margins.left, margins.right, dest.width, source.width);
        let (top, bottom) = fit_margins(margins.top, margins.bottom, dest.height, source.height);
        let (sx, sy) = (source.x, source.y);
        let xs = [dest.x, dest.x + left, dest.right() - right, dest.right()];
        let ys = [dest.y, dest.y + top, dest.bottom() - bottom, dest.bottom()];
        let us = [sx, sx + left, source.right() - right, source.right()];
        let vs = [sy, sy + top, source.bottom() - bottom, source.bottom()];
        for row in 0..3 {
            for column in 0..3 {
                let cell = Rect::new(
                    xs[column],
                    ys[row],
                    xs[column + 1] - xs[column],
                    ys[row + 1] - ys[row],
                );
                let top_left = self.uv(texture, us[column], vs[row]);
                let bottom_right = self.uv(texture, us[column + 1], vs[row + 1]);
                let uvs = [
                    top_left,
                    [bottom_right[0], top_left[1]],
                    bottom_right,
                    [top_left[0], bottom_right[1]],
                ];
                self.quad_in(cell, uvs, [WHITE; 4], texture);
            }
        }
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
        self.quad_in(rect, uvs, colors, TextureSource::Atlas);
    }

    /// The texture coordinates of `source`'s corners in reading order: top-left, top-right,
    /// bottom-right, bottom-left.
    fn full_uvs(&self, source: Rect, texture: TextureSource) -> [[f32; 2]; 4] {
        let top_left = self.uv(texture, source.x, source.y);
        let bottom_right = self.uv(texture, source.right(), source.bottom());
        [
            top_left,
            [bottom_right[0], top_left[1]],
            bottom_right,
            [top_left[0], bottom_right[1]],
        ]
    }

    /// A texel position in `texture` as normalized texture coordinates.
    fn uv(&self, texture: TextureSource, x: i32, y: i32) -> [f32; 2] {
        match texture {
            TextureSource::Atlas => Atlas::uv(x, y),
            TextureSource::Theme => {
                let (width, height) = self.theme_size;
                if width == 0 || height == 0 {
                    return [0.0, 0.0];
                }
                [x as f32 / width as f32, y as f32 / height as f32]
            }
            // Viewports use their whole texture; nothing maps texels into them.
            TextureSource::Viewport(_) => [0.0, 0.0],
        }
    }

    /// [`quad`](Self::quad) sampling `texture` instead of the atlas.
    fn quad_in(
        &mut self,
        rect: Rect,
        uvs: [[f32; 2]; 4],
        colors: [Color; 4],
        texture: TextureSource,
    ) {
        self.quad_at(rect, uvs, colors, texture, true);
    }

    /// Adds a quad at either logical (`to_device`) or device coordinates.
    fn quad_at(
        &mut self,
        rect: Rect,
        uvs: [[f32; 2]; 4],
        colors: [Color; 4],
        texture: TextureSource,
        to_device: bool,
    ) {
        if rect.is_empty() {
            return;
        }
        let clip = self.clips.last().copied();
        let s = self.scale;
        let (scale_x, scale_y) = if to_device { (s, s) } else { (1, 1) };
        let (mut left, mut top, mut right, mut bottom) = (
            rect.x * scale_x,
            rect.y * scale_y,
            rect.right() * scale_x,
            rect.bottom() * scale_y,
        );
        if let Some(&(origin, zoom)) = self.transforms.last() {
            let ox = (origin.x * s) as f32;
            let oy = (origin.y * s) as f32;
            left = (ox + left as f32 * zoom).round() as i32;
            top = (oy + top as f32 * zoom).round() as i32;
            right = (ox + right as f32 * zoom).round() as i32;
            bottom = (oy + bottom as f32 * zoom).round() as i32;
        }
        let device_rect = Rect::new(left, top, right - left, bottom - top);
        let device_clip =
            clip.map(|clip| Rect::new(clip.x * s, clip.y * s, clip.width * s, clip.height * s));
        if device_clip.is_some_and(|clip| intersect(clip, device_rect).is_empty()) {
            return;
        }
        let (left, top, right, bottom) = (left as f32, top as f32, right as f32, bottom as f32);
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

/// The atlas coordinates of `source`'s corners in reading order: top-left, top-right,
/// bottom-right, bottom-left.
fn image_uvs(source: Rect) -> [[f32; 2]; 4] {
    let top_left = Atlas::uv(source.x, source.y);
    let bottom_right = Atlas::uv(source.right(), source.bottom());
    [
        top_left,
        [bottom_right[0], top_left[1]],
        bottom_right,
        [top_left[0], bottom_right[1]],
    ]
}

pub(crate) fn intersect(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    Rect::new(x, y, (right - x).max(0), (bottom - y).max(0))
}

/// Shrinks the far margin when a 9-slice does not fit `dest` or `source`, so no slice ends
/// up inverted. The near margin is kept when it can be; otherwise it fills the space.
fn fit_margins(near: i32, far: i32, dest: i32, source: i32) -> (i32, i32) {
    let limit = dest.min(source).max(0);
    let far = far.clamp(0, limit);
    let near = near.clamp(0, limit - far);
    (near, far)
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
    fn rotated_images_permute_the_source_corners() {
        let mut list = DrawList::new();
        list.reset(1);
        let source = Rect::new(2, 4, 5, 3);
        list.image_device_rotated(
            Rect::new(10, 20, 3, 5),
            source,
            Color::rgb(0),
            TextRotation::Cw90,
        );
        let positions: Vec<_> = list.vertices.iter().map(|v| v.position).collect();
        let uvs: Vec<_> = list.vertices.iter().map(|v| v.uv).collect();
        assert_eq!(
            positions,
            [[10.0, 20.0], [13.0, 20.0], [13.0, 25.0], [10.0, 25.0]]
        );
        assert_eq!(
            uvs,
            [
                Atlas::uv(source.x, source.bottom()),
                Atlas::uv(source.x, source.y),
                Atlas::uv(source.right(), source.y),
                Atlas::uv(source.right(), source.bottom()),
            ]
        );
    }

    #[test]
    fn downscaled_image_samples_are_biased_off_texel_boundaries() {
        // A 32 px image drawn 16 px wide samples at texel 1, 3, ... in the source. Without
        // a bias those are exact texel boundaries where nearest sampling has no unique
        // answer, and GPUs choose different neighbours (the mail caption icon snapshots
        // differed between lavapipe and hardware). The bias must pick the higher texel
        // without moving ordinary samples noticeably.
        let source = Rect::new(10, 20, 32, 32);
        let uvs = image_uvs(source);
        let tx =
            (uvs[0][0] + (uvs[1][0] - uvs[0][0]) * (0.5 / 16.0)) * crate::render::ATLAS_SIZE as f32;
        assert!(
            (11.0..11.5).contains(&tx) && tx > 11.0,
            "the first sample is just inside texel 11, not on its boundary: {tx}"
        );
        let ty =
            (uvs[0][1] + (uvs[3][1] - uvs[0][1]) * (0.5 / 16.0)) * crate::render::ATLAS_SIZE as f32;
        assert!(
            (21.0..21.5).contains(&ty) && ty > 21.0,
            "the vertical sample is biased the same way: {ty}"
        );
    }

    #[test]
    fn counter_clockwise_images_sample_the_opposite_corners() {
        let mut list = DrawList::new();
        list.reset(1);
        let source = Rect::new(2, 4, 5, 3);
        list.image_device_rotated(
            Rect::new(10, 20, 3, 5),
            source,
            Color::rgb(0),
            TextRotation::Ccw90,
        );
        let uvs: Vec<_> = list.vertices.iter().map(|v| v.uv).collect();
        assert_eq!(
            uvs,
            [
                Atlas::uv(source.right(), source.y),
                Atlas::uv(source.right(), source.bottom()),
                Atlas::uv(source.x, source.bottom()),
                Atlas::uv(source.x, source.y),
            ]
        );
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
                    texture: TextureSource::Atlas,
                },
                Batch {
                    clip: Some(Rect::new(2, 2, 20, 20)),
                    indices: 12..18,
                    texture: TextureSource::Atlas,
                },
                // Nested clips intersect: (5,5)-(11,11) logical.
                Batch {
                    clip: Some(Rect::new(10, 10, 12, 12)),
                    indices: 18..24,
                    texture: TextureSource::Atlas,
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
        let textures: Vec<TextureSource> = list.batches().iter().map(|b| b.texture).collect();
        assert_eq!(
            textures,
            [
                TextureSource::Atlas,
                TextureSource::Viewport(7),
                TextureSource::Atlas
            ]
        );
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

    /// The corners of each quad in the list, in emission order.
    fn corners(list: &DrawList) -> Vec<[[f32; 2]; 4]> {
        list.vertices
            .as_chunks::<4>()
            .0
            .iter()
            .map(|quad| {
                [
                    quad[0].position,
                    quad[1].position,
                    quad[2].position,
                    quad[3].position,
                ]
            })
            .collect()
    }

    /// The texture coordinates of each quad, in emission order.
    fn quad_uvs(list: &DrawList) -> Vec<[[f32; 2]; 4]> {
        list.vertices
            .as_chunks::<4>()
            .0
            .iter()
            .map(|quad| [quad[0].uv, quad[1].uv, quad[2].uv, quad[3].uv])
            .collect()
    }

    /// A 9-slice over a 32-texel theme texture, in the order the list emits it: the top row,
    /// then the middle, then the bottom.
    fn slice(scale: i32) -> DrawList {
        let mut list = DrawList::new();
        list.reset(scale);
        list.set_theme_size((32, 32));
        list.nine_slice(
            Rect::new(10, 20, 20, 30),
            Rect::new(4, 4, 8, 8),
            PartMargins::all(2),
            TextureSource::Theme,
        );
        list
    }

    #[test]
    fn nine_slice_slices_corners_edges_and_the_centre() {
        let list = slice(1);
        assert_eq!(list.batches().len(), 1, "one texture, one batch");
        assert_eq!(list.batches()[0].texture, TextureSource::Theme);
        assert_eq!(
            corners(&list),
            [
                [[10.0, 20.0], [12.0, 20.0], [12.0, 22.0], [10.0, 22.0]],
                [[12.0, 20.0], [28.0, 20.0], [28.0, 22.0], [12.0, 22.0]],
                [[28.0, 20.0], [30.0, 20.0], [30.0, 22.0], [28.0, 22.0]],
                [[10.0, 22.0], [12.0, 22.0], [12.0, 48.0], [10.0, 48.0]],
                [[12.0, 22.0], [28.0, 22.0], [28.0, 48.0], [12.0, 48.0]],
                [[28.0, 22.0], [30.0, 22.0], [30.0, 48.0], [28.0, 48.0]],
                [[10.0, 48.0], [12.0, 48.0], [12.0, 50.0], [10.0, 50.0]],
                [[12.0, 48.0], [28.0, 48.0], [28.0, 50.0], [12.0, 50.0]],
                [[28.0, 48.0], [30.0, 48.0], [30.0, 50.0], [28.0, 50.0]],
            ]
        );
        let texel = |x: f32, y: f32| [x / 32.0, y / 32.0];
        assert_eq!(
            quad_uvs(&list),
            [
                [
                    texel(4.0, 4.0),
                    texel(6.0, 4.0),
                    texel(6.0, 6.0),
                    texel(4.0, 6.0)
                ],
                [
                    texel(6.0, 4.0),
                    texel(10.0, 4.0),
                    texel(10.0, 6.0),
                    texel(6.0, 6.0)
                ],
                [
                    texel(10.0, 4.0),
                    texel(12.0, 4.0),
                    texel(12.0, 6.0),
                    texel(10.0, 6.0)
                ],
                [
                    texel(4.0, 6.0),
                    texel(6.0, 6.0),
                    texel(6.0, 10.0),
                    texel(4.0, 10.0)
                ],
                [
                    texel(6.0, 6.0),
                    texel(10.0, 6.0),
                    texel(10.0, 10.0),
                    texel(6.0, 10.0)
                ],
                [
                    texel(10.0, 6.0),
                    texel(12.0, 6.0),
                    texel(12.0, 10.0),
                    texel(10.0, 10.0)
                ],
                [
                    texel(4.0, 10.0),
                    texel(6.0, 10.0),
                    texel(6.0, 12.0),
                    texel(4.0, 12.0)
                ],
                [
                    texel(6.0, 10.0),
                    texel(10.0, 10.0),
                    texel(10.0, 12.0),
                    texel(6.0, 12.0)
                ],
                [
                    texel(10.0, 10.0),
                    texel(12.0, 10.0),
                    texel(12.0, 12.0),
                    texel(10.0, 12.0)
                ],
            ]
        );
    }

    #[test]
    fn nine_slice_corners_keep_their_texels_at_scale_two() {
        let list = slice(2);
        let texel = |x: f32, y: f32| [x / 32.0, y / 32.0];
        assert_eq!(
            corners(&list),
            [
                [[20.0, 40.0], [24.0, 40.0], [24.0, 44.0], [20.0, 44.0]],
                [[24.0, 40.0], [56.0, 40.0], [56.0, 44.0], [24.0, 44.0]],
                [[56.0, 40.0], [60.0, 40.0], [60.0, 44.0], [56.0, 44.0]],
                [[20.0, 44.0], [24.0, 44.0], [24.0, 96.0], [20.0, 96.0]],
                [[24.0, 44.0], [56.0, 44.0], [56.0, 96.0], [24.0, 96.0]],
                [[56.0, 44.0], [60.0, 44.0], [60.0, 96.0], [56.0, 96.0]],
                [[20.0, 96.0], [24.0, 96.0], [24.0, 100.0], [20.0, 100.0]],
                [[24.0, 96.0], [56.0, 96.0], [56.0, 100.0], [24.0, 100.0]],
                [[56.0, 96.0], [60.0, 96.0], [60.0, 100.0], [56.0, 100.0]],
            ]
        );
        // The UVs are the same as at 1x: a corner texel covers 2×2 device pixels.
        assert_eq!(
            &quad_uvs(&list)[..1],
            &[[
                texel(4.0, 4.0),
                texel(6.0, 4.0),
                texel(6.0, 6.0),
                texel(4.0, 6.0)
            ]]
        );
    }

    #[test]
    fn nine_slice_with_no_margins_is_one_stretched_quad() {
        let mut list = DrawList::new();
        list.reset(1);
        list.set_theme_size((32, 32));
        list.nine_slice(
            Rect::new(10, 20, 20, 30),
            Rect::new(4, 4, 8, 8),
            PartMargins::default(),
            TextureSource::Theme,
        );
        assert_eq!(list.batches().len(), 1);
        assert_eq!(
            corners(&list),
            [[[10.0, 20.0], [30.0, 20.0], [30.0, 50.0], [10.0, 50.0]]]
        );
        let texel = |x: f32, y: f32| [x / 32.0, y / 32.0];
        assert_eq!(
            quad_uvs(&list),
            [[
                texel(4.0, 4.0),
                texel(12.0, 4.0),
                texel(12.0, 12.0),
                texel(4.0, 12.0)
            ]]
        );
    }

    #[test]
    fn nine_slice_is_clipped_as_a_whole() {
        let mut list = DrawList::new();
        list.reset(1);
        list.set_theme_size((32, 32));
        list.push_clip(Rect::new(0, 0, 10, 10));
        list.nine_slice(
            Rect::new(10, 20, 20, 30),
            Rect::new(4, 4, 8, 8),
            PartMargins::all(2),
            TextureSource::Theme,
        );
        assert!(list.vertices.is_empty(), "nothing shows through the clip");
        list.pop_clip();
        list.push_clip(Rect::new(11, 20, 100, 100));
        list.nine_slice(
            Rect::new(10, 20, 20, 30),
            Rect::new(4, 4, 8, 8),
            PartMargins::all(2),
            TextureSource::Theme,
        );
        assert_eq!(list.vertices.len(), 36, "partial clips use the scissor");
    }

    #[test]
    fn nine_slice_shrinks_margins_that_do_not_fit() {
        let mut list = DrawList::new();
        list.reset(1);
        list.set_theme_size((32, 32));
        list.nine_slice(
            Rect::new(0, 0, 3, 3),
            Rect::new(4, 4, 8, 8),
            PartMargins::all(2),
            TextureSource::Theme,
        );
        // Corners stay in order and none is inverted.
        for quad in corners(&list) {
            for [x, y] in quad {
                assert!((0.0..=3.0).contains(&x) && (0.0..=3.0).contains(&y));
            }
        }
        assert_eq!(list.batches().len(), 1);
    }

    #[test]
    fn nine_slice_keeps_the_far_border_when_the_near_margin_is_tall() {
        let mut list = DrawList::new();
        list.reset(1);
        list.set_theme_size((32, 32));
        list.nine_slice(
            Rect::new(0, 0, 10, 10),
            Rect::new(0, 0, 8, 20),
            PartMargins {
                left: 2,
                top: 16,
                right: 2,
                bottom: 2,
            },
            TextureSource::Theme,
        );
        let quads = corners(&list);
        assert_eq!(quads.len(), 6, "the zero-height middle row emits nothing");
        for quad in &quads[..3] {
            for [_, y] in quad {
                assert!(
                    *y <= 8.0,
                    "the near slice must stop short of the far border"
                );
            }
        }
        for quad in &quads[3..] {
            for [_, y] in quad {
                assert!(
                    (8.0..=10.0).contains(y),
                    "the far border must occupy the last two pixels"
                );
            }
        }
    }
}
