//! The Classic theme: drawn in code from system colors and metrics.
//!
//! A [`Scheme`] is the Windows 98/2000 "Appearance" table: system colors and a few sizes. The
//! built-in schemes are defined here in Rust; others load from RON files
//! ([`Scheme::from_ron`]), such as schemes saved by the appearance editor example.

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
    /// The scheme's display name, as the Appearance dialog shows it.
    pub name: String,
    /// `COLOR_DESKTOP`: the desktop's background.
    pub desktop: Color,
    /// `COLOR_APPWORKSPACE`: the background behind MDI windows.
    pub app_workspace: Color,
    /// `COLOR_ACTIVEBORDER`: the frame of the active window.
    pub active_border: Color,
    /// `COLOR_INACTIVEBORDER`: the frame of other windows.
    pub inactive_border: Color,
    /// `COLOR_ACTIVECAPTION`: the active window's title bar.
    pub active_caption: Color,
    /// The light end of the active caption's gradient (Windows 98/2000 title bars).
    pub gradient_active_caption: Color,
    /// `COLOR_INACTIVECAPTION`: an inactive window's title bar.
    pub inactive_caption: Color,
    /// The light end of an inactive caption's gradient.
    pub gradient_inactive_caption: Color,
    /// `COLOR_CAPTIONTEXT`: the active caption's text.
    pub caption_text: Color,
    /// `COLOR_INACTIVECAPTIONTEXT`: an inactive caption's text.
    pub inactive_caption_text: Color,
    /// `COLOR_BTNFACE`: buttons, dialogs and other raised surfaces.
    pub button_face: Color,
    /// `COLOR_BTNHIGHLIGHT`: the outer highlight of a raised bevel.
    pub button_highlight: Color,
    /// `COLOR_BTNLIGHT`: the inner light edge of a button.
    pub button_light: Color,
    /// `COLOR_BTNSHADOW`: the outer shadow of a raised bevel.
    pub button_shadow: Color,
    /// `COLOR_3DDKSHADOW`: the darkest shadow edge.
    pub button_dark_shadow: Color,
    /// `COLOR_BTNTEXT`: text on buttons and in dialogs.
    pub button_text: Color,
    /// `COLOR_WINDOW`: the background of edit boxes, lists and other fields.
    pub window: Color,
    /// `COLOR_WINDOWTEXT`: text in fields.
    pub window_text: Color,
    /// `COLOR_WINDOWFRAME`: the outline of default buttons.
    pub window_frame: Color,
    /// `COLOR_GRAYTEXT`.
    pub gray_text: Color,
    /// Selected text and items.
    pub highlight: Color,
    /// `COLOR_HIGHLIGHTTEXT`: text on a selected item.
    pub highlight_text: Color,
    /// `COLOR_HOTLIGHT`: hot-tracked items.
    pub hot_light: Color,
    /// The hyperlink color used by [`LinkLabel`](crate::LinkLabel). Win32 has no system
    /// color for it; this is the scheme's link role with a sensible default per scheme.
    #[serde(default = "default_link")]
    pub link: Color,
    /// The validation/error text color (red by default). Win32 has no system color for it;
    /// [`Label`](crate::Label), [`LinkLabel`](crate::LinkLabel) and [`Grid`](crate::Grid)
    /// cells can select it with [`TextColor::Role`](crate::TextColor::Role) and
    /// [`ColorRole::ErrorText`](crate::ColorRole::ErrorText). Old scheme files without the
    /// field load with the default red `#cc0000`.
    #[serde(default = "default_error_text")]
    pub error_text: Color,
    /// Secondary text: de-emphasized labels, hints and neighboring month days. Defaults to
    /// the measured Vista gray `#646464`.
    #[serde(default = "default_secondary_text")]
    pub secondary_text: Color,
    /// Warning accents (badge borders, warning icons).
    #[serde(default = "default_warning")]
    pub warning: Color,
    /// Text on warning accents.
    #[serde(default = "default_warning_text")]
    pub warning_text: Color,
    /// Code color for keywords and identifiers in code-insight lists.
    #[serde(default = "default_code_keyword")]
    pub code_keyword: Color,
    /// Code color for type names.
    #[serde(default = "default_code_type")]
    pub code_type: Color,
    /// Code color for procedures and functions.
    #[serde(default = "default_code_function")]
    pub code_function: Color,
    /// Code color for code templates.
    #[serde(default = "default_code_template")]
    pub code_template: Color,
    /// Muted code color (the template page outline).
    #[serde(default = "default_code_muted")]
    pub code_muted: Color,
    /// Letter ink on a completion kind badge.
    #[serde(default = "default_code_badge_text")]
    pub code_badge_text: Color,
    /// Set property values in the inspectors (navy in Classic).
    #[serde(default = "default_value_text")]
    pub value_text: Color,
    /// Capacity progress bar: trough fill.
    #[serde(default = "default_capacity_track")]
    pub capacity_track: Color,
    /// Capacity progress bar: trough rim.
    #[serde(default = "default_capacity_rim")]
    pub capacity_rim: Color,
    /// Capacity progress bar: fill gradient start.
    #[serde(default = "default_capacity_fill")]
    pub capacity_fill: Color,
    /// Capacity progress bar: fill gradient end.
    #[serde(default = "default_capacity_fill_dark")]
    pub capacity_fill_dark: Color,
    /// Capacity progress bar: top highlight.
    #[serde(default = "default_capacity_highlight")]
    pub capacity_highlight: Color,
    /// The built-in MDI window icon's border.
    #[serde(default = "default_icon_border")]
    pub icon_border: Color,
    /// The built-in MDI window icon's title bar.
    #[serde(default = "default_icon_title")]
    pub icon_title: Color,
    /// The built-in MDI window icon's client area.
    #[serde(default = "default_icon_face")]
    pub icon_face: Color,
    /// `COLOR_MENU`: the menu bar and popup menus.
    pub menu: Color,
    /// `COLOR_MENUTEXT`: menu captions.
    pub menu_text: Color,
    /// `COLOR_SCROLLBAR`: the track of a scroll bar.
    pub scrollbar: Color,
    /// `COLOR_INFOBK`: tooltips.
    pub info_background: Color,
    /// `COLOR_INFOTEXT`: tooltip text.
    pub info_text: Color,
    /// Named colors a data-driven theme's atlas is recolored from. Classic schemes leave this
    /// empty; XP and Vista schemes fill in names the theme declares in its manifest. The name
    /// is the role's name, not an index.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roles: BTreeMap<String, Color>,
    /// The sizes the scheme's windows use.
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

