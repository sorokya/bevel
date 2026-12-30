//! A CPU-side RGBA texture atlas that the backend mirrors on the GPU.
//!
//! Everything textured (glyphs now, images and theme parts later) lives in one atlas so the
//! whole UI draws with a single pipeline and texture. The top-left texel is opaque white, so
//! solid fills sample it and stay in the same batch as text.

use crate::geometry::Rect;

pub(crate) const ATLAS_SIZE: u32 = 2048;

/// Space left between allocations so nearest sampling never bleeds into a neighbor.
const PADDING: u32 = 1;

/// How far, in texels, sampled texture corners are nudged past an edge. An exact even
/// downscale maps pixel centres exactly onto texel boundaries, where nearest sampling has
/// no unique answer and GPUs choose differently; nudging toward the higher texel makes every
/// backend choose the same one.
const SAMPLE_BIAS: f32 = 1.0 / 512.0;

pub(crate) struct Atlas {
    pixels: Vec<u8>,
    /// Shelves: (y, height, next free x).
    shelves: Vec<(u32, u32, u32)>,
    next_y: u32,
    /// The region changed since the last upload, in texels.
    dirty: Option<Rect>,
    /// An allocation failed since the last `take_overflow`.
    overflowed: bool,
}

impl Atlas {
    pub fn new() -> Self {
        let mut atlas = Self {
            pixels: vec![0; (ATLAS_SIZE * ATLAS_SIZE * 4) as usize],
            shelves: Vec::new(),
            next_y: 0,
            dirty: None,
            overflowed: false,
        };
        let white = atlas.allocate(1, 1).expect("an empty atlas has room");
        debug_assert_eq!((white.x, white.y), (0, 0));
        atlas.write(white, &[0xff; 4]);
        atlas
    }

    /// Reserves a `width × height` region, or `None` if the atlas is full.
    pub fn allocate(&mut self, width: u32, height: u32) -> Option<Rect> {
        let region = self.try_allocate(width, height);
        self.overflowed |= region.is_none();
        region
    }

    /// Whether an allocation failed since the last call: the frame is missing something,
    /// and the atlas should start over.
    pub fn take_overflow(&mut self) -> bool {
        std::mem::take(&mut self.overflowed)
    }

    fn try_allocate(&mut self, width: u32, height: u32) -> Option<Rect> {
        if width == 0 || height == 0 || width > ATLAS_SIZE || height > ATLAS_SIZE {
            return None;
        }
        let (w, h) = (width + PADDING, height + PADDING);
        // First shelf that is tall enough (but not wastefully so) with room left.
        let shelf = self.shelves.iter_mut().find(|(_, shelf_h, next_x)| {
            h <= *shelf_h && h * 2 > *shelf_h && next_x + w <= ATLAS_SIZE
        });
        let (x, y) = match shelf {
            Some((y, _, next_x)) => {
                let x = *next_x;
                *next_x += w;
                (x, *y)
            }
            None => {
                if self.next_y + h > ATLAS_SIZE {
                    return None;
                }
                let y = self.next_y;
                self.next_y += h;
                self.shelves.push((y, h, w));
                (0, y)
            }
        };
        Some(Rect::new(x as i32, y as i32, width as i32, height as i32))
    }

    /// Copies tightly packed RGBA rows into `region`.
    pub fn write(&mut self, region: Rect, rgba: &[u8]) {
        let width = region.width as usize;
        debug_assert_eq!(rgba.len(), width * region.height as usize * 4);
        for (row, source) in rgba.chunks_exact(width * 4).enumerate() {
            let start = ((region.y as usize + row) * ATLAS_SIZE as usize + region.x as usize) * 4;
            self.pixels[start..start + width * 4].copy_from_slice(source);
        }
        self.dirty = Some(match self.dirty {
            Some(dirty) => union(dirty, region),
            None => region,
        });
    }

    /// Takes the region that changed since the last call, with the full pixel buffer.
    pub fn take_dirty(&mut self) -> Option<(Rect, &[u8])> {
        self.dirty
            .take()
            .map(|dirty| (dirty, self.pixels.as_slice()))
    }

    /// Texture coordinates of the white texel's center.
    pub fn white_uv() -> [f32; 2] {
        [0.5 / ATLAS_SIZE as f32, 0.5 / ATLAS_SIZE as f32]
    }

    /// Converts a texel edge position to texture coordinates, biased slightly into the
    /// texel at `x`/`y` so nearest sampling is deterministic on every backend.
    pub fn uv(x: i32, y: i32) -> [f32; 2] {
        let bias = SAMPLE_BIAS / ATLAS_SIZE as f32;
        [
            x as f32 / ATLAS_SIZE as f32 + bias,
            y as f32 / ATLAS_SIZE as f32 + bias,
        ]
    }
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(
        x,
        y,
        a.right().max(b.right()) - x,
        a.bottom().max(b.bottom()) - y,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocations_do_not_overlap() {
        let mut atlas = Atlas::new();
        let regions: Vec<Rect> = (0..200)
            .map(|i| atlas.allocate(5 + i % 9, 13).unwrap())
            .collect();
        for (i, a) in regions.iter().enumerate() {
            for b in &regions[i + 1..] {
                let overlap =
                    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
                assert!(!overlap, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn white_texel_is_reserved_and_dirty() {
        let mut atlas = Atlas::new();
        let (dirty, pixels) = atlas.take_dirty().unwrap();
        assert_eq!(dirty, Rect::new(0, 0, 1, 1));
        assert_eq!(&pixels[..4], &[0xff; 4]);
        assert!(atlas.take_dirty().is_none());
    }

    #[test]
    fn oversized_requests_fail() {
        assert!(Atlas::new().allocate(ATLAS_SIZE + 1, 1).is_none());
    }
}
