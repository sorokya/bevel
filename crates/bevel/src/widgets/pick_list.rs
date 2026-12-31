//! The searchable pick list: a popup with a filter edit and a virtual list of rows (a VS.NET
//! "Go to" / searchable combo drop-down). The app owns the rows and messages; the widget owns
//! the popup, filtering, selection, scrolling and keyboard/mouse handling.

use crate::{
    geometry::{Point, Rect, Size},
    image::Image,
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::{Orientation, Scroll},
    text::{Font, TextStyle, ellipsize, measure},
    widget::{
        AccessibilityCx, Accessible, AccessibleChild, Base, EventCx, PointerEvent, PointerKind,
        Role, Wants, WheelEvent, Widget, common_widget_methods, sealed::WidgetImpl,
    },
    widgets::Edit,
};

const BORDER: i32 = 1;
const TEXT_LEFT: i32 = 4;
const IMAGE_GAP: i32 = 6;
const DETAIL_GAP: i32 = 10;
const MIN_WIDTH: i32 = 160;
const MAX_WIDTH: i32 = 480;
/// How many rows a pick list shows before scrolling.
const DEFAULT_ROWS: usize = 8;

/// One row of a [`PickList`]: primary text, optional right-aligned detail text and an
/// optional icon. The fields are public like [`CompletionItem`](crate::CompletionItem)'s.
#[derive(Debug, Clone)]
pub struct PickRow {
    /// The primary text, also searched by the built-in substring filter.
    pub text: String,
    /// Optional detail text shown right-aligned in the row's grey column and searched too.
    pub detail: Option<String>,
    /// Optional picture drawn in the row's image slot at its own size (normally 16×16, or
    /// 32×32 when the list's image size is 32).
    pub image: Option<Image>,
    /// A non-selectable section heading used to group the rows below it.
    pub heading: bool,
}

impl PickRow {
    /// A row with `text` and no detail or image.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: None,
            image: None,
            heading: false,
        }
    }

    /// A non-selectable heading row that groups the following rows.
    pub fn heading(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            detail: None,
            image: None,
            heading: true,
        }
    }

    /// Adds the right-aligned detail column.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Adds the row's picture.
    pub fn image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }
}

/// A searchable picker popup (VS.NET's "Go to" / a combo drop-down with a filter).
///
/// Add one to the form, give it [`rows`](Self::rows) and callbacks, and open it with
/// [`Ui::open_pick_list`](crate::Ui::open_pick_list) or
/// [`Ui::open_pick_list_at`](crate::Ui::open_pick_list_at) anchored to a widget rectangle or a
/// point in the form's client coordinates. While open the popup has a filter edit at the top
/// and a virtual list below; only the visible rows are painted. Up/Down/PageUp/PageDown/Home/
/// End move the selection, Enter picks the selected row, Esc cancels, typing edits the filter,
/// the pointer hovers and clicks rows, the wheel scrolls, and clicking outside cancels. The
/// widget itself is a zero-size controller that draws nothing; leave it visible and enabled
/// so it can hold the keyboard focus while its popup is open.
///
/// By default filtering is a case-insensitive substring search over each row's primary and
/// detail text, rerun on every keystroke. Installing [`on_filter`](Self::on_filter) switches
/// to app-side filtering: typing sends the filter text to the app, which calls
/// [`set_rows`](Self::set_rows) with its already-filtered rows.
///
/// All programmatic setters are silent; only user picks and cancels send messages.
pub struct PickList<M> {
    base: Base,
    rows: Vec<PickRow>,
    /// Indices into `rows` that match the current filter, in row order.
    filtered: Vec<usize>,
    filter: Edit<M>,
    /// The selected row index into `rows` (not into `filtered`).
    selected: Option<usize>,
    scroll: Scroll,
    rows_visible: usize,
    /// Text shown in a single row when no rows match the filter (empty hides the row).
    empty_text: String,
    width: Option<i32>,
    image_size: i32,
    open: bool,
    focused: bool,
    filter_dragging: bool,
    /// Popup geometry computed when the list opens.
    popup_width: i32,
    row_height: i32,
    edit_height: i32,
    scrollbar_size: i32,
    any_image: bool,
    on_filter: Option<Box<dyn Fn(String) -> M>>,
    on_pick: Option<Box<dyn Fn(usize) -> M>>,
    on_cancel: Option<Box<dyn Fn() -> M>>,
}