/// The default hyperlink blue for scheme files that predate the `link` field.
fn default_link() -> Color {
    Color::rgb(0x0000ff)
}

/// The default error/validation red for scheme files that predate the `error_text` field.
fn default_error_text() -> Color {
    Color::rgb(0xcc0000)
}

fn default_secondary_text() -> Color {
    Color::rgb(0x646464)
}
fn default_warning() -> Color {
    Color::rgb(0xb07c12)
}
fn default_warning_text() -> Color {
    Color::rgb(0x6b4000)
}
fn default_code_keyword() -> Color {
    Color::rgb(0x000080)
}
fn default_code_type() -> Color {
    Color::rgb(0x008000)
}
fn default_code_function() -> Color {
    Color::rgb(0x008080)
}
fn default_code_template() -> Color {
    Color::rgb(0x800080)
}
fn default_code_muted() -> Color {
    Color::rgb(0x808080)
}
fn default_code_badge_text() -> Color {
    Color::rgb(0xffffff)
}
fn default_value_text() -> Color {
    Color::rgb(0x000080)
}
fn default_capacity_track() -> Color {
    Color::rgb(0xf3f3f3)
}
fn default_capacity_rim() -> Color {
    Color::rgb(0xb2b2b2)
}
fn default_capacity_fill() -> Color {
    Color::rgb(0x78e3f8)
}
fn default_capacity_fill_dark() -> Color {
    Color::rgb(0x0aa0b6)
}
fn default_capacity_highlight() -> Color {
    Color::rgb(0xc8f4fc)
}
fn default_icon_border() -> Color {
    Color::rgb(0x404040)
}
fn default_icon_title() -> Color {
    Color::rgb(0x0a246a)
}
fn default_icon_face() -> Color {
    Color::rgb(0xffffff)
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
            link: Color::rgb(0x0000ff),
            error_text: Color::rgb(0xcc0000),
            secondary_text: default_secondary_text(),
            warning: default_warning(),
            warning_text: default_warning_text(),
            code_keyword: default_code_keyword(),
            code_type: default_code_type(),
            code_function: default_code_function(),
            code_template: default_code_template(),
            code_muted: default_code_muted(),
            code_badge_text: default_code_badge_text(),
            value_text: default_value_text(),
            capacity_track: default_capacity_track(),
            capacity_rim: default_capacity_rim(),
            capacity_fill: default_capacity_fill(),
            capacity_fill_dark: default_capacity_fill_dark(),
            capacity_highlight: default_capacity_highlight(),
            icon_border: default_icon_border(),
            icon_title: default_icon_title(),
            icon_face: default_icon_face(),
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
            link: Color::rgb(0x0000ff),
            error_text: Color::rgb(0xcc0000),
            secondary_text: default_secondary_text(),
            warning: default_warning(),
            warning_text: default_warning_text(),
            code_keyword: default_code_keyword(),
            code_type: default_code_type(),
            code_function: default_code_function(),
            code_template: default_code_template(),
            code_muted: default_code_muted(),
            code_badge_text: default_code_badge_text(),
            value_text: default_value_text(),
            capacity_track: default_capacity_track(),
            capacity_rim: default_capacity_rim(),
            capacity_fill: default_capacity_fill(),
            capacity_fill_dark: default_capacity_fill_dark(),
            capacity_highlight: default_capacity_highlight(),
            icon_border: default_icon_border(),
            icon_title: default_icon_title(),
            icon_face: default_icon_face(),
            menu: Color::rgb(0xc0c0c0),
            menu_text: Color::rgb(0x000000),
            scrollbar: Color::rgb(0xc0c0c0),
            info_background: Color::rgb(0xffffe1),
            info_text: Color::rgb(0x000000),
            roles: BTreeMap::new(),
            metrics: Metrics::default(),
        }
    }

    /// "Classic Dark": a dark counterpart to Windows Standard. Dark gray 3-D faces, a slightly
    /// darker window, light text and a calm blue for captions and selections.
    pub fn classic_dark() -> Self {
        Self {
            name: "Classic Dark".to_owned(),
            desktop: Color::rgb(0x223c3c),
            app_workspace: Color::rgb(0x333333),
            active_border: Color::rgb(0x4a4a4a),
            inactive_border: Color::rgb(0x3c3c3c),
            active_caption: Color::rgb(0x1e3a6b),
            gradient_active_caption: Color::rgb(0x2f5c9e),
            inactive_caption: Color::rgb(0x3c3c3c),
            gradient_inactive_caption: Color::rgb(0x4a4a4a),
            caption_text: Color::rgb(0xffffff),
            inactive_caption_text: Color::rgb(0xc8c8c8),
            button_face: Color::rgb(0x3c3c3c),
            button_highlight: Color::rgb(0x8a8a8a),
            button_light: Color::rgb(0x4a4a4a),
            button_shadow: Color::rgb(0x262626),
            button_dark_shadow: Color::rgb(0x181818),
            button_text: Color::rgb(0xe6e6e6),
            window: Color::rgb(0x2a2a2a),
            window_text: Color::rgb(0xe6e6e6),
            window_frame: Color::rgb(0x8a8a8a),
            gray_text: Color::rgb(0x9a9a9a),
            highlight: Color::rgb(0x2f5f9f),
            highlight_text: Color::rgb(0xffffff),
            hot_light: Color::rgb(0x8ec1ff),
            link: Color::rgb(0x8ab4ff),
            error_text: Color::rgb(0xff9c9c),
            secondary_text: Color::rgb(0xb0b0b0),
            warning: Color::rgb(0xe0a030),
            warning_text: Color::rgb(0xffd27a),
            code_keyword: Color::rgb(0x8ab4ff),
            code_type: Color::rgb(0x7fcf8a),
            code_function: Color::rgb(0x6fd0d0),
            code_template: Color::rgb(0xd09aff),
            code_muted: Color::rgb(0x9a9a9a),
            code_badge_text: Color::rgb(0xffffff),
            value_text: Color::rgb(0x9cc4ff),
            capacity_track: Color::rgb(0x2a2e32),
            capacity_rim: Color::rgb(0x4a4e52),
            capacity_fill: Color::rgb(0x2f9bb8),
            capacity_fill_dark: Color::rgb(0x176878),
            capacity_highlight: Color::rgb(0x6fd7ea),
            icon_border: Color::rgb(0x9a9a9a),
            icon_title: Color::rgb(0x4a7fc4),
            icon_face: Color::rgb(0x2a2a2a),
            menu: Color::rgb(0x3c3c3c),
            menu_text: Color::rgb(0xe6e6e6),
            scrollbar: Color::rgb(0x3c3c3c),
            info_background: Color::rgb(0x34332a),
            info_text: Color::rgb(0xf2f2e6),
            roles: BTreeMap::new(),
            metrics: Metrics::default(),
        }
    }

    /// Whether this is a dark scheme, judged by the HSL lightness of its `window` color.
    pub fn is_dark(&self) -> bool {
        crate::color::color_to_hsl(self.window).2 < 0.5
    }

    /// The second gray of a pressed/checked Classic button's 50% dither. Dark
    /// schemes use a near neighbor of the face so the pattern stays calm and
    /// the caption keeps its contrast.
    pub(crate) fn pressed_dither(&self) -> Color {
        if self.is_dark() {
            self.button_light
        } else {
            self.button_highlight
        }
    }

    /// The ink of a list group heading ("General", "Stats"). Light schemes keep
    /// the measured selection blue; dark schemes use the readable link blue.
    pub(crate) fn list_group_text(&self) -> Color {
        if self.is_dark() {
            self.link
        } else {
            self.highlight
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
    #[cfg(bevel_repo_tests)]
    #[test]
    #[ignore]
    fn write_scheme_files() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/schemes");
        for (file, scheme) in [
            ("windows-standard.ron", Scheme::windows_standard()),
            ("windows-classic.ron", Scheme::windows_classic()),
            ("classic-dark.ron", Scheme::classic_dark()),
        ] {
            std::fs::write(dir.join(file), scheme.to_ron() + "\n").unwrap();
        }
    }

    #[test]
    fn schemes_round_trip_through_ron() {
        for scheme in [
            Scheme::windows_standard(),
            Scheme::windows_classic(),
            Scheme::classic_dark(),
        ] {
            let text = scheme.to_ron();
            assert!(text.contains("button_face: \"#"), "{text}");
            assert_eq!(Scheme::from_ron(&text).unwrap(), scheme);
        }
    }

    fn channel_luma(color: Color) -> u32 {
        77 * u32::from(color.r) + 150 * u32::from(color.g) + 29 * u32::from(color.b)
    }

    /// Classic Dark keeps the Win32 3-D edge model: raised, sunken and etched edges still
    /// read because the highlight is lighter than the face and the two shadows are darker.
    #[test]
    fn classic_dark_keeps_the_3d_look_and_has_no_black_surfaces() {
        let s = Scheme::classic_dark();
        let face = channel_luma(s.button_face);
        assert!(
            channel_luma(s.button_highlight) > face,
            "highlight must be lighter than the face"
        );
        assert!(
            channel_luma(s.button_light) > face,
            "the light edge must be lighter than the face"
        );
        assert!(
            channel_luma(s.button_shadow) < face,
            "shadow must be darker than the face"
        );
        assert!(
            channel_luma(s.button_dark_shadow) < channel_luma(s.button_shadow),
            "the dark shadow is the darkest edge"
        );
        for (name, color) in [
            ("desktop", s.desktop),
            ("app_workspace", s.app_workspace),
            ("button_face", s.button_face),
            ("window", s.window),
            ("menu", s.menu),
            ("scrollbar", s.scrollbar),
            ("active_caption", s.active_caption),
        ] {
            assert_ne!(color, Color::rgb(0x000000), "{name} must not be pure black");
        }
        // The window is slightly darker than the faces, and the text is light.
        assert!(channel_luma(s.window) < face);
        assert!(channel_luma(s.button_text) > face * 2);
        assert!(channel_luma(s.window_text) > channel_luma(s.window) * 2);
        // A calm blue caption and selection, not neon: blue leads, red is low.
        for color in [s.active_caption, s.highlight] {
            assert!(color.b > color.r && color.b > color.g, "{color:?}");
            assert!(color.r < 0x60, "calm, not neon: {color:?}");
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
    fn old_scheme_files_default_the_general_colors() {
        let text = Scheme::windows_standard().to_ron();
        let new_fields = [
            "secondary_text",
            "warning",
            "warning_text",
            "code_keyword",
            "code_type",
            "code_function",
            "code_template",
            "code_muted",
            "code_badge_text",
            "value_text",
            "capacity_track",
            "capacity_rim",
            "capacity_fill",
            "capacity_fill_dark",
            "capacity_highlight",
            "icon_border",
            "icon_title",
            "icon_face",
        ];
        let without = text
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                !new_fields
                    .iter()
                    .any(|field| trimmed.starts_with(&format!("{field}:")))
            })
            .collect::<Vec<_>>()
            .join("\n");
        for field in new_fields {
            assert!(
                !without.contains(&format!("{field}:")),
                "{field} should have been stripped"
            );
        }
        let scheme = Scheme::from_ron(&without).unwrap();
        assert_eq!(scheme, Scheme::windows_standard());
    }

    #[test]
    fn old_scheme_files_default_the_error_text_color() {
        let text = Scheme::windows_standard().to_ron();
        let without = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("error_text:"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!without.contains("error_text"));
        let scheme = Scheme::from_ron(&without).unwrap();
        assert_eq!(scheme.error_text, Color::rgb(0xcc0000));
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

    #[cfg(bevel_repo_tests)]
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
            (
                include_str!("../../../../assets/schemes/classic-dark.ron"),
                Scheme::classic_dark(),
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
            .replace("\"#d4d0c8\"", "\"gray\"");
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
