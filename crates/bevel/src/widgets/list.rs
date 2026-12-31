//! List boxes (Win32's `LISTBOX` class, VCL's `TListBox`) and the list core that combo box
//! dropdowns share. Rows are 13 px (the font's height), the selection fills the whole row,
//! text starts 2 px in: measured on the Windows 98 and 2000 Font dialogs.

use std::{borrow::Cow, collections::BTreeSet, time::Duration};

use web_time::Instant;

use crate::{
    geometry::{Point, Rect},
    image::Image,
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::{Orientation, Scroll},
    text::{Font, TextStyle, measure},
    theme::{Edge, ThemeMetrics},
    widget::{
        AccessibilityCx, Accessible, AccessibleChild, Base, EventCx, PointerEvent, PointerKind,
        Role, Wants, Widget, common_widget_methods, sealed::WidgetImpl,
    },
};

/// The height of a row: the font's line height (13 px for 8-point MS Sans Serif) plus the
/// theme's extra row height (0 in Classic).
pub(crate) fn row_height(font: Option<&Font>) -> i32 {
    match measure(font, "Ag", TextStyle::default()).height {
        0 => 13,
        h => h,
    }
}

/// [`row_height`] with the active theme's extra height.
pub(crate) fn themed_row_height(font: Option<&Font>, metrics: &ThemeMetrics) -> i32 {
    (row_height(font) + metrics.list_row_extra).max(1)
}

/// Where a list's rows come from: a vector the list owns, or the app's function.
pub(crate) enum Rows {
    Owned(Vec<String>),
    Virtual {
        count: usize,
        text: Box<dyn Fn(usize) -> String>,
    },
    /// Only a count: the widget keeps the rows itself (list and tree views).
    Count(usize),
}

impl Rows {
    pub fn len(&self) -> usize {
        match self {
            Rows::Owned(rows) => rows.len(),
            Rows::Virtual { count, .. } | Rows::Count(count) => *count,
        }
    }

    pub fn text(&self, row: usize) -> Cow<'_, str> {
        match self {
            Rows::Owned(rows) => rows
                .get(row)
                .map_or(Cow::Borrowed(""), |s| Cow::Borrowed(s)),
            Rows::Virtual { count, text } if row < *count => Cow::Owned(text(row)),
            Rows::Virtual { .. } | Rows::Count(_) => Cow::Borrowed(""),
        }
    }
}

/// How long a drag above or below the list waits between scrolling a row.
const DRAG_SCROLL: Duration = Duration::from_millis(50);
/// How long typed characters build one incremental-search prefix (`LB_...`; Windows'
/// list-view documentation fixes the interval at one second).
pub(crate) const TYPE_AHEAD_TIMEOUT: Duration = Duration::from_millis(1000);

/// Rows, selection and scrolling: everything of a list but its frame.
pub(crate) struct ListCore {
    pub rows: Rows,
    /// The top row is the scroll position; the page is the rows that fit.
    pub scroll: Scroll,
    pub selected: BTreeSet<usize>,
    /// The row with the focus rectangle (Win32's caret index).
    pub caret: Option<usize>,
    /// Where a Shift selection starts.
    anchor: Option<usize>,
    /// Per-row text indent in pixels (a combo box's tree rows).
    pub indents: Vec<i32>,
    /// Non-selectable section heading rows, painted bold.
    pub headings: BTreeSet<usize>,
    /// Optional small picture before a row's text.
    pub images: Vec<Option<Image>>,
    /// Fixed row height override in pixels.
    pub fixed_row_height: Option<i32>,
    /// Width of the centered picture column (0 keeps each picture's own width).
    pub image_column: i32,
    /// Ctrl and Shift extend the selection (VCL's `MultiSelect` with `ExtendedSelect`).
    pub multi: bool,
    /// The letters typed in the current incremental search.
    search: String,
    /// When the last letter came; a pause of [`TYPE_AHEAD_TIMEOUT`] starts a new search.
    search_at: Option<Instant>,
    /// The row the first letter of the current search started after, kept so later letters
    /// match the whole prefix from there.
    search_start: usize,
    /// The button is down over the rows.
    dragging: bool,
    /// The pointer during a drag, relative to the rows' area.
    drag_point: Point,
}

/// What a list did with an event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Changed {
    /// The selection or caret changed.
    pub selection: bool,
    /// Rows scrolled or the look changed.
    pub redraw: bool,
}

