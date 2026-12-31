//! The data-driven theme: a `theme.ron` manifest, a neutral atlas, a role map and schemes.
//!
//! Classic is not data: it is drawn in code by [`classic`](super::classic). A [`Theme`] built
//! by [`Theme::classic`] therefore has no parts and every lookup falls back to Classic drawing.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    fmt,
    path::Path,
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{recolor, roles::RoleMap};
use crate::{
    Error,
    color::Color,
    error::ErrorKind,
    geometry::Rect,
    image::Image,
    theme::classic::{Metrics, Scheme},
};

/// The manifest file name inside a theme directory.
const MANIFEST_FILE: &str = "theme.ron";
/// The neutral atlas file name inside a theme directory.
const ATLAS_FILE: &str = "atlas.png";
/// The role-map file name inside a theme directory.
const ROLES_FILE: &str = "atlas.roles.png";

/// A part state from the uxtheme model (DESIGN.md §7.2).
///
/// Widgets ask for a part by class, part and state. A theme's parts use the state name as the
/// last dot-separated segment, for example the `Hot` in `Button.PushButton.Hot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PartState {
    /// The part's resting look; the fallback for every other state.
    Normal,
    /// The pointer is over the part.
    Hot,
    /// The part is being pressed.
    Pressed,
    /// The part cannot be used.
    Disabled,
    /// The part is a window's default button.
    Default,
    /// A window is active.
    Active,
    /// A window is inactive.
    Inactive,
    /// The part has the keyboard focus.
    Focused,
    /// A check box or menu item is checked.
    Checked,
    /// A list or tree item is selected.
    Selected,
    /// An edit field is read-only.
    ReadOnly,
}

impl PartState {
    /// The state name used in part names and `theme.ron`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Hot => "Hot",
            Self::Pressed => "Pressed",
            Self::Disabled => "Disabled",
            Self::Default => "Default",
            Self::Active => "Active",
            Self::Inactive => "Inactive",
            Self::Focused => "Focused",
            Self::Checked => "Checked",
            Self::Selected => "Selected",
            Self::ReadOnly => "ReadOnly",
        }
    }

    /// Parses a state name as written in a part name.
    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Normal,
            Self::Hot,
            Self::Pressed,
            Self::Disabled,
            Self::Default,
            Self::Active,
            Self::Inactive,
            Self::Focused,
            Self::Checked,
            Self::Selected,
            Self::ReadOnly,
        ]
        .into_iter()
        .find(|state| state.as_str() == name)
    }
}

/// The four sides of a part's 9-slice or content margins, in logical pixels at 96 DPI.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartMargins {
    /// The left margin, in logical pixels.
    pub left: i32,
    /// The top margin, in logical pixels.
    pub top: i32,
    /// The right margin, in logical pixels.
    pub right: i32,
    /// The bottom margin, in logical pixels.
    pub bottom: i32,
}

impl PartMargins {
    /// The same margin on every side.
    pub const fn all(value: i32) -> Self {
        Self {
            left: value,
            top: value,
            right: value,
            bottom: value,
        }
    }
}

