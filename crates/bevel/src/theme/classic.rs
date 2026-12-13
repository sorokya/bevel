//! The Classic theme: drawn in code from system colors and metrics (DESIGN.md §7.3).
//!
//! A [`Scheme`] is the Windows 98/2000 "Appearance" table: system colors and a few sizes. The
//! built-in schemes are defined here in Rust; others load from RON files
//! ([`Scheme::from_ron`]), such as those in the repository's `assets/schemes/`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    Error,
    color::Color,
    error::ErrorKind,
    geometry::{Rect, Size},
    render::DrawList,
};

/// The Win32 system colors and metrics the Classic theme draws with. Color names follow the
/// `COLOR_*` constants (`COLOR_BTNFACE` is `button_face`, and so on).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scheme {
    pub name: String,
    pub desktop: Color,
    /// `COLOR_APPWORKSPACE`: the background behind MDI windows.
    pub app_workspace: Color,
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
    /// Selected text and items.
    pub highlight: Color,
    pub highlight_text: Color,
    /// `COLOR_HOTLIGHT`: hot-tracked items.
    pub hot_light: Color,
    pub menu: Color,
    pub menu_text: Color,
    /// `COLOR_SCROLLBAR`: the track of a scroll bar.
    pub scrollbar: Color,
    /// `COLOR_INFOBK`: tooltips.
    pub info_background: Color,
    pub info_text: Color,
    /// Named colors a data-driven theme's atlas is recolored from (DESIGN.md §7.3). Classic
    /// schemes leave this empty; XP and Vista schemes fill in names the theme declares in its
    /// manifest. The name is the role's name, not an index.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roles: BTreeMap<String, Color>,
    pub metrics: Metrics,
}

/// Sizes from the Appearance dialog, in logical pixels at 96 DPI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metrics {
    /// "Active Window Border": a resizable window's frame is this plus 3 pixels wide
    /// (`SM_CXFRAME`).
    pub border_width: i32,
    /// "Active Title Bar": the caption's height, not counting the line below it.
    pub caption_height: i32,
    /// "Caption Buttons": the width of the minimize, maximize and close buttons. They are 4
    /// pixels shorter than the caption.
    pub caption_button_width: i32,
    /// "Scrollbar": the width of a vertical scroll bar (`SM_CXVSCROLL`).
    pub scrollbar_size: i32,
    /// "Menu": the height of a menu bar line, not counting the line below it.
    pub menu_height: i32,
}

impl Default for Metrics {
    /// The Windows 98 and 2000 defaults.
    fn default() -> Self {
        Self {
            border_width: 1,
            caption_height: 18,
            caption_button_width: 16,
            scrollbar_size: 16,
            menu_height: 18,
        }
    }
}

impl Metrics {
    /// The width of a resizable window's frame.
    pub(crate) fn frame(&self) -> i32 {
        self.border_width.max(0) + 3
    }

    /// The size of a caption button.
    pub(crate) fn caption_button(&self) -> Size {
        Size::new(self.caption_button_width, (self.caption_height - 4).max(1))
    }
}

impl Scheme {
    /// "Windows Standard": the default color scheme of Windows 2000 and of XP's classic
    /// style. Warm gray faces, a dark-blue to light-blue caption gradient and a #404040 dark
    /// shadow over the teal desktop.
    pub fn windows_standard() -> Self {
        Self {
            name: "Windows Standard".to_owned(),
            desktop: Color::rgb(0x008080),
            app_workspace: Color::rgb(0x808080),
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
            highlight: Color::rgb(0x0a246a),
            highlight_text: Color::rgb(0xffffff),
            hot_light: Color::rgb(0x000080),
            menu: Color::rgb(0xd4d0c8),
            menu_text: Color::rgb(0x000000),
            scrollbar: Color::rgb(0xd4d0c8),
            info_background: Color::rgb(0xffffe1),
            info_text: Color::rgb(0x000000),
            roles: BTreeMap::new(),
            metrics: Metrics::default(),
        }
    }

