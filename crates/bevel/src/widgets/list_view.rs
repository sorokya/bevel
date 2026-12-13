//! List views in report mode (comctl32's `SysListView32` with `LVS_REPORT`, VCL's
//! `TListView` with `ViewStyle = vsReport`).
//!
//! Measured on Windows 2000 Task Manager: 17 px rows with 16×16 images (14 without), the
//! image 2 px in, the label right after it with the text 2 px further, the selection over
//! the label only (or the whole row with `row_select`), the selected image blended with the
//! highlight color, and subitems 6 px into their column.

use std::borrow::Cow;

use crate::{
    color::Color,
    geometry::{Point, Rect},
    image::ImageList,
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::{Orientation, Scroll},
    text::{Font, TextStyle, ellipsize},
    theme::{Edge, ThemeMetrics},
    widget::{
        Accessible, Base, Cursor, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::{
        Alignment,
        header::{Column, HeaderAction, HeaderCore},
        list::{Changed, ListCore, Rows, row_height},
    },
};

const BORDER: i32 = 2;
/// The first column's image starts this far in.
const IMAGE_X: i32 = 2;
/// Text inside the label rectangle.
const LABEL_TEXT: i32 = 2;
/// Subitem text inside its column.
const CELL_LEFT: i32 = 6;
const CELL_RIGHT: i32 = 6;
/// Pixels an arrow click or Left/Right scrolls sideways.
const H_LINE: i32 = 8;

/// One row of a [`ListView`] (VCL's `TListItem`): a caption with an image in the first
/// column, and text for the other columns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListItem {
    pub(crate) caption: String,
    pub(crate) image: Option<usize>,
    pub(crate) subitems: Vec<String>,
}

impl ListItem {
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            ..Self::default()
        }
    }

    /// The index of its image in the list view's image list.
    pub fn image(mut self, index: usize) -> Self {
        self.image = Some(index);
        self
    }

    /// Adds the text of the next column.
    pub fn subitem(mut self, text: impl Into<String>) -> Self {
        self.subitems.push(text.into());
        self
    }

    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// The text of column `column` (0 is the caption).
    pub fn text(&self, column: usize) -> &str {
        match column {
            0 => &self.caption,
            n => self.subitems.get(n - 1).map_or("", String::as_str),
        }
    }
}

enum Items {
    Owned(Vec<ListItem>),
    Virtual {
        count: usize,
        item: Box<dyn Fn(usize) -> ListItem>,
    },
}

impl Items {
    fn len(&self) -> usize {
        match self {
            Items::Owned(items) => items.len(),
            Items::Virtual { count, .. } => *count,
        }
    }

    fn get(&self, row: usize) -> Cow<'_, ListItem> {
        match self {
            Items::Owned(items) => items
                .get(row)
                .map_or_else(|| Cow::Owned(ListItem::default()), Cow::Borrowed),
            Items::Virtual { count, item } if row < *count => Cow::Owned(item(row)),
            Items::Virtual { .. } => Cow::Owned(ListItem::default()),
        }
    }
}

/// Where the parts of a list view are, in widget coordinates.
struct Layout {
    header: Rect,
    rows: Rect,
    vbar: Option<Rect>,
    hbar: Option<Rect>,
    corner: Option<Rect>,
}

/// Rows with columns of text and an image (VCL's `TListView` in report style). Give it rows
/// with [`items`](Self::items), or let the app produce them on demand with
/// [`virtual_rows`](Self::virtual_rows).
pub struct ListView<M> {
    base: Base,
    header: HeaderCore,
    items: Items,
    /// Selection, caret and vertical scrolling (by rows).
    core: ListCore,
    /// Sideways scrolling, in pixels.
    hscroll: Scroll,
    images: Option<ImageList>,
    row_select: bool,
    hide_selection: bool,
    show_header: bool,
    focused: bool,
    /// The header has the mouse (a press or a divider drag started there).
    header_mouse: bool,
    on_change: Option<Box<dyn Fn(Option<usize>) -> M>>,
    on_activate: Option<Box<dyn Fn(usize) -> M>>,
    on_column_click: Option<Box<dyn Fn(usize) -> M>>,
}