/// A theme's layout metrics. Classic's [`Metrics`] are the default set; XP and Vista can make
/// each of these larger or smaller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeMetrics {
    /// Whether these are Classic's metrics rather than a data theme's manifest: Classic's
    /// frame has a separate border around the caption and a client separator, while XP and
    /// Vista captions span the window.
    #[serde(skip)]
    pub(crate) classic_frame: bool,
    /// A resizable window's active border width (`Metrics::border_width`); the frame is
    /// this plus 3 pixels, as Classic's [`Metrics::frame`](crate::Metrics) is.
    pub border_width: i32,
    /// A window caption's height.
    pub caption_height: i32,
    /// A maximized window's visible caption height; 0 uses `caption_height` minus the
    /// resizable frame width. Vista's 9 px frame hides 8 px of the caption, leaving 20.
    #[serde(default)]
    pub maximized_caption_height: i32,
    /// The visible top offset of a maximized window's caption buttons; 0 moves them up by
    /// the off-screen frame. Vista's maximized Notepad keeps them two rows down.
    #[serde(default)]
    pub maximized_caption_button_top: i32,
    /// A fixed dialog's border width; Classic uses 3 pixels.
    #[serde(default = "default_fixed_border_width")]
    pub fixed_border_width: i32,
    /// A fixed dialog's caption height; 0 uses [`ThemeMetrics::caption_height`].
    #[serde(default)]
    pub fixed_caption_height: i32,
    /// A tool window's (small) caption height. 0 uses Classic's 15 px; Classic adds its
    /// one-pixel client separator, so the visible line is 16 px.
    #[serde(default)]
    pub tool_caption_height: i32,
    /// The width of a tool-window close button; 0 uses the caption height minus 4.
    #[serde(default)]
    pub tool_caption_button_width: i32,
    /// The height of a tool-window close button; 0 uses the width.
    #[serde(default)]
    pub tool_caption_button_height: i32,
    /// A tool-window close button's top offset from the window's top edge.
    #[serde(default = "default_caption_button_margin")]
    pub tool_caption_button_top: i32,
    /// A tool-window close button's right offset from the window's right edge.
    #[serde(default = "default_caption_button_margin")]
    pub tool_caption_button_right: i32,
    /// Whether a tool-window title uses the bold strike. XP Luna's small caption does;
    /// Vista's and Classic's do not.
    #[serde(default)]
    pub tool_caption_bold: bool,
    /// The width of a caption button.
    pub caption_button_width: i32,
    /// The height of a caption button; Classic's is the caption height minus 4.
    #[serde(default = "default_caption_button_height")]
    pub caption_button_height: i32,
    /// A fixed dialog's close-button width; 0 uses
    /// [`ThemeMetrics::caption_button_width`]. Vista's single close is 42 rather than 28.
    #[serde(default)]
    pub fixed_caption_button_width: i32,
    /// A fixed dialog's close-button height; 0 uses
    /// [`ThemeMetrics::caption_button_height`].
    #[serde(default)]
    pub fixed_caption_button_height: i32,
    /// A caption button's top offset from the window's top edge.
    #[serde(default = "default_caption_button_margin")]
    pub caption_button_top: i32,
    /// A fixed dialog's caption button top offset; 0 uses
    /// [`ThemeMetrics::caption_button_top`].
    #[serde(default)]
    pub fixed_caption_button_top: i32,
    /// A caption button's right offset from the window's right edge.
    #[serde(default = "default_caption_button_margin")]
    pub caption_button_right: i32,
    /// A fixed dialog's caption button right offset; 0 uses
    /// [`ThemeMetrics::caption_button_right`].
    #[serde(default)]
    pub fixed_caption_button_right: i32,
    /// The gap between caption buttons.
    #[serde(default = "default_caption_button_margin")]
    pub caption_button_gap: i32,
    /// The gap between the caption icon cell and the title text. XP measured 1 px; Vista's
    /// Basic caption leaves 2. 0 uses 1.
    #[serde(default = "default_caption_icon_gap")]
    pub caption_icon_gap: i32,
    /// Whether a group box's top frame line runs through the vertical middle of its
    /// caption and is broken around the caption, as XP draws it. When false, the part's
    /// top edge is the frame line and the caption is painted over a face-colored gap
    /// (Classic and Vista).
    #[serde(default)]
    pub group_box_caption_in_frame: bool,
    /// Where a group box's top frame line goes, from the control's top edge, when
    /// [`ThemeMetrics::group_box_caption_in_frame`] is set. 0 uses half the caption's line
    /// height (XP's measured 6 px for a 13 px cell); Vista's line sits 5 px down.
    #[serde(default)]
    pub group_box_line_offset: i32,
    /// One plus the vertical nudge for a group box's caption when the line runs through
    /// its text cell. The default 1 keeps the caption at the control's top edge; XP's
    /// caption sits one pixel higher, centred on the frame line (0).
    #[serde(default = "default_group_box_caption_offset")]
    pub group_box_caption_offset: i32,
    /// How far a themed push button's art is inflated beyond its layout rectangle, in
    /// logical pixels, so XP's one-pixel outer glow can sit outside the measured button
    /// box. 0 draws the part exactly in the rectangle (Classic and Vista).
    #[serde(default)]
    pub button_halo: i32,
    /// A scroll bar's width.
    pub scrollbar_size: i32,
    /// The width of a themed field's border. Scroll bars sit flush against the inner edge
    /// of this border; Classic's sunken field is 2 px and XP/Vista's is 1 px.
    #[serde(default = "default_field_border")]
    pub field_border: i32,
    /// The width of a scroll bar's gripper.
    #[serde(default = "default_scrollbar_gripper_width")]
    pub scrollbar_gripper_width: i32,
    /// The height of a scroll bar's gripper.
    #[serde(default = "default_scrollbar_gripper_height")]
    pub scrollbar_gripper_height: i32,
    /// One menu bar line's height.
    pub menu_height: i32,
    /// Rows added below the menu bar's last item line. Classic keeps one pixel of gap;
    /// XP and Vista bars end at the line itself (their measured bar height is the line).
    #[serde(default = "default_menu_bar_extra")]
    pub menu_bar_extra: i32,
    /// How far a menu bar item is inset from the top of its line (and shortened at the
    /// bottom). Classic and XP's classic style fill the line; Vista insets it by one pixel.
    #[serde(default = "default_menu_bar_item_inset")]
    pub menu_bar_item_inset: i32,
    /// Space either side of a menu bar item's caption.
    #[serde(default = "default_menu_bar_padding")]
    pub menu_bar_padding: i32,
    /// The height of an ordinary popup menu item.
    #[serde(default = "default_menu_item_height")]
    pub menu_item_height: i32,
    /// The height of a popup menu separator.
    #[serde(default = "default_menu_separator_height")]
    pub menu_separator_height: i32,
    /// Where a popup menu separator's line goes from the separator's top edge. 0 uses
    /// `(height / 2) - 1`, the Classic and XP position; Vista's even-height separator puts
    /// its line one pixel lower.
    #[serde(default)]
    pub menu_separator_offset: i32,
    /// How far a popup menu separator starts from the item's left edge. Classic and XP use
    /// one pixel; Vista starts after its icon gutter.
    #[serde(default = "default_menu_separator_indent")]
    pub menu_separator_indent: i32,
    /// A popup menu's frame width.
    #[serde(default = "default_menu_popup_border")]
    pub menu_popup_border: i32,
    /// Space left of a popup caption where check marks go.
    #[serde(default = "default_menu_check_column")]
    pub menu_check_column: i32,
    /// Space right of a shortcut where submenu arrows go.
    #[serde(default = "default_menu_arrow_column")]
    pub menu_arrow_column: i32,
    /// Space between a popup caption and its shortcut.
    #[serde(default = "default_menu_shortcut_gap")]
    pub menu_shortcut_gap: i32,
    /// Reserve [`ThemeMetrics::menu_shortcut_gap`] even when no item has a shortcut.
    /// Vista does; Classic and XP do not.
    #[serde(default)]
    pub menu_shortcut_gap_always: bool,
    /// The width of the soft black shadow a menu popup casts to its right and below, in
    /// pixels; 0 disables it. Classic, XP and Vista are all measured at 5 pixels (XP's
    /// classic style draws the same shadow).
    #[serde(default)]
    pub menu_shadow: i32,
    /// The width of the soft drop shadow a tooltip casts right and below, in pixels; 0
    /// disables it. Classic, XP and Vista draw `CS_DROPSHADOW`-style shadows.
    #[serde(default)]
    pub tooltip_shadow: i32,
    /// A toolbar's height.
    pub toolbar_height: i32,
    /// The etched line a toolbar draws above its buttons.
    #[serde(default = "default_toolbar_border")]
    pub toolbar_border: i32,
    /// Space above the buttons of a raised (not flat) toolbar.
    #[serde(default = "default_toolbar_margin")]
    pub toolbar_margin: i32,
    /// The width of a toolbar button without a caption.
    #[serde(default = "default_toolbar_button_width")]
    pub toolbar_button_width: i32,
    /// The height of a toolbar button without a caption.
    #[serde(default = "default_toolbar_button_height")]
    pub toolbar_button_height: i32,
    /// The drop-down arrow part of a toolbar button.
    #[serde(default = "default_toolbar_arrow_width")]
    pub toolbar_arrow_width: i32,
    /// A status bar's height.
    pub status_height: i32,
    /// The status bar's border above the panels.
    #[serde(default = "default_status_top")]
    pub status_top: i32,
    /// The gap between status panels.
    #[serde(default = "default_status_gap")]
    pub status_gap: i32,
    /// Where panel text starts.
    #[serde(default = "default_status_text_left")]
    pub status_text_left: i32,
    /// The size-grip box in a status bar's corner.
    #[serde(default = "default_status_grip_box")]
    pub status_grip_box: i32,
    /// The part of a status bar that resizes the window.
    #[serde(default = "default_status_grip_hit")]
    pub status_grip_hit: i32,
    /// One header's height.
    #[serde(default = "default_header_height")]
    pub header_height: i32,
    /// Where header text starts inside its column.
    #[serde(default = "default_header_text_left")]
    pub header_text_left: i32,
    /// Space before a right-aligned header caption's right edge.
    #[serde(default = "default_header_text_right")]
    pub header_text_right: i32,
    /// Whether a sorted header draws its 7×4 arrow at the top centre of the column, above
    /// the caption (Vista), instead of to the right of the caption (Classic and XP).
    #[serde(default)]
    pub header_sort_arrow_top_center: bool,
    /// Where list text starts inside its row.
    #[serde(default = "default_list_text_left")]
    pub list_text_left: i32,
    /// Extra height added to the font's line height for a list row.
    #[serde(default)]
    pub list_row_extra: i32,
    /// Extra height added to the font's line height for a list-view row.
    #[serde(default = "default_list_view_row_extra")]
    pub list_view_row_extra: i32,
    /// A tree row's height; 0 uses the font's line height plus 3.
    #[serde(default)]
    pub tree_row_height: i32,
    /// How far each tree level is indented.
    #[serde(default = "default_tree_indent")]
    pub tree_indent: i32,
    /// The size of a tree's +/- box.
    #[serde(default = "default_tree_box")]
    pub tree_box: i32,
    /// How far unselected tabs start below the control's top edge.
    #[serde(default = "default_tab_top")]
    pub tab_top: i32,
    /// An unselected tab's height.
    pub tab_height: i32,
    /// Space either side of a tab's caption.
    #[serde(default = "default_tab_pad")]
    pub tab_pad: i32,
    /// The width of one tab-scrolling arrow.
    #[serde(default = "default_tab_scroll_arrow")]
    pub tab_scroll_arrow: i32,
    /// The inset from the page frame to its content.
    #[serde(default = "default_tab_page_inset")]
    pub tab_page_inset: i32,
    /// A combo box's height; 0 sizes it from the font.
    #[serde(default)]
    pub combo_height: i32,
    /// An edit box's AutoSize height; 0 fits it to the font (the font's line height plus 8).
    #[serde(default)]
    pub edit_height: i32,
    /// Where combo text starts inside its field.
    #[serde(default = "default_combo_text_left")]
    pub combo_text_left: i32,
    /// How far below the field's top combo text starts.
    #[serde(default = "default_combo_text_top")]
    pub combo_text_top: i32,
    /// The width of a combo box's drop button.
    #[serde(default = "default_combo_button_width")]
    pub combo_button_width: i32,
    /// How far the calendar's bands and day grid are inset from its frame (Classic and XP
    /// draw a two-pixel top-left edge; Vista a one-pixel frame).
    #[serde(default = "default_calendar_inset")]
    pub calendar_inset: i32,
    /// A month calendar's default width, border included.
    #[serde(default = "default_calendar_width")]
    pub calendar_width: i32,
    /// A month calendar's default height with its title band shown.
    #[serde(default = "default_calendar_height")]
    pub calendar_height: i32,
    /// The month title band's height.
    #[serde(default = "default_calendar_title_height")]
    pub calendar_title_height: i32,
    /// The weekday header band's height.
    #[serde(default = "default_calendar_header_height")]
    pub calendar_header_height: i32,
    /// One week row's height.
    #[serde(default = "default_calendar_row_height")]
    pub calendar_row_height: i32,
    /// Whether the title reads `Month, YYYY` (Vista) rather than `Month YYYY`.
    #[serde(default)]
    pub calendar_title_comma: bool,
    /// Whether the weekday header uses two letters (`Su Mo Tu`, Vista) or one (`S M T`).
    #[serde(default)]
    pub calendar_header_two_letters: bool,
    /// Whether the month grid shows days of the neighbouring months in grey (Vista) or
    /// leaves their cells blank (Classic and XP).
    #[serde(default)]
    pub calendar_show_adjacent: bool,
    /// Whether today is marked with the light-blue box of `MonthCalendar.Day.Today`
    /// (Vista) rather than the classic red ring drawn around the number.
    #[serde(default)]
    pub calendar_today_box: bool,
    /// A splitter's thickness.
    #[serde(default = "default_splitter_size")]
    pub splitter_size: i32,
    /// Space between two progress-bar blocks.
    #[serde(default = "default_progress_gap")]
    pub progress_gap: i32,
    /// A track bar tick mark's length along the thumb's axis, in pixels. XP draws one-pixel
    /// dots; Classic and Vista draw the measured three-pixel marks.
    #[serde(default = "default_track_tick_length")]
    pub track_tick_length: i32,
    /// One list, tree or combo row's height.
    pub row_height: i32,
    /// A message box's button width.
    #[serde(default = "default_dialog_button_width")]
    pub dialog_button_width: i32,
    /// A message box's button height.
    #[serde(default = "default_dialog_button_height")]
    pub dialog_button_height: i32,
    /// The margin around a message box's content.
    #[serde(default = "default_dialog_margin")]
    pub dialog_margin: i32,
    /// A message box icon's width and height.
    #[serde(default = "default_dialog_icon")]
    pub dialog_icon: i32,
    /// Where message box text starts after an icon.
    #[serde(default = "default_dialog_text_x")]
    pub dialog_text_x: i32,
    /// The right margin of a message box's text.
    #[serde(default = "default_dialog_right_margin")]
    pub dialog_right_margin: i32,
    /// The gap between a message box's buttons.
    #[serde(default = "default_dialog_button_gap")]
    pub dialog_button_gap: i32,
    /// Space between a message box's content and its buttons.
    #[serde(default = "default_dialog_content_to_buttons")]
    pub dialog_content_to_buttons: i32,
}

impl Default for ThemeMetrics {
    /// The Classic sizes: every widget size defaults to the Classic constant, so a
    /// synthetic theme or a manifest that omits a field keeps Classic layout.
    fn default() -> Self {
        Self::from(Metrics::default())
    }
}

