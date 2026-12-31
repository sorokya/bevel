//! Column headers (comctl32's `SysHeader32`, VCL's `THeaderControl`), also the top of a
//! report-style [`ListView`](crate::ListView).
//!
//! Measured on Windows 2000 (Recycle Bin, Task Manager): 17 px tall for the 13 px font,
//! items raised like push buttons and abutting, text 6 px in (ending 7 px before the right
//! edge when right-aligned). Space after the last column stays plain button face rather than
//! a phantom empty header item, so a short column set has no stub header to mistake for a
//! column.
//! Windows 98 and 2000 have no sort arrows (comctl32 6 added them), so bevel draws none.

use crate::{
    geometry::{Point, Rect, Size},
    paint::PaintCx,
    text::{Font, TextStyle, ellipsize},
    theme::ThemeMetrics,
    widget::{
        Accessible, Base, Cursor, EventCx, PointerEvent, PointerKind, Role, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::Alignment,
};

/// How far either side of a divider the pointer resizes the column (Wine's `DIVIDER_WIDTH`).
const DIVIDER: i32 = 5;

/// A column of a [`Header`] or [`ListView`](crate::ListView) (VCL's `TListColumn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub(crate) caption: String,
    pub(crate) width: i32,
    pub(crate) alignment: Alignment,
}

impl Column {
    /// A 50 px column (VCL's default width).
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            width: 50,
            alignment: Alignment::Left,
        }
    }

    /// Sets the column's width.
    pub fn with_width(mut self, width: i32) -> Self {
        self.width = width.max(0);
        self
    }

    /// Sets the text alignment inside the column.
    pub fn with_alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// The column's caption.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// The column's width.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// The column's text alignment.
    pub fn alignment(&self) -> Alignment {
        self.alignment
    }
}

/// What the user did to a header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeaderAction {
    Click(usize),
    /// A column's width changed (while dragging its divider).
    Resize(usize),
    /// A divider drag finished; the column now has its final width.
    ResizeEnd(usize),
    /// A divider was double-clicked: let the column go back to autosize.
    AutoSize(usize),
}

/// Columns, their look and the mouse: everything of a header but where it sits.
#[derive(Debug, Default)]
pub(crate) struct HeaderCore {
    pub columns: Vec<Column>,
    /// How far the columns are scrolled left (a list view's horizontal scroll).
    pub offset: i32,
    /// The column held down, and whether the pointer is still on it.
    pressed: Option<(usize, bool)>,
    /// The column being resized: (index, pointer x at the start, width at the start).
    resizing: Option<(usize, i32, i32)>,
    /// The column under the pointer, for the XP hot look.
    pub(crate) hovered: Option<usize>,
    /// The sorted column and whether it is ascending, for the XP sort arrows.
    pub(crate) sort: Option<(usize, bool)>,
}

impl HeaderCore {
    #[cfg(test)]
    pub fn new(columns: Vec<Column>) -> Self {
        Self {
            columns,
            ..Self::default()
        }
    }

    /// The header's height: its text line plus 2 px above and below, and never
    /// less than the theme's header height.
    pub fn height(font: Option<&Font>, metrics: &ThemeMetrics) -> i32 {
        let text_height = match crate::text::measure(font, "Ag", TextStyle::default()).height {
            0 => 13,
            height => height,
        };
        metrics.header_height.max(text_height + 4)
    }

    /// The total width of the columns.
    pub fn width(&self) -> i32 {
        self.columns.iter().map(|c| c.width).sum()
    }

    /// Each column's left and right edges, after scrolling.
    pub fn edges(&self) -> Vec<(i32, i32)> {
        let mut x = -self.offset;
        self.columns
            .iter()
            .map(|c| {
                let edges = (x, x + c.width);
                x += c.width;
                edges
            })
            .collect()
    }

    /// The column whose divider is at `x`: the last one, so a zero-width column can be
    /// widened again.
    fn divider_at(&self, x: i32) -> Option<usize> {
        self.edges()
            .iter()
            .enumerate()
            .rev()
            .find(|(_, (_, right))| (x - right).abs() < DIVIDER)
            .map(|(i, _)| i)
    }

    fn column_at(&self, x: i32) -> Option<usize> {
        self.edges()
            .iter()
            .position(|(left, right)| x >= *left && x < *right)
    }

    pub fn cursor(&self, point: Point) -> Cursor {
        if self.resizing.is_some() || self.divider_at(point.x).is_some() {
            Cursor::ResizeHorizontal
        } else {
            Cursor::Arrow
        }
    }

