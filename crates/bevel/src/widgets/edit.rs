//! The single-line edit box (Win32 `EDIT`, VCL's `TEdit`).

use std::cell::Cell;

use crate::{
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    popup::Placement,
    text::{Font, TextStyle, measure, prefix_widths},
    theme::Edge,
    widget::{
        Accessible, Base, EditAction, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

/// The text, caret and selection of an edit box, with Win32's single-level undo. Positions
/// are char indices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EditText {
    text: String,
    /// Where the caret is; the selection runs from `anchor` to `caret`.
    caret: usize,
    anchor: usize,
    /// The state before the last edit. Undo swaps it with the current state, so a second
    /// undo redoes, as in a Win32 edit control.
    undo: Option<Snapshot>,
    /// Whether typing continues the same undo step.
    typing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    text: String,
    caret: usize,
    anchor: usize,
}

/// What an editing key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Home,
    End,
}

fn is_space(c: char) -> bool {
    c.is_whitespace()
}

impl EditText {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            ..Self::default()
        }
    }

    /// The field's text.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.text.chars().count()
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// The selection as an ordered char range.
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    pub fn selected_text(&self) -> String {
        let (start, end) = self.selection();
        self.text.chars().skip(start).take(end - start).collect()
    }

    fn byte(&self, index: usize) -> usize {
        self.text
            .char_indices()
            .nth(index)
            .map_or(self.text.len(), |(i, _)| i)
    }

    /// Replaces the whole text without an undo step and puts the caret at the end.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_owned();
        self.caret = self.len();
        self.anchor = self.caret;
        self.undo = None;
        self.typing = false;
    }

    /// Moves the caret to `index`; with `extend`, the selection's other end stays.
    pub fn set_caret(&mut self, index: usize, extend: bool) {
        self.caret = index.min(self.len());
        if !extend {
            self.anchor = self.caret;
        }
        self.typing = false;
    }

    pub fn select(&mut self, anchor: usize, caret: usize) {
        self.anchor = anchor.min(self.len());
        self.caret = caret.min(self.len());
        self.typing = false;
    }

    /// Selects the whole text.
    pub fn select_all(&mut self) {
        self.select(0, self.len());
    }

    /// Selects the word at `index` and the spaces after it, as a double-click does.
    pub fn select_word(&mut self, index: usize) {
        let start = self.word_start(index.min(self.len()));
        let end = self.next_word(start);
        self.select(start, end);
    }

    /// The start and end (exclusive) of the logical line containing `index`; the end is the
    /// index of the `\n` that ends the line, or the text's length for the last line.
    pub fn line_bounds(&self, index: usize) -> (usize, usize) {
        let chars: Vec<char> = self.text.chars().collect();
        let index = index.min(chars.len());
        let mut start = index;
        while start > 0 && chars[start - 1] != '\n' {
            start -= 1;
        }
        let mut end = index;
        while end < chars.len() && chars[end] != '\n' {
            end += 1;
        }
        (start, end)
    }

    /// Selects the logical line containing `index` and its line break, as a triple-click in
    /// a multiline edit does (the break goes along, so typing replaces the whole line).
    pub fn select_line(&mut self, index: usize) {
        let (start, end) = self.line_bounds(index.min(self.len()));
        let end = if end < self.len() { end + 1 } else { end };
        self.select(start, end);
    }

    /// Selects the word at `index` and the spaces after it without crossing the line break,
    /// as a double-click in a multiline edit does.
    pub fn select_word_on_line(&mut self, index: usize) {
        let (line_start, line_end) = self.line_bounds(index.min(self.len()));
        let chars: Vec<char> = self.text.chars().collect();
        let mut index = index.clamp(line_start, line_end);
        if index == line_end {
            // Clicking past the end of the line selects its last word.
            while index > line_start && is_space(chars[index - 1]) {
                index -= 1;
            }
        }
        let mut start = index;
        if index < line_end && is_space(chars[index]) {
            while start > line_start && is_space(chars[start - 1]) {
                start -= 1;
            }
            let mut end = index;
            while end < line_end && is_space(chars[end]) {
                end += 1;
            }
            self.select(start, end);
            return;
        }
        while start > line_start && !is_space(chars[start - 1]) {
            start -= 1;
        }
        let mut end = index;
        while end < line_end && !is_space(chars[end]) {
            end += 1;
        }
        while end < line_end && is_space(chars[end]) {
            end += 1;
        }
        self.select(start, end);
    }

    /// The start of the word containing (or just before) `index`.
    fn word_start(&self, index: usize) -> usize {
        let chars: Vec<char> = self.text.chars().collect();
        let mut i = index.min(chars.len());
        if i < chars.len() && is_space(chars[i]) {
            // In a run of spaces: the run is its own "word".
            while i > 0 && is_space(chars[i - 1]) {
                i -= 1;
            }
            return i;
        }
        while i > 0 && !is_space(chars[i - 1]) {
            i -= 1;
        }
        i
    }

    /// Ctrl+Right: the start of the next word, after the rest of this word and any spaces.
    fn next_word(&self, index: usize) -> usize {
        let chars: Vec<char> = self.text.chars().collect();
        let mut i = index;
        while i < chars.len() && !is_space(chars[i]) {
            i += 1;
        }
        while i < chars.len() && is_space(chars[i]) {
            i += 1;
        }
        i
    }

    /// Ctrl+Left: the start of this word, or of the previous one if already at a start.
    fn previous_word(&self, index: usize) -> usize {
        let chars: Vec<char> = self.text.chars().collect();
        let mut i = index;
        while i > 0 && is_space(chars[i - 1]) {
            i -= 1;
        }
        while i > 0 && !is_space(chars[i - 1]) {
            i -= 1;
        }
        i
    }

    fn target(&self, motion: Motion) -> usize {
        match motion {
            Motion::Left => self.caret.saturating_sub(1),
            Motion::Right => (self.caret + 1).min(self.len()),
            Motion::WordLeft => self.previous_word(self.caret),
            Motion::WordRight => self.next_word(self.caret),
            Motion::Home => 0,
            Motion::End => self.len(),
        }
    }

    /// Moves the caret. Without `extend`, Left and Right first collapse a selection to its
    /// start or end, as Win32 does.
    pub fn motion(&mut self, motion: Motion, extend: bool) {
        if !extend && self.has_selection() {
            let (start, end) = self.selection();
            match motion {
                Motion::Left => return self.set_caret(start, false),
                Motion::Right => return self.set_caret(end, false),
                _ => {}
            }
        }
        let target = self.target(motion);
        self.set_caret(target, extend);
    }

    fn checkpoint(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.undo = Some(Snapshot {
                text: self.text.clone(),
                caret: self.caret,
                anchor: self.anchor,
            });
        }
        self.typing = typing;
    }

    /// Replaces character range `start..end` with `text` as one undoable programmatic edit
    /// and puts the caret after it. Returns whether anything changed.
    pub fn replace_char_range(&mut self, start: usize, end: usize, text: &str) -> bool {
        let start = start.min(self.len());
        let end = end.min(self.len()).max(start);
        if start == end && text.is_empty() {
            return false;
        }
        self.checkpoint(false);
        let (a, b) = (self.byte(start), self.byte(end));
        self.text.replace_range(a..b, text);
        self.caret = start + text.chars().count();
        self.anchor = self.caret;
        true
    }

    /// Replaces the selection with `text`, keeping the total within `max_len` chars (0: no
    /// limit). Returns whether anything changed. `typing` groups consecutive typed characters
    /// into one undo step.
    pub fn insert(&mut self, text: &str, max_len: usize, typing: bool) -> bool {
        let (start, end) = self.selection();
        let room = if max_len == 0 {
            usize::MAX
        } else {
            max_len.saturating_sub(self.len() - (end - start))
        };
        let text: String = text.chars().take(room).collect();
        if text.is_empty() && start == end {
            return false;
        }
        self.checkpoint(typing);
        let (a, b) = (self.byte(start), self.byte(end));
        self.text.replace_range(a..b, &text);
        self.caret = start + text.chars().count();
        self.anchor = self.caret;
        true
    }

    /// Deletes the selection, or else from the caret to where `motion` would move it.
    pub fn delete(&mut self, motion: Motion) -> bool {
        if !self.has_selection() {
            let target = self.target(motion);
            if target == self.caret {
                return false;
            }
            self.anchor = target;
        }
        self.insert("", 0, false)
    }

    /// Swaps the text with the state before the last edit. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.undo.take() else {
            return false;
        };
        let current = Snapshot {
            text: std::mem::replace(&mut self.text, snapshot.text),
            caret: self.caret,
            anchor: self.anchor,
        };
        // Win32 selects the text that came back.
        self.caret = snapshot.caret.min(self.len());
        self.anchor = snapshot.anchor.min(self.len());
        self.undo = Some(current);
        self.typing = false;
        true
    }

    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }

    /// The text as drawn: password characters in place of the real ones.
    fn display(&self, password: Option<char>) -> String {
        match password {
            Some(c) => std::iter::repeat_n(c, self.len()).collect(),
            None => self.text.clone(),
        }
    }
}

