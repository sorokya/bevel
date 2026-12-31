//! The ChooseFont dialog (Win32's `ChooseFont`, VCL's `TFontDialog`).
//!
//! The window is a modal form (see [`Ui::font_dialog`](crate::Ui::font_dialog)) holding one
//! [`FontDialog`] widget. Geometry follows the XP Notepad capture: a Font / Font style /
//! Size row of list boxes, OK/Cancel at the right, Effects (Strikeout, Underline, Color), a
//! Sample box and a Script combo. bevel's faces are pre-drawn `.bvf` strikes, so the Style
//! list offers Regular and Bold and the Size list offers the sizes the selected family was
//! actually drawn at; there is no italic strike.
//!
//! The measured XP reference is `target/reference/vm/xp/xp-font-dialog.png` (untracked).

use crate::{
    color::Color,
    geometry::{Point, Rect},
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::{Orientation, Scroll},
    text::{TextStyle, ellipsize, measure, parse_mnemonic},
    theme::Edge,
    widget::{
        Accessible, Base, EventCx, Notify, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::GroupBox,
};

/// One face offered by a font chooser (app-supplied or bundled), with its strike and the point sizes its `.bvf` file contains.
#[derive(Debug, Clone)]
pub struct FontFamily {
    /// The family name.
    pub name: String,
    /// The pre-drawn point sizes, ascending.
    pub sizes: Vec<u16>,
    /// Whether the file contains a bold strike (the dialog still accepts Bold and asks the
    /// painter to synthesize it when not).
    pub bold: bool,
    /// The parsed face, for the sample.
    pub font: crate::Font,
}

impl FontFamily {
    /// A face named `name` with its font file, its point sizes and whether it has a bold
    /// strike.
    pub fn new(
        name: impl Into<String>,
        font: crate::Font,
        sizes: impl IntoIterator<Item = u16>,
        bold: bool,
    ) -> Self {
        let mut sizes: Vec<u16> = sizes.into_iter().collect();
        sizes.sort_unstable();
        sizes.dedup();
        Self {
            name: name.into(),
            sizes,
            bold,
            font,
        }
    }
}

/// What the Font dialog returns: the face, its point size, the effects the app asked for and
/// the sample's color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontChoice {
    /// The chosen family.
    pub family: String,
    /// The chosen point size.
    pub point_size: u16,
    /// Whether Bold is checked.
    pub bold: bool,
    /// Whether Underline is checked.
    pub underline: bool,
    /// Whether Strikeout is checked.
    pub strikeout: bool,
    /// The sample's color.
    pub color: Color,
}

impl Default for FontChoice {
    fn default() -> Self {
        Self {
            family: String::new(),
            point_size: 8,
            bold: false,
            underline: false,
            strikeout: false,
            color: Color::rgb(0x000000),
        }
    }
}

impl FontChoice {
    /// A choice of `family` at `point_size`, with no effects and black text.
    pub fn new(family: impl Into<String>, point_size: u16) -> Self {
        Self {
            family: family.into(),
            point_size,
            ..Self::default()
        }
    }
}

/// The dialog's bitmap-free color list (the sixteen VGA colors the inspectors use).
const COLORS: [Color; 16] = [
    Color::rgb(0x000000),
    Color::rgb(0x800000),
    Color::rgb(0x008000),
    Color::rgb(0x808000),
    Color::rgb(0x000080),
    Color::rgb(0x800080),
    Color::rgb(0x008080),
    Color::rgb(0xc0c0c0),
    Color::rgb(0x808080),
    Color::rgb(0xff0000),
    Color::rgb(0x00ff00),
    Color::rgb(0xffff00),
    Color::rgb(0x0000ff),
    Color::rgb(0xff00ff),
    Color::rgb(0x00ffff),
    Color::rgb(0xffffff),
];

/// Which control the keyboard drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Family,
    Style,
    Size,
    Strikeout,
    Underline,
    Color,
    Script,
    Ok,
    Cancel,
}

/// The simple-combo list row: the 8 pt line height the XP capture's lists use.
const LIST_ROW: i32 = 13;

/// The dialog's layout in its own coordinates, measured from the XP capture's client area.
#[derive(Debug, Clone, Copy)]
struct Layout {
    family_field: Rect,
    family_list: Rect,
    style_field: Rect,
    style_list: Rect,
    size_field: Rect,
    size_list: Rect,
    ok: Rect,
    cancel: Rect,
    effects: Rect,
    strikeout: Rect,
    underline: Rect,
    color_label: Rect,
    color_field: Rect,
    sample: Rect,
    script_label: Rect,
    script_field: Rect,
}