impl From<Metrics> for ThemeMetrics {
    fn from(metrics: Metrics) -> Self {
        Self {
            classic_frame: true,
            border_width: metrics.border_width,
            caption_height: metrics.caption_height,
            maximized_caption_height: 0,
            maximized_caption_button_top: 0,
            caption_button_width: metrics.caption_button_width,
            scrollbar_size: metrics.scrollbar_size,
            field_border: 2,
            scrollbar_gripper_width: 6,
            scrollbar_gripper_height: 7,
            menu_height: metrics.menu_height,
            toolbar_height: 29,
            status_height: 20,
            tab_height: 18,
            row_height: 17,
            fixed_border_width: 3,
            fixed_caption_height: 0,
            tool_caption_height: 0,
            tool_caption_button_width: 0,
            tool_caption_button_height: 0,
            tool_caption_button_top: 2,
            tool_caption_button_right: 2,
            tool_caption_bold: false,
            caption_button_height: (metrics.caption_height - 4).max(1),
            fixed_caption_button_width: 0,
            fixed_caption_button_height: 0,
            caption_button_top: 2,
            fixed_caption_button_top: 0,
            caption_button_right: 2,
            fixed_caption_button_right: 0,
            caption_button_gap: 2,
            caption_icon_gap: 1,
            group_box_caption_in_frame: false,
            group_box_line_offset: 0,
            group_box_caption_offset: 1,
            button_halo: 0,
            menu_bar_extra: default_menu_bar_extra(),
            menu_bar_item_inset: default_menu_bar_item_inset(),
            menu_bar_padding: default_menu_bar_padding(),
            menu_item_height: default_menu_item_height(),
            menu_separator_height: default_menu_separator_height(),
            menu_separator_offset: 0,
            menu_separator_indent: default_menu_separator_indent(),
            menu_popup_border: default_menu_popup_border(),
            menu_check_column: default_menu_check_column(),
            menu_arrow_column: default_menu_arrow_column(),
            menu_shortcut_gap: default_menu_shortcut_gap(),
            menu_shortcut_gap_always: false,
            menu_shadow: 5,
            tooltip_shadow: 5,
            toolbar_border: default_toolbar_border(),
            toolbar_margin: default_toolbar_margin(),
            toolbar_button_width: default_toolbar_button_width(),
            toolbar_button_height: default_toolbar_button_height(),
            toolbar_arrow_width: default_toolbar_arrow_width(),
            status_top: default_status_top(),
            status_gap: default_status_gap(),
            status_text_left: default_status_text_left(),
            status_grip_box: default_status_grip_box(),
            status_grip_hit: default_status_grip_hit(),
            header_height: default_header_height(),
            header_text_left: default_header_text_left(),
            header_text_right: default_header_text_right(),
            header_sort_arrow_top_center: false,
            list_text_left: default_list_text_left(),
            list_row_extra: 0,
            list_view_row_extra: default_list_view_row_extra(),
            tree_row_height: 0,
            tree_indent: default_tree_indent(),
            tree_box: default_tree_box(),
            tab_top: default_tab_top(),
            tab_pad: default_tab_pad(),
            tab_scroll_arrow: default_tab_scroll_arrow(),
            tab_page_inset: default_tab_page_inset(),
            combo_height: 0,
            edit_height: 0,
            combo_text_left: default_combo_text_left(),
            combo_text_top: default_combo_text_top(),
            combo_button_width: default_combo_button_width(),
            calendar_inset: default_calendar_inset(),
            calendar_width: default_calendar_width(),
            calendar_height: default_calendar_height(),
            calendar_title_height: default_calendar_title_height(),
            calendar_header_height: default_calendar_header_height(),
            calendar_row_height: default_calendar_row_height(),
            calendar_title_comma: false,
            calendar_header_two_letters: false,
            calendar_show_adjacent: false,
            calendar_today_box: false,
            splitter_size: default_splitter_size(),
            progress_gap: default_progress_gap(),
            track_tick_length: default_track_tick_length(),
            dialog_button_width: default_dialog_button_width(),
            dialog_button_height: default_dialog_button_height(),
            dialog_margin: default_dialog_margin(),
            dialog_icon: default_dialog_icon(),
            dialog_text_x: default_dialog_text_x(),
            dialog_right_margin: default_dialog_right_margin(),
            dialog_button_gap: default_dialog_button_gap(),
            dialog_content_to_buttons: default_dialog_content_to_buttons(),
        }
    }
}

const fn default_group_box_caption_offset() -> i32 {
    1
}

const fn default_fixed_border_width() -> i32 {
    3
}
const fn default_caption_button_height() -> i32 {
    14
}
const fn default_caption_button_margin() -> i32 {
    2
}
const fn default_caption_icon_gap() -> i32 {
    1
}
const fn default_field_border() -> i32 {
    2
}
const fn default_scrollbar_gripper_width() -> i32 {
    6
}
const fn default_scrollbar_gripper_height() -> i32 {
    7
}
const fn default_menu_bar_padding() -> i32 {
    6
}
const fn default_menu_bar_item_inset() -> i32 {
    0
}
const fn default_menu_bar_extra() -> i32 {
    1
}
const fn default_menu_item_height() -> i32 {
    17
}
const fn default_menu_separator_height() -> i32 {
    9
}
const fn default_menu_separator_indent() -> i32 {
    1
}
const fn default_menu_popup_border() -> i32 {
    3
}
const fn default_menu_check_column() -> i32 {
    17
}
const fn default_menu_arrow_column() -> i32 {
    21
}
const fn default_menu_shortcut_gap() -> i32 {
    12
}
const fn default_toolbar_border() -> i32 {
    2
}
const fn default_toolbar_margin() -> i32 {
    2
}
const fn default_toolbar_button_width() -> i32 {
    23
}
const fn default_toolbar_button_height() -> i32 {
    22
}
const fn default_toolbar_arrow_width() -> i32 {
    11
}
const fn default_status_top() -> i32 {
    4
}
const fn default_status_gap() -> i32 {
    2
}
const fn default_status_text_left() -> i32 {
    2
}
const fn default_status_grip_box() -> i32 {
    13
}
const fn default_status_grip_hit() -> i32 {
    17
}
const fn default_header_height() -> i32 {
    17
}
const fn default_header_text_left() -> i32 {
    6
}
const fn default_header_text_right() -> i32 {
    7
}
const fn default_list_text_left() -> i32 {
    2
}
const fn default_list_view_row_extra() -> i32 {
    1
}
const fn default_tree_indent() -> i32 {
    19
}
const fn default_tree_box() -> i32 {
    9
}
const fn default_tab_top() -> i32 {
    2
}
const fn default_tab_pad() -> i32 {
    6
}
const fn default_tab_scroll_arrow() -> i32 {
    16
}
const fn default_tab_page_inset() -> i32 {
    4
}
const fn default_combo_text_left() -> i32 {
    3
}
const fn default_combo_text_top() -> i32 {
    4
}
const fn default_combo_button_width() -> i32 {
    16
}
const fn default_calendar_inset() -> i32 {
    2
}
const fn default_calendar_width() -> i32 {
    160
}
const fn default_calendar_height() -> i32 {
    147
}
const fn default_calendar_title_height() -> i32 {
    18
}
const fn default_calendar_header_height() -> i32 {
    18
}
const fn default_calendar_row_height() -> i32 {
    18
}
const fn default_splitter_size() -> i32 {
    3
}
const fn default_progress_gap() -> i32 {
    2
}
const fn default_track_tick_length() -> i32 {
    3
}
const fn default_dialog_button_width() -> i32 {
    75
}
const fn default_dialog_button_height() -> i32 {
    23
}
const fn default_dialog_margin() -> i32 {
    11
}
const fn default_dialog_icon() -> i32 {
    32
}
const fn default_dialog_text_x() -> i32 {
    60
}
const fn default_dialog_right_margin() -> i32 {
    12
}
const fn default_dialog_button_gap() -> i32 {
    6
}
const fn default_dialog_content_to_buttons() -> i32 {
    17
}

/// One text face a theme uses: a family name, a point size at 96 DPI and its colour role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontRole {
    /// The family name the app must supply a strike for, for example `"bevel XP Sans"`.
    pub family: String,
    /// The point size at 96 DPI.
    pub point_size: i32,
    /// Whether the face is bold (weight 700).
    pub bold: bool,
    /// The colour role this text uses, resolved against the active scheme. Absent keeps the
    /// widget's own colour (usually the Classic scheme's `button_text`).
    #[serde(default, deserialize_with = "optional_string")]
    pub color: Option<String>,
    /// Whether captions draw a 1 px down-right drop shadow (XP); Vista does not.
    #[serde(default)]
    pub shadow: bool,
}

impl Default for FontRole {
    fn default() -> Self {
        Self {
            family: "MS Sans Serif".to_owned(),
            point_size: 8,
            bold: false,
            color: Some("button_text".to_owned()),
            shadow: false,
        }
    }
}

/// The text faces a theme uses: UI, menu and caption text (DESIGN.md §7.1, §9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontRoles {
    /// The face for labels, buttons and other body text.
    pub ui: FontRole,
    /// The face for menu bars and popup menus.
    pub menu: FontRole,
    /// The face for window captions.
    pub caption: FontRole,
}

impl FontRoles {
    /// The role for `TextRole`.
    pub(crate) fn get(&self, role: crate::text::TextRole) -> &FontRole {
        match role {
            crate::text::TextRole::Ui => &self.ui,
            crate::text::TextRole::Menu => &self.menu,
            crate::text::TextRole::Caption => &self.caption,
        }
    }
}

impl Default for FontRoles {
    fn default() -> Self {
        Self {
            ui: FontRole::default(),
            menu: FontRole {
                color: Some("menu_text".to_owned()),
                ..FontRole::default()
            },
            caption: FontRole {
                bold: true,
                color: Some("caption_text".to_owned()),
                ..FontRole::default()
            },
        }
    }
}

/// A part's text colour: an explicit `#rrggbb` or a named scheme role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PartText {
    /// A literal colour from the manifest.
    Color(Color),
    /// A role name resolved through the active scheme.
    Role(String),
}

impl PartText {
    fn parse(text: &str) -> Result<Self, String> {
        if text.starts_with('#') {
            Color::from_hex(text)
                .map(Self::Color)
                .map_err(|_| format!("text: {text:?} is not \"#rrggbb\""))
        } else if text.is_empty() {
            Err("text: a role name must not be empty".to_owned())
        } else {
            Ok(Self::Role(text.to_owned()))
        }
    }
}

/// One themed part: where its artwork is in the atlas and how it is sliced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePart {
    name: String,
    rect: Rect,
    margins: PartMargins,
    content: PartMargins,
    text: Option<PartText>,
    sizing: PartSizing,
    #[cfg(debug_assertions)]
    uniformity: PartUniformity,
}

impl ThemePart {
    /// The part's full uxtheme-style name, for example `Button.PushButton.Hot`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The part's rectangle in the atlas, in atlas pixels.
    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// The 9-slice margins: corners keep their size, edges and the center stretch.
    pub fn margins(&self) -> PartMargins {
        self.margins
    }

    /// The margins inside the part where content (text, glyphs) goes.
    pub fn content_margins(&self) -> PartMargins {
        self.content
    }

    /// The colour role this part's text uses, if its `text` names one instead of a literal
    /// colour. Resolve it with [`Theme::part_text_color`].
    pub fn text_role(&self) -> Option<&str> {
        match &self.text {
            Some(PartText::Role(role)) => Some(role),
            _ => None,
        }
    }

    /// The literal text colour for this state, if the manifest gives `#rrggbb` instead of a
    /// role name. Role-based text is resolved through the active scheme instead.
    pub fn text_color(&self) -> Option<Color> {
        match self.text {
            Some(PartText::Color(color)) => Some(color),
            _ => None,
        }
    }

    /// Whether the part is a non-stretchable glyph drawn at its native size.
    pub(crate) fn true_size(&self) -> bool {
        self.sizing == PartSizing::TrueSize
    }

    /// Whether each region's texels are constant along an axis, computed from the atlas.
    /// Only the debug build's stretch guard reads it.
    #[cfg(debug_assertions)]
    pub(crate) fn uniformity(&self) -> PartUniformity {
        self.uniformity
    }
}

