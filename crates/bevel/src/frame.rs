//! The window frame (the Win32 "non-client area"): caption, borders and caption buttons.
//!
//! The same layout, hit testing and painting serve native windows (where the frame fills the
//! OS window) and virtual windows (drawn inside a host surface), see DESIGN.md §5.1.
//! Sizes come from the scheme's [`Metrics`], or from the active data theme's
//! [`ThemeMetrics`] once it has frame art.

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::Image,
    paint::PaintCx,
    render::DrawList,
    theme::{Edge as BevelEdge, Metrics, PartState, Scheme, ThemeMetrics, draw_edge},
};

/// How far along an edge the diagonal resize zones extend from each corner.
const CORNER: i32 = 16;

/// A caption icon's cell: 16×16, inset 2 pixels from the caption's content edge and centered
/// vertically. Measured on XP's classic style: Notepad's icon art fills x 7–20 and the title
/// text starts at x 24 with the caption at x 4 (the cell is x 6–21 and the text cell x 23).
const ICON_SIZE: i32 = 16;
const ICON_INSET: i32 = 2;
/// Where XP's title text starts after the icon cell's right edge. Vista adds a second pixel:
/// its Notepad cell is x 16–31 with the text cell at x 34.
const ICON_TEXT_GAP: i32 = 1;

/// A command in a window's system menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SystemMenuItem {
    Restore,
    Move,
    Size,
    Minimize,
    Maximize,
    Close,
}

/// The frame sizes a window lays out with: Classic's [`Metrics`] or a data theme's
/// [`ThemeMetrics`]. Keeping both in one value lets the frame use a theme's measured caption
/// and button geometry without changing Classic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameSizes {
    resizable_border: i32,
    fixed_border: i32,
    caption_height: i32,
    /// The visible caption height when maximized; 0 derives it from the frame width.
    maximized_caption_height: i32,
    /// The measured top offset of maximized caption buttons; 0 derives it from `button_top`.
    maximized_button_top: i32,
    fixed_caption_height: i32,
    button: Size,
    /// A fixed dialog's close button size (Vista's 42×15 single close).
    fixed_button: Size,
    button_top: i32,
    fixed_button_top: i32,
    button_right: i32,
    fixed_button_right: i32,
    /// The gap before the close button (Classic has one there).
    close_gap: i32,
    /// The gap between the other caption buttons (Classic has none).
    button_gap: i32,
    /// Whether a one-pixel face-colored line separates the caption from the client.
    client_separator: bool,
    /// Classic button insets are measured from the border, themed ones from the window.
    from_classic: bool,
    /// The caption icon cell's inset from the caption's content edge.
    icon_inset: i32,
    /// The gap between the icon cell and the title text.
    icon_text_gap: i32,
    /// A tool window's small caption height, close button and title weight.
    tool_caption_height: i32,
    tool_button: Size,
    tool_button_top: i32,
    tool_button_right: i32,
    tool_caption_bold: bool,
    /// Whether the caption starts at the window's top edge (XP's frame side bands start
    /// below it) instead of below a Classic border.
    caption_at_top: bool,
    /// Whether the caption spans the whole window width (XP/Vista) instead of sitting
    /// between the side borders (Classic).
    caption_full_width: bool,
    /// How far the diagonal resize zones reach in from a top corner. Win32 sizes the
    /// top-corner zones from the caption-button width (SM_CXSIZE), so they extend along the
    /// top edge and down the side past a Classic 16 px border.
    resize_corner: i32,
}

impl FrameSizes {
    /// Win98/2000 geometry from an Appearance [`Metrics`] table.
    pub(crate) fn classic(metrics: &Metrics) -> Self {
        let border = metrics.frame();
        Self {
            resizable_border: border,
            fixed_border: 3,
            caption_height: metrics.caption_height,
            maximized_caption_height: 0,
            maximized_button_top: 0,
            fixed_caption_height: metrics.caption_height,
            button: metrics.caption_button(),
            fixed_button: metrics.caption_button(),
            button_top: 2,
            fixed_button_top: 2,
            button_right: 2,
            fixed_button_right: 2,
            close_gap: 2,
            button_gap: 0,
            client_separator: true,
            from_classic: true,
            icon_inset: ICON_INSET,
            icon_text_gap: ICON_TEXT_GAP,
            caption_at_top: false,
            caption_full_width: false,
            tool_caption_height: 15,
            tool_button: Size::new(12, 12),
            tool_button_top: 2,
            tool_button_right: 2,
            tool_caption_bold: false,
            resize_corner: CORNER,
        }
    }

    /// XP/Vista geometry from a theme manifest.
    pub(crate) fn themed(metrics: &ThemeMetrics) -> Self {
        Self {
            resizable_border: metrics.border_width.max(0) + 3,
            fixed_border: metrics.fixed_border_width.max(0),
            caption_height: metrics.caption_height.max(0),
            maximized_caption_height: metrics.maximized_caption_height.max(0),
            maximized_button_top: metrics.maximized_caption_button_top.max(0),
            fixed_caption_height: if metrics.fixed_caption_height > 0 {
                metrics.fixed_caption_height
            } else {
                metrics.caption_height
            },
            button: Size::new(
                metrics.caption_button_width.max(1),
                metrics.caption_button_height.max(1),
            ),
            fixed_button: Size::new(
                if metrics.fixed_caption_button_width > 0 {
                    metrics.fixed_caption_button_width
                } else {
                    metrics.caption_button_width.max(1)
                },
                if metrics.fixed_caption_button_height > 0 {
                    metrics.fixed_caption_button_height
                } else {
                    metrics.caption_button_height.max(1)
                },
            ),
            button_top: metrics.caption_button_top.max(0),
            fixed_button_top: if metrics.fixed_caption_button_top > 0 {
                metrics.fixed_caption_button_top
            } else {
                metrics.caption_button_top.max(0)
            },
            button_right: metrics.caption_button_right.max(0),
            fixed_button_right: if metrics.fixed_caption_button_right > 0 {
                metrics.fixed_caption_button_right
            } else {
                metrics.caption_button_right.max(0)
            },
            close_gap: metrics.caption_button_gap.max(0),
            button_gap: metrics.caption_button_gap.max(0),
            client_separator: false,
            from_classic: false,
            icon_inset: ICON_INSET + metrics.border_width.max(0) + 3,
            icon_text_gap: if metrics.caption_icon_gap > 0 {
                metrics.caption_icon_gap
            } else {
                ICON_TEXT_GAP
            },
            caption_at_top: true,
            caption_full_width: true,
            tool_caption_height: if metrics.tool_caption_height > 0 {
                metrics.tool_caption_height
            } else {
                metrics.fixed_caption_height.max(16)
            },
            tool_button: Size::new(
                if metrics.tool_caption_button_width > 0 {
                    metrics.tool_caption_button_width
                } else {
                    (metrics.tool_caption_height.max(16) - 4).max(8)
                },
                if metrics.tool_caption_button_height > 0 {
                    metrics.tool_caption_button_height
                } else {
                    (metrics.tool_caption_height.max(16) - 4).max(8)
                },
            ),
            tool_button_top: metrics.tool_caption_button_top.max(0),
            tool_button_right: metrics.tool_caption_button_right.max(0),
            tool_caption_bold: metrics.tool_caption_bold,
            resize_corner: CORNER.max(metrics.caption_button_width.max(1)),
        }
    }