impl Layout {
    fn new() -> Self {
        Self {
            family_field: Rect::new(14, 31, 145, 19),
            family_list: Rect::new(14, 52, 145, 93),
            style_field: Rect::new(168, 31, 109, 19),
            style_list: Rect::new(168, 52, 109, 93),
            size_field: Rect::new(288, 31, 52, 19),
            size_list: Rect::new(288, 52, 52, 93),
            ok: Rect::new(351, 31, 66, 21),
            cancel: Rect::new(351, 56, 66, 21),
            effects: Rect::new(14, 160, 148, 92),
            strikeout: Rect::new(22, 178, 134, 13),
            underline: Rect::new(22, 198, 134, 13),
            color_label: Rect::new(22, 222, 36, 13),
            color_field: Rect::new(60, 218, 96, 18),
            sample: Rect::new(167, 169, 174, 64),
            script_label: Rect::new(168, 238, 44, 13),
            script_field: Rect::new(168, 261, 172, 19),
        }
    }

    fn rows(list: Rect, row_height: i32) -> usize {
        (list.height / row_height.max(1)).max(1) as usize
    }
}

/// The ChooseFont content widget.
pub struct FontDialog<M> {
    base: Base,
    families: Vec<FontFamily>,
    family: usize,
    style: usize,
    size: u16,
    strikeout: bool,
    underline: bool,
    color: Color,
    focus: Focus,
    family_text: String,
    style_text: String,
    size_text: String,
    combo_typing: bool,
    family_top: usize,
    size_top: usize,
    family_scroll: Scroll,
    size_scroll: Scroll,
    strings: crate::strings::FontDialogStrings,
    colors: crate::strings::ColorStrings,
    on_ok: Option<Box<dyn Fn(FontChoice) -> M>>,
}