    /// Pointer input; `point` is relative to the header's top-left corner and `height` is
    /// its height.
    pub fn pointer(&mut self, event: PointerEvent, height: i32) -> Option<HeaderAction> {
        let p = event.position;
        match event.kind {
            PointerKind::Down => {
                if p.y < 0 || p.y >= height {
                    return None;
                }
                if let Some(index) = self.divider_at(p.x) {
                    if event.clicks >= 2 {
                        self.resizing = None;
                        self.pressed = None;
                        return Some(HeaderAction::AutoSize(index));
                    }
                    self.resizing = Some((index, p.x, self.columns[index].width));
                } else if let Some(index) = self.column_at(p.x) {
                    self.pressed = Some((index, true));
                }
                None
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                if self.pressed.is_none() && self.resizing.is_none() {
                    self.hovered = if p.y >= 0 && p.y < height {
                        self.column_at(p.x)
                    } else {
                        None
                    };
                }
                if let Some((index, start, width)) = self.resizing {
                    let new = (width + p.x - start).max(0);
                    if new != self.columns[index].width {
                        self.columns[index].width = new;
                        return Some(HeaderAction::Resize(index));
                    }
                } else if let Some((index, _)) = self.pressed {
                    let (left, right) = self.edges()[index];
                    let inside = p.x >= left && p.x < right && p.y >= 0 && p.y < height;
                    self.pressed = Some((index, inside));
                }
                None
            }
            PointerKind::Up => {
                if let Some((index, _, start)) = self.resizing.take() {
                    return (self.columns[index].width != start)
                        .then_some(HeaderAction::ResizeEnd(index));
                }
                match self.pressed.take() {
                    Some((index, true)) => Some(HeaderAction::Click(index)),
                    _ => None,
                }
            }
        }
    }

    /// Whether a button is held on the header (the look changes as it moves).
    pub fn is_tracking(&self) -> bool {
        self.pressed.is_some() || self.resizing.is_some()
    }

    /// Paints the header into `rect` (host coordinates).
    pub fn paint(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        cx.list().push_clip(rect);
        cx.list().fill_rect(rect, s.button_face);
        let style = cx.ui_style();
        for (i, (column, (left, right))) in self.columns.iter().zip(self.edges()).enumerate() {
            let item = Rect::new(rect.x + left, rect.y, right - left, rect.height);
            if item.width <= 0 || item.right() < rect.x || item.x >= rect.right() {
                continue;
            }
            let pushed = self.pressed == Some((i, true));
            let sorted = self.sort.is_some_and(|(c, _)| c == i);
            let state = if pushed {
                "Header.Item.Pressed"
            } else if self.hovered == Some(i) {
                "Header.Item.Hot"
            } else if sorted && cx.part_named("Header.Item.Sorted").is_some() {
                "Header.Item.Sorted"
            } else {
                "Header.Item.Normal"
            };
            if !cx.nine_slice_named(state, item) {
                if pushed {
                    cx.frame_rect(item, s.button_shadow);
                } else {
                    crate::frame::paint_button_edge(cx.list(), item, false, s);
                }
            }
            let shift = i32::from(pushed);
            let room = item.width - metrics.header_text_left - metrics.header_text_right;
            let text = ellipsize(cx.text.font, &column.caption, room.max(0), style);
            let width = cx.measure(&text, style).width;
            let top_center = metrics.header_sort_arrow_top_center;
            let arrow_room = if !top_center && self.sort.is_some_and(|(c, _)| c == i) {
                11
            } else {
                0
            };
            let usable =
                (item.width - metrics.header_text_left - metrics.header_text_right - arrow_room)
                    .max(0);
            let x = match column.alignment {
                Alignment::Left => item.x + metrics.header_text_left,
                Alignment::Center => item.x + metrics.header_text_left + (usable - width) / 2,
                Alignment::Right => item.right() - metrics.header_text_right - arrow_room - width,
            };
            cx.list().push_clip(item.inset(2));
            let color = cx.text_color_named(state, s.button_text);
            let y = if state == "Header.Item.Normal" && cx.part_named(state).is_none() {
                item.y + 2
            } else {
                item.y + (item.height - cx.measure("Wg", style).height) / 2
            };
            cx.text(Point::new(x + shift, y + shift), &text, color, style, None);
            cx.list().pop_clip();
            if let Some((sorted, ascending)) = self.sort
                && sorted == i
            {
                let name = if ascending {
                    "Header.SortArrow.Up"
                } else {
                    "Header.SortArrow.Down"
                };
                let arrow = if metrics.header_sort_arrow_top_center {
                    Rect::new(item.x + (item.width - 7) / 2, item.y + 1, 7, 4)
                } else {
                    Rect::new(
                        item.right() - metrics.header_text_right - 7,
                        item.y + (item.height - 4) / 2,
                        7,
                        4,
                    )
                };
                cx.nine_slice_named(name, arrow);
            }
        }
        // The rest of the row keeps the plain face filled above: no empty header stub.
        cx.list().pop_clip();
    }
}

/// A row of column headers on its own (VCL's `THeaderControl`): click a column to sort by
/// it, drag a divider to resize it.
pub struct Header<M> {
    base: Base,
    core: HeaderCore,
    on_click: Option<Box<dyn Fn(usize) -> M>>,
    on_resize: Option<Box<dyn Fn(usize, i32) -> M>>,
}

