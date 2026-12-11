//! The Classic theme: drawn in code from system colors and metrics (DESIGN.md §7.3).
//!
//! M0 hardcodes the schemes in Rust; scheme files come later.

use crate::color::Color;

/// The Win32 system colors the Classic theme draws with. Field names follow the
/// `COLOR_*` constants (`COLOR_BTNFACE` is `button_face`, and so on).
#[derive(Debug, Clone, PartialEq)]
pub struct Scheme {
    pub name: &'static str,
    pub desktop: Color,
    pub active_border: Color,
    pub inactive_border: Color,
    pub active_caption: Color,
    pub gradient_active_caption: Color,
    pub inactive_caption: Color,
    pub gradient_inactive_caption: Color,
    pub caption_text: Color,
    pub inactive_caption_text: Color,
    pub button_face: Color,
    pub button_highlight: Color,
    pub button_light: Color,
    pub button_shadow: Color,
    pub button_dark_shadow: Color,
    pub button_text: Color,
    pub window: Color,
    pub window_text: Color,
    /// `COLOR_WINDOWFRAME`: the outline of default buttons.
    pub window_frame: Color,
    /// `COLOR_GRAYTEXT`.
    pub gray_text: Color,
}

impl Scheme {
    /// "Windows Standard" as shipped with Windows 98: gray faces, navy-to-blue captions and a
    /// teal desktop.
    pub fn windows_standard() -> Self {
        Self {
            name: "Windows Standard",
            desktop: Color::rgb(0x008080),
            active_border: Color::rgb(0xc0c0c0),
            inactive_border: Color::rgb(0xc0c0c0),
            active_caption: Color::rgb(0x000080),
            gradient_active_caption: Color::rgb(0x1084d0),
            inactive_caption: Color::rgb(0x808080),
            gradient_inactive_caption: Color::rgb(0xb5b5b5),
            caption_text: Color::rgb(0xffffff),
            inactive_caption_text: Color::rgb(0xc0c0c0),
            button_face: Color::rgb(0xc0c0c0),
            button_highlight: Color::rgb(0xffffff),
            button_light: Color::rgb(0xdfdfdf),
            button_shadow: Color::rgb(0x808080),
            button_dark_shadow: Color::rgb(0x000000),
            button_text: Color::rgb(0x000000),
            window: Color::rgb(0xffffff),
            window_text: Color::rgb(0x000000),
            window_frame: Color::rgb(0x000000),
            gray_text: Color::rgb(0x808080),
        }
    }

    /// "Windows Classic" as shipped with Windows 2000 and XP: warmer gray faces and a
    /// dark-blue caption gradient.
    pub fn windows_classic() -> Self {
        Self {
            name: "Windows Classic",
            desktop: Color::rgb(0x3a6ea5),
            active_border: Color::rgb(0xd4d0c8),
            inactive_border: Color::rgb(0xd4d0c8),
            active_caption: Color::rgb(0x0a246a),
            gradient_active_caption: Color::rgb(0xa6caf0),
            inactive_caption: Color::rgb(0x808080),
            gradient_inactive_caption: Color::rgb(0xc0c0c0),
            caption_text: Color::rgb(0xffffff),
            inactive_caption_text: Color::rgb(0xd4d0c8),
            button_face: Color::rgb(0xd4d0c8),
            button_highlight: Color::rgb(0xffffff),
            button_light: Color::rgb(0xd4d0c8),
            button_shadow: Color::rgb(0x808080),
            button_dark_shadow: Color::rgb(0x404040),
            button_text: Color::rgb(0x000000),
            window: Color::rgb(0xffffff),
            window_text: Color::rgb(0x000000),
            window_frame: Color::rgb(0x000000),
            gray_text: Color::rgb(0x808080),
        }
    }
}

impl Default for Scheme {
    fn default() -> Self {
        Self::windows_standard()
    }
}
