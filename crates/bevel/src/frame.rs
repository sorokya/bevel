//! The window frame (the Win32 "non-client area"): caption, borders and caption buttons.
//!
//! The same layout, hit testing and painting serve native windows (where the frame fills the
//! OS window) and virtual windows (drawn inside a host surface), see DESIGN.md §5.1.
//! Sizes come from the scheme's [`Metrics`].

use crate::{
    geometry::{Point, Rect, Size},
    paint::PaintCx,
    render::DrawList,
    text::TextStyle,
    theme::classic::{Edge as BevelEdge, Metrics, Scheme, draw_edge},
};

/// How far along an edge the diagonal resize zones extend from each corner.
const CORNER: i32 = 16;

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
    pub resizable: bool,
    /// Whether the close button works (a message box without Cancel grays it).
    pub close_enabled: bool,
    pub style: BorderStyle,
}

impl FrameLayout {
    pub fn new(outer: Rect, state: WindowState, metrics: &Metrics, style: BorderStyle) -> Self {
        // Maximized windows have no visible border, as on Win32 where it is pushed off-screen.
        let border = match (state, style) {
            (WindowState::Maximized, _) => 0,
            (_, BorderStyle::Sizeable) => metrics.frame(),
            // SM_CXDLGFRAME: the raised edge and one face-colored line.
            (_, BorderStyle::Dialog) => 3,
        };
        let caption = Rect::new(
            outer.x + border,
            outer.y + border,
            outer.width - 2 * border,
            metrics.caption_height,
        );
        let button = metrics.caption_button();
        let client_top = caption.bottom() + 1;
        let client = Rect::new(
            caption.x,
            client_top,
            caption.width,
            (outer.bottom() - border - client_top).max(0),
        );

        let y = caption.y + 2;
        let close = Rect::new(
            caption.right() - 2 - button.width,
            y,
            button.width,
            button.height,
        );
        let middle = close.translate(Point::new(-2 - button.width, 0));
        let left = middle.translate(Point::new(-button.width, 0));
        let buttons = match (style, state) {
            (BorderStyle::Dialog, _) => vec![(CaptionButton::Close, close)],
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
            resizable: state == WindowState::Normal && style == BorderStyle::Sizeable,
            close_enabled: true,
            style,
        }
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
    pub scheme: &'a Scheme,
}

/// Paints the frame and fills the client area with the button face color.
/// Paints the frame, caption and empty client area, with `caption` as the title.
pub(crate) fn paint(
    cx: &mut PaintCx<'_>,
    layout: &FrameLayout,
    look: &FrameLook<'_>,
    caption: &str,
) {
    let s = look.scheme;
    let list = cx.list();
    let outer = layout.outer;
    if layout.border > 0 {
        let border = if layout.style == BorderStyle::Dialog {
            s.button_face
        } else if look.active {
            s.active_border
        } else {
            s.inactive_border
        };
        list.fill_rect(outer, border);
        draw_edge(list, outer, BevelEdge::Raised, s);
    }

    let (from, to) = if look.active {
        (s.active_caption, s.gradient_active_caption)
    } else {
        (s.inactive_caption, s.gradient_inactive_caption)
    };
    list.fill_gradient_h(layout.caption, from, to);
    // The line under the caption and the client area.
    list.fill_rect(
        Rect::new(
            layout.caption.x,
            layout.caption.bottom(),
            layout.caption.width,
            1 + layout.client.height,
        ),
        s.button_face,
    );

    for (button, rect) in &layout.buttons {
        let enabled = *button != CaptionButton::Close || layout.close_enabled;
        let pressed = enabled && look.pressed == Some(*button);
        paint_caption_button(list, *rect, *button, pressed, enabled, s);
    }

    // Caption text: bold, left-aligned, clipped short of the buttons.
    let style = TextStyle {
        bold: true,
        ..TextStyle::default()
    };
    let height = cx.measure(caption, style).height;
    let text_area = Rect::new(
        layout.caption.x + 2,
        layout.caption.y,
        layout
            .buttons
            .first()
            .map_or(layout.caption.right(), |(_, r)| r.x)
            - 2
            - (layout.caption.x + 2),
        layout.caption.height,
    );
    let color = if look.active {
        s.caption_text
    } else {
        s.inactive_caption_text
    };
    cx.list().push_clip(text_area);
    cx.text(
        Point::new(text_area.x, text_area.y + (text_area.height - height) / 2),
        caption,
        color,
        style,
        None,
    );
    cx.list().pop_clip();
}

fn paint_caption_button(
    list: &mut DrawList,
    rect: Rect,
    button: CaptionButton,
    pressed: bool,
    enabled: bool,
    s: &Scheme,
) {
    list.fill_rect(rect, s.button_face);
    paint_button_edge(list, rect, pressed, s);

    // Glyphs, positioned as Marlett draws them in a 16×14 button.
    let (offset, rows): (Point, &[&str]) = match button {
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
            &Metrics::default(),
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
        assert_eq!(MIN, Metrics::default().min_window_size());
        assert_eq!(
            (shrunk.right(), shrunk.bottom()),
            (bounds.right(), bounds.bottom())
        );
    }

    #[test]
    fn maximized_windows_have_no_border_and_cannot_be_resized() {
        let layout = FrameLayout::new(
            Rect::new(0, 0, 300, 200),
            WindowState::Maximized,
            &Metrics::default(),
            BorderStyle::Sizeable,
        );
        assert_eq!(layout.border, 0);
        assert_eq!(layout.hit_test(Point::new(0, 100)), Some(Part::Client));
        assert!(layout.button_rect(CaptionButton::Restore).is_some());
    }
}
