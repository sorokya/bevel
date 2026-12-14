//! Opt-in flat command bars: the Office XP-era look Visual Studio .NET 2002 used for its
//! menu bar, popup menus and toolbars.
//!
//! The style is original art: every colour is derived from the active [`Scheme`] with the
//! blends in [`flat_colors`], so it follows Classic system colours and the XP/Vista Luna and
//! Aero schemes. The default is [`CommandBarStyle::Native`], the theme's own menu and toolbar
//! drawing, so existing apps and snapshots do not change.
//!
//! Measurements are recorded in [docs/milestones/M6.md](../../../docs/milestones/M6.md):
//! a 1 px dark popup frame, a near-white body, a 24 px icon gutter whose captions start 32 px
//! in, 22 px items, 3 px separators that start at the caption column, and a 16×16 icon cell.
//! The hot fill is `lerp(highlight, window, 0.7)` and its border is the highlight colour;
//! the checked fill is the same blend at 0.87 and the pressed fill at 0.50.

use crate::{color::Color, theme::classic::Scheme};

/// How menus and toolbars are drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CommandBarStyle {
    /// The active theme's own menus and toolbars (Classic bevels, XP/Vista theme parts).
    #[default]
    Native,
    /// Flat command bars: a flat menu bar with attached open titles, popups with an icon
    /// gutter and a highlight border, and flat toolbars with a dotted gripper.
    Flat,
}

impl CommandBarStyle {
    /// Whether this is [`CommandBarStyle::Flat`].
    pub const fn is_flat(self) -> bool {
        matches!(self, Self::Flat)
    }
}

/// The colours a flat command bar derives from a scheme.
///
/// The formulas are integer blends, with the second argument's weight in 0–255:
///
/// | Part | Formula |
/// |---|---|
/// | command bar / toolbar face | `lerp(button_face, window, 0.10)` |
/// | menu body | `lerp(window, button_face, 0.06)` |
/// | icon gutter / open title | `lerp(button_face, window, 0.40)` |
/// | popup frame | `lerp(button_shadow, button_text, 0.30)` |
/// | hot fill | `lerp(highlight, window, 0.70)` |
/// | hot border | `highlight` |
/// | pressed fill | `lerp(highlight, window, 0.50)` |
/// | checked fill | `lerp(highlight, window, 0.87)` |
/// | separator | `lerp(frame, menu body, 0.43)` |
/// | gripper dots | `lerp(button_shadow, button_face, 0.25)` |
#[derive(Debug, Clone, Copy)]
pub(crate) struct FlatColors {
    /// The flat menu bar and toolbar background.
    pub bar: Color,
    /// A popup menu's near-white body.
    pub body: Color,
    /// The icon column (and an open top-level title's fill).
    pub gutter: Color,
    /// The 1 px popup frame and the open title's three-sided frame.
    pub border: Color,
    /// A hot item's fill.
    pub hot: Color,
    /// A hot item's 1 px selection border.
    pub hot_border: Color,
    /// A hot item's text: the normal menu colour, which stays readable on the pale fill.
    pub hot_text: Color,
    /// A pressed toolbar button's deeper fill.
    pub pressed: Color,
    /// A checked or latched toolbar button's pale fill.
    pub checked: Color,
    /// A menu separator or toolbar divider line.
    pub separator: Color,
    /// The dotted toolbar gripper.
    pub grip: Color,
    /// Ordinary menu and toolbar text.
    pub text: Color,
    /// Disabled text; disabled icons use [`PaintCx::disabled_image`](crate::paint::PaintCx).
    pub disabled: Color,
}

/// Blends `a` toward `b`; `t` is the weight of `b` in 0–255, rounding half up.
pub(crate) fn lerp(a: Color, b: Color, t: u8) -> Color {
    let t = t as u16;
    let mix = |x: u8, y: u8| ((x as u16 * (255 - t) + y as u16 * t + 127) / 255) as u8;
    Color::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b), mix(a.a, b.a))
}

/// Derives the flat command bar colours from a Classic or theme scheme.
pub(crate) fn flat_colors(s: &Scheme) -> FlatColors {
    let frame = lerp(s.button_shadow, s.button_text, 77);
    let body = lerp(s.window, s.button_face, 15);
    FlatColors {
        bar: lerp(s.button_face, s.window, 26),
        body,
        gutter: lerp(s.button_face, s.window, 102),
        border: frame,
        hot: lerp(s.highlight, s.window, 179),
        hot_border: s.highlight,
        hot_text: s.menu_text,
        pressed: lerp(s.highlight, s.window, 128),
        checked: lerp(s.highlight, s.window, 222),
        separator: lerp(frame, body, 110),
        grip: lerp(s.button_shadow, s.button_face, 64),
        text: s.menu_text,
        disabled: s.gray_text,
    }
}

// --- Geometry (measured from Visual Studio .NET 2002's File menu) -------------------------

/// A flat popup's 1 px frame.
pub(crate) const POPUP_BORDER: i32 = 1;
/// The icon gutter inside the frame.
pub(crate) const GUTTER: i32 = 24;
/// Where a popup caption starts: the gutter plus 8 px.
pub(crate) const CHECK_COLUMN: i32 = 32;
/// The height of an ordinary flat popup item.
pub(crate) const ITEM_HEIGHT: i32 = 22;
/// The tight separator row between groups (HookMenu's measured 3 px for Office XP).
pub(crate) const SEPARATOR_HEIGHT: i32 = 3;
/// Where a separator line starts; separators align with the captions, not the gutter.
pub(crate) const SEPARATOR_INDENT: i32 = 32;
/// The soft shadow a flat popup casts down and right (the XP menu shadow effect).
pub(crate) const SHADOW: i32 = 5;
/// The width of the toolbar's dotted gripper.
pub(crate) const GRIP_WIDTH: i32 = 9;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lerp_reaches_both_ends_and_rounds_half_up() {
        let a = Color::rgb(0x000000);
        let b = Color::rgb(0xffffff);
        assert_eq!(lerp(a, b, 0), a);
        assert_eq!(lerp(a, b, 255), b);
        assert_eq!(lerp(a, b, 128), Color::rgb(0x808080));
        assert_eq!(lerp(Color::rgb(0x0a246a), b, 179), Color::rgb(0xb6bed3));
    }

    #[test]
    fn the_office_xp_hot_fill_matches_the_measured_classic_pixels() {
        // Visual Studio .NET 2002's File menu on the Classic scheme: the hot row is
        // #b6bed2 (one blue level from the GIF's palette) and its border #0a246a.
        let colors = flat_colors(&Scheme::windows_standard());
        assert_eq!(colors.hot, Color::rgb(0xb6bed3));
        assert_eq!(colors.hot_border, Color::rgb(0x0a246a));
        assert_eq!(colors.checked, Color::rgb(0xdfe3ec));
        assert_eq!(colors.pressed, Color::rgb(0x8592b5));
    }
}
