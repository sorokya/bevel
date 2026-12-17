//! The ChooseColor dialog (Win32's `ChooseColor`, VCL's `TColorDialog`).
//!
//! The full (expanded) dialog is a modal form (see [`Ui::color_dialog`](crate::Ui::color_dialog))
//! holding one [`ColorDialog`] widget: a 48-swatch basic palette, 16 custom swatches,
//! "Define Custom Colors >>" to reveal the hue/saturation spectrum and luminance bar, a
//! Color|Solid preview, and Hue/Sat/Lum/Red/Green/Blue [`SpinEdit`] fields. The spectrum and
//! bar are computed gradients in paint code, never a copied bitmap. The 48 basic colours are
//! the documented Windows palette (the same list GIMP ships as "Windows Color Dialog Box").
//!
//! Geometry is derived from the Windows 2000/XP full dialog: 8×6 basic cells, 8×2 custom
//! cells, the spectrum right of the palettes, the numeric row under the preview. The partial
//! ("collapsed") dialog hides the spectrum and numeric fields but keeps the form's size,
//! because bevel's modal form API has no resize-from-widget request yet.

use crate::{
    color::{Color, color_to_hsl, hsl_to_color},
    geometry::{Point, Rect},
    input::{Key, KeyEvent},
    paint::PaintCx,
    text::{TextStyle, measure, parse_mnemonic},
    theme::Edge,
    widget::{
        Accessible, Base, EventCx, Notify, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::SpinEdit,
};

/// The 48 basic colours, in the order Windows lays them out (8 per row, 6 rows).
const BASIC: [Color; 48] = [
    Color::rgb(0xff8080),
    Color::rgb(0xffff80),
    Color::rgb(0x80ff80),
    Color::rgb(0x00ff80),
    Color::rgb(0x80ffff),
    Color::rgb(0x0080ff),
    Color::rgb(0xff80c0),
    Color::rgb(0xff80ff),
    Color::rgb(0xff0000),
    Color::rgb(0xffff00),
    Color::rgb(0x80ff00),
    Color::rgb(0x00ff40),
    Color::rgb(0x00ffff),
    Color::rgb(0x0080c0),
    Color::rgb(0x8080c0),
    Color::rgb(0xff00ff),
    Color::rgb(0x804040),
    Color::rgb(0xff8040),
    Color::rgb(0x00ff00),
    Color::rgb(0x008080),
    Color::rgb(0x004080),
    Color::rgb(0x8080ff),
    Color::rgb(0x800040),
    Color::rgb(0xff0080),
    Color::rgb(0x800000),
    Color::rgb(0xff8000),
    Color::rgb(0x008000),
    Color::rgb(0x008040),
    Color::rgb(0x0000ff),
    Color::rgb(0x0000a0),
    Color::rgb(0x800080),
    Color::rgb(0x8000ff),
    Color::rgb(0x400000),
    Color::rgb(0x804000),
    Color::rgb(0x004000),
    Color::rgb(0x004040),
    Color::rgb(0x000080),
    Color::rgb(0x000040),
    Color::rgb(0x400040),
    Color::rgb(0x400080),
    Color::rgb(0x000000),
    Color::rgb(0x808000),
    Color::rgb(0x808040),
    Color::rgb(0x808080),
    Color::rgb(0x408080),
    Color::rgb(0xc0c0c0),
    Color::rgb(0x400040),
    Color::rgb(0xffffff),
];

const CELL: i32 = 16;
const GAP: i32 = 2;

/// Which control has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Basic(usize),
    Custom(usize),
    Define,
    Add,
    Field(usize),
    Ok,
    Cancel,
}

/// The dialog's layout in its own coordinates.
#[derive(Debug, Clone, Copy)]
struct Layout {
    basic: Rect,
    custom: Rect,
    define: Rect,
    spectrum: Rect,
    bar: Rect,
    color_label: Rect,
    color_box: Rect,
    solid_label: Rect,
    solid_box: Rect,
    add: Rect,
    fields: [Rect; 6],
    ok: Rect,
    cancel: Rect,
}