/// The commands of the built-in text-control context menu (Win32's system EDIT menu).
pub(crate) const TEXT_MENU_UNDO: u64 = 0;
pub(crate) const TEXT_MENU_CUT: u64 = 1;
pub(crate) const TEXT_MENU_COPY: u64 = 2;
pub(crate) const TEXT_MENU_PASTE: u64 = 3;
pub(crate) const TEXT_MENU_DELETE: u64 = 4;
pub(crate) const TEXT_MENU_SELECT_ALL: u64 = 5;

/// What the built-in text menu enables, from the control's state.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TextMenuState {
    pub can_undo: bool,
    pub has_selection: bool,
    pub read_only: bool,
    /// The clipboard had text when the menu opened.
    pub clipboard: bool,
    pub empty: bool,
    /// The whole text is selected, so Select All has nothing to add.
    pub all_selected: bool,
}

/// The Win32 EDIT control's context menu: Undo, Cut, Copy, Paste, Delete, Select All, with
/// the items enabled from `state`.
pub(crate) fn text_context_menu<M>(
    state: TextMenuState,
    strings: &crate::strings::EditMenuStrings,
) -> Menu<M> {
    let mut menu = Menu::new();
    for item in text_context_menu_items(state, strings) {
        menu = menu.item(item);
    }
    menu
}