impl<M> std::fmt::Debug for FontDialog<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontDialog")
            .field("families", &self.families.len())
            .field("family", &self.family)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> FontDialog<M> {
    /// The dialog content for `families`, starting at `initial`.
    pub fn new(families: Vec<FontFamily>, initial: FontChoice) -> Self {
        let family = families
            .iter()
            .position(|f| f.name == initial.family)
            .unwrap_or(0);
        let strings = crate::strings::FontDialogStrings::default();
        let colors = crate::strings::ColorStrings::default();
        let style_text = if initial.bold {
            strings.bold.as_ref()
        } else {
            strings.regular.as_ref()
        }
        .to_owned();
        let size_text = initial.point_size.to_string();
        let mut dialog = Self {
            base: Base::with_size(437, 334),
            families,
            family,
            style: usize::from(initial.bold),
            size: initial.point_size,
            strikeout: initial.strikeout,
            underline: initial.underline,
            color: initial.color,
            focus: Focus::Family,
            family_text: String::new(),
            style_text,
            size_text,
            combo_typing: false,
            family_top: 0,
            size_top: 0,
            family_scroll: Scroll::new(Orientation::Vertical),
            size_scroll: Scroll::new(Orientation::Vertical),
            strings,
            colors,
            on_ok: None,
        };
        dialog.fix_size();
        dialog.sync_texts();
        dialog
    }

    common_widget_methods!();

    /// Sends `message(choice)` when the user clicks OK. The widget closes its modal form
    /// with `ModalResult::Ok`; Cancel closes it without a message.
    pub fn on_ok(mut self, message: impl Fn(FontChoice) -> M + 'static) -> Self {
        self.on_ok = Some(Box::new(message));
        self
    }

    /// The dialog's current choice.
    pub fn choice(&self) -> FontChoice {
        FontChoice {
            family: self
                .families
                .get(self.family)
                .map(|family| family.name.clone())
                .unwrap_or_default(),
            point_size: self.size,
            bold: self.style == 1,
            underline: self.underline,
            strikeout: self.strikeout,
            color: self.color,
        }
    }

    /// Shows `choice` in the dialog's controls, silently.
    pub fn set_choice(&mut self, choice: FontChoice) {
        if let Some(index) = self.families.iter().position(|f| f.name == choice.family) {
            self.family = index;
        }
        self.style = usize::from(choice.bold);
        self.size = choice.point_size;
        self.strikeout = choice.strikeout;
        self.underline = choice.underline;
        self.color = choice.color;
        self.fix_size();
    }

    fn family(&self) -> Option<&FontFamily> {
        self.families.get(self.family)
    }

    fn sizes(&self) -> &[u16] {
        self.family().map_or(&[], |family| family.sizes.as_slice())
    }

    /// Fills the three simple-combo edits from the current selection.
    fn sync_texts(&mut self) {
        self.family_text = self
            .family()
            .map(|family| family.name.clone())
            .unwrap_or_default();
        self.style_text = if self.style == 0 {
            self.strings.regular.as_ref()
        } else {
            self.strings.bold.as_ref()
        }
        .to_owned();
        self.size_text = self.size.to_string();
        self.sync_scrolls();
    }

    /// Keeps the two list scroll bars in step with the rows and the selected item.
    fn sync_scrolls(&mut self) {
        let rows = Layout::rows(Layout::new().family_list, LIST_ROW) as i32;
        self.family_scroll
            .set_range(self.families.len() as i32, rows);
        self.family_scroll.set_pos(self.family_top as i32);
        self.size_scroll.set_range(self.sizes().len() as i32, rows);
        self.size_scroll.set_pos(self.size_top as i32);
    }

    /// Picks the nearest size in the selected family after a family change.
    fn fix_size(&mut self) {
        let sizes = self
            .family()
            .map(|family| family.sizes.clone())
            .unwrap_or_default();
        if sizes.is_empty() {
            return;
        }
        if !sizes.contains(&self.size) {
            self.size = sizes
                .iter()
                .copied()
                .min_by_key(|size| size.abs_diff(self.size))
                .unwrap_or(sizes[0]);
        }
        self.size_top = self
            .size_index()
            .saturating_sub(Layout::rows(Layout::new().size_list, LIST_ROW).saturating_sub(2));
        self.size_text = self.size.to_string();
        self.sync_scrolls();
    }

    fn size_index(&self) -> usize {
        self.sizes()
            .iter()
            .position(|size| *size == self.size)
            .unwrap_or(0)
    }

    fn move_size(&mut self, delta: i32) {
        let sizes = self.sizes().to_vec();
        if sizes.is_empty() {
            return;
        }
        let index = (self.size_index() as i32 + delta)
            .clamp(0, sizes.len().saturating_sub(1) as i32) as usize;
        self.size = sizes[index];
        self.size_text = self.size.to_string();
        let rows = Layout::rows(Layout::new().size_list, LIST_ROW);
        if index < self.size_top {
            self.size_top = index;
        } else if index >= self.size_top + rows {
            self.size_top = index + 1 - rows;
        }
        self.sync_scrolls();
    }

    fn move_family(&mut self, delta: i32) {
        if self.families.is_empty() {
            return;
        }
        let index = (self.family as i32 + delta)
            .clamp(0, self.families.len().saturating_sub(1) as i32) as usize;
        self.family = index;
        self.family_text = self
            .family()
            .map(|family| family.name.clone())
            .unwrap_or_default();
        self.fix_size();
        let rows = Layout::rows(Layout::new().family_list, LIST_ROW);
        if index < self.family_top {
            self.family_top = index;
        } else if index >= self.family_top + rows {
            self.family_top = index + 1 - rows;
        }
        self.sync_scrolls();
    }

    /// A list row picked: the edit shows the row's text.
    fn choose_family(&mut self, index: usize) {
        self.combo_typing = false;
        self.family = index;
        self.family_text = self
            .family()
            .map(|family| family.name.clone())
            .unwrap_or_default();
        self.fix_size();
        self.sync_scrolls();
    }

    fn choose_style(&mut self, index: usize) {
        self.combo_typing = false;
        self.style = index;
        self.style_text = if index == 0 {
            self.strings.regular.as_ref()
        } else {
            self.strings.bold.as_ref()
        }
        .to_owned();
        self.sync_scrolls();
    }

    fn choose_size(&mut self, index: usize) {
        self.combo_typing = false;
        if let Some(size) = self.sizes().get(index).copied() {
            self.size = size;
            self.size_text = size.to_string();
        }
        self.sync_scrolls();
    }

    /// Typing in a simple combo: append the character and select the first matching row.
    fn typed(&mut self, text: &str) -> bool {
        if !self.combo_typing {
            match self.focus {
                Focus::Family => self.family_text.clear(),
                Focus::Style => self.style_text.clear(),
                Focus::Size => self.size_text.clear(),
                _ => {}
            }
            self.combo_typing = true;
        }
        match self.focus {
            Focus::Family => {
                self.family_text.push_str(text);
                let needle = self.family_text.to_lowercase();
                if let Some(index) = self
                    .families
                    .iter()
                    .position(|family| family.name.to_lowercase().starts_with(&needle))
                {
                    self.family = index;
                    self.fix_size();
                }
                true
            }
            Focus::Style => {
                self.style_text.push_str(text);
                let needle = self.style_text.to_lowercase();
                let regular = self.strings.regular.to_lowercase();
                let bold = self.strings.bold.to_lowercase();
                if let Some(index) = [regular.as_str(), bold.as_str()]
                    .iter()
                    .position(|style| style.starts_with(&needle))
                {
                    self.style = index;
                }
                true
            }
            Focus::Size => {
                self.size_text.push_str(text);
                let needle = self.size_text.to_lowercase();
                if let Some(index) = self
                    .sizes()
                    .iter()
                    .position(|size| size.to_string().starts_with(&needle))
                {
                    self.size = self.sizes()[index];
                }
                true
            }
            _ => false,
        }
    }

    fn backspace(&mut self) -> bool {
        self.combo_typing = true;
        match self.focus {
            Focus::Family => {
                self.family_text.pop();
                true
            }
            Focus::Style => {
                self.style_text.pop();
                true
            }
            Focus::Size => {
                self.size_text.pop();
                true
            }
            _ => false,
        }
    }

    /// Alt+letter access keys, as parsed from the `&` in the captions.
    fn mnemonic_key(&mut self, c: char, cx: &mut EventCx<'_, M>) -> bool {
        match c.to_ascii_lowercase() {
            'f' => self.set_focus(Focus::Family, cx),
            'y' => self.set_focus(Focus::Style, cx),
            's' => self.set_focus(Focus::Size, cx),
            'k' => self.set_focus(Focus::Strikeout, cx),
            'u' => self.set_focus(Focus::Underline, cx),
            'r' => self.set_focus(Focus::Color, cx),
            'p' => self.set_focus(Focus::Script, cx),
            'o' => self.set_focus(Focus::Ok, cx),
            'c' => self.set_focus(Focus::Cancel, cx),
            _ => return false,
        }
        true
    }

    fn cycle_color(&mut self, delta: i32) {
        let index = COLORS
            .iter()
            .position(|color| *color == self.color)
            .unwrap_or(0) as i32;
        let next = (index + delta).rem_euclid(COLORS.len() as i32) as usize;
        self.color = COLORS[next];
    }

    fn accept(&mut self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_ok {
            cx.emit(message(self.choice()));
        }
        cx.notify = Some(Notify::ModalResult(crate::ModalResult::Ok));
    }

    fn cancel(&mut self, cx: &mut EventCx<'_, M>) {
        cx.notify = Some(Notify::ModalResult(crate::ModalResult::Cancel));
    }

    fn layout(&self, rect: Rect) -> Layout {
        let mut layout = Layout::new();
        for field in [
            &mut layout.family_field,
            &mut layout.family_list,
            &mut layout.style_field,
            &mut layout.style_list,
            &mut layout.size_field,
            &mut layout.size_list,
            &mut layout.ok,
            &mut layout.cancel,
            &mut layout.effects,
            &mut layout.strikeout,
            &mut layout.underline,
            &mut layout.color_label,
            &mut layout.color_field,
            &mut layout.sample,
            &mut layout.script_label,
            &mut layout.script_field,
        ] {
            *field = field.translate(rect.origin());
        }
        layout
    }

    /// The list row under `point`, as `(index, top)`.
    fn list_hit(
        list: Rect,
        top: usize,
        len: usize,
        point: Point,
        row_height: i32,
    ) -> Option<usize> {
        if !list.contains(point) {
            return None;
        }
        let row = ((point.y - list.y) / row_height.max(1)).max(0) as usize;
        let index = top + row;
        (index < len).then_some(index)
    }

    /// The rows' area and the scroll bar when `len` overflows `rows`.
    fn list_geometry(list: Rect, len: usize, rows: usize) -> (Rect, Option<Rect>) {
        let bar = crate::scroll::SIZE;
        if len > rows && list.width > bar {
            (
                Rect::new(list.x, list.y, list.width - bar, list.height),
                Some(Rect::new(list.right() - bar, list.y, bar, list.height)),
            )
        } else {
            (list, None)
        }
    }

    fn set_focus(&mut self, focus: Focus, cx: &mut EventCx<'_, M>) {
        if self.focus != focus {
            // A typed prefix that matched nothing falls back to the selected row when the
            // simple combo loses the keyboard.
            match self.focus {
                Focus::Family => {
                    self.family_text = self
                        .family()
                        .map(|family| family.name.clone())
                        .unwrap_or_default();
                }
                Focus::Style => {
                    self.style_text = if self.style == 0 {
                        self.strings.regular.as_ref()
                    } else {
                        self.strings.bold.as_ref()
                    }
                    .to_owned();
                }
                Focus::Size => self.size_text = self.size.to_string(),
                _ => {}
            }
            self.focus = focus;
            self.combo_typing = false;
            cx.request_redraw();
        }
    }
}