/// How a theme part may be sized when a widget draws it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub(crate) enum PartSizing {
    /// Corners stay fixed and edges/centre stretch (9-slice), or a margin-less part stretches
    /// as one quad.
    #[default]
    Stretch,
    /// A glyph: draw it at its native size, centred and clipped, never scaled.
    TrueSize,
}

/// Which part regions are constant along an axis, so non-integer stretching there cannot
/// change a pixel. Computed once from the atlas when the theme loads, and only in debug
/// builds, where the stretch guard reads it.
#[cfg(debug_assertions)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PartUniformity {
    whole_x: bool,
    whole_y: bool,
    center_x: bool,
    center_y: bool,
    top_x: bool,
    bottom_x: bool,
    left_y: bool,
    right_y: bool,
}

#[cfg(debug_assertions)]
impl PartUniformity {
    fn compute(atlas: &Image, roles: &RoleMap, rect: Rect, margins: PartMargins) -> Self {
        let center_w = (rect.width - margins.left - margins.right).max(0);
        let center_h = (rect.height - margins.top - margins.bottom).max(0);
        let center = Rect::new(
            rect.x + margins.left,
            rect.y + margins.top,
            center_w,
            center_h,
        );
        let top = Rect::new(center.x, rect.y, center_w, margins.top);
        let bottom = Rect::new(
            center.x,
            rect.bottom() - margins.bottom,
            center_w,
            margins.bottom,
        );
        let left = Rect::new(rect.x, center.y, margins.left, center_h);
        let right = Rect::new(
            rect.right() - margins.right,
            center.y,
            margins.right,
            center_h,
        );
        Self {
            whole_x: uniform_x(atlas, roles, rect),
            whole_y: uniform_y(atlas, roles, rect),
            center_x: uniform_x(atlas, roles, center),
            center_y: uniform_y(atlas, roles, center),
            top_x: uniform_x(atlas, roles, top),
            bottom_x: uniform_x(atlas, roles, bottom),
            left_y: uniform_y(atlas, roles, left),
            right_y: uniform_y(atlas, roles, right),
        }
    }

    pub(crate) fn whole_x(&self) -> bool {
        self.whole_x
    }
    pub(crate) fn whole_y(&self) -> bool {
        self.whole_y
    }
    pub(crate) fn center_x(&self) -> bool {
        self.center_x
    }
    pub(crate) fn center_y(&self) -> bool {
        self.center_y
    }
    pub(crate) fn top_x(&self) -> bool {
        self.top_x
    }
    pub(crate) fn bottom_x(&self) -> bool {
        self.bottom_x
    }
    pub(crate) fn left_y(&self) -> bool {
        self.left_y
    }
    pub(crate) fn right_y(&self) -> bool {
        self.right_y
    }
}

#[cfg(debug_assertions)]
fn uniform_x(atlas: &Image, roles: &RoleMap, rect: Rect) -> bool {
    if rect.width <= 1 || rect.height <= 0 {
        return true;
    }
    (rect.y..rect.bottom()).all(|y| {
        let first = (
            atlas.pixel(rect.x as u32, y as u32),
            roles.pixel(rect.x as u32, y as u32),
        );
        (rect.x + 1..rect.right()).all(|x| {
            (
                atlas.pixel(x as u32, y as u32),
                roles.pixel(x as u32, y as u32),
            ) == first
        })
    })
}

#[cfg(debug_assertions)]
fn uniform_y(atlas: &Image, roles: &RoleMap, rect: Rect) -> bool {
    if rect.height <= 1 || rect.width <= 0 {
        return true;
    }
    (rect.x..rect.right()).all(|x| {
        let first = (
            atlas.pixel(x as u32, rect.y as u32),
            roles.pixel(x as u32, rect.y as u32),
        );
        (rect.y + 1..rect.bottom()).all(|y| {
            (
                atlas.pixel(x as u32, y as u32),
                roles.pixel(x as u32, y as u32),
            ) == first
        })
    })
}

/// A data-driven theme: parts, metrics, fonts, color roles and schemes.
///
/// Build one with [`Theme::from_bytes`], [`Theme::from_static`] (usually through
/// [`include_theme!`](crate::include_theme)), or [`Theme::load`]. [`Theme::classic`] is the
/// data-less default that draws everything with Classic code.
#[derive(Debug, Clone)]
pub struct Theme {
    name: String,
    metrics: ThemeMetrics,
    fonts: FontRoles,
    roles: Vec<String>,
    /// class → part → state name → part.
    parts: HashMap<String, HashMap<String, HashMap<String, ThemePart>>>,
    schemes: Vec<Scheme>,
    default_scheme: usize,
    atlas: Option<Image>,
    /// Validated role map, used to recolor the atlas (M4 item 5).
    role_map: Option<RoleMap>,
    /// Recolored atlases, most recently used last, keyed by the resolved role palette (the
    /// colors actually used after fallback). Bounded so live scheme editing cannot grow it
    /// without limit.
    recolor_cache: VecDeque<(Vec<Color>, Image)>,
    /// How many times the atlas was recolored (tests prove identical palettes hit the cache).
    recolor_count: u64,
    /// `(scheme name, role name)` pairs already warned about, so a missing role logs once.
    warned_roles: HashSet<(String, String)>,
    /// How many missing-role warnings have been logged (tests check the once-per-pair rule).
    missing_role_warnings: u64,
}

impl Theme {
    /// Classic as a theme value: no atlas, parts or roles, so every lookup falls back to
    /// Classic drawing. It carries the two built-in Classic schemes.
    pub fn classic() -> Self {
        Self {
            name: "Classic".to_owned(),
            metrics: ThemeMetrics::default(),
            fonts: FontRoles::default(),
            roles: Vec::new(),
            parts: HashMap::new(),
            schemes: vec![
                Scheme::windows_standard(),
                Scheme::windows_classic(),
                Scheme::classic_dark(),
            ],
            default_scheme: 0,
            atlas: None,
            role_map: None,
            recolor_cache: VecDeque::new(),
            recolor_count: 0,
            warned_roles: HashSet::new(),
            missing_role_warnings: 0,
        }
    }

    /// Reads a theme from an in-memory manifest and assets.
    ///
    /// `schemes` holds each scheme's text with a name used in error messages, in the same
    /// order as the manifest's `schemes` list. Errors name the manifest (or the scheme's
    /// name), the line and column for RON syntax errors, and the field for validation errors.
    pub fn from_bytes(
        manifest: &str,
        atlas_png: &[u8],
        roles_png: &[u8],
        schemes: &[(&str, &str)],
    ) -> Result<Self, Error> {
        let manifest = parse_manifest(MANIFEST_FILE, manifest)?;
        Self::build(MANIFEST_FILE, manifest, atlas_png, roles_png, schemes)
    }

    /// [`Theme::from_bytes`] for data embedded in the binary, as [`include_theme!`] uses.
    ///
    /// The images are decoded now; only the input slices stay static.
    ///
    /// [`include_theme!`]: crate::include_theme
    pub fn from_static(
        manifest: &'static str,
        atlas_png: &'static [u8],
        roles_png: &'static [u8],
        schemes: &[(&'static str, &'static str)],
    ) -> Result<Self, Error> {
        Self::from_bytes(manifest, atlas_png, roles_png, schemes)
    }

    /// Reads a theme from a directory holding `theme.ron`, `atlas.png`, `atlas.roles.png` and
    /// the scheme files the manifest lists.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let dir = path.as_ref();
        let manifest_path = dir.join(MANIFEST_FILE);
        let manifest_name = manifest_path.display().to_string();
        let text = read_text(&manifest_path)?;
        let manifest = parse_manifest(&manifest_name, &text)?;

        let atlas_path = dir.join(ATLAS_FILE);
        let atlas = read_bytes(&atlas_path)?;
        let roles_path = dir.join(ROLES_FILE);
        let roles = read_bytes(&roles_path)?;

