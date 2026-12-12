//! The role map that tells recoloring where each atlas pixel's color comes from.
//!
//! `atlas.roles.png` is an RGB image with one entry per atlas pixel (DESIGN.md §7.3):
//! `R` and `G` are one-based indices into the theme's role names, and `B` is the blend
//! between them. Index 0 in either channel means "no role". Item 5 uses this to recolor the
//! atlas once per scheme; this module only reads and validates it.

use crate::image::Image;

/// One role-map pixel: two role indices and the blend between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RolePixel {
    /// The role at `R`, one-based (`None` for 0).
    pub first: Option<u8>,
    /// The role at `G`, one-based (`None` for 0).
    pub second: Option<u8>,
    /// The blend from `first` (0) to `second` (255).
    pub blend: u8,
}

/// A theme's role map, decoded from `atlas.roles.png`.
#[derive(Debug, Clone)]
pub(crate) struct RoleMap {
    image: Image,
}

impl RoleMap {
    pub(crate) fn from_image(image: Image) -> Self {
        Self { image }
    }

    pub(crate) fn width(&self) -> u32 {
        self.image.width()
    }

    pub(crate) fn height(&self) -> u32 {
        self.image.height()
    }

    /// The role entry at (`x`, `y`). Panics outside the image.
    pub(crate) fn pixel(&self, x: u32, y: u32) -> RolePixel {
        let at = ((y * self.width() + x) * 4) as usize;
        let bytes = &self.image.rgba()[at..at + 4];
        RolePixel {
            first: role(bytes[0]),
            second: role(bytes[1]),
            blend: bytes[2],
        }
    }
}

fn role(index: u8) -> Option<u8> {
    (index != 0).then_some(index)
}