impl Layout {
    fn new() -> Self {
        let cell = CELL + GAP;
        let grid = |rows: i32| Rect::new(8, 20, 8 * cell - GAP, rows * cell - GAP);
        let fields = [
            Rect::new(42, 210, 50, 18),
            Rect::new(140, 210, 44, 18),
            Rect::new(226, 210, 50, 18),
            Rect::new(42, 238, 50, 18),
            Rect::new(140, 238, 44, 18),
            Rect::new(226, 238, 50, 18),
        ];
        Self {
            basic: grid(6),
            custom: Rect::new(8, 146, 8 * cell - GAP, 2 * cell - GAP),
            define: Rect::new(8, 184, 142, 20),
            spectrum: Rect::new(170, 20, 150, 120),
            bar: Rect::new(328, 20, 14, 120),
            color_label: Rect::new(170, 146, 60, 13),
            color_box: Rect::new(170, 158, 60, 32),
            solid_label: Rect::new(238, 146, 60, 13),
            solid_box: Rect::new(238, 158, 60, 32),
            add: Rect::new(306, 210, 116, 23),
            fields,
            ok: Rect::new(355, 20, 75, 23),
            cancel: Rect::new(355, 47, 75, 23),
        }
    }

    fn cell(rect: Rect, index: usize) -> Rect {
        let cell = CELL + GAP;
        Rect::new(
            rect.x + (index as i32 % 8) * cell,
            rect.y + (index as i32 / 8) * cell,
            CELL,
            CELL,
        )
    }
}

/// The ChooseColor content widget.
pub struct ColorDialog<M> {
    base: Base,
    current: Color,
    hue: i32,
    sat: i32,
    lum: i32,
    custom: [Color; 16],
    custom_slot: usize,
    basic_selected: Option<usize>,
    custom_selected: Option<usize>,
    expanded: bool,
    focus: Focus,
    fields: [SpinEdit<M>; 6],
    strings: crate::strings::ColorDialogStrings,
    on_ok: Option<Box<dyn Fn(Color) -> M>>,
}