    /// The active theme's sizes, or Classic's when none is set. A theme without frame art
    /// keeps Classic geometry, so a synthetic theme that only supplies widgets still has a
    /// Classic frame.
    pub(crate) fn resolve(scheme: &Scheme, theme: Option<&crate::Theme>) -> Self {
        let themed = theme.filter(|theme| {
            theme.resolve("Window.Frame.Resizable").is_some()
                || theme.resolve("Window.Frame.Fixed").is_some()
        });
        themed.map_or_else(
            || Self::classic(&scheme.metrics),
            |theme| Self::themed(theme.metrics()),
        )
    }

    /// The sizes from the metrics alone, as the layout pass gets them (there is no scheme or
    /// theme there). [`ThemeMetrics::classic_frame`] records which geometry applies.
    pub(crate) fn from_metrics(metrics: &ThemeMetrics) -> Self {
        if metrics.classic_frame {
            Self::classic(&Metrics {
                border_width: metrics.border_width,
                caption_height: metrics.caption_height,
                caption_button_width: metrics.caption_button_width,
                scrollbar_size: metrics.scrollbar_size,
                menu_height: metrics.menu_height,
            })
        } else {
            Self::themed(metrics)
        }
    }

    /// A resizable window's caption height.
    pub(crate) fn caption_height(&self) -> i32 {
        self.caption_height
    }

    /// A resizable window's frame width (the border around the caption and client).
    pub(crate) fn frame_width(&self) -> i32 {
        self.resizable_border
    }

    /// The caption height of a tool-window frame: the size of a dock panel's caption, one
    /// text line with three pixels above and below, clamped like the dock host's.
    pub(crate) fn tool_caption_height(&self) -> i32 {
        self.tool_caption_height.clamp(14, 24)
    }

    /// The outer rectangle that gives `client` as a resizable window's client area.
    ///
    /// The design surface keeps its design-time form's client area at a fixed place, so the
    /// outer frame grows with the current theme's border and caption (XP's caption is 30 px,
    /// Classic's 18). `FrameLayout::new(outer, WindowState::Normal, self, BorderStyle::Sizeable).client`
    /// is then `client`.
    pub(crate) fn outer_for_client(&self, client: Rect) -> Rect {
        let border = self.resizable_border;
        let cap_offset = if self.caption_at_top { 0 } else { border };
        let top = self.caption_height + i32::from(self.client_separator) + cap_offset;
        Rect::new(
            client.x - border,
            client.y - top,
            client.width + 2 * border,
            client.height + top + border,
        )
    }

    /// The smallest outer size a window can be resized to.
    pub(crate) fn min_window_size(&self) -> Size {
        Size::new(
            120,
            2 * self.resizable_border + self.caption_height + i32::from(self.client_separator),
        )
    }

    /// The size of a minimized virtual window.
    pub(crate) fn minimized_size(&self) -> Size {
        Size::new(160, 2 * self.resizable_border + self.caption_height)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum WindowState {
    #[default]
    Normal,
    Maximized,
    Minimized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CaptionButton {
    Minimize,
    Maximize,
    Restore,
    Close,
    /// A dialog's help button (a form opts in with `FormBuilder::help`); it has no handler
    /// yet.
    Help,
}

impl CaptionButton {
    /// The `Window.<part>Button.<state>` part name segment for this button.
    pub(crate) fn part(self) -> &'static str {
        match self {
            Self::Minimize => "MinimizeButton",
            Self::Maximize => "MaximizeButton",
            Self::Restore => "RestoreButton",
            Self::Close => "CloseButton",
            Self::Help => "HelpButton",
        }
    }
}

/// A border or corner a window can be resized from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

impl Edge {
    pub fn moves_left(self) -> bool {
        matches!(self, Edge::West | Edge::NorthWest | Edge::SouthWest)
    }
    pub fn moves_right(self) -> bool {
        matches!(self, Edge::East | Edge::NorthEast | Edge::SouthEast)
    }
    pub fn moves_top(self) -> bool {
        matches!(self, Edge::North | Edge::NorthEast | Edge::NorthWest)
    }
    pub fn moves_bottom(self) -> bool {
        matches!(self, Edge::South | Edge::SouthEast | Edge::SouthWest)
    }
}

/// What a point on a window is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Client,
    /// The menu bar, between the caption and the client area.
    Menu,
    Caption,
    /// The system-menu icon at the caption's left edge.
    Icon,
    Border(Edge),
    Button(CaptionButton),
}

/// A form's frame (VCL's `BorderStyle`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum BorderStyle {
    /// A resizable frame with minimize, maximize and close buttons (`bsSizeable`).
    #[default]
    Sizeable,
    /// A fixed 3 px dialog frame with only a close button (`bsDialog`), as message boxes
    /// and dialogs have.
    Dialog,
    /// A resizable dialog frame (`WS_THICKFRAME | DS_MODALFRAME`): the dialog's caption
    /// height and Help/Close buttons, but a thick drag border and a size grip. Common file
    /// dialogs use it; the caption cannot maximize.
    ResizableDialog,
    /// A small resizable tool-window frame with a title and one close button: the frame a
    /// floating [`DockPanel`](crate::DockPanel) gets (VS2002's floating tool window). The
    /// caption is the height of a tool caption, not a full title bar.
    ToolWindow,
}

/// The caption buttons a frame shows when the app overrides its border's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CaptionButtons {
    /// `WS_SYSMENU`: the close button and the system menu.
    pub system_menu: bool,
    /// `WS_MINIMIZEBOX`: a minimize button.
    pub minimize: bool,
    /// `WS_MAXIMIZEBOX`: a maximize button.
    pub maximize: bool,
    /// `DS_CONTEXTHELP`: the "?" help button.
    pub context_help: bool,
}

/// The computed frame geometry of one window.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FrameLayout {
    pub outer: Rect,
    pub border: i32,
    pub caption: Rect,
    pub client: Rect,
    /// The menu bar, if the form has one.
    pub menu: Option<Rect>,
    pub buttons: Vec<(CaptionButton, Rect)>,
    /// Whether the form has a caption icon (the system-menu click area).
    pub icon: bool,
    /// The caption icon cell's inset from the caption's content edge.
    icon_inset: i32,
    /// The gap between the icon cell and the title text.
    icon_text_gap: i32,
    pub resizable: bool,
    /// Whether the close button works (a message box without Cancel grays it).
    pub close_enabled: bool,
    pub style: BorderStyle,
    /// Whether a one-pixel face-colored line separates the caption from the client.
    client_separator: bool,
    /// Whether the window is maximized: the frame art is skipped and the caption's top corners
    /// are square, as Win32 does when the border is pushed off-screen.
    maximized: bool,
    /// Whether a tool window's title uses the bold strike.
    tool_caption_bold: bool,
    /// The top-corner resize reach, from the caption-button size.
    resize_corner: i32,
}