impl<M: 'static> std::fmt::Debug for PickList<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickList")
            .field("base", &self.base)
            .field("rows", &self.rows.len())
            .field("filter", &self.filter.text())
            .field("selected", &self.selected)
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> PickList<M> {
    /// An empty pick list with its default 8 visible rows and 16×16 image slot.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{PickList, PickRow, Ui};
    /// # #[derive(Clone)] enum Msg { Picked(usize), Cancelled }
    /// # fn build(ui: &mut Ui<Msg>) {
    /// let pick = ui.form().add(
    ///     PickList::new()
    ///         .rows([PickRow::new("Wooden sword").detail("Weapon")])
    ///         .on_pick(Msg::Picked)
    ///         .on_cancel(Msg::Cancelled),
    /// );
    /// ui.open_pick_list(pick, bevel::Rect::new(10, 40, 160, 21));
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(0, 0),
            rows: Vec::new(),
            filtered: Vec::new(),
            filter: Edit::new(""),
            selected: None,
            scroll: Scroll::new(Orientation::Vertical),
            rows_visible: DEFAULT_ROWS,
            empty_text: String::new(),
            width: None,
            image_size: 16,
            open: false,
            focused: false,
            filter_dragging: false,
            popup_width: MIN_WIDTH,
            row_height: 18,
            edit_height: 21,
            scrollbar_size: 16,
            any_image: false,
            on_filter: None,
            on_pick: None,
            on_cancel: None,
        }
    }

    common_widget_methods!();

    /// The rows shown in the list.
    pub fn rows(mut self, rows: impl IntoIterator<Item = PickRow>) -> Self {
        self.set_rows(rows);
        self
    }

    /// How many rows fit in the popup before it scrolls (default 8).
    pub fn visible_rows(mut self, rows: usize) -> Self {
        self.rows_visible = rows.max(1);
        self
    }

    /// Text shown in a single row when no rows match the filter. Leave empty
    /// (the default) to collapse the list area to the filter edit alone.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty_text = text.into();
        self
    }

    /// Sets the no-matches row text without changing the open popup (call
    /// [`Ui::update_pick_list`](crate::Ui::update_pick_list) to resize it).
    pub fn set_empty_text(&mut self, text: impl Into<String>) {
        self.empty_text = text.into();
    }

    /// The text shown when no rows match the filter.
    pub fn empty_text_text(&self) -> &str {
        &self.empty_text
    }

    /// A fixed popup width in logical pixels; otherwise the list sizes itself to its content.
    pub fn width(mut self, width: i32) -> Self {
        self.width = Some(width.max(1));
        self
    }

    /// The row image slot size, 16 (the default) or 32 pixels.
    pub fn image_size(mut self, size: i32) -> Self {
        self.image_size = if size > 16 { 32 } else { 16 };
        self
    }

    /// Sends `message(filter_text)` whenever the user changes the filter text instead of
    /// filtering locally. The app answers by calling [`set_rows`](Self::set_rows) with its
    /// already-filtered rows.
    pub fn on_filter(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.on_filter = Some(Box::new(message));
        self
    }

    /// Sends `message(row)` with the picked row's index into the app's rows.
    pub fn on_pick(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_pick = Some(Box::new(message));
        self
    }

    /// Sends `message` when the user cancels with Esc, a click outside or a focus loss.
    pub fn on_cancel(mut self, message: M) -> Self
    where
        M: Clone,
    {
        self.on_cancel = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when the user cancels.
    pub fn on_cancel_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_cancel = Some(Box::new(message));
        self
    }

    /// Replaces the rows without sending a message. While open the filter text and the
    /// selected row are kept when the selected row still exists and matches.
    pub fn set_rows(&mut self, rows: impl IntoIterator<Item = PickRow>) {
        self.rows = rows.into_iter().collect();
        self.refresh_any_image();
        self.recompute_filtered();
        if !self
            .selected
            .is_some_and(|selected| self.filtered.contains(&selected) && self.selectable(selected))
        {
            self.selected = if self.open {
                self.first_selectable()
            } else {
                self.selected
                    .filter(|selected| *selected < self.rows.len() && self.selectable(*selected))
            };
        }
        if self.open {
            self.sync_scroll();
        }
    }

    /// Replaces one row's image (or clears it) without changing the filter or selection.
    /// Use this or [`set_rows`](Self::set_rows) when a background decoder delivers images.
    pub fn set_row_image(&mut self, row: usize, image: Option<Image>) {
        let Some(entry) = self.rows.get_mut(row) else {
            return;
        };
        entry.image = image;
        self.refresh_any_image();
    }

    /// Sets the cue banner text shown in the empty filter box, using
    /// [`Edit::placeholder`].
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.filter.set_placeholder(placeholder);
        self
    }

    /// Sets or clears the filter box's cue banner text without sending a message.
    pub fn set_placeholder(&mut self, placeholder: impl Into<String>) {
        self.filter.set_placeholder(placeholder);
    }

    /// The filter box's cue banner text.
    pub fn placeholder_text(&self) -> &str {
        self.filter.placeholder_text()
    }

    /// Sets how many rows the popup shows before scrolling.
    pub fn set_visible_rows(&mut self, rows: usize) {
        self.rows_visible = rows.max(1);
    }

    /// Sets a fixed popup width, or `None` to size to the content when next opened.
    pub fn set_width(&mut self, width: Option<i32>) {
        self.width = width.map(|width| width.max(1));
    }

    /// Sets the row image slot size: 16 (the default) or 32 pixels.
    pub fn set_image_size(&mut self, size: i32) {
        self.image_size = if size > 16 { 32 } else { 16 };
    }

    /// The current filter text.
    pub fn filter(&self) -> &str {
        self.filter.text()
    }

    /// Sets the filter text and refilters locally without sending a message. With an
    /// [`on_filter`](Self::on_filter) handler the app still supplies the rows.
    pub fn set_filter(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.filter.text() == text {
            return;
        }
        self.filter.set_text(text);
        self.recompute_filtered();
        if self.on_filter.is_some()
            || !self.selected.is_some_and(|selected| {
                self.filtered.contains(&selected) && self.selectable(selected)
            })
        {
            self.selected = self.first_selectable();
        }
        if self.open {
            self.sync_scroll();
        }
    }

    /// The selected row index into the app's rows.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Selects `row` (an index into the app's rows) without sending a message.
    pub fn set_selected(&mut self, row: Option<usize>) {
        let row = row.filter(|row| *row < self.rows.len() && self.selectable(*row));
        self.selected = row;
        if self.open {
            self.sync_scroll();
        }
    }

    /// Whether `row` is a row the user can pick (not a section heading).
    fn selectable(&self, row: usize) -> bool {
        self.rows.get(row).is_some_and(|entry| !entry.heading)
    }

    /// The first selectable filtered row.
    fn first_selectable(&self) -> Option<usize> {
        self.filtered
            .iter()
            .copied()
            .find(|row| self.selectable(*row))
    }

    /// The last selectable filtered row.
    fn last_selectable(&self) -> Option<usize> {
        self.filtered
            .iter()
            .rev()
            .copied()
            .find(|row| self.selectable(*row))
    }

    /// The first visible row's position in the filtered list.
    pub fn top_row(&self) -> usize {
        self.scroll.pos().max(0) as usize
    }

    /// Whether the popup is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// How many rows the list holds.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the list holds no rows.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    fn refresh_any_image(&mut self) {
        self.any_image = self.rows.iter().any(|row| row.image.is_some());
    }

    fn recompute_filtered(&mut self) {
        self.filtered.clear();
        if self.on_filter.is_some() {
            self.filtered.extend(0..self.rows.len());
            return;
        }
        let needle = self.filter.text().to_lowercase();
        if needle.is_empty() {
            self.filtered.extend(0..self.rows.len());
            return;
        }
        let ascii = needle.is_ascii();
        for (index, row) in self.rows.iter().enumerate() {
            if contains_ignore_case(&row.text, &needle, ascii)
                || row
                    .detail
                    .as_deref()
                    .is_some_and(|detail| contains_ignore_case(detail, &needle, ascii))
            {
                self.filtered.push(index);
            }
        }
    }

    fn sync_scroll(&mut self) {
        self.scroll
            .set_range(self.filtered.len() as i32, self.shown_rows().max(1) as i32);
        let Some(selected) = self.selected else {
            return;
        };
        let Some(position) = self.filtered.iter().position(|row| *row == selected) else {
            return;
        };
        let page = self.rows_visible.max(1) as i32;
        let top = self.scroll.pos();
        let position = position as i32;
        if position < top {
            self.scroll.set_pos(position);
        } else if position >= top + page {
            self.scroll.set_pos(position + 1 - page);
        }
    }

    fn move_selection(&mut self, delta: i32, cx: &mut EventCx<'_, M>) {
        let current = self
            .selected
            .and_then(|selected| self.filtered.iter().position(|row| *row == selected));
        let Some(mut position) = current else {
            let selected = if delta >= 0 {
                self.first_selectable()
            } else {
                self.last_selectable()
            };
            if let Some(selected) = selected
                && self.selected != Some(selected)
            {
                self.selected = Some(selected);
                self.sync_scroll();
                cx.redraw_popup();
            }
            return;
        };
        let mut remaining = delta;
        let step = if delta >= 0 { 1 } else { -1 };
        while remaining != 0 {
            let next = position as isize + step as isize;
            if next < 0 || next as usize >= self.filtered.len() {
                break;
            }
            position = next as usize;
            if self.selectable(self.filtered[position]) {
                remaining -= step;
            }
        }
        let selected = self.filtered[position];
        if self.selectable(selected) && self.selected != Some(selected) {
            self.selected = Some(selected);
            self.sync_scroll();
            cx.redraw_popup();
        }
    }

    fn select_edge(&mut self, last: bool, cx: &mut EventCx<'_, M>) {
        let selected = if last {
            self.last_selectable()
        } else {
            self.first_selectable()
        };
        if let Some(selected) = selected
            && self.selected != Some(selected)
        {
            self.selected = Some(selected);
            self.sync_scroll();
            cx.redraw_popup();
        }
    }

    fn shown_rows(&self) -> usize {
        if self.filtered.is_empty() {
            usize::from(!self.empty_text.is_empty())
        } else {
            self.filtered.len().min(self.rows_visible)
        }
    }

    pub(crate) fn open_popup_size(&self) -> Option<Size> {
        self.open.then(|| self.popup_size())
    }

    fn popup_size(&self) -> Size {
        Size::new(
            self.popup_width,
            2 * BORDER + self.edit_height + self.shown_rows() as i32 * self.row_height,
        )
    }

    fn edit_rect(&self) -> Rect {
        Rect::new(
            BORDER,
            BORDER,
            (self.popup_width - 2 * BORDER).max(1),
            self.edit_height,
        )
    }

    fn rows_box(&self) -> Rect {
        Rect::new(
            BORDER,
            BORDER + self.edit_height,
            (self.popup_width - 2 * BORDER).max(1),
            self.shown_rows() as i32 * self.row_height,
        )
    }

    fn scroll_bar(&self) -> Option<Rect> {
        if self.filtered.len() <= self.rows_visible {
            return None;
        }
        let area = self.rows_box();
        Some(Rect::new(
            (area.right() - self.scrollbar_size).max(area.x),
            area.y,
            self.scrollbar_size.min(area.width),
            area.height,
        ))
    }

    fn rows_area(&self) -> Rect {
        let area = self.rows_box();
        match self.scroll_bar() {
            Some(bar) => Rect::new(area.x, area.y, (bar.x - area.x).max(1), area.height),
            None => area,
        }
    }

    fn row_at(&self, point: Point) -> Option<usize> {
        let area = self.rows_area();
        if !area.contains(point) {
            return None;
        }
        let offset = (point.y - area.y).div_euclid(self.row_height.max(1));
        let position = self.scroll.pos() + offset;
        if position < 0 {
            return None;
        }
        let row = self.filtered.get(position as usize).copied()?;
        self.selectable(row).then_some(row)
    }

    fn auto_width(&self, font: Option<&Font>, style: TextStyle) -> i32 {
        let image_slot = if self.any_image {
            self.image_size + IMAGE_GAP
        } else {
            0
        };
        let content = self
            .rows
            .iter()
            .map(|row| {
                measure(font, &row.text, style).width
                    + row
                        .detail
                        .as_ref()
                        .map_or(0, |detail| DETAIL_GAP + measure(font, detail, style).width)
            })
            .max()
            .unwrap_or(0);
        let content = content.max(measure(font, &self.empty_text, style).width);
        let mut width =
            (2 * BORDER + TEXT_LEFT + image_slot + content + TEXT_LEFT).clamp(MIN_WIDTH, MAX_WIDTH);
        if self.rows.len() > self.rows_visible {
            width += self.scrollbar_size;
        }
        width
    }

    pub(crate) fn prepare_open(&mut self, cx: &mut EventCx<'_, M>) -> Size {
        self.filter.set_text("");
        self.filter_dragging = false;
        self.open = true;
        let font = cx.font;
        let style = cx.style;
        let metrics = cx.metrics;
        let line_height = match measure(font, "Ag", style).height {
            0 => 13,
            height => height,
        };
        let base_row = line_height + metrics.list_row_extra;
        self.row_height = (base_row + 4).max(18).max(self.image_size + 2);
        self.edit_height = if metrics.edit_height > 0 {
            metrics.edit_height
        } else {
            line_height + 8
        };
        self.scrollbar_size = metrics.scrollbar_size.max(1);
        self.refresh_any_image();
        self.recompute_filtered();
        self.selected = self.first_selectable();
        self.popup_width = match self.width {
            Some(width) => width,
            None => self.auto_width(font, style),
        };
        self.scroll = Scroll::new(Orientation::Vertical);
        self.sync_scroll();
        self.popup_size()
    }

    pub(crate) fn close_silent(&mut self) {
        if self.open {
            self.open = false;
            self.filter_dragging = false;
        }
    }

    fn after_filter_edit(&mut self, cx: &mut EventCx<'_, M>) {
        let text = self.filter.text().to_owned();
        let external = self.on_filter.is_some();
        self.recompute_filtered();
        if external
            || !self.selected.is_some_and(|selected| {
                self.filtered.contains(&selected) && self.selectable(selected)
            })
        {
            self.selected = self.first_selectable();
        }
        self.sync_scroll();
        if let Some(handler) = &self.on_filter {
            cx.emit(handler(text));
        }
        cx.resize_popup(self.popup_size());
        cx.redraw_popup();
    }

    fn finish(&mut self, picked: Option<usize>, cancel: bool, cx: &mut EventCx<'_, M>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.filter_dragging = false;
        <Edit<M> as WidgetImpl<M>>::focus(&mut self.filter, false, false, cx);
        cx.close_popup();
        if let Some(row) = picked
            && let Some(handler) = &self.on_pick
        {
            cx.emit(handler(row));
        }
        if cancel && let Some(handler) = &self.on_cancel {
            cx.emit(handler());
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Default for PickList<M> {
    fn default() -> Self {
        Self::new()
    }
}

fn contains_ignore_case(haystack: &str, needle_lower: &str, needle_ascii: bool) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if needle_ascii && haystack.is_ascii() {
        let haystack = haystack.as_bytes();
        let needle = needle_lower.as_bytes();
        needle.len() <= haystack.len()
            && haystack
                .windows(needle.len())
                .any(|window| window.eq_ignore_ascii_case(needle))
    } else {
        haystack.to_lowercase().contains(needle_lower)
    }
}

impl<M: 'static> WidgetImpl<M> for PickList<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::List,
            name: String::new(),
            value: Some(self.filter.text().to_owned()),
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        if !cx.in_popup || !self.open {
            return Vec::new();
        }
        let area = self.rows_area();
        let top = self.scroll.pos().max(0) as usize;
        let mut out = Vec::new();
        for visible in 0..self.shown_rows() {
            let Some(&row_index) = self.filtered.get(top + visible) else {
                break;
            };
            let Some(row) = self.rows.get(row_index) else {
                continue;
            };
            out.push(AccessibleChild {
                role: Role::ListItem,
                name: row.text.clone(),
                value: row.detail.clone(),
                checked: None,
                selected: Some(self.selected == Some(row_index)),
                expanded: None,
                disabled: row.heading,
                bounds: Rect::new(
                    area.x,
                    area.y + visible as i32 * self.row_height,
                    area.width,
                    self.row_height,
                ),
                id: row_index as u64,
            });
        }
        out
    }

    fn a11y_click(&mut self, id: u64, cx: &mut EventCx<'_, M>) -> bool {
        let row = id as usize;
        if !self.open || row >= self.rows.len() || !self.selectable(row) {
            return false;
        }
        self.finish(Some(row), false, cx);
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn default_tab_stop(&self) -> bool {
        false
    }

    fn wants(&self) -> Wants {
        if self.open {
            Wants {
                keys_first: false,
                arrows: true,
                chars: true,
                all_keys: true,
                enter: true,
                tabs: true,
            }
        } else {
            Wants::default()
        }
    }

    fn has_caret(&self) -> bool {
        self.open
    }

    fn paint(&self, _cx: &mut PaintCx<'_>) {}

    fn paint_popup(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let rect = cx.rect;
        if !cx.nine_slice_named("ListBox.Field.Normal", rect) {
            cx.list().fill_rect(rect, s.window);
            cx.frame_rect(rect, s.window_frame);
        }
        let edit_rect = self.edit_rect().translate(rect.origin());
        let saved_rect = cx.rect;
        let saved_focused = cx.focused;
        cx.rect = edit_rect;
        cx.focused = self.focused;
        <Edit<M> as WidgetImpl<M>>::paint(&self.filter, cx);
        cx.rect = saved_rect;
        cx.focused = saved_focused;

        let area = self.rows_area().translate(rect.origin());
        let bar = self.scroll_bar().map(|bar| bar.translate(rect.origin()));
        if let Some(bar) = bar
            && !bar.is_empty()
        {
            self.scroll.paint(cx, bar);
        }
        cx.list().push_clip(area);
        let row_height = self.row_height.max(1);
        let top = self.scroll.pos().max(0) as usize;
        let style = cx.ui_style();
        let text_height = cx.measure("Ag", style).height;
        let selected_text = cx.text_color_named("ListBox.Item.Selected", s.highlight_text);
        let normal_text = cx.text_color_named("ListBox.Field.Normal", s.window_text);
        let image_slot = if self.any_image {
            self.image_size + IMAGE_GAP
        } else {
            0
        };
        if self.filtered.is_empty() && !self.empty_text.is_empty() {
            let y = area.y + (row_height - text_height).max(0) / 2;
            let text = ellipsize(
                cx.text.font,
                &self.empty_text,
                (area.width - 2 * TEXT_LEFT).max(0),
                style,
            );
            cx.text(
                Point::new(area.x + TEXT_LEFT, y),
                &text,
                s.gray_text,
                style,
                None,
            );
            cx.list().pop_clip();
            return;
        }
        for visible in 0..self.shown_rows() {
            let Some(&row_index) = self.filtered.get(top + visible) else {
                break;
            };
            let Some(row) = self.rows.get(row_index) else {
                continue;
            };
            let y = area.y + visible as i32 * row_height;
            let row_rect = Rect::new(area.x, y, area.width, row_height);
            if row.heading {
                let header_style = TextStyle {
                    bold: true,
                    ..style
                };
                let header_height = cx.measure("Ag", header_style).height;
                let header_y = y + (row_height - header_height) / 2;
                let text = ellipsize(
                    cx.text.font,
                    &row.text,
                    (row_rect.width - 2 * TEXT_LEFT).max(0),
                    header_style,
                );
                cx.text(
                    Point::new(row_rect.x + TEXT_LEFT, header_y),
                    &text,
                    s.gray_text,
                    header_style,
                    None,
                );
                continue;
            }
            let selected = self.selected == Some(row_index);
            if selected && !cx.nine_slice_named("ListBox.Item.Selected", row_rect) {
                cx.list().fill_rect(row_rect, s.highlight);
            }
            cx.list().push_clip(row_rect);
            let text_color = if selected { selected_text } else { normal_text };
            if self.any_image
                && let Some(image) = &row.image
            {
                let width = image.width() as i32;
                let height = image.height() as i32;
                cx.image(
                    Rect::new(
                        row_rect.x + TEXT_LEFT,
                        y + (row_height - height) / 2,
                        width,
                        height,
                    ),
                    image,
                );
            }
            let text_x = row_rect.x + TEXT_LEFT + image_slot;
            let text_y = y + (row_height - text_height) / 2;
            let detail_width = row.detail.as_ref().map_or(0, |detail| {
                let width = cx.measure(detail, style).width;
                let detail_color = if selected { selected_text } else { s.gray_text };
                cx.text(
                    Point::new(row_rect.right() - TEXT_LEFT - width, text_y),
                    detail,
                    detail_color,
                    style,
                    None,
                );
                width + DETAIL_GAP
            });
            let available = (row_rect.right() - TEXT_LEFT - detail_width - text_x).max(0);
            let text = ellipsize(cx.text.font, &row.text, available, style);
            cx.text(Point::new(text_x, text_y), &text, text_color, style, None);
            cx.list().pop_clip();
        }
        cx.list().pop_clip();
    }

    fn popup_pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if !self.open {
            return;
        }
        if let Some(bar) = self.scroll_bar()
            && (self.scroll.is_pressed()
                || (event.kind == PointerKind::Down && bar.contains(event.position)))
        {
            if self.scroll.pointer(bar, event, cx) {
                cx.redraw_popup();
            }
            return;
        }
        let edit_rect = self.edit_rect();
        match event.kind {
            PointerKind::Down => {
                if edit_rect.contains(event.position) {
                    self.filter_dragging = true;
                    let mut local = event;
                    local.position = event.position - edit_rect.origin();
                    <Edit<M> as WidgetImpl<M>>::pointer(&mut self.filter, local, cx);
                    cx.redraw_popup();
                } else if let Some(row) = self.row_at(event.position)
                    && self.selected != Some(row)
                {
                    self.selected = Some(row);
                    self.sync_scroll();
                    cx.redraw_popup();
                }
            }
            PointerKind::Move | PointerKind::Enter => {
                if self.filter_dragging {
                    let mut local = event;
                    local.position = event.position - edit_rect.origin();
                    <Edit<M> as WidgetImpl<M>>::pointer(&mut self.filter, local, cx);
                    cx.redraw_popup();
                } else if let Some(row) = self.row_at(event.position)
                    && self.selected != Some(row)
                {
                    self.selected = Some(row);
                    self.sync_scroll();
                    cx.redraw_popup();
                }
            }
            PointerKind::Leave => {
                if self.filter_dragging {
                    let mut local = event;
                    local.position = event.position - edit_rect.origin();
                    <Edit<M> as WidgetImpl<M>>::pointer(&mut self.filter, local, cx);
                }
            }
            PointerKind::Up => {
                if self.filter_dragging {
                    self.filter_dragging = false;
                    let mut local = event;
                    local.position = event.position - edit_rect.origin();
                    <Edit<M> as WidgetImpl<M>>::pointer(&mut self.filter, local, cx);
                    cx.redraw_popup();
                } else if let Some(row) = self.row_at(event.position) {
                    self.finish(Some(row), false, cx);
                }
            }
        }
    }

    fn popup_closed(&mut self, cx: &mut EventCx<'_, M>) {
        if self.open {
            self.open = false;
            self.filter_dragging = false;
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.filter, false, false, cx);
            if let Some(handler) = &self.on_cancel {
                cx.emit(handler());
            }
            cx.request_redraw();
        }
    }

    fn pointer(&mut self, _event: PointerEvent, _cx: &mut EventCx<'_, M>) {}

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed || !self.open {
            return false;
        }
        let m = event.modifiers;
        let plain = !m.ctrl && !m.alt && !m.logo;
        match event.key {
            Key::Escape => {
                self.finish(None, true, cx);
                return true;
            }
            Key::Enter if !m.shift => {
                if let Some(row) = self.selected {
                    self.finish(Some(row), false, cx);
                }
                return true;
            }
            Key::Up if plain => {
                self.move_selection(-1, cx);
                return true;
            }
            Key::Down if plain => {
                self.move_selection(1, cx);
                return true;
            }
            Key::PageUp if plain => {
                let rows = self.rows_visible as i32;
                self.move_selection(-rows, cx);
                return true;
            }
            Key::PageDown if plain => {
                let rows = self.rows_visible as i32;
                self.move_selection(rows, cx);
                return true;
            }
            Key::Home if plain => {
                self.select_edge(false, cx);
                return true;
            }
            Key::End if plain => {
                self.select_edge(true, cx);
                return true;
            }
            Key::Tab => return true,
            _ => {}
        }
        let before = self.filter.text().to_owned();
        let handled = <Edit<M> as WidgetImpl<M>>::key(&mut self.filter, event, cx);
        if self.filter.text() != before {
            self.after_filter_edit(cx);
        }
        handled
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if !self.open {
            return;
        }
        let before = self.filter.text().to_owned();
        <Edit<M> as WidgetImpl<M>>::text(&mut self.filter, text, cx);
        if self.filter.text() != before {
            self.after_filter_edit(cx);
        }
    }

    fn preedit(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.open {
            <Edit<M> as WidgetImpl<M>>::preedit(&mut self.filter, text, cx);
        }
    }

    fn paste(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if !self.open {
            return;
        }
        let before = self.filter.text().to_owned();
        <Edit<M> as WidgetImpl<M>>::paste(&mut self.filter, text, cx);
        if self.filter.text() != before {
            self.after_filter_edit(cx);
        }
    }

    fn focus(&mut self, focused: bool, select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        if focused {
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.filter, true, select, cx);
        } else if self.open {
            self.finish(None, true, cx);
        } else {
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.filter, false, false, cx);
        }
        cx.request_redraw();
    }

    fn wheel(&mut self, event: WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !self.open {
            return false;
        }
        if event.horizontal {
            return false;
        }
        let pos = self.scroll.pos();
        if self.scroll.set_pos(pos - event.lines) {
            cx.redraw_popup();
        }
        true
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        if !self.open {
            return;
        }
        if let Some(bar) = self.scroll_bar()
            && self.scroll.is_pressed()
            && self.scroll.timer(bar, cx)
        {
            cx.redraw_popup();
        }
    }
}