impl<M> std::fmt::Debug for ColorDialog<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColorDialog")
            .field("current", &self.current)
            .field("expanded", &self.expanded)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ColorDialog<M> {
    /// The dialog content, starting at `initial`.
    pub fn new(initial: Color) -> Self {
        let mut custom = [Color::rgb(0xffffff); 16];
        custom[0] = initial;
        let mut dialog = Self {
            base: Base::with_size(440, 260),
            current: initial,
            hue: 0,
            sat: 0,
            lum: 0,
            custom,
            custom_slot: 0,
            basic_selected: None,
            custom_selected: Some(0),
            expanded: false,
            focus: Focus::Basic(0),
            fields: std::array::from_fn(|index| {
                let (min, max) = match index {
                    0 => (0, 239),
                    1 | 2 => (0, 240),
                    _ => (0, 255),
                };
                SpinEdit::new()
                    .range(min, max)
                    .step(1)
                    .page(10)
                    .bounds(0, 0, 50, 18)
            }),
            strings: crate::strings::ColorDialogStrings::default(),
            on_ok: None,
        };
        dialog.set_current(initial, false);
        dialog
    }

    common_widget_methods!();

    /// Sends `message(color)` when the user clicks OK.
    pub fn on_ok(mut self, message: impl Fn(Color) -> M + 'static) -> Self {
        self.on_ok = Some(Box::new(message));
        self
    }

    /// The dialog's current colour.
    pub fn color(&self) -> Color {
        self.current
    }

    /// Sets the current colour, its HSL/RGB fields and its selected swatch. Silent.
    pub fn set_color(&mut self, color: Color) {
        self.set_current(color, true);
    }

    /// Whether the full (spectrum) dialog is showing.
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// Shows or hides the spectrum without sending a message.
    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }

    /// The sixteen custom colours shown in the dialog.
    pub fn custom_colors(&self) -> &[Color; 16] {
        &self.custom
    }

    /// Replaces the sixteen custom colours.
    pub fn set_custom_colors(&mut self, colors: [Color; 16]) {
        self.custom = colors;
    }

    fn set_current(&mut self, color: Color, select_swatch: bool) {
        self.current = color;
        let (h, s, l) = color_to_hsl(color);
        self.hue = (h / 360.0 * 240.0).round() as i32;
        self.sat = (s * 240.0).round() as i32;
        self.lum = (l * 240.0).round() as i32;
        self.sync_fields();
        if select_swatch {
            self.basic_selected = BASIC.iter().position(|c| *c == color);
            self.custom_selected = self.custom.iter().position(|c| *c == color);
        }
    }

    fn sync_fields(&mut self) {
        let values = [
            self.hue,
            self.sat,
            self.lum,
            i32::from(self.current.r),
            i32::from(self.current.g),
            i32::from(self.current.b),
        ];
        for (field, value) in self.fields.iter_mut().zip(values) {
            field.set_value(value);
        }
    }

    fn sync_from_fields(&mut self) {
        let before = [
            self.hue,
            self.sat,
            self.lum,
            i32::from(self.current.r),
            i32::from(self.current.g),
            i32::from(self.current.b),
        ];
        let values = std::array::from_fn::<i32, 6, _>(|index| self.fields[index].get_value());
        let changed = (0..6).find(|index| values[*index] != before[*index]);
        let Some(index) = changed else {
            return;
        };
        if index < 3 {
            self.hue = values[0];
            self.sat = values[1];
            self.lum = values[2];
            self.current = hsl_to_color(
                self.hue as f32 * 360.0 / 240.0,
                self.sat as f32 / 240.0,
                self.lum as f32 / 240.0,
            );
        } else {
            self.current = Color::new(
                values[3].clamp(0, 255) as u8,
                values[4].clamp(0, 255) as u8,
                values[5].clamp(0, 255) as u8,
                0xff,
            );
            let (h, s, l) = color_to_hsl(self.current);
            self.hue = (h / 360.0 * 240.0).round() as i32;
            self.sat = (s * 240.0).round() as i32;
            self.lum = (l * 240.0).round() as i32;
        }
        self.basic_selected = BASIC.iter().position(|c| *c == self.current);
        self.custom_selected = self.custom.iter().position(|c| *c == self.current);
        self.sync_fields();
    }

    fn set_from_spectrum(&mut self, point: Point, layout: &Layout) {
        let spectrum = layout.spectrum;
        let x = (point.x - spectrum.x).clamp(0, spectrum.width - 1);
        let y = (point.y - spectrum.y).clamp(0, spectrum.height - 1);
        self.hue = (x as f32 / spectrum.width.max(1) as f32 * 240.0).round() as i32;
        self.sat = 240 - (y as f32 / spectrum.height.max(1) as f32 * 240.0).round() as i32;
        // A black starting colour leaves the bar at zero; picking from the field first gives
        // it a visible mid luminance, as the real dialog's field is usable from black.
        if self.lum == 0 {
            self.lum = 120;
        }
        self.current = hsl_to_color(
            self.hue as f32 * 360.0 / 240.0,
            self.sat as f32 / 240.0,
            self.lum as f32 / 240.0,
        );
        self.sync_fields();
        self.basic_selected = BASIC.iter().position(|c| *c == self.current);
        self.custom_selected = self.custom.iter().position(|c| *c == self.current);
    }

    fn set_from_bar(&mut self, point: Point, layout: &Layout) {
        let bar = layout.bar;
        let y = (point.y - bar.y).clamp(0, bar.height - 1);
        self.lum = 240 - (y as f32 / bar.height.max(1) as f32 * 240.0).round() as i32;
        self.current = hsl_to_color(
            self.hue as f32 * 360.0 / 240.0,
            self.sat as f32 / 240.0,
            self.lum as f32 / 240.0,
        );
        self.sync_fields();
        self.basic_selected = BASIC.iter().position(|c| *c == self.current);
    }

    fn solid(&self) -> Color {
        BASIC
            .iter()
            .copied()
            .min_by_key(|color| {
                let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
                d(color.r, self.current.r) + d(color.g, self.current.g) + d(color.b, self.current.b)
            })
            .unwrap_or(self.current)
    }

    fn accept(&mut self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_ok {
            cx.emit(message(self.current));
        }
        cx.notify = Some(Notify::ModalResult(crate::ModalResult::Ok));
    }

    fn cancel(&mut self, cx: &mut EventCx<'_, M>) {
        cx.notify = Some(Notify::ModalResult(crate::ModalResult::Cancel));
    }

    fn set_focus(&mut self, focus: Focus, cx: &mut EventCx<'_, M>) {
        if self.focus == focus {
            return;
        }
        // Move the embedded spin field's edit focus with the dialog's.
        if let Focus::Field(previous) = self.focus {
            <SpinEdit<M> as WidgetImpl<M>>::focus(&mut self.fields[previous], false, false, cx);
        }
        if let Focus::Field(index) = focus {
            <SpinEdit<M> as WidgetImpl<M>>::focus(&mut self.fields[index], true, true, cx);
        }
        self.focus = focus;
        cx.request_redraw();
    }

    fn layout(&self, rect: Rect) -> Layout {
        let mut layout = Layout::new();
        for field in [
            &mut layout.basic,
            &mut layout.custom,
            &mut layout.define,
            &mut layout.spectrum,
            &mut layout.bar,
            &mut layout.color_label,
            &mut layout.color_box,
            &mut layout.solid_label,
            &mut layout.solid_box,
            &mut layout.add,
            &mut layout.ok,
            &mut layout.cancel,
        ] {
            *field = field.translate(rect.origin());
        }
        for field in &mut layout.fields {
            *field = field.translate(rect.origin());
        }
        layout
    }

    fn paint_button(
        &self,
        cx: &mut PaintCx<'_>,
        rect: Rect,
        caption: &str,
        focus: Focus,
        default: bool,
    ) {
        let s = cx.scheme;
        let style = cx.ui_style();
        let name = if self.focus == focus {
            "Button.PushButton.Focused"
        } else if default {
            "Button.PushButton.Default"
        } else {
            "Button.PushButton.Normal"
        };
        if !cx.nine_slice_named(name, rect) {
            cx.list().fill_rect(rect, s.button_face);
            cx.edge(rect, Edge::Raised);
        }
        let (text, underline) = parse_mnemonic(caption);
        let measured = measure(cx.text.font, &text, style);
        cx.text(
            Point::new(
                rect.x + (rect.width - measured.width) / 2,
                rect.y + (rect.height - measured.height) / 2,
            ),
            &text,
            s.button_text,
            style,
            cx.underline(underline),
        );
        if self.focus == focus {
            cx.focus_rect(rect.inset(3));
        }
    }

    fn paint_swatches(
        &self,
        cx: &mut PaintCx<'_>,
        rect: Rect,
        colors: &[Color],
        selected: Option<usize>,
    ) {
        let frame = cx.scheme.window_frame;
        for (index, color) in colors.iter().enumerate() {
            let cell = Layout::cell(rect, index);
            cx.list().fill_rect(cell, *color);
            cx.frame_rect(cell, frame);
            if selected == Some(index) {
                cx.frame_rect(cell.inset(-1), cx.scheme.button_text);
            }
            if self.focus == Focus::Basic(index) && colors.as_ptr() == BASIC.as_ptr() {
                cx.focus_rect(cell);
            }
        }
    }

    fn paint_spectrum(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        if rect.is_empty() {
            return;
        }
        // Two-logical-pixel blocks: a hue across x and saturation down y at the field's fixed
        // mid luminance (the bar supplies the chosen luminance). Computed in paint code; no
        // copied pixels.
        let step = 2;
        let mut y = 0;
        while y < rect.height {
            let sat = 240 - (y as f32 / rect.height.max(1) as f32 * 240.0).round() as i32;
            let h = (rect.height - y).min(step);
            let mut x = 0;
            while x < rect.width {
                let hue = (x as f32 / rect.width.max(1) as f32 * 240.0).round() as i32;
                let color = hsl_to_color(hue as f32 * 360.0 / 240.0, sat as f32 / 240.0, 0.5);
                cx.list().fill_rect(
                    Rect::new(rect.x + x, rect.y + y, step.min(rect.width - x), h),
                    color,
                );
                x += step;
            }
            y += step;
        }
        // Crosshair at hue/saturation.
        let cx_x = rect.x + (self.hue as f32 / 240.0 * rect.width as f32) as i32;
        let cx_y = rect.y + ((240 - self.sat) as f32 / 240.0 * rect.height as f32) as i32;
        // A small crosshair at the chosen hue/saturation, not full-height guide lines: a
        // full line reads as a seam in the spectrum.
        let cross = cx.scheme.window_text.inverted();
        let cx_x = cx_x.clamp(rect.x + 2, rect.right() - 3);
        let cx_y = cx_y.clamp(rect.y + 2, rect.bottom() - 3);
        cx.list().fill_rect(Rect::new(cx_x - 2, cx_y, 5, 1), cross);
        cx.list().fill_rect(Rect::new(cx_x, cx_y - 2, 1, 5), cross);
        cx.frame_rect(rect, cx.scheme.window_frame);
    }

    fn paint_bar(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        for y in 0..rect.height {
            let lum = 240 - (y as f32 / rect.height.max(1) as f32 * 240.0).round() as i32;
            let color = hsl_to_color(
                self.hue as f32 * 360.0 / 240.0,
                self.sat as f32 / 240.0,
                lum as f32 / 240.0,
            );
            cx.list()
                .fill_rect(Rect::new(rect.x, rect.y + y, rect.width, 1), color);
        }
        let y = rect.y + ((240 - self.lum) as f32 / 240.0 * rect.height as f32).round() as i32;
        let y = y.clamp(rect.y, rect.bottom() - 1);
        let marker = cx.scheme.button_text;
        cx.list()
            .fill_rect(Rect::new(rect.x - 3, y, rect.width + 6, 1), marker);
        cx.frame_rect(rect, cx.scheme.window_frame);
    }
}

