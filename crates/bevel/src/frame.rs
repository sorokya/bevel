//! The window frame (the Win32 "non-client area"): caption, borders and caption buttons.
//!
//! The same layout, hit testing and painting serve native windows (where the frame fills the
//! OS window) and virtual windows (drawn inside a host surface), see DESIGN.md §5.1.
//! Metrics are the Windows 98/2000 defaults at 96 DPI.

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    paint::PaintCx,
    render::DrawList,
    text::TextStyle,
    theme::classic::Scheme,
};

/// `SM_CXFRAME`: border width of a resizable window.
pub(crate) const BORDER: i32 = 4;
/// Height of the caption bar, excluding the 1 px line below it (`SM_CYCAPTION` - 1).
pub(crate) const CAPTION: i32 = 18;
/// Caption button size inside the caption bar.
const BUTTON: Size = Size::new(16, 14);
/// How far along an edge the diagonal resize zones extend from each corner.
const CORNER: i32 = 16;
/// Size of a minimized virtual window.
pub(crate) const MINIMIZED: Size = Size::new(160, 2 * BORDER + CAPTION);
/// Smallest outer size a window can be resized to.
pub(crate) const MIN_SIZE: Size = Size::new(120, 2 * BORDER + CAPTION + 1);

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
    Caption,
    Border(Edge),
    Button(CaptionButton),
}

/// The computed frame geometry of one window.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FrameLayout {
    pub outer: Rect,
    pub border: i32,
    pub caption: Rect,
    pub client: Rect,
    pub buttons: [(CaptionButton, Rect); 3],
    pub resizable: bool,
}

impl FrameLayout {
    pub fn new(outer: Rect, state: WindowState) -> Self {
        // Maximized windows have no visible border, as on Win32 where it is pushed off-screen.
        let border = if state == WindowState::Maximized {
            0
        } else {
            BORDER
        };
        let caption = Rect::new(
            outer.x + border,
            outer.y + border,
            outer.width - 2 * border,
            CAPTION,
        );
        let client_top = caption.bottom() + 1;
        let client = Rect::new(
            caption.x,
            client_top,
            caption.width,
            (outer.bottom() - border - client_top).max(0),
        );

        let y = caption.y + 2;
        let close = Rect::new(
            caption.right() - 2 - BUTTON.width,
            y,
            BUTTON.width,
            BUTTON.height,
        );
        let middle = close.translate(Point::new(-2 - BUTTON.width, 0));
        let left = middle.translate(Point::new(-BUTTON.width, 0));
        let buttons = match state {
            WindowState::Normal => [
                (CaptionButton::Minimize, left),
                (CaptionButton::Maximize, middle),
                (CaptionButton::Close, close),
            ],
            WindowState::Maximized => [
                (CaptionButton::Minimize, left),
                (CaptionButton::Restore, middle),
                (CaptionButton::Close, close),
            ],
            WindowState::Minimized => [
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
            buttons,
            resizable: state == WindowState::Normal,
        }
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

/// Returns `bounds` resized by dragging `edge` by `delta`, never smaller than [`MIN_SIZE`].
pub(crate) fn resize_rect(bounds: Rect, edge: Edge, delta: Point) -> Rect {
    let (mut left, mut top) = (bounds.x, bounds.y);
    let (mut right, mut bottom) = (bounds.right(), bounds.bottom());
    if edge.moves_left() {
        left = (left + delta.x).min(right - MIN_SIZE.width);
    }
    if edge.moves_right() {
        right = (right + delta.x).max(left + MIN_SIZE.width);
    }
    if edge.moves_top() {
        top = (top + delta.y).min(bottom - MIN_SIZE.height);
    }
    if edge.moves_bottom() {
        bottom = (bottom + delta.y).max(top + MIN_SIZE.height);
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
        let border = if look.active {
            s.active_border
        } else {
            s.inactive_border
        };
        list.fill_rect(outer, border);
        // EDGE_RAISED around the window.
        draw_edge(
            list,
            outer,
            [s.button_light, s.button_dark_shadow],
            [s.button_highlight, s.button_shadow],
        );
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
        paint_caption_button(list, *rect, *button, look.pressed == Some(*button), s);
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
        layout.buttons[0].1.x - 2 - (layout.caption.x + 2),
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

/// Draws a two-pixel 3D edge like Win32 `DrawEdge`: `outer` and `inner` are
/// `[top-left color, bottom-right color]`. The bottom-right lines own the corners they share.
pub(crate) fn draw_edge(list: &mut DrawList, rect: Rect, outer: [Color; 2], inner: [Color; 2]) {
    for (rect, [top_left, bottom_right]) in [(rect, outer), (rect.inset(1), inner)] {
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
}

fn paint_caption_button(
    list: &mut DrawList,
    rect: Rect,
    button: CaptionButton,
    pressed: bool,
    s: &Scheme,
) {
    list.fill_rect(rect, s.button_face);
    if pressed {
        draw_edge(
            list,
            rect,
            [s.button_dark_shadow, s.button_highlight],
            [s.button_shadow, s.button_light],
        );
    } else {
        draw_edge(
            list,
            rect,
            [s.button_highlight, s.button_dark_shadow],
            [s.button_light, s.button_shadow],
        );
    }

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
    list.pattern(rect.origin() + offset + shift, rows, s.button_text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> FrameLayout {
        FrameLayout::new(Rect::new(0, 0, 300, 200), WindowState::Normal)
    }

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
            resize_rect(bounds, Edge::SouthEast, Point::new(10, 20)),
            Rect::new(100, 100, 310, 220)
        );
        assert_eq!(
            resize_rect(bounds, Edge::NorthWest, Point::new(10, 20)),
            Rect::new(110, 120, 290, 180)
        );
        assert_eq!(
            resize_rect(bounds, Edge::West, Point::new(-5, 50)),
            Rect::new(95, 100, 305, 200)
        );
    }

    #[test]
    fn resize_stops_at_minimum_size_without_moving_the_opposite_edge() {
        let bounds = Rect::new(100, 100, 300, 200);
        let shrunk = resize_rect(bounds, Edge::NorthWest, Point::new(1000, 1000));
        assert_eq!(shrunk.size(), MIN_SIZE);
        assert_eq!(
            (shrunk.right(), shrunk.bottom()),
            (bounds.right(), bounds.bottom())
        );
    }

    #[test]
    fn maximized_windows_have_no_border_and_cannot_be_resized() {
        let layout = FrameLayout::new(Rect::new(0, 0, 300, 200), WindowState::Maximized);
        assert_eq!(layout.border, 0);
        assert_eq!(layout.hit_test(Point::new(0, 100)), Some(Part::Client));
        assert!(layout.button_rect(CaptionButton::Restore).is_some());
    }
}
