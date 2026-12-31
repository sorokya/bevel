//! Combo boxes (Win32's `COMBOBOX` class with `CBS_DROPDOWN` or `CBS_DROPDOWNLIST`, VCL's
//! `TComboBox`). Measured on Windows 98 and 2000: 21 px tall, a 16 px drop button drawn
//! like a scroll bar arrow, and in a focused drop-down list the text highlighted inside a
//! focus rectangle. The open list is a popup as wide as the box, with a 1 px black border
//! and room for 8 rows (VCL's `DropDownCount`).

use crate::{
    geometry::{Point, Rect, Size},
    image::Image,
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::{DOWN, arrow_button},
    text::{Font, TextStyle},
    theme::{Edge, ThemeMetrics},
    widget::{
        AccessibilityCx, Accessible, AccessibleChild, Base, EditAction, EventCx, PointerEvent,
        PointerKind, Role, Wants, Widget, common_widget_methods, sealed::WidgetImpl,
    },
    widgets::{
        Edit,
        list::{ListCore, Rows, row_height, themed_row_height},
    },
};

/// Whether the user can type into the box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ComboStyle {
    /// An edit box with a list of suggestions (`csDropDown`, VCL's default).
    #[default]
    DropDown,
    /// Pick from the list only (`csDropDownList`).
    DropDownList,
}

/// The sunken edge.
const BORDER: i32 = 2;

/// A box that drops down a list to pick from (VCL's `TComboBox`).
pub struct ComboBox<M> {
    base: Base,
    style: ComboStyle,
    /// The rows and the open list's highlighted row (closed: the selected row).
    core: ListCore,
    /// The committed value: `selection()` returns this even while the list is open.
    committed: Option<usize>,
    /// The edit box of a `DropDown` combo.
    edit: Edit<M>,
    /// How many rows the open list shows.
    drop_count: usize,
    /// The edit box's text when the list opened, restored by Esc.
    before_text: String,
    open: bool,
    /// The drop button is held down (pushed look).
    pushed: bool,
    focused: bool,
    /// The pointer is over the drop button or the field, for the XP hot look.
    hover_button: bool,
    hover_field: bool,
    on_change: Option<Box<dyn Fn(Option<usize>) -> M>>,
    on_text: Option<Box<dyn Fn(String) -> M>>,
    /// A small picture before the closed field's text (the Look in folder glyph).
    leading_image: Option<Image>,
    /// Lines of wheel movement not yet converted into selection steps while closed.
    wheel_remainder: i32,
}