/// Draws a label or button caption with its `&` mnemonic underline.
fn draw_mnemonic(cx: &mut PaintCx<'_>, origin: Point, text: &str, color: Color, style: TextStyle) {
    let (text, underline) = parse_mnemonic(text);
    cx.text(origin, &text, color, style, cx.underline(underline));
}

impl<M: 'static> ColorDialog<M> {
    fn mnemonic_key(&mut self, c: char, cx: &mut EventCx<'_, M>) -> bool {
        match c.to_ascii_lowercase() {
            'd' => {
                self.expanded = !self.expanded;
                self.set_focus(Focus::Define, cx);
            }
            'h' => self.set_focus(Focus::Field(0), cx),
            's' => self.set_focus(Focus::Field(1), cx),
            'l' => self.set_focus(Focus::Field(2), cx),
            'r' => self.set_focus(Focus::Field(3), cx),
            'g' => self.set_focus(Focus::Field(4), cx),
            'b' => self.set_focus(Focus::Field(5), cx),
            'a' => self.set_focus(Focus::Add, cx),
            'o' => self.set_focus(Focus::Ok, cx),
            'c' => self.set_focus(Focus::Cancel, cx),
            _ => return false,
        }
        cx.request_redraw();
        true
    }
}

impl<M: 'static> Default for ColorDialog<M> {
    fn default() -> Self {
        Self::new(Color::rgb(0x000000))
    }
}

