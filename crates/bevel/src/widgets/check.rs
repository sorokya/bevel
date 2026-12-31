//! Check boxes and radio buttons (Win32 `BS_AUTOCHECKBOX`, `BS_AUTO3STATE` and
//! `BS_AUTORADIOBUTTON`; VCL's `TCheckBox` and `TRadioButton`).

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    paint::PaintCx,
    text::{Font, TextStyle, measure, mnemonic_char, parse_mnemonic},
    theme::{Edge, Scheme},
    widget::{
        Accessible, Base, EventCx, Mnemonic, Notify, PointerEvent, PointerKind, Role, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::button::text_focus_rect,
};

/// The state of a check box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CheckState {
    /// Off.
    #[default]
    Unchecked,
    /// On.
    Checked,
    /// Neither: some of what the box stands for is on (`BST_INDETERMINATE`).
    Grayed,
}

/// The size of the check box square.
const BOX: i32 = 13;
/// Where the caption's text cell starts, from the left edge. Measured on Windows 98: the
/// focus rectangle starts 4 pixels after the box and the first letter 6 after it.
const TEXT_X: i32 = BOX + 5;

/// Mouse and Space handling shared by check boxes and radio buttons: pushed while the button
/// or Space is held over the widget, clicked on release.
#[derive(Debug, Clone, Default)]
struct Press {
    held: bool,
    space: bool,
    pushed: bool,
    /// The pointer is over the button: its XP hot look.
    hovered: bool,
}

impl Press {
    /// Returns whether the event completes a click.
    fn pointer<M>(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) -> bool {
        let mut click = false;
        let pushed = match event.kind {
            PointerKind::Down => {
                self.held = true;
                true
            }
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave => {
                (self.held && event.inside) || self.space
            }
            PointerKind::Up => {
                click = self.held && event.inside;
                self.held = false;
                self.space
            }
        };
        self.set(pushed, cx);
        self.set_hovered(event.inside, cx);
        click
    }

    /// Returns `Some(click)` if the key was Space.
    fn key<M>(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> Option<bool> {
        if event.key != Key::Space {
            return None;
        }
        if event.pressed {
            if !event.repeat {
                self.space = true;
                self.set(true, cx);
            }
            Some(false)
        } else if self.space {
            self.space = false;
            self.set(self.held, cx);
            Some(!self.held)
        } else {
            Some(false)
        }
    }

    fn blur<M>(&mut self, cx: &mut EventCx<'_, M>) {
        self.space = false;
        self.set(self.held, cx);
    }

    fn set<M>(&mut self, pushed: bool, cx: &mut EventCx<'_, M>) {
        if pushed != self.pushed {
            self.pushed = pushed;
            cx.request_redraw();
        }
    }

    fn set_hovered<M>(&mut self, hovered: bool, cx: &mut EventCx<'_, M>) {
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.request_redraw();
        }
    }
}

/// A box the user checks and unchecks (VCL's `TCheckBox`). A `&` in the caption underlines
/// the next character.
pub struct CheckBox<M> {
    base: Base,
    caption: String,
    state: CheckState,
    allow_grayed: bool,
    on_change: Option<Box<dyn Fn(bool) -> M>>,
    on_state: Option<Box<dyn Fn(CheckState) -> M>>,
    press: Press,
}