impl<M> std::fmt::Debug for ComboBox<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComboBox")
            .field("base", &self.base)
            .field("style", &self.style)
            .field("rows", &self.core.len())
            .field("selected", &self.committed)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ComboBox<M> {
    /// An empty 145×21 combo box with an edit box (VCL's defaults).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{ComboBox, ComboStyle, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(
    ///     ComboBox::new()
    ///         .style(ComboStyle::DropDownList)
    ///         .items(["Small", "Medium", "Large"]),
    /// );
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut base = Base::with_size(145, 21);
        base.auto_size = true;
        Self {
            base,
            style: ComboStyle::DropDown,
            core: ListCore::new(Rows::Owned(Vec::new())),
            committed: None,
            edit: Edit::new("").frameless(Point::new(1, 2)),
            drop_count: 8,
            before_text: String::new(),
            open: false,
            pushed: false,
            focused: false,
            hover_button: false,
            hover_field: false,
            on_change: None,
            on_text: None,
            leading_image: None,
            wheel_remainder: 0,
        }
    }

    common_widget_methods!();

    /// Sets the Win32 combo box style.
    pub fn style(mut self, style: ComboStyle) -> Self {
        self.style = style;
        self
    }

    /// The rows of the list.
    pub fn items<S: Into<String>>(mut self, items: impl IntoIterator<Item = S>) -> Self {
        self.set_items(items);
        self
    }

    /// How many rows the open list shows before it scrolls (VCL's `DropDownCount`, 8).
    pub fn drop_down_count(mut self, rows: usize) -> Self {
        self.drop_count = rows.max(1);
        self
    }

    /// Selects `row` without sending a message (`None` or an `Option` selects a row).
    pub fn with_selected(mut self, row: impl Into<Option<usize>>) -> Self {
        self.set_selected(row.into());
        self
    }

    /// Sends `message(row)` when the user picks a row (VCL's `OnChange` for a list pick).
    pub fn on_change(mut self, message: impl Fn(Option<usize>) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message(text)` when the text changes, typed or picked (`DropDown` only).
    pub fn on_text(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.on_text = Some(Box::new(message));
        self
    }

    /// Replaces the list's items without sending a message. The same items leave an open
    /// list (and its highlight) untouched; other items keep the highlight when that row
    /// still exists.
    pub fn set_items<S: Into<String>>(&mut self, items: impl IntoIterator<Item = S>) {
        let items: Vec<String> = items.into_iter().map(Into::into).collect();
        if matches!(&self.core.rows, Rows::Owned(rows) if *rows == items) {
            return;
        }
        self.core.rows = Rows::Owned(items);
        self.core.indents.clear();
        self.committed = self.committed.filter(|row| *row < self.core.len());
        self.core.clamp();
        if !self.open && self.core.selection() != self.committed {
            self.core.select(self.committed);
        }
    }

    /// Sets each row's text indent in pixels, for tree-shaped lists (no padding spaces).
    pub fn set_item_indents(&mut self, indents: impl IntoIterator<Item = i32>) {
        self.core.indents = indents.into_iter().collect();
    }

    /// Sets a small picture drawn at the closed field's left, with the text moved right to
    /// clear it (the Look in folder glyph at x+2, text at x+20).
    pub fn set_image(&mut self, image: Option<Image>) {
        self.leading_image = image;
        self.edit.set_text_origin(if self.leading_image.is_some() {
            Point::new(18, 2)
        } else {
            Point::new(1, 2)
        });
    }

    /// Sets the optional small pictures shown before each row's text in the
    /// dropped-down list. A `DropDownList` also shows the selected row's
    /// picture in its closed field.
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

    /// How many items the list holds.
    pub fn len(&self) -> usize {
        self.core.len()
    }

    /// Whether the list holds no items.
    pub fn is_empty(&self) -> bool {
        self.core.len() == 0
    }

    /// The committed row. While the list is open this stays the value until the user
    /// commits, not the row under the pointer or keyboard highlight.
    #[doc(alias = "ItemIndex")]
    pub fn selected(&self) -> Option<usize> {
        self.committed
    }

    /// The text shown: the edit box's, or the committed row's.
    pub fn text(&self) -> String {
        match self.style {
            ComboStyle::DropDown => self.edit.text().to_owned(),
            ComboStyle::DropDownList => self
                .committed
                .map(|row| self.core.rows.text(row).into_owned())
                .unwrap_or_default(),
        }
    }

    /// Sets the edit box's text (`DropDown`) without sending a message.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.edit.set_text(text);
    }

    /// Whether the list is open.
    pub fn is_dropped_down(&self) -> bool {
        self.open
    }

    /// Selects `row` (or nothing) without sending a message. An open list keeps its
    /// highlight.
    #[doc(alias = "ItemIndex")]
    pub fn set_selected(&mut self, row: Option<usize>) {
        let row = row.filter(|r| *r < self.core.len());
        self.committed = row;
        if !self.open {
            self.core.select(row);
        }
        if let Some(row) = row {
            let text = self.core.rows.text(row).into_owned();
            self.edit.set_text(text.clone());
            if self.open && self.style == ComboStyle::DropDown {
                // Esc returns to the app-selected value's text, not the old field text.
                self.before_text = text;
            }
        }
    }

    fn button_rect(&self, width: i32) -> Rect {
        let size = self.base.size();
        Rect::new(
            size.width - BORDER - width,
            BORDER,
            width,
            size.height - 2 * BORDER,
        )
    }

    /// The edit box's area, between the border and the button.
    fn field(&self, button_width: i32) -> Rect {
        let size = self.base.size();
        Rect::new(
            BORDER,
            BORDER,
            size.width - 2 * BORDER - button_width,
            size.height - 2 * BORDER,
        )
    }

    /// The open list's size, and the rows it shows.
    fn list_size(&self, row: i32) -> (Size, i32) {
        let rows = self.core.len().clamp(1, self.drop_count) as i32;
        (Size::new(self.base.size().width, rows * row + 2), rows)
    }

    /// The open list's rows area and scroll bar, relative to the popup.
    fn list_geometry(&self, row: i32, bar_size: i32) -> (Rect, Option<Rect>) {
        let (size, rows) = self.list_size(row);
        let inner = Rect::from_origin_size(Point::default(), size).inset(1);
        if self.core.len() as i32 > rows {
            let bar = Rect::new(inner.right() - bar_size, inner.y, bar_size, inner.height);
            (
                Rect::new(inner.x, inner.y, inner.width - bar_size, inner.height),
                Some(bar),
            )
        } else {
            (inner, None)
        }
    }

    fn drop_down(&mut self, cx: &mut EventCx<'_, M>) {
        if self.open || !self.base.enabled {
            return;
        }
        let metrics = cx.metrics;
        let row = themed_row_height(cx.font(), &metrics);
        let (size, rows) = self.list_size(row);
        self.core.fit(rows * row, row);
        // The list opens with the committed row highlighted, or for a typed `DropDown`
        // the row matching the text.
        self.core.select(self.committed);
        if self.style == ComboStyle::DropDown && self.committed.is_none() {
            let text = self.edit.text().to_lowercase();
            let found =
                (0..self.core.len()).find(|r| self.core.rows.text(*r).to_lowercase() == text);
            self.core.select(found);
        }
        if let Some(sel) = self.core.selection() {
            // The highlighted row at the top of the list, as Win32 shows it.
            self.core.scroll.set_pos(sel as i32);
        }
        self.before_text = self.edit.text().to_owned();
        self.open = true;
        let anchor = Rect::from_origin_size(Point::default(), self.base.size());
        cx.open_popup(anchor, size);
        cx.request_redraw();
    }

    fn close_up(&mut self, commit: bool, cx: &mut EventCx<'_, M>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.pushed = false;
        cx.close_popup();
        if commit {
            if self.core.selection() != self.committed {
                self.picked(cx);
            }
        } else {
            // Esc restores the committed value, including one the app changed while open.
            self.core.select(self.committed);
            if self.style == ComboStyle::DropDown {
                // Typing while the list was open changed the field; Esc puts it back too.
                self.edit.set_text(self.before_text.clone());
            }
        }
        cx.request_redraw();
    }

    /// The user picked the selected row: update the edit box and report it.
    fn picked(&mut self, cx: &mut EventCx<'_, M>) {
        let row = self.core.selection();
        self.committed = row;
        if let Some(row) = row {
            let text = self.core.rows.text(row).into_owned();
            if self.style == ComboStyle::DropDown {
                self.edit.set_text(text.clone());
                self.edit.select_all();
            }
            if let Some(message) = &self.on_text {
                cx.emit(message(text));
            }
        }
        if let Some(message) = &self.on_change {
            cx.emit(message(row));
        }
        cx.request_redraw();
    }

    /// Runs `f` on the inner edit with positions relative to the field, and reports text
    /// changes.
    fn with_edit(
        &mut self,
        cx: &mut EventCx<'_, M>,
        f: impl FnOnce(&mut Edit<M>, &mut EventCx<'_, M>),
    ) {
        let before = self.edit.text().to_owned();
        f(&mut self.edit, cx);
        if self.edit.text() != before {
            // Typing drops the list's selection unless the text matches a row.
            let text = self.edit.text().to_owned();
            let row = (0..self.core.len()).find(|r| self.core.rows.text(*r) == text);
            self.core.select(row);
            if !self.open {
                self.committed = row;
            }
            if let Some(message) = &self.on_text {
                cx.emit(message(text));
            }
            cx.request_redraw();
        }
    }
}

impl<M: 'static> Default for ComboBox<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for ComboBox<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::ComboBox,
            name: String::new(),
            value: Some(self.text()),
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        if !cx.in_popup || !self.open {
            return Vec::new();
        }
        let row = themed_row_height(cx.font, cx.metrics);
        let (_, rows) = self.list_size(row);
        let (area, _) = self.list_geometry(row, cx.metrics.scrollbar_size);
        let top = self.core.scroll.pos() as usize;
        let len = self.core.len();
        let mut out = Vec::new();
        for index in top..(top + rows.max(0) as usize).min(len) {
            out.push(AccessibleChild {
                role: Role::ListItem,
                name: self.core.rows.text(index).into_owned(),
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
        if row >= self.core.len() {
            return false;
        }
        self.core.select(Some(row));
        if self.open {
            self.close_up(true, cx);
        } else {
            self.picked(cx);
        }
        true
    }

    fn a11y_set_value(&mut self, value: &str, cx: &mut EventCx<'_, M>) -> bool {
        match self.style {
            ComboStyle::DropDown => {
                self.with_edit(cx, |edit, cx| {
                    <Edit<M> as WidgetImpl<M>>::a11y_set_value(edit, value, cx);
                });
                true
            }
            ComboStyle::DropDownList => {
                let found = (0..self.core.len()).find(|row| self.core.rows.text(*row) == value);
                let Some(row) = found else { return false };
                if self.committed == Some(row) {
                    return true;
                }
                self.core.select(Some(row));
                self.picked(cx);
                true
            }
        }
    }

    fn edit_action_enabled(&self, action: EditAction, clipboard: bool) -> bool {
        self.style == ComboStyle::DropDown
            && <Edit<M> as WidgetImpl<M>>::edit_action_enabled(&self.edit, action, clipboard)
    }

    fn edit_action(&mut self, action: EditAction, cx: &mut EventCx<'_, M>) -> bool {
        if self.style != ComboStyle::DropDown {
            return false;
        }
        let mut handled = false;
        self.with_edit(cx, |edit, cx| {
            handled = <Edit<M> as WidgetImpl<M>>::edit_action(edit, action, cx);
        });
        if handled {
            cx.request_redraw();
        }
        handled
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            keys_first: false,
            arrows: true,
            chars: true,
            all_keys: self.open,
            enter: false,
            tabs: false,
        }
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        let field = self.field(ThemeMetrics::default().combo_button_width);
        if self.style == ComboStyle::DropDown && field.contains(point) {
            crate::widget::Cursor::Text
        } else {
            crate::widget::Cursor::Arrow
        }
    }

    fn has_caret(&self) -> bool {
        self.style == ComboStyle::DropDown
    }

    fn caret(&self) -> Option<Rect> {
        match self.style {
            ComboStyle::DropDown => {
                let field = self.field(ThemeMetrics::default().combo_button_width);
                <Edit<M> as WidgetImpl<M>>::caret(&self.edit).map(|c| c.translate(field.origin()))
            }
            ComboStyle::DropDownList => None,
        }
    }

    /// The height follows the font, as Win32 sizes combo boxes: the text cell, 2 px of
    /// margin above and below, and the border.
    fn preferred_size(&self, font: Option<&Font>, _style: TextStyle) -> Option<Size> {
        let bounds = self.base.bounds.size();
        Some(Size::new(
            bounds.width,
            bounds.height.max(row_height(font) + 4 + 2 * BORDER),
        ))
    }

    fn preferred_size_themed(
        &self,
        font: Option<&Font>,
        _style: TextStyle,
        _metrics: &ThemeMetrics,
    ) -> Option<Size> {
        let bounds = self.base.bounds.size();
        Some(Size::new(
            bounds.width,
            bounds.height.max(row_height(font) + 4 + 2 * BORDER),
        ))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let rect = cx.rect;
        let enabled = self.base.enabled;
        let button_width = metrics.combo_button_width;
        let field = self.field(button_width).translate(rect.origin());
        let field_name = if !enabled {
            "ComboBox.Field.Disabled"
        } else if self.focused && cx.part_named("ComboBox.Field.Focused").is_some() {
            // Vista Basic gives a focused field a blue top line; themes without a focused
            // part (XP) keep the normal art.
            "ComboBox.Field.Focused"
        } else if self.hover_field && !self.open {
            "ComboBox.Field.Hot"
        } else {
            "ComboBox.Field.Normal"
        };
        let themed = cx.nine_slice_named(field_name, rect);
        if !themed {
            let background = if enabled { s.window } else { s.button_face };
            cx.list().fill_rect(rect, background);
            cx.edge(rect, Edge::Sunken);
        }
        let field_text = cx.text_color_named(field_name, s.window_text);
        match self.style {
            ComboStyle::DropDown => {
                let focused = cx.focused;
                cx.rect = field;
                <Edit<M> as WidgetImpl<M>>::paint(&self.edit, cx);
                cx.focused = focused;
                cx.rect = rect;
                if let Some(image) = &self.leading_image {
                    let x = rect.x + 2;
                    let y = rect.y + (rect.height - image.height() as i32) / 2;
                    cx.list().push_clip(field);
                    cx.image(
                        Rect::new(x, y, image.width() as i32, image.height() as i32),
                        image,
                    );
                    cx.list().pop_clip();
                }
            }
            ComboStyle::DropDownList => {
                let row = row_height(cx.text.font);
                // Focused and closed: the text highlighted inside a focus rectangle,
                // inset 2 from the field.
                let highlight = Rect::new(field.x + 2, field.y + 2, field.width - 4, row);
                let focused = self.focused && !self.open;
                let color = if !enabled {
                    s.gray_text
                } else if focused {
                    if !cx.nine_slice_named("ListBox.Item.Selected", highlight) {
                        cx.list().fill_rect(highlight, s.highlight);
                    }
                    cx.text_color_named("ListBox.Item.Selected", s.highlight_text)
                } else {
                    field_text
                };
                if let Some(sel) = self.committed {
                    let text = self.core.rows.text(sel);
                    let (mut text_x, text_y) = if themed {
                        (
                            rect.x + metrics.combo_text_left,
                            rect.y + metrics.combo_text_top,
                        )
                    } else {
                        (rect.x + 3, rect.y + 4)
                    };
                    cx.list().push_clip(field);
                    if let Some(image) = self.core.images.get(sel).and_then(Option::as_ref) {
                        let width = image.width() as i32;
                        let height = image.height() as i32;
                        let image_rect =
                            Rect::new(text_x, rect.y + (rect.height - height) / 2, width, height);
                        cx.image(image_rect, image);
                        text_x += width + 3;
                    }
                    cx.text(
                        Point::new(text_x, text_y),
                        &text,
                        color,
                        cx.ui_style(),
                        None,
                    );
                    cx.list().pop_clip();
                }
                if focused && !themed {
                    // Measured on Windows 98: every pixel of the ring is set, alternating
                    // the highlight's inverse (where x + y is odd) and black. Shown whatever
                    // the keyboard cues say.
                    let ring = highlight.inset(-1);
                    let (odd, even) = (s.highlight.inverted(), s.window.inverted());
                    let list = cx.list();
                    let mut dot = |x: i32, y: i32| {
                        let color = if (x + y).rem_euclid(2) == 1 {
                            odd
                        } else {
                            even
                        };
                        list.fill_rect(Rect::new(x, y, 1, 1), color);
                    };
                    for x in ring.x..ring.right() {
                        dot(x, ring.y);
                        dot(x, ring.bottom() - 1);
                    }
                    for y in ring.y + 1..ring.bottom() - 1 {
                        dot(ring.x, y);
                        dot(ring.right() - 1, y);
                    }
                }
            }
        }
        let button = self.button_rect(button_width).translate(rect.origin());
        // Measured on the XP VM: an open (dropped-down) combo shows the normal button, not
        // a hot or pressed one, even while the pointer sits over it. The pressed look is
        // only for the held button between the press and the release.
        let (name, arrow) = if !enabled {
            ("ComboBox.DropButton.Disabled", "ComboBox.Arrow.Disabled")
        } else if self.pushed {
            ("ComboBox.DropButton.Pressed", "ComboBox.Arrow.Pressed")
        } else if self.open {
            // Vista Basic keeps a sunken button while the list is down; XP keeps the
            // normal art, so it has no Open part and falls back here.
            if cx.part_named("ComboBox.DropButton.Open").is_some() {
                ("ComboBox.DropButton.Open", "ComboBox.Arrow.Normal")
            } else {
                ("ComboBox.DropButton.Normal", "ComboBox.Arrow.Normal")
            }
        } else if self.hover_button {
            ("ComboBox.DropButton.Hot", "ComboBox.Arrow.Hot")
        } else {
            ("ComboBox.DropButton.Normal", "ComboBox.Arrow.Normal")
        };
        if cx.nine_slice_named(name, button) {
            // The arrow is a TrueSize glyph, so the background can stretch without
            // scaling the chevron.
            cx.nine_slice_named(arrow, button);
        } else {
            arrow_button(cx, button, &DOWN, self.pushed, enabled);
        }
    }

    fn paint_popup(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let rect = cx.rect;
        let metrics = *cx.metrics();
        let row = themed_row_height(cx.text.font, &metrics);
        if !cx.nine_slice_named("ListBox.Field.Normal", rect) {
            cx.list().fill_rect(rect, s.window);
            cx.frame_rect(rect, s.window_frame);
        }
        let (area, bar) = self.list_geometry(row, metrics.scrollbar_size);
        if let Some(bar) = bar {
            self.core.scroll.paint(cx, bar.translate(rect.origin()));
        }
        // The list shows the highlighted row, never a focus rectangle.
        self.core.paint(
            cx,
            area.translate(rect.origin()),
            row,
            false,
            true,
            "ListBox.Item.Selected",
        );
    }

    fn popup_pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let row = themed_row_height(cx.font(), &metrics);
        let (area, bar) = self.list_geometry(row, metrics.scrollbar_size);
        if let Some(bar) = bar
            && (self.core.scroll.is_pressed()
                || (event.kind == PointerKind::Down && bar.contains(event.position)))
        {
            if self.core.scroll.pointer(bar, event, cx) {
                cx.redraw_popup();
            }
            return;
        }
        // The highlight follows the pointer, with or without a button down.
        let (changed, _) = self.core.pointer(area, row, event, true, cx);
        if changed.redraw {
            cx.redraw_popup();
        }
        if event.kind == PointerKind::Up && area.contains(event.position) {
            self.close_up(true, cx);
        }
        if event.kind == PointerKind::Up {
            self.pushed = false;
            cx.request_redraw();
        }
    }

    fn popup_closed(&mut self, cx: &mut EventCx<'_, M>) {
        // Closed from outside (a click elsewhere, the window losing focus): nothing picked.
        if self.open {
            self.open = false;
            self.pushed = false;
            self.core.select(self.committed);
            cx.request_redraw();
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let button = self.button_rect(metrics.combo_button_width);
        let field = self.field(metrics.combo_button_width);
        // Hot tracking repaints once per enter/leave of each area, not per move.
        let (hover_button, hover_field) = if event.inside {
            (
                button.contains(event.position),
                field.contains(event.position),
            )
        } else {
            (false, false)
        };
        if hover_button != self.hover_button || hover_field != self.hover_field {
            self.hover_button = hover_button;
            self.hover_field = hover_field;
            cx.request_redraw();
        }
        let on_button = button.contains(event.position);
        let opens = match self.style {
            ComboStyle::DropDown => on_button,
            // A drop-down list opens from a click anywhere on it.
            ComboStyle::DropDownList => true,
        };
        if event.kind == PointerKind::Down && opens {
            self.pushed = on_button;
            self.drop_down(cx);
            return;
        }
        if self.style == ComboStyle::DropDown {
            let mut local = event;
            local.position = event.position - field.origin();
            self.with_edit(cx, |edit, cx| {
                <Edit<M> as WidgetImpl<M>>::pointer(edit, local, cx);
            });
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        let row = themed_row_height(cx.font(), &metrics);
        if self.open {
            let (area, bar) = self.list_geometry(row, metrics.scrollbar_size);
            if let Some(bar) = bar
                && self.core.scroll.is_pressed()
            {
                if self.core.scroll.timer(bar, cx) {
                    cx.redraw_popup();
                }
            } else if self.core.timer(area, cx).redraw {
                cx.redraw_popup();
            }
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        let m = event.modifiers;
        // F4 and Alt+Down/Up open and close the list.
        let toggle = (event.key == Key::F(4) && !m.alt)
            || (m.alt && matches!(event.key, Key::Down | Key::Up));
        if toggle {
            if self.open {
                self.close_up(true, cx);
            } else {
                self.drop_down(cx);
            }
            return true;
        }
        if self.open {
            match event.key {
                Key::Enter => {
                    self.close_up(true, cx);
                    return true;
                }
                Key::Escape => {
                    self.close_up(false, cx);
                    return true;
                }
                _ => {}
            }
            if let Some(changed) = self.core.key(event) {
                if changed.redraw {
                    cx.redraw_popup();
                }
                return true;
            }
        } else if matches!(event.key, Key::Up | Key::Down | Key::PageUp | Key::PageDown)
            || (self.style == ComboStyle::DropDownList && matches!(event.key, Key::Home | Key::End))
        {
            // Closed: the arrows step through the rows and report each one.
            let metrics = cx.metrics;
            let row = themed_row_height(cx.font(), &metrics);
            let page = self.drop_count as i32 * row;
            self.core.fit(page, row);
            if let Some(changed) = self.core.key(event) {
                if changed.selection {
                    self.picked(cx);
                }
                return true;
            }
        }
        if self.style == ComboStyle::DropDown {
            let mut handled = false;
            self.with_edit(cx, |edit, cx| {
                handled = <Edit<M> as WidgetImpl<M>>::key(edit, event, cx);
            });
            return handled;
        }
        false
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        match self.style {
            ComboStyle::DropDown => self.with_edit(cx, |edit, cx| {
                <Edit<M> as WidgetImpl<M>>::text(edit, text, cx);
            }),
            ComboStyle::DropDownList => {
                let changed = self.core.type_letter(text);
                if changed.selection {
                    if self.open {
                        cx.redraw_popup();
                    } else {
                        self.picked(cx);
                    }
                }
            }
        }
    }

    fn preedit(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.style == ComboStyle::DropDown {
            <Edit<M> as WidgetImpl<M>>::preedit(&mut self.edit, text, cx);
        }
    }

    fn paste(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.style == ComboStyle::DropDown {
            self.with_edit(cx, |edit, cx| {
                <Edit<M> as WidgetImpl<M>>::paste(edit, text, cx);
            });
        }
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        // No sideways scrolling: the parent gets the horizontal wheel.
        if event.horizontal {
            return false;
        }
        let lines = event.lines;
        if self.open {
            let pos = self.core.scroll.pos();
            if self.core.scroll.set_pos(pos - lines) {
                cx.redraw_popup();
            }
            return true;
        }
        // Closed: the wheel steps through the rows, as Win32 does for a focused combo.
        if !self.focused {
            return false;
        }
        // One row per notch; fractional/high-resolution line events accumulate into whole
        // notches rather than changing a row for every line.
        let per_notch = cx.wheel_lines.max(1);
        if (self.wheel_remainder > 0) != (lines > 0) {
            self.wheel_remainder = 0;
        }
        self.wheel_remainder += lines;
        let notches = self.wheel_remainder / per_notch;
        self.wheel_remainder -= notches * per_notch;
        let key = if notches > 0 { Key::Up } else { Key::Down };
        let press = KeyEvent::press(key, crate::input::Modifiers::NONE);
        let mut changed = false;
        for _ in 0..notches.abs() {
            changed |= self.core.key(&press).is_some_and(|c| c.selection);
        }
        if changed {
            self.picked(cx);
        }
        true
    }

    fn focus(&mut self, focused: bool, select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        if !focused {
            self.close_up(true, cx);
        }
        if self.style == ComboStyle::DropDown {
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.edit, focused, select, cx);
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for ComboBox<M> {}