    /// "Windows Classic": the older Windows 95/98 gray scheme. Silver-gray faces, a
    /// navy-to-blue caption gradient and a black dark shadow over the blue desktop.
    pub fn windows_classic() -> Self {
        Self {
            name: "Windows Classic".to_owned(),
            desktop: Color::rgb(0x3a6ea5),
            app_workspace: Color::rgb(0x808080),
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
            highlight: Color::rgb(0x000080),
            highlight_text: Color::rgb(0xffffff),
            hot_light: Color::rgb(0x000080),
            menu: Color::rgb(0xc0c0c0),
            menu_text: Color::rgb(0x000000),
            scrollbar: Color::rgb(0xc0c0c0),
            info_background: Color::rgb(0xffffe1),
            info_text: Color::rgb(0x000000),
            roles: BTreeMap::new(),
            metrics: Metrics::default(),
        }
    }

    /// Reads a scheme from RON, as written by [`Scheme::to_ron`]. Colors are `"#rrggbb"`
    /// strings. Line endings may be LF or CRLF, so a file saved by Notepad on Windows loads.
    pub fn from_ron(text: &str) -> Result<Scheme, Error> {
        ron::from_str(text).map_err(|error| {
            let start = error.span.start;
            Error::new(
                ErrorKind::Scheme,
                format!(
                    "invalid scheme file, line {} column {}: {}",
                    start.line, start.col, error.code
                ),
            )
        })
    }

    /// Writes the scheme as RON with LF line endings, on every platform, so the same scheme
    /// (and the editor's RON preview) is byte-for-byte identical everywhere. `PrettyConfig`
    /// otherwise defaults to CRLF on Windows.
    pub fn to_ron(&self) -> String {
        let config = ron::ser::PrettyConfig::new()
            .struct_names(true)
            .new_line("\n");
        ron::ser::to_string_pretty(self, config).expect("a scheme always serializes")
    }
}

impl Default for Scheme {
    /// Windows 2000's and XP's classic-style default: **Windows Standard** (d4d0c8).
    fn default() -> Self {
        Self::windows_standard()
    }
}

/// The 3D edges the Classic theme draws, as Win32's `DrawEdge` flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    /// `EDGE_RAISED`: buttons and windows.
    Raised,
    /// `EDGE_SUNKEN`: edit boxes, list boxes and check boxes (`WS_EX_CLIENTEDGE`).
    Sunken,
    /// `EDGE_ETCHED`: group boxes and separators.
    Etched,
    /// `BDR_RAISEDINNER`: a single-pixel raised bevel (VCL's `bvRaised`).
    RaisedThin,
    /// `BDR_SUNKENOUTER`: a single-pixel sunken bevel (VCL's `bvLowered`).
    SunkenThin,
}

/// Draws an edge just inside `rect`. Like `DrawEdge`, the bottom-right lines own the corners
/// they share with the top-left ones.
pub(crate) fn draw_edge(list: &mut DrawList, rect: Rect, edge: Edge, s: &Scheme) {
    let rings: &[[Color; 2]] = match edge {
        Edge::Raised => &[
            [s.button_light, s.button_dark_shadow],
            [s.button_highlight, s.button_shadow],
        ],
        Edge::Sunken => &[
            [s.button_shadow, s.button_highlight],
            [s.button_dark_shadow, s.button_light],
        ],
        Edge::Etched => &[
            [s.button_shadow, s.button_highlight],
            [s.button_highlight, s.button_shadow],
        ],
        Edge::RaisedThin => &[[s.button_highlight, s.button_shadow]],
        Edge::SunkenThin => &[[s.button_shadow, s.button_highlight]],
    };
    for (i, colors) in rings.iter().enumerate() {
        ring(list, rect.inset(i as i32), *colors);
    }
}