        let mut scheme_texts = Vec::with_capacity(manifest.schemes.len());
        for file in &manifest.schemes {
            let path = dir.join(file);
            scheme_texts.push((path.display().to_string(), read_text(&path)?));
        }
        let sources: Vec<(&str, &str)> = scheme_texts
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str()))
            .collect();

        Self::build(&manifest_name, manifest, &atlas, &roles, &sources)
    }

    /// The theme's name from its manifest.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The theme's layout metrics.
    pub fn metrics(&self) -> &ThemeMetrics {
        &self.metrics
    }

    /// The theme's text faces.
    pub fn fonts(&self) -> &FontRoles {
        &self.fonts
    }

    /// The [`TextStyle`](crate::TextStyle) for a text role: face, point size and weight.
    pub(crate) fn text_style(&self, role: crate::text::TextRole) -> crate::text::TextStyle {
        let font = self.fonts.get(role);
        crate::text::TextStyle {
            role,
            size: u16::try_from(font.point_size.max(1)).unwrap_or(8),
            bold: font.bold,
            italic: false,
        }
    }

    /// The colour role a text role names, resolved from `scheme`, or `None` when the role
    /// names no colour.
    pub(crate) fn text_color(&self, role: crate::text::TextRole, scheme: &Scheme) -> Option<Color> {
        let name = self.fonts.get(role).color.as_deref()?;
        scheme
            .roles
            .get(name)
            .copied()
            .or_else(|| self.default_scheme().roles.get(name).copied())
            .or_else(|| Some(classic_role_color(name, scheme)))
    }

    /// Whether captions draw the measured 1 px down-right drop shadow.
    pub(crate) fn caption_shadow(&self) -> bool {
        self.fonts.caption.shadow
    }

    /// The colour a role names in `scheme`, resolved through the default scheme, or `None`
    /// when neither has it. Painting uses this for two-stop gradients (the XP tab page)
    /// whose colours the atlas cannot stretch; it never warns, so a theme without the role
    /// simply keeps its flat face.
    pub(crate) fn scheme_role(&self, scheme: &Scheme, name: &str) -> Option<Color> {
        scheme
            .roles
            .get(name)
            .copied()
            .or_else(|| self.default_scheme().roles.get(name).copied())
    }

    /// The colour `part`'s text resolves to in `scheme`: its literal colour, or the scheme
    /// role it names (through the default scheme, then the matching Classic system colour).
    pub fn part_text_color(&self, part: &ThemePart, scheme: &Scheme) -> Option<Color> {
        match part.text.as_ref()? {
            PartText::Color(color) => Some(*color),
            PartText::Role(name) => self
                .scheme_role(scheme, name)
                .or_else(|| Some(classic_role_color(name, scheme))),
        }
    }

    /// The scheme [`Ui::set_theme`](crate::Ui::set_theme) applies.
    pub fn default_scheme(&self) -> &Scheme {
        &self.schemes[self.default_scheme]
    }

    /// A scheme by its `name`, as written in the scheme file.
    pub fn scheme(&self, name: &str) -> Option<&Scheme> {
        self.schemes.iter().find(|scheme| scheme.name == name)
    }

    /// Every scheme, in manifest order.
    pub fn schemes(&self) -> impl Iterator<Item = &Scheme> {
        self.schemes.iter()
    }

    /// The color role names the atlas is recolored with, in index order. Role indices in the
    /// role map are one-based positions in this list.
    pub fn role_names(&self) -> impl Iterator<Item = &str> {
        self.roles.iter().map(String::as_str)
    }

    /// The one-based index of a color role, for a role-map pixel.
    pub fn role_index(&self, name: &str) -> Option<u8> {
        self.roles
            .iter()
            .position(|role| role == name)
            .map(|index| (index + 1) as u8)
    }

    /// The name of a one-based color role index, or `None` for index 0 (no role).
    pub fn role_name(&self, index: u8) -> Option<&str> {
        if index == 0 {
            return None;
        }
        self.roles.get(index as usize - 1).map(String::as_str)
    }

    /// Every part, across all classes and states.
    pub fn parts(&self) -> impl Iterator<Item = &ThemePart> {
        self.parts
            .values()
            .flat_map(|parts| parts.values())
            .flat_map(|states| states.values())
    }

    /// The part for a full name such as `Button.PushButton.Hot`, falling back to the part's
    /// `Normal` state. `None` means the theme deliberately has no such part, so the caller
    /// draws it with Classic code.
    pub fn resolve(&self, name: &str) -> Option<&ThemePart> {
        #[cfg(not(target_arch = "wasm32"))]
        crate::theme::coverage::record(name);
        let (group, state) = name.rsplit_once('.')?;
        let (class, part) = group.split_once('.')?;
        let states = self.part_states(class, part)?;
        states
            .get(state)
            .or_else(|| states.get(PartState::Normal.as_str()))
    }

    /// The part for a class, part and state, with the same fallback as [`Theme::resolve`].
    pub fn part(&self, class: &str, part: &str, state: PartState) -> Option<&ThemePart> {
        #[cfg(not(target_arch = "wasm32"))]
        crate::theme::coverage::record_parts(class, part, state.as_str());
        let states = self.part_states(class, part)?;
        states
            .get(state.as_str())
            .or_else(|| states.get(PartState::Normal.as_str()))
    }

    /// The state map for a class and part, applying the deliberate name fallbacks.
    fn part_states(&self, class: &str, part: &str) -> Option<&HashMap<String, ThemePart>> {
        let class_parts = self.parts.get(class)?;
        class_parts.get(part).or_else(|| {
            let alias = fallback_part(class, part)?;
            class_parts.get(alias)
        })
    }

    /// The neutral atlas, or `None` for Classic.
    pub fn atlas(&self) -> Option<&Image> {
        self.atlas.as_ref()
    }

    /// The recolored atlas for `scheme`, computed once per distinct resolved palette.
    ///
    /// The key is the per-role colors actually used after fallback, not the scheme name, so
    /// editing one role color under the same name recolors immediately while changing the
    /// colors back is a cache hit. The cache is a small most-recently-used list (see
    /// [`recolor::CACHE_CAPACITY`]), so live editing cannot grow it without limit. `None` for
    /// Classic, which has no atlas. Recoloring reads the neutral atlas and role map and
    /// allocates exactly one new RGBA buffer; it never runs per frame.
    pub(crate) fn recolored_atlas(&mut self, scheme: &Scheme) -> Option<&Image> {
        self.atlas.as_ref()?;
        // Resolving is cheap and keeps warnings once per (scheme, role) even on a cache hit.
        let palette = self.palette(scheme);
        if let Some(index) = self
            .recolor_cache
            .iter()
            .position(|(colors, _)| colors == &palette)
        {
            // Move a cache hit to the back so the list is ordered by last use.
            if index + 1 != self.recolor_cache.len() {
                let entry = self
                    .recolor_cache
                    .remove(index)
                    .expect("the index is valid");
                self.recolor_cache.push_back(entry);
            }
            return self.recolor_cache.back().map(|(_, image)| image);
        }
        let atlas = self.atlas.as_ref()?;
        let role_map = self.role_map.as_ref()?;
        let image = recolor::recolor(atlas, role_map, &palette);
        self.recolor_count += 1;
        if self.recolor_cache.len() >= recolor::CACHE_CAPACITY {
            self.recolor_cache.pop_front();
        }
        self.recolor_cache.push_back((palette, image));
        self.recolor_cache.back().map(|(_, image)| image)
    }

    /// The resolved color of every role, in role-index order, for `scheme`.
    ///
    /// A role the scheme omits takes the theme's default scheme's value; if that is missing
    /// too, [`classic_role_color`] supplies a Classic system color. Either way a warning is
    /// logged once per `(scheme, role)`, never per pixel or per frame.
    pub(crate) fn palette(&mut self, scheme: &Scheme) -> Vec<Color> {
        let names = self.roles.clone();
        names
            .iter()
            .map(|name| self.role_color(scheme, name))
            .collect()
    }

    fn role_color(&mut self, scheme: &Scheme, name: &str) -> Color {
        if let Some(color) = scheme.roles.get(name) {
            return *color;
        }
        let (color, source) = if let Some(color) = self.default_scheme().roles.get(name) {
            (*color, "the default scheme")
        } else {
            (
                classic_role_color(name, scheme),
                "the Classic system colors",
            )
        };
        let first_time = self
            .warned_roles
            .insert((scheme.name.clone(), name.to_owned()));
        if first_time {
            self.missing_role_warnings += 1;
            log::warn!(
                "theme {:?}: role {:?} is missing from scheme {:?}; using {} from {}",
                self.name,
                name,
                scheme.name,
                color.to_hex(),
                source
            );
        }
        color
    }

    /// How many times this theme has recolored its atlas (tests only).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn recolor_count(&self) -> u64 {
        self.recolor_count
    }

    /// How many missing-role warnings this theme has logged (tests only).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn missing_role_warning_count(&self) -> u64 {
        self.missing_role_warnings
    }

    fn build(
        manifest_file: &str,
        manifest: ThemeManifest,
        atlas_png: &[u8],
        roles_png: &[u8],
        schemes: &[(&str, &str)],
    ) -> Result<Self, Error> {
        let ThemeManifest {
            name,
            default_scheme,
            roles,
            extra_roles,
            metrics,
            fonts,
            parts,
            schemes: scheme_files,
        } = manifest;

        validate_metrics(manifest_file, &metrics)?;
        validate_fonts(manifest_file, &fonts)?;

        if roles.len() > u8::MAX as usize {
            return Err(error(
                manifest_file,
                format!(
                    "roles: {} roles won't fit in a role map (at most {})",
                    roles.len(),
                    u8::MAX
                ),
            ));
        }
        let mut seen_roles = HashSet::new();
        for role in &roles {
            if role.is_empty() {
                return Err(error(manifest_file, "roles: a role name is empty"));
            }
            if !seen_roles.insert(role.as_str()) {
                return Err(error(
                    manifest_file,
                    format!("roles: duplicate role name {role:?}"),
                ));
            }
        }
        let mut extra_role_names = HashSet::new();
        for role in &extra_roles {
            if role.is_empty() {
                return Err(error(manifest_file, "extra_roles: a role name is empty"));
            }
            if !seen_roles.insert(role.as_str()) || !extra_role_names.insert(role.as_str()) {
                return Err(error(
                    manifest_file,
                    format!("extra_roles: duplicate role name {role:?}"),
                ));
            }
        }

        let atlas = decode_png(ATLAS_FILE, atlas_png)?;
        let role_image = decode_png(ROLES_FILE, roles_png)?;
        if atlas.width() != role_image.width() || atlas.height() != role_image.height() {
            return Err(error(
                ROLES_FILE,
                format!(
                    "role map is {}×{}, but {ATLAS_FILE} is {}×{}",
                    role_image.width(),
                    role_image.height(),
                    atlas.width(),
                    atlas.height()
                ),
            ));
        }
        let role_map = RoleMap::from_image(role_image);

        let mut by_class: HashMap<String, HashMap<String, HashMap<String, ThemePart>>> =
            HashMap::new();
        for (full_name, def) in parts.0 {
            let (class, part_name, state) = split_part_name(&full_name).ok_or_else(|| {
                error(
                    manifest_file,
                    format!("parts: {full_name:?} is not a class.part.state name"),
                )
            })?;
            if state.is_empty() {
                return Err(error(
                    manifest_file,
                    format!("parts: {full_name:?} has an empty state"),
                ));
            }
            let rect = Rect::new(def.rect.x, def.rect.y, def.rect.width, def.rect.height);
            if rect.width <= 0 || rect.height <= 0 {
                return Err(error(
                    manifest_file,
                    format!("part {full_name:?}: rect: width and height must be positive"),
                ));
            }
            if rect.x < 0
                || rect.y < 0
                || rect.right() > atlas.width() as i32
                || rect.bottom() > atlas.height() as i32
            {
                return Err(error(
                    manifest_file,
                    format!(
                        "part {full_name:?}: rect: {}×{} at {},{} is outside the {}×{} atlas",
                        rect.width,
                        rect.height,
                        rect.x,
                        rect.y,
                        atlas.width(),
                        atlas.height()
                    ),
                ));
            }
            validate_margins(
                manifest_file,
                &full_name,
                "margins",
                def.margins,
                Some(rect),
            )?;
            validate_margins(manifest_file, &full_name, "content", def.content, None)?;
            let text = match def.text {
                Some(text) => Some(PartText::parse(&text).map_err(|message| {
                    error(manifest_file, format!("part {full_name:?}: {message}"))
                })?),
                None => None,
            };
            if let Some(PartText::Role(role)) = &text
                && !seen_roles.contains(role.as_str())
                && !is_classic_role_name(role)
            {
                return Err(error(
                    manifest_file,
                    format!(
                        "part {full_name:?}: text: {role:?} is not in the theme's roles or a Classic scheme colour"
                    ),
                ));
            }
            let part = ThemePart {
                name: full_name.clone(),
                rect,
                margins: def.margins,
                content: def.content,
                text,
                sizing: def.sizing,
                #[cfg(debug_assertions)]
                uniformity: PartUniformity::compute(&atlas, &role_map, rect, def.margins),
            };
            by_class
                .entry(class.to_owned())
                .or_default()
                .entry(part_name.to_owned())
                .or_default()
                .insert(state.to_owned(), part);
        }
        validate_role_map(ROLES_FILE, &roles, &role_map)?;

        if schemes.len() != scheme_files.len() {
            return Err(error(
                manifest_file,
                format!(
                    "schemes: the manifest lists {}, but {} scheme sources were provided",
                    scheme_files.len(),
                    schemes.len()
                ),
            ));
        }
        let mut parsed = Vec::with_capacity(schemes.len());
        for (file, text) in schemes {
            let scheme = Scheme::from_ron(text).map_err(|e| error(file, e))?;
            for role in scheme.roles.keys() {
                if !seen_roles.contains(role.as_str()) && !is_classic_role_name(role) {
                    return Err(error(
                        file,
                        format!("roles: {role:?} is not in the theme's role list"),
                    ));
                }
            }
            parsed.push(scheme);
        }
        let mut seen_schemes = HashSet::new();
        for scheme in &parsed {
            if !seen_schemes.insert(scheme.name.as_str()) {
                return Err(error(
                    manifest_file,
                    format!("schemes: duplicate scheme name {:?}", scheme.name),
                ));
            }
        }
        let default_scheme = parsed
            .iter()
            .position(|scheme| scheme.name == default_scheme)
            .ok_or_else(|| {
                error(
                    manifest_file,
                    format!("default_scheme: {default_scheme:?} is not in the scheme list"),
                )
            })?;

        Ok(Self {
            name,
            metrics,
            fonts,
            roles,
            parts: by_class,
            schemes: parsed,
            default_scheme,
            atlas: Some(atlas),
            role_map: Some(role_map),
            recolor_cache: VecDeque::new(),
            recolor_count: 0,
            warned_roles: HashSet::new(),
            missing_role_warnings: 0,
        })
    }
}