/// Draws a label or button caption with its `&` mnemonic underline.
fn draw_mnemonic(cx: &mut PaintCx<'_>, origin: Point, text: &str, color: Color, style: TextStyle) {
    let (text, underline) = parse_mnemonic(text);
    cx.text(origin, &text, color, style, cx.underline(underline));
}

/// The sample field inside its 174×64 group: 12 px from the sides, 16 px below the top so
/// the group's caption line and text stay clear. (The XP capture's field is 150×37.)
fn sample_field(group: Rect) -> Rect {
    Rect::new(
        group.x + 12,
        group.y + 16,
        (group.width - 24).max(1),
        (group.height - 28).max(1),
    )
}

impl<M: 'static> Default for FontDialog<M> {
    fn default() -> Self {
        Self::new(Vec::new(), FontChoice::default())
    }
}

impl<M: 'static> WidgetImpl<M> for FontDialog<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &crate::strings::Strings, _locale: &crate::strings::Locale) {
        if self.strings != strings.font_dialog {
            self.strings = strings.font_dialog.clone();
            self.style_text = if self.style == 0 {
                self.strings.regular.as_ref()
            } else {
                self.strings.bold.as_ref()
            }
            .to_owned();
        }
        if self.colors != strings.colors {
            self.colors = strings.colors.clone();
        }
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Panel,
            name: self.strings.caption.as_ref().to_owned(),
            value: Some(format!("{} {} pt", self.choice().family, self.size)),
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
        let line = measure(cx.text.font, "Ag", style).height.max(1);
        cx.list().fill_rect(rect, s.button_face);
        // Group boxes first, so their frames sit under the controls.
        let effects_group = GroupBox::new(self.strings.effects.as_ref());
        let sample_group = GroupBox::new(self.strings.sample.as_ref());
        let old = cx.rect;
        cx.rect = layout.effects;
        <GroupBox as WidgetImpl<M>>::paint(&effects_group, cx);
        cx.rect = layout.sample;
        <GroupBox as WidgetImpl<M>>::paint(&sample_group, cx);
        cx.rect = old;
        // Labels above the three simple-combo columns.
        let font_strings = &self.strings;
        for (text, x) in [
            (font_strings.font.as_ref(), layout.family_field.x),
            (font_strings.font_style.as_ref(), layout.style_field.x),
            (font_strings.size.as_ref(), layout.size_field.x),
        ] {
            draw_mnemonic(cx, Point::new(x, rect.y + 11), text, s.button_text, style);
        }
        self.paint_combo(
            cx,
            layout.family_field,
            layout.family_list,
            &self.family_text,
            Focus::Family,
        );
        self.paint_combo(
            cx,
            layout.style_field,
            layout.style_list,
            &self.style_text,
            Focus::Style,
        );
        self.paint_combo(
            cx,
            layout.size_field,
            layout.size_list,
            &self.size_text,
            Focus::Size,
        );
        // The style list is just Regular/Bold.
        self.paint_rows(
            cx,
            layout.style_list,
            0,
            [font_strings.regular.as_ref(), font_strings.bold.as_ref()]
                .iter()
                .map(|text| text.to_string())
                .collect::<Vec<_>>()
                .as_slice(),
            self.style,
            Focus::Style,
        );
        let rows = Layout::rows(layout.style_list, LIST_ROW);
        let sizes: Vec<String> = self.sizes().iter().map(u16::to_string).collect();
        let (size_area, size_bar) = Self::list_geometry(layout.size_list, sizes.len(), rows);
        self.paint_rows(
            cx,
            size_area,
            self.size_scroll.pos().max(0) as usize,
            &sizes,
            self.size_index(),
            Focus::Size,
        );
        if let Some(bar) = size_bar {
            let mut scroll = self.size_scroll;
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar);
        }
        let names: Vec<String> = self.families.iter().map(|f| f.name.clone()).collect();
        let (family_area, family_bar) = Self::list_geometry(layout.family_list, names.len(), rows);
        self.paint_rows(
            cx,
            family_area,
            self.family_scroll.pos().max(0) as usize,
            &names,
            self.family,
            Focus::Family,
        );
        if let Some(bar) = family_bar {
            let mut scroll = self.family_scroll;
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar);
        }
        // Effects.
        self.paint_check(
            cx,
            layout.strikeout,
            font_strings.strikeout.as_ref(),
            self.strikeout,
            Focus::Strikeout,
        );
        self.paint_check(
            cx,
            layout.underline,
            font_strings.underline.as_ref(),
            self.underline,
            Focus::Underline,
        );
        draw_mnemonic(
            cx,
            Point::new(layout.color_label.x, layout.color_label.y + 1),
            font_strings.color.as_ref(),
            s.button_text,
            style,
        );
        self.paint_color_field(cx, layout.color_field);
        // Sample, in the chosen face and size. The field starts below the group's caption
        // line; inset(6) put its top border through the caption text.
        let sample = sample_field(layout.sample);
        if !cx.nine_slice_named("Edit.Field.Normal", sample) {
            cx.list().fill_rect(sample, s.window);
            cx.edge(sample, Edge::Sunken);
        }
        let inner = sample.inset(4);
        let sample_style = TextStyle {
            bold: self.style == 1,
            size: self.size,
            ..style
        };
        let text = font_strings.sample_text.as_ref();
        let font = self.family().map(|family| family.font.clone());
        let draw_sample = |cx: &mut PaintCx<'_>| {
            let measured = measure(cx.text.font, text, sample_style);
            let origin = Point::new(
                inner.x + (inner.width - measured.width).max(0) / 2,
                inner.y + (inner.height - measured.height).max(0) / 2,
            );
            cx.list().push_clip(inner);
            cx.text(origin, text, self.color, sample_style, None);
            if self.strikeout {
                let y = origin.y + line * 2 / 3;
                cx.list().hline(origin.x, y, measured.width, self.color);
            }
            if self.underline {
                let y = origin.y + line;
                cx.list().hline(origin.x, y, measured.width, self.color);
            }
            cx.list().pop_clip();
        };
        if let Some(font) = &font {
            cx.with_widget_font(Some(font), Some(self.size), draw_sample);
        } else {
            draw_sample(cx);
        }
        // Script.
        draw_mnemonic(
            cx,
            Point::new(layout.script_label.x, layout.script_label.y + 1),
            font_strings.script.as_ref(),
            s.button_text,
            style,
        );
        self.paint_field(
            cx,
            layout.script_field,
            font_strings.script_western.as_ref(),
            Focus::Script,
            true,
        );
        // Buttons, drawn as ordinary push buttons.
        for (rect, caption, focus, default) in [
            (layout.ok, font_strings.ok.as_ref(), Focus::Ok, true),
            (
                layout.cancel,
                font_strings.cancel.as_ref(),
                Focus::Cancel,
                false,
            ),
        ] {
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
            let size = measure(cx.text.font, &text, style);
            cx.text(
                Point::new(
                    rect.x + (rect.width - size.width) / 2,
                    rect.y + (rect.height - size.height) / 2,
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
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let layout = self.layout(Rect::from_origin_size(Point::default(), self.base.size()));
        let rows = Layout::rows(layout.style_list, LIST_ROW);
        if self.family_scroll.is_pressed() || self.size_scroll.is_pressed() {
            if self.family_scroll.is_pressed()
                && let Some(bar) =
                    Self::list_geometry(layout.family_list, self.families.len(), rows).1
            {
                self.family_scroll.pointer(bar, event, cx);
                self.family_top = self.family_scroll.pos().max(0) as usize;
            } else if self.size_scroll.is_pressed()
                && let Some(bar) = Self::list_geometry(layout.size_list, self.sizes().len(), rows).1
            {
                self.size_scroll.pointer(bar, event, cx);
                self.size_top = self.size_scroll.pos().max(0) as usize;
            }
            cx.request_redraw();
            return;
        }
        if event.kind != PointerKind::Down {
            return;
        }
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
        if layout.strikeout.contains(point) {
            self.strikeout = !self.strikeout;
            self.set_focus(Focus::Strikeout, cx);
            cx.request_redraw();
            return;
        }
        if layout.underline.contains(point) {
            self.underline = !self.underline;
            self.set_focus(Focus::Underline, cx);
            cx.request_redraw();
            return;
        }
        if layout.color_field.contains(point) {
            self.set_focus(Focus::Color, cx);
            self.cycle_color(1);
            cx.request_redraw();
            return;
        }
        if layout.script_field.contains(point) {
            self.set_focus(Focus::Script, cx);
            return;
        }
        if layout.family_field.contains(point) {
            self.set_focus(Focus::Family, cx);
            return;
        }
        if layout.style_field.contains(point) {
            self.set_focus(Focus::Style, cx);
            return;
        }
        if layout.size_field.contains(point) {
            self.set_focus(Focus::Size, cx);
            return;
        }
        let names = self.families.len();
        let (family_area, family_bar) = Self::list_geometry(layout.family_list, names, rows);
        if let Some(bar) = family_bar
            && bar.contains(point)
        {
            if self.family_scroll.pointer(bar, event, cx) {
                self.family_top = self.family_scroll.pos().max(0) as usize;
            }
            self.set_focus(Focus::Family, cx);
            cx.request_redraw();
            return;
        }
        if let Some(index) = Self::list_hit(
            family_area,
            self.family_scroll.pos().max(0) as usize,
            names,
            point,
            LIST_ROW,
        ) {
            self.choose_family(index);
            self.set_focus(Focus::Family, cx);
            cx.request_redraw();
            return;
        }
        if let Some(index) = Self::list_hit(layout.style_list, 0, 2, point, LIST_ROW) {
            self.choose_style(index);
            self.set_focus(Focus::Style, cx);
            cx.request_redraw();
            return;
        }
        let sizes = self.sizes().len();
        let (size_area, size_bar) = Self::list_geometry(layout.size_list, sizes, rows);
        if let Some(bar) = size_bar
            && bar.contains(point)
        {
            if self.size_scroll.pointer(bar, event, cx) {
                self.size_top = self.size_scroll.pos().max(0) as usize;
            }
            self.set_focus(Focus::Size, cx);
            cx.request_redraw();
            return;
        }
        if let Some(index) = Self::list_hit(
            size_area,
            self.size_scroll.pos().max(0) as usize,
            sizes,
            point,
            LIST_ROW,
        ) {
            self.choose_size(index);
            self.set_focus(Focus::Size, cx);
            cx.request_redraw();
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.typed(text) {
            cx.request_redraw();
        }
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let layout = self.layout(Rect::from_origin_size(Point::default(), self.base.size()));
        let rows = Layout::rows(layout.style_list, LIST_ROW);
        let (_, family_bar) = Self::list_geometry(layout.family_list, self.families.len(), rows);
        if let Some(bar) = family_bar
            && self.family_scroll.is_pressed()
            && self.family_scroll.timer(bar, cx)
        {
            self.family_top = self.family_scroll.pos().max(0) as usize;
            cx.request_redraw();
        }
        let (_, size_bar) = Self::list_geometry(layout.size_list, self.sizes().len(), rows);
        if let Some(bar) = size_bar
            && self.size_scroll.is_pressed()
            && self.size_scroll.timer(bar, cx)
        {
            self.size_top = self.size_scroll.pos().max(0) as usize;
            cx.request_redraw();
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        let m = event.modifiers;
        if m.alt
            && let Key::Char(c) = event.key
        {
            return self.mnemonic_key(c, cx);
        }
        match event.key {
            Key::Escape => {
                self.cancel(cx);
                return true;
            }
            Key::Enter => {
                self.accept(cx);
                return true;
            }
            Key::Tab => {
                let fields = [
                    Focus::Family,
                    Focus::Style,
                    Focus::Size,
                    Focus::Strikeout,
                    Focus::Underline,
                    Focus::Color,
                    Focus::Script,
                    Focus::Ok,
                    Focus::Cancel,
                ];
                let index = fields.iter().position(|f| *f == self.focus).unwrap_or(0);
                let next = if m.shift {
                    (index + fields.len() - 1) % fields.len()
                } else {
                    (index + 1) % fields.len()
                };
                self.set_focus(fields[next], cx);
                return true;
            }
            _ => {}
        }
        match self.focus {
            Focus::Family => match event.key {
                Key::Up => self.move_family(-1),
                Key::Down => self.move_family(1),
                Key::Home => self.move_family(-(self.family as i32)),
                Key::End => self.move_family(self.families.len() as i32),
                Key::Backspace => return self.backspace(),
                Key::Char(c) => return self.typed(&c.to_string()),
                _ => return false,
            },
            Focus::Style => match event.key {
                Key::Up | Key::Left => {
                    self.choose_style(0);
                    cx.request_redraw();
                    return true;
                }
                Key::Down | Key::Right => {
                    self.choose_style(1);
                    cx.request_redraw();
                    return true;
                }
                Key::Backspace => return self.backspace(),
                Key::Char(c) => return self.typed(&c.to_string()),
                _ => return false,
            },
            Focus::Size => match event.key {
                Key::Up => self.move_size(-1),
                Key::Down => self.move_size(1),
                Key::Home => self.move_size(-(self.size_index() as i32)),
                Key::End => self.move_size(self.sizes().len() as i32),
                Key::Backspace => return self.backspace(),
                Key::Char(c) => return self.typed(&c.to_string()),
                _ => return false,
            },
            Focus::Strikeout | Focus::Underline => {
                if event.key != Key::Space {
                    return false;
                }
                if self.focus == Focus::Strikeout {
                    self.strikeout = !self.strikeout;
                } else {
                    self.underline = !self.underline;
                }
            }
            Focus::Color => match event.key {
                Key::Left | Key::Up => self.cycle_color(-1),
                Key::Right | Key::Down => self.cycle_color(1),
                _ => return false,
            },
            Focus::Script => return false,
            Focus::Ok => {
                if event.key == Key::Space {
                    self.accept(cx);
                } else {
                    return false;
                }
            }
            Focus::Cancel => {
                if event.key == Key::Space {
                    self.cancel(cx);
                } else {
                    return false;
                }
            }
        }
        cx.request_redraw();
        true
    }
}

impl<M: 'static> FontDialog<M> {
    fn paint_field(
        &self,
        cx: &mut PaintCx<'_>,
        field: Rect,
        text: &str,
        focus: Focus,
        dropdown: bool,
    ) {
        let s = cx.scheme;
        let style = cx.ui_style();
        if !cx.nine_slice_named("Edit.Field.Normal", field) {
            cx.list().fill_rect(field, s.window);
            cx.edge(field, Edge::Sunken);
        }
        let inner = field.inset(3);
        let available = inner.width.saturating_sub(if dropdown { 18 } else { 0 });
        let shown = ellipsize(cx.text.font, text, available, style);
        cx.text(
            Point::new(inner.x, inner.y),
            &shown,
            s.window_text,
            style,
            None,
        );
        if self.focus == focus && !dropdown {
            let width = measure(cx.text.font, &shown, style).width;
            cx.list().fill_rect(
                Rect::new(inner.x + width, field.y + 3, 1, (field.height - 6).max(1)),
                s.window_text,
            );
        }
        if dropdown {
            let arrow = Rect::new(field.right() - 16, field.y + 1, 15, field.height - 2);
            if !cx.nine_slice_named("ComboBox.DropButton.Normal", arrow) {
                cx.list().fill_rect(arrow, s.button_face);
                cx.edge(arrow, Edge::Raised);
                crate::scroll::arrow_button(cx, arrow, &crate::scroll::DOWN, false, true);
            } else {
                cx.nine_slice_named("ComboBox.Arrow.Normal", arrow);
            }
        }
        if self.focus == focus {
            cx.focus_rect(field.inset(1));
        }
    }

    fn paint_color_field(&self, cx: &mut PaintCx<'_>, field: Rect) {
        self.paint_field(cx, field, "", Focus::Color, true);
        let side = (field.height - 6).clamp(3, 14);
        let swatch = Rect::new(field.x + 3, field.y + (field.height - side) / 2, side, side);
        cx.list().fill_rect(swatch, self.color);
        cx.frame_rect(swatch, cx.scheme.window_text);
        let name = COLORS
            .iter()
            .position(|color| *color == self.color)
            .map_or(self.strings.custom_color.as_ref(), |index| {
                self.colors.names[index].as_ref()
            });
        let style = cx.ui_style();
        let x = swatch.right() + 4;
        cx.text(
            Point::new(x, field.y + 3),
            name,
            cx.scheme.window_text,
            style,
            None,
        );
        if self.focus == Focus::Color {
            cx.focus_rect(field.inset(1));
        }
    }

    fn paint_combo(&self, cx: &mut PaintCx<'_>, field: Rect, list: Rect, text: &str, focus: Focus) {
        let s = cx.scheme;
        self.paint_field(cx, field, text, focus, false);
        // The list is always open, as in the XP capture: a sunken white field with rows.
        if !cx.nine_slice_named("ListBox.Field.Normal", list) {
            cx.list().fill_rect(list, s.window);
            cx.frame_rect(list, s.window_frame);
        }
    }

    fn paint_rows(
        &self,
        cx: &mut PaintCx<'_>,
        list: Rect,
        top: usize,
        rows: &[String],
        selected: usize,
        focus: Focus,
    ) {
        let s = cx.scheme;
        let style = cx.ui_style();
        let row_height = LIST_ROW;
        let count = Layout::rows(list, row_height);
        let line = measure(cx.text.font, "Ag", style).height;
        cx.list().push_clip(list);
        for row in 0..count {
            let index = top + row;
            let Some(text) = rows.get(index) else {
                break;
            };
            let rect = Rect::new(
                list.x,
                list.y + row as i32 * row_height,
                list.width,
                row_height,
            );
            let highlighted = index == selected;
            if highlighted && !cx.nine_slice_named("ListBox.Item.Selected", rect) {
                cx.list().fill_rect(rect, s.highlight);
            }
            let color = if highlighted {
                cx.text_color_named("ListBox.Item.Selected", s.highlight_text)
            } else {
                s.window_text
            };
            let text = ellipsize(cx.text.font, text, rect.width - 6, style);
            cx.text(
                Point::new(rect.x + 3, rect.y + (row_height - line) / 2),
                &text,
                color,
                style,
                None,
            );
        }
        cx.list().pop_clip();
        if focus == self.focus {
            cx.focus_rect(list);
        }
    }

    fn paint_check(
        &self,
        cx: &mut PaintCx<'_>,
        rect: Rect,
        caption: &str,
        checked: bool,
        focus: Focus,
    ) {
        let s = cx.scheme;
        let style = cx.ui_style();
        let box_rect = Rect::new(rect.x, rect.y, 13, 13);
        if !cx.nine_slice_named(
            if checked {
                "Button.CheckBox.CheckedNormal"
            } else {
                "Button.CheckBox.UncheckedNormal"
            },
            box_rect,
        ) {
            cx.list().fill_rect(box_rect, s.window);
            cx.edge(box_rect, Edge::Sunken);
            if checked {
                cx.list()
                    .pattern(box_rect.origin() + Point::new(3, 3), &CHECK, s.window_text);
            }
        }
        let (text, underline) = parse_mnemonic(caption);
        let size = measure(cx.text.font, &text, style);
        cx.text(
            Point::new(rect.x + 18, rect.y + (rect.height - size.height) / 2),
            &text,
            s.button_text,
            style,
            cx.underline(underline),
        );
        if self.focus == focus {
            cx.focus_rect(Rect::new(rect.x, rect.y, 18 + size.width + 2, rect.height));
        }
    }
}

/// The 5×5 check mark in a 13 px box.
const CHECK: [&str; 5] = ["....#", "...#.", ".#.#.", "###..", ".#..."];

impl<M: 'static> Widget<M> for FontDialog<M> {}

impl<M: Send + 'static> crate::Ui<M> {
    /// Shows a modal ChooseFont dialog over `owner`, using the faces [`crate::Ui::font_families`]
    /// reports (app-supplied faces, or the bundled faces when the app set no fonts). OK sends
    /// the typed [`FontChoice`] through `on_ok` and closes the form;
    /// Cancel, Esc and the close button close it without a message.
    pub fn font_dialog(
        &mut self,
        owner: crate::FormId,
        initial: FontChoice,
        on_ok: impl Fn(FontChoice) -> M + 'static,
    ) -> crate::FormId {
        let families = self.font_families();
        let caption = self.strings.font_dialog.caption.as_ref().to_owned();
        let mut form = self
            .form()
            .caption(caption)
            .size(443, 360)
            .border(crate::frame::BorderStyle::Dialog)
            .modal(owner)
            .centered();
        form.add(
            FontDialog::new(families, initial)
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
    fn the_sample_field_stays_below_the_group_caption() {
        let group = Rect::new(167, 169, 174, 64);
        let field = sample_field(group);
        assert!(
            field.y >= group.y + 16,
            "the field starts under the caption line"
        );
        assert!(field.right() <= group.right() - 8);
        assert!(field.bottom() <= group.bottom() - 4);
    }
}