impl<M> std::fmt::Debug for ListView<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListView")
            .field("base", &self.base)
            .field("columns", &self.header.columns)
            .field("rows", &self.items.len())
            .field("selected", &self.core.selected)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ListView<M> {
    /// An empty 250×150 list view (VCL's default size).
    pub fn new() -> Self {
        Self {
            base: Base::with_size(250, 150),
            header: HeaderCore::default(),
            items: Items::Owned(Vec::new()),
            core: ListCore::new(Rows::Count(0)),
            hscroll: Scroll::new(Orientation::Horizontal),
            images: None,
            row_select: false,
            hide_selection: true,
            show_header: true,
            focused: false,
            header_mouse: false,
            on_change: None,
            on_activate: None,
            on_column_click: None,
        }
    }

    common_widget_methods!();

    pub fn column(mut self, column: Column) -> Self {
        self.header.columns.push(column);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = ListItem>) -> Self {
        self.set_items(items);
        self
    }

    /// Rows the app produces on demand: `item(row)` is called only for rows being shown
    /// or searched, so the list can have millions.
    pub fn virtual_rows(
        mut self,
        count: usize,
        item: impl Fn(usize) -> ListItem + 'static,
    ) -> Self {
        self.items = Items::Virtual {
            count,
            item: Box::new(item),
        };
        self.core.rows = Rows::Count(count);
        self.core.clamp();
        self
    }

    /// The small images the rows show (VCL's `SmallImages`).
    pub fn images(mut self, images: ImageList) -> Self {
        self.images = Some(images);
        self
    }

    /// Selects whole rows instead of the first column's label (VCL's `RowSelect`).
    pub fn row_select(mut self, row_select: bool) -> Self {
        self.row_select = row_select;
        self
    }

    /// Hides the selection while the list view doesn't have the focus (VCL's
    /// `HideSelection`, on by default). Off, it shows in the face color.
    pub fn hide_selection(mut self, hide: bool) -> Self {
        self.hide_selection = hide;
        self
    }

    pub fn show_header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    /// Shows or hides the column headers (List view versus Details view).
    pub fn set_show_header(&mut self, show: bool) {
        self.show_header = show;
    }

    pub fn multi_select(mut self, multi: bool) -> Self {
        self.core.multi = multi;
        self
    }

    /// Sends `message(row)` when the selection changes (the first selected row).
    pub fn on_change(mut self, message: impl Fn(Option<usize>) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message(row)` when a row is double-clicked or Enter is pressed on it
    /// (`LVN_ITEMACTIVATE`).
    pub fn on_activate(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_activate = Some(Box::new(message));
        self
    }

    /// Sends `message(column)` when a column header is clicked (VCL's `OnColumnClick`).
    pub fn on_column_click(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_column_click = Some(Box::new(message));
        self
    }

    /// Replaces the rows, keeping the selection where it still fits.
    pub fn set_items(&mut self, items: impl IntoIterator<Item = ListItem>) {
        let items: Vec<ListItem> = items.into_iter().collect();
        self.core.rows = Rows::Count(items.len());
        self.items = Items::Owned(items);
        self.core.clamp();
    }

    /// Switches to rows produced on demand (see [`ListView::virtual_rows`]), keeping the
    /// selection where it still fits.
    pub fn set_virtual_rows(&mut self, count: usize, item: impl Fn(usize) -> ListItem + 'static) {
        self.items = Items::Virtual {
            count,
            item: Box::new(item),
        };
        self.core.rows = Rows::Count(count);
        self.core.clamp();
    }

    /// Changes the number of virtual rows (after the app's data changed).
    pub fn set_count(&mut self, count: usize) {
        if let Items::Virtual { count: c, .. } = &mut self.items {
            *c = count;
            self.core.rows = Rows::Count(count);
            self.core.clamp();
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.len() == 0
    }

    pub fn item(&self, row: usize) -> ListItem {
        self.items.get(row).into_owned()
    }

    pub fn columns(&self) -> &[Column] {
        &self.header.columns
    }

    pub fn set_column_width(&mut self, column: usize, width: i32) {
        if let Some(c) = self.header.columns.get_mut(column) {
            c.width = width.max(0);
        }
    }

    pub fn set_column_caption(&mut self, column: usize, caption: impl Into<String>) {
        if let Some(c) = self.header.columns.get_mut(column) {
            c.caption = caption.into();
        }
    }

    pub fn selection(&self) -> Option<usize> {
        self.core.selection()
    }

    pub fn selected_rows(&self) -> Vec<usize> {
        self.core.selected.iter().copied().collect()
    }

    /// Adds `row` to the selection or takes it out (a multi-select list), without sending
    /// a message.
    pub fn set_row_selected(&mut self, row: usize, selected: bool) {
        if row >= self.len() {
            return;
        }
        if selected {
            if !self.core.multi {
                self.core.selected.clear();
            }
            self.core.selected.insert(row);
            self.core.caret.get_or_insert(row);
        } else {
            self.core.selected.remove(&row);
        }
    }

    /// Whether the selection covers the whole row (see [`ListView::row_select`]).
    pub fn set_row_select(&mut self, row_select: bool) {
        self.row_select = row_select;
    }

    pub fn is_row_select(&self) -> bool {
        self.row_select
    }

    /// Selects `row` alone (or nothing) and scrolls to it, without sending a message.
    pub fn select(&mut self, row: Option<usize>) {
        let row = row.filter(|r| *r < self.len());
        self.core.select(row);
        if let Some(row) = row {
            self.core.ensure_visible(row);
        }
    }

    pub fn top_row(&self) -> usize {
        self.core.top()
    }

    fn row_height(&self, font: Option<&Font>) -> i32 {
        let image = self
            .images
            .as_ref()
            .map_or(0, |list| list.image_size().height);
        (row_height(font) + 1).max(image + 1)
    }

    fn layout(&self, font: Option<&Font>, metrics: &ThemeMetrics) -> Layout {
        let size = self.base.size();
        let bar = metrics.scrollbar_size;
        let inner = Rect::from_origin_size(Point::default(), size).inset(BORDER);
        let header_h = if self.show_header {
            HeaderCore::height(font, metrics)
        } else {
            0
        };
        let row = self.row_height(font);
        let content = i64::try_from(self.items.len()).unwrap_or(i64::MAX) * i64::from(row);
        let width = self.header.width();
        let (mut vbar, mut hbar) = (false, false);
        // Each bar takes room from the other direction: settle in two passes.
        for _ in 0..2 {
            let w = inner.width - if vbar { bar } else { 0 };
            let h = inner.height - header_h - if hbar { bar } else { 0 };
            hbar = width > w;
            vbar = content > i64::from(h);
        }
        let client_w = inner.width - if vbar { bar } else { 0 };
        let client_h = inner.height - if hbar { bar } else { 0 };
        Layout {
            header: Rect::new(inner.x, inner.y, client_w, header_h),
            rows: Rect::new(inner.x, inner.y + header_h, client_w, client_h - header_h),
            vbar: vbar.then(|| Rect::new(inner.x + client_w, inner.y, bar, client_h)),
            hbar: hbar.then(|| Rect::new(inner.x, inner.y + client_h, client_w, bar)),
            corner: (vbar && hbar)
                .then(|| Rect::new(inner.x + client_w, inner.y + client_h, bar, bar)),
        }
    }

    /// Updates both scroll ranges for the current size.
    fn sync(&mut self, font: Option<&Font>, metrics: &ThemeMetrics) -> Layout {
        let layout = self.layout(font, metrics);
        let row = self.row_height(font);
        self.core.fit(layout.rows.height, row);
        self.hscroll
            .set_range(self.header.width(), layout.rows.width);
        self.hscroll.line = H_LINE;
        self.header.offset = self.hscroll.pos();
        layout
    }

    fn report(&self, changed: Changed, cx: &mut EventCx<'_, M>) {
        if changed.selection
            && let Some(message) = &self.on_change
        {
            cx.emit(message(self.core.selection()));
        }
        if changed.selection || changed.redraw {
            cx.request_redraw();
        }
    }

    /// The first column's image and label rectangles for a row at `y`, relative to the
    /// rows' area's left edge (before sideways scrolling).
    fn label_rect(
        &self,
        item: &ListItem,
        y: i32,
        row: i32,
        font: Option<&Font>,
    ) -> (Option<Rect>, Rect) {
        let first = self.header.columns.first().map_or(0, |c| c.width);
        let image = self.images.as_ref().map(|list| {
            let size = list.image_size();
            Rect::new(
                IMAGE_X,
                y + (row - size.height) / 2,
                size.width,
                size.height,
            )
        });
        let left = image.map_or(IMAGE_X, |r| r.right());
        let text = crate::text::measure(font, &item.caption, TextStyle::default()).width;
        let width = (text + 2 * LABEL_TEXT + 1).min(first - left).max(0);
        (image, Rect::new(left, y, width, row))
    }

    fn paint_rows(&self, cx: &mut PaintCx<'_>, area: Rect, row: i32) {
        let s = cx.scheme;
        let font = cx.text.font;
        let style = cx.ui_style();
        let show = self.focused || !self.hide_selection;
        let (sel_back, sel_text) = if self.focused {
            (s.highlight, s.highlight_text)
        } else {
            (s.button_face, s.button_text)
        };
        let sel_text = cx.text_color_named("ListView.Item.Selected", sel_text);
        let text_color = if self.base.enabled {
            s.window_text
        } else {
            s.gray_text
        };
        let edges = self.header.edges();
        let total = self.header.width();
        let mut scroll = self.core.scroll;
        scroll.set_range(
            i32::try_from(self.items.len()).unwrap_or(i32::MAX),
            ListCore::page(area.height, row),
        );
        let top = scroll.pos() as usize;
        let visible = (area.height + row - 1) / row;
        cx.list().push_clip(area);
        let x0 = area.x - self.header.offset;
        for i in 0..visible.max(0) as usize {
            let index = top + i;
            if index >= self.items.len() {
                break;
            }
            let item = self.items.get(index);
            let y = area.y + i as i32 * row;
            let selected = show && self.core.selected.contains(&index);
            let (image, label) = self.label_rect(&item, y, row, font);
            let label = label.translate(Point::new(x0, 0));
            let full = Rect::new(x0, y, total, row);
            if selected
                && !cx.nine_slice_named(
                    "ListView.Item.Selected",
                    if self.row_select { full } else { label },
                )
            {
                cx.list()
                    .fill_rect(if self.row_select { full } else { label }, sel_back);
            }
            if let (Some(image_rect), Some(list), Some(index)) =
                (image, self.images.as_ref(), item.image)
                && let Some(picture) = list.get(index)
            {
                let dest = image_rect.translate(Point::new(x0, 0));
                cx.image(dest, picture);
                if selected && self.focused {
                    // ILD_BLEND50: the icon half covered by the highlight color.
                    let mask = picture.silhouette().clone();
                    let source = Rect::from_origin_size(Point::default(), mask.size());
                    let tint = Color::new(sel_back.r, sel_back.g, sel_back.b, 0x80);
                    cx.image_part(dest, &mask, source, tint);
                }
            }
            for (column, (c, (left, right))) in self.header.columns.iter().zip(&edges).enumerate() {
                let cell = Rect::new(area.x + left, y, right - left, row);
                if cell.width <= 0 || cell.right() < area.x || cell.x >= area.right() {
                    continue;
                }
                let (text, bounds) = if column == 0 {
                    let room = label.width - 2 * LABEL_TEXT;
                    (
                        item.caption.as_str(),
                        Rect::new(label.x + LABEL_TEXT, y, room, row),
                    )
                } else {
                    let room = cell.width - CELL_LEFT - CELL_RIGHT;
                    (
                        item.text(column),
                        Rect::new(cell.x + CELL_LEFT, y, room, row),
                    )
                };
                let text = ellipsize(font, text, bounds.width.max(0), style);
                let width = cx.measure(&text, style).width;
                let x = match (column, c.alignment) {
                    (0, _) | (_, Alignment::Left) => bounds.x,
                    (_, Alignment::Center) => bounds.x + (bounds.width - width) / 2,
                    (_, Alignment::Right) => bounds.right() - width,
                };
                let color = if selected && (column == 0 || self.row_select) {
                    sel_text
                } else {
                    text_color
                };
                cx.list().push_clip(cell);
                cx.text(
                    Point::new(x, y + (row - row_height(font)) / 2),
                    &text,
                    color,
                    style,
                    None,
                );
                cx.list().pop_clip();
            }
            let caret = self.core.caret.map_or(index == 0, |c| c == index);
            if self.focused && caret {
                let ring = if self.row_select { full } else { label };
                let background = if selected { sel_back } else { s.window };
                cx.focus_rect_over(ring, background);
            }
        }
        cx.list().pop_clip();
    }
}

impl<M: 'static> Default for ListView<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for ListView<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Table,
            name: String::new(),
            value: self.core.selection().map(|row| self.item(row).caption),
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            arrows: true,
            chars: true,
            all_keys: false,
            enter: false,
            tabs: false,
        }
    }

    fn has_caret(&self) -> bool {
        false
    }

    fn cursor(&self, point: Point) -> Cursor {
        let layout = self.layout(None, &ThemeMetrics::default());
        if self.show_header && (self.header_mouse || layout.header.contains(point)) {
            self.header.cursor(point - layout.header.origin())
        } else {
            Cursor::Arrow
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let rect = cx.rect;
        let font = cx.text.font;
        let row = self.row_height(font);
        if !cx.nine_slice_named("ListView.Field.Normal", rect) {
            cx.list().fill_rect(rect, s.window);
            cx.edge(rect, Edge::Sunken);
        }
        let layout = self.layout(font, &metrics);
        let origin = rect.origin();
        if self.show_header {
            self.header.paint(cx, layout.header.translate(origin));
        }
        self.paint_rows(cx, layout.rows.translate(origin), row);
        if let Some(bar) = layout.vbar {
            let mut scroll = self.core.scroll;
            scroll.set_range(
                i32::try_from(self.items.len()).unwrap_or(i32::MAX),
                ListCore::page(layout.rows.height, row),
            );
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        if let Some(bar) = layout.hbar {
            let mut scroll = self.hscroll;
            scroll.set_range(self.header.width(), layout.rows.width);
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        if let Some(corner) = layout.corner {
            cx.list().fill_rect(corner.translate(origin), s.button_face);
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let font = cx.font();
        let metrics = cx.metrics;
        let row = self.row_height(font);
        let layout = self.sync(font, &metrics);
        let down = event.kind == PointerKind::Down;
        for (bar, vertical) in [(layout.vbar, true), (layout.hbar, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.core.scroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() || (down && bar.contains(event.position)) {
                if scroll.pointer(bar, event, cx) {
                    self.header.offset = self.hscroll.pos();
                    cx.request_redraw();
                }
                return;
            }
        }
        if self.header_mouse || (down && self.show_header && layout.header.contains(event.position))
        {
            self.header_mouse = event.kind != PointerKind::Up;
            let mut local = event;
            local.position = event.position - layout.header.origin();
            let hovered = self.header.hovered;
            let action = self.header.pointer(local, layout.header.height);
            if hovered != self.header.hovered {
                cx.request_redraw();
            }
            cx.request_redraw();
            if let Some(HeaderAction::Click(column)) = action
                && let Some(message) = &self.on_column_click
            {
                cx.emit(message(column));
            }
            if matches!(action, Some(HeaderAction::Resize(_))) {
                self.sync(font, &metrics);
            }
            return;
        }
        // A click below the last row clears the selection.
        if down && layout.rows.contains(event.position) {
            let y = event.position.y - layout.rows.y;
            let index = self.core.top() + (y / row) as usize;
            if index >= self.items.len() {
                let had = !self.core.selected.is_empty();
                self.core.selected.clear();
                self.report(
                    Changed {
                        selection: had,
                        redraw: true,
                    },
                    cx,
                );
                return;
            }
        }
        let (changed, double) = self.core.pointer(layout.rows, row, event, false, cx);
        self.report(changed, cx);
        if let (Some(row), Some(message)) = (double, &self.on_activate) {
            cx.emit(message(row));
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let layout = self.sync(cx.font(), &metrics);
        for (bar, vertical) in [(layout.vbar, true), (layout.hbar, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.core.scroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() {
                if scroll.timer(bar, cx) {
                    self.header.offset = self.hscroll.pos();
                    cx.request_redraw();
                }
                return;
            }
        }
        let changed = self.core.timer(layout.rows, cx);
        self.report(changed, cx);
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        // Keys with Alt are system keys (WM_SYSKEYDOWN): Alt+Enter is for the menus.
        if !event.pressed || event.modifiers.alt {
            return false;
        }
        let metrics = cx.metrics;
        self.sync(cx.font(), &metrics);
        match event.key {
            Key::Enter => {
                if let (Some(row), Some(message)) = (self.core.caret, &self.on_activate) {
                    cx.emit(message(row));
                }
                return true;
            }
            Key::Left | Key::Right => {
                let step = if event.key == Key::Left {
                    -H_LINE
                } else {
                    H_LINE
                };
                if self.hscroll.set_pos(self.hscroll.pos() + step) {
                    self.header.offset = self.hscroll.pos();
                    cx.request_redraw();
                }
                return true;
            }
            _ => {}
        }
        match self.core.key(event) {
            Some(changed) => {
                self.report(changed, cx);
                true
            }
            None => false,
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        self.sync(cx.font(), &metrics);
        let items = &self.items;
        let changed = self
            .core
            .type_letter_with(text, |row| items.get(row).caption.clone());
        self.report(changed, cx);
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        let metrics = cx.metrics;
        self.sync(cx.font(), &metrics);
        let scrolled = if event.horizontal {
            let pos = self.hscroll.pos();
            let scrolled = self.hscroll.set_pos(pos + event.lines * self.hscroll.line);
            self.header.offset = self.hscroll.pos();
            scrolled
        } else {
            let pos = self.core.scroll.pos();
            self.core.scroll.set_pos(pos - event.lines)
        };
        if scrolled {
            cx.request_redraw();
        }
        scrolled
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for ListView<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ListView<u8> {
        ListView::new()
            .column(Column::new("Name").width(150))
            .column(Column::new("Size").width(80))
            .items((0..20).map(|i| ListItem::new(format!("File {i}")).subitem("1 KB")))
            .bounds(0, 0, 250, 150)
    }

    #[test]
    fn bars_appear_as_needed() {
        let v = view();
        let layout = v.layout(None, &ThemeMetrics::default());
        assert_eq!(layout.header, Rect::new(2, 2, 230, 17));
        assert!(layout.vbar.is_some(), "20 rows of 14 px don't fit");
        assert!(layout.hbar.is_none(), "230 px of columns fit");
        let wide = view().column(Column::new("Type").width(100));
        let layout = wide.layout(None, &ThemeMetrics::default());
        assert!(layout.hbar.is_some() && layout.corner.is_some());
        assert_eq!(view().row_height(None), 14);
        assert_eq!(view().images(ImageList::new(16, 16)).row_height(None), 17);
    }

    #[test]
    fn items_read_their_columns() {
        let item = ListItem::new("a").subitem("b");
        assert_eq!((item.text(0), item.text(1), item.text(5)), ("a", "b", ""));
    }
}