#[cfg(feature = "theme-xp")]
impl Theme {
    /// The built-in XP Luna theme, with the Blue, Olive Green, Silver and Dark schemes.
    ///
    /// The manifest, both atlases and the four schemes are compiled in by the `theme-xp`
    /// feature. Decoding happens here rather than on the first frame; the images are a
    /// 512×192 atlas (under 4 KB of neutral luminance) and its role map, so the explicit
    /// `Theme::try_xp()` call is the only cost and a Classic-only app never includes or decodes
    /// them. The atlas is recolored lazily per scheme by `Theme::recolored_atlas`.
    pub fn try_xp() -> Result<Self, Error> {
        crate::include_theme!(
            "../../themes/xp",
            "schemes/blue.ron",
            "schemes/olive.ron",
            "schemes/silver.ron",
            "schemes/luna-dark.ron"
        )
    }
}

#[cfg(feature = "theme-vista")]
impl Theme {
    /// The built-in Vista Aero theme, with the "Aero Basic" and "Aero Dark" schemes.
    ///
    /// The manifest, both atlases and the schemes are compiled in by the `theme-vista`
    /// feature. The art is opaque only: the Aero Basic look is faked with gradients and a
    /// highlight sheen rather than DWM glass (the "Vista look" decision). The atlas is
    /// recolored lazily by `Theme::recolored_atlas`.
    pub fn try_vista() -> Result<Self, Error> {
        crate::include_theme!(
            "../../themes/vista",
            "schemes/aero-basic.ron",
            "schemes/aero-dark.ron"
        )
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::classic()
    }
}

/// Whether `name` is one of the Classic [`Scheme`] colour names (or an alias) that a theme
/// role may reference without listing it in its manifest `roles`.
fn is_classic_role_name(name: &str) -> bool {
    matches!(
        name,
        "caption"
            | "active_caption"
            | "gradient_active_caption"
            | "caption_gradient"
            | "inactive_caption"
            | "gradient_inactive_caption"
            | "inactive_caption_gradient"
            | "caption_text"
            | "inactive_caption_text"
            | "face"
            | "button_face"
            | "highlight"
            | "button_highlight"
            | "light"
            | "button_light"
            | "shadow"
            | "button_shadow"
            | "dark_shadow"
            | "button_dark_shadow"
            | "text"
            | "button_text"
            | "window"
            | "window_text"
            | "window_frame"
            | "border"
            | "gray_text"
            | "selection"
            | "highlight_selection"
            | "selection_text"
            | "highlight_text"
            | "hot_light"
            | "link"
            | "error_text"
            | "menu"
            | "menu_text"
            | "scrollbar"
            | "info_background"
            | "info_text"
            | "desktop"
            | "app_workspace"
            | "active_border"
            | "inactive_border"
    )
}

/// The Classic system color a role falls back to when no scheme names it.
///
/// Role names are theme-defined, so this maps the names that also exist in [`Scheme`] and a
/// few common aliases. Anything unrecognized uses `button_face`, the neutral control grey.
fn classic_role_color(name: &str, scheme: &Scheme) -> Color {
    match name {
        "caption" | "active_caption" => scheme.active_caption,
        "gradient_active_caption" | "caption_gradient" => scheme.gradient_active_caption,
        "inactive_caption" => scheme.inactive_caption,
        "gradient_inactive_caption" | "inactive_caption_gradient" => {
            scheme.gradient_inactive_caption
        }
        "caption_text" => scheme.caption_text,
        "inactive_caption_text" => scheme.inactive_caption_text,
        "face" | "button_face" => scheme.button_face,
        "highlight" | "button_highlight" => scheme.button_highlight,
        "light" | "button_light" => scheme.button_light,
        "shadow" | "button_shadow" => scheme.button_shadow,
        "dark_shadow" | "button_dark_shadow" => scheme.button_dark_shadow,
        "text" | "button_text" => scheme.button_text,
        "window" => scheme.window,
        "window_text" => scheme.window_text,
        "window_frame" | "border" => scheme.window_frame,
        "gray_text" => scheme.gray_text,
        "selection" | "highlight_selection" => scheme.highlight,
        "selection_text" | "highlight_text" => scheme.highlight_text,
        "hot_light" => scheme.hot_light,
        "link" => scheme.link,
        "error_text" => scheme.error_text,
        "menu" => scheme.menu,
        "menu_text" => scheme.menu_text,
        "scrollbar" => scheme.scrollbar,
        "info_background" => scheme.info_background,
        "info_text" => scheme.info_text,
        "desktop" => scheme.desktop,
        "app_workspace" => scheme.app_workspace,
        "active_border" => scheme.active_border,
        "inactive_border" => scheme.inactive_border,
        _ => scheme.button_face,
    }
}

/// Splits `class.part.state` into its three pieces. Class and part names have no dots.
fn split_part_name(name: &str) -> Option<(&str, &str, &str)> {
    let (group, state) = name.rsplit_once('.')?;
    let (class, part) = group.split_once('.')?;
    (!class.is_empty() && !part.is_empty()).then_some((class, part, state))
}

/// Deliberate part-name fallbacks for a theme that does not define the newer name.
///
/// Vista fixed dialogs use a 42×15 single close button (`Window.CloseButtonSingle`) where
/// XP uses the same 21×21 `Window.CloseButton` as a resizable window. XP therefore resolves
/// the new name to the old part; Classic has no parts at all and draws its own button.
fn fallback_part<'a>(class: &str, part: &'a str) -> Option<&'a str> {
    match (class, part) {
        ("Window", "CloseButtonSingle") => Some("CloseButton"),
        _ => None,
    }
}