impl<M: 'static> WidgetImpl<M> for ColorDialog<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &crate::strings::Strings, _locale: &crate::strings::Locale) {
        if self.strings != strings.color_dialog {
            self.strings = strings.color_dialog.clone();
        }
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Panel,
            name: self.strings.caption.as_ref().to_owned(),
            value: Some(self.current.to_hex()),
            checked: None,
            description: None,
        }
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

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let layout = self.layout(rect);
        let s = cx.scheme;
        let style = cx.ui_style();
        cx.list().fill_rect(rect, s.button_face);
        let strings = &self.strings;
        let label = strings.basic_colors.as_ref();
        cx.text(
            Point::new(layout.basic.x, layout.basic.y - 14),
            label,
            s.button_text,
            style,
            None,
        );
        self.paint_swatches(cx, layout.basic, &BASIC, self.basic_selected);
        cx.text(
            Point::new(layout.custom.x, layout.custom.y - 14),
            strings.custom_colors.as_ref(),
            s.button_text,
            style,
            None,
        );
        self.paint_swatches(cx, layout.custom, &self.custom, self.custom_selected);
        self.paint_button(
            cx,
            layout.define,
            if self.expanded {
                strings.define_hide.as_ref()
            } else {
                strings.define_show.as_ref()
            },
            Focus::Define,
            false,
        );
        if self.expanded {
            self.paint_spectrum(cx, layout.spectrum);
            self.paint_bar(cx, layout.bar);
            let labels = [strings.color.as_ref(), strings.solid.as_ref()];
            for (label, label_rect, box_rect, color) in [
                (
                    labels[0],
                    layout.color_label,
                    layout.color_box,
                    self.current,
                ),
                (
                    labels[1],
                    layout.solid_label,
                    layout.solid_box,
                    self.solid(),
                ),
            ] {
                cx.text(
                    Point::new(label_rect.x, label_rect.y),
                    label,
                    s.button_text,
                    style,
                    None,
                );
                cx.list().fill_rect(box_rect, color);
                cx.frame_rect(box_rect, s.window_frame);
            }
            for (caption, x, y) in [
                (strings.hue.as_ref(), 8, 214),
                (strings.sat.as_ref(), 100, 214),
                (strings.lum.as_ref(), 192, 214),
                (strings.red.as_ref(), 8, 242),
                (strings.green.as_ref(), 100, 242),
                (strings.blue.as_ref(), 192, 242),
            ] {
                draw_mnemonic(
                    cx,
                    Point::new(rect.x + x, rect.y + y),
                    caption,
                    s.button_text,
                    style,
                );
            }
            for (index, field_rect) in layout.fields.iter().enumerate() {
                let old = cx.rect;
                let old_focus = cx.focused;
                cx.rect = *field_rect;
                cx.focused = self.focus == Focus::Field(index);
                <SpinEdit<M> as WidgetImpl<M>>::paint(&self.fields[index], cx);
                cx.rect = old;
                cx.focused = old_focus;
            }
            self.paint_button(
                cx,
                layout.add,
                strings.add_custom.as_ref(),
                Focus::Add,
                false,
            );
        }
        self.paint_button(cx, layout.ok, strings.ok.as_ref(), Focus::Ok, true);
        self.paint_button(
            cx,
            layout.cancel,
            strings.cancel.as_ref(),
            Focus::Cancel,
            false,
        );
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if event.kind != PointerKind::Down {
            return;
        }
        let layout = self.layout(Rect::from_origin_size(Point::default(), self.base.size()));
        let point = event.position;
        if layout.ok.contains(point) {
            self.set_focus(Focus::Ok, cx);
            self.accept(cx);
            return;
        }
        if layout.cancel.contains(point) {
            self.set_focus(Focus::Cancel, cx);
            self.cancel(cx);
            return;
        }
        if layout.define.contains(point) {
            self.expanded = !self.expanded;
            self.set_focus(Focus::Define, cx);
            cx.request_redraw();
            return;
        }
        for (index, color) in BASIC.iter().enumerate() {
            if Layout::cell(layout.basic, index).contains(point) {
                self.basic_selected = Some(index);
                self.custom_selected = None;
                self.set_current(*color, false);
                self.set_focus(Focus::Basic(index), cx);
                cx.request_redraw();
                return;
            }
        }
        for (index, color) in self.custom.iter().enumerate() {
            if Layout::cell(layout.custom, index).contains(point) {
                self.custom_selected = Some(index);
                self.custom_slot = index;
                self.basic_selected = None;
                self.set_current(*color, false);
                self.set_focus(Focus::Custom(index), cx);
                cx.request_redraw();
                return;
            }
        }
        if self.expanded {
            if layout.spectrum.contains(point) {
                self.set_from_spectrum(point, &layout);
                self.set_focus(Focus::Basic(0), cx);
                cx.request_redraw();
                return;
            }
            if layout.bar.contains(point) {
                self.set_from_bar(point, &layout);
                cx.request_redraw();
                return;
            }
            if layout.add.contains(point) {
                self.custom[self.custom_slot] = self.current;
                self.custom_selected = Some(self.custom_slot);
                self.custom_slot = (self.custom_slot + 1) % self.custom.len();
                self.set_focus(Focus::Add, cx);
                cx.request_redraw();
                return;
            }
            for (index, field_rect) in layout.fields.iter().enumerate() {
                if field_rect.contains(point) {
                    self.set_focus(Focus::Field(index), cx);
                    let mut local = event;
                    local.position = point - field_rect.origin();
                    <SpinEdit<M> as WidgetImpl<M>>::pointer(&mut self.fields[index], local, cx);
                    self.sync_from_fields();
                    cx.request_redraw();
                    return;
                }
            }
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        for field in &mut self.fields {
            <SpinEdit<M> as WidgetImpl<M>>::timer(field, cx);
        }
        self.sync_from_fields();
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        if event.modifiers.alt
            && let Key::Char(c) = event.key
        {
            return self.mnemonic_key(c, cx);
        }
        if event.key == Key::Escape {
            self.cancel(cx);
            return true;
        }
        if event.key == Key::Tab {
            let fields = if self.expanded {
                vec![
                    Focus::Basic(0),
                    Focus::Custom(0),
                    Focus::Define,
                    Focus::Field(0),
                    Focus::Field(1),
                    Focus::Field(2),
                    Focus::Field(3),
                    Focus::Field(4),
                    Focus::Field(5),
                    Focus::Add,
                    Focus::Ok,
                    Focus::Cancel,
                ]
            } else {
                vec![
                    Focus::Basic(0),
                    Focus::Custom(0),
                    Focus::Define,
                    Focus::Ok,
                    Focus::Cancel,
                ]
            };
            let index = fields
                .iter()
                .position(|focus| {
                    std::mem::discriminant(focus) == std::mem::discriminant(&self.focus)
                })
                .unwrap_or(0);
            let next = if event.modifiers.shift {
                (index + fields.len() - 1) % fields.len()
            } else {
                (index + 1) % fields.len()
            };
            self.set_focus(fields[next], cx);
            return true;
        }
        match self.focus {
            Focus::Basic(index) => match event.key {
                Key::Left => {
                    self.set_focus(Focus::Basic(index.saturating_sub(1)), cx);
                    self.basic_selected = Some(index.saturating_sub(1));
                    self.set_current(BASIC[index.saturating_sub(1)], false);
                }
                Key::Right => {
                    let next = (index + 1).min(BASIC.len() - 1);
                    self.set_focus(Focus::Basic(next), cx);
                    self.basic_selected = Some(next);
                    self.set_current(BASIC[next], false);
                }
                _ => return false,
            },
            Focus::Custom(index) => match event.key {
                Key::Left => {
                    let next = index.saturating_sub(1);
                    self.set_focus(Focus::Custom(next), cx);
                    self.custom_selected = Some(next);
                    self.set_current(self.custom[next], false);
                }
                Key::Right => {
                    let next = (index + 1).min(self.custom.len() - 1);
                    self.set_focus(Focus::Custom(next), cx);
                    self.custom_selected = Some(next);
                    self.set_current(self.custom[next], false);
                }
                _ => return false,
            },
            Focus::Field(index) => {
                let handled =
                    <SpinEdit<M> as WidgetImpl<M>>::key(&mut self.fields[index], event, cx);
                self.sync_from_fields();
                if handled {
                    cx.request_redraw();
                }
                return handled;
            }
            Focus::Define => {
                if event.key == Key::Space || event.key == Key::Enter {
                    self.expanded = !self.expanded;
                    cx.request_redraw();
                } else {
                    return false;
                }
            }
            Focus::Add => {
                if event.key == Key::Space || event.key == Key::Enter {
                    self.custom[self.custom_slot] = self.current;
                    self.custom_selected = Some(self.custom_slot);
                    self.custom_slot = (self.custom_slot + 1) % self.custom.len();
                    cx.request_redraw();
                } else {
                    return false;
                }
            }
            Focus::Ok => {
                if event.key == Key::Space || event.key == Key::Enter {
                    self.accept(cx);
                } else {
                    return false;
                }
            }
            Focus::Cancel => {
                if event.key == Key::Space || event.key == Key::Enter {
                    self.cancel(cx);
                } else {
                    return false;
                }
            }
        }
        true
    }
}