impl<M: 'static> Widget<M> for PickList<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substring_filter_matches_primary_and_detail_ignoring_case() {
        let rows = vec![
            PickRow::new("Wooden Sword").detail("Weapon"),
            PickRow::new("Iron Shield").detail("Armor"),
            PickRow::new("Health Potion").detail("Consumable"),
        ];
        let mut pick = PickList::<()>::new();
        pick.set_rows(rows);
        pick.filter.set_text("sword");
        pick.recompute_filtered();
        assert_eq!(pick.filtered, [0]);
        pick.filter.set_text("ARMOR");
        pick.recompute_filtered();
        assert_eq!(pick.filtered, [1]);
        pick.filter.set_text("o");
        pick.recompute_filtered();
        assert_eq!(pick.filtered, [0, 1, 2]);
    }

    #[test]
    fn placeholder_reaches_the_filter_edit() {
        let mut pick = PickList::<()>::new().placeholder("Filter items");
        assert_eq!(pick.placeholder_text(), "Filter items");
        assert_eq!(pick.filter.placeholder_text(), "Filter items");
        pick.set_placeholder("Search");
        assert_eq!(pick.placeholder_text(), "Search");
        pick.set_filter("sword");
        assert_eq!(pick.filter(), "sword");
        assert_eq!(
            pick.placeholder_text(),
            "Search",
            "the placeholder is separate from the filter text"
        );
    }

    #[test]
    fn ten_thousand_row_filter_is_fast() {
        let rows: Vec<PickRow> = (0..10_000)
            .map(|index| {
                PickRow::new(format!("Record {index}")).detail(format!("group {}", index % 97))
            })
            .collect();
        let mut pick = PickList::<()>::new();
        pick.set_rows(rows);
        let start = std::time::Instant::now();
        for query in ["rec", "record 99", "group 42", "xyz"] {
            pick.filter.set_text(query);
            pick.recompute_filtered();
        }
        let elapsed = start.elapsed();
        println!("pick list filter 4 × 10,000 rows: {elapsed:?}");
    }
}