fn validate_metrics(file: &str, metrics: &ThemeMetrics) -> Result<(), Error> {
    for (field, value) in [
        ("border_width", metrics.border_width),
        ("caption_height", metrics.caption_height),
        ("fixed_border_width", metrics.fixed_border_width),
        ("fixed_caption_height", metrics.fixed_caption_height),
        ("tool_caption_height", metrics.tool_caption_height),
        (
            "tool_caption_button_width",
            metrics.tool_caption_button_width,
        ),
        (
            "tool_caption_button_height",
            metrics.tool_caption_button_height,
        ),
        ("tool_caption_button_top", metrics.tool_caption_button_top),
        (
            "tool_caption_button_right",
            metrics.tool_caption_button_right,
        ),
        ("maximized_caption_height", metrics.maximized_caption_height),
        ("caption_button_width", metrics.caption_button_width),
        ("caption_button_height", metrics.caption_button_height),
        (
            "fixed_caption_button_width",
            metrics.fixed_caption_button_width,
        ),
        (
            "fixed_caption_button_height",
            metrics.fixed_caption_button_height,
        ),
        ("caption_button_top", metrics.caption_button_top),
        ("fixed_caption_button_top", metrics.fixed_caption_button_top),
        ("caption_button_right", metrics.caption_button_right),
        (
            "fixed_caption_button_right",
            metrics.fixed_caption_button_right,
        ),
        ("caption_button_gap", metrics.caption_button_gap),
        ("caption_icon_gap", metrics.caption_icon_gap),
        ("group_box_line_offset", metrics.group_box_line_offset),
        ("group_box_caption_offset", metrics.group_box_caption_offset),
        ("button_halo", metrics.button_halo),
        ("scrollbar_size", metrics.scrollbar_size),
        ("scrollbar_gripper_width", metrics.scrollbar_gripper_width),
        ("scrollbar_gripper_height", metrics.scrollbar_gripper_height),
        ("menu_height", metrics.menu_height),
        ("menu_bar_extra", metrics.menu_bar_extra),
        ("menu_bar_item_inset", metrics.menu_bar_item_inset),
        ("menu_bar_padding", metrics.menu_bar_padding),
        ("menu_item_height", metrics.menu_item_height),
        ("menu_separator_height", metrics.menu_separator_height),
        ("menu_separator_offset", metrics.menu_separator_offset),
        ("menu_separator_indent", metrics.menu_separator_indent),
        ("menu_popup_border", metrics.menu_popup_border),
        ("menu_check_column", metrics.menu_check_column),
        ("menu_arrow_column", metrics.menu_arrow_column),
        ("menu_shortcut_gap", metrics.menu_shortcut_gap),
        ("menu_shadow", metrics.menu_shadow),
        ("toolbar_height", metrics.toolbar_height),
        ("toolbar_border", metrics.toolbar_border),
        ("toolbar_margin", metrics.toolbar_margin),
        ("toolbar_button_width", metrics.toolbar_button_width),
        ("toolbar_button_height", metrics.toolbar_button_height),
        ("toolbar_arrow_width", metrics.toolbar_arrow_width),
        ("status_height", metrics.status_height),
        ("status_top", metrics.status_top),
        ("status_gap", metrics.status_gap),
        ("status_text_left", metrics.status_text_left),
        ("status_grip_box", metrics.status_grip_box),
        ("status_grip_hit", metrics.status_grip_hit),
        ("header_height", metrics.header_height),
        ("header_text_left", metrics.header_text_left),
        ("header_text_right", metrics.header_text_right),
        ("list_text_left", metrics.list_text_left),
        ("list_row_extra", metrics.list_row_extra),
        ("list_view_row_extra", metrics.list_view_row_extra),
        ("tree_row_height", metrics.tree_row_height),
        ("tree_indent", metrics.tree_indent),
        ("tree_box", metrics.tree_box),
        ("tab_top", metrics.tab_top),
        ("tab_height", metrics.tab_height),
        ("tab_pad", metrics.tab_pad),
        ("tab_scroll_arrow", metrics.tab_scroll_arrow),
        ("tab_page_inset", metrics.tab_page_inset),
        ("combo_height", metrics.combo_height),
        ("edit_height", metrics.edit_height),
        ("combo_text_left", metrics.combo_text_left),
        ("combo_text_top", metrics.combo_text_top),
        ("combo_button_width", metrics.combo_button_width),
        ("calendar_inset", metrics.calendar_inset),
        ("calendar_width", metrics.calendar_width),
        ("calendar_height", metrics.calendar_height),
        ("calendar_title_height", metrics.calendar_title_height),
        ("calendar_header_height", metrics.calendar_header_height),
        ("calendar_row_height", metrics.calendar_row_height),
        ("splitter_size", metrics.splitter_size),
        ("progress_gap", metrics.progress_gap),
        ("track_tick_length", metrics.track_tick_length),
        ("row_height", metrics.row_height),
        ("dialog_button_width", metrics.dialog_button_width),
        ("dialog_button_height", metrics.dialog_button_height),
        ("dialog_margin", metrics.dialog_margin),
        ("dialog_icon", metrics.dialog_icon),
        ("dialog_text_x", metrics.dialog_text_x),
        ("dialog_right_margin", metrics.dialog_right_margin),
        ("dialog_button_gap", metrics.dialog_button_gap),
        (
            "dialog_content_to_buttons",
            metrics.dialog_content_to_buttons,
        ),
    ] {
        if value < 0 {
            return Err(error(
                file,
                format!("metrics: {field}: {value} must not be negative"),
            ));
        }
    }
    Ok(())
}

fn validate_fonts(file: &str, fonts: &FontRoles) -> Result<(), Error> {
    for (field, font) in [
        ("ui", &fonts.ui),
        ("menu", &fonts.menu),
        ("caption", &fonts.caption),
    ] {
        if font.family.is_empty() {
            return Err(error(
                file,
                format!("fonts: {field}: family must not be empty"),
            ));
        }
        if font.point_size <= 0 {
            return Err(error(
                file,
                format!(
                    "fonts: {field}: point_size {} must be positive",
                    font.point_size
                ),
            ));
        }
        if font.color.as_deref() == Some("") {
            return Err(error(
                file,
                format!("fonts: {field}: color must not be empty"),
            ));
        }
    }
    Ok(())
}

fn validate_margins(
    file: &str,
    part: &str,
    field: &str,
    margins: PartMargins,
    rect: Option<Rect>,
) -> Result<(), Error> {
    if margins.left < 0 || margins.top < 0 || margins.right < 0 || margins.bottom < 0 {
        return Err(error(
            file,
            format!("part {part:?}: {field}: margins must not be negative"),
        ));
    }
    if let Some(rect) = rect
        && (margins.left.saturating_add(margins.right) > rect.width
            || margins.top.saturating_add(margins.bottom) > rect.height)
    {
        return Err(error(
            file,
            format!(
                "part {part:?}: {field}: margins {}×{} do not fit the {}×{} rect",
                margins.left.saturating_add(margins.right),
                margins.top.saturating_add(margins.bottom),
                rect.width,
                rect.height
            ),
        ));
    }
    Ok(())
}