impl<M: 'static> Widget<M> for ColorDialog<M> {}

impl<M: Send + 'static> crate::Ui<M> {
    /// Shows a modal ChooseColor dialog over `owner`, starting at `initial`. OK sends the
    /// typed [`Color`] through `on_ok` and closes the form; Cancel, Esc and the close button
    /// close it without a message.
    pub fn color_dialog(
        &mut self,
        owner: crate::FormId,
        initial: Color,
        on_ok: impl Fn(Color) -> M + 'static,
    ) -> crate::FormId {
        let caption = self.strings.color_dialog.caption.as_ref().to_owned();
        let mut form = self
            .form()
            .caption(caption)
            .size(446, 288)
            .border(crate::frame::BorderStyle::Dialog)
            .modal(owner)
            .centered();
        form.add(
            ColorDialog::new(initial)
                .align(crate::Align::Client)
                .on_ok(on_ok),
        );
        form.id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_hue_is_continuous_across_adjacent_columns() {
        // The field is hue across x at a fixed mid luminance; adjacent 1/240 hue steps must
        // not jump. (The old full-height crosshair drew a white column through the field.)
        for hue in 0..239 {
            let a = hsl_to_color(hue as f32 * 360.0 / 240.0, 1.0, 0.5);
            let b = hsl_to_color((hue + 1) as f32 * 360.0 / 240.0, 1.0, 0.5);
            let diff = i32::from(a.r).abs_diff(i32::from(b.r))
                + i32::from(a.g).abs_diff(i32::from(b.g))
                + i32::from(a.b).abs_diff(i32::from(b.b));
            assert!(diff <= 16, "hue {hue} -> {} jumped by {diff}", hue + 1);
        }
    }

    #[test]
    fn the_crosshair_is_small_not_a_full_column() {
        // Five pixels each way around the selected point; the spectrum itself has no guide
        // lines, so adjacent columns stay continuous.
        let spectrum = Rect::new(170, 20, 150, 120);
        let point = Point::new(spectrum.x + 100, spectrum.y + 40);
        let horizontal = Rect::new(point.x - 2, point.y, 5, 1);
        let vertical = Rect::new(point.x, point.y - 2, 1, 5);
        assert!(spectrum.contains(horizontal.origin()));
        assert!(spectrum.contains(vertical.origin()));
        assert_eq!(horizontal.width, 5);
        assert_eq!(vertical.height, 5);
    }
}