impl<M> std::fmt::Debug for Header<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Header")
            .field("base", &self.base)
            .field("columns", &self.core.columns)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> Header<M> {
    /// A header with no columns, 17 px tall and aligned to the top.
    pub fn new() -> Self {
        let mut base = Base::with_size(150, 17);
        base.align = crate::widget::Align::Top;
        base.auto_size = true;
        Self {
            base,
            core: HeaderCore::default(),
            on_click: None,
            on_resize: None,
        }
    }

    common_widget_methods!();

    /// Adds a column.
    pub fn column(mut self, column: Column) -> Self {
        self.core.columns.push(column);
        self
    }

    /// Sends `message(column)` when a column is clicked.
    #[doc(alias = "OnClick")]
    pub fn on_click(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_click = Some(Box::new(message));
        self
    }

    /// Sends `message(column, width)` as a divider is dragged.
    pub fn on_resize(mut self, message: impl Fn(usize, i32) -> M + 'static) -> Self {
        self.on_resize = Some(Box::new(message));
        self
    }

    /// The header's columns.
    pub fn columns(&self) -> &[Column] {
        &self.core.columns
    }

    /// Sets a column's width without sending a message.
    pub fn set_column_width(&mut self, column: usize, width: i32) {
        if let Some(c) = self.core.columns.get_mut(column) {
            c.width = width.max(0);
        }
    }

    /// Sets a column's caption.
    pub fn set_caption(&mut self, column: usize, caption: impl Into<String>) {
        if let Some(c) = self.core.columns.get_mut(column) {
            c.caption = caption.into();
        }
    }

    /// Shows the XP sort arrow on `column`, pointing up when `ascending` (or hides it with
    /// `None`).
    pub fn sort_indicator(mut self, sort: Option<(usize, bool)>) -> Self {
        self.core.sort = sort;
        self
    }

    /// Changes the sort arrow without rebuilding the header.
    pub fn set_sort_indicator(&mut self, sort: Option<(usize, bool)>) {
        self.core.sort = sort;
    }
}

impl<M: 'static> Default for Header<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for Header<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Header,
            name: String::new(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn preferred_size(&self, font: Option<&Font>, _style: TextStyle) -> Option<Size> {
        Some(Size::new(
            self.base.bounds.width,
            HeaderCore::height(font, &ThemeMetrics::default()),
        ))
    }

    fn preferred_size_themed(
        &self,
        font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Size> {
        Some(Size::new(
            self.base.bounds.width,
            HeaderCore::height(font, metrics),
        ))
    }

    fn cursor(&self, point: Point) -> Cursor {
        self.core.cursor(point)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        self.core.paint(cx, rect);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let tracking = self.core.is_tracking();
        let hovered = self.core.hovered;
        let action = self.core.pointer(event, self.base.size().height);
        if tracking || self.core.is_tracking() || hovered != self.core.hovered {
            cx.request_redraw();
        }
        match action {
            Some(HeaderAction::Click(column)) => {
                if let Some(message) = &self.on_click {
                    cx.emit(message(column));
                }
            }
            Some(HeaderAction::Resize(column)) => {
                if let Some(message) = &self.on_resize {
                    cx.emit(message(column, self.core.columns[column].width));
                }
            }
            Some(HeaderAction::ResizeEnd(_) | HeaderAction::AutoSize(_)) | None => {}
        }
    }
}

impl<M: 'static> Widget<M> for Header<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: PointerKind, x: i32) -> PointerEvent {
        PointerEvent {
            kind,
            position: Point::new(x, 8),
            inside: true,
            clicks: 1,
            shift: false,
            ctrl: false,
            alt: false,
            logo: false,
            button: crate::input::MouseButton::Left,
        }
    }

    #[test]
    fn click_and_resize() {
        let mut h = HeaderCore::new(vec![
            Column::new("Name").with_width(100),
            Column::new("Size"),
        ]);
        assert_eq!(h.pointer(event(PointerKind::Down, 50), 17), None);
        assert_eq!(
            h.pointer(event(PointerKind::Up, 60), 17),
            Some(HeaderAction::Click(0))
        );
        // Within 5 px of the divider, a drag resizes.
        h.pointer(event(PointerKind::Down, 97), 17);
        assert_eq!(
            h.pointer(event(PointerKind::Move, 127), 17),
            Some(HeaderAction::Resize(0))
        );
        assert_eq!(
            h.pointer(event(PointerKind::Up, 127), 17),
            Some(HeaderAction::ResizeEnd(0))
        );
        assert_eq!(h.columns[0].width, 130);
        let mut double = event(PointerKind::Down, 130);
        double.clicks = 2;
        assert_eq!(h.pointer(double, 17), Some(HeaderAction::AutoSize(0)));
        // Dragged off its column, a press doesn't click.
        h.pointer(event(PointerKind::Down, 150), 17);
        h.pointer(event(PointerKind::Move, 20), 17);
        assert_eq!(h.pointer(event(PointerKind::Up, 20), 17), None);
        // Scrolled, the edges move with the content.
        h.offset = 30;
        assert_eq!(h.edges()[0], (-30, 100));
    }
}