impl FrameLayout {
    pub fn new(outer: Rect, state: WindowState, sizes: &FrameSizes, style: BorderStyle) -> Self {
        // Maximized windows have no visible border, as on Win32 where it is pushed off-screen.
        let border = match (state, style) {
            (WindowState::Maximized, _) => 0,
            (_, BorderStyle::Sizeable | BorderStyle::ToolWindow | BorderStyle::ResizableDialog) => {
                sizes.resizable_border
            }
            (_, BorderStyle::Dialog) => sizes.fixed_border,
        };
        // A maximized framed window sits at (-frame, -frame): the frame hangs off-screen
        // and the visible caption is the caption height minus that frame thickness.
        let hidden_frame = state == WindowState::Maximized
            && style == BorderStyle::Sizeable
            && !sizes.from_classic;
        let caption_height = match style {
            BorderStyle::Sizeable if hidden_frame => {
                if sizes.maximized_caption_height > 0 {
                    sizes.maximized_caption_height
                } else {
                    (sizes.caption_height - sizes.resizable_border).max(0)
                }
            }
            BorderStyle::Sizeable => sizes.caption_height,
            BorderStyle::Dialog | BorderStyle::ResizableDialog => sizes.fixed_caption_height,
            BorderStyle::ToolWindow => sizes.tool_caption_height(),
        };
        let caption = if sizes.caption_full_width {
            // XP/Vista captions span the full window width: the side bands begin below
            // them, and the caption's own rounded top corners show the desktop.
            Rect::new(outer.x, outer.y, outer.width, caption_height)
        } else {
            Rect::new(
                outer.x + border,
                outer.y + if sizes.caption_at_top { 0 } else { border },
                outer.width - 2 * border,
                caption_height,
            )
        };
        let button = match style {
            BorderStyle::Sizeable => sizes.button,
            BorderStyle::Dialog | BorderStyle::ResizableDialog => sizes.fixed_button,
            BorderStyle::ToolWindow => sizes.tool_button,
        };
        let client_top = caption.bottom() + i32::from(sizes.client_separator);
        let client = Rect::new(
            outer.x + border,
            client_top,
            (outer.width - 2 * border).max(0),
            (outer.bottom() - border - client_top).max(0),
        );

        let (top, right, close_gap, button_gap) = match style {
            BorderStyle::Sizeable => (
                sizes.button_top,
                sizes.button_right,
                sizes.close_gap,
                sizes.button_gap,
            ),
            BorderStyle::Dialog | BorderStyle::ResizableDialog => (
                sizes.fixed_button_top,
                sizes.fixed_button_right,
                sizes.close_gap,
                sizes.button_gap,
            ),
            BorderStyle::ToolWindow => (
                sizes.tool_button_top,
                sizes.tool_button_right,
                sizes.close_gap,
                sizes.button_gap,
            ),
        };
        // Classic measures the inset from the caption's edge (the border), so a maximized
        // window keeps its 2 px margin; XP's measured offsets are from the window's edge.
        // A tool window's insets are always from its window edge.
        let (top, right) = if hidden_frame {
            // The visible frame is the inner part of the off-screen border: the buttons
            // move up by the full frame and in by all but the 1 px outer outline.
            (
                if sizes.maximized_button_top > 0 {
                    sizes.maximized_button_top
                } else {
                    sizes.button_top.saturating_sub(sizes.resizable_border)
                },
                sizes
                    .button_right
                    .saturating_sub(sizes.resizable_border.saturating_sub(1)),
            )
        } else if sizes.from_classic && style != BorderStyle::ToolWindow {
            (border + top, border + right)
        } else {
            (top, right)
        };
        let close = Rect::new(
            outer.right() - right - button.width,
            outer.y + top,
            button.width,
            button.height,
        );
        let middle = close.translate(Point::new(-(close_gap + button.width), 0));
        let left = middle.translate(Point::new(-(button_gap + button.width), 0));
        let buttons = match (style, state) {
            (BorderStyle::Dialog | BorderStyle::ResizableDialog | BorderStyle::ToolWindow, _) => {
                vec![(CaptionButton::Close, close)]
            }
            (_, WindowState::Normal) => vec![
                (CaptionButton::Minimize, left),
                (CaptionButton::Maximize, middle),
                (CaptionButton::Close, close),
            ],
            (_, WindowState::Maximized) => vec![
                (CaptionButton::Minimize, left),
                (CaptionButton::Restore, middle),
                (CaptionButton::Close, close),
            ],
            (_, WindowState::Minimized) => vec![
                (CaptionButton::Restore, left),
                (CaptionButton::Maximize, middle),
                (CaptionButton::Close, close),
            ],
        };

        Self {
            outer,
            border,
            caption,
            client,
            menu: None,
            buttons,
            icon: false,
            icon_inset: sizes.icon_inset.saturating_sub(if hidden_frame {
                sizes.resizable_border
            } else {
                0
            }),
            icon_text_gap: sizes.icon_text_gap,
            resizable: state == WindowState::Normal
                && matches!(
                    style,
                    BorderStyle::Sizeable | BorderStyle::ToolWindow | BorderStyle::ResizableDialog
                ),
            close_enabled: true,
            style,
            client_separator: sizes.client_separator,
            maximized: state == WindowState::Maximized,
            tool_caption_bold: sizes.tool_caption_bold,
            resize_corner: sizes.resize_corner,
        }
    }

    /// Whether the window is maximized: no frame art and a square-cornered caption.
    pub(crate) fn maximized(&self) -> bool {
        self.maximized
    }