impl<M> std::fmt::Debug for CheckBox<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckBox")
            .field("base", &self.base)
            .field("caption", &self.caption)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> CheckBox<M> {
    /// A 97×17 check box, VCL's default size.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{CheckBox, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(CheckBox::new("&Word wrap").checked(true));
    /// # }
    /// ```
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base::with_size(97, 17),
            caption: caption.into(),
            state: CheckState::Unchecked,
            allow_grayed: false,
            on_change: None,
            on_state: None,
            press: Press::default(),
        }
    }

    common_widget_methods!();

    /// Starts checked or not.
    pub fn checked(mut self, checked: bool) -> Self {
        self.set_checked(checked);
        self
    }

    /// Starts the box in `state`.
    pub fn state(mut self, state: CheckState) -> Self {
        self.state = state;
        self
    }

    /// Lets clicks cycle through the grayed state too: unchecked, grayed, checked.
    pub fn allow_grayed(mut self, allow: bool) -> Self {
        self.allow_grayed = allow;
        self
    }

    /// Sends `message(checked)` when the user changes the box. A grayed box counts as
    /// unchecked; use [`CheckBox::on_state`] to tell them apart.
    pub fn on_change(mut self, message: impl Fn(bool) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message(state)` when the user changes the box.
    pub fn on_state(mut self, message: impl Fn(CheckState) -> M + 'static) -> Self {
        self.on_state = Some(Box::new(message));
        self
    }

    /// The caption, with its `&` accelerator marker.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Sets the caption without sending a message.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    /// Whether the control is checked.
    pub fn is_checked(&self) -> bool {
        self.state == CheckState::Checked
    }

    /// The box's three-way state.
    pub fn check_state(&self) -> CheckState {
        self.state
    }

    /// Changes the box without sending a message.
    pub fn set_checked(&mut self, checked: bool) {
        self.state = if checked {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        };
    }

    /// Changes the box without sending a message.
    pub fn set_state(&mut self, state: CheckState) {
        self.state = state;
    }

    /// Advances the state as a click does (VCL's `Toggle`) and reports it.
    fn toggle(&mut self, cx: &mut EventCx<'_, M>) {
        self.state = match self.state {
            CheckState::Unchecked if self.allow_grayed => CheckState::Grayed,
            CheckState::Unchecked | CheckState::Grayed => CheckState::Checked,
            CheckState::Checked => CheckState::Unchecked,
        };
        if let Some(message) = &self.on_change {
            cx.emit(message(self.state == CheckState::Checked));
        }
        if let Some(message) = &self.on_state {
            cx.emit(message(self.state));
        }
        cx.request_redraw();
    }
}

impl<M: 'static> WidgetImpl<M> for CheckBox<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::CheckBox,
            name: parse_mnemonic(&self.caption).0,
            value: None,
            checked: Some(self.state),
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn mnemonic(&self) -> Option<(char, Mnemonic)> {
        mnemonic_char(&self.caption).map(|c| (c, Mnemonic::Click))
    }

    fn activate(&mut self, cx: &mut EventCx<'_, M>) {
        self.toggle(cx);
    }

    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        Some(caption_size(&self.caption, font, style))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let box_rect = Rect::new(rect.x, rect.y + (rect.height - BOX) / 2, BOX, BOX);
        paint_check_box(
            cx,
            box_rect,
            self.state,
            self.press.pushed,
            self.press.hovered,
            self.base.enabled,
        );
        paint_caption(
            cx,
            &self.caption,
            self.base.enabled,
            part_state(
                self.state == CheckState::Checked,
                self.press.pushed,
                self.press.hovered,
                self.base.enabled,
            ),
        );
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if self.press.pointer(event, cx) {
            self.toggle(cx);
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        match self.press.key(event, cx) {
            Some(click) => {
                if click {
                    self.toggle(cx);
                }
                true
            }
            None => false,
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        if !focused {
            self.press.blur(cx);
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for CheckBox<M> {}

/// One of a set of mutually exclusive options (VCL's `TRadioButton`). Checking one unchecks
/// the other radio buttons with the same parent, so put each set in its own
/// [`GroupBox`](crate::widgets::GroupBox) or [`Panel`](crate::widgets::Panel).
pub struct RadioButton<M> {
    base: Base,
    caption: String,
    checked: bool,
    on_select: Option<Box<dyn Fn() -> M>>,
    press: Press,
    /// `set_checked(true)` was called: uncheck the siblings at the next update.
    pending: bool,
}

impl<M> std::fmt::Debug for RadioButton<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RadioButton")
            .field("base", &self.base)
            .field("caption", &self.caption)
            .field("checked", &self.checked)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> RadioButton<M> {
    /// A 113×17 radio button, VCL's default size.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{RadioButton, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(RadioButton::new("&Small").checked(true));
    /// # }
    /// ```
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base::with_size(113, 17),
            caption: caption.into(),
            checked: false,
            on_select: None,
            press: Press::default(),
            pending: false,
        }
    }

    common_widget_methods!();

    /// Starts checked or not.
    pub fn checked(mut self, checked: bool) -> Self {
        self.set_checked(checked);
        self
    }

    /// Sends `message` when the user checks this radio button.
    pub fn on_select(mut self, message: M) -> Self
    where
        M: Clone,
    {
        self.on_select = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when the user checks this radio button.
    pub fn on_select_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_select = Some(Box::new(message));
        self
    }

    /// The caption, with its `&` accelerator marker.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Sets the caption without sending a message.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    /// Whether the control is checked.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Checks or unchecks the radio button without sending a message. Checking it unchecks
    /// its siblings, as in VCL.
    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
        self.pending = checked;
    }

    fn select(&mut self, cx: &mut EventCx<'_, M>) {
        if self.checked {
            return;
        }
        self.checked = true;
        cx.notify = Some(Notify::RadioChecked);
        if let Some(message) = &self.on_select {
            cx.emit(message());
        }
        cx.request_redraw();
    }
}

