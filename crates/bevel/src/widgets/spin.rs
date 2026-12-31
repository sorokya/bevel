//! A number edit with an up-down buddy (Win32's `EDIT` with `UPDOWN_CLASS`, VCL's
//! `TSpinEdit`).
//!
//! Measured on Windows 2000/XP: the edit keeps its sunken field and the buddy is a 16 px
//! column of two stacked arrow buttons flush with the field's right edge. The arrows repeat
//! after a 200 ms delay, then every 50 ms (the scroll bar timings Wine documents); a held
//! arrow steps once on the press. Up/Down step by [`SpinEdit::step`] and PgUp/PgDn by
//! [`SpinEdit::page`]. The XP/Vista art is the `Spin.Up`/`Spin.Down` parts in the theme
//! atlases; Classic draws the same raised buttons and triangles as a scroll bar arrow.

use std::time::Duration;

use crate::{
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    paint::PaintCx,
    text::{Font, TextStyle, measure},
    theme::Edge,
    widget::{
        Accessible, Base, EditAction, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::Edit,
};

/// The sunken border around the whole control (the edit field and the buddy sit inside it).
const BORDER: i32 = 2;
/// The buddy's width at 96 DPI (`SM_CXVSCROLL`).
pub(crate) const BUDDY: i32 = 16;
/// How long a held arrow waits before repeating, then how often it repeats.
const REPEAT_DELAY: Duration = Duration::from_millis(200);
const REPEAT_INTERVAL: Duration = Duration::from_millis(50);

/// Which arrow is held or under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arrow {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextCommit {
    Invalid,
    Unchanged,
    Changed,
}

/// A whole-number edit with a Win32 up-down buddy.
///
/// The text is typed into an [`Edit`]; the arrows, Up/Down, PgUp/PgDn and Enter all clamp to
/// the range. Like every bevel setter, [`set_value`](Self::set_value) is silent; only user
/// actions send [`on_change`](Self::on_change).
pub struct SpinEdit<M> {
    base: Base,
    edit: Edit<M>,
    value: i32,
    min: i32,
    max: i32,
    step: i32,
    page: i32,
    /// The arrow held down, while the repeat timer runs.
    pressed: Option<Arrow>,
    /// The arrow under the pointer, for the XP hot look.
    hovered: Option<Arrow>,
    /// The last pointer position while an arrow is held; a held arrow pauses off its button.
    pressed_at: Point,
    on_change: Option<Box<dyn Fn(i32) -> M>>,
    on_text: Option<Box<dyn Fn(String) -> M>>,
}

impl<M> std::fmt::Debug for SpinEdit<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpinEdit")
            .field("base", &self.base)
            .field("value", &self.value)
            .field("range", &(self.min, self.max))
            .finish_non_exhaustive()
    }
}