    /// The themed caption part for this frame, matching the one [`paint`] draws.
    pub(crate) fn caption_part(&self) -> &'static str {
        match (self.style, self.maximized()) {
            (BorderStyle::Sizeable, true) => "CaptionMaximized",
            (BorderStyle::Sizeable, false) => "Caption",
            (BorderStyle::Dialog | BorderStyle::ResizableDialog, _) => "CaptionFixed",
            (BorderStyle::ToolWindow, _) => "SmallCaption",
        }
    }

    /// Whether a one-pixel face-colored line separates the caption from the client.
    pub(crate) fn client_separator(&self) -> bool {
        self.client_separator
    }

    /// The caption icon's cell, when the form has an icon: 16×16, inset from the caption's
    /// left edge and vertically centered (Windows' system-menu click area). Tool windows
    /// have no system-menu icon.
    pub(crate) fn icon_rect(&self) -> Option<Rect> {
        (self.icon && self.style != BorderStyle::ToolWindow).then(|| {
            Rect::new(
                self.caption.x + self.icon_inset,
                self.caption.y + (self.caption.height - ICON_SIZE).max(0) / 2,
                ICON_SIZE,
                ICON_SIZE,
            )
        })
    }

    /// Takes a `height` menu bar off the top of the client area.
    pub fn with_menu_bar(mut self, height: i32) -> Self {
        if height > 0 {
            let bar = Rect::new(self.client.x, self.client.y, self.client.width, height);
            self.client = Rect::new(
                self.client.x,
                self.client.y + height,
                self.client.width,
                (self.client.height - height).max(0),
            );
            self.menu = Some(bar);
        }
        self
    }

    pub fn hit_test(&self, point: Point) -> Option<Part> {
        if !self.outer.contains(point) {
            return None;
        }
        if let Some((button, _)) = self.buttons.iter().find(|(_, rect)| rect.contains(point)) {
            return Some(Part::Button(*button));
        }
        if self.icon_rect().is_some_and(|rect| rect.contains(point)) {
            return Some(Part::Icon);
        }
        // Win32's top corners resize diagonally over a caption-button-sized square; the
        // caption buttons above already won inside it. This lets the OS show the NW/NE
        // cursor and the drag handle at the very corners of a frameless themed window.
        if self.resizable
            && point.y < self.outer.y + self.resize_corner
            && point.x < self.outer.x + self.resize_corner
        {
            return Some(Part::Border(Edge::NorthWest));
        }
        if self.resizable
            && point.y < self.outer.y + self.resize_corner
            && point.x >= self.outer.right() - self.resize_corner
        {
            return Some(Part::Border(Edge::NorthEast));
        }
        if self.caption.contains(point) {
            return Some(Part::Caption);
        }
        if self.resizable
            && let Some(edge) = self.edge_at(point)
        {
            return Some(Part::Border(edge));
        }
        if self.menu.is_some_and(|menu| menu.contains(point)) {
            return Some(Part::Menu);
        }
        Some(Part::Client)
    }

    fn edge_at(&self, p: Point) -> Option<Edge> {
        let r = self.outer;
        let b = self.border;
        let (left, right) = (p.x < r.x + b, p.x >= r.right() - b);
        let (top, bottom) = (p.y < r.y + b, p.y >= r.bottom() - b);
        if !(left || right || top || bottom) {
            return None;
        }
        // Along a border, the stretch nearest a corner resizes diagonally.
        let (near_left, near_right) = (p.x < r.x + CORNER, p.x >= r.right() - CORNER);
        let (near_top, near_bottom) = (p.y < r.y + CORNER, p.y >= r.bottom() - CORNER);
        let west = left || (near_left && (top || bottom));
        let east = right || (near_right && (top || bottom));
        let north = top || (near_top && (left || right));
        let south = bottom || (near_bottom && (left || right));
        Some(match (north, south, west, east) {
            (true, _, true, _) => Edge::NorthWest,
            (true, _, _, true) => Edge::NorthEast,
            (_, true, true, _) => Edge::SouthWest,
            (_, true, _, true) => Edge::SouthEast,
            (true, ..) => Edge::North,
            (_, true, ..) => Edge::South,
            (_, _, true, _) => Edge::West,
            _ => Edge::East,
        })
    }

    /// Rebuilds the caption buttons from an app's dialog-style flags. A fixed dialog keeps
    /// its caption metrics; only the buttons change. No system menu means no buttons at all,
    /// as Win32 hides them when `WS_SYSMENU` is clear.
    pub(crate) fn set_caption_buttons(&mut self, sizes: &FrameSizes, buttons: CaptionButtons) {
        let Some((_, close)) = self
            .buttons
            .iter()
            .find(|(button, _)| *button == CaptionButton::Close)
            .copied()
        else {
            self.buttons.clear();
            return;
        };
        let middle = close.translate(Point::new(-(sizes.close_gap + close.width), 0));
        let left = middle.translate(Point::new(-(sizes.button_gap + close.width), 0));
        let help = Rect::new(
            close.x - 2 - close.width,
            close.y,
            close.width,
            close.height,
        );
        let mut rebuilt = Vec::new();
        if buttons.context_help {
            rebuilt.push((CaptionButton::Help, help));
        }
        if buttons.system_menu {
            if buttons.minimize {
                rebuilt.push((CaptionButton::Minimize, left));
            }
            if buttons.maximize {
                rebuilt.push((CaptionButton::Maximize, middle));
            }
            rebuilt.push((CaptionButton::Close, close));
        }
        self.buttons = rebuilt;
    }

    /// Adds a help button left of the close button, as XP property sheets have.
    pub fn add_help_button(&mut self) {
        let Some((_, close)) = self
            .buttons
            .iter()
            .find(|(button, _)| *button == CaptionButton::Close)
            .copied()
        else {
            return;
        };
        let help = Rect::new(
            close.x - 2 - close.width,
            close.y,
            close.width,
            close.height,
        );
        self.buttons.insert(0, (CaptionButton::Help, help));
    }

    pub fn button_rect(&self, button: CaptionButton) -> Option<Rect> {
        self.buttons
            .iter()
            .find(|(b, _)| *b == button)
            .map(|(_, rect)| *rect)
    }
}

/// Returns `bounds` resized by dragging `edge` by `delta`, never smaller than `min`.
pub(crate) fn resize_rect(bounds: Rect, edge: Edge, delta: Point, min: Size) -> Rect {
    let (mut left, mut top) = (bounds.x, bounds.y);
    let (mut right, mut bottom) = (bounds.right(), bounds.bottom());
    if edge.moves_left() {
        left = (left + delta.x).min(right - min.width);
    }
    if edge.moves_right() {
        right = (right + delta.x).max(left + min.width);
    }
    if edge.moves_top() {
        top = (top + delta.y).min(bottom - min.height);
    }
    if edge.moves_bottom() {
        bottom = (bottom + delta.y).max(top + min.height);
    }
    Rect::new(left, top, right - left, bottom - top)
}

/// How to paint a frame.
pub(crate) struct FrameLook<'a> {
    pub active: bool,
    /// A caption button that is held down with the pointer over it.
    pub pressed: Option<CaptionButton>,
    /// A caption button the pointer is over.
    pub hot: Option<CaptionButton>,
    /// The window's caption icon, drawn in the system-menu cell.
    pub icon: Option<&'a Image>,
    /// Whether `icon` is the built-in MDI window glyph, painted in the scheme's icon colours.
    pub default_icon: bool,
    pub scheme: &'a Scheme,
}

/// The built-in 16×16 MDI window glyph, painted from primitives in the scheme's icon colours.
pub(crate) fn paint_default_icon(cx: &mut PaintCx<'_>, rect: Rect, s: &Scheme) {
    const ROWS: [&str; 14] = [
        "................",
        "..BBBBBBBBBBBB..",
        "..BTTTTTTTTTTB..",
        "..BTTTTTTTTTTB..",
        "..BTTTTTTTTTTB..",
        "..BBBBBBBBBBBB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BWWWWWWWWWWB..",
        "..BBBBBBBBBBBB..",
        "................",
    ];
    for (y, row) in ROWS.iter().enumerate() {
        for (x, pixel) in row.chars().enumerate() {
            let color = match pixel {
                'B' => s.icon_border,
                'T' => s.icon_title,
                'W' => s.icon_face,
                _ => continue,
            };
            let px = rect.x + x as i32;
            let py = rect.y + y as i32 + 1;
            if px >= rect.x + rect.width || py >= rect.y + rect.height {
                continue;
            }
            cx.list().fill_rect(Rect::new(px, py, 1, 1), color);
        }
    }
}