impl<M: 'static> WidgetImpl<M> for RadioButton<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::RadioButton,
            name: parse_mnemonic(&self.caption).0,
            value: None,
            checked: Some(if self.checked {
                CheckState::Checked
            } else {
                CheckState::Unchecked
            }),
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn mnemonic(&self) -> Option<(char, Mnemonic)> {
        mnemonic_char(&self.caption).map(|c| (c, Mnemonic::Click))
    }

    fn activate(&mut self, cx: &mut EventCx<'_, M>) {
        self.select(cx);
    }

    fn radio_checked(&self) -> Option<bool> {
        Some(self.checked)
    }

    fn set_radio_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    fn take_notify(&mut self) -> Option<Notify> {
        std::mem::take(&mut self.pending).then_some(Notify::RadioChecked)
    }

    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        Some(caption_size(&self.caption, font, style))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        // The circle sits in a 13-pixel cell, like the check box square.
        let origin = Point::new(rect.x, rect.y + (rect.height - BOX) / 2);
        paint_radio(
            cx,
            origin,
            self.checked,
            self.press.pushed,
            self.press.hovered,
            self.base.enabled,
        );
        paint_caption(
            cx,
            &self.caption,
            self.base.enabled,
            radio_part_state(
                self.checked,
                self.press.pushed,
                self.press.hovered,
                self.base.enabled,
            ),
        );
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if self.press.pointer(event, cx) {
            self.select(cx);
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        match self.press.key(event, cx) {
            Some(click) => {
                if click {
                    self.select(cx);
                }
                true
            }
            None => false,
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        if !focused {
            self.press.blur(cx);
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for RadioButton<M> {}

/// The size AutoSize gives a check box or radio button: the box, the gap and the caption,
/// with room for the focus rectangle.
fn caption_size(caption: &str, font: Option<&Font>, style: TextStyle) -> Size {
    let text = measure(font, &parse_mnemonic(caption).0, style);
    Size::new(TEXT_X + text.width + 2, (text.height + 4).max(BOX))
}

/// The combined state name of a check box or radio part.
fn part_state(checked: bool, pushed: bool, hovered: bool, enabled: bool) -> &'static str {
    let checked = if checked { "Checked" } else { "Unchecked" };
    let state = if !enabled {
        "Disabled"
    } else if pushed {
        "Pressed"
    } else if hovered {
        "Hot"
    } else {
        "Normal"
    };
    match (checked, state) {
        ("Checked", "Disabled") => "Button.CheckBox.CheckedDisabled",
        ("Checked", "Pressed") => "Button.CheckBox.CheckedPressed",
        ("Checked", "Hot") => "Button.CheckBox.CheckedHot",
        ("Checked", _) => "Button.CheckBox.CheckedNormal",
        ("Unchecked", "Disabled") => "Button.CheckBox.UncheckedDisabled",
        ("Unchecked", "Pressed") => "Button.CheckBox.UncheckedPressed",
        ("Unchecked", "Hot") => "Button.CheckBox.UncheckedHot",
        _ => "Button.CheckBox.UncheckedNormal",
    }
}

fn radio_part_state(checked: bool, pushed: bool, hovered: bool, enabled: bool) -> &'static str {
    let checked = if checked { "Checked" } else { "Unchecked" };
    let state = if !enabled {
        "Disabled"
    } else if pushed {
        "Pressed"
    } else if hovered {
        "Hot"
    } else {
        "Normal"
    };
    match (checked, state) {
        ("Checked", "Disabled") => "Button.RadioButton.CheckedDisabled",
        ("Checked", "Pressed") => "Button.RadioButton.CheckedPressed",
        ("Checked", "Hot") => "Button.RadioButton.CheckedHot",
        ("Checked", _) => "Button.RadioButton.CheckedNormal",
        ("Unchecked", "Disabled") => "Button.RadioButton.UncheckedDisabled",
        ("Unchecked", "Pressed") => "Button.RadioButton.UncheckedPressed",
        ("Unchecked", "Hot") => "Button.RadioButton.UncheckedHot",
        _ => "Button.RadioButton.UncheckedNormal",
    }
}

/// Draws the caption right of the box, vertically centered, with the focus rectangle
/// around it.
fn paint_caption(cx: &mut PaintCx<'_>, caption: &str, enabled: bool, part_name: &str) {
    let rect = cx.rect;
    let (text, underline) = parse_mnemonic(caption);
    let themed = cx.part_named(part_name).is_some();
    let text_x = if themed {
        rect.x + cx.content_margins_named(part_name).left.max(0)
    } else {
        rect.x + TEXT_X
    };
    let size = cx.measure(&text, cx.ui_style());
    // Classic Windows places a 17 px check box's 13 px text cell one pixel above the box's
    // center. Themed check boxes keep the cell centered: measured on the XP VM, the box and
    // the caption's glyph cells share the same rows (the dotted focus rectangle is the thing
    // one pixel above them). The horizontal gap comes from the part's content margin.
    let y = if themed {
        rect.y + (rect.height - size.height) / 2
    } else {
        rect.y + (rect.height - size.height - 1).max(0) / 2
    };
    let origin = Point::new(text_x, y);
    let color = cx.text_color_named(part_name, cx.scheme.button_text);
    if themed {
        cx.text(origin, &text, color, cx.ui_style(), underline);
    } else {
        cx.caption_text(origin, &text, color, enabled, underline);
    }
    if cx.focused && !text.is_empty() {
        cx.focus_rect(text_focus_rect(origin, size));
    }
}

/// Draws a 13×13 check box square for a widget that embeds one (the date picker's
/// `DTS_SHOWNONE` box), with the same art as a [`CheckBox`].
pub(crate) fn paint_embedded_check(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    state: CheckState,
    hovered: bool,
    enabled: bool,
) {
    paint_check_box(cx, rect, state, false, hovered, enabled);
}

/// Draws a 13×13 check box square: a sunken edge around a white well, with the check mark.
fn paint_check_box(
    cx: &mut PaintCx<'_>,
    rect: Rect,
    state: CheckState,
    pushed: bool,
    hovered: bool,
    enabled: bool,
) {
    let s = cx.scheme;
    let name = part_state(state == CheckState::Checked, pushed, hovered, enabled);
    if cx.nine_slice_named(name, rect) {
        if state == CheckState::Grayed {
            // No XP indeterminate art in the reference set: a small dither in the text color.
            let inner = rect.inset(2);
            let color = cx.text_color_named(name, s.gray_text);
            let list = cx.list();
            for y in inner.y..inner.bottom() {
                let mut x = inner.x + (y + inner.x).rem_euclid(2);
                while x < inner.right() {
                    list.fill_rect(Rect::new(x, y, 1, 1), color);
                    x += 2;
                }
            }
        }
        return;
    }
    let inner = rect.inset(2);
    let (well, mark) = match (enabled, state) {
        (false, _) => (s.button_face, s.gray_text),
        (true, CheckState::Grayed) => (s.button_face, s.button_shadow),
        (true, _) if pushed => (s.button_face, s.window_text),
        (true, _) => (s.window, s.window_text),
    };
    let grayed_well = enabled && state == CheckState::Grayed && !pushed;
    let list = cx.list();
    list.fill_rect(inner, well);
    if grayed_well {
        // A 50% dither of the face and highlight colors, as Win32 draws indeterminate boxes.
        dither(list, inner, s);
    }
    cx.edge(rect, Edge::Sunken);
    if state != CheckState::Unchecked {
        cx.list()
            .pattern(inner.origin() + Point::new(1, 1), &CHECK, mark);
    }
}

/// The check mark, 7×7.
const CHECK: [&str; 7] = [
    "......#", ".....##", "#...###", "##.###.", "#####..", ".###...", "..#....",
];

fn dither(list: &mut crate::render::DrawList, rect: Rect, s: &Scheme) {
    for y in rect.y..rect.bottom() {
        let mut x = rect.x + (y + rect.x).rem_euclid(2);
        while x < rect.right() {
            list.fill_rect(Rect::new(x, y, 1, 1), s.button_highlight);
            x += 2;
        }
    }
}

/// The radio button circle, 12×12. `S` shadow, `D` dark shadow, `H` highlight, `L` light,
/// `W` the well: the outer ring is gray at the top left and white at the bottom right, the
/// inner ring black and light gray, like the 3D edge of a check box bent into a circle.
const RADIO: [&str; 12] = [
    "....SSSS....",
    "..SSDDDDSS..",
    ".SDDWWWWDLH.",
    ".SDWWWWWWLH.",
    "SDWWWWWWWWLH",
    "SDWWWWWWWWLH",
    "SDWWWWWWWWLH",
    "SDWWWWWWWWLH",
    ".SDWWWWWWLH.",
    ".SLLWWWWLLH.",
    "..HHLLLLHH..",
    "....HHHH....",
];

/// The dot of a checked radio button, 4×4, centered in the circle.
const DOT: [&str; 4] = [".##.", "####", "####", ".##."];

fn paint_radio(
    cx: &mut PaintCx<'_>,
    origin: Point,
    checked: bool,
    pushed: bool,
    hovered: bool,
    enabled: bool,
) {
    let rect = Rect::from_origin_size(origin, Size::new(BOX, BOX));
    let name = radio_part_state(checked, pushed, hovered, enabled);
    if cx.nine_slice_named(name, rect) {
        return;
    }
    let s = cx.scheme;
    let well = if enabled && !pushed {
        s.window
    } else {
        s.button_face
    };
    let dot = if enabled { s.window_text } else { s.gray_text };
    let palette: [(u8, Color); 5] = [
        (b'S', s.button_shadow),
        (b'D', s.button_dark_shadow),
        (b'H', s.button_highlight),
        (b'L', s.button_light),
        (b'W', well),
    ];
    let list = cx.list();
    for (key, color) in palette {
        let rows: Vec<String> = RADIO
            .iter()
            .map(|row| {
                row.bytes()
                    .map(|b| if b == key { '#' } else { '.' })
                    .collect()
            })
            .collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        list.pattern(origin, &rows, color);
    }
    if checked {
        list.pattern(origin + Point::new(4, 4), &DOT, dot);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;
    use crate::input::Modifiers;

    fn click<W: WidgetImpl<u8>>(widget: &mut W) -> (Vec<u8>, Option<Notify>) {
        let mut queue = VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        for kind in [PointerKind::Down, PointerKind::Up] {
            let event = PointerEvent {
                kind,
                position: Point::new(3, 3),
                inside: true,
                clicks: 1,
                shift: false,
                ctrl: false,
                alt: false,
                logo: false,
                button: crate::input::MouseButton::Left,
            };
            widget.pointer(event, &mut cx);
        }
        let notify = cx.notify;
        (queue.into(), notify)
    }

    #[test]
    fn clicking_toggles_and_reports() {
        let mut check = CheckBox::new("Bold").on_change(u8::from);
        assert_eq!(click(&mut check).0, vec![1]);
        assert!(check.is_checked());
        assert_eq!(click(&mut check).0, vec![0]);
        assert!(!check.is_checked());
    }

    #[test]
    fn grayed_comes_between_unchecked_and_checked() {
        let mut check = CheckBox::new("Mixed")
            .allow_grayed(true)
            .on_state(|state| state as u8);
        let states: Vec<CheckState> = (0..3)
            .map(|_| {
                click(&mut check);
                check.check_state()
            })
            .collect();
        assert_eq!(
            states,
            [
                CheckState::Grayed,
                CheckState::Checked,
                CheckState::Unchecked
            ]
        );
    }

    #[test]
    fn space_toggles_on_release() {
        let mut check = CheckBox::<u8>::new("Bold");
        let mut queue = VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        let press = KeyEvent::press(Key::Space, Modifiers::NONE);
        assert!(check.key(&press, &mut cx));
        assert!(!check.is_checked());
        assert!(check.key(&press.release(), &mut cx));
        assert!(check.is_checked());
    }

    #[test]
    fn radio_buttons_report_only_when_they_become_checked() {
        let mut radio = RadioButton::new("Red").on_select(5);
        assert_eq!(click(&mut radio), (vec![5], Some(Notify::RadioChecked)));
        assert_eq!(click(&mut radio), (vec![], None));
    }

    #[test]
    fn the_radio_pattern_is_a_closed_circle() {
        for row in RADIO {
            assert_eq!(row.len(), 12);
        }
        // Symmetric shape: the same cells are painted when mirrored.
        for (y, row) in RADIO.iter().enumerate() {
            let mirrored = RADIO[RADIO.len() - 1 - y];
            let shape = |r: &str| r.bytes().map(|b| b != b'.').collect::<Vec<_>>();
            let mut flipped = shape(mirrored);
            flipped.reverse();
            assert_eq!(shape(row), flipped, "row {y}");
        }
    }
}