/// The built-in text menu's items as a list, so a widget can put app items before them
/// and keep the normal edit commands below.
pub(crate) fn text_context_menu_items<M>(
    state: TextMenuState,
    strings: &crate::strings::EditMenuStrings,
) -> Vec<MenuItem<M>> {
    vec![
        MenuItem::new(strings.undo.as_ref())
            .command(TEXT_MENU_UNDO)
            .enabled(state.can_undo),
        crate::menu::separator_item(),
        MenuItem::new(strings.cut.as_ref())
            .command(TEXT_MENU_CUT)
            .enabled(state.has_selection && !state.read_only),
        MenuItem::new(strings.copy.as_ref())
            .command(TEXT_MENU_COPY)
            .enabled(state.has_selection),
        MenuItem::new(strings.paste.as_ref())
            .command(TEXT_MENU_PASTE)
            .enabled(state.clipboard && !state.read_only),
        MenuItem::new(strings.delete.as_ref())
            .command(TEXT_MENU_DELETE)
            .enabled(state.has_selection && !state.read_only),
        crate::menu::separator_item(),
        MenuItem::new(strings.select_all.as_ref())
            .command(TEXT_MENU_SELECT_ALL)
            .enabled(!state.empty && !state.all_selected),
    ]
}

/// A single-line edit box (VCL's `TEdit`).
///
/// Typing, selection with the mouse and keyboard, the clipboard (Ctrl+X/C/V, Shift+Del,
/// Ctrl+Ins, Shift+Ins) and single-level undo (Ctrl+Z, which redoes when pressed again) work
/// as in a Win32 edit control. Tabbing into an edit box selects its text.
///
/// `Edit<M>` is generic over the app's message type `M`; when storing a handle in app
/// state, write `Handle<Edit<Msg>>` (the builder infers it when added to a form).
#[doc(alias = "textbox")]
#[doc(alias = "TextBox")]
#[doc(alias = "TEdit")]
pub struct Edit<M> {
    base: Base,
    text: EditText,
    max_length: usize,
    read_only: bool,
    /// Cue banner text shown in gray while the box is empty (Win32's `EM_SETCUEBANNER`).
    placeholder: String,
    password: Option<char>,
    on_change: Option<Box<dyn Fn(String) -> M>>,
    /// Sent when the focused edit box receives Esc (see [`Edit::on_escape`]).
    on_escape: Option<Box<dyn Fn() -> M>>,
    /// The left button is down: dragging extends the selection.
    selecting: bool,
    /// Whether a selection can be dragged and text dropped in (a plain EDIT control had no
    /// drag and drop, so this is off by default).
    drag_and_drop: bool,
    /// While a dragged payload is over the edit: where it would be inserted.
    drop_caret: Option<usize>,
    /// IME composition text shown at the caret.
    preedit: String,
    focused: bool,
    /// How far the text is scrolled left, in pixels (kept by `paint`).
    scroll: Cell<i32>,
    /// From the last paint: where the caret is, for the IME.
    caret_rect: Cell<Option<Rect>>,
    /// Whether it draws its sunken border (not inside a combo box).
    frame: bool,
    /// Where unscrolled text starts (Classic's fixed origin, or a combo box's).
    text_origin: Point,
    /// Where the last paint started the text: the theme part's content margin or
    /// `text_origin`. Hit testing uses the same origin.
    painted_origin: Cell<Point>,
}

impl<M> std::fmt::Debug for Edit<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Edit")
            .field("base", &self.base)
            .field("text", &self.text.text())
            .field("placeholder", &self.placeholder)
            .field("read_only", &self.read_only)
            .finish_non_exhaustive()
    }
}

/// The sunken border's width.
const BORDER: i32 = 2;
/// Space between the border and the text, on the left and right.
const MARGIN: i32 = 1;
/// Where unscrolled text starts inside the widget: single-line edit text is top-aligned,
/// one pixel inside the border.
const TEXT_ORIGIN: Point = Point::new(BORDER + MARGIN, BORDER + 1);

/// The x of each caret position in `text`, from 0 to the full width.
fn caret_positions(text: &str, font: Option<&Font>, style: TextStyle) -> Vec<i32> {
    prefix_widths(font, text, style)
}