/// A dark version of a caption color for the 1 px XP caption drop shadow. Derived from the
/// measured Luna Blue shadow `(8,66,150)` on the `(0,85,229)` caption body.
fn shadow_color(color: Color) -> Color {
    Color::new(
        (u16::from(color.r) * 3 / 5) as u8,
        (u16::from(color.g) * 3 / 5) as u8,
        (u16::from(color.b) * 3 / 5) as u8,
        color.a,
    )
}

/// Paints the frame, caption and empty client area, with `caption` as the title.
pub(crate) fn paint(
    cx: &mut PaintCx<'_>,
    layout: &FrameLayout,
    look: &FrameLook<'_>,
    caption: &str,
) {
    let s = look.scheme;
    let outer = layout.outer;
    let caption_part = layout.caption_part();
    let caption_state = if look.active {
        PartState::Active
    } else {
        PartState::Inactive
    };
    let (active_frame, inactive_frame) = match layout.style {
        BorderStyle::Sizeable | BorderStyle::ResizableDialog => {
            ("Window.Frame.Resizable", "Window.Frame.ResizableInactive")
        }
        BorderStyle::Dialog | BorderStyle::ToolWindow => {
            ("Window.Frame.Fixed", "Window.Frame.FixedInactive")
        }
    };
    let frame_name = if look.active {
        active_frame
    } else {
        inactive_frame
    };
    // A maximized window's border is off-screen on Win32, so the frame art is not drawn at all
    // (otherwise its side and bottom bands would show) and the caption's top corners are square.
    let themed_frame = !layout.maximized() && cx.nine_slice_named(frame_name, outer);
    let themed_caption = cx.nine_slice_part("Window", caption_part, caption_state, layout.caption);

    if !themed_frame && layout.border > 0 {
        let list = cx.list();
        let border = if matches!(layout.style, BorderStyle::Dialog | BorderStyle::ToolWindow) {
            s.button_face
        } else if look.active {
            s.active_border
        } else {
            s.inactive_border
        };
        list.fill_rect(outer, border);
        draw_edge(list, outer, BevelEdge::Raised, s);
    }
    if !themed_caption {
        let list = cx.list();
        let (from, to) = if look.active {
            (s.active_caption, s.gradient_active_caption)
        } else {
            (s.inactive_caption, s.gradient_inactive_caption)
        };
        // Windows ends the ramp where the leftmost caption button starts and fills the rest
        // flat, measured on Notepad (600 px: the end colour starts at x 542, the minimize
        // button's left edge) and the mouse dialog (404 px: x 365, the help button's edge).
        let ramp_end = layout
            .buttons
            .iter()
            .map(|(_, rect)| rect.x)
            .min()
            .unwrap_or(layout.caption.right())
            .clamp(layout.caption.x, layout.caption.right());
        list.fill_rect(layout.caption, to);
        let ramp = Rect::new(
            layout.caption.x,
            layout.caption.y,
            ramp_end - layout.caption.x,
            layout.caption.height,
        );
        if !ramp.is_empty() {
            list.fill_gradient_h(ramp, from, to);
        }
    }
    // The client area, and (Classic only) the one-pixel line under the caption.
    cx.list().fill_rect(
        if layout.client_separator() {
            Rect::new(
                layout.caption.x,
                layout.caption.bottom(),
                layout.caption.width,
                1 + layout.client.height,
            )
        } else {
            layout.client
        },
        s.button_face,
    );

    // A maximized Vista Basic window keeps only the frame's innermost pixel on each side and
    // its last client-edge row: measured on 47 (active `b5cfe7`/`a4c9e3`, bottom `b7d9ed`)
    // and 48 (inactive `c5daed`/`b7d5ea`, bottom `c7e2f1`); the 8 px frame is off-screen.
    if layout.maximized()
        && cx.part_named("Window.Frame.Resizable").is_some()
        && cx.role_color("combo_border").is_some()
        && cx.role_color("combo_btn_border").is_some()
        && cx.role_color("combo_btn_bottom").is_some()
    {
        let role = |name: &str| cx.role_color(name).unwrap_or(s.button_face);
        let (left, right, bottom, inner) = if look.active {
            (
                role("combo_border"),
                role("combo_btn_border"),
                role("combo_btn_bottom"),
                role("edit_inner"),
            )
        } else {
            (
                role("header_border"),
                role("combo_btn_bottom"),
                role("edit_inner"),
                role("cap_inactive_bottom"),
            )
        };
        let list = cx.list();
        let top = layout.caption.bottom();
        let (right_x, bottom_y) = (outer.right() - 1, outer.bottom() - 1);
        list.fill_rect(Rect::new(outer.x, bottom_y, outer.width, 1), bottom);
        list.fill_rect(Rect::new(outer.x, top, 1, outer.bottom() - top), left);
        list.fill_rect(Rect::new(right_x, top, 1, outer.bottom() - top), right);
        if !layout.client.is_empty() {
            // The first and last client rows also carry the frame's light inner column.
            for y in [layout.client.y, bottom_y - 1] {
                list.fill_rect(Rect::new(outer.x + 1, y, 1, 1), inner);
                list.fill_rect(Rect::new(right_x - 1, y, 1, 1), inner);
            }
        }
    }

    for (button, rect) in &layout.buttons {
        let enabled = *button != CaptionButton::Close || layout.close_enabled;
        let pressed = enabled && look.pressed == Some(*button);
        let hot = enabled && look.hot == Some(*button);
        // XP fixed dialogs draw their 42 px single close part; Vista's fixed close is the
        // same 28 px part as a resizable window's, so a theme whose two widths agree uses
        // the standard art. Classic has no parts.
        let single = layout.style == BorderStyle::Dialog
            && *button == CaptionButton::Close
            && cx.theme().is_some_and(|theme| {
                theme.metrics().fixed_caption_button_width != theme.metrics().caption_button_width
            });
        let part = if single {
            "CloseButtonSingle"
        } else if layout.style == BorderStyle::ToolWindow && *button == CaptionButton::Close {
            "SmallCloseButton"
        } else {
            button.part()
        };
        paint_caption_button(cx, *rect, *button, part, pressed, hot, enabled, look.active);
    }

    // The caption icon in the system-menu cell, then the title text, left-aligned and
    // clipped short of the buttons. Tool windows have no icon (`icon_rect` is None).
    if let Some(rect) = layout.icon_rect() {
        if look.default_icon {
            paint_default_icon(cx, rect, s);
        } else if let Some(image) = look.icon {
            cx.image(rect, image);
        }
    }
    let style = if layout.style == BorderStyle::ToolWindow {
        let mut style = cx.ui_style();
        style.bold = layout.tool_caption_bold;
        style
    } else {
        cx.caption_style()
    };
    let height = cx.measure(caption, style).height;
    let content = cx.content_margins("Window", caption_part, caption_state);
    let x = if let Some(icon) = layout.icon_rect() {
        icon.right() + layout.icon_text_gap
    } else if themed_caption {
        outer.x + content.left
    } else {
        layout.caption.x + 2
    };
    let inset = if themed_caption { content.right } else { 2 };
    let right = layout
        .buttons
        .first()
        .map_or(layout.caption.right(), |(_, r)| r.x)
        - inset;
    let text_area = Rect::new(
        x,
        layout.caption.y,
        (right - x).max(0),
        layout.caption.height,
    );
    let classic_color = if look.active {
        s.caption_text
    } else {
        s.inactive_caption_text
    };
    let color = cx.text_color("Window", caption_part, caption_state, classic_color);
    let y = if themed_caption {
        if layout.maximized() {
            layout.caption.y + (layout.caption.height - height) / 2
        } else {
            layout.caption.y + content.top
        }
    } else if layout.style == BorderStyle::ToolWindow {
        // The small caption keeps its measured geometry.
        text_area.y + (text_area.height - height) / 2
    } else {
        // Windows centers the title over the caption plus a fixed 3 px top border, not over
        // the caption alone: Notepad's 4 px frame and a dialog's 3 px frame both put the
        // 13 px cell's ink at the window's row 8. The extra frame row moves the cell up.
        let extra_frame = (layout.caption.y - outer.y - 3).max(0);
        text_area.y + (text_area.height - height + 1) / 2 - extra_frame
    };
    cx.list().push_clip(text_area);
    if themed_caption && cx.theme().is_some_and(|theme| theme.caption_shadow()) {
        let shadow = shadow_color(if look.active {
            s.active_caption
        } else {
            s.inactive_caption
        });
        cx.text(
            Point::new(text_area.x + 1, y + 1),
            caption,
            shadow,
            style,
            None,
        );
    }
    cx.text(Point::new(text_area.x, y), caption, color, style, None);
    cx.list().pop_clip();
}