impl<M: 'static> SpinEdit<M> {
    /// An empty 121×21 spin edit with the range `0..=100`.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{SpinEdit, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(SpinEdit::new().range(0, 100).with_value(25));
    /// # }
    /// ```
    pub fn new() -> Self {
        let mut edit = Edit::new("0").frameless(Point::new(1, 2));
        edit.set_text("0");
        Self {
            base: Base::with_size(121, 21),
            edit,
            value: 0,
            min: 0,
            max: 100,
            step: 1,
            page: 10,
            pressed: None,
            hovered: None,
            pressed_at: Point::default(),
            on_change: None,
            on_text: None,
        }
    }

    common_widget_methods!();

    /// The allowed range; the value is clamped into it.
    pub fn range(mut self, min: i32, max: i32) -> Self {
        self.set_range(min, max);
        self
    }

    /// The starting value, clamped to the range. Silent.
    pub fn with_value(mut self, value: i32) -> Self {
        self.set_value(value);
        self
    }

    /// How far one arrow click or Up/Down moves (1 by default).
    pub fn step(mut self, step: i32) -> Self {
        self.step = step.unsigned_abs().max(1) as i32;
        self
    }

    /// How far PgUp/PgDn moves (10 by default).
    pub fn page(mut self, page: i32) -> Self {
        self.page = page.unsigned_abs().max(1) as i32;
        self
    }

    /// Sends `message(value)` when the user changes the value.
    pub fn on_change(mut self, message: impl Fn(i32) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message(text)` whenever the edit text changes, including invalid typed text
    /// that Enter or leaving the control keeps in the field.
    pub fn on_text(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.on_text = Some(Box::new(message));
        self
    }

    /// The text currently in the edit field (which may not parse as a number).
    pub fn text(&self) -> &str {
        self.edit.text()
    }

    /// Keeps typed (possibly invalid) text in the edit field without sending a
    /// change message or changing the committed value.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.edit.set_text(text);
    }

    /// The caret's character index inside the edit field.
    pub fn caret(&self) -> usize {
        self.edit.caret()
    }

    /// The selection inside the edit field as an ordered char range.
    pub fn selection(&self) -> (usize, usize) {
        self.edit.selection()
    }

    /// Moves the caret to the char `index` without selecting, silently.
    pub fn set_caret(&mut self, index: usize) {
        self.edit.set_selection(index, index);
    }

    /// Selects the char range `anchor`..`caret`, silently.
    pub fn set_selection(&mut self, anchor: usize, caret: usize) {
        self.edit.set_selection(anchor, caret);
    }

    /// The current value.
    pub fn value(&self) -> i32 {
        self.value
    }

    /// The smallest value.
    pub fn min(&self) -> i32 {
        self.min
    }

    /// The largest value.
    pub fn max(&self) -> i32 {
        self.max
    }

    /// Sets the range and clamps the value, silently.
    pub fn set_range(&mut self, min: i32, max: i32) {
        self.min = min.min(max);
        self.max = max.max(min);
        self.set_value(self.value);
    }

    /// Sets the value, clamped, without sending a message. The edit text follows.
    pub fn set_value(&mut self, value: i32) {
        self.value = value.clamp(self.min, self.max);
        if self.pressed.is_none() {
            let text = self.value.to_string();
            if self.edit.text() != text {
                self.edit.set_text(text);
            }
        }
    }

    /// The edit field's area, in widget coordinates. The up-down buddy sits to its right,
    /// outside the field's sunken border, as in the real control.
    fn field(&self) -> Rect {
        Rect::new(
            0,
            0,
            (self.base.size().width - BUDDY).max(1),
            self.base.size().height,
        )
    }

    /// The buddy's column: flush with the widget's top and right edges, one row short of
    /// its bottom (the edit's bottom border runs under it).
    fn buddy(&self) -> Rect {
        Rect::new(
            self.base.size().width - BUDDY,
            0,
            BUDDY,
            (self.base.size().height - 1).max(1),
        )
    }

    /// The two arrow buttons, in widget coordinates.
    fn arrows(&self) -> (Rect, Rect) {
        let buddy = self.buddy();
        let top = buddy.height / 2;
        (
            Rect::new(buddy.x, buddy.y, buddy.width, top),
            Rect::new(buddy.x, buddy.y + top, buddy.width, buddy.height - top),
        )
    }

    fn arrow_at(&self, point: Point) -> Option<Arrow> {
        let (up, down) = self.arrows();
        if up.contains(point) {
            Some(Arrow::Up)
        } else if down.contains(point) {
            Some(Arrow::Down)
        } else {
            None
        }
    }

    /// Parses the edit text, clamps it, and reports whether it parsed and changed.
    fn take_text(&mut self) -> TextCommit {
        let Ok(value) = self.edit.text().trim().parse::<i32>() else {
            return TextCommit::Invalid;
        };
        let value = value.clamp(self.min, self.max);
        if value == self.value {
            return TextCommit::Unchanged;
        }
        self.value = value;
        TextCommit::Changed
    }

    /// Commits the typed text before stepping, so `12` then Up gives `13`. Invalid text
    /// stays in the field so the user can correct it (or Esc restores the last value).
    fn commit_text(&mut self) -> TextCommit {
        let result = self.take_text();
        if result != TextCommit::Invalid {
            self.edit.set_text(self.value.to_string());
            self.edit.select_all();
        }
        result
    }

    /// Steps by `delta`, clamped, and reports the new value when it changed.
    fn step_by(&mut self, delta: i32, cx: &mut EventCx<'_, M>) -> bool {
        let typed = matches!(self.commit_text(), TextCommit::Changed);
        let target = self.value.saturating_add(delta).clamp(self.min, self.max);
        if target == self.value {
            if typed {
                self.report(cx);
            }
            return typed;
        }
        self.value = target;
        self.edit.set_text(self.value.to_string());
        self.edit.select_all();
        self.report(cx);
        true
    }

    fn report(&mut self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_change {
            cx.emit(message(self.value));
        }
        cx.request_redraw();
    }

    fn notify_text(&mut self, before: &str, cx: &mut EventCx<'_, M>) {
        if self.edit.text() != before
            && let Some(message) = &self.on_text
        {
            cx.emit(message(self.edit.text().to_owned()));
        }
    }

    fn set_hover(&mut self, hovered: Option<Arrow>, cx: &mut EventCx<'_, M>) {
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.request_redraw();
        }
    }
}

impl<M: 'static> Default for SpinEdit<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for SpinEdit<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::SpinButton,
            name: String::new(),
            value: Some(self.edit.text().to_owned()),
            checked: None,
            description: None,
        }
    }

    fn a11y_set_value(&mut self, value: &str, cx: &mut EventCx<'_, M>) -> bool {
        let Ok(value) = value.trim().parse::<i32>() else {
            return false;
        };
        let value = value.clamp(self.min, self.max);
        if value == self.value {
            return true;
        }
        self.value = value;
        self.edit.set_text(self.value.to_string());
        self.edit.select_all();
        self.report(cx);
        true
    }

    fn commit_pending_edit(&mut self, cx: &mut EventCx<'_, M>) -> bool {
        let selection = self.edit.selection();
        let result = self.take_text();
        if result == TextCommit::Invalid {
            return false;
        }
        let text = self.value.to_string();
        if self.edit.text() != text {
            self.edit.set_text(text);
            self.edit.set_selection(selection.0, selection.1);
        }
        if result == TextCommit::Changed {
            self.report(cx);
        }
        cx.request_redraw();
        true
    }

    fn edit_action_enabled(&self, action: EditAction, clipboard: bool) -> bool {
        <Edit<M> as WidgetImpl<M>>::edit_action_enabled(&self.edit, action, clipboard)
    }

    fn edit_action(&mut self, action: EditAction, cx: &mut EventCx<'_, M>) -> bool {
        let before = self.edit.text().to_owned();
        let handled = <Edit<M> as WidgetImpl<M>>::edit_action(&mut self.edit, action, cx);
        if handled {
            self.notify_text(&before, cx);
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
            all_keys: false,
            enter: true,
            tabs: false,
        }
    }

    fn has_caret(&self) -> bool {
        true
    }

    fn caret(&self) -> Option<Rect> {
        <Edit<M> as WidgetImpl<M>>::caret(&self.edit)
            .map(|caret| caret.translate(self.field().origin()))
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        if self.arrow_at(point).is_some() {
            crate::widget::Cursor::Arrow
        } else {
            crate::widget::Cursor::Text
        }
    }

    /// The height follows the font, as an edit box's does.
    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        Some(Size::new(
            self.base.size().width,
            measure(font, "", style).height + 8,
        ))
    }

    fn preferred_size_themed(
        &self,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &crate::theme::ThemeMetrics,
    ) -> Option<Size> {
        if metrics.edit_height > 0 {
            return Some(Size::new(self.base.size().width, metrics.edit_height));
        }
        self.preferred_size(font, style)
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let s = cx.scheme;
        let enabled = self.base.enabled;
        let part = if enabled {
            "Edit.Field.Normal"
        } else {
            "Edit.Field.Disabled"
        };
        // Themed fields are one 2-D part over the whole control, with the buddy inside the
        // same frame (the XP/Vista art was measured that way). Classic draws the edit's
        // sunken border around the field only and the buddy flush at the right.
        let themed = cx.nine_slice_named(part, rect);
        let (field, up, down) = if themed {
            let size = self.base.size();
            let field = Rect::new(
                BORDER,
                BORDER,
                (size.width - 2 * BORDER - BUDDY).max(1),
                (size.height - 2 * BORDER).max(1),
            );
            let buddy = Rect::new(
                size.width - BORDER - BUDDY,
                BORDER,
                BUDDY,
                (size.height - 2 * BORDER).max(1),
            );
            let top = buddy.height / 2;
            (
                field,
                Rect::new(buddy.x, buddy.y, buddy.width, top),
                Rect::new(buddy.x, buddy.y + top, buddy.width, buddy.height - top),
            )
        } else {
            let field = self.field();
            let absolute = field.translate(rect.origin());
            cx.list()
                .fill_rect(absolute, if enabled { s.window } else { s.button_face });
            cx.edge(absolute, Edge::Sunken);
            let (up, down) = self.arrows();
            (field, up, down)
        };
        let field = field.translate(rect.origin());
        let old = cx.rect;
        cx.rect = if themed { field } else { field.inset(BORDER) };
        <Edit<M> as WidgetImpl<M>>::paint(&self.edit, cx);
        cx.rect = old;
        for (arrow, box_rect) in [(Arrow::Up, up), (Arrow::Down, down)] {
            let box_rect = box_rect.translate(rect.origin());
            let pressed = self.pressed == Some(arrow);
            let hot = self.hovered == Some(arrow);
            let state = if !enabled {
                "Disabled"
            } else if pressed {
                "Pressed"
            } else if hot {
                "Hot"
            } else {
                "Normal"
            };
            let name = match (arrow, state) {
                (Arrow::Up, "Disabled") => "Spin.Up.Disabled",
                (Arrow::Up, "Pressed") => "Spin.Up.Pressed",
                (Arrow::Up, "Hot") => "Spin.Up.Hot",
                (Arrow::Up, _) => "Spin.Up.Normal",
                (Arrow::Down, "Disabled") => "Spin.Down.Disabled",
                (Arrow::Down, "Pressed") => "Spin.Down.Pressed",
                (Arrow::Down, "Hot") => "Spin.Down.Hot",
                (Arrow::Down, _) => "Spin.Down.Normal",
            };
            if !cx.nine_slice_named(name, box_rect) {
                paint_spin_button(cx, box_rect, arrow, pressed, enabled);
            }
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let arrow = event
            .inside
            .then(|| self.arrow_at(event.position))
            .flatten();
        self.set_hover(arrow, cx);
        match event.kind {
            PointerKind::Down => {
                if let Some(arrow) = arrow {
                    self.pressed = Some(arrow);
                    self.pressed_at = event.position;
                    self.step_by(
                        match arrow {
                            Arrow::Up => self.step,
                            Arrow::Down => -self.step,
                        },
                        cx,
                    );
                    cx.set_timer(REPEAT_DELAY);
                    cx.request_redraw();
                    return;
                }
                let mut local = event;
                local.position = event.position - self.field().origin();
                let before = self.edit.text().to_owned();
                <Edit<M> as WidgetImpl<M>>::pointer(&mut self.edit, local, cx);
                self.notify_text(&before, cx);
                if self.edit.text() != before {
                    cx.request_redraw();
                }
                cx.request_redraw();
            }
            PointerKind::Move => {
                if self.pressed.is_some() {
                    self.pressed_at = event.position;
                }
            }
            PointerKind::Up => {
                if self.pressed.take().is_some() {
                    cx.stop_timer();
                    cx.request_redraw();
                }
            }
            PointerKind::Enter | PointerKind::Leave => {}
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(arrow) = self.pressed else {
            return;
        };
        cx.set_timer(REPEAT_INTERVAL);
        // A held arrow pauses while the pointer is off it, as a scroll bar's does.
        if self.arrow_at(self.pressed_at) == Some(arrow) {
            let delta = match arrow {
                Arrow::Up => self.step,
                Arrow::Down => -self.step,
            };
            self.step_by(delta, cx);
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        let before = self.edit.text().to_owned();
        <Edit<M> as WidgetImpl<M>>::text(&mut self.edit, text, cx);
        self.notify_text(&before, cx);
        cx.request_redraw();
    }

    fn preedit(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        <Edit<M> as WidgetImpl<M>>::preedit(&mut self.edit, text, cx);
        cx.request_redraw();
    }

    fn paste(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        let before = self.edit.text().to_owned();
        <Edit<M> as WidgetImpl<M>>::paste(&mut self.edit, text, cx);
        self.notify_text(&before, cx);
        cx.request_redraw();
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        let m = event.modifiers;
        if m.alt {
            return false;
        }
        match event.key {
            Key::Up => self.step_by(self.step, cx),
            Key::Down => self.step_by(-self.step, cx),
            Key::PageUp => self.step_by(self.page, cx),
            Key::PageDown => self.step_by(-self.page, cx),
            Key::Enter => {
                let before = self.edit.text().to_owned();
                if self.commit_text() == TextCommit::Changed {
                    self.report(cx);
                } else {
                    self.notify_text(&before, cx);
                }
                cx.request_redraw();
                true
            }
            Key::Escape => {
                // Esc reverts uncommitted typed text; with nothing to revert it declines the
                // key so the form's on_key handler and cancel button still see it.
                let committed = self.value.to_string();
                if self.edit.text() == committed {
                    return false;
                }
                let before = self.edit.text().to_owned();
                self.edit.set_text(committed);
                self.notify_text(&before, cx);
                cx.request_redraw();
                true
            }
            _ => {
                let before = self.edit.text().to_owned();
                let handled = <Edit<M> as WidgetImpl<M>>::key(&mut self.edit, event, cx);
                self.notify_text(&before, cx);
                if self.edit.text() != before {
                    cx.request_redraw();
                }
                handled
            }
        }
    }

    fn focus(&mut self, focused: bool, select: bool, cx: &mut EventCx<'_, M>) {
        if focused {
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.edit, true, select, cx);
        } else {
            // Leaving the control commits and clamps valid typed text, as Win32's spin edit
            // does; invalid text stays visible for correction.
            let result = self.take_text();
            if result != TextCommit::Invalid {
                self.edit.set_text(self.value.to_string());
            }
            <Edit<M> as WidgetImpl<M>>::focus(&mut self.edit, false, false, cx);
            if result == TextCommit::Changed {
                self.report(cx);
            }
        }
        cx.request_redraw();
    }
}

/// The up-down buddy's arrow glyphs, measured on the XP classic Date and Time dialog: a
/// 3-pixel-wide, 2-row triangle, half the size of a scroll bar's.
const UP_SMALL: [&str; 2] = [".#.", "###"];
const DOWN_SMALL: [&str; 2] = ["###", ".#."];

/// One of the spin buttons: a raised face with a one-pixel face margin, a white highlight
/// inside it and a two-pixel dark shadow on the right and bottom, as measured in the VM's
/// year field.
pub(crate) fn paint_spin_button(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    arrow: Arrow,
    pressed: bool,
    enabled: bool,
) {
    use crate::theme::classic::ring;
    let s = cx.scheme;
    let list = cx.list();
    list.fill_rect(rect, s.button_face);
    if pressed {
        ring(list, rect, [s.button_dark_shadow, s.button_highlight]);
        ring(list, rect.inset(1), [s.button_shadow, s.button_face]);
    } else {
        ring(list, rect, [s.button_face, s.button_dark_shadow]);
        ring(list, rect.inset(1), [s.button_highlight, s.button_shadow]);
    }
    let glyph = match arrow {
        Arrow::Up => &UP_SMALL[..],
        Arrow::Down => &DOWN_SMALL[..],
    };
    let mut origin = Point::new(
        rect.x + (rect.width - 3) / 2,
        rect.y + (rect.height - 2) / 2,
    );
    if pressed {
        origin = origin + Point::new(1, 1);
    }
    if enabled {
        list.pattern(origin, glyph, s.button_text);
    } else {
        list.pattern(origin + Point::new(1, 1), glyph, s.button_highlight);
        list.pattern(origin, glyph, s.button_shadow);
    }
}

impl<M: 'static> Widget<M> for SpinEdit<M> {}