impl<M: 'static> Edit<M> {
    /// A 121-pixel-wide edit box, VCL's default. It is AutoSize like VCL's: its height
    /// follows the font (21 pixels for 8-point MS Sans Serif).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Edit, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(Edit::new("").bounds(10, 10, 180, 21));
    /// # }
    /// ```
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            base: Base {
                auto_size: true,
                ..Base::with_size(121, 21)
            },
            text: EditText::new(&text),
            max_length: 0,
            read_only: false,
            placeholder: String::new(),
            password: None,
            on_change: None,
            on_escape: None,
            selecting: false,
            drag_and_drop: false,
            drop_caret: None,
            preedit: String::new(),
            focused: false,
            scroll: Cell::new(0),
            caret_rect: Cell::new(None),
            frame: true,
            text_origin: TEXT_ORIGIN,
            painted_origin: Cell::new(TEXT_ORIGIN),
        }
    }

    common_widget_methods!();

    /// The most characters the user can enter; 0 means no limit.
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = max_length;
        self
    }

    /// The user can select and copy the text but not change it.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Lets the user drag the selection and drop text into the box. Off by default: a plain
    /// Win32 EDIT control had no built-in drag and drop ([`Memo`](crate::widgets::Memo),
    /// RichEdit, has it on by default).
    pub fn drag_and_drop(mut self, enabled: bool) -> Self {
        self.drag_and_drop = enabled;
        self
    }

    /// Sets the cue banner text painted in gray inside the empty box, with the same
    /// padding and font as normal text. Win32's `EM_SETCUEBANNER` (with
    /// `fShowWhenFocused`): it is shown both unfocused and focused while the text is empty,
    /// and is never part of [`text`](Self::text).
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets or clears the cue banner text without sending a message.
    pub fn set_placeholder(&mut self, placeholder: impl Into<String>) {
        self.placeholder = placeholder.into();
    }

    /// The cue banner text shown while the box is empty.
    pub fn placeholder(&self) -> &str {
        &self.placeholder
    }

    /// Shows this character in place of each typed one, and disables copying.
    pub fn password(mut self, c: char) -> Self {
        self.password = Some(c);
        self
    }

    /// Sends `message(text)` whenever the user changes the text.
    pub fn on_change(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message` when the focused edit box receives Esc. The key is consumed, so the
    /// form's `on_key` and cancel button do not see it; clear the filter or text in `update`.
    /// Without a handler Esc goes to the form's `on_key` and then clicks the dialog's cancel
    /// button.
    pub fn on_escape(mut self, message: M) -> Self
    where
        M: Clone,
    {
        self.on_escape = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when Esc is pressed in the edit box.
    pub fn on_escape_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_escape = Some(Box::new(message));
        self
    }

    /// The field's text.
    pub fn text(&self) -> &str {
        self.text.text()
    }

    /// The IME composition text shown at the caret, empty when no composition is active.
    pub fn preedit_text(&self) -> &str {
        &self.preedit
    }

    /// Replaces the text without sending a message, and clears the undo step.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text.set_text(&text.into());
    }

    /// The caret's character index (Memo has the same accessor).
    pub fn caret(&self) -> usize {
        self.text.caret()
    }

    /// The selection as an ordered char range.
    pub fn selection(&self) -> (usize, usize) {
        self.text.selection()
    }

    /// Drops the focus without an event context, for a grid that paints a passive editor for
    /// its selected row (no caret or selection band).
    pub(crate) fn clear_focus(&mut self) {
        self.focused = false;
        self.selecting = false;
        self.preedit.clear();
    }

    /// Makes the field read-only or editable again.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// Whether the field is read-only.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Whether Ctrl+Z has something to undo (or redo).
    pub fn can_undo(&self) -> bool {
        self.text.can_undo()
    }

    /// The selected text.
    pub fn selected_text(&self) -> String {
        self.text.selected_text()
    }

    /// Selects chars `start..end`.
    pub fn set_selection(&mut self, start: usize, end: usize) {
        self.text.select(start, end);
    }

    /// Selects the whole text.
    pub fn select_all(&mut self) {
        self.text.select_all();
    }

    /// No border, text at `origin`: the edit box inside a combo box.
    /// Moves the text origin after construction (a combo box's leading icon).
    pub(crate) fn set_text_origin(&mut self, origin: Point) {
        self.text_origin = origin;
        self.painted_origin.set(origin);
    }

    pub(crate) fn frameless(mut self, origin: Point) -> Self {
        self.frame = false;
        self.text_origin = origin;
        self.painted_origin.set(origin);
        self
    }

    fn changed(&self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_change {
            cx.emit(message(self.text.text().to_owned()));
        }
        cx.request_redraw();
    }

    /// The caret position under a widget-relative point.
    fn hit(&self, point: Point, font: Option<&Font>, style: TextStyle) -> usize {
        let x = point.x - self.painted_origin.get().x + self.scroll.get();
        let positions = caret_positions(&self.text.display(self.password), font, style);
        let mut best = 0;
        for (i, pair) in positions.windows(2).enumerate() {
            let middle = (pair[0] + pair[1]) / 2;
            if x >= middle {
                best = i + 1;
            }
        }
        best.min(self.text.len())
    }

    fn copy(&self, cx: &mut EventCx<'_, M>) {
        if self.password.is_none() && self.text.has_selection() {
            cx.copy(self.text.selected_text());
        }
    }

    fn cut(&mut self, cx: &mut EventCx<'_, M>) {
        if self.read_only || self.password.is_some() || !self.text.has_selection() {
            return;
        }
        cx.copy(self.text.selected_text());
        if self.text.delete(Motion::Left) {
            self.changed(cx);
        }
    }

    fn edit_key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        let m = event.modifiers;
        let extend = m.shift;
        if event.key == Key::Escape {
            if let Some(message) = &self.on_escape {
                cx.emit(message());
                return true;
            }
            return false;
        }
        // macOS: Command+arrows go to the ends of the line.
        let line_end = crate::is_macos() && m.logo;
        let motion = |plain: Motion, word: Motion, end: Motion| {
            if line_end {
                end
            } else if m.word() {
                word
            } else {
                plain
            }
        };
        match event.key {
            Key::Left | Key::Up => {
                self.text
                    .motion(motion(Motion::Left, Motion::WordLeft, Motion::Home), extend);
            }
            Key::Right | Key::Down => {
                self.text.motion(
                    motion(Motion::Right, Motion::WordRight, Motion::End),
                    extend,
                );
            }
            Key::Home => self.text.motion(Motion::Home, extend),
            Key::End => self.text.motion(Motion::End, extend),
            Key::Backspace if !self.read_only => {
                let target = motion(Motion::Left, Motion::WordLeft, Motion::Home);
                if self.text.delete(target) {
                    self.changed(cx);
                }
            }
            Key::Delete if m.shift => self.cut(cx),
            Key::Delete if !self.read_only => {
                let target = motion(Motion::Right, Motion::WordRight, Motion::End);
                if self.text.delete(target) {
                    self.changed(cx);
                }
            }
            Key::Insert if m.command() => self.copy(cx),
            Key::Insert if m.shift && !self.read_only => cx.request_paste(),
            Key::Char('a') if m.command() => {
                // The Edit control's keyboard interface documents Ctrl+A for multiline
                // edits; XP's single-line edit ignores it and Vista's supports it. macOS
                // Command+A selects all as everywhere on that platform.
                if crate::is_macos() || cx.vista {
                    self.text.select_all();
                } else {
                    return false;
                }
            }
            Key::Char('c') if m.command() => self.copy(cx),
            Key::Char('x') if m.command() => self.cut(cx),
            Key::Char('v') if m.command() && !self.read_only => cx.request_paste(),
            Key::Char('z') if m.command() && !self.read_only => {
                if self.text.undo() {
                    self.changed(cx);
                }
            }
            Key::Backspace | Key::Delete | Key::Insert => {}
            _ => return false,
        }
        cx.request_redraw();
        true
    }
}

impl<M: 'static> WidgetImpl<M> for Edit<M> {
    fn cursor(&self, _point: Point) -> crate::widget::Cursor {
        crate::widget::Cursor::Text
    }

    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Edit,
            name: String::new(),
            value: Some(if self.password.is_some() {
                String::new()
            } else {
                self.text.text().to_owned()
            }),
            checked: None,
            description: None,
        }
    }

    fn a11y_set_value(&mut self, value: &str, cx: &mut EventCx<'_, M>) -> bool {
        if self.read_only || self.password.is_some() {
            return false;
        }
        if self.text.text() == value {
            return true;
        }
        self.text.set_text(value);
        self.selecting = false;
        self.preedit.clear();
        self.changed(cx);
        true
    }

    fn edit_action_enabled(&self, action: EditAction, clipboard: bool) -> bool {
        match action {
            EditAction::Cut => {
                !self.read_only && self.password.is_none() && self.text.has_selection()
            }
            EditAction::Copy => self.password.is_none() && self.text.has_selection(),
            EditAction::Paste => clipboard && !self.read_only,
            EditAction::Delete => !self.read_only && self.text.has_selection(),
            EditAction::SelectAll => {
                self.text.len() > 0 && self.text.selection() != (0, self.text.len())
            }
        }
    }

    fn edit_action(&mut self, action: EditAction, cx: &mut EventCx<'_, M>) -> bool {
        match action {
            EditAction::Cut => {
                if !self.edit_action_enabled(action, true) {
                    return false;
                }
                self.cut(cx);
                cx.request_redraw();
                true
            }
            EditAction::Copy => {
                if !self.edit_action_enabled(action, true) {
                    return false;
                }
                self.copy(cx);
                true
            }
            EditAction::Paste => {
                if self.read_only {
                    return false;
                }
                cx.request_paste();
                true
            }
            EditAction::Delete => {
                if !self.edit_action_enabled(action, true) {
                    return false;
                }
                if self.text.delete(Motion::Right) {
                    self.changed(cx);
                    cx.request_redraw();
                    true
                } else {
                    false
                }
            }
            EditAction::SelectAll => {
                if self.text.len() == 0 {
                    return false;
                }
                self.text.select_all();
                cx.request_redraw();
                true
            }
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
            enter: false,
            tabs: false,
        }
    }

    /// AutoSize keeps the width and fits the height to the font, as VCL does.
    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        let height = measure(font, "", style).height;
        Some(Size::new(self.base.bounds.width, height + 8))
    }

    fn preferred_size_themed(
        &self,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &crate::theme::ThemeMetrics,
    ) -> Option<Size> {
        if metrics.edit_height > 0 {
            return Some(Size::new(self.base.bounds.width, metrics.edit_height));
        }
        self.preferred_size(font, style)
    }

    fn caret(&self) -> Option<Rect> {
        self.caret_rect.get()
    }

    fn context_menu(&mut self, at: Point, cx: &mut EventCx<'_, M>) -> bool {
        let (start, end) = self.text.selection();
        let len = self.text.len();
        let menu = text_context_menu(
            TextMenuState {
                can_undo: self.text.can_undo(),
                has_selection: start != end,
                read_only: self.read_only,
                clipboard: cx.clipboard_has_text,
                empty: len == 0,
                all_selected: len > 0 && start == 0 && end == len,
            },
            &cx.strings.edit_menu,
        );
        cx.popup_widget_menu(
            menu,
            Rect::from_origin_size(at, Size::new(0, 0)),
            Placement::At,
        );
        true
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        match command {
            TEXT_MENU_UNDO => {
                if self.text.undo() {
                    self.changed(cx);
                }
            }
            TEXT_MENU_CUT => self.cut(cx),
            TEXT_MENU_COPY => self.copy(cx),
            TEXT_MENU_PASTE => {
                if !self.read_only {
                    cx.request_paste();
                }
            }
            TEXT_MENU_DELETE => {
                if !self.read_only && self.text.delete(Motion::Right) {
                    self.changed(cx);
                }
            }
            TEXT_MENU_SELECT_ALL => {
                self.text.select_all();
                cx.request_redraw();
            }
            _ => {}
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let s = cx.scheme;
        let enabled = self.base.enabled;
        let part_name = if !enabled {
            "Edit.Field.Disabled"
        } else if self.read_only {
            "Edit.Field.ReadOnly"
        } else {
            "Edit.Field.Normal"
        };
        let style = cx.ui_style();
        let height = cx.measure("", style).height;
        let themed = self.frame && cx.nine_slice_named(part_name, rect);
        let (inner, offset, visible) = if themed {
            let m = cx.content_margins_named(part_name);
            let inner = Rect::new(
                rect.x + m.left,
                rect.y + m.top,
                (rect.width - m.left - m.right).max(1),
                (rect.height - m.top - m.bottom).max(1),
            );
            (inner, Point::new(m.left, m.top), inner.width)
        } else {
            // Disabled and read-only boxes get the face color (`WM_CTLCOLORSTATIC`).
            let background = if enabled && !self.read_only {
                s.window
            } else {
                s.button_face
            };
            cx.list().fill_rect(rect, background);
            let inner = if self.frame {
                cx.edge(rect, Edge::Sunken);
                rect.inset(BORDER)
            } else {
                rect
            };
            (inner, self.text_origin, (inner.width - 2 * MARGIN).max(1))
        };
        // A short box (such as a property-grid row) can have less content height
        // than a full line of the taller dark-scheme fonts: center the line and
        // clip to the border's interior instead of cutting the glyphs.
        let (offset, clip) = if inner.height < height {
            let dy = (inner.height - height).div_euclid(2);
            (
                Point::new(offset.x, (inner.y - rect.y) + dy),
                Rect::new(inner.x, rect.y + 1, inner.width, (rect.height - 2).max(1)),
            )
        } else {
            (offset, inner)
        };
        self.painted_origin.set(offset);

        // Caret positions of the displayed text, with the composition text at the caret.
        let display = self.text.display(self.password);
        let chars: Vec<char> = display.chars().collect();
        let positions = caret_positions(&display, cx.text.font, cx.ui_style());
        let caret_x = positions[self.text.caret().min(chars.len())];
        let preedit_width = cx.measure(&self.preedit, style).width;

        // Scroll to keep the caret (and the composition) visible.
        let total = positions.last().copied().unwrap_or(0) + preedit_width;
        let mut scroll = self.scroll.get().min((total + 1 - visible).max(0));
        let caret_end = caret_x + preedit_width;
        if caret_x < scroll {
            scroll = caret_x;
        } else if caret_end >= scroll + visible {
            scroll = caret_end - visible + 1;
        }
        self.scroll.set(scroll.max(0));
        let scroll = self.scroll.get();

        let origin = rect.origin() + offset - Point::new(scroll, 0);
        let caret_index = self.text.caret().min(chars.len());
        let before: String = chars[..caret_index].iter().collect();
        let after: String = chars[caret_index..].iter().collect();
        let after_x = caret_x + preedit_width;
        let text_color = if themed {
            cx.text_color_named(part_name, s.window_text)
        } else if enabled {
            s.window_text
        } else {
            s.gray_text
        };

        cx.list().push_clip(clip);
        if self.text.len() == 0 && self.preedit.is_empty() && !self.placeholder.is_empty() {
            cx.text(origin, &self.placeholder, s.gray_text, style, None);
        }
        cx.text(origin, &before, text_color, style, None);
        cx.text(
            origin + Point::new(after_x, 0),
            &after,
            text_color,
            style,
            None,
        );
        // The selection, drawn in the highlight colors only while focused.
        let (start, end) = self.text.selection();
        if self.focused && start != end && self.preedit.is_empty() {
            let (x0, x1) = (positions[start], positions[end.min(chars.len())]);
            let shift = |x: i32| if x > caret_x { x + preedit_width } else { x };
            let band = Rect::new(
                origin.x + shift(x0),
                origin.y,
                shift(x1) - shift(x0),
                height,
            );
            let (highlight, highlight_text) = (s.highlight, s.highlight_text);
            cx.list().fill_rect(band, highlight);
            let selected: String = chars[start..end.min(chars.len())].iter().collect();
            cx.text(
                Point::new(band.x, origin.y),
                &selected,
                highlight_text,
                style,
                None,
            );
        }
        if !self.preedit.is_empty() {
            let at = origin + Point::new(caret_x, 0);
            cx.text(at, &self.preedit, text_color, style, None);
            cx.list()
                .hline(at.x, at.y + height - 1, preedit_width, text_color);
        }
        let caret = Rect::new(origin.x + caret_x + preedit_width, origin.y, 1, height);
        self.caret_rect
            .set(Some(caret.translate(Point::new(-rect.x, -rect.y))));
        if let Some(index) = self.drop_caret {
            let x = positions[index.min(chars.len())];
            if enabled {
                cx.list()
                    .fill_rect(Rect::new(origin.x + x, origin.y, 1, height), s.window_text);
            }
        }
        if cx.focused && cx.caret_on && enabled {
            cx.list().fill_rect(caret, s.window_text);
        }
        cx.list().pop_clip();
    }

    fn drag_source(&self, _point: Point) -> Option<crate::DragData> {
        if !self.drag_and_drop || !self.text.has_selection() || self.password.is_some() {
            return None;
        }
        let range = self.text.selection();
        let text = self.text.selected_text();
        Some(crate::DragData::text(text.clone()).custom(crate::TextDrag { text, range }))
    }

    fn can_drop(&self, data: &crate::DragData, _point: Point) -> bool {
        self.drag_and_drop
            && !self.read_only
            && self.password.is_none()
            && !data.text.as_deref().unwrap_or("").is_empty()
    }

    fn drag_move(
        &mut self,
        data: &crate::DragData,
        point: Point,
        _effect: crate::DropEffect,
        cx: &mut EventCx<'_, M>,
    ) {
        if !self.can_drop(data, point) {
            return;
        }
        let index = self.hit(point, cx.font, cx.style);
        if self.drop_caret != Some(index) {
            self.drop_caret = Some(index);
            cx.request_redraw();
        }
    }

    fn drag_leave(&mut self, cx: &mut EventCx<'_, M>) {
        if self.drop_caret.take().is_some() {
            cx.request_redraw();
        }
    }

    fn drop_data(
        &mut self,
        data: &crate::DragData,
        point: Point,
        effect: crate::DropEffect,
        _from: Option<crate::widget::WidgetId>,
        cx: &mut EventCx<'_, M>,
    ) {
        if !self.can_drop(data, point) {
            return;
        }
        let Some(text) = data.text.clone() else {
            return;
        };
        // A single-line edit takes the first line, as a paste does.
        let text = text.split(['\r', '\n']).next().unwrap_or("").to_owned();
        let index = self
            .drop_caret
            .take()
            .unwrap_or_else(|| self.hit(point, cx.font, cx.style));
        let drag = data.downcast_ref::<crate::TextDrag>();
        let same = effect == crate::DropEffect::Move
            && drag.is_some_and(|drag| {
                drag.range == self.text.selection() && self.text.selected_text() == drag.text
            });
        let mut index = index;
        if same {
            let (start, end) = self.text.selection();
            if index >= end {
                index -= end - start;
            } else if index > start {
                index = start;
            }
            self.text.select(start, end);
            self.text.delete(Motion::Left);
        }
        self.text.set_caret(index, false);
        if self.text.insert(&text, self.max_length, false) {
            self.changed(cx);
            cx.request_redraw();
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let index = self.hit(event.position, cx.font, cx.style);
        match event.kind {
            PointerKind::Down => {
                let (start, end) = self.text.selection();
                if event.clicks == 1
                    && self.drag_and_drop
                    && start != end
                    && index >= start
                    && index <= end
                {
                    return;
                }
                self.selecting = true;
                match event.clicks {
                    2 => self.text.select_word(index),
                    3.. => self.text.select_all(),
                    _ => self.text.set_caret(index, event.shift),
                }
                cx.request_redraw();
            }
            PointerKind::Move if self.selecting => {
                self.text.set_caret(index, true);
                cx.request_redraw();
            }
            PointerKind::Up => self.selecting = false,
            _ => {}
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        self.edit_key(event, cx)
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.read_only {
            return;
        }
        if self.text.insert(text, self.max_length, true) {
            self.changed(cx);
        }
    }

    fn preedit(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.read_only {
            return;
        }
        self.preedit = text.to_owned();
        cx.request_redraw();
    }

    fn paste(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.read_only {
            return;
        }
        // A single-line edit box takes the clipboard text up to the first line break.
        let line = text.split(['\r', '\n']).next().unwrap_or("");
        if self.text.insert(line, self.max_length, false) {
            self.changed(cx);
        }
    }

    fn focus(&mut self, focused: bool, select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        if focused && select {
            self.text.select_all();
        }
        if !focused {
            self.selecting = false;
            self.preedit.clear();
        }
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for Edit<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(text: &str, caret: usize) -> EditText {
        let mut e = EditText::new(text);
        e.set_caret(caret, false);
        e
    }

    #[test]
    fn typing_replaces_the_selection() {
        let mut e = edit("hello world", 0);
        e.select(6, 11);
        assert!(e.insert("there", 0, true));
        assert_eq!(e.text(), "hello there");
        assert_eq!(e.caret(), 11);
    }

    #[test]
    fn max_length_truncates_insertions() {
        let mut e = edit("abc", 3);
        e.insert("defg", 5, false);
        assert_eq!(e.text(), "abcde");
        assert!(!e.insert("x", 5, false));
    }

    #[test]
    fn word_motions_skip_words_and_spaces() {
        let e = edit("one two  three", 0);
        assert_eq!(e.next_word(0), 4);
        assert_eq!(e.next_word(4), 9);
        assert_eq!(e.next_word(9), 14);
        assert_eq!(e.previous_word(14), 9);
        assert_eq!(e.previous_word(9), 4);
        assert_eq!(e.previous_word(6), 4);
        assert_eq!(e.previous_word(0), 0);
    }

    #[test]
    fn double_click_selects_the_word_and_its_trailing_spaces() {
        let mut e = edit("one two  three", 0);
        e.select_word(5);
        assert_eq!(e.selection(), (4, 9));
        assert_eq!(e.selected_text(), "two  ");
        e.select_word(13);
        assert_eq!(e.selected_text(), "three");
    }

    #[test]
    fn double_click_in_a_memo_stops_at_the_line_break() {
        let mut e = edit("one two\nthree", 0);
        e.select_word_on_line(5);
        assert_eq!(e.selected_text(), "two");
        e.select_word_on_line(7);
        assert_eq!(
            e.selected_text(),
            "two",
            "clicking past the end picks the last word"
        );
        e.select_word_on_line(9);
        assert_eq!(e.selected_text(), "three");
    }

    #[test]
    fn line_bounds_keep_the_newline_out_of_the_line() {
        let e = edit("one\ntwo", 0);
        assert_eq!(e.line_bounds(0), (0, 3));
        assert_eq!(e.line_bounds(3), (0, 3), "the newline ends the first line");
        assert_eq!(e.line_bounds(4), (4, 7));
    }

    #[test]
    fn arrows_collapse_a_selection_first() {
        let mut e = edit("abcdef", 0);
        e.select(1, 4);
        e.motion(Motion::Left, false);
        assert_eq!((e.caret(), e.has_selection()), (1, false));
        e.select(1, 4);
        e.motion(Motion::Right, false);
        assert_eq!(e.caret(), 4);
        e.motion(Motion::Home, true);
        assert_eq!(e.selection(), (0, 4));
    }

    #[test]
    fn backspace_and_ctrl_backspace() {
        let mut e = edit("one two", 7);
        assert!(e.delete(Motion::Left));
        assert_eq!(e.text(), "one tw");
        assert!(e.delete(Motion::WordLeft));
        assert_eq!(e.text(), "one ");
        let mut start = edit("abc", 0);
        assert!(!start.delete(Motion::Left));
    }

    #[test]
    fn undo_groups_typing_and_toggles() {
        let mut e = edit("", 0);
        for c in ["a", "b", "c"] {
            e.insert(c, 0, true);
        }
        assert_eq!(e.text(), "abc");
        assert!(e.undo());
        assert_eq!(e.text(), "", "one undo removes the whole run of typing");
        assert!(e.undo());
        assert_eq!(e.text(), "abc", "a second undo redoes");
        // Moving the caret ends the run.
        e.set_caret(1, false);
        e.insert("x", 0, true);
        e.undo();
        assert_eq!(e.text(), "abc");
    }

    #[test]
    fn handles_multibyte_text() {
        let mut e = edit("héllo", 2);
        e.insert("ü", 0, false);
        assert_eq!(e.text(), "héüllo");
        e.delete(Motion::Left);
        e.delete(Motion::Left);
        assert_eq!(e.text(), "hllo");
    }

    #[test]
    fn password_text_is_masked() {
        assert_eq!(EditText::new("abc").display(Some('*')), "***");
    }
}