/// The device-pixel rectangles covering a normal themed window's rounded top corners.
///
/// The XP/Vista caption art leaves the texels outside its top corner radius at alpha 0. On a
/// composited desktop that transparency shows the window behind; on a non-composited X11
/// desktop those pixels show black unless the window has a bounding shape (the equivalent of
/// Win32's `SetWindowRgn`). The cutouts come from the same caption part, 9-slice margins and
/// `scale` that [`paint`] draws, mapped to device pixels. `None` means the frame is square
/// (Classic, minimized/maximized, or art with opaque corners) and any previous shape must be
/// cleared.
#[cfg(any(target_os = "linux", all(test, feature = "theme-xp")))]
pub(crate) fn rounded_shape_rectangles(
    theme: &crate::Theme,
    layout: &FrameLayout,
    scale: i32,
    width: i32,
    height: i32,
) -> Option<Vec<Rect>> {
    if layout.maximized() || width <= 0 || height <= 0 || scale <= 0 {
        return None;
    }
    let part = theme.part("Window", layout.caption_part(), PartState::Active)?;
    let atlas = theme.atlas()?;
    let source = part.rect();
    let margins = part.margins();
    let (left_margin, right_margin) = fitted_margins(
        margins.left,
        margins.right,
        layout.caption.width,
        source.width,
    );
    let (top_margin, _) = fitted_margins(
        margins.top,
        margins.bottom,
        layout.caption.height,
        source.height,
    );
    let corner_rows = top_margin.clamp(0, source.height);
    let mut cutouts: Vec<(i32, i32)> = Vec::new();
    let mut last_cut = 0usize;
    for y in 0..corner_rows {
        let sy = (source.y + y).max(0) as u32;
        if sy >= atlas.height() {
            break;
        }
        let mut left = 0;
        while left < left_margin {
            let x = source.x + left;
            if x < 0 || x as u32 >= atlas.width() || atlas.pixel(x as u32, sy).a != 0 {
                break;
            }
            left += 1;
        }
        let mut right = 0;
        while right < right_margin {
            let x = source.right() - 1 - right;
            if x < 0 || x as u32 >= atlas.width() || atlas.pixel(x as u32, sy).a != 0 {
                break;
            }
            right += 1;
        }
        if left > 0 || right > 0 {
            last_cut = cutouts.len() + 1;
        }
        cutouts.push((left, right));
    }
    if last_cut == 0 {
        return None;
    }
    cutouts.truncate(last_cut);
    let mut rects: Vec<Rect> = Vec::new();
    let mut y = 0i32;
    let push_span = |rects: &mut Vec<Rect>, y: i32, left: i32, right: i32| {
        let width = right - left;
        if width <= 0 {
            return;
        }
        if let Some(last) = rects.last_mut()
            && last.x == left
            && last.width == width
            && last.bottom() == y
        {
            last.height += 1;
        } else {
            rects.push(Rect::new(left, y, width, 1));
        }
    };
    for (left, right) in cutouts {
        for _ in 0..scale {
            if y >= height {
                break;
            }
            let l = left * scale;
            let r = width - right * scale;
            push_span(&mut rects, y, l, r);
            y += 1;
        }
        if y >= height {
            break;
        }
    }
    if y < height {
        push_span(&mut rects, y, 0, width);
        if let Some(last) = rects.last_mut()
            && last.x == 0
            && last.width == width
        {
            last.height = height - last.y;
        }
    }
    Some(rects)
}

/// Shrinks 9-slice margins the way the draw path does when the destination is too small.
#[cfg(any(target_os = "linux", all(test, feature = "theme-xp")))]
fn fitted_margins(near: i32, far: i32, dest: i32, source: i32) -> (i32, i32) {
    let limit = dest.min(source).max(0);
    let far = far.clamp(0, limit);
    let near = near.clamp(0, limit - far);
    (near, far)
}

/// The classic window's 12×12 size grip, `H` highlight and `S` shadow: the same glyph a
/// status bar shows, drawn in the bottom-right corner of a resizable window.
pub(crate) const SIZE_GRIP: [&str; 12] = [
    "...........H",
    "..........HS",
    ".........HSS",
    "........HSS.",
    ".......HSS.H",
    "......HSS.HS",
    ".....HSS.HSS",
    "....HSS.HSS.",
    "...HSS.HSS.H",
    "..HSS.HSS.HS",
    ".HSS.HSS.HSS",
    "HSS.HSS.HSS.",
];