/// One ring of a 3D edge: `[top-left color, bottom-right color]`.
pub(crate) fn ring(list: &mut DrawList, rect: Rect, [top_left, bottom_right]: [Color; 2]) {
    if rect.is_empty() {
        return;
    }
    list.fill_rect(Rect::new(rect.x, rect.y, rect.width - 1, 1), top_left);
    list.fill_rect(Rect::new(rect.x, rect.y, 1, rect.height - 1), top_left);
    list.fill_rect(
        Rect::new(rect.x, rect.bottom() - 1, rect.width, 1),
        bottom_right,
    );
    list.fill_rect(
        Rect::new(rect.right() - 1, rect.y, 1, rect.height),
        bottom_right,
    );
}

/// A one-pixel outline just inside `rect`.
pub(crate) fn frame_rect(list: &mut DrawList, rect: Rect, color: Color) {
    ring(list, rect, [color, color]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the built-in schemes to `assets/schemes` (run with `--ignored`).
    #[test]
    #[ignore]
    fn write_scheme_files() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/schemes");
        for (file, scheme) in [
            ("windows-standard.ron", Scheme::windows_standard()),
            ("windows-classic.ron", Scheme::windows_classic()),
        ] {
            std::fs::write(dir.join(file), scheme.to_ron() + "\n").unwrap();
        }
    }

    #[test]
    fn schemes_round_trip_through_ron() {
        for scheme in [Scheme::windows_standard(), Scheme::windows_classic()] {
            let text = scheme.to_ron();
            assert!(text.contains("button_face: \"#"), "{text}");
            assert_eq!(Scheme::from_ron(&text).unwrap(), scheme);
        }
    }

    #[test]
    fn schemes_serialize_with_lf_line_endings_everywhere() {
        let text = Scheme::windows_standard().to_ron();
        assert!(
            !text.contains('\r'),
            "cross-platform RON must not carry CR: {text:?}"
        );
        assert!(text.contains('\n'), "{text:?}");
    }

    #[test]
    fn crlf_scheme_files_load() {
        // A file written by Notepad (or an older build of the appearance editor on Windows)
        // has CRLF line endings. Loading must accept it and give the same scheme.
        let scheme = Scheme::windows_standard();
        let crlf = scheme.to_ron().replace('\n', "\r\n");
        assert!(crlf.contains("\r\n"), "{crlf:?}");
        assert_eq!(Scheme::from_ron(&crlf).unwrap(), scheme);
    }

    #[test]
    fn role_schemes_round_trip_through_ron() {
        let mut scheme = Scheme::windows_standard();
        scheme.name = "Luna Blue".to_owned();
        scheme
            .roles
            .insert("caption".to_owned(), Color::rgb(0x0054e3));
        scheme
            .roles
            .insert("caption_highlight".to_owned(), Color::rgb(0x3d95ff));
        let text = scheme.to_ron();
        assert!(text.contains("roles: {"), "{text}");
        assert_eq!(Scheme::from_ron(&text).unwrap(), scheme);
    }

    #[test]
    fn shipped_scheme_files_match_the_built_in_schemes() {
        let files = [
            (
                include_str!("../../../../assets/schemes/windows-standard.ron"),
                Scheme::windows_standard(),
            ),
            (
                include_str!("../../../../assets/schemes/windows-classic.ron"),
                Scheme::windows_classic(),
            ),
        ];
        for (text, scheme) in files {
            assert_eq!(Scheme::from_ron(text).unwrap(), scheme);
        }
    }

    #[test]
    fn errors_name_the_problem() {
        let text = Scheme::windows_standard()
            .to_ron()
            .replace("\"#d4d0c8\"", "\"grey\"");
        let error = Scheme::from_ron(&text).unwrap_err().to_string();
        assert!(error.contains("#rrggbb"), "{error}");
        assert!(error.contains("line"), "{error}");
    }

    #[test]
    fn frame_metrics_follow_the_border_width() {
        let metrics = Metrics {
            border_width: 3,
            ..Metrics::default()
        };
        assert_eq!(Metrics::default().frame(), 4);
        assert_eq!(metrics.frame(), 6);
        assert_eq!(metrics.caption_button(), Size::new(16, 14));
    }
}