impl ListCore {
    pub fn new(rows: Rows) -> Self {
        Self {
            rows,
            scroll: Scroll::new(Orientation::Vertical),
            selected: BTreeSet::new(),
            indents: Vec::new(),
            headings: BTreeSet::new(),
            images: Vec::new(),
            fixed_row_height: None,
            image_column: 0,
            caret: None,
            anchor: None,
            multi: false,
            search: String::new(),
            search_at: None,
            search_start: 0,
            dragging: false,
            drag_point: Point::default(),
        }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn top(&self) -> usize {
        self.scroll.pos() as usize
    }

    /// The rows that fit in `height` (partly visible ones don't count).
    pub fn page(height: i32, row: i32) -> i32 {
        (height / row).max(1)
    }

    /// Updates the scroll range for an area `height` tall.
    pub fn fit(&mut self, height: i32, row: i32) {
        let total = i32::try_from(self.len()).unwrap_or(i32::MAX);
        self.scroll.set_range(total, Self::page(height, row));
    }

    /// The single selected row (the first, in a multi-select list).
    pub fn selection(&self) -> Option<usize> {
        self.selected.first().copied()
    }

    /// Whether `row` is a non-selectable section heading.
    pub fn is_heading(&self, row: usize) -> bool {
        self.headings.contains(&row)
    }

    fn selectable(&self, row: usize) -> bool {
        row < self.len() && !self.is_heading(row)
    }

    fn first_selectable(&self) -> Option<usize> {
        (0..self.len()).find(|row| self.selectable(*row))
    }

    fn last_selectable(&self) -> Option<usize> {
        (0..self.len()).rev().find(|row| self.selectable(*row))
    }

    /// The next selectable row above (`-1`) or below (`1`) `row`.
    fn step_selectable(&self, row: usize, step: isize) -> Option<usize> {
        let len = i64::try_from(self.len()).ok()?;
        let mut candidate = i64::try_from(row).ok()? + step as i64;
        while (0..len).contains(&candidate) {
            let index = candidate as usize;
            if self.selectable(index) {
                return Some(index);
            }
            candidate += step as i64;
        }
        None
    }

    /// Selects `row` alone, makes it the caret and the anchor. Headings are never selected.
    pub fn select(&mut self, row: Option<usize>) {
        let row = row.filter(|row| self.selectable(*row));
        self.selected.clear();
        self.selected.extend(row);
        self.caret = row;
        self.anchor = row;
    }

    /// Drops rows past the end after the count shrank, and drops any heading from the
    /// selection or caret.
    pub fn clamp(&mut self) {
        let len = self.len();
        self.headings.retain(|row| *row < len);
        self.selected
            .retain(|row| *row < len && !self.headings.contains(row));
        if self
            .caret
            .is_some_and(|row| row >= len || self.headings.contains(&row))
        {
            let mut candidate = len.checked_sub(1);
            while candidate.is_some_and(|row| !self.selectable(row)) {
                candidate = candidate.and_then(|row| row.checked_sub(1));
            }
            self.caret = candidate;
        }
        if self
            .anchor
            .is_some_and(|row| row >= len || self.headings.contains(&row))
        {
            self.anchor = None;
        }
    }

    /// Scrolls so `row` is visible. Returns whether it scrolled.
    pub fn ensure_visible(&mut self, row: usize) -> bool {
        let page = self.scroll.page().max(1) as usize;
        let top = self.top();
        let new_top = if row < top {
            row
        } else if row >= top + page {
            row + 1 - page
        } else {
            return false;
        };
        self.scroll.set_pos(new_top as i32)
    }

    /// Moves the caret to `row`, selecting as a click or key with these modifiers does.
    pub(crate) fn go_to(&mut self, row: usize, shift: bool, ctrl: bool, toggle: bool) -> bool {
        if !self.selectable(row) {
            return false;
        }
        let before = (self.selected.clone(), self.caret);
        if self.multi && shift {
            let anchor = self.anchor.unwrap_or(row);
            if !ctrl {
                self.selected.clear();
            }
            self.selected.extend(anchor.min(row)..=anchor.max(row));
        } else if self.multi && ctrl {
            if toggle && !self.selected.remove(&row) {
                self.selected.insert(row);
            }
            self.anchor = Some(row);
        } else {
            self.selected.clear();
            self.selected.insert(row);
            self.anchor = Some(row);
        }
        self.caret = Some(row);
        self.ensure_visible(row);
        before != (self.selected.clone(), self.caret)
    }

    /// The row at `y` in the rows' area, clamped to the rows that exist.
    fn row_at(&self, y: i32, row: i32) -> Option<usize> {
        let len = self.len();
        if len == 0 {
            return None;
        }
        let offset = y.div_euclid(row);
        let index = self.top() as i64 + i64::from(offset);
        Some(index.clamp(0, len as i64 - 1) as usize)
    }

    /// The keys of a focused list (Win32's list box keyboard interface).
    pub fn key(&mut self, event: &KeyEvent) -> Option<Changed> {
        if !event.pressed {
            return None;
        }
        if self.len() == 0 || self.first_selectable().is_none() {
            return None;
        }
        let m = event.modifiers;
        let page = self.scroll.page().max(1) as usize;
        let caret = self.caret;
        let first = self.first_selectable()?;
        let last = self.last_selectable()?;
        let edge = |mut row: usize, step: isize| -> usize {
            row = row.min(self.len() - 1);
            while !self.selectable(row) {
                match self.step_selectable(row, step) {
                    Some(next) => row = next,
                    None => break,
                }
            }
            if self.selectable(row) {
                row
            } else if step < 0 {
                first
            } else {
                last
            }
        };
        let target = match event.key {
            Key::Up => caret
                .and_then(|c| self.step_selectable(c, -1))
                .unwrap_or(first),
            Key::Down => caret
                .and_then(|c| self.step_selectable(c, 1))
                .unwrap_or(first),
            Key::Home => first,
            Key::End => last,
            // Page keys go to the edge of the page first, as Win32 does.
            Key::PageUp => {
                let top = self.top();
                match caret {
                    Some(c) if c > top => edge(top, 1),
                    Some(c) => edge(c.saturating_sub(page - 1), 1),
                    None => first,
                }
            }
            Key::PageDown => {
                let bottom = (self.top() + page - 1).min(self.len() - 1);
                match caret {
                    Some(c) if c < bottom => edge(bottom, -1),
                    Some(c) => edge((c + page - 1).min(self.len() - 1), -1),
                    None => first,
                }
            }
            Key::Space if self.multi && !m.alt && !m.logo => {
                let row = caret.filter(|row| self.selectable(*row)).unwrap_or(first);
                return Some(Changed {
                    selection: self.go_to(row, m.shift, true, true),
                    redraw: true,
                });
            }
            _ => return None,
        };
        // Command+arrows (Ctrl+arrows on Windows and Linux) move the caret alone in a
        // multi-select list.
        let moved = if self.multi && m.command() && !m.shift {
            let changed = self.caret != Some(target);
            self.caret = Some(target);
            self.ensure_visible(target);
            changed
        } else {
            self.go_to(target, m.shift, m.command(), false)
        };
        Some(Changed {
            selection: moved,
            redraw: true,
        })
    }

    /// A typed letter selects the next row starting with it, wrapping around.
    pub fn type_letter(&mut self, text: &str) -> Changed {
        let count = self.rows.len();
        let rows = std::mem::replace(&mut self.rows, Rows::Count(count));
        let changed = self.type_letter_with(text, |row| rows.text(row).into_owned());
        self.rows = rows;
        changed
    }

    /// [`type_letter`](Self::type_letter) with the rows' text from `label`.
    pub fn type_letter_with(&mut self, text: &str, label: impl Fn(usize) -> String) -> Changed {
        let Some(c) = text.chars().find(|c| !c.is_control()) else {
            return Changed::default();
        };
        let len = self.len();
        if len == 0 {
            return Changed::default();
        }
        // Letters typed within the timeout build one prefix; a pause starts a new search
        // after the caret, as Win32's list boxes and list views do.
        let now = Instant::now();
        let continuing = self
            .search_at
            .is_some_and(|at| now.duration_since(at) <= TYPE_AHEAD_TIMEOUT);
        if continuing {
            self.search.extend(c.to_lowercase());
        } else {
            self.search = c.to_lowercase().collect();
            self.search_start = self.caret.map_or(0, |c| (c + 1) % len);
        }
        self.search_at = Some(now);
        let needle = self.search.to_lowercase();
        let found = (0..len)
            .map(|i| (self.search_start + i) % len)
            .filter(|row| self.selectable(*row))
            .find(|row| label(*row).to_lowercase().starts_with(&needle));
        match found {
            Some(row) => Changed {
                selection: self.go_to(row, false, false, false),
                redraw: true,
            },
            None => Changed::default(),
        }
    }

    /// Pointer input over the rows' `area` (widget coordinates). `track` selects the row
    /// under the pointer even with no button down (a combo box's dropdown). Returns what
    /// changed, and the row of a double click.
    pub fn pointer<M>(
        &mut self,
        area: Rect,
        row: i32,
        event: PointerEvent,
        track: bool,
        cx: &mut EventCx<'_, M>,
    ) -> (Changed, Option<usize>) {
        let local = event.position - area.origin();
        let mut changed = Changed::default();
        let mut double = None;
        match event.kind {
            PointerKind::Down => {
                if !area.contains(event.position) {
                    return (changed, None);
                }
                if let Some(index) = self.row_at(local.y, row) {
                    if self.is_heading(index) {
                        return (changed, None);
                    }
                    changed.selection = self.go_to(index, event.shift, event.command(), true);
                    changed.redraw = true;
                    if event.clicks == 2 {
                        double = Some(index);
                    }
                }
                self.dragging = true;
                self.drag_point = local;
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                if !(self.dragging || track) || event.position == Point::new(-1, -1) {
                    return (changed, None);
                }
                self.drag_point = local;
                let outside = local.y < 0 || local.y >= area.height;
                if self.dragging && outside {
                    cx.set_timer(DRAG_SCROLL);
                }
                if !outside && (self.dragging || area.contains(event.position)) {
                    changed = self.track_to(local.y, row, event.command());
                }
            }
            PointerKind::Up => {
                if self.dragging {
                    self.dragging = false;
                    cx.stop_timer();
                }
            }
        }
        (changed, double)
    }

    /// Moves the selection to the row at `y` during a drag.
    fn track_to(&mut self, y: i32, row: i32, ctrl: bool) -> Changed {
        let Some(index) = self.row_at(y, row) else {
            return Changed::default();
        };
        if self.caret == Some(index) || !self.selectable(index) {
            return Changed::default();
        }
        // Dragging extends from the anchor in a multi-select list.
        Changed {
            selection: self.go_to(index, self.multi, ctrl, false),
            redraw: true,
        }
    }

    /// The drag-scroll timer: while the pointer is above or below the rows, scroll a row
    /// toward it and select there.
    pub fn timer<M>(&mut self, area: Rect, cx: &mut EventCx<'_, M>) -> Changed {
        if !self.dragging {
            return Changed::default();
        }
        let y = self.drag_point.y;
        let target = if y < 0 {
            self.top().checked_sub(1)
        } else if y >= area.height {
            let below = self.top() + self.scroll.page().max(1) as usize;
            (below < self.len()).then_some(below)
        } else {
            return Changed::default();
        };
        cx.set_timer(DRAG_SCROLL);
        match target {
            Some(index) => Changed {
                selection: self.go_to(index, self.multi, false, false),
                redraw: true,
            },
            None => Changed::default(),
        }
    }

    /// Paints the rows into `area` (host coordinates). `selected_part` is the theme part over
    /// a selected row (`ListBox.Item.Selected`, or a view's own), if the theme has one.
    pub fn paint(
        &self,
        cx: &mut PaintCx<'_>,
        area: Rect,
        row: i32,
        focused: bool,
        enabled: bool,
        selected_part: &str,
    ) {
        let s = cx.scheme;
        let text_left = cx.metrics().list_text_left;
        let selected_color = cx.text_color_named(selected_part, s.highlight_text);
        cx.list().push_clip(area);
        let page = (area.height + row - 1) / row;
        for i in 0..page.max(0) as usize {
            let index = self.top() + i;
            if index >= self.len() {
                break;
            }
            let rect = Rect::new(area.x, area.y + i as i32 * row, area.width, row);
            let selected = self.selected.contains(&index);
            let background = if selected { s.highlight } else { s.window };
            if selected && !cx.nine_slice_named(selected_part, rect) {
                cx.list().fill_rect(rect, background);
            }
            let color = if selected {
                selected_color
            } else if enabled {
                s.window_text
            } else {
                s.gray_text
            };
            let text = self.rows.text(index);
            let indent = self.indents.get(index).copied().unwrap_or(0);
            let mut style = cx.ui_style();
            if self.is_heading(index) {
                style.bold = true;
            }
            let image = self.images.get(index).and_then(Option::as_ref);
            let image_width = if self.image_column > 0 {
                if let Some(image) = image {
                    let width = image.width() as i32;
                    let height = image.height() as i32;
                    let image_rect = Rect::new(
                        rect.x + text_left + (self.image_column - width) / 2,
                        rect.y + (row - height) / 2,
                        width,
                        height,
                    );
                    cx.list().push_clip(rect);
                    cx.image(image_rect, image);
                    cx.list().pop_clip();
                }
                self.image_column + 3
            } else {
                image.map_or(0, |image| {
                    let width = image.width() as i32;
                    let height = image.height() as i32;
                    let image_rect = Rect::new(
                        rect.x + text_left,
                        rect.y + (row - height) / 2,
                        width,
                        height,
                    );
                    cx.list().push_clip(rect);
                    cx.image(image_rect, image);
                    cx.list().pop_clip();
                    width + 3
                })
            };
            let text_height = cx.measure("", style).height;
            let text_y = rect.y + ((row - text_height) / 2).max(0);
            cx.text(
                Point::new(rect.x + text_left + image_width + indent, text_y),
                &text,
                color,
                style,
                None,
            );
            if focused && self.caret.map_or(index == 0, |c| c == index) {
                cx.focus_rect_over(rect, background);
            }
        }
        cx.list().pop_clip();
    }
}

/// A list of text rows the user picks from (VCL's `TListBox`).
///
/// Give it rows with [`items`](Self::items), or let the app produce them on demand with
/// [`virtual_rows`](Self::virtual_rows): only the visible rows are asked for, so a list can
/// hold millions.
///
/// `ListBox<M>` is generic over the app's message type `M`; a stored handle is
/// `Handle<ListBox<Msg>>`.
#[doc(alias = "Listbox")]
pub struct ListBox<M> {
    base: Base,
    core: ListCore,
    on_change: Option<Box<dyn Fn(Option<usize>) -> M>>,
    on_double_click: Option<Box<dyn Fn(usize) -> M>>,
    focused: bool,
}

impl<M> std::fmt::Debug for ListBox<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListBox")
            .field("base", &self.base)
            .field("rows", &self.core.len())
            .field("selected", &self.core.selected)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ListBox<M> {
    /// An empty 121×97 list box, VCL's default size.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{ListBox, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(ListBox::new().items(["Alpha", "Beta", "Gamma"]).with_selected(0));
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(121, 97),
            core: ListCore::new(Rows::Owned(Vec::new())),
            on_change: None,
            on_double_click: None,
            focused: false,
        }
    }

    common_widget_methods!();

    /// The rows, as text.
    pub fn items<S: Into<String>>(mut self, items: impl IntoIterator<Item = S>) -> Self {
        self.set_items(items);
        self
    }

    /// `count` rows whose text `text(row)` gives when they're shown.
    pub fn virtual_rows(mut self, count: usize, text: impl Fn(usize) -> String + 'static) -> Self {
        self.core.rows = Rows::Virtual {
            count,
            text: Box::new(text),
        };
        self.core.clamp();
        self
    }

    /// Lets Ctrl and Shift select several rows (VCL's `MultiSelect` with
    /// `ExtendedSelect`).
    pub fn multi_select(mut self, multi: bool) -> Self {
        self.core.multi = multi;
        self
    }

    /// Selects `row` without sending a message (`None` or `0`-style `Option` selects a row).
    pub fn with_selected(mut self, row: impl Into<Option<usize>>) -> Self {
        self.set_selected(row.into());
        self
    }

    /// Sends `message(row)` when the user changes the selection (VCL's `OnClick`). In a
    /// multi-select list, `row` is the first selected row; see [`ListBox::selected`].
    pub fn on_change(mut self, message: impl Fn(Option<usize>) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message(row)` when a row is double-clicked.
    pub fn on_double_click(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_double_click = Some(Box::new(message));
        self
    }

    /// Replaces the rows.
    pub fn set_items<S: Into<String>>(&mut self, items: impl IntoIterator<Item = S>) {
        self.core.rows = Rows::Owned(items.into_iter().map(Into::into).collect());
        self.core.clamp();
    }

    /// Marks `rows` as non-selectable, bold section headings.
    pub fn headings(mut self, rows: impl IntoIterator<Item = usize>) -> Self {
        self.set_headings(rows);
        self
    }

    /// Replaces the heading rows.
    pub fn set_headings(&mut self, rows: impl IntoIterator<Item = usize>) {
        let len = self.core.len();
        self.core.headings = rows
            .into_iter()
            .filter(|row| *row < len)
            .collect::<BTreeSet<_>>();
        self.core.clamp();
    }

    /// Whether `row` is a heading.
    pub fn is_heading(&self, row: usize) -> bool {
        self.core.is_heading(row)
    }

    /// Sets the per-row text indents in pixels.
    pub fn row_indents(mut self, indents: impl IntoIterator<Item = i32>) -> Self {
        self.set_row_indents(indents);
        self
    }

    /// Replaces the per-row text indents in pixels.
    pub fn set_row_indents(&mut self, indents: impl IntoIterator<Item = i32>) {
        self.core.indents = indents.into_iter().collect();
    }

    /// The text indent of `row` in pixels.
    pub fn row_indent(&self, row: usize) -> i32 {
        self.core.indents.get(row).copied().unwrap_or(0)
    }

    /// Sets the optional small picture shown before each row's text.
    pub fn row_images(mut self, images: impl IntoIterator<Item = Option<Image>>) -> Self {
        self.set_row_images(images);
        self
    }

    /// Replaces the optional small pictures shown before the rows' text.
    pub fn set_row_images(&mut self, images: impl IntoIterator<Item = Option<Image>>) {
        self.core.images = images.into_iter().collect();
    }

    /// The optional small picture of `row`.
    pub fn row_image(&self, row: usize) -> Option<&Image> {
        self.core.images.get(row).and_then(Option::as_ref)
    }

    /// Fixes every row's height in pixels.
    pub fn row_height(mut self, height: i32) -> Self {
        self.set_row_height(height);
        self
    }

    /// Fixes the row height silently.
    pub fn set_row_height(&mut self, height: i32) {
        self.core.fixed_row_height = Some(height.max(1));
    }

    /// The fixed row height, if one was set.
    pub fn fixed_row_height(&self) -> Option<i32> {
        self.core.fixed_row_height
    }

    /// Centers row pictures in a column of this fixed width.
    pub fn picture_column(mut self, width: i32) -> Self {
        self.set_picture_column(width);
        self
    }

    /// Sets the fixed picture column width silently.
    pub fn set_picture_column(&mut self, width: i32) {
        self.core.image_column = width.max(0);
    }

    /// The fixed picture column width in pixels.
    pub fn image_column_width(&self) -> i32 {
        self.core.image_column
    }

    fn row_height_for(&self, font: Option<&Font>, metrics: &ThemeMetrics) -> i32 {
        self.core
            .fixed_row_height
            .unwrap_or_else(|| themed_row_height(font, metrics))
    }

    /// Changes the number of virtual rows (the text function stays).
    pub fn set_count(&mut self, count: usize) {
        if let Rows::Virtual { count: c, .. } = &mut self.core.rows {
            *c = count;
        }
        self.core.clamp();
    }

    /// How many rows the list holds.
    pub fn len(&self) -> usize {
        self.core.len()
    }

    /// Whether the list holds no rows.
    pub fn is_empty(&self) -> bool {
        self.core.len() == 0
    }

    /// The text of `row`.
    pub fn text(&self, row: usize) -> String {
        self.core.rows.text(row).into_owned()
    }

    /// The selected row (the first one in a multi-select list).
    #[doc(alias = "ItemIndex")]
    pub fn selected(&self) -> Option<usize> {
        self.core.selection()
    }

    /// Every selected row, in order.
    pub fn selected_rows(&self) -> Vec<usize> {
        self.core.selected.iter().copied().collect()
    }

    /// Selects `row` alone (or nothing) and scrolls to it, without sending a message.
    #[doc(alias = "ItemIndex")]
    pub fn set_selected(&mut self, row: Option<usize>) {
        let row = row.filter(|r| *r < self.core.len());
        self.core.select(row);
        if let Some(row) = row {
            self.core.ensure_visible(row);
        }
    }

    /// The first visible row.
    pub fn top_row(&self) -> usize {
        self.core.top()
    }

    /// The rows' area and the scroll bar, in widget coordinates.
    fn geometry(&self, row: i32, bar_size: i32, border: i32) -> (Rect, Option<Rect>) {
        let size = self.base.size();
        let inner = Rect::from_origin_size(Point::default(), size).inset(border.max(0));
        let fits = self.core.len() as i64 * i64::from(row) <= i64::from(inner.height);
        if fits {
            (inner, None)
        } else {
            let bar = Rect::new(inner.right() - bar_size, inner.y, bar_size, inner.height);
            let area = Rect::new(inner.x, inner.y, inner.width - bar_size, inner.height);
            (area, Some(bar))
        }
    }

    fn sync(&mut self, row: i32, bar_size: i32, border: i32) -> (Rect, Option<Rect>) {
        let (area, bar) = self.geometry(row, bar_size, border);
        self.core.fit(area.height, row);
        (area, bar)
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
}

impl<M: 'static> Default for ListBox<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for ListBox<M> {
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
            value: self.core.selection().map(|row| self.text(row)),
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        let row = self.row_height_for(cx.font, cx.metrics);
        let (area, _) = self.geometry(row, cx.metrics.scrollbar_size, cx.metrics.field_border);
        let top = self.core.top();
        let visible = (area.height / row).max(0) as usize;
        let len = self.core.len();
        let mut out = Vec::new();
        for index in top..(top + visible).min(len) {
            out.push(AccessibleChild {
                role: Role::ListItem,
                name: self.text(index),
                value: None,
                checked: None,
                selected: Some(self.core.selected.contains(&index)),
                expanded: None,
                disabled: false,
                bounds: Rect::new(area.x, area.y + (index - top) as i32 * row, area.width, row),
                id: index as u64,
            });
        }
        out
    }

    fn a11y_click(&mut self, id: u64, cx: &mut EventCx<'_, M>) -> bool {
        let row = id as usize;
        if row >= self.core.len() || self.core.is_heading(row) {
            return false;
        }
        let changed = self.core.go_to(row, false, false, false);
        self.report(
            Changed {
                selection: changed,
                redraw: true,
            },
            cx,
        );
        true
    }

    fn a11y_scroll_into_view(&mut self, id: u64) -> bool {
        let row = id as usize;
        (row < self.core.len())
            .then(|| self.core.ensure_visible(row))
            .is_some()
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            keys_first: false,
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

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let rect = cx.rect;
        let row = self.row_height_for(cx.text.font, &metrics);
        let field = if self.base.enabled {
            "ListBox.Field.Normal"
        } else {
            "ListBox.Field.Disabled"
        };
        if !cx.nine_slice_named(field, rect) {
            cx.list().fill_rect(rect, s.window);
            cx.edge(rect, Edge::Sunken);
        }
        let (area, bar) = self.geometry(row, metrics.scrollbar_size, metrics.field_border);
        let origin = rect.origin();
        // Paint from a copy synced to the current size: the range may be stale until the
        // next event.
        let mut core_scroll = self.core.scroll;
        core_scroll.set_range(
            i32::try_from(self.core.len()).unwrap_or(i32::MAX),
            ListCore::page(area.height, row),
        );
        if let Some(bar) = bar {
            core_scroll.enabled = self.base.enabled;
            core_scroll.paint(cx, bar.translate(origin));
        }
        self.core.paint(
            cx,
            area.translate(origin),
            row,
            self.focused,
            self.base.enabled,
            "ListBox.Item.Selected",
        );
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let row = self.row_height_for(cx.font(), &metrics);
        let (area, bar) = self.sync(row, metrics.scrollbar_size, metrics.field_border);
        if let Some(bar) = bar
            && (self.core.scroll.is_pressed()
                || (event.kind == PointerKind::Down && bar.contains(event.position)))
        {
            if self.core.scroll.pointer(bar, event, cx) {
                cx.request_redraw();
            }
            return;
        }
        let (changed, double) = self.core.pointer(area, row, event, false, cx);
        self.report(changed, cx);
        if let (Some(row), Some(message)) = (double, &self.on_double_click) {
            cx.emit(message(row));
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let row = self.row_height_for(cx.font(), &metrics);
        let (area, bar) = self.sync(row, metrics.scrollbar_size, metrics.field_border);
        if let Some(bar) = bar
            && self.core.scroll.is_pressed()
        {
            if self.core.scroll.timer(bar, cx) {
                cx.request_redraw();
            }
            return;
        }
        let changed = self.core.timer(area, cx);
        self.report(changed, cx);
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        // Keys with Alt are system keys (WM_SYSKEYDOWN): lists leave them to the menus.
        if event.modifiers.alt {
            return false;
        }
        let metrics = cx.metrics;
        let row = self.row_height_for(cx.font(), &metrics);
        self.sync(row, metrics.scrollbar_size, metrics.field_border);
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
        let row = self.row_height_for(cx.font(), &metrics);
        self.sync(row, metrics.scrollbar_size, metrics.field_border);
        let changed = self.core.type_letter(text);
        self.report(changed, cx);
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        // No sideways scrolling: the parent gets the horizontal wheel.
        if event.horizontal {
            return false;
        }
        let lines = event.lines;
        let metrics = cx.metrics;
        let row = self.row_height_for(cx.font(), &metrics);
        self.sync(row, metrics.scrollbar_size, metrics.field_border);
        let pos = self.core.scroll.pos();
        let scrolled = self.core.scroll.set_pos(pos - lines);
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

impl<M: 'static> Widget<M> for ListBox<M> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Modifiers;

    fn core(n: usize) -> ListCore {
        let mut core = ListCore::new(Rows::Virtual {
            count: n,
            text: Box::new(|i| format!("Row {i}")),
        });
        core.fit(13 * 5, 13);
        core
    }

    fn press(key: Key, modifiers: Modifiers) -> KeyEvent {
        KeyEvent::press(key, modifiers)
    }

    #[test]
    fn arrows_move_and_scroll() {
        let mut list = core(20);
        list.key(&press(Key::Down, Modifiers::NONE));
        assert_eq!(list.selection(), Some(0));
        for _ in 0..5 {
            list.key(&press(Key::Down, Modifiers::NONE));
        }
        assert_eq!(list.selection(), Some(5));
        assert_eq!(list.top(), 1, "the caret row scrolled into view");
        list.key(&press(Key::End, Modifiers::NONE));
        assert_eq!((list.selection(), list.top()), (Some(19), 15));
    }

    #[test]
    fn page_keys_stop_at_the_page_edge_first() {
        let mut list = core(20);
        list.select(Some(1));
        list.key(&press(Key::PageDown, Modifiers::NONE));
        assert_eq!(list.selection(), Some(4), "the bottom of the page");
        list.key(&press(Key::PageDown, Modifiers::NONE));
        assert_eq!(list.selection(), Some(8));
        list.key(&press(Key::PageUp, Modifiers::NONE));
        assert_eq!(list.selection(), Some(4), "the top of the page");
    }

    #[test]
    fn letters_build_a_prefix_and_reset_after_a_pause() {
        let mut list = ListCore::new(Rows::Owned(
            ["apple", "Banana", "avocado", "cherry"]
                .map(String::from)
                .to_vec(),
        ));
        list.fit(100, 13);
        list.type_letter("a");
        assert_eq!(list.selection(), Some(0));
        list.type_letter("v");
        assert_eq!(list.selection(), Some(2), "'av' reaches avocado");
        // A further letter extends the prefix; "ava" matches nothing, so the row stays.
        list.type_letter("a");
        assert_eq!(list.selection(), Some(2));
        // After the timeout the next letter starts a new search after the caret.
        list.search_at = None;
        list.type_letter("B");
        assert_eq!(list.selection(), Some(1), "case is ignored");
    }

    #[test]
    fn shift_and_ctrl_select_several_rows() {
        let mut list = core(20);
        list.multi = true;
        list.select(Some(2));
        list.key(&press(Key::Down, Modifiers::SHIFT));
        list.key(&press(Key::Down, Modifiers::SHIFT));
        assert_eq!(list.selected.iter().copied().collect::<Vec<_>>(), [2, 3, 4]);
        // Command+Down moves the caret alone; Ctrl+Space stays raw Ctrl and adds its row.
        let command = Modifiers::command_modifier();
        let ctrl = Modifiers::CTRL;
        list.key(&press(Key::Down, command));
        list.key(&press(Key::Down, command));
        list.key(&press(Key::Space, ctrl));
        assert_eq!(
            list.selected.iter().copied().collect::<Vec<_>>(),
            [2, 3, 4, 6]
        );
    }

    #[test]
    fn shrinking_the_count_drops_selected_rows_past_the_end() {
        let mut list = core(20);
        list.select(Some(15));
        if let Rows::Virtual { count, .. } = &mut list.rows {
            *count = 10;
        }
        list.clamp();
        assert_eq!(list.selection(), None);
        assert_eq!(list.caret, Some(9));
    }

    #[test]
    fn a_huge_virtual_list_only_asks_for_what_it_shows() {
        use std::{cell::Cell, rc::Rc};
        let asked = Rc::new(Cell::new(0));
        let counter = asked.clone();
        let mut list = ListCore::new(Rows::Virtual {
            count: 1_000_000,
            text: Box::new(move |i| {
                counter.set(counter.get() + 1);
                format!("{i}")
            }),
        });
        list.fit(13 * 7, 13);
        list.key(&press(Key::End, Modifiers::NONE));
        assert_eq!(list.top(), 1_000_000 - 7);
        assert_eq!(asked.get(), 0, "moving doesn't read rows");
    }
}