fn validate_role_map(file: &str, roles: &[String], role_map: &RoleMap) -> Result<(), Error> {
    for y in 0..role_map.height() {
        for x in 0..role_map.width() {
            let pixel = role_map.pixel(x, y);
            for role in [pixel.first, pixel.second].into_iter().flatten() {
                if role as usize > roles.len() {
                    return Err(error(
                        file,
                        format!(
                            "role {} at {},{} does not exist (the theme has {} roles)",
                            role,
                            x,
                            y,
                            roles.len()
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn decode_png(file: &str, bytes: &[u8]) -> Result<Image, Error> {
    Image::from_png(bytes).map_err(|e| error(file, e))
}

fn read_text(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|e| {
        Error::with_source(
            ErrorKind::Theme,
            format!("couldn't read {}", path.display()),
            e,
        )
    })
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, Error> {
    std::fs::read(path).map_err(|e| {
        Error::with_source(
            ErrorKind::Theme,
            format!("couldn't read {}", path.display()),
            e,
        )
    })
}

fn error(file: &str, message: impl fmt::Display) -> Error {
    Error::new(ErrorKind::Theme, format!("{file}: {message}"))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeManifest {
    name: String,
    default_scheme: String,
    #[serde(default)]
    roles: Vec<String>,
    /// Named colours outside the atlas role map (part text roles and code-drawn chrome);
    /// schemes may fill them too, without using one of the 255 role-map slots.
    #[serde(default)]
    extra_roles: Vec<String>,
    metrics: ThemeMetrics,
    fonts: FontRoles,
    parts: PartTable,
    schemes: Vec<String>,
}

/// The parts map, deserialized by hand so duplicate keys are an error instead of silently
/// replacing one another.
#[derive(Debug)]
struct PartTable(Vec<(String, PartDef)>);

impl<'de> Deserialize<'de> for PartTable {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = PartTable;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map of part names to part definitions")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut parts: Vec<(String, PartDef)> = Vec::new();
                while let Some((name, def)) = map.next_entry::<String, PartDef>()? {
                    if parts.iter().any(|(seen, _)| seen == &name) {
                        return Err(serde::de::Error::custom(format!(
                            "duplicate part name {name:?}"
                        )));
                    }
                    parts.push((name, def));
                }
                Ok(PartTable(parts))
            }
        }

        deserializer.deserialize_map(Visitor)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PartDef {
    rect: RectDef,
    #[serde(default)]
    margins: PartMargins,
    #[serde(default)]
    content: PartMargins,
    #[serde(default, deserialize_with = "optional_string")]
    text: Option<String>,
    #[serde(default)]
    sizing: PartSizing,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RectDef {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// A font role's `color` field is a plain role name, not RON's `Some("...")`.
fn optional_string<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}

fn parse_manifest(file: &str, text: &str) -> Result<ThemeManifest, Error> {
    parse_ron(file, text)
}

fn parse_ron<T: DeserializeOwned>(file: &str, text: &str) -> Result<T, Error> {
    ron::from_str(text).map_err(|e| {
        error(
            file,
            format!(
                "line {}, column {}: {}",
                e.span.start.line, e.span.start.col, e.code
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATLAS_SIZE: u32 = 4;

    fn encode_png(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, width, height);
            encoder.set_color(color);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(data).unwrap();
        }
        bytes
    }

    /// A 4×4 RGBA atlas with a few shades and one translucent pixel.
    fn atlas() -> Vec<u8> {
        let mut pixels = Vec::new();
        for y in 0..ATLAS_SIZE {
            for x in 0..ATLAS_SIZE {
                let shade = (0x40 + y * 0x30 + x * 0x08) as u8;
                let alpha = if (x, y) == (3, 3) { 0x80 } else { 0xff };
                pixels.extend_from_slice(&[shade, shade, shade, alpha]);
            }
        }
        encode_png(ATLAS_SIZE, ATLAS_SIZE, png::ColorType::Rgba, &pixels)
    }

    /// A 4×4 RGB role map: left half captions blended into faces, right half faces.
    fn roles() -> Vec<u8> {
        let mut pixels = Vec::new();
        for _y in 0..ATLAS_SIZE {
            for x in 0..ATLAS_SIZE {
                if x < 2 {
                    pixels.extend_from_slice(&[1, 2, 0x80]);
                } else {
                    pixels.extend_from_slice(&[2, 0, 0x00]);
                }
            }
        }
        encode_png(ATLAS_SIZE, ATLAS_SIZE, png::ColorType::Rgb, &pixels)
    }

    fn scheme_text() -> String {
        let mut scheme = Scheme::windows_standard();
        scheme.name = "Tiny Blue".to_owned();
        scheme
            .roles
            .insert("caption".to_owned(), Color::rgb(0x0054e3));
        scheme.roles.insert("face".to_owned(), Color::rgb(0xece9d8));
        scheme.to_ron()
    }

    fn manifest() -> String {
        r##"ThemeManifest(
            name: "Tiny",
            default_scheme: "Tiny Blue",
            roles: ["caption", "face"],
            metrics: ThemeMetrics(
                border_width: 1,
                caption_height: 18,
                caption_button_width: 16,
                scrollbar_size: 16,
                menu_height: 18,
                toolbar_height: 22,
                status_height: 20,
                tab_height: 20,
                row_height: 17,
            ),
            fonts: FontRoles(
                ui: FontRole(family: "MS Sans Serif", point_size: 8, bold: false),
                menu: FontRole(family: "MS Sans Serif", point_size: 8, bold: false),
                caption: FontRole(family: "MS Sans Serif", point_size: 8, bold: true),
            ),
            parts: {
                "Button.PushButton.Normal": (
                    rect: (x: 0, y: 0, width: 2, height: 2),
                    margins: (left: 0, top: 0, right: 0, bottom: 0),
                    content: (left: 1, top: 1, right: 1, bottom: 1),
                    text: "#000000",
                ),
                "Button.PushButton.Hot": (
                    rect: (x: 2, y: 0, width: 2, height: 2),
                ),
            },
            schemes: ["schemes/tiny-blue.ron"],
        )"##
        .to_owned()
    }

    fn theme() -> Result<Theme, Error> {
        let scheme = scheme_text();
        Theme::from_bytes(
            &manifest(),
            &atlas(),
            &roles(),
            &[("schemes/tiny-blue.ron", &scheme)],
        )
    }

    #[test]
    fn loads_a_tiny_theme() {
        let theme = theme().unwrap();
        assert_eq!(theme.name(), "Tiny");
        assert_eq!(theme.default_scheme().name, "Tiny Blue");
        assert_eq!(theme.schemes().count(), 1);
        assert_eq!(theme.atlas().unwrap().width(), ATLAS_SIZE);
        assert_eq!(theme.parts().count(), 2);
        assert_eq!(theme.metrics().caption_height, 18);
        assert!(theme.fonts().caption.bold);

        let normal = theme.resolve("Button.PushButton.Normal").unwrap();
        assert_eq!(normal.rect(), Rect::new(0, 0, 2, 2));
        assert_eq!(normal.margins(), PartMargins::all(0));
        assert_eq!(
            normal.content_margins(),
            PartMargins {
                left: 1,
                top: 1,
                right: 1,
                bottom: 1
            }
        );
        assert_eq!(normal.text_color(), Some(Color::rgb(0x000000)));
        assert_eq!(
            theme.resolve("Button.PushButton.Hot").unwrap().text_color(),
            None
        );

        assert_eq!(theme.role_index("caption"), Some(1));
        assert_eq!(theme.role_index("face"), Some(2));
        assert_eq!(theme.role_index("missing"), None);
        assert_eq!(theme.role_name(1), Some("caption"));
        assert_eq!(theme.role_name(0), None);
        assert_eq!(theme.role_names().collect::<Vec<_>>(), ["caption", "face"]);
    }

    #[test]
    fn fallback_is_state_then_normal_then_none() {
        let theme = theme().unwrap();
        assert_eq!(
            theme
                .part("Button", "PushButton", PartState::Hot)
                .unwrap()
                .name(),
            "Button.PushButton.Hot"
        );
        // `Pressed` is missing, so the part's Normal state answers.
        assert_eq!(
            theme.resolve("Button.PushButton.Pressed").unwrap().name(),
            "Button.PushButton.Normal"
        );
        // There is no Normal part for a class the theme never mentions.
        assert!(theme.resolve("CheckBox.CheckBox.Normal").is_none());
        assert!(
            theme
                .part("CheckBox", "CheckBox", PartState::Normal)
                .is_none()
        );
        // Malformed names aren't guesses.
        assert!(theme.resolve("Button").is_none());
        assert!(theme.resolve("Button.PushButton").is_none());
    }

    #[test]
    fn classic_theme_has_no_parts() {
        let theme = Theme::classic();
        assert!(theme.resolve("Button.PushButton.Normal").is_none());
        assert!(theme.atlas().is_none());
        assert_eq!(theme.default_scheme().name, "Windows Standard");
        assert!(theme.scheme("Windows Classic").is_some());
        assert!(theme.scheme("Classic Dark").is_some());
        assert_eq!(theme.schemes().count(), 3);
        assert!(theme.scheme("Nope").is_none());
        assert_eq!(theme.role_names().count(), 0);
        assert_eq!(Theme::default().name(), "Classic");
    }

    #[test]
    fn the_single_close_name_falls_back_to_the_close_button() {
        // Vista's fixed-dialog part has no XP counterpart, so XP resolves the newer name
        // to its own CloseButton part (M4 item 9a).
        let text = manifest().replace(
            "\"Button.PushButton.Hot\": (",
            "\"Window.CloseButton.Normal\": (\n                    rect: (x: 0, y: 2, width: 2, height: 2),\n                ),\n                \"Button.PushButton.Hot\": (",
        );
        let theme = theme_from(&text).unwrap();
        assert_eq!(
            theme
                .resolve("Window.CloseButtonSingle.Normal")
                .unwrap()
                .name(),
            "Window.CloseButton.Normal"
        );
        assert_eq!(
            theme
                .part("Window", "CloseButtonSingle", PartState::Hot)
                .unwrap()
                .name(),
            "Window.CloseButton.Normal",
            "the state fallback still applies after the name fallback"
        );
        assert!(
            theme
                .part("Window", "CloseButtonSingleMissing", PartState::Normal)
                .is_none()
        );
    }

    #[test]
    fn atlas_and_role_map_dimensions_must_match() {
        let scheme = scheme_text();
        let error = Theme::from_bytes(
            &manifest(),
            &atlas(),
            &encode_png(2, 2, png::ColorType::Rgb, &[0; 2 * 2 * 3]),
            &[("schemes/tiny-blue.ron", &scheme)],
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(ROLES_FILE), "{error}");
        assert!(error.contains("4×4"), "{error}");
        assert!(error.contains("2×2"), "{error}");
    }

    #[test]
    fn part_rect_must_fit_the_atlas() {
        let text = manifest().replace(
            "rect: (x: 0, y: 0, width: 2, height: 2)",
            "rect: (x: 0, y: 0, width: 9, height: 2)",
        );
        let error = theme_from(&text).unwrap_err().to_string();
        assert!(error.contains("Button.PushButton.Normal"), "{error}");
        assert!(error.contains("rect"), "{error}");
        assert!(error.contains("outside"), "{error}");
    }

    #[test]
    fn nine_slice_margins_must_fit_the_rect() {
        let text = manifest().replace(
            "margins: (left: 0, top: 0, right: 0, bottom: 0)",
            "margins: (left: 2, top: 0, right: 2, bottom: 0)",
        );
        let error = theme_from(&text).unwrap_err().to_string();
        assert!(error.contains("Button.PushButton.Normal"), "{error}");
        assert!(error.contains("margins"), "{error}");
        assert!(error.contains("do not fit"), "{error}");
    }

    #[test]
    fn duplicate_part_names_are_rejected() {
        let text = manifest().replace(
            "\"Button.PushButton.Hot\": (",
            "\"Button.PushButton.Normal\": (rect: (x: 2, y: 0, width: 2, height: 2)),\n                \"Button.PushButton.Hot\": (",
        );
        let error = theme_from(&text).unwrap_err().to_string();
        assert!(error.contains(MANIFEST_FILE), "{error}");
        assert!(error.contains("duplicate part name"), "{error}");
        assert!(error.contains("Button.PushButton.Normal"), "{error}");
    }

    #[test]
    fn role_map_may_not_reference_unknown_roles() {
        // Every pixel asks for role 3, but the theme only declares two.
        let role_bytes = encode_png(
            ATLAS_SIZE,
            ATLAS_SIZE,
            png::ColorType::Rgb,
            &[3u8, 0, 0].repeat(16),
        );
        let scheme = scheme_text();
        let error = Theme::from_bytes(
            &manifest(),
            &atlas(),
            &role_bytes,
            &[("schemes/tiny-blue.ron", &scheme)],
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(ROLES_FILE), "{error}");
        assert!(error.contains("role 3"), "{error}");
        assert!(error.contains("does not exist"), "{error}");
    }

    #[test]
    fn scheme_files_must_parse() {
        let scheme = scheme_text().replace("\"#d4d0c8\"", "\"grey\"");
        let error = Theme::from_bytes(
            &manifest(),
            &atlas(),
            &roles(),
            &[("schemes/tiny-blue.ron", &scheme)],
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("schemes/tiny-blue.ron"), "{error}");
        assert!(error.contains("line"), "{error}");
    }

    #[test]
    fn manifest_errors_name_file_line_and_field() {
        let text = manifest().replace("name: \"Tiny\",", "name: \"Tiny\",\n            bogus: 1,");
        let error = theme_from(&text).unwrap_err().to_string();
        assert!(error.contains(MANIFEST_FILE), "{error}");
        assert!(error.contains("line 3"), "{error}");
        assert!(error.contains("bogus"), "{error}");
    }

    #[test]
    fn unknown_scheme_roles_are_rejected() {
        let mut scheme = Scheme::windows_standard();
        scheme.name = "Tiny Blue".to_owned();
        scheme
            .roles
            .insert("not_a_role".to_owned(), Color::rgb(0x123456));
        let text = scheme.to_ron();
        let error = Theme::from_bytes(
            &manifest(),
            &atlas(),
            &roles(),
            &[("schemes/tiny-blue.ron", &text)],
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("schemes/tiny-blue.ron"), "{error}");
        assert!(error.contains("not_a_role"), "{error}");
    }

    #[test]
    fn default_scheme_must_exist() {
        let text = manifest().replace("default_scheme: \"Tiny Blue\"", "default_scheme: \"Nope\"");
        let error = theme_from(&text).unwrap_err().to_string();
        assert!(error.contains("default_scheme"), "{error}");
        assert!(error.contains("Nope"), "{error}");
    }

    #[test]
    fn scheme_count_must_match_the_manifest() {
        let error = Theme::from_bytes(&manifest(), &atlas(), &roles(), &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("schemes"), "{error}");
        assert!(error.contains("lists 1"), "{error}");
    }

    #[test]
    fn bad_part_names_are_rejected() {
        let text = manifest().replace("\"Button.PushButton.Normal\": (", "\"Button\": (");
        let error = theme_from(&text).unwrap_err().to_string();
        assert!(error.contains("class.part.state"), "{error}");
    }

    #[test]
    fn negative_metrics_are_rejected() {
        let text = manifest().replace("caption_height: 18", "caption_height: -1");
        let error = theme_from(&text).unwrap_err().to_string();
        assert!(error.contains("metrics"), "{error}");
        assert!(error.contains("caption_height"), "{error}");
    }

    fn theme_from(manifest: &str) -> Result<Theme, Error> {
        let scheme = scheme_text();
        Theme::from_bytes(
            manifest,
            &atlas(),
            &roles(),
            &[("schemes/tiny-blue.ron", &scheme)],
        )
    }

    #[test]
    fn ron_parser_matches_the_test_manifest() {
        // `parse_ron` isn't used by the manifest parser, but keep it honest: it is the
        // helper scheme-like fixtures use and must name the file and line.
        let error = parse_ron::<ThemeMetrics>("bad.ron", "( border_width: - )")
            .unwrap_err()
            .to_string();
        assert!(error.contains("bad.ron"), "{error}");
        assert!(error.contains("line"), "{error}");
    }
}