/// Draws [`SIZE_GRIP`] in a scroll bar's size box (`corner`), the way Win32's scroll-bar
/// corner shows the window's resizing box. Only the control that owns the form client's
/// bottom-right corner gets one, and only on a resizable, unmaximized window; a theme with
/// its own 16×16 `Window.SizeGrip` art uses that instead.
pub(crate) fn paint_scroll_corner_grip(cx: &mut PaintCx<'_>, corner: Rect) {
    if !cx.window_resizable
        || cx.rect.right() != cx.window_client.right()
        || cx.rect.bottom() != cx.window_client.bottom()
    {
        return;
    }
    let art = Rect::new(corner.right() - 16, corner.bottom() - 16, 16, 16);
    if cx.nine_slice_named("Window.SizeGrip.Normal", art) {
        return;
    }
    // A theme without the window part can still supply the status bar's 13 px grip.
    let side = cx.metrics().status_grip_box.max(1);
    let art = Rect::new(corner.right() - side, corner.bottom() - side, side, side);
    if cx.nine_slice_named("StatusBar.SizeGrip.Normal", art) {
        return;
    }
    let origin = Point::new(corner.right() - 12, corner.bottom() - 12);
    let s = cx.scheme;
    let list = cx.list();
    for (y, row) in SIZE_GRIP.iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            let color = match c {
                b'H' => s.button_highlight,
                b'S' => s.button_shadow,
                _ => continue,
            };
            let pixel = Rect::new(origin.x + x as i32, origin.y + y as i32, 1, 1);
            list.fill_rect(pixel, color);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_caption_button(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    button: CaptionButton,
    part: &str,
    pressed: bool,
    hot: bool,
    enabled: bool,
    active: bool,
) {
    let state = if !enabled {
        PartState::Disabled
    } else if !active {
        // An inactive window draws the muted plates Luna keeps for its inactive captions;
        // there are no separate hot/pressed inactive captures, so all of them share the
        // measured inactive normal art.
        PartState::Inactive
    } else if pressed {
        PartState::Pressed
    } else if hot {
        PartState::Hot
    } else {
        PartState::Normal
    };
    if cx.nine_slice_part("Window", part, state, rect) {
        return;
    }

    let s = cx.scheme;
    let list = cx.list();
    list.fill_rect(rect, s.button_face);
    paint_button_edge(list, rect, pressed, s);

    // Glyphs, positioned as Marlett draws them in a 16×14 button.
    let (offset, rows): (Point, &[&str]) = match button {
        CaptionButton::Close if rect.width < 14 => (
            Point::new((rect.width - 5).max(0) / 2, (rect.height - 5).max(0) / 2),
            &["#...#", ".#.#.", "..#..", ".#.#.", "#...#"],
        ),
        CaptionButton::Close => (
            Point::new(4, 3),
            &[
                "##....##", ".##..##.", "..####..", "...##...", "..####..", ".##..##.", "##....##",
            ],
        ),
        CaptionButton::Minimize => (Point::new(4, 9), &["######", "######"]),
        CaptionButton::Maximize => (
            Point::new(3, 2),
            &[
                "#########",
                "#########",
                "#.......#",
                "#.......#",
                "#.......#",
                "#.......#",
                "#.......#",
                "#.......#",
                "#########",
            ],
        ),
        CaptionButton::Restore => (
            Point::new(3, 2),
            &[
                "..######", "..######", "..#....#", "######.#", "######.#", "#....###", "#....#..",
                "#....#..", "######..",
            ],
        ),
        CaptionButton::Help => (
            Point::new(3, 2),
            &[
                "...####...",
                "..##..##..",
                "..##..##..",
                ".....##...",
                "....##....",
                "....##....",
                "..........",
                "....##....",
                "....##....",
            ],
        ),
    };
    let shift = if pressed {
        Point::new(1, 1)
    } else {
        Point::default()
    };
    let origin = rect.origin() + offset + shift;
    if enabled {
        list.pattern(origin, rows, s.button_text);
    } else {
        // Embossed, as measured on a Win98 message box.
        list.pattern(origin + Point::new(1, 1), rows, s.button_highlight);
        list.pattern(origin, rows, s.button_shadow);
    }
}

/// The 3D edge of a push button (`DFCS_BUTTONPUSH`): raised, or sunken while pressed.
pub(crate) fn paint_button_edge(list: &mut DrawList, rect: Rect, pressed: bool, s: &Scheme) {
    use crate::theme::classic::ring;
    if pressed {
        ring(list, rect, [s.button_dark_shadow, s.button_highlight]);
        ring(list, rect.inset(1), [s.button_shadow, s.button_light]);
    } else {
        ring(list, rect, [s.button_highlight, s.button_dark_shadow]);
        ring(list, rect.inset(1), [s.button_light, s.button_shadow]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> FrameLayout {
        FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Normal,
            &FrameSizes::classic(&Metrics::default()),
            BorderStyle::Sizeable,
        )
    }

    const MIN: Size = Size::new(120, 27);

    #[test]
    fn client_area_sits_below_caption_inside_border() {
        let layout = layout();
        assert_eq!(layout.caption, Rect::new(4, 4, 292, 18));
        assert_eq!(layout.client, Rect::new(4, 23, 292, 173));
    }

    #[test]
    fn caption_buttons_are_right_aligned_with_a_gap_before_close() {
        let layout = layout();
        let close = layout.button_rect(CaptionButton::Close).unwrap();
        let maximize = layout.button_rect(CaptionButton::Maximize).unwrap();
        let minimize = layout.button_rect(CaptionButton::Minimize).unwrap();
        assert_eq!(close, Rect::new(278, 6, 16, 14));
        assert_eq!(maximize.right(), close.x - 2);
        assert_eq!(minimize.right(), maximize.x);
    }

    #[test]
    fn a_caption_icon_has_its_own_hit_area() {
        let mut layout = layout();
        layout.icon = true;
        // 16×16, 2 px in from the caption's left edge (x 4), centered in its 18 px height.
        assert_eq!(layout.icon_rect(), Some(Rect::new(6, 5, 16, 16)));
        assert_eq!(layout.hit_test(Point::new(10, 10)), Some(Part::Icon));
        // Right of the cell is still the caption.
        assert_eq!(layout.hit_test(Point::new(25, 10)), Some(Part::Caption));
    }

    #[test]
    fn themed_caption_icons_use_the_measured_luna_and_vista_cells() {
        let xp = ThemeMetrics {
            classic_frame: false,
            border_width: 1,
            caption_height: 30,
            caption_button_width: 21,
            caption_button_height: 21,
            caption_button_top: 6,
            caption_button_right: 6,
            ..ThemeMetrics::default()
        };
        let mut layout = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Normal,
            &FrameSizes::themed(&xp),
            BorderStyle::Sizeable,
        );
        layout.icon = true;
        // Luna Blue: the frame is 4 px, so the cell is at x 6; centered in 30 px gives y 7.
        assert_eq!(layout.icon_rect(), Some(Rect::new(6, 7, 16, 16)));

        let vista = ThemeMetrics {
            classic_frame: false,
            border_width: 6,
            caption_height: 28,
            caption_button_width: 28,
            caption_button_height: 15,
            caption_button_top: 10,
            caption_button_right: 10,
            caption_icon_gap: 2,
            ..ThemeMetrics::default()
        };
        let mut layout = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Normal,
            &FrameSizes::themed(&vista),
            BorderStyle::Sizeable,
        );
        layout.icon = true;
        // Vista Basic: the 9 px frame pushes the cell to x 11, centered in 28 px (y 6).
        assert_eq!(layout.icon_rect(), Some(Rect::new(11, 6, 16, 16)));
        assert_eq!(layout.icon_text_gap, 2);

        // A maximized themed window's frame is off-screen, so the cell returns to 2 px in.
        let mut layout = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Maximized,
            &FrameSizes::themed(&xp),
            BorderStyle::Sizeable,
        );
        layout.icon = true;
        assert_eq!(layout.icon_rect(), Some(Rect::new(2, 5, 16, 16)));
    }

    #[test]
    fn resizable_dialog_has_a_thick_border_and_dialog_buttons() {
        let mut layout = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Normal,
            &FrameSizes::classic(&Metrics::default()),
            BorderStyle::ResizableDialog,
        );
        assert!(layout.resizable);
        assert_eq!(layout.border, 4);
        assert_eq!(
            layout.buttons,
            [(CaptionButton::Close, layout.buttons[0].1)]
        );
        layout.add_help_button();
        assert_eq!(
            layout
                .buttons
                .iter()
                .map(|(button, _)| *button)
                .collect::<Vec<_>>(),
            [CaptionButton::Help, CaptionButton::Close]
        );
        assert!(matches!(
            layout.hit_test(Point::new(1, 100)),
            Some(Part::Border(_))
        ));
        assert_eq!(layout.hit_test(Point::new(150, 10)), Some(Part::Caption));
    }

    #[test]
    fn hit_test_finds_parts() {
        let layout = layout();
        assert_eq!(layout.hit_test(Point::new(50, 10)), Some(Part::Caption));
        assert_eq!(layout.hit_test(Point::new(150, 100)), Some(Part::Client));
        assert_eq!(
            layout.hit_test(Point::new(285, 12)),
            Some(Part::Button(CaptionButton::Close))
        );
        assert_eq!(layout.hit_test(Point::new(300, 100)), None);
    }

    #[test]
    fn hit_test_finds_edges_and_corners() {
        let layout = layout();
        assert_eq!(
            layout.hit_test(Point::new(1, 100)),
            Some(Part::Border(Edge::West))
        );
        assert_eq!(
            layout.hit_test(Point::new(150, 199)),
            Some(Part::Border(Edge::South))
        );
        assert_eq!(
            layout.hit_test(Point::new(0, 0)),
            Some(Part::Border(Edge::NorthWest))
        );
        // Along the bottom border but near the right corner: diagonal.
        assert_eq!(
            layout.hit_test(Point::new(290, 198)),
            Some(Part::Border(Edge::SouthEast))
        );
    }

    #[test]
    fn top_corners_resize_inside_the_caption_but_buttons_still_win() {
        let layout = layout();
        // A point well inside the caption's top-left corner is the NW resize zone.
        assert_eq!(
            layout.hit_test(Point::new(10, 10)),
            Some(Part::Border(Edge::NorthWest))
        );
        // The top-right corner too, clear of the caption buttons.
        assert_eq!(
            layout.hit_test(Point::new(292, 2)),
            Some(Part::Border(Edge::NorthEast))
        );
        // The close button's own area still reports the button.
        assert_eq!(
            layout.hit_test(Point::new(285, 12)),
            Some(Part::Button(CaptionButton::Close))
        );
    }

    #[test]
    fn resize_moves_only_the_dragged_edges() {
        let bounds = Rect::new(100, 100, 300, 200);
        assert_eq!(
            resize_rect(bounds, Edge::SouthEast, Point::new(10, 20), MIN),
            Rect::new(100, 100, 310, 220)
        );
        assert_eq!(
            resize_rect(bounds, Edge::NorthWest, Point::new(10, 20), MIN),
            Rect::new(110, 120, 290, 180)
        );
        assert_eq!(
            resize_rect(bounds, Edge::West, Point::new(-5, 50), MIN),
            Rect::new(95, 100, 305, 200)
        );
    }

    #[test]
    fn resize_stops_at_minimum_size_without_moving_the_opposite_edge() {
        let bounds = Rect::new(100, 100, 300, 200);
        let shrunk = resize_rect(bounds, Edge::NorthWest, Point::new(1000, 1000), MIN);
        assert_eq!(shrunk.size(), MIN);
        assert_eq!(
            MIN,
            FrameSizes::classic(&Metrics::default()).min_window_size()
        );
        assert_eq!(
            (shrunk.right(), shrunk.bottom()),
            (bounds.right(), bounds.bottom())
        );
    }

    #[test]
    fn tool_windows_keep_a_sizing_border_with_a_small_caption() {
        let sizes = FrameSizes::classic(&Metrics::default());
        let layout = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Normal,
            &sizes,
            BorderStyle::ToolWindow,
        );
        assert_eq!(layout.border, sizes.resizable_border);
        assert!(
            layout.resizable,
            "a tool window still resizes from its edges"
        );
        assert_eq!(layout.caption.height, 15);
        assert_eq!(layout.client.y, 20, "caption plus the client separator");
        let close = layout.button_rect(CaptionButton::Close).unwrap();
        assert_eq!(close, Rect::new(286, 2, 12, 12));
        assert_eq!(layout.buttons.len(), 1, "no minimize or maximize");
        // No system-menu icon, even when the form supplies one: the title starts at the
        // caption's left inset and the ramp ends at the small close button.
        let mut with_icon = layout.clone();
        with_icon.icon = true;
        assert_eq!(with_icon.icon_rect(), None);
    }

    #[test]
    fn maximized_windows_have_no_border_and_cannot_be_resized() {
        let layout = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Maximized,
            &FrameSizes::classic(&Metrics::default()),
            BorderStyle::Sizeable,
        );
        assert_eq!(layout.border, 0);
        assert_eq!(layout.hit_test(Point::new(0, 100)), Some(Part::Client));
        assert!(layout.button_rect(CaptionButton::Restore).is_some());
    }

    #[cfg(feature = "theme-xp")]
    #[test]
    fn rounded_shape_cuts_the_xp_caption_corner_texels_at_one_and_two_x() {
        let theme = crate::Theme::try_xp().expect("the XP theme");
        let sizes = FrameSizes::themed(theme.metrics());
        let layout = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Normal,
            &sizes,
            BorderStyle::Sizeable,
        );
        // Measured Luna caption transparent runs: 5, 3, 2, 1, 1.
        let rects = rounded_shape_rectangles(&theme, &layout, 1, 300, 200).unwrap();
        assert_eq!(
            &rects[..5],
            &[
                Rect::new(5, 0, 290, 1),
                Rect::new(3, 1, 294, 1),
                Rect::new(2, 2, 296, 1),
                Rect::new(1, 3, 298, 2),
                Rect::new(0, 5, 300, 195),
            ]
        );

        // At 2× every source texel covers a 2×2 device block.
        let rects = rounded_shape_rectangles(&theme, &layout, 2, 600, 400).unwrap();
        assert_eq!(
            &rects[..5],
            &[
                Rect::new(10, 0, 580, 2),
                Rect::new(6, 2, 588, 2),
                Rect::new(4, 4, 592, 2),
                Rect::new(2, 6, 596, 4),
                Rect::new(0, 10, 600, 390),
            ]
        );

        // Classic has no shape, and a maximized XP window has square corners.
        let classic = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Normal,
            &FrameSizes::classic(&Metrics::default()),
            BorderStyle::Sizeable,
        );
        let classic_theme = crate::Theme::classic();
        assert!(rounded_shape_rectangles(&classic_theme, &classic, 1, 300, 200).is_none());
        let maximized = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Maximized,
            &sizes,
            BorderStyle::Sizeable,
        );
        assert!(rounded_shape_rectangles(&theme, &maximized, 1, 300, 200).is_none());
    }
}
