//! The multiline edit box (Win32 `ES_MULTILINE`, VCL's `TMemo`).

use std::cell::{Cell, RefCell, RefMut};

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    popup::Placement,
    scroll::{Orientation, SIZE as BAR, Scroll},
    text::{Font, TextStyle, measure},
    theme::{Edge, PartMargins},
    tooltip::Tooltip,
    widget::{
        Accessible, Base, EditAction, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

use super::completion::{
    self, CompletionContext, CompletionItem, CompletionState, CompletionStyle, CompletionTrigger,
    DEFAULT_ROWS, HintState, Signature, SignatureContext,
};
use super::edit::{
    EditText, Motion, TEXT_MENU_COPY, TEXT_MENU_CUT, TEXT_MENU_DELETE, TEXT_MENU_PASTE,
    TEXT_MENU_SELECT_ALL, TEXT_MENU_UNDO, TextMenuState, text_context_menu_items,
};

/// Which scroll bars a memo asks for (VCL's `TMemo.ScrollBars`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ScrollBars {
    /// No bars. The caret can still scroll the text, and the mouse wheel still scrolls it.
    #[default]
    None,
    /// A horizontal bar; ignored when [`Memo::word_wrap`] is on.
    Horizontal,
    /// A vertical bar (the display lines).
    Vertical,
    /// Both bars; the horizontal one is ignored when [`Memo::word_wrap`] is on.
    Both,
}

impl ScrollBars {
    fn vertical(self) -> bool {
        matches!(self, Self::Vertical | Self::Both)
    }

    fn horizontal(self) -> bool {
        matches!(self, Self::Horizontal | Self::Both)
    }
}

/// The sunken border's width in Classic drawing.
const BORDER: i32 = 2;
/// Space between the border and the text in Classic drawing (Win32's edit margin).
const MARGIN: i32 = 1;
/// Default tab stops, in space widths (Win32's edit control uses eight average characters).
const TAB_STOPS: i32 = 8;
/// The minimum and maximum width of the line-number gutter, in logical pixels.
const GUTTER_MIN: i32 = 24;
const GUTTER_MAX: i32 = 64;
/// The right-hand area reserved for a chip's drop-down arrow, whether or not the pointer
/// is over the chip, so text after the chip never moves as the arrow appears.
const CHIP_ARROW_WIDTH: i32 = 10;
/// Left padding of a chip without an icon.
const CHIP_PAD_LEFT: i32 = 2;
/// Right padding of a chip without an arrow.
const CHIP_PAD_RIGHT: i32 = 4;

/// Makes input text use `\n` line breaks: `\r\n` and a lone `\r` become `\n`.
fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Whether `c` continues an identifier for completion (the typed prefix and the receiver).
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The byte offset of a character index.
fn byte_at(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(byte, _)| byte)
}

/// The character index where the identifier word containing (or ending at) `caret` starts.
fn word_start_at(text: &str, caret: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut index = caret.min(chars.len());
    while index > 0 && word_char(chars[index - 1]) {
        index -= 1;
    }
    index
}

/// The expression before a `.` or `->` just before character `at`: `Button1` for
/// `Button1->Cap|` (`at` is where `Cap` starts).
fn receiver_before(text: &str, at: usize) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut index = at.min(chars.len());
    while index > 0 && matches!(chars[index - 1], ' ' | '\t') {
        index -= 1;
    }
    if index >= 2 && chars[index - 1] == '>' && chars[index - 2] == '-' {
        index -= 2;
    } else if index >= 1 && chars[index - 1] == '.' {
        index -= 1;
    } else {
        return None;
    }
    let end = index;
    while index > 0 && word_char(chars[index - 1]) {
        index -= 1;
    }
    (index < end).then(|| chars[index..end].iter().collect())
}

/// The callee name before the open parenthesis at `open`, including `::`, `.`, `->` and `~`.
fn call_name(text: &str, open: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut index = open.min(chars.len());
    while index > 0 {
        let c = chars[index - 1];
        if word_char(c) || matches!(c, ':' | '.' | '>' | '~' | '-') {
            index -= 1;
        } else {
            break;
        }
    }
    chars[index..open.min(chars.len())].iter().collect()
}

/// The argument index at `caret` in the call opened at `open`: commas at the call's own
/// nesting level, ignoring parentheses, brackets and braces inside arguments, and text in
/// strings or comments.
fn argument_index_at(text: &str, open: usize, caret: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let end = caret.min(chars.len());
    let mut index = open + 1;
    let mut depth = 0i32;
    let mut argument = 0usize;
    let mut quote: Option<char> = None;
    while index < end {
        let c = chars[index];
        if let Some(q) = quote {
            if c == '\\' {
                index += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
            index += 1;
            continue;
        }
        if c == '/' && chars.get(index + 1) == Some(&'/') {
            while index < end && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }
        if c == '/' && chars.get(index + 1) == Some(&'*') {
            index += 2;
            while index + 1 < end && !(chars[index] == '*' && chars[index + 1] == '/') {
                index += 1;
            }
            index = (index + 2).min(end);
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = (depth - 1).max(0),
            ',' if depth == 0 => argument += 1,
            _ => {}
        }
        index += 1;
    }
    argument
}

/// The index of the `)` that closes the call opened at `open`, ignoring nested parentheses
/// and text in strings or comments. `None` while the call is unclosed.
fn matching_close(text: &str, open: usize) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();
    if chars.get(open) != Some(&'(') {
        return None;
    }
    let mut index = open;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    while index < chars.len() {
        let c = chars[index];
        if let Some(q) = quote {
            if c == '\\' {
                index += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
            index += 1;
            continue;
        }
        if c == '/' && chars.get(index + 1) == Some(&'/') {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }
        if c == '/' && chars.get(index + 1) == Some(&'*') {
            index += 2;
            while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                index += 1;
            }
            index = (index + 2).min(chars.len());
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// A styled range of a line from a [`Memo`]'s highlighter, in character offsets within the
/// line (the text a [`Memo::highlighter`] callback receives).
///
/// A span replaces the text color and/or weight of the characters it covers; characters
/// outside every span keep the memo's normal text style. Spans may overlap, in which case a
/// later span wins. Invalid or empty ranges are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// First character, zero-based.
    pub start: usize,
    /// One past the last character.
    pub end: usize,
    /// The text color, or `None` to keep the memo's normal color.
    pub color: Option<Color>,
    /// Whether the span is bold. A face without a bold strike is synthesized, as elsewhere.
    pub bold: bool,
}

impl Span {
    /// A span from `start` up to `end` (character offsets) in `color`.
    pub fn new(start: usize, end: usize, color: Color) -> Self {
        Self {
            start,
            end,
            color: Some(color),
            bold: false,
        }
    }

    /// A bold version of this span.
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

/// A highlighter callback: fills `spans` with the styling of one line of text. Shared by
/// [`Memo::highlighter`](crate::Memo::highlighter) and
/// [`Memo::set_highlighter`](crate::Memo::set_highlighter).
pub type Highlighter = Box<dyn Fn(&str, &mut Vec<Span>) + Send + Sync>;

/// An identifier for a gutter mark image registered with
/// [`Memo::set_mark_image`]. The memo knows nothing about what a mark means; an app might
/// use one for a breakpoint, another for its disabled form, and another for a bookmark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MarkId(u32);

impl MarkId {
    /// A mark id; the app chooses the number.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// The number this id was made from.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl From<u32> for MarkId {
    fn from(id: u32) -> Self {
        Self::new(id)
    }
}

/// A per-point hint callback: the text and a character index, and the tooltip to show while
/// the pointer rests over the character at that index (or `None`). Shared by
/// [`Memo::hover_hint`](crate::Memo::hover_hint) and
/// [`Memo::set_hover_hint`](crate::Memo::set_hover_hint).
pub(crate) type HoverHint = Box<dyn Fn(&str, usize) -> Option<String> + Send + Sync>;

/// How a [`Decoration`] marks its text: the 2002 IDEs' red compiler squiggle, a straight
/// underline, or a one-pixel box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationStyle {
    /// A one-pixel zigzag under the baseline, two pixels per period, as Visual Studio .NET
    /// 2002 and C++Builder 5 draw compiler errors and warnings.
    Squiggle(Color),
    /// A one-pixel straight underline under the text.
    Underline(Color),
    /// A one-pixel box around the text, including its descenders.
    Box(Color),
}

impl DecorationStyle {
    /// The style's color.
    pub fn color(self) -> Color {
        match self {
            Self::Squiggle(color) | Self::Underline(color) | Self::Box(color) => color,
        }
    }
}

/// A compiler-style mark on a range of one logical line.
///
/// The range is `(line, column_start, column_end)` in the memo's own coordinates: a zero-based
/// logical line (as in [`Memo::lines`](crate::Memo::lines)) and zero-based character columns,
/// with `column_end` one past the last marked character. Decorations follow edits on the same
/// line as text is inserted or deleted, and are dropped when the marked text itself is
/// deleted. Set them with [`Memo::set_decorations`](crate::Memo::set_decorations).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoration {
    /// `(logical line, first column, one past the last column)`.
    pub range: (usize, usize, usize),
    /// The shape and color of the mark.
    pub style: DecorationStyle,
    /// The tooltip shown while the pointer rests over the marked text, through the memo's
    /// existing hover-hint path. `None` shows no hint for this decoration.
    pub hint: Option<String>,
}

impl Decoration {
    /// A decoration over `range` in `style`, without a hint.
    pub fn new(range: (usize, usize, usize), style: DecorationStyle) -> Self {
        Self {
            range,
            style,
            hint: None,
        }
    }

    /// The same decoration with `hint` as its tooltip text.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// A chip drawn over a range of one logical line: a filled rounded-looking pill with an
/// optional icon and label, used for symbolic references.
///
/// The memos' own text is unchanged and still editable; the chip is a display overlay that
/// covers the underlying characters. Ranges are `(line, start_column, end_column)` in the
/// same character coordinates as [`Decoration`]. Chips follow edits like decorations and are
/// dropped when their marked text is deleted.
#[derive(Debug, Clone, PartialEq)]
pub struct Chip {
    /// `(logical line, first column, one past the last column)`.
    pub range: (usize, usize, usize),
    /// The chip's fill color.
    pub background: Color,
    /// The color of the optional label text; `None` follows the scheme's `window_text`.
    pub foreground: Option<Color>,
    /// An optional one-pixel border color.
    pub border: Option<Color>,
    /// Optional text drawn after the icon instead of the covered source characters.
    pub label: Option<String>,
    /// Optional picture drawn at the chip's left edge, fitted to the line height.
    pub image: Option<crate::image::Image>,
    /// A static rich tooltip shown while the pointer rests over the chip.
    pub tooltip: Option<Tooltip>,
    /// Draw a small drop-down arrow at the right edge while the pointer is over the chip.
    pub arrow: bool,
}

/// A chip the pointer hovered or clicked.
///
/// Ranges are `(logical line, first column, one past the last column)` in the same character
/// coordinates as [`Chip`]. `arrow` is true when the pointer was over the drop-down arrow
/// area at the chip's right edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChipEvent {
    /// The chip's index in [`Memo::chips`].
    pub index: usize,
    /// The chip's line and column range.
    pub range: (usize, usize, usize),
    /// Whether the pointer was over the drop-down arrow area.
    pub arrow: bool,
    /// 1 for a single click, 2 for a double click.
    pub clicks: u8,
    /// The platform command modifier was held: Command on macOS, Ctrl elsewhere.
    pub ctrl: bool,
    /// Shift was held.
    pub shift: bool,
    /// Alt was held.
    pub alt: bool,
}

/// What the app's extra context-menu items receive: the character and byte indices under the
/// menu point (for diagnostics and caret-aware commands) and the chip under it, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoMenuInfo {
    /// The character index under the menu point.
    pub char_index: usize,
    /// The UTF-8 byte offset of the character index in the memo's text.
    pub byte_index: usize,
    /// The chip under the menu point, if any.
    pub chip: Option<usize>,
    /// Whether a non-empty selection was under the menu point (or kept at the caret).
    pub has_selection: bool,
    /// Whether the whole text is selected.
    pub all_selected: bool,
    /// Whether the memo is empty.
    pub empty: bool,
    /// Whether the memo is read-only.
    pub read_only: bool,
    /// Whether the clipboard held text when the menu opened.
    pub clipboard_has_text: bool,
    /// Whether the memo has an undo step.
    pub can_undo: bool,
}

impl Chip {
    /// A chip over `range` in `background` without a label or image.
    pub fn new(range: (usize, usize, usize), background: Color) -> Self {
        Self {
            range,
            background,
            foreground: None,
            border: None,
            label: None,
            image: None,
            tooltip: None,
            arrow: true,
        }
    }

    /// Sets the label text and its color.
    pub fn label(mut self, label: impl Into<String>, foreground: Color) -> Self {
        self.label = Some(label.into());
        self.foreground = Some(foreground);
        self
    }

    /// Sets a one-pixel border color.
    pub fn border(mut self, border: Color) -> Self {
        self.border = Some(border);
        self
    }

    /// Sets the picture drawn at the chip's left edge.
    pub fn image(mut self, image: crate::image::Image) -> Self {
        self.image = Some(image);
        self
    }

    /// Sets a static rich tooltip for the chip.
    pub fn tooltip(mut self, tooltip: Tooltip) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    /// Chooses whether hovering the chip shows the drop-down arrow (on by default).
    pub fn arrow(mut self, show: bool) -> Self {
        self.arrow = show;
        self
    }
}

/// One editable template field after a completion item was accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TemplateField {
    start: usize,
    end: usize,
}

/// The active snippet template: fields in character indices and the field the caret is in.
#[derive(Debug, Clone)]
struct TemplateState {
    fields: Vec<TemplateField>,
    active: usize,
}

/// Parses `$1` / `${1}` / `${1:default}` placeholders into rendered text and field ranges,
/// sorted by placeholder number. A field range is `(start, end)` character offsets in the
/// rendered text.
fn parse_template(text: &str) -> (String, Vec<(usize, usize)>) {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut fields: Vec<(usize, usize, usize)> = Vec::new();
    let mut index = 0;
    let mut out_chars = 0usize;
    while index < chars.len() {
        if chars[index] != '$' {
            out.push(chars[index]);
            out_chars += 1;
            index += 1;
            continue;
        }
        let start_index = index;
        index += 1;
        let (number, default_text): (Option<usize>, Option<String>) =
            if index < chars.len() && chars[index] == '{' {
                index += 1;
                let mut number = 0usize;
                let mut has_digit = false;
                while index < chars.len() && chars[index].is_ascii_digit() {
                    number = number
                        .saturating_mul(10)
                        .saturating_add(chars[index] as usize - '0' as usize);
                    has_digit = true;
                    index += 1;
                }
                if !has_digit {
                    out.push('$');
                    out_chars += 1;
                    index = start_index + 1;
                    continue;
                }
                let mut default = None;
                if index < chars.len() && chars[index] == ':' {
                    index += 1;
                    let start = index;
                    while index < chars.len() && chars[index] != '}' {
                        index += 1;
                    }
                    default = Some(chars[start..index].iter().collect());
                }
                if index < chars.len() && chars[index] == '}' {
                    index += 1;
                }
                (Some(number), default)
            } else if index < chars.len() && chars[index].is_ascii_digit() {
                let mut number = 0usize;
                while index < chars.len() && chars[index].is_ascii_digit() {
                    number = number
                        .saturating_mul(10)
                        .saturating_add(chars[index] as usize - '0' as usize);
                    index += 1;
                }
                (Some(number), None)
            } else {
                out.push('$');
                out_chars += 1;
                index += 1;
                continue;
            };
        let Some(number) = number else {
            continue;
        };
        let field_start = out_chars;
        if let Some(default_text) = default_text {
            out_chars += default_text.chars().count();
            out.push_str(&default_text);
            fields.push((number, field_start, out_chars));
        } else {
            fields.push((number, field_start, out_chars));
        }
    }
    fields.sort_by_key(|(number, _, _)| *number);
    let ranges = fields.into_iter().map(|(_, a, b)| (a, b)).collect();
    (out, ranges)
}

/// Shifts template fields through an edit that turned `old` into `new`. The active field
/// grows with the edit when typing at its edges and survives being emptied.
fn shift_template(template: &mut TemplateState, old: &str, new: &str) {
    let old_chars: Vec<char> = old.chars().collect();
    let new_chars: Vec<char> = new.chars().collect();
    let mut prefix = 0;
    while prefix < old_chars.len()
        && prefix < new_chars.len()
        && old_chars[prefix] == new_chars[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_chars.len().saturating_sub(prefix)
        && suffix < new_chars.len().saturating_sub(prefix)
        && old_chars[old_chars.len() - 1 - suffix] == new_chars[new_chars.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let removed = old_chars
        .len()
        .saturating_sub(prefix)
        .saturating_sub(suffix);
    let inserted = new_chars
        .len()
        .saturating_sub(prefix)
        .saturating_sub(suffix);
    let after = prefix + removed;
    let active = template.active;
    for (index, field) in template.fields.iter_mut().enumerate() {
        let is_active = index == active;
        let start = if field.start < prefix || (is_active && field.start == prefix) {
            field.start
        } else if field.start >= after {
            field.start + inserted - removed
        } else {
            prefix
        };
        let end = if field.end < prefix {
            field.end
        } else if field.end >= after {
            field.end + inserted - removed
        } else {
            prefix + inserted
        };
        field.start = start.min(new_chars.len());
        field.end = end.min(new_chars.len()).max(field.start);
    }
}

/// The character offset of each logical line's start in `chars`.
fn line_starts(chars: &[char]) -> Vec<usize> {
    let mut starts = vec![0];
    for (index, &c) in chars.iter().enumerate() {
        if c == '\n' {
            starts.push(index + 1);
        }
    }
    starts
}

/// Shifts one `(line, start, end)` range through the edit that turned `old` into `new`. A
/// range whose own text was removed is dropped; one after the edit shifts by the edit's
/// length; one that contains an insertion grows. Ranges stay on their original logical line.
#[allow(clippy::too_many_arguments)]
fn shift_range(
    range: (usize, usize, usize),
    old_chars: &[char],
    new_chars: &[char],
    prefix: usize,
    removed: usize,
    inserted: usize,
    old_lines: &[usize],
    new_lines: &[usize],
) -> Option<(usize, usize, usize)> {
    let (line, start, end) = range;
    let &line_start = old_lines.get(line)?;
    let line_end = old_lines
        .get(line + 1)
        .map_or(old_chars.len(), |next| next - 1);
    let a = (line_start + start).min(line_end);
    let b = (line_start + end).min(line_end);
    if removed > 0 && a < prefix + removed && b > prefix {
        // The marked text itself (or part of it) was deleted.
        return None;
    }
    let (a, b) = if removed == 0 {
        let start_after = if a >= prefix { a + inserted } else { a };
        let end_after = if b > prefix { b + inserted } else { b };
        (start_after, end_after)
    } else if a >= prefix + removed {
        (a + inserted - removed, b + inserted - removed)
    } else {
        (a, b)
    };
    let a = a.min(new_chars.len());
    let b = b.min(new_chars.len()).max(a);
    let new_line = new_lines.iter().rposition(|&start| start <= a).unwrap_or(0);
    let new_line_start = new_lines[new_line];
    let new_line_end = new_lines
        .get(new_line + 1)
        .map_or(new_chars.len(), |next| next - 1);
    let column_start = a.saturating_sub(new_line_start);
    let column_end = b.min(new_line_end).saturating_sub(new_line_start);
    Some((new_line, column_start, column_end))
}

/// Shifts ranges through an edit using the same prefix/suffix diff for decorations and
/// chips.
fn shift_ranges<T>(
    items: &mut Vec<T>,
    old: &str,
    new: &str,
    range_of: impl Fn(&T) -> (usize, usize, usize),
    set_range: impl Fn(&mut T, (usize, usize, usize)),
) {
    if old == new {
        return;
    }
    let old_chars: Vec<char> = old.chars().collect();
    let new_chars: Vec<char> = new.chars().collect();
    let mut prefix = 0;
    while prefix < old_chars.len()
        && prefix < new_chars.len()
        && old_chars[prefix] == new_chars[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_chars.len().saturating_sub(prefix)
        && suffix < new_chars.len().saturating_sub(prefix)
        && old_chars[old_chars.len() - 1 - suffix] == new_chars[new_chars.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let removed = old_chars.len() - prefix - suffix;
    let inserted = new_chars.len() - prefix - suffix;
    let old_lines = line_starts(&old_chars);
    let new_lines = line_starts(&new_chars);
    items.retain_mut(|item| {
        let Some(range) = shift_range(
            range_of(item),
            &old_chars,
            &new_chars,
            prefix,
            removed,
            inserted,
            &old_lines,
            &new_lines,
        ) else {
            return false;
        };
        set_range(item, range);
        true
    });
}

fn shift_decorations(decorations: &mut Vec<Decoration>, old: &str, new: &str) {
    shift_ranges(
        decorations,
        old,
        new,
        |decoration| decoration.range,
        |decoration, range| decoration.range = range,
    );
}

fn shift_chips(chips: &mut Vec<Chip>, old: &str, new: &str) {
    shift_ranges(
        chips,
        old,
        new,
        |chip| chip.range,
        |chip, range| chip.range = range,
    );
}

/// The memo's app-supplied candidate list for one completion request.
type CompletionSource = Box<dyn Fn(&CompletionContext<'_>) -> Vec<CompletionItem> + Send + Sync>;

/// The memo's app-supplied overloads for one parameter hint.
type SignatureSource = Box<dyn Fn(&SignatureContext<'_>) -> Vec<Signature> + Send + Sync>;

/// An app key handler that runs after the completion popup and before editing: a console's
/// Enter and history keys.
type KeyHook<M> = Box<dyn Fn(&KeyEvent) -> Option<M>>;
type ContextItems<M> = Box<dyn Fn(MemoMenuInfo, Point) -> Vec<MenuItem<M>>>;
type FilesHandler<M> = Box<dyn Fn(&[crate::DroppedFile]) -> Option<M>>;
type LinkLookup = Box<dyn Fn(usize) -> Option<(usize, usize)> + Send + Sync>;

/// The highlighter's cached spans, one entry per logical line. Cleared when the text changes;
/// lines that have scrolled into view are computed lazily and kept until the next edit.
#[derive(Default)]
struct HighlightCache {
    lines: Vec<Option<Vec<Span>>>,
}

/// The color and weight a memo draws one run of text with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RunStyle {
    color: Color,
    bold: bool,
}

/// One visual line: a range of characters, and the x of each caret position in it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct VisualLine {
    /// First character (char index in the whole text).
    start: usize,
    /// One past the last character; a `\n` is not part of any line.
    end: usize,
    /// The logical (newline-terminated) line this display line belongs to.
    logical: usize,
    /// Caret x positions for `start..=end`, in pixels from the line's left edge.
    xs: Vec<i32>,
}

impl VisualLine {
    fn width(&self) -> i32 {
        self.xs.last().copied().unwrap_or(0)
    }
}

/// A chip's visual span in the whole document's character indices.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ChipSpan {
    start: usize,
    end: usize,
    width: i32,
}

/// The wrapped (or unwrapped) text of a memo at one width.
#[derive(Debug, Clone)]
struct Layout {
    /// The text's characters, for slicing display lines without re-iterating the string.
    chars: Vec<char>,
    lines: Vec<VisualLine>,
    /// The logical lines' character ranges, without their `\n`, for the highlighter.
    logical: Vec<(usize, usize)>,
    /// Chips' visual spans, sorted by start; a chip replaces its source characters' widths.
    chips: Vec<ChipSpan>,
    line_height: i32,
    /// The widest display line, for horizontal scrolling.
    max_width: i32,
}

/// The pixel size of a chip's icon for a line of `line_height`.
fn chip_icon_size(line_height: i32) -> i32 {
    (line_height - 4).clamp(6, 16)
}

/// How far from the chip's left edge its label starts, leaving room for the icon and
/// paddings.
fn chip_label_x(chip: &Chip, line_height: i32) -> i32 {
    if chip.image.is_some() {
        1 + chip_icon_size(line_height) + 2
    } else {
        CHIP_PAD_LEFT
    }
}

/// The width a chip takes in the visual layout: its icon, label, padding and always-reserved
/// drop-down arrow cell.
fn chip_width(chip: &Chip, line_height: i32, font: Option<&Font>, style: TextStyle) -> i32 {
    let left = chip_label_x(chip, line_height);
    let label = chip
        .label
        .as_deref()
        .map_or(0, |label| measure(font, label, style).width);
    let right = if chip.arrow {
        CHIP_ARROW_WIDTH
    } else {
        CHIP_PAD_RIGHT
    };
    left + label + right
}

/// The advance of `c` from an x of `x`, with tabs rounded up to the next tab stop.
fn advance(c: char, x: i32, tab: i32, font: Option<&Font>, style: TextStyle) -> i32 {
    if c == '\t' {
        let tab = tab.max(1);
        (x / tab + 1) * tab
    } else {
        let mut buffer = [0u8; 4];
        x + measure(font, c.encode_utf8(&mut buffer), style).width
    }
}

/// The caret x positions in `chars`, starting at 0. Tabs advance to the next stop.
#[cfg(test)]
fn line_xs(chars: &[char], tab: i32, font: Option<&Font>, style: TextStyle) -> Vec<i32> {
    let mut xs = Vec::with_capacity(chars.len() + 1);
    xs.push(0);
    let mut x = 0;
    for &c in chars {
        x = advance(c, x, tab, font, style);
        xs.push(x);
    }
    xs
}

/// The caret x positions with chip spans replacing their source characters' widths.
/// Interior caret positions are spread across the chip so selection and clicks inside it
/// stay on the chip; positions after it land behind its visual right edge.
fn line_xs_chipped(
    chars: &[char],
    global_start: usize,
    tab: i32,
    font: Option<&Font>,
    style: TextStyle,
    chips: &[ChipSpan],
) -> Vec<i32> {
    let mut xs = Vec::with_capacity(chars.len() + 1);
    xs.push(0);
    let mut x = 0;
    let mut i = 0;
    while i < chars.len() {
        let global = global_start + i;
        if let Some(span) = chips.iter().find(|span| span.start == global) {
            let end = span.end.saturating_sub(global_start).min(chars.len());
            let count = end.saturating_sub(i);
            if count > 0 {
                for step in 1..=count {
                    let offset = ((i64::from(span.width) * step as i64) / count as i64) as i32;
                    xs.push(x + offset);
                }
                x += span.width;
                i = end;
                continue;
            }
        }
        if chips
            .iter()
            .any(|span| span.start < global && global < span.end)
        {
            // A chip never starts before the line it is on, but keep positions monotonic if
            // an out-of-range span reaches one.
            xs.push(x);
            i += 1;
            continue;
        }
        x = advance(chars[i], x, tab, font, style);
        xs.push(x);
        i += 1;
    }
    xs
}

/// Greedy word wrap: breaks after the last space that fits, and splits a word wider than the
/// line. A chip is treated as one atomic run and is never split. The ranges cover every
/// character exactly once; a space at a break stays at the end of the earlier line.
fn wrap_ranges(
    chars: &[char],
    global_start: usize,
    width: i32,
    tab: i32,
    font: Option<&Font>,
    style: TextStyle,
    chips: &[ChipSpan],
) -> Vec<(usize, usize)> {
    let width = width.max(1);
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let mut x = 0;
        let mut end = start;
        let mut last_space = None;
        while end < chars.len() {
            let global = global_start + end;
            let (next, next_end) =
                if let Some(span) = chips.iter().find(|span| span.start == global) {
                    let step_end = span.end.saturating_sub(global_start).min(chars.len());
                    (x + span.width, step_end.max(end + 1))
                } else if chips
                    .iter()
                    .any(|span| span.start < global && global < span.end)
                {
                    (x, end + 1)
                } else {
                    (advance(chars[end], x, tab, font, style), end + 1)
                };
            if next > width && end > start {
                break;
            }
            x = next;
            if next_end == end + 1 && chars[end] == ' ' {
                last_space = Some(next_end);
            }
            end = next_end;
        }
        if end == start {
            end = start + 1;
        }
        let stop = if end < chars.len() {
            last_space.filter(|b| *b > start).unwrap_or(end)
        } else {
            end
        };
        let stop = stop.clamp(start + 1, chars.len());
        ranges.push((start, stop));
        start = stop;
    }
    if ranges.is_empty() {
        ranges.push((0, 0));
    }
    ranges
}

impl Layout {
    #[cfg(test)]
    fn new(text: &str, width: i32, word_wrap: bool, font: Option<&Font>, style: TextStyle) -> Self {
        Self::with_tab_stops(text, width, word_wrap, font, style, TAB_STOPS)
    }

    #[cfg(test)]
    fn with_tab_stops(
        text: &str,
        width: i32,
        word_wrap: bool,
        font: Option<&Font>,
        style: TextStyle,
        tab_stops: i32,
    ) -> Self {
        Self::with_tab_stops_and_chips(
            text,
            width,
            word_wrap,
            font,
            style,
            tab_stops,
            &[],
            measure(font, "", style).height.max(1),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn with_tab_stops_and_chips(
        text: &str,
        width: i32,
        word_wrap: bool,
        font: Option<&Font>,
        style: TextStyle,
        tab_stops: i32,
        source_chips: &[Chip],
        line_height: i32,
    ) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let tab = (measure(font, " ", style).width.max(1)) * tab_stops.max(1);
        let mut logical = Vec::new();
        let mut logical_start = 0;
        for (index, &c) in chars.iter().enumerate() {
            if c == '\n' {
                logical.push((logical_start, index));
                logical_start = index + 1;
            }
        }
        logical.push((logical_start, chars.len()));

        let mut chips: Vec<ChipSpan> = source_chips
            .iter()
            .filter_map(|chip| {
                let (line, start_col, end_col) = chip.range;
                let (line_start, line_end) = *logical.get(line)?;
                let line_len = line_end.saturating_sub(line_start);
                let from = start_col.min(line_len);
                let to = end_col.min(line_len);
                if to <= from {
                    return None;
                }
                Some(ChipSpan {
                    start: line_start + from,
                    end: line_start + to,
                    width: chip_width(chip, line_height, font, style),
                })
            })
            .collect();
        chips.sort_by_key(|span| span.start);
        // Overlapping chips have no meaningful visual layout; keep the first.
        let mut last_end = 0;
        chips.retain(|span| {
            if span.start < last_end {
                false
            } else {
                last_end = span.end;
                true
            }
        });

        let mut lines = Vec::new();
        for (line_index, &(start, end)) in logical.iter().enumerate() {
            Self::push_line(
                &mut lines, &chars, start, end, line_index, width, word_wrap, tab, font, style,
                &chips,
            );
        }
        if lines.is_empty() {
            lines.push(VisualLine {
                start: 0,
                end: 0,
                logical: 0,
                xs: vec![0],
            });
        }
        let max_width = lines.iter().map(VisualLine::width).max().unwrap_or(0);
        Self {
            chars,
            lines,
            logical,
            chips,
            line_height,
            max_width,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_line(
        lines: &mut Vec<VisualLine>,
        chars: &[char],
        start: usize,
        end: usize,
        logical: usize,
        width: i32,
        word_wrap: bool,
        tab: i32,
        font: Option<&Font>,
        style: TextStyle,
        chips: &[ChipSpan],
    ) {
        if !word_wrap || end <= start {
            let xs = line_xs_chipped(&chars[start..end], start, tab, font, style, chips);
            lines.push(VisualLine {
                start,
                end,
                logical,
                xs,
            });
            return;
        }
        for (from, to) in wrap_ranges(&chars[start..end], start, width, tab, font, style, chips) {
            let xs = line_xs_chipped(
                &chars[start + from..start + to],
                start + from,
                tab,
                font,
                style,
                chips,
            );
            lines.push(VisualLine {
                start: start + from,
                end: start + to,
                logical,
                xs,
            });
        }
    }

    /// The chip span covering `index`, if any.
    fn chip_covering(&self, index: usize) -> Option<&ChipSpan> {
        let after = self.chips.partition_point(|span| span.start <= index);
        let span = self.chips.get(after.checked_sub(1)?)?;
        (index < span.end).then_some(span)
    }

    /// Whether a chip starts at `index`.
    fn chip_starts_at(&self, index: usize) -> bool {
        self.chips
            .binary_search_by_key(&index, |span| span.start)
            .is_ok()
    }

    /// The text of logical line `index`, without its `\n`.
    fn logical_text(&self, index: usize) -> String {
        let (start, end) = self.logical[index.min(self.logical.len() - 1)];
        self.chars[start..end].iter().collect()
    }

    /// The display line holding `index`. A character index at a wrap point belongs to the
    /// later line; a `\n` belongs to the line it ends.
    fn line_at(&self, index: usize) -> usize {
        let index = index.min(self.chars.len());
        self.lines
            .iter()
            .rposition(|line| line.start <= index)
            .unwrap_or(0)
    }

    /// The display line and caret x of a character index.
    fn position(&self, index: usize) -> (usize, i32) {
        let line = self.line_at(index);
        let entry = &self.lines[line];
        let local = index.min(entry.end).saturating_sub(entry.start);
        (line, entry.xs[local.min(entry.xs.len() - 1)])
    }

    /// The character index nearest to `x` on display line `line`.
    fn index_at(&self, line: usize, x: i32) -> usize {
        let entry = &self.lines[line.min(self.lines.len() - 1)];
        let mut local = 0;
        for i in 0..entry.xs.len().saturating_sub(1) {
            let middle = (entry.xs[i] + entry.xs[i + 1]) / 2;
            if x >= middle {
                local = i + 1;
            } else {
                break;
            }
        }
        entry.start + local.min(entry.end - entry.start)
    }

    fn string(&self, from: usize, to: usize) -> String {
        self.chars[from.min(self.chars.len())..to.min(self.chars.len())]
            .iter()
            .collect()
    }
}

/// Draws characters `from..to` of `line` at their layout positions, in `spans`' colors
/// and weights when the memo has a highlighter. Tabs have no glyph, so a run is split around
/// them; the x after a tab then starts exactly on its stop.
#[allow(clippy::too_many_arguments)]
fn draw_range(
    cx: &mut PaintCx<'_>,
    layout: &Layout,
    line: &VisualLine,
    from: usize,
    to: usize,
    origin: Point,
    shift: i32,
    color: Color,
    style: TextStyle,
    spans: Option<&[Span]>,
) {
    let from = from.clamp(line.start, line.end);
    let to = to.clamp(from, line.end);
    let logical_start = layout.logical[line.logical].0;
    let run_style = |index: usize| {
        let mut run = RunStyle {
            color,
            bold: style.bold,
        };
        if let Some(spans) = spans {
            let local = index.saturating_sub(logical_start);
            for span in spans {
                if local >= span.start && local < span.end {
                    if let Some(color) = span.color {
                        run.color = color;
                    }
                    run.bold = span.bold;
                }
            }
        }
        run
    };
    let mut start = from;
    while start < to {
        if let Some(span) = layout.chip_covering(start) {
            if span.end <= start {
                start += 1;
            } else {
                start = span.end.min(to);
            }
            continue;
        }
        if layout.chars[start] == '\t' {
            start += 1;
            continue;
        }
        let current = run_style(start);
        let mut end = start + 1;
        while end < to
            && layout.chars[end] != '\t'
            && !layout.chip_starts_at(end)
            && layout.chip_covering(end).is_none()
            && run_style(end) == current
        {
            end += 1;
        }
        let text = layout.string(start, end);
        let x = line.xs[start - line.start] + shift;
        cx.text(
            Point::new(origin.x + x, origin.y),
            &text,
            current.color,
            TextStyle {
                bold: current.bold,
                ..style
            },
            None,
        );
        start = end;
    }
}

/// Draws the inline chips on `line`: a filled pill over the range, an optional fitted icon
/// at the left and an optional label clipped to the pill.
#[allow(clippy::too_many_arguments)]
fn draw_chips(
    cx: &mut PaintCx<'_>,
    layout: &Layout,
    line: &VisualLine,
    origin: Point,
    chips: &[Chip],
    hovered: Option<usize>,
    style: TextStyle,
) {
    let (logical_start, _) = layout.logical[line.logical];
    let default_foreground = cx.scheme.window_text;
    for (index, chip) in chips.iter().enumerate() {
        let foreground = chip.foreground.unwrap_or(default_foreground);
        let (marked_line, start, end) = chip.range;
        if marked_line != line.logical {
            continue;
        }
        let from = (logical_start + start).clamp(line.start, line.end);
        let to = (logical_start + end).clamp(line.start, line.end);
        if to <= from {
            continue;
        }
        let x0 = origin.x + line.xs[from - line.start];
        let x1 = origin.x + line.xs[to - line.start];
        let width = x1 - x0;
        if width <= 0 {
            continue;
        }
        let height = (layout.line_height - 1).max(1);
        let rect = Rect::new(x0, origin.y, width, height);
        let show_arrow = chip.arrow && hovered == Some(index) && width >= CHIP_ARROW_WIDTH + 4;
        cx.list().fill_rect(rect, chip.background);
        if let Some(border) = chip.border {
            cx.list().hline(rect.x, rect.y, rect.width, border);
            cx.list()
                .hline(rect.x, rect.bottom() - 1, rect.width, border);
            cx.list()
                .fill_rect(Rect::new(rect.x, rect.y, 1, rect.height), border);
            cx.list()
                .fill_rect(Rect::new(rect.right() - 1, rect.y, 1, rect.height), border);
        }
        let mut text_x = x0 + 2;
        let icon_size = chip_icon_size(layout.line_height);
        if let Some(image) = &chip.image {
            let icon = Rect::new(
                x0 + 1,
                origin.y + (layout.line_height - icon_size) / 2,
                icon_size,
                icon_size,
            );
            cx.image(icon, image);
            text_x = icon.right() + 2;
        }
        if let Some(label) = &chip.label {
            let clip_rect = if chip.arrow {
                Rect::new(
                    rect.x,
                    rect.y,
                    (rect.width - CHIP_ARROW_WIDTH).max(1),
                    rect.height,
                )
            } else {
                rect
            };
            cx.list().push_clip(clip_rect);
            cx.text(Point::new(text_x, origin.y), label, foreground, style, None);
            cx.list().pop_clip();
        }
        if show_arrow {
            let ax = rect.right() - CHIP_ARROW_WIDTH + 2;
            let ay = origin.y + (layout.line_height - 1) / 2 - 1;
            let color = foreground;
            cx.list().hline(ax, ay, 5, color);
            cx.list().hline(ax + 1, ay + 1, 3, color);
            cx.list().hline(ax + 2, ay + 2, 1, color);
        }
    }
}

/// Draws `line`'s compiler-style marks. The squiggle is the 2002 IDE shape: a one-pixel
/// zigzag with a two-pixel period, in the two rows under the glyph baseline.
fn draw_decorations(
    cx: &mut PaintCx<'_>,
    layout: &Layout,
    line: &VisualLine,
    origin: Point,
    decorations: &[Decoration],
) {
    let (logical_start, _) = layout.logical[line.logical];
    for decoration in decorations {
        let (marked_line, start, end) = decoration.range;
        if marked_line != line.logical {
            continue;
        }
        let from = (logical_start + start).clamp(line.start, line.end);
        let to = (logical_start + end).clamp(line.start, line.end);
        if to <= from {
            continue;
        }
        let x0 = origin.x + line.xs[from - line.start];
        let x1 = origin.x + line.xs[to - line.start];
        let width = x1 - x0;
        if width <= 0 {
            continue;
        }
        let color = decoration.style.color();
        let bottom = origin.y + layout.line_height - 2;
        match decoration.style {
            DecorationStyle::Squiggle(_) => {
                for x in x0..x1 {
                    let y = bottom + ((x - x0) & 1);
                    cx.list().fill_rect(Rect::new(x, y, 1, 1), color);
                }
            }
            DecorationStyle::Underline(_) => {
                cx.list().hline(x0, bottom, width, color);
            }
            DecorationStyle::Box(_) => {
                let top = origin.y + 1;
                cx.list().hline(x0, top, width, color);
                cx.list().hline(x0, bottom, width, color);
                cx.list()
                    .fill_rect(Rect::new(x0, top, 1, bottom - top + 1), color);
                cx.list()
                    .fill_rect(Rect::new(x1 - 1, top, 1, bottom - top + 1), color);
            }
        }
    }
}

/// Draws the Ctrl+hover link underline over the part of `start..end` (character indices) on
/// this display line.
fn draw_link_underline(
    cx: &mut PaintCx<'_>,
    layout: &Layout,
    line: &VisualLine,
    origin: Point,
    start: usize,
    end: usize,
    color: Color,
) {
    if line.end <= start || line.start >= end {
        return;
    }
    let from = start.max(line.start);
    let to = end.min(line.end);
    if to <= from {
        return;
    }
    let x0 = origin.x + line.xs[from - line.start];
    let x1 = origin.x + line.xs[to - line.start];
    if x1 > x0 {
        cx.list()
            .hline(x0, origin.y + layout.line_height - 2, x1 - x0, color);
    }
}

/// How the field's content is inset: themed part margins, or Classic's 2 px border plus 1 px
/// text margin. Kept from the last paint so input can compute the text area before the next
/// frame is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ContentStyle {
    margins: PartMargins,
    inset_text: bool,
    /// The field border's width; scroll bars sit flush against its inner edge.
    bar_border: i32,
}

impl ContentStyle {
    fn classic() -> Self {
        Self {
            margins: PartMargins::all(BORDER),
            inset_text: true,
            bar_border: BORDER,
        }
    }
}

/// The rectangles a memo paints and hit-tests: the text area and the bars, all relative to
/// the widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    rect: Rect,
    /// The app's mark margin at the far left, when it has one.
    marks: Option<Rect>,
    /// The line-number gutter, when the memo has one.
    gutter: Option<Rect>,
    text: Rect,
    vbar: Option<Rect>,
    hbar: Option<Rect>,
}

impl Frame {
    #[allow(clippy::too_many_arguments)]
    fn new(
        size: Size,
        content: Rect,
        scroll_bars: ScrollBars,
        word_wrap: bool,
        inset_text: bool,
        mark_width: i32,
        bar_border: i32,
        gutter_width: i32,
    ) -> Self {
        let rect = Rect::new(0, 0, size.width.max(0), size.height.max(0));
        let content = Rect::new(
            content.x,
            content.y,
            content.width.max(0),
            content.height.max(0),
        );
        let vertical = scroll_bars.vertical();
        let horizontal = scroll_bars.horizontal() && !word_wrap;
        let mut body = content;
        // The bars sit flush against the inner edge of the field's border; the text keeps
        // the part's content margins inside that.
        let edge = bar_border.max(0).min(size.width.max(0) / 2);
        let edge = edge.min(size.height.max(0) / 2);
        let bar_area = Rect::new(
            edge,
            edge,
            (size.width - 2 * edge).max(1),
            (size.height - 2 * edge).max(1),
        );
        let vbar = vertical.then(|| {
            Rect::new(
                (bar_area.right() - BAR).max(bar_area.x),
                bar_area.y,
                BAR.min(bar_area.width.max(1)),
                (bar_area.height - if horizontal { BAR } else { 0 }).max(1),
            )
        });
        if vertical {
            body.width -= BAR;
        }
        let hbar = horizontal.then(|| {
            Rect::new(
                bar_area.x,
                (bar_area.bottom() - BAR).max(bar_area.y),
                (bar_area.width - if vertical { BAR } else { 0 }).max(1),
                BAR.min(bar_area.height.max(1)),
            )
        });
        if horizontal {
            body.height -= BAR;
        }
        let marks = (mark_width > 0).then(|| {
            let width = mark_width.min(body.width.max(1));
            Rect::new(body.x, body.y, width, body.height.max(1))
        });
        if let Some(marks) = marks {
            body.x += marks.width;
            body.width = (body.width - marks.width).max(1);
        }
        let gutter = (gutter_width > 0).then(|| {
            let width = gutter_width.min(body.width.max(1));
            Rect::new(body.x, body.y, width, body.height.max(1))
        });
        if let Some(gutter) = gutter {
            body.x += gutter.width;
            body.width = (body.width - gutter.width).max(1);
        }
        let text = if inset_text {
            Rect::new(
                body.x + MARGIN,
                body.y + 1,
                (body.width - 2 * MARGIN).max(1),
                (body.height - 1).max(1),
            )
        } else {
            Rect::new(body.x, body.y, body.width.max(1), body.height.max(1))
        };
        Self {
            rect,
            marks,
            gutter,
            text,
            vbar,
            hbar,
        }
    }

    fn styled(
        size: Size,
        style: ContentStyle,
        scroll_bars: ScrollBars,
        word_wrap: bool,
        mark_width: i32,
        gutter_width: i32,
    ) -> Self {
        let m = style.margins;
        Self::new(
            size,
            Rect::new(
                m.left,
                m.top,
                (size.width - m.left - m.right).max(1),
                (size.height - m.top - m.bottom).max(1),
            ),
            scroll_bars,
            word_wrap,
            style.inset_text,
            mark_width,
            style.bar_border,
            gutter_width,
        )
    }

    fn classic(size: Size, scroll_bars: ScrollBars, word_wrap: bool) -> Self {
        Self::styled(size, ContentStyle::classic(), scroll_bars, word_wrap, 0, 0)
    }
}

/// A multiline edit box (VCL's `TMemo`), the equivalent of a Win32 `ES_MULTILINE` edit.
///
/// Text is stored with `\n` line breaks; `set_text` and pasted text accept `\r\n` and a lone
/// `\r`, which are normalized. [`lines`](Self::lines) walks the lines. Word wrap is on by
/// default, as in VCL; use [`scroll_bars`](Self::scroll_bars) to ask for bars. The caret,
/// selection, clipboard and single-level undo follow the edit control's rules, including
/// `Shift+Del`/`Ctrl+Ins`/`Shift+Ins` and the visual-line Up/Down motions when wrapped.
pub struct Memo<M> {
    base: Base,
    text: EditText,
    read_only: bool,
    /// A read-only memo that keeps the window background (a log or output pane) rather than
    /// Win32's gray read-only face.
    window_background: bool,
    word_wrap: bool,
    scroll_bars: ScrollBars,
    max_length: usize,
    want_tab: bool,
    want_return: bool,
    on_change: Option<Box<dyn Fn(String) -> M>>,
    /// Sent after a user action (a key, the wheel or a scroll bar) changed the scroll
    /// position, so an app can keep a gutter or ruler in step. Not sent for programmatic
    /// setter calls.
    on_scroll: Option<Box<dyn Fn() -> M>>,
    /// Sent with the logical line (zero-based) after a click in the line-number gutter.
    on_gutter_click: Option<Box<dyn Fn(usize) -> M>>,
    /// The left button is down: dragging extends the selection.
    selecting: bool,
    /// Whether a selection can be dragged and text dropped into the memo (RichEdit's
    /// built-in drag and drop). On by default; off for read-only log panes.
    drag_and_drop: bool,
    /// While a dragged payload is over the memo: where it would be inserted.
    drop_caret: Option<usize>,
    /// Files dropped from the OS, turned into a message.
    on_files_dropped: Option<FilesHandler<M>>,
    /// IME composition text shown at the caret.
    preedit: String,
    focused: bool,
    /// The desired x of Up/Down and PageUp/PageDown, kept until a horizontal motion.
    sticky: Option<i32>,
    /// The content insets from the last paint, so input can size the text area before the
    /// next frame.
    content_style: Cell<ContentStyle>,
    /// The rectangles of the last paint, for hit testing and the bars.
    frame: Cell<Frame>,
    vscroll: Cell<Scroll>,
    hscroll: Cell<Scroll>,
    /// The caret is out of date: the next paint scrolls it into view.
    caret_dirty: Cell<bool>,
    /// From the last paint: where the caret is, for the IME.
    caret_rect: Cell<Option<Rect>>,
    /// From the last layout: the UI font's cell height, for a gutter or ruler.
    line_height: Cell<i32>,
    /// An app-chosen line pitch that replaces the face's cell height (a document font with
    /// tighter leading than its em metrics, say).
    line_pitch: Option<i32>,
    /// Draw a right-aligned line-number gutter beside the text (VCL editors' gutter).
    line_numbers: bool,
    /// The gutter's width from the last paint, in logical pixels; zero when it is off.
    gutter_width: Cell<i32>,
    /// A face-colored margin at the far left for the app's mark pictures. Zero is off.
    mark_margin: i32,
    /// The mark margin's width from the last paint, in logical pixels.
    mark_margin_width: Cell<i32>,
    /// The marks on each logical line, painted in order (a later mark draws over an earlier
    /// one), in the mark margin.
    line_marks: Vec<Vec<MarkId>>,
    /// The pictures for registered mark ids, indexed by id.
    mark_images: Vec<Option<crate::image::Image>>,
    /// One optional (background, text) pair per logical line, painted behind the whole row.
    line_highlights: Vec<Option<(Color, Color)>>,
    /// Compiler-style marks (squiggles, underlines and boxes) over parts of logical lines.
    decorations: RefCell<Vec<Decoration>>,
    /// The text the decorations were last adjusted against, for shifting them through edits.
    decorations_text: RefCell<String>,
    /// Inline chips (pills with optional icons and labels) over parts of logical lines.
    chips: RefCell<Vec<Chip>>,
    /// The text the chips were last adjusted against.
    chips_text: RefCell<String>,
    /// The app's per-point tooltip source.
    hover_hint: Option<HoverHint>,
    /// The chip under the pointer, for the drop-down arrow and hand cursor.
    hovered_chip: Cell<Option<usize>>,
    /// Sent when a chip is double-clicked, Ctrl+clicked or its arrow is clicked.
    on_chip_click: Option<Box<dyn Fn(ChipEvent) -> M>>,
    /// Lazily supplies a rich tooltip for the chip at an index while hovered.
    chip_tooltip: Option<Box<dyn Fn(usize) -> Option<Tooltip>>>,
    /// App-supplied link lookup: given a UTF-8 byte offset, returns the byte span of the
    /// link there (if any).
    link_at: Option<LinkLookup>,
    /// Sent with the clicked UTF-8 byte offset on a Ctrl+click in the text.
    on_link_click: Option<Box<dyn Fn(usize) -> M>>,
    /// The link under the pointer while Ctrl is held, in character indices for painting.
    hovered_link: Cell<Option<(usize, usize)>>,
    /// The pointer's widget-relative position while inside the text, for modifier changes.
    pointer_position: Cell<Option<Point>>,
    /// Whether Ctrl is currently held.
    ctrl_down: Cell<bool>,
    /// Extra context-menu items to put before the built-in edit commands.
    context_items: Option<ContextItems<M>>,
    /// Whether the built-in Undo/Cut/Copy/Paste/Delete/Select All items follow the app's
    /// context-menu items (on by default).
    context_menu_edit_commands: bool,
    /// Tab stops, in space widths (Win32's edit control defaults to eight).
    tab_stops: i32,
    /// Keep the current line's indentation on Enter and add one level after `{`.
    auto_indent: bool,
    /// Insert the matching `}` after a typed `{`.
    auto_close_braces: bool,
    /// The text one indent level adds (`\t` unless set).
    indent_unit: String,
    /// The prefix Ctrl+/ toggles on the selected lines (`// ` when set).
    line_comment: Option<String>,
    /// The active completion template's fields and caret field.
    template: Option<TemplateState>,
    /// Optional per-line syntax highlighting, called once per logical line when it is first
    /// painted after an edit.
    highlighter: Option<Highlighter>,
    highlight: RefCell<HighlightCache>,
    /// The app's candidates for the word at the caret; `None` turns code completion off.
    completion_source: Option<CompletionSource>,
    completion_style: CompletionStyle,
    completion_rows: usize,
    /// The face and point size for an open candidate list, when it differs from the memo's
    /// text (a console's UI-face command list).
    completion_font: Option<(Font, u16)>,
    /// Open the candidate list after typing an identifier character, not only on '.' or
    /// Ctrl+Space. Off by default.
    auto_completion: bool,
    /// Extra characters that open the candidate list automatically when `auto_completion`
    /// is on (for example `(`, `,` or `:` in a controlled language).
    auto_completion_triggers: Vec<char>,
    /// Whether Enter accepts the selected completion item (on by default; a command line
    /// turns it off so Enter can run the command).
    completion_enter: bool,
    /// The open completion list, when there is one.
    completion: Option<CompletionState>,
    /// Sent with the committed text after the user accepts a completion item.
    on_completion: Option<Box<dyn Fn(String) -> M>>,
    /// The app's overloads for the function before an open parenthesis; `None` turns
    /// parameter hints off.
    signature_source: Option<SignatureSource>,
    /// The open parameter hint, when there is one.
    hint: Option<HintState>,
    /// Sent with the caret's character index after a user action moves the caret.
    on_caret: Option<Box<dyn Fn(usize) -> M>>,
    /// App keys that take precedence over editing but not over the completion popup.
    key_hook: Option<KeyHook<M>>,
    /// The face and style of the last paint, so the public caret geometry works before the
    /// next event (the memo does not otherwise hold the app/theme UI face).
    paint_font: RefCell<Option<Font>>,
    paint_style: Cell<TextStyle>,
}

impl<M> std::fmt::Debug for Memo<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Memo")
            .field("base", &self.base)
            .field("text", &self.text.text())
            .field("read_only", &self.read_only)
            .field("window_background", &self.window_background)
            .field("word_wrap", &self.word_wrap)
            .field("scroll_bars", &self.scroll_bars)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> Memo<M> {
    /// An empty memo with word wrap on, no bars and a 185×89 box (VCL's `TMemo` default
    /// size; its scroll bars default to `ssNone`).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Memo, ScrollBars, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(
    ///     Memo::new("Notes")
    ///         .word_wrap(true)
    ///         .with_scroll_bars(ScrollBars::Both)
    ///         .bounds(10, 10, 240, 120),
    /// );
    /// # }
    /// ```
    pub fn new(text: impl Into<String>) -> Self {
        let text: String = text.into();
        let text_initial = normalize(&text);
        let mut text = EditText::new(&text_initial);
        // Win32's WM_SETTEXT leaves the caret at the start; Edit puts it at the end.
        text.set_caret(0, false);
        let frame = Frame::classic(Size::new(185, 89), ScrollBars::None, true);
        let mut hscroll = Scroll::new(Orientation::Horizontal);
        hscroll.line = 8;
        Self {
            base: Base::with_size(185, 89),
            text,
            read_only: false,
            window_background: false,
            word_wrap: true,
            scroll_bars: ScrollBars::None,
            max_length: 0,
            want_tab: false,
            want_return: true,
            on_change: None,
            on_scroll: None,
            on_gutter_click: None,
            selecting: false,
            drag_and_drop: true,
            drop_caret: None,
            on_files_dropped: None,
            preedit: String::new(),
            focused: false,
            sticky: None,
            content_style: Cell::new(ContentStyle::classic()),
            frame: Cell::new(frame),
            vscroll: Cell::new(Scroll::new(Orientation::Vertical)),
            hscroll: Cell::new(hscroll),
            caret_dirty: Cell::new(true),
            caret_rect: Cell::new(None),
            line_height: Cell::new(13),
            line_pitch: None,
            line_numbers: false,
            gutter_width: Cell::new(0),
            mark_margin: 0,
            mark_margin_width: Cell::new(0),
            line_marks: Vec::new(),
            mark_images: Vec::new(),
            line_highlights: Vec::new(),
            decorations: RefCell::new(Vec::new()),
            decorations_text: RefCell::new(text_initial.clone()),
            chips: RefCell::new(Vec::new()),
            chips_text: RefCell::new(text_initial),
            hover_hint: None,
            hovered_chip: Cell::new(None),
            on_chip_click: None,
            chip_tooltip: None,
            link_at: None,
            on_link_click: None,
            hovered_link: Cell::new(None),
            pointer_position: Cell::new(None),
            ctrl_down: Cell::new(false),
            context_items: None,
            context_menu_edit_commands: true,
            tab_stops: TAB_STOPS,
            auto_indent: false,
            auto_close_braces: false,
            indent_unit: "\t".to_owned(),
            line_comment: None,
            template: None,
            highlighter: None,
            highlight: RefCell::new(HighlightCache::default()),
            completion_source: None,
            completion_style: CompletionStyle::default(),
            completion_rows: DEFAULT_ROWS,
            completion_font: None,
            auto_completion: false,
            auto_completion_triggers: Vec::new(),
            completion_enter: true,
            completion: None,
            on_completion: None,
            signature_source: None,
            hint: None,
            on_caret: None,
            key_hook: None,
            paint_font: RefCell::new(None),
            paint_style: Cell::new(TextStyle::default()),
        }
    }

    common_widget_methods!();

    /// Draws the memo in the bundled fixed-width face at 10 pt (Courier New metrics)
    /// instead of the UI face when the app set no font of its own. Off by default: a memo
    /// uses the UI face, as a VCL `TMemo` on a form does. An explicit widget font
    /// ([`font`](Self::font) or [`set_font`](Self::set_font)) still wins.
    pub fn monospace(mut self, monospace: bool) -> Self {
        self.base.monospace = monospace;
        self
    }

    /// [`monospace`](Self::monospace) without a builder.
    pub fn set_monospace(&mut self, monospace: bool) {
        if self.base.monospace != monospace {
            self.base.monospace = monospace;
            self.caret_dirty.set(true);
        }
    }

    /// Whether the memo asks for the bundled fixed-width face.
    pub fn is_monospace(&self) -> bool {
        self.base.monospace
    }

    /// Breaks lines at spaces to fit the width. On by default, as VCL's `TMemo.WordWrap`.
    /// With wrap on, a horizontal scroll bar is not shown and is not used.
    pub fn word_wrap(mut self, word_wrap: bool) -> Self {
        self.word_wrap = word_wrap;
        self
    }

    /// Which scroll bars to show (VCL's `TMemo.ScrollBars`).
    pub fn with_scroll_bars(mut self, scroll_bars: ScrollBars) -> Self {
        self.scroll_bars = scroll_bars;
        self
    }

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

    /// Lets the user drag the selection and drop text into the memo (Win32 RichEdit's
    /// built-in drag and drop). On by default; a read-only log pane usually turns it off.
    /// A plain [`Edit`](crate::widgets::Edit) is opt-in, as a plain EDIT control had no
    /// drag and drop.
    pub fn drag_and_drop(mut self, enabled: bool) -> Self {
        self.drag_and_drop = enabled;
        self
    }

    /// [`drag_and_drop`](Self::drag_and_drop) without a builder.
    pub fn set_drag_and_drop(&mut self, enabled: bool) {
        self.drag_and_drop = enabled;
    }

    /// Sends a message when files are dropped on the memo: paths on the desktop, names and
    /// bytes in the browser. An editor opens the dropped file.
    pub fn on_files_dropped(
        mut self,
        handler: impl Fn(&[crate::DroppedFile]) -> Option<M> + 'static,
    ) -> Self {
        self.on_files_dropped = Some(Box::new(handler));
        self
    }

    /// Keeps a read-only memo's background in the window color instead of the gray read-only
    /// face. Log and output panes use this so their text sits on the same paper as an editable
    /// field and follows the theme's `COLOR_WINDOW` through Classic, XP, Vista and scheme
    /// changes.
    pub fn window_background(mut self, window_background: bool) -> Self {
        self.window_background = window_background;
        self
    }

    /// Replaces the face's cell height as the line pitch, in logical pixels. Use it when a
    /// document's captured or designed leading is tighter than the face's em metrics (bevel
    /// Mono is a 15 px cell but XP Notepad's Lucida Console line is 13 px); the glyphs keep
    /// their own size and simply sit closer together. `None` follows the face.
    pub fn line_pitch(mut self, pitch: i32) -> Self {
        self.line_pitch = Some(pitch.max(1));
        self.caret_dirty.set(true);
        self
    }

    /// Removes the [`line_pitch`](Self::line_pitch) override.
    pub fn clear_line_pitch(&mut self) {
        self.line_pitch = None;
        self.caret_dirty.set(true);
    }

    /// Reserves a face-colored mark margin at the far left, `width` logical pixels wide,
    /// with a separator on its right. Mark pictures are centered in it and the line numbers,
    /// when on, sit to its right. Off by default.
    pub fn mark_margin(mut self, width: i32) -> Self {
        self.mark_margin = width.max(0);
        self.caret_dirty.set(true);
        self
    }

    /// Sets the mark margin width, silently.
    pub fn set_mark_margin(&mut self, width: i32) {
        if self.mark_margin != width.max(0) {
            self.mark_margin = width.max(0);
            self.caret_dirty.set(true);
        }
    }

    /// The mark margin's width from the last paint (zero when it is off).
    pub fn mark_margin_width(&self) -> i32 {
        self.mark_margin_width.get()
    }

    /// Draws a right-aligned line-number gutter in the left margin, as the 2002 IDE
    /// editors do. Off by default. The gutter follows the vertical scroll position, uses
    /// the memo's own face, and widens with the document's line count.
    pub fn line_numbers(mut self, show: bool) -> Self {
        self.line_numbers = show;
        self.caret_dirty.set(true);
        self
    }

    /// Turns the line-number gutter on or off, silently.
    pub fn set_line_numbers(&mut self, show: bool) {
        if self.line_numbers != show {
            self.line_numbers = show;
            self.caret_dirty.set(true);
        }
    }

    /// Whether the line-number gutter is on.
    pub fn has_line_numbers(&self) -> bool {
        self.line_numbers
    }

    /// The width of the line-number gutter from the last paint (zero when it is off).
    pub fn gutter_width(&self) -> i32 {
        self.gutter_width.get()
    }

    /// Sends the logical line (zero-based, as in [`lines`](Self::lines)) when the user presses
    /// the left button in the line-number gutter. The caret does not move. Not sent for
    /// programmatic calls.
    pub fn on_gutter_click(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_gutter_click = Some(Box::new(message));
        self
    }

    /// Registers the picture a [`MarkId`] draws in the gutter, or clears it with `None`.
    /// Marks are generic: the app decides what each id means.
    pub fn set_mark_image(&mut self, mark: MarkId, image: Option<crate::image::Image>) {
        let index = mark.get() as usize;
        if self.mark_images.len() <= index {
            self.mark_images.resize_with(index + 1, || None);
        }
        self.mark_images[index] = image;
    }

    /// Puts a mark in the mark margin beside `line` (a zero-based logical line), replacing
    /// any mark there; `None` clears the line.
    pub fn set_line_mark(&mut self, line: usize, mark: Option<MarkId>) {
        if self.line_marks.len() <= line {
            self.line_marks.resize_with(line + 1, Vec::new);
        }
        self.line_marks[line].clear();
        if let Some(mark) = mark {
            self.line_marks[line].push(mark);
        }
    }

    /// Adds a mark to `line` without removing the marks already there. Marks paint in the
    /// order they were added, so a later mark (an execution arrow) draws over an earlier
    /// one (a breakpoint dot).
    pub fn add_line_mark(&mut self, line: usize, mark: MarkId) {
        if self.line_marks.len() <= line {
            self.line_marks.resize_with(line + 1, Vec::new);
        }
        if !self.line_marks[line].contains(&mark) {
            self.line_marks[line].push(mark);
        }
    }

    /// The first mark on `line`, if any.
    pub fn line_mark(&self, line: usize) -> Option<MarkId> {
        self.line_marks
            .get(line)
            .and_then(|marks| marks.first().copied())
    }

    /// Every mark on `line`, in painting order.
    pub fn line_marks(&self, line: usize) -> &[MarkId] {
        self.line_marks.get(line).map_or(&[], Vec::as_slice)
    }

    /// Clears every mark margin mark.
    pub fn clear_line_marks(&mut self) {
        self.line_marks.clear();
    }

    /// Paints `line`'s whole row in `background` with `text` as the text color; `None`
    /// clears the highlight. Works on logical lines, so a wrapped line highlights all its
    /// display rows.
    pub fn set_line_highlight(&mut self, line: usize, colors: Option<(Color, Color)>) {
        if self.line_highlights.len() <= line {
            self.line_highlights.resize(line + 1, None);
        }
        self.line_highlights[line] = colors;
    }

    /// The highlight on `line`, if any.
    pub fn line_highlight(&self, line: usize) -> Option<(Color, Color)> {
        self.line_highlights.get(line).copied().flatten()
    }

    /// Clears every line highlight.
    pub fn clear_line_highlights(&mut self) {
        self.line_highlights.clear();
    }

    /// Marks ranges of logical lines with compiler-style squiggles, underlines or boxes.
    /// Replaces the previous set. Decorations follow inserts and deletes as the user edits
    /// and are dropped when their text is deleted. A decoration with a hint supplies the
    /// memo's hover tooltip over its range.
    pub fn with_decorations(mut self, decorations: Vec<Decoration>) -> Self {
        self.set_decorations(decorations);
        self
    }

    /// Sets the compiler-style marks, silently.
    pub fn set_decorations(&mut self, decorations: Vec<Decoration>) {
        *self.decorations.get_mut() = decorations;
        self.decorations_text.replace(self.text.text().to_owned());
    }

    /// A copy of the current marks, after any edits have shifted them.
    pub fn decorations(&self) -> Vec<Decoration> {
        self.decorations.borrow().clone()
    }

    /// Removes every compiler-style mark.
    pub fn clear_decorations(&mut self) {
        self.decorations.get_mut().clear();
    }

    /// Marks ranges of logical lines with inline chips: filled pills with optional icons and
    /// labels drawn over the underlying text. Replaces the previous set; chips follow edits
    /// like decorations.
    pub fn with_chips(mut self, chips: Vec<Chip>) -> Self {
        self.set_chips(chips);
        self
    }

    /// Sets the inline chips, silently.
    pub fn set_chips(&mut self, chips: Vec<Chip>) {
        *self.chips.get_mut() = chips;
        self.chips_text.replace(self.text.text().to_owned());
    }

    /// A copy of the current chips, after any edits have shifted them.
    pub fn chips(&self) -> Vec<Chip> {
        self.chips.borrow().clone()
    }

    /// Removes every inline chip.
    pub fn clear_chips(&mut self) {
        self.chips.get_mut().clear();
    }

    /// Supplies a per-point tooltip: the callback receives the text and the character index
    /// under the pointer and returns the hint to show, or `None`. It replaces the widget's
    /// plain [`hint`](Self::hint) while the pointer is over the text. The memo knows nothing
    /// about the meaning of the text; an editor might use it to show a value under the word.
    pub fn hover_hint(
        mut self,
        source: impl Fn(&str, usize) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.hover_hint = Some(Box::new(source));
        self
    }

    /// Replaces the per-point tooltip source, silently.
    pub fn set_hover_hint(
        &mut self,
        source: Option<impl Fn(&str, usize) -> Option<String> + Send + Sync + 'static>,
    ) {
        self.hover_hint = source.map(|source| Box::new(source) as HoverHint);
    }

    /// Sets the tab stops, in space widths (the default is eight, as in Win32's edit).
    pub fn with_tab_stops(mut self, stops: i32) -> Self {
        self.tab_stops = stops.max(1);
        self.caret_dirty.set(true);
        self
    }

    /// Sets the tab stops, silently.
    pub fn set_tab_stops(&mut self, stops: i32) {
        self.tab_stops = stops.max(1);
        self.caret_dirty.set(true);
    }

    /// The tab stops, in space widths.
    pub fn tab_stops(&self) -> i32 {
        self.tab_stops
    }

    /// Sends `message(event)` when a chip is double-clicked, Ctrl+clicked, or its drop-down
    /// arrow is clicked. A single click on a chip still places the caret.
    pub fn on_chip_click(mut self, message: impl Fn(ChipEvent) -> M + 'static) -> Self {
        self.on_chip_click = Some(Box::new(message));
        self
    }

    /// Replaces the chip-click handler, silently.
    pub fn set_on_chip_click(&mut self, handler: Option<impl Fn(ChipEvent) -> M + 'static>) {
        self.on_chip_click =
            handler.map(|handler| Box::new(handler) as Box<dyn Fn(ChipEvent) -> M>);
    }

    /// Supplies a rich tooltip for the chip at an index on hover (built lazily).
    pub fn chip_tooltip(mut self, source: impl Fn(usize) -> Option<Tooltip> + 'static) -> Self {
        self.chip_tooltip = Some(Box::new(source));
        self
    }

    /// Replaces the chip tooltip source, silently.
    pub fn set_chip_tooltip(
        &mut self,
        source: Option<impl Fn(usize) -> Option<Tooltip> + 'static>,
    ) {
        self.chip_tooltip = source.map(|source| Box::new(source) as _);
    }

    /// Adds app menu items above the built-in edit commands on right-click. The callback
    /// receives the character index and chip under the menu point (and the point).
    pub fn context_menu_items(
        mut self,
        items: impl Fn(MemoMenuInfo, Point) -> Vec<MenuItem<M>> + 'static,
    ) -> Self {
        self.context_items = Some(Box::new(items));
        self
    }

    /// Whether the built-in edit commands (Undo, Cut, Copy, Paste, Delete, Select All) follow
    /// the app's context-menu items. On by default; an app that supplies the edit commands
    /// itself (from its own command registry) turns it off.
    pub fn context_menu_edit_commands(mut self, show: bool) -> Self {
        self.context_menu_edit_commands = show;
        self
    }

    /// Supplies a generic link lookup for Ctrl+hover and Ctrl+click. `find` gets a UTF-8 byte
    /// offset in the text and returns the byte span `(start, end)` of the link there, or
    /// `None`. While Ctrl is held over a link the memo underlines the span in the scheme's
    /// link color and shows a hand cursor; a Ctrl+click sends `click` with the clicked byte
    /// offset. The memo itself knows nothing about what a link means.
    pub fn link_at(
        mut self,
        find: impl Fn(usize) -> Option<(usize, usize)> + Send + Sync + 'static,
    ) -> Self {
        self.link_at = Some(Box::new(find));
        self
    }

    /// Sets the link lookup silently.
    pub fn set_link_at(
        &mut self,
        find: Option<impl Fn(usize) -> Option<(usize, usize)> + Send + Sync + 'static>,
    ) {
        self.link_at = find.map(|find| Box::new(find) as _);
        self.hovered_link.set(None);
    }

    /// Sends `message(byte_offset)` on a Ctrl+click in the text (outside a chip).
    pub fn on_link_click(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_link_click = Some(Box::new(message));
        self
    }

    /// Scrolls so the display line containing character `index` is visible with at least
    /// `margin` display lines above and below it where the view has room, rather than
    /// pinning it to the last row. Use it after programmatic navigation such as Go to
    /// Definition.
    pub fn reveal_index(&mut self, index: usize, margin: usize) {
        self.refresh_frame();
        let style = self.base.text_style(self.paint_style.get());
        let font = self
            .base
            .font
            .clone()
            .or_else(|| self.paint_font.borrow().clone());
        self.sync_scrolls(font.as_ref(), style);
        let width = if self.word_wrap {
            self.frame.get().text.width.max(1)
        } else {
            i32::MAX
        };
        let layout = self.layout_for(width, font.as_ref(), style);
        let frame = self.frame.get();
        let page = (frame.text.height / layout.line_height).max(1);
        if page <= 1 {
            return;
        }
        let (line, _) = layout.position(index.min(self.text.len()));
        let margin = (margin as i32).min((page - 1) / 2).max(0);
        let mut v = self.vscroll.get();
        let max = (layout.lines.len() as i32 - page).max(0);
        let pos = v.pos().clamp(0, max);
        let line = line as i32;
        let mut next = pos;
        if line - margin < pos {
            next = line - margin;
        } else if line + margin >= pos + page {
            next = line + margin - page + 1;
        }
        next = next.clamp(0, max);
        v.set_range(layout.lines.len() as i32, page);
        v.set_pos(next);
        self.vscroll.set(v);
        self.caret_dirty.set(false);
    }

    /// Sets whether Enter keeps the current line's indentation and adds one level after `{`.
    pub fn auto_indent(mut self, auto_indent: bool) -> Self {
        self.auto_indent = auto_indent;
        self
    }

    /// Sets whether typing `{` inserts its closing `}` and puts the caret between them.
    pub fn auto_close_braces(mut self, auto_close: bool) -> Self {
        self.auto_close_braces = auto_close;
        self
    }

    /// Sets the text one indent level adds (a tab by default).
    pub fn indent_unit(mut self, unit: impl Into<String>) -> Self {
        let unit = unit.into();
        if !unit.is_empty() {
            self.indent_unit = unit;
        }
        self
    }

    /// Sets the line comment prefix toggled by Ctrl+/ (off by default).
    pub fn line_comment(mut self, prefix: impl Into<String>) -> Self {
        self.line_comment = Some(prefix.into());
        self
    }

    /// The chip under a widget-relative point, if any.
    pub fn chip_at_point(&self, point: Point) -> Option<ChipEvent> {
        let font = self.paint_font.borrow();
        let style = self.paint_style.get();
        let (index, arrow) = self.chip_hit(point, font.as_ref(), style)?;
        let range = self.chips.borrow().get(index)?.range;
        Some(ChipEvent {
            index,
            range,
            arrow,
            clicks: 1,
            ctrl: false,
            shift: false,
            alt: false,
        })
    }

    /// Whether Tab inserts a tab (VCL's `TMemo.WantTabs`). Off by default: Tab moves the
    /// focus. Shift+Tab still moves focus unless a template is active; with `want_tab` both
    /// indent and outdent the selected lines.
    pub fn want_tab(mut self, want_tab: bool) -> Self {
        self.want_tab = want_tab;
        self
    }

    /// Whether Enter inserts a line break (VCL's `TMemo.WantReturns`, on by default) or goes
    /// to the dialog's default button.
    pub fn want_return(mut self, want_return: bool) -> Self {
        self.want_return = want_return;
        self
    }

    /// Sends `message(text)` whenever the user changes the text.
    pub fn on_change(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message` after a user action scrolls the text (a key that moves the caret
    /// out of view, the wheel, or a scroll bar). Read [`first_visible_line`](Self::first_visible_line)
    /// and [`line_height`](Self::line_height) in `update` to redraw a gutter or ruler.
    pub fn on_scroll(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_scroll = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes after a user action scrolls the text.
    pub fn on_scroll_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_scroll = Some(Box::new(message));
        self
    }

    /// Sends `message(caret)` after a user action moves the caret: typing, an arrow or
    /// navigation key, Backspace/Delete, paste, undo or a click. Programmatic
    /// [`set_caret`](Self::set_caret), [`set_selection`](Self::set_selection) and [`set_text`](Self::set_text)
    /// send nothing.
    pub fn on_caret(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_caret = Some(Box::new(message));
        self
    }

    /// Handles a key the memo would otherwise edit or navigate with. The completion popup
    /// gets its keys first, so Up/Down still navigate an open list; then this handler runs,
    /// and returning a message consumes the key. `None` lets the memo handle it normally.
    pub fn on_key(mut self, handler: impl Fn(&KeyEvent) -> Option<M> + 'static) -> Self {
        self.key_hook = Some(Box::new(handler));
        self
    }

    /// Supplies the candidates for a code-completion list. The source is called only for a
    /// user action: Ctrl+Space, Ctrl+J, or typing `.` or `->`. It gets the text, the caret,
    /// the word being typed and the receiver before a `.`/`->`, and returns the candidates;
    /// return an empty list to leave the list closed. The memo filters the candidates by the
    /// typed prefix, navigates and commits them.
    pub fn completion_source(
        mut self,
        source: impl Fn(&CompletionContext<'_>) -> Vec<CompletionItem> + Send + Sync + 'static,
    ) -> Self {
        self.completion_source = Some(Box::new(source));
        self
    }

    /// Removes the completion source and closes any open list.
    pub fn clear_completion_source(&mut self) {
        self.completion_source = None;
        self.completion = None;
    }

    /// The list's look: C++Builder's kind-word column or VS.NET's glyph and detail column.
    pub fn completion_style(mut self, style: CompletionStyle) -> Self {
        self.completion_style = style;
        self
    }

    /// Sets the completion list's look.
    pub fn set_completion_style(&mut self, style: CompletionStyle) {
        self.completion_style = style;
    }

    /// How many rows the list shows before it scrolls (VCL's `DropDownCount`, 10 here).
    pub fn completion_rows(mut self, rows: usize) -> Self {
        self.completion_rows = rows.max(1);
        self
    }

    /// Sets how many completion rows show before the list scrolls.
    pub fn set_completion_rows(&mut self, rows: usize) {
        self.completion_rows = rows.max(1);
    }

    /// Draws the completion list in `font` at `size` instead of the memo's own face. A
    /// command console keeps its fixed-pitch text but shows command names in the UI face.
    pub fn completion_font(mut self, font: Font, size: u16) -> Self {
        self.completion_font = Some((font, size.max(1)));
        self
    }

    /// Sets the completion list's face and size, or `None` for the memo's own.
    pub fn set_completion_font(&mut self, font: Option<(Font, u16)>) {
        self.completion_font = font.map(|(font, size)| (font, size.max(1)));
    }

    /// Opens the candidate list after typing an identifier character as well as after `.`,
    /// `->` and Ctrl+Space. Off by default, so a code editor keeps IntelliSense's behavior.
    pub fn auto_completion(mut self, auto: bool) -> Self {
        self.auto_completion = auto;
        self
    }

    /// Chooses whether typing an identifier opens the completion list.
    pub fn set_auto_completion(&mut self, auto: bool) {
        self.auto_completion = auto;
    }

    /// The extra punctuation characters that open the completion list automatically when
    /// `auto_completion` is on (for example `"(:, @"` in an editor that opens pickers at
    /// argument positions).
    pub fn auto_completion_triggers(mut self, triggers: impl AsRef<str>) -> Self {
        self.auto_completion_triggers = triggers.as_ref().chars().collect();
        self
    }

    /// Sets the extra characters that open completion automatically.
    pub fn set_auto_completion_triggers(&mut self, triggers: impl AsRef<str>) {
        self.auto_completion_triggers = triggers.as_ref().chars().collect();
    }

    /// Whether Enter accepts the selected completion item (the default). A command line
    /// turns this off so Enter runs the typed command; Tab, a double-click and the arrow
    /// keys still navigate and accept the list.
    pub fn completion_enter(mut self, accepts: bool) -> Self {
        self.completion_enter = accepts;
        self
    }

    /// Chooses whether Enter accepts the selected completion item.
    pub fn set_completion_enter(&mut self, accepts: bool) {
        self.completion_enter = accepts;
    }

    /// Sends `message(text)` after the user accepts a completion item with Enter, Tab or a
    /// click. The text is what was inserted, template body included.
    pub fn on_completion(mut self, message: impl Fn(String) -> M + 'static) -> Self {
        self.on_completion = Some(Box::new(message));
        self
    }

    /// Supplies the overloads for a parameter hint. The source is called when the user types
    /// `(` after an identifier, and gets the callee's name and the argument the caret is in;
    /// return an empty list for no hint. The hint tracks the caret across commas, cycles
    /// overloads with Up/Down, and closes on `)`, Esc or when the caret leaves the call.
    pub fn signature_source(
        mut self,
        source: impl Fn(&SignatureContext<'_>) -> Vec<Signature> + Send + Sync + 'static,
    ) -> Self {
        self.signature_source = Some(Box::new(source));
        self
    }

    /// Removes the signature source and closes any open hint.
    pub fn clear_signature_source(&mut self) {
        self.signature_source = None;
        self.hint = None;
    }

    /// Whether a completion list is open.
    pub fn completion_open(&self) -> bool {
        self.completion.is_some()
    }

    /// The name of the selected completion item, if the list is open with a selection.
    pub fn completion_selected(&self) -> Option<&str> {
        let state = self.completion.as_ref()?;
        let selected = state.selected?;
        state.items.get(selected).map(|item| item.text.as_str())
    }

    /// The number of items the open list shows after filtering by the typed prefix.
    pub fn completion_visible_rows(&self) -> usize {
        self.completion
            .as_ref()
            .map_or(0, |state| state.filtered.len())
    }

    /// Whether a parameter hint is showing.
    pub fn hint_open(&self) -> bool {
        self.hint.is_some()
    }

    /// The argument the open hint marks bold, zero-based.
    pub fn hint_argument(&self) -> Option<usize> {
        self.hint.as_ref().map(|hint| hint.argument)
    }

    /// The shown overload and the overload count, zero-based, when a hint is open.
    pub fn hint_overload(&self) -> Option<(usize, usize)> {
        self.hint
            .as_ref()
            .map(|hint| (hint.selected, hint.signatures.len()))
    }

    /// The documentation / dialect note of the shown hint's overload, when one is open.
    pub fn hint_doc(&self) -> Option<&str> {
        let hint = self.hint.as_ref()?;
        hint.signatures
            .get(hint.selected)
            .and_then(|signature| signature.doc.as_deref())
    }

    /// Colors the text line by line. `highlight` is called with one logical line (without
    /// its `\n`) and fills `spans` with the styled character ranges it wants; one color or
    /// weight per range. The result is cached per line and recomputed only for lines that
    /// scroll into view after the text changes, so it is not called per frame and needs no
    /// per-frame allocation while the text is unchanged.
    ///
    /// This is the minimal editor hook behind Bevel Studio's C++ coloring: the app decides
    /// the tokens, colors and weights. Spans are character offsets within the line. Word
    /// wrap may split one logical line across several display lines; the spans still apply.
    pub fn highlighter(
        mut self,
        highlight: impl Fn(&str, &mut Vec<Span>) + Send + Sync + 'static,
    ) -> Self {
        self.highlighter = Some(Box::new(highlight));
        self.highlight.get_mut().lines.clear();
        self
    }

    /// Replaces the highlighter, or removes it with `None`.
    pub fn set_highlighter(&mut self, highlight: Option<Highlighter>) {
        self.highlighter = highlight;
        self.highlight.get_mut().lines.clear();
    }

    /// Forgets the cached highlighting, for example after the app changed what a callback
    /// would return without changing the text (a language change).
    pub fn invalidate_highlighting(&self) {
        self.highlight.borrow_mut().lines.clear();
    }

    /// The spans for logical line `index`, computed on first use and cached.
    fn highlight_spans<'a>(&'a self, layout: &Layout, index: usize) -> Option<RefMut<'a, [Span]>> {
        let highlighter = self.highlighter.as_ref()?;
        let mut cache = self.highlight.borrow_mut();
        if cache.lines.len() <= index {
            cache.lines.resize_with(index + 1, || None);
        }
        if cache.lines[index].is_none() {
            let text = layout.logical_text(index);
            let mut spans = Vec::new();
            highlighter(&text, &mut spans);
            cache.lines[index] = Some(spans);
        }
        Some(RefMut::map(cache, |cache: &mut HighlightCache| {
            cache.lines[index].as_deref_mut().unwrap_or_default()
        }))
    }

    /// The text, with `\n` line breaks.
    pub fn text(&self) -> &str {
        self.text.text()
    }

    /// The IME composition text shown at the caret, empty when no composition is active.
    pub fn preedit_text(&self) -> &str {
        &self.preedit
    }

    /// The lines, without their `\n`. An empty memo has one empty line.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.text().split('\n')
    }

    /// Replaces the text without sending a message, clears the undo step and puts the caret
    /// at the start. `\r\n` is normalized to `\n`.
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text: String = text.into();
        let text = normalize(&text);
        self.text.set_text(&text);
        self.decorations.get_mut().clear();
        self.decorations_text.replace(text.clone());
        self.chips.get_mut().clear();
        self.chips_text.replace(text);
        self.text.set_caret(0, false);
        self.sticky = None;
        self.preedit.clear();
        self.caret_dirty.set(true);
        self.highlight.get_mut().lines.clear();
        self.completion = None;
        self.hint = None;
        self.template = None;
        self.hovered_chip.set(None);
        self.hovered_link.set(None);
        self.pointer_position.set(None);
    }

    /// Makes the memo read-only or editable again.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    /// Turns [`window_background`](Self::window_background) on or off silently.
    pub fn set_window_background(&mut self, window_background: bool) {
        self.window_background = window_background;
    }

    /// Whether the memo is read-only.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Whether a read-only memo keeps the window background.
    pub fn has_window_background(&self) -> bool {
        self.window_background
    }

    /// Chooses whether long lines wrap.
    pub fn set_word_wrap(&mut self, word_wrap: bool) {
        self.word_wrap = word_wrap;
        if word_wrap {
            let mut hscroll = Scroll::new(Orientation::Horizontal);
            hscroll.line = 8;
            self.hscroll.set(hscroll);
        }
        self.caret_dirty.set(true);
    }

    /// Whether long lines wrap.
    pub fn has_word_wrap(&self) -> bool {
        self.word_wrap
    }

    /// Chooses which scroll bars the memo shows.
    pub fn set_scroll_bars(&mut self, scroll_bars: ScrollBars) {
        self.scroll_bars = scroll_bars;
        self.caret_dirty.set(true);
    }

    /// Which scroll bars the memo shows.
    pub fn scroll_bars(&self) -> ScrollBars {
        self.scroll_bars
    }

    /// Sets the longest text the memo accepts, in bytes; zero means no limit.
    pub fn set_max_length(&mut self, max_length: usize) {
        self.max_length = max_length;
    }

    /// Chooses whether Tab inserts a tab instead of moving the focus.
    pub fn set_want_tab(&mut self, want_tab: bool) {
        self.want_tab = want_tab;
    }

    /// Chooses whether Enter inserts a line break instead of pressing the default button.
    pub fn set_want_return(&mut self, want_return: bool) {
        self.want_return = want_return;
    }

    /// Whether Ctrl+Z has something to undo (or redo).
    pub fn can_undo(&self) -> bool {
        self.text.can_undo()
    }

    /// The caret's character index.
    pub fn caret(&self) -> usize {
        self.text.caret()
    }

    /// Moves the caret to `index` without sending a message. A programmatic move also
    /// dismisses the editor's completion list and parameter hint.
    pub fn set_caret(&mut self, index: usize) {
        self.text.set_caret(index, false);
        self.sticky = None;
        self.caret_dirty.set(true);
        self.completion = None;
        self.hint = None;
    }

    /// The caret's byte offset in [`text`](Self::text).
    pub fn caret_byte(&self) -> usize {
        byte_at(self.text.text(), self.text.caret())
    }

    /// Moves the caret to byte offset `byte`, clamped to a character boundary, without
    /// sending a message.
    pub fn set_caret_byte(&mut self, byte: usize) {
        let text = self.text.text();
        let mut byte = byte.min(text.len());
        while byte > 0 && !text.is_char_boundary(byte) {
            byte -= 1;
        }
        let index = text[..byte].chars().count();
        self.set_caret(index);
    }

    /// The byte offset of character index `index`.
    pub fn byte_at_char(&self, index: usize) -> usize {
        byte_at(self.text.text(), index)
    }

    /// The character index containing byte offset `byte` (rounded down to a boundary).
    pub fn char_at_byte(&self, byte: usize) -> usize {
        let text = self.text.text();
        let mut byte = byte.min(text.len());
        while byte > 0 && !text.is_char_boundary(byte) {
            byte -= 1;
        }
        text[..byte].chars().count()
    }

    /// Replaces byte range `start..end` with `replacement` as one programmatic edit that
    /// keeps the undo step (unlike [`set_text`](Self::set_text)), puts the caret after the
    /// replacement and sends no message. `\r\n` in the replacement is normalized to `\n`.
    pub fn replace_byte_range(&mut self, start: usize, end: usize, replacement: &str) {
        let old = self.text.text().to_owned();
        let mut start = start.min(old.len());
        while start > 0 && !old.is_char_boundary(start) {
            start -= 1;
        }
        let mut end = end.min(old.len());
        while end > 0 && !old.is_char_boundary(end) {
            end -= 1;
        }
        let end = end.max(start);
        let replacement = normalize(replacement);
        let start_char = old[..start].chars().count();
        let end_char = old[..end].chars().count();
        if self
            .text
            .replace_char_range(start_char, end_char, &replacement)
        {
            let new = self.text.text().to_owned();
            self.sync_after_edit(&old, &new);
            self.sticky = None;
            self.preedit.clear();
            self.caret_dirty.set(true);
            self.highlight.get_mut().lines.clear();
            self.completion = None;
            self.hint = None;
            self.template = None;
        }
    }

    /// Runs the decoration/chip shift and cache bookkeeping shared by user and programmatic
    /// edits.
    fn sync_after_edit(&self, old: &str, new: &str) {
        {
            let decorations_text = self.decorations_text.borrow().clone();
            if decorations_text != new {
                shift_decorations(&mut self.decorations.borrow_mut(), old, new);
                self.decorations_text.replace(new.to_owned());
            }
        }
        {
            let chips_text = self.chips_text.borrow().clone();
            if chips_text != new {
                shift_chips(&mut self.chips.borrow_mut(), old, new);
                self.chips_text.replace(new.to_owned());
            }
        }
    }

    /// The selection as an ordered char range.
    pub fn selection(&self) -> (usize, usize) {
        self.text.selection()
    }

    /// The selected text, with `\n` line breaks.
    pub fn selected_text(&self) -> String {
        self.text.selected_text()
    }

    /// Selects chars `start..end`.
    pub fn set_selection(&mut self, start: usize, end: usize) {
        self.text.select(start, end);
        self.sticky = None;
        self.caret_dirty.set(true);
        self.completion = None;
        self.hint = None;
    }

    /// Selects the whole text.
    pub fn select_all(&mut self) {
        self.text.select_all();
        self.sticky = None;
        self.caret_dirty.set(true);
    }

    /// How the text is scrolled: `x` is horizontal pixels and `y` the first visible display
    /// line.
    pub fn scroll_position(&self) -> Point {
        Point::new(self.hscroll.get().pos(), self.vscroll.get().pos())
    }

    /// The display line at the top of the text area (wrapped lines count separately).
    pub fn first_visible_line(&self) -> usize {
        self.vscroll.get().pos().max(0) as usize
    }

    /// The UI font's line height from the last layout, in logical pixels. A widget with its
    /// own face and point size reports that face's cell even before the first paint, so a
    /// gutter drawn at start-up lines up with the editor.
    pub fn line_height(&self) -> i32 {
        if let Some(pitch) = self.line_pitch {
            return pitch.max(1);
        }
        if let (Some(font), Some(size)) = (&self.base.font, self.base.font_size) {
            let style = TextStyle {
                size,
                ..TextStyle::default()
            };
            return measure(Some(font), "", style).height.max(1);
        }
        self.line_height.get().max(1)
    }

    /// How many display lines fit in the text area.
    pub fn visible_lines(&self) -> i32 {
        self.refresh_frame();
        (self.frame.get().text.height / self.line_height()).max(1)
    }

    /// The caret's rectangle for character `index`, in the memo window's coordinates: the
    /// caret's x, the top of its display line, 1 px wide and one line high. The scroll
    /// position and the widget's laid-out size are used as they are now, so a caller that
    /// wants the caret on screen should first move it (or paint) and then ask.
    ///
    /// An app anchors a popup at this rectangle: the popup API adds the widget's position
    /// itself, so a widget-relative anchor is what it wants. `None` only when the index is
    /// past the end of the text.
    pub fn caret_rect_at(&self, index: usize) -> Option<Rect> {
        if index > self.text.len() {
            return None;
        }
        let style = self.base.text_style(self.paint_style.get());
        let font = self
            .base
            .font
            .clone()
            .or_else(|| self.paint_font.borrow().clone());
        Some(self.caret_rect_with(index, font.as_ref(), style))
    }

    /// The top-left point of [`caret_rect_at`](Self::caret_rect_at), for callers that want a
    /// point rather than a rectangle.
    pub fn caret_point_at(&self, index: usize) -> Option<Point> {
        self.caret_rect_at(index).map(|rect| rect.origin())
    }

    /// [`caret_rect_at`](Self::caret_rect_at) with the event's font and text style, which
    /// carry the active theme's UI size before the first paint.
    fn caret_rect_with(&self, index: usize, font: Option<&Font>, style: TextStyle) -> Rect {
        self.refresh_frame();
        let frame = self.frame.get();
        let width = if self.word_wrap {
            frame.text.width.max(1)
        } else {
            i32::MAX
        };
        let layout = self.layout_for(width, font, style);
        let (line, x) = layout.position(index.min(self.text.len()));
        let pos = self.vscroll.get().pos();
        let scroll_x = self.hscroll.get().pos();
        Rect::new(
            frame.text.x - scroll_x + x,
            frame.text.y + (line as i32 - pos) * layout.line_height,
            1,
            layout.line_height,
        )
    }

    fn changed(&mut self, cx: &mut EventCx<'_, M>) {
        let text = self.text.text().to_owned();
        let old = self.decorations_text.borrow().clone();
        if old != text {
            shift_decorations(&mut self.decorations.borrow_mut(), &old, &text);
            self.decorations_text.replace(text.clone());
        }
        let old_chips = self.chips_text.borrow().clone();
        if old_chips != text {
            shift_chips(&mut self.chips.borrow_mut(), &old_chips, &text);
            self.chips_text.replace(text.clone());
        }
        if let Some(template) = self.template.as_mut()
            && old != text
        {
            shift_template(template, &old, &text);
        }
        if let Some(message) = &self.on_change {
            cx.emit(message(self.text.text().to_owned()));
        }
        self.highlight.borrow_mut().lines.clear();
        self.hovered_link.set(None);
        self.caret_dirty.set(true);
        cx.request_redraw();
    }

    fn notify_scroll(&self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_scroll {
            cx.emit(message());
        }
    }

    fn notify_caret(&self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_caret {
            cx.emit(message(self.text.caret()));
        }
    }

    /// Opens the completion list at the caret, asking the app for the candidates around the
    /// word being typed. `receiver` is the word before a `.`/`->` just before it.
    fn open_completion(&mut self, trigger: CompletionTrigger, cx: &mut EventCx<'_, M>) {
        let Some(source) = &self.completion_source else {
            return;
        };
        let text = self.text.text();
        let caret = self.text.caret();
        let start = word_start_at(text, caret);
        let prefix = &text[byte_at(text, start)..byte_at(text, caret)];
        let receiver = receiver_before(text, start);
        let items = source(&CompletionContext {
            text,
            caret,
            prefix,
            receiver: receiver.as_deref(),
            trigger,
        });
        if items.is_empty() {
            self.close_completion(cx);
            return;
        }
        let (font, style) = match &self.completion_font {
            Some((font, size)) => (
                Some(font),
                crate::text::TextStyle {
                    size: *size,
                    ..cx.style
                },
            ),
            None => (cx.font, cx.style),
        };
        let (size, row_height, rows) = completion::popup_size(
            &items,
            self.completion_style,
            self.completion_rows,
            font,
            style,
            &cx.metrics,
        );
        let anchor = self.caret_rect_with(caret, cx.font, cx.style);
        let any_detail = items.iter().any(|item| item.detail.is_some());
        let mut state = CompletionState {
            items,
            filtered: Vec::new(),
            base: start,
            open_caret: self.text.caret(),
            selected: None,
            scroll: Scroll::new(Orientation::Vertical),
            rows,
            row_height,
            style: self.completion_style,
            any_detail,
            width: size.width,
        };
        state.retune(prefix);
        self.completion = Some(state);
        cx.open_popup(anchor, size);
        cx.request_redraw();
    }

    /// Closes the completion list, discarding its selection.
    fn close_completion(&mut self, cx: &mut EventCx<'_, M>) {
        if self.completion.take().is_some() {
            cx.close_popup();
        }
    }

    /// Filters the open list by the word now at the caret, closing it if the caret left the
    /// typed prefix (Backspace past its start).
    fn update_completion(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(base) = self.completion.as_ref().map(|state| state.base) else {
            return;
        };
        let caret = self.text.caret();
        if caret < base {
            self.close_completion(cx);
            return;
        }
        let text = self.text.text();
        let prefix = &text[byte_at(text, base)..byte_at(text, caret)];
        if let Some(state) = &mut self.completion {
            state.retune(prefix);
        }
        cx.request_redraw();
    }

    /// Moves the completion selection by `delta` rows (clamped at the ends, as a list does).
    fn move_completion(&mut self, delta: i32, cx: &mut EventCx<'_, M>) {
        if let Some(state) = &mut self.completion
            && state.move_selection(delta)
        {
            cx.request_redraw();
        }
    }

    fn edge_completion(&mut self, last: bool, cx: &mut EventCx<'_, M>) {
        if let Some(state) = &mut self.completion
            && state.select_edge(last)
        {
            cx.request_redraw();
        }
    }

    /// Replaces the typed prefix with the selected item's text (or a template's body) and
    /// puts the caret where the item asks. A user action, so it reports the change and the
    /// accepted text.
    fn commit_completion(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(state) = self.completion.take() else {
            return;
        };
        let Some(selected) = state.selected else {
            cx.close_popup();
            return;
        };
        let Some(item) = state.items.get(selected) else {
            cx.close_popup();
            return;
        };
        let inserted = item.insert.clone().unwrap_or_else(|| item.text.clone());
        if !item.insert_on_accept {
            cx.close_popup();
            if let Some(message) = &self.on_completion {
                cx.emit(message(inserted));
            }
            cx.request_redraw();
            return;
        }
        let caret = self.text.caret();
        let open_caret = state.open_caret;
        let delta = caret as isize - open_caret as isize;
        let adjust = |position: usize, is_end: bool| -> usize {
            let moves = if is_end {
                position >= open_caret
            } else {
                position > open_caret
            };
            let shifted = if moves {
                (position as isize + delta).max(0) as usize
            } else {
                position
            };
            shifted.min(self.text.len())
        };
        let (replace_start, replace_end) = item
            .replace
            .map(|(start, end)| (adjust(start, false), adjust(end, true)))
            .unwrap_or((state.base, caret));
        if replace_end < replace_start || replace_start > self.text.len() {
            cx.close_popup();
            return;
        }
        let (rendered, fields) = parse_template(&inserted);
        let fallback_caret = item.caret;
        self.text.select(replace_start, replace_end);
        if self.text.insert(&rendered, self.max_length, false) {
            let (template, first_caret) = if !fields.is_empty() {
                let len = self.text.len();
                let fields: Vec<TemplateField> = fields
                    .into_iter()
                    .map(|(start, end)| TemplateField {
                        start: (replace_start + start).min(len),
                        end: (replace_start + end).min(len),
                    })
                    .collect();
                let template = TemplateState { fields, active: 0 };
                let first = template.fields[0];
                (Some(template), (first.start, first.end))
            } else {
                let inside = fallback_caret
                    .unwrap_or_else(|| rendered.chars().count())
                    .min(rendered.chars().count());
                (None, (replace_start + inside, replace_start + inside))
            };
            self.template = None;
            self.text.select(first_caret.0, first_caret.1);
            self.sticky = None;
            self.changed(cx);
            if let Some(template) = template {
                let first = template.fields[template.active];
                self.template = Some(template);
                self.text.select(first.start, first.end);
            }
            self.reveal_now(cx.font, cx.style, cx);
            self.notify_caret(cx);
            if let Some(offset) = rendered.find('(') {
                let open = replace_start + rendered[..offset].chars().count();
                self.open_hint(open, cx);
            }
            if let Some(message) = &self.on_completion {
                cx.emit(message(inserted.clone()));
            }
        }
        cx.close_popup();
        cx.request_redraw();
    }

    /// Opens the parameter hint for the call whose `(` is at `open`, asking the app for the
    /// callee's overloads.
    fn open_hint(&mut self, open: usize, cx: &mut EventCx<'_, M>) {
        let Some(source) = &self.signature_source else {
            return;
        };
        let text = self.text.text();
        let caret = self.text.caret();
        let name = call_name(text, open);
        if name.is_empty() {
            return;
        }
        let argument = argument_index_at(text, open, caret);
        let signatures = source(&SignatureContext {
            text,
            caret,
            name: &name,
            argument,
        });
        if signatures.is_empty() {
            return;
        }
        let anchor = self.caret_rect_with(open, cx.font, cx.style);
        let mut hint = HintState {
            open,
            signatures,
            selected: 0,
            argument,
            counter: String::new(),
        };
        hint.update_counter();
        let (size, _) = completion::hint_size(&hint.signatures, cx.font, cx.style, &hint.counter);
        self.hint = Some(hint);
        cx.open_hint(anchor, size);
        cx.request_redraw();
    }

    fn close_hint(&mut self, cx: &mut EventCx<'_, M>) {
        if self.hint.take().is_some() {
            cx.close_hint();
        }
    }

    /// Keeps the hint's argument in step with the caret and closes it once the caret leaves
    /// the call or a `)` closes it.
    fn sync_hint(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(open) = self.hint.as_ref().map(|hint| hint.open) else {
            return;
        };
        let text = self.text.text();
        let caret = self.text.caret();
        if caret <= open || open >= text.chars().count() {
            self.close_hint(cx);
            return;
        }
        let at_open = text.chars().nth(open);
        if at_open != Some('(') {
            self.close_hint(cx);
            return;
        }
        if matching_close(text, open).is_some_and(|close| caret > close) {
            self.close_hint(cx);
            return;
        }
        let argument = argument_index_at(text, open, caret);
        if let Some(hint) = &mut self.hint
            && hint.argument != argument
        {
            hint.argument = argument;
            cx.request_redraw();
        }
    }

    /// Cycles the open hint through the overloads. A single-overload hint stays put.
    fn cycle_hint(&mut self, forward: bool, cx: &mut EventCx<'_, M>) {
        let Some(hint) = &mut self.hint else {
            return;
        };
        let count = hint.signatures.len();
        if count < 2 {
            return;
        }
        hint.selected = if forward {
            (hint.selected + 1) % count
        } else {
            (hint.selected + count - 1) % count
        };
        hint.update_counter();
        cx.request_redraw();
    }

    /// Scrolls the caret into view now, after a user action, and tells the app if the scroll
    /// position changed. The message is sent in the input handler, not in `paint`, so the
    /// app can redraw a gutter in `update` from the new position.
    fn reveal_now(&self, font: Option<&Font>, style: TextStyle, cx: &mut EventCx<'_, M>) -> bool {
        let before = self.scroll_position();
        let layout = self.sync_scrolls(font, style);
        self.ensure_caret_visible(&layout, font, style);
        self.caret_dirty.set(false);
        if self.scroll_position() != before {
            self.notify_scroll(cx);
            true
        } else {
            false
        }
    }

    fn layout_for(&self, width: i32, font: Option<&Font>, style: TextStyle) -> Layout {
        let line_height = self.line_pitch.map_or_else(
            || measure(font, "", style).height.max(1),
            |pitch| pitch.max(1),
        );
        let chips = self.chips.borrow();
        Layout::with_tab_stops_and_chips(
            self.text.text(),
            width,
            self.word_wrap,
            font,
            style,
            self.tab_stops,
            &chips,
            line_height,
        )
    }

    /// Recomputes the frame from the widget's laid-out size. Input handlers run before the
    /// next paint but after layout, so they must not keep using the constructor's 185×89
    /// default (that made Ctrl+End scroll by a 6-line page instead of the real one).
    fn refresh_frame(&self) {
        let frame = Frame::styled(
            self.base.size(),
            self.content_style.get(),
            self.scroll_bars,
            self.word_wrap,
            self.mark_margin_width.get(),
            self.gutter_width.get(),
        );
        if self.frame.get() != frame {
            self.frame.set(frame);
        }
    }

    /// Recomputes the bars' ranges from the current text and frame, keeping their positions.
    fn sync_scrolls(&self, font: Option<&Font>, style: TextStyle) -> Layout {
        self.refresh_frame();
        let frame = self.frame.get();
        let width = if self.word_wrap {
            frame.text.width.max(1)
        } else {
            i32::MAX
        };
        let layout = self.layout_for(width, font, style);
        self.line_height.set(layout.line_height);
        let page = (frame.text.height / layout.line_height).max(1);
        let mut v = self.vscroll.get();
        v.enabled = self.base.enabled;
        v.set_range(layout.lines.len() as i32, page);
        v.set_pos(v.pos());
        self.vscroll.set(v);
        let mut h = self.hscroll.get();
        h.enabled = self.base.enabled;
        if self.word_wrap {
            h.set_range(0, 0);
            h.set_pos(0);
        } else {
            h.set_range(layout.max_width + 1, frame.text.width.max(1));
            h.set_pos(h.pos());
        }
        self.hscroll.set(h);
        layout
    }

    /// Scrolls so the caret (and the IME composition text after it) is visible.
    fn ensure_caret_visible(&self, layout: &Layout, font: Option<&Font>, style: TextStyle) {
        let frame = self.frame.get();
        let page = (frame.text.height / layout.line_height).max(1);
        let (line, x) = layout.position(self.text.caret());
        let mut v = self.vscroll.get();
        let max = (layout.lines.len() as i32 - page).max(0);
        let mut pos = v.pos().clamp(0, max);
        if (line as i32) < pos {
            pos = line as i32;
        } else if line as i32 >= pos + page {
            pos = line as i32 - page + 1;
        }
        v.set_range(layout.lines.len() as i32, page);
        v.set_pos(pos);
        self.vscroll.set(v);

        let mut h = self.hscroll.get();
        if self.word_wrap {
            h.set_range(0, 0);
            h.set_pos(0);
        } else {
            let width = frame.text.width.max(1);
            let extra = measure(font, &self.preedit, style).width;
            let max = (layout.max_width + 1 - width).max(0);
            let mut pos = h.pos().clamp(0, max);
            if x < pos {
                pos = x;
            } else if x + extra >= pos + width {
                pos = x + extra - width + 1;
            }
            h.set_range(layout.max_width + 1, width);
            h.set_pos(pos);
        }
        self.hscroll.set(h);
    }

    /// The character index under a widget-relative point.
    fn hit(&self, point: Point, font: Option<&Font>, style: TextStyle) -> usize {
        let frame = self.frame.get();
        let layout = self.layout_for(
            if self.word_wrap {
                frame.text.width.max(1)
            } else {
                i32::MAX
            },
            font,
            style,
        );
        let y = point.y - frame.text.y + self.vscroll.get().pos() * layout.line_height;
        let line = (y / layout.line_height).clamp(0, layout.lines.len() as i32 - 1) as usize;
        let x = point.x - frame.text.x + self.hscroll.get().pos();
        layout.index_at(line, x)
    }

    /// The chip under a widget-relative point and whether the point is over its drop-down
    /// arrow.
    fn chip_hit(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
    ) -> Option<(usize, bool)> {
        let frame = self.frame.get();
        if !frame.text.contains(point) {
            return None;
        }
        let chips = self.chips.borrow();
        if chips.is_empty() {
            return None;
        }
        let layout = self.layout_for(
            if self.word_wrap {
                frame.text.width.max(1)
            } else {
                i32::MAX
            },
            font,
            style,
        );
        let y = point.y - frame.text.y + self.vscroll.get().pos() * layout.line_height;
        let line_index = (y / layout.line_height).clamp(0, layout.lines.len() as i32 - 1);
        let line = &layout.lines[line_index as usize];
        let logical = line.logical;
        let (logical_start, _) = layout.logical[logical];
        let x_local = point.x - frame.text.x + self.hscroll.get().pos();
        for (index, chip) in chips.iter().enumerate() {
            let (marked_line, start, end) = chip.range;
            if marked_line != logical {
                continue;
            }
            let from = (logical_start + start).clamp(line.start, line.end);
            let to = (logical_start + end).clamp(line.start, line.end);
            if to <= from {
                continue;
            }
            let x0 = line.xs[from - line.start];
            let x1 = line.xs[to - line.start];
            if x_local >= x0 && x_local < x1 {
                let arrow = chip.arrow && x_local >= x1 - CHIP_ARROW_WIDTH;
                return Some((index, arrow));
            }
        }
        None
    }

    /// The link span (in character indices) under `point` when the link lookup accepts the
    /// byte offset there.
    fn link_span_at_point(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
    ) -> Option<(usize, usize)> {
        let find = self.link_at.as_ref()?;
        let frame = self.frame.get();
        if !frame.text.contains(point) {
            return None;
        }
        let layout = self.layout_for(
            if self.word_wrap {
                frame.text.width.max(1)
            } else {
                i32::MAX
            },
            font,
            style,
        );
        let y = point.y - frame.text.y + self.vscroll.get().pos() * layout.line_height;
        let line_index = (y / layout.line_height).clamp(0, layout.lines.len() as i32 - 1) as usize;
        let line = &layout.lines[line_index];
        if line.end <= line.start {
            return None;
        }
        let x = point.x - frame.text.x + self.hscroll.get().pos();
        if x < 0 || x >= line.width() {
            return None;
        }
        let mut local = 0;
        while local + 1 < line.xs.len().saturating_sub(1) && x >= line.xs[local + 1] {
            local += 1;
        }
        let char_index = line.start + local.min(line.end - line.start - 1);
        let text = self.text.text();
        let byte = byte_at(text, char_index);
        let (start_byte, end_byte) = find(byte)?;
        if start_byte >= end_byte || end_byte > text.len() {
            return None;
        }
        let start = text
            .get(..start_byte)
            .map_or(0, |prefix| prefix.chars().count());
        let end = text
            .get(..end_byte)
            .map_or(0, |prefix| prefix.chars().count());
        (end > start).then_some((start, end))
    }

    /// Recomputes the Ctrl+hover link underline from the stored pointer position and Ctrl
    /// state. Returns whether the underlined span changed.
    fn update_hovered_link(&mut self, font: Option<&Font>, style: TextStyle) -> bool {
        let link = if self.ctrl_down.get() {
            self.pointer_position
                .get()
                .and_then(|point| self.link_span_at_point(point, font, style))
        } else {
            None
        };
        if self.hovered_link.get() == link {
            return false;
        }
        self.hovered_link.set(link);
        true
    }

    /// The chip at a character index (for the keyboard context-menu key at the caret).
    fn chip_at_char(&self, index: usize) -> Option<usize> {
        if self.chips.borrow().is_empty() {
            return None;
        }
        let mut line = 0usize;
        let mut col = 0usize;
        for (at, ch) in self.text.text().chars().enumerate() {
            if at >= index {
                break;
            }
            if ch == '\n' {
                line += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        self.chips.borrow().iter().position(|chip| {
            let (chip_line, start, end) = chip.range;
            chip_line == line && start <= col && col < end
        })
    }

    fn select_template_field(&mut self, index: usize, cx: &mut EventCx<'_, M>) {
        let Some(template) = &self.template else {
            return;
        };
        let Some(field) = template.fields.get(index).copied() else {
            return;
        };
        self.text.select(field.start, field.end);
        self.sticky = None;
        self.caret_dirty.set(true);
        self.reveal_now(cx.font, cx.style, cx);
        if self.hint.is_some() {
            self.sync_hint(cx);
        }
        cx.request_redraw();
    }

    fn move_template_field(&mut self, forward: bool, cx: &mut EventCx<'_, M>) -> bool {
        let Some(template) = &mut self.template else {
            return false;
        };
        if forward {
            if template.active + 1 < template.fields.len() {
                template.active += 1;
                let active = template.active;
                self.select_template_field(active, cx);
                self.notify_caret(cx);
            } else {
                let end = template
                    .fields
                    .get(template.active)
                    .map_or(self.text.caret(), |field| field.end);
                self.template = None;
                self.text.set_caret(end, false);
                self.caret_dirty.set(true);
                cx.request_redraw();
            }
        } else {
            template.active = template.active.saturating_sub(1);
            let active = template.active;
            self.select_template_field(active, cx);
            self.notify_caret(cx);
        }
        true
    }

    /// Inserts a newline with the current line's indentation (and one extra level after a
    /// `{`, splitting a `{|}` pair with the closing brace on its own line).
    fn insert_auto_newline(&mut self, cx: &mut EventCx<'_, M>) {
        if self.read_only {
            return;
        }
        let chars: Vec<char> = self.text.text().chars().collect();
        let caret = self.text.caret().min(chars.len());
        let mut line_start = caret;
        while line_start > 0 && chars[line_start - 1] != '\n' {
            line_start -= 1;
        }
        let mut indent_len = 0;
        while line_start + indent_len < caret
            && matches!(chars[line_start + indent_len], ' ' | '\t')
        {
            indent_len += 1;
        }
        let indent: String = chars[line_start..line_start + indent_len].iter().collect();
        let before: String = chars[line_start..caret].iter().collect();
        let after = chars.get(caret).copied();
        let unit = self.indent_unit.clone();
        let (inserted, caret_new) = if self.auto_indent && before.trim_end().ends_with('{') {
            if after == Some('}') {
                let text = format!("\n{indent}{unit}\n{indent}");
                let offset = 1 + indent.chars().count() + unit.chars().count();
                (text, caret + offset)
            } else {
                let text = format!("\n{indent}{unit}");
                let offset = text.chars().count();
                (text, caret + offset)
            }
        } else if self.auto_indent {
            let text = format!("\n{indent}");
            let offset = text.chars().count();
            (text, caret + offset)
        } else {
            ("\n".to_owned(), caret + 1)
        };
        if self.text.insert(&inserted, self.max_length, false) {
            self.text.set_caret(caret_new.min(self.text.len()), false);
            self.sticky = None;
            self.changed(cx);
            self.reveal_now(cx.font, cx.style, cx);
            self.notify_caret(cx);
            cx.request_redraw();
        }
    }

    /// Maps a character position through a set of edits sorted by start offset.
    fn map_position(pos: usize, edits: &[(usize, usize, usize)]) -> usize {
        let mut shift = 0isize;
        for &(start, end, inserted) in edits {
            if pos < start {
                break;
            }
            if pos >= end {
                shift += inserted as isize - (end - start) as isize;
            } else {
                return (start as isize + shift + inserted as isize).max(0) as usize;
            }
        }
        (pos as isize + shift).max(0) as usize
    }

    /// Indents or outdents the lines touched by the selection (or the current line). Each
    /// edit is `(line_start, line_end, inserted_len)` in the old text.
    fn block_indent(&mut self, outdent: bool, cx: &mut EventCx<'_, M>) -> bool {
        if self.read_only {
            return false;
        }
        let chars: Vec<char> = self.text.text().chars().collect();
        let (sel_start, sel_end) = self.text.selection();
        let sel_start = sel_start.min(chars.len());
        let sel_end = sel_end.min(chars.len());
        let mut first_line = sel_start;
        while first_line > 0 && chars[first_line - 1] != '\n' {
            first_line -= 1;
        }
        let mut last_line = sel_end;
        if sel_end > sel_start && last_line > 0 && chars.get(last_line - 1) == Some(&'\n') {
            last_line -= 1;
        }
        let mut line_starts = vec![first_line];
        for (index, ch) in chars.iter().enumerate().take(last_line).skip(first_line) {
            if *ch == '\n' {
                line_starts.push(index + 1);
            }
        }
        let unit: Vec<char> = self.indent_unit.chars().collect();
        if unit.is_empty() {
            return false;
        }
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        for &start in &line_starts {
            let mut line_end = start;
            while line_end < chars.len() && chars[line_end] != '\n' {
                line_end += 1;
            }
            if outdent {
                if start >= line_end {
                    continue;
                }
                if chars[start] == '\t' {
                    edits.push((start, start + 1, String::new()));
                } else {
                    let mut remove = 0;
                    while remove < unit.len()
                        && start + remove < line_end
                        && chars[start + remove] == ' '
                    {
                        remove += 1;
                    }
                    if remove > 0 {
                        edits.push((start, start + remove, String::new()));
                    } else if chars[start] == '\t' {
                        edits.push((start, start + 1, String::new()));
                    }
                }
            } else if start < line_end || line_starts.len() > 1 || sel_start == sel_end {
                edits.push((start, start, self.indent_unit.clone()));
            }
        }
        if edits.is_empty() {
            return false;
        }
        // Build the new region covering the edited lines.
        let region_start = first_line;
        let mut region_end = last_line;
        if let Some(last) = edits.last() {
            region_end = region_end.max(last.1);
        }
        region_end = region_end.min(chars.len());
        let mut new_region = String::new();
        let mut cursor = region_start;
        let char_edits: Vec<(usize, usize, usize)> = edits
            .iter()
            .map(|(start, end, text)| (*start, *end, text.chars().count()))
            .collect();
        for (start, end, text) in &edits {
            if *start > cursor {
                new_region.extend(&chars[cursor..*start]);
            }
            new_region.push_str(text);
            cursor = *end;
        }
        if cursor < region_end {
            new_region.extend(&chars[cursor..region_end]);
        }
        let mapped_start = Self::map_position(sel_start, &char_edits);
        let mapped_end = Self::map_position(sel_end, &char_edits);
        if !self
            .text
            .replace_char_range(region_start, region_end, &new_region)
        {
            return false;
        }
        let length = self.text.len();
        let mapped_start = mapped_start.min(length);
        let mapped_end = mapped_end.max(mapped_start).min(length);
        if mapped_start == mapped_end {
            // Shift+Tab on a caret keeps the caret at the same column where possible.
            self.text.set_caret(mapped_start, false);
        } else {
            self.text.select(mapped_start, mapped_end);
        }
        self.sticky = None;
        self.changed(cx);
        self.reveal_now(cx.font, cx.style, cx);
        self.notify_caret(cx);
        cx.request_redraw();
        true
    }

    /// Toggles the line-comment prefix on the lines touched by the selection (Ctrl+/).
    fn toggle_line_comment(&mut self, cx: &mut EventCx<'_, M>) -> bool {
        let Some(prefix) = self.line_comment.clone() else {
            return false;
        };
        if self.read_only || prefix.is_empty() {
            return false;
        }
        let chars: Vec<char> = self.text.text().chars().collect();
        let (sel_start, sel_end) = self.text.selection();
        let sel_start = sel_start.min(chars.len());
        let sel_end = sel_end.min(chars.len());
        let mut first_line = sel_start;
        while first_line > 0 && chars[first_line - 1] != '\n' {
            first_line -= 1;
        }
        let mut last_line = sel_end;
        if sel_end > sel_start && last_line > 0 && chars.get(last_line - 1) == Some(&'\n') {
            last_line -= 1;
        }
        let mut line_starts = vec![first_line];
        for (index, ch) in chars.iter().enumerate().take(last_line).skip(first_line) {
            if *ch == '\n' {
                line_starts.push(index + 1);
            }
        }
        let prefix_chars: Vec<char> = prefix.chars().collect();
        // If every non-empty line already has the prefix after its indentation, remove it.
        let commented = line_starts.iter().all(|&start| {
            let mut index = start;
            while index < chars.len() && matches!(chars[index], ' ' | '\t') {
                index += 1;
            }
            let mut line_end = index;
            while line_end < chars.len() && chars[line_end] != '\n' {
                line_end += 1;
            }
            if line_end == index {
                return true;
            }
            index + prefix_chars.len() <= chars.len()
                && chars[index..index + prefix_chars.len()] == prefix_chars[..]
        });
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        for &start in &line_starts {
            let mut index = start;
            while index < chars.len() && matches!(chars[index], ' ' | '\t') {
                index += 1;
            }
            let mut line_end = index;
            while line_end < chars.len() && chars[line_end] != '\n' {
                line_end += 1;
            }
            if line_end == index && line_starts.len() > 1 {
                continue;
            }
            if commented {
                if index + prefix_chars.len() <= chars.len()
                    && chars[index..index + prefix_chars.len()] == prefix_chars[..]
                {
                    // Also eat one space the prefix introduced (for "// " prefixes).
                    let mut end = index + prefix_chars.len();
                    if prefix.ends_with(' ') && chars.get(end) == Some(&' ') {
                        end += 1;
                    }
                    edits.push((index, end, String::new()));
                }
            } else {
                edits.push((index, index, prefix.clone()));
            }
        }
        if edits.is_empty() {
            return false;
        }
        let region_start = first_line;
        let mut region_end = last_line;
        if let Some(last) = edits.last() {
            region_end = region_end.max(last.1);
        }
        region_end = region_end.min(chars.len());
        let char_edits: Vec<(usize, usize, usize)> = edits
            .iter()
            .map(|(start, end, text)| (*start, *end, text.chars().count()))
            .collect();
        let mapped_start = Self::map_position(sel_start, &char_edits);
        let mapped_end = Self::map_position(sel_end, &char_edits);
        let mut new_region = String::new();
        let mut cursor = region_start;
        for (start, end, text) in &edits {
            if *start > cursor {
                new_region.extend(&chars[cursor..*start]);
            }
            new_region.push_str(text);
            cursor = *end;
        }
        if cursor < region_end {
            new_region.extend(&chars[cursor..region_end]);
        }
        if !self
            .text
            .replace_char_range(region_start, region_end, &new_region)
        {
            return false;
        }
        let length = self.text.len();
        let mapped_start = mapped_start.min(length);
        let mapped_end = mapped_end.max(mapped_start).min(length);
        if mapped_start == mapped_end {
            self.text.set_caret(mapped_start, false);
        } else {
            self.text.select(mapped_start, mapped_end);
        }
        self.sticky = None;
        self.changed(cx);
        self.reveal_now(cx.font, cx.style, cx);
        self.notify_caret(cx);
        cx.request_redraw();
        true
    }

    fn copy(&self, cx: &mut EventCx<'_, M>) {
        if self.text.has_selection() {
            cx.copy(self.text.selected_text());
        }
    }

    fn cut(&mut self, cx: &mut EventCx<'_, M>) {
        if self.read_only || !self.text.has_selection() {
            return;
        }
        cx.copy(self.text.selected_text());
        if self.text.delete(Motion::Left) {
            self.sticky = None;
            self.changed(cx);
            self.reveal_now(cx.font, cx.style, cx);
        }
    }

    fn insert_user(&mut self, text: &str, typing: bool, cx: &mut EventCx<'_, M>) -> bool {
        if self.read_only {
            return false;
        }
        if self.text.insert(text, self.max_length, typing) {
            self.sticky = None;
            self.changed(cx);
            self.reveal_now(cx.font, cx.style, cx);
            true
        } else {
            false
        }
    }

    /// Moves the caret `delta` display lines, keeping the x it had when the run started.
    fn move_lines(&mut self, layout: &Layout, delta: i32, extend: bool) {
        let (line, x) = layout.position(self.text.caret());
        let target = (line as i32 + delta).clamp(0, layout.lines.len() as i32 - 1);
        let x = *self.sticky.get_or_insert(x);
        let index = layout.index_at(target as usize, x);
        self.text.set_caret(index, extend);
        self.caret_dirty.set(true);
    }

    fn edit_key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        let m = event.modifiers;
        let extend = m.shift;
        let mac_line = crate::is_macos() && m.logo;
        let before = (self.text.caret(), self.text.selection());
        // Code insight gets its own keys first while its popup is open.
        if event.key == Key::Escape {
            if self.completion.is_some() {
                self.close_completion(cx);
                return true;
            }
            if self.hint.is_some() {
                self.close_hint(cx);
                return true;
            }
            if self.template.is_some() {
                self.template = None;
                cx.request_redraw();
                return true;
            }
        }
        let plain = !m.ctrl && !m.alt && !m.logo;
        if self.completion.is_some() {
            match event.key {
                Key::Enter if !m.shift && !self.completion_enter => {
                    self.close_completion(cx);
                }
                Key::Enter | Key::Tab if !m.shift => {
                    self.commit_completion(cx);
                    return true;
                }
                Key::Up if plain => {
                    self.move_completion(-1, cx);
                    return true;
                }
                Key::Down if plain => {
                    self.move_completion(1, cx);
                    return true;
                }
                Key::PageUp if plain => {
                    let rows = self
                        .completion
                        .as_ref()
                        .map_or(1, |state| state.rows as i32);
                    self.move_completion(-rows, cx);
                    return true;
                }
                Key::PageDown if plain => {
                    let rows = self
                        .completion
                        .as_ref()
                        .map_or(1, |state| state.rows as i32);
                    self.move_completion(rows, cx);
                    return true;
                }
                Key::Home if plain => {
                    self.edge_completion(false, cx);
                    return true;
                }
                Key::End if plain => {
                    self.edge_completion(true, cx);
                    return true;
                }
                _ => {}
            }
        } else if self.hint.is_some() && plain && matches!(event.key, Key::Up | Key::Down) {
            self.cycle_hint(event.key == Key::Down, cx);
            return true;
        }
        if self.template.is_some() && event.key == Key::Tab && plain {
            return self.move_template_field(!m.shift, cx);
        }
        if m.command()
            && !m.alt
            && event.key == Key::Char('/')
            && self.line_comment.is_some()
            && !self.read_only
            && self.toggle_line_comment(cx)
        {
            return true;
        }
        if m.ctrl && event.key == Key::Char(' ') {
            self.open_completion(CompletionTrigger::Explicit, cx);
            return true;
        }
        if m.command() && event.key == Key::Char('j') && self.completion_source.is_some() {
            self.open_completion(CompletionTrigger::Template, cx);
            return true;
        }
        if let Some(handler) = &self.key_hook
            && let Some(message) = handler(event)
        {
            cx.emit(message);
            return true;
        }
        let completion_was_open = self.completion.is_some();
        let layout = self.sync_scrolls(cx.font, cx.style);
        let page = (self.frame.get().text.height / layout.line_height).max(1);
        match event.key {
            // macOS: Command+arrows go to the line or document ends, as in Edit.
            Key::Left if mac_line => {
                let (line, _) = layout.position(self.text.caret());
                self.text.set_caret(layout.lines[line].start, extend);
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::Right if mac_line => {
                let (line, _) = layout.position(self.text.caret());
                self.text.set_caret(layout.lines[line].end, extend);
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::Up if mac_line => {
                self.text.set_caret(0, extend);
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::Down if mac_line => {
                self.text.set_caret(self.text.len(), extend);
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::Left => {
                self.text.motion(
                    if m.word() {
                        Motion::WordLeft
                    } else {
                        Motion::Left
                    },
                    extend,
                );
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::Right => {
                self.text.motion(
                    if m.word() {
                        Motion::WordRight
                    } else {
                        Motion::Right
                    },
                    extend,
                );
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::Up => self.move_lines(&layout, -1, extend),
            Key::Down => self.move_lines(&layout, 1, extend),
            Key::PageUp => self.move_lines(&layout, -page, extend),
            Key::PageDown => self.move_lines(&layout, page, extend),
            Key::Home if m.command() => {
                self.text.set_caret(0, extend);
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::End if m.command() => {
                self.text.set_caret(self.text.len(), extend);
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::Home => {
                let (line, _) = layout.position(self.text.caret());
                self.text.set_caret(layout.lines[line].start, extend);
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::End => {
                let (line, _) = layout.position(self.text.caret());
                self.text.set_caret(layout.lines[line].end, extend);
                self.sticky = None;
                self.caret_dirty.set(true);
            }
            Key::Backspace if !self.read_only => {
                let target = if m.word() {
                    Motion::WordLeft
                } else {
                    Motion::Left
                };
                if self.text.delete(target) {
                    self.sticky = None;
                    self.changed(cx);
                }
            }
            Key::Delete if m.shift => self.cut(cx),
            Key::Delete if !self.read_only => {
                let target = if m.word() {
                    Motion::WordRight
                } else {
                    Motion::Right
                };
                if self.text.delete(target) {
                    self.sticky = None;
                    self.changed(cx);
                }
            }
            Key::Insert if m.command() => self.copy(cx),
            Key::Insert if m.shift && !self.read_only => cx.request_paste(),
            Key::Char('a') if m.command() => {
                self.text.select_all();
                self.sticky = None;
                cx.request_redraw();
            }
            Key::Char('c') if m.command() => self.copy(cx),
            Key::Char('x') if m.command() => self.cut(cx),
            Key::Char('v') if m.command() && !self.read_only => cx.request_paste(),
            Key::Char('z') if m.command() && !self.read_only => {
                if self.text.undo() {
                    self.sticky = None;
                    self.changed(cx);
                }
            }
            Key::Enter if self.want_return && !self.read_only => {
                self.template = None;
                if self.auto_indent {
                    self.insert_auto_newline(cx);
                } else {
                    self.insert_user("\n", false, cx);
                }
            }
            Key::Tab if self.want_tab && !m.ctrl && !m.alt && !m.logo && !self.read_only => {
                if m.shift || self.text.has_selection() {
                    if !self.block_indent(m.shift, cx) && m.shift {
                        return true;
                    }
                } else {
                    let unit = self.indent_unit.clone();
                    self.insert_user(&unit, false, cx);
                }
            }
            Key::Backspace | Key::Delete | Key::Insert | Key::Enter | Key::Tab => {}
            _ => return false,
        }
        // Select All changes the selection but should not jump the view to its end. Navigation
        // keys reveal the caret even when it did not move: Ctrl+Home at the first line must
        // still scroll a manually scrolled view back to the top.
        let select_all = matches!(event.key, Key::Char('a')) && m.command();
        let navigation = matches!(
            event.key,
            Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
                | Key::Backspace
                | Key::Delete
                | Key::Enter
                | Key::Tab
        );
        if !select_all && (navigation || (self.text.caret(), self.text.selection()) != before) {
            self.reveal_now(cx.font, cx.style, cx);
        }
        // A Backspace/Delete keeps the list filtering on the shortened or retyped prefix;
        // any other editing key takes the caret off it and closes the list.
        if completion_was_open {
            match event.key {
                Key::Backspace | Key::Delete if !self.read_only => self.update_completion(cx),
                _ => self.close_completion(cx),
            }
        }
        if self.hint.is_some() {
            self.sync_hint(cx);
        }
        if self.text.caret() != before.0 {
            self.notify_caret(cx);
        }
        cx.request_redraw();
        true
    }

    /// Paints the app's mark margin: the face color, a separator on its right edge and each
    /// logical line's mark pictures centered in the margin. A later mark draws over an earlier
    /// one, so an execution arrow can sit on a breakpoint dot.
    fn paint_mark_margin(&self, cx: &mut PaintCx<'_>, layout: &Layout, marks: Rect) {
        let origin = cx.rect.origin();
        let scheme = cx.scheme;
        cx.list()
            .fill_rect(marks.translate(origin), scheme.button_face);
        cx.list().fill_rect(
            Rect::new(
                origin.x + marks.right() - 1,
                origin.y + marks.y,
                1,
                marks.height,
            ),
            scheme.button_shadow,
        );
        let pos = self.vscroll.get().pos().max(0) as usize;
        let visible = (marks.height / layout.line_height).max(1) as usize;
        cx.list().push_clip(marks.translate(origin));
        for index in pos..(pos + visible).min(layout.lines.len()) {
            let line = &layout.lines[index];
            // A mark belongs to a logical line; the first display row keeps a wrapped line
            // from repeating its breakpoint dot.
            if index > 0 && layout.lines[index - 1].logical == line.logical {
                continue;
            }
            let y = origin.y + marks.y + (index - pos) as i32 * layout.line_height;
            for mark in self.line_marks(line.logical) {
                let Some(image) = self
                    .mark_images
                    .get(mark.get() as usize)
                    .and_then(Option::as_ref)
                else {
                    continue;
                };
                let size = image.size();
                let width = size.width.min((marks.width - 2).max(1));
                let height = size.height.min((layout.line_height - 1).max(1));
                let x = origin.x + marks.x + (marks.width - width) / 2;
                let y = y + ((layout.line_height - height) / 2).max(0);
                cx.image(
                    Rect::from_origin_size(Point::new(x, y), Size::new(width, height)),
                    image,
                );
            }
        }
        cx.list().pop_clip();
    }

    /// Paints the line-number gutter: a separator on its right edge and one right-aligned
    /// logical line number for each visible display line, following the vertical scroll.
    fn paint_gutter(&self, cx: &mut PaintCx<'_>, layout: &Layout, gutter: Rect) {
        let origin = cx.rect.origin();
        let scheme = cx.scheme;
        cx.list().fill_rect(gutter.translate(origin), scheme.window);
        cx.list().fill_rect(
            Rect::new(
                origin.x + gutter.right() - 1,
                origin.y + gutter.y,
                1,
                gutter.height,
            ),
            scheme.button_shadow,
        );
        let pos = self.vscroll.get().pos().max(0) as usize;
        let visible = (gutter.height / layout.line_height).max(1) as usize;
        for index in pos..(pos + visible).min(layout.lines.len()) {
            let number = (index + 1).to_string();
            let width = cx.measure(&number, cx.ui_style()).width;
            let point = Point::new(
                origin.x + gutter.right() - 5 - width,
                origin.y + gutter.y + (index - pos) as i32 * layout.line_height + 1,
            );
            cx.text(point, &number, scheme.gray_text, cx.ui_style(), None);
        }
    }

    /// Paints the text, its selection and the composition text, then the bars and caret.
    fn paint_text(&self, cx: &mut PaintCx<'_>, layout: &Layout) {
        self.paint_font.replace(cx.text.font.cloned());
        self.paint_style.set(cx.ui_style());
        let frame = self.frame.get();
        let origin = cx.rect.origin();
        let style = cx.ui_style();
        let pos = self.vscroll.get().pos();
        let scroll_x = self.hscroll.get().pos();
        let line_height = layout.line_height;
        let color = text_color(cx, self.read_only, self.base.enabled);
        let (highlight, highlight_text) = (cx.scheme.highlight, cx.scheme.highlight_text);
        let caret_color = cx.scheme.window_text;

        let page = (frame.text.height / line_height).max(1);
        let first = pos.max(0) as usize;
        let last = (pos + page).max(0) as usize;
        let (sel_start, sel_end) = self.text.selection();
        let show_selection = self.focused && sel_start != sel_end && self.preedit.is_empty();
        let (caret_line, caret_x) = layout.position(self.text.caret());
        let preedit_width = if self.preedit.is_empty() {
            0
        } else {
            cx.measure(&self.preedit, style).width
        };
        let text_width = frame.text.width.max(1);
        let decorations = self.decorations.borrow();
        let chips = self.chips.borrow();

        cx.list().push_clip(frame.text.translate(origin));
        for (index, line) in layout.lines.iter().enumerate().take(last).skip(first) {
            let y = frame.text.y + (index as i32 - pos) * line_height;
            let origin_line = Point::new(origin.x + frame.text.x - scroll_x, origin.y + y);
            // An app line highlight (a debugger's breakpoint or execution row) covers the
            // whole text area first and replaces the text color, spans included.
            let line_highlight = self.line_highlight(line.logical);
            let color = if let Some((background, text)) = line_highlight {
                cx.list().fill_rect(
                    Rect::new(
                        origin.x + frame.text.x,
                        origin.y + y,
                        text_width,
                        line_height,
                    ),
                    background,
                );
                text
            } else {
                color
            };
            let spans = self.highlight_spans(layout, line.logical);
            let spans = if line_highlight.is_some() {
                None
            } else {
                spans.as_deref()
            };
            if !self.preedit.is_empty() && index == caret_line {
                let local = self.text.caret().min(line.end).saturating_sub(line.start);
                draw_range(
                    cx,
                    layout,
                    line,
                    line.start,
                    line.start + local,
                    origin_line,
                    0,
                    color,
                    style,
                    spans,
                );
                let preedit_origin = origin_line + Point::new(caret_x, 0);
                cx.text(preedit_origin, &self.preedit, color, style, None);
                cx.list().hline(
                    preedit_origin.x,
                    preedit_origin.y + line_height - 1,
                    preedit_width,
                    color,
                );
                draw_range(
                    cx,
                    layout,
                    line,
                    line.start + local,
                    line.end,
                    origin_line,
                    preedit_width,
                    color,
                    style,
                    spans,
                );
            } else {
                draw_range(
                    cx,
                    layout,
                    line,
                    line.start,
                    line.end,
                    origin_line,
                    0,
                    color,
                    style,
                    spans,
                );
            }

            if show_selection && sel_start <= line.end && sel_end >= line.start {
                let from = sel_start.max(line.start);
                let to = sel_end.min(line.end);
                let full_from = sel_start <= line.start && sel_end > line.end;
                let full_to = sel_end > line.end && line.end < layout.chars.len();
                let x0 = if full_from {
                    0
                } else if from < line.end {
                    line.xs[from.saturating_sub(line.start)]
                } else {
                    line.width()
                };
                let x1 = if full_to {
                    text_width
                } else if to > from {
                    line.xs[to.saturating_sub(line.start)]
                } else {
                    x0
                };
                if x1 > x0 {
                    let band = Rect::new(origin_line.x + x0, origin_line.y, x1 - x0, line_height);
                    cx.list().fill_rect(band, highlight);
                    if from < to {
                        draw_range(
                            cx,
                            layout,
                            line,
                            from,
                            to,
                            origin_line,
                            0,
                            highlight_text,
                            style,
                            None,
                        );
                    }
                }
            }
            draw_chips(
                cx,
                layout,
                line,
                origin_line,
                &chips,
                self.hovered_chip.get(),
                style,
            );
            if let Some(template) = &self.template
                && let Some(field) = template.fields.get(template.active)
            {
                let from = field.start.max(line.start).min(line.end);
                let to = field.end.max(from).min(line.end);
                if from <= to && field.start <= line.end && field.end >= line.start {
                    let x0 = if from == line.end {
                        line.width()
                    } else {
                        line.xs[from - line.start]
                    };
                    let x1 = if to == line.end {
                        line.width()
                    } else {
                        line.xs[to - line.start]
                    };
                    let y = origin_line.y + line_height - 2;
                    let accent = cx.scheme.highlight;
                    if x1 > x0 {
                        cx.list().hline(origin_line.x + x0, y, x1 - x0, accent);
                    } else {
                        cx.list()
                            .fill_rect(Rect::new(origin_line.x + x0, y, 5, 2), accent);
                    }
                }
            }
            draw_decorations(cx, layout, line, origin_line, &decorations);
            if let Some((start, end)) = self.hovered_link.get() {
                draw_link_underline(cx, layout, line, origin_line, start, end, cx.scheme.link);
            }
        }

        let caret = Rect::new(
            frame.text.x - scroll_x + caret_x + preedit_width,
            frame.text.y + (caret_line as i32 - pos) * line_height,
            1,
            line_height,
        );
        self.caret_rect.set(Some(caret));
        // A dragged payload's insertion point (Win32 RichEdit's drop caret).
        if let Some(index) = self.drop_caret {
            let (line, x) = layout.position(index);
            if line >= first && line < last {
                let drop_caret = Rect::new(
                    frame.text.x - scroll_x + x,
                    frame.text.y + (line as i32 - pos) * line_height,
                    1,
                    line_height,
                );
                if self.base.enabled {
                    cx.list()
                        .fill_rect(drop_caret.translate(origin), caret_color);
                }
            }
        }
        if self.focused && cx.caret_on && self.base.enabled {
            cx.list().fill_rect(caret.translate(origin), caret_color);
        }
        cx.list().pop_clip();
    }
}

/// The text color for a memo's state, from the theme's edit part when one is active.
fn text_color(cx: &PaintCx<'_>, read_only: bool, enabled: bool) -> crate::color::Color {
    let part = if !enabled {
        "Edit.Field.Disabled"
    } else if read_only {
        "Edit.Field.ReadOnly"
    } else {
        "Edit.Field.Normal"
    };
    if cx.theme().is_some() {
        cx.text_color_named(part, cx.scheme.window_text)
    } else if enabled {
        cx.scheme.window_text
    } else {
        cx.scheme.gray_text
    }
}

impl<M: 'static> WidgetImpl<M> for Memo<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Memo,
            name: String::new(),
            value: Some(self.text.text().to_owned()),
            checked: None,
            description: None,
        }
    }

    fn a11y_set_value(&mut self, value: &str, cx: &mut EventCx<'_, M>) -> bool {
        if self.read_only {
            return false;
        }
        if self.text.text() == value {
            return true;
        }
        self.set_text(value);
        self.changed(cx);
        true
    }

    fn edit_action_enabled(&self, action: EditAction, clipboard: bool) -> bool {
        match action {
            EditAction::Cut => !self.read_only && self.text.has_selection(),
            EditAction::Copy => self.text.has_selection(),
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
                    self.sticky = None;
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
                self.sticky = None;
                cx.request_redraw();
                true
            }
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        let insight = self.completion.is_some() || self.hint.is_some();
        Wants {
            keys_first: false,
            arrows: true,
            chars: true,
            all_keys: insight,
            enter: self.want_return && !self.read_only,
            tabs: (self.want_tab && !self.read_only) || self.completion.is_some(),
        }
    }

    fn caret(&self) -> Option<Rect> {
        self.caret_rect.get()
    }

    fn takes_tab(&self, shift: bool) -> bool {
        (self.want_tab && !self.read_only) || (!shift && self.completion.is_some())
    }

    fn context_menu_point(
        &self,
        _font: Option<&Font>,
        _style: TextStyle,
        _metrics: &crate::theme::ThemeMetrics,
    ) -> Option<Point> {
        let font = self
            .base
            .font
            .clone()
            .or_else(|| self.paint_font.borrow().clone());
        let style = self.base.text_style(self.paint_style.get());
        let caret = self.caret_rect_with(self.text.caret(), font.as_ref(), style);
        Some(Point::new(caret.x, caret.y + caret.height / 2))
    }

    fn context_menu(&mut self, at: Point, cx: &mut EventCx<'_, M>) -> bool {
        self.refresh_frame();
        let frame = self.frame.get();
        let (before_start, before_end) = self.text.selection();
        let inside = frame.text.contains(at);
        let click_index = inside.then(|| self.hit(at, cx.font, cx.style));
        if let Some(index) = click_index {
            let in_selection =
                before_start != before_end && index >= before_start && index <= before_end;
            if !in_selection {
                let caret = self.text.caret();
                self.text.set_caret(index, false);
                self.sticky = None;
                if self.hint.is_some() {
                    self.sync_hint(cx);
                }
                if self.text.caret() != caret {
                    self.notify_caret(cx);
                }
                cx.request_redraw();
            }
        }
        if !self.focused {
            cx.notify = Some(crate::widget::Notify::Focus);
        }
        let (start, end) = self.text.selection();
        let len = self.text.len();
        let char_index = click_index.unwrap_or_else(|| self.text.caret());
        let byte_index = byte_at(self.text.text(), char_index);
        let chip = self
            .chip_hit(at, cx.font, cx.style)
            .map(|(index, _)| index)
            .or_else(|| self.chip_at_char(char_index));
        let menu_info = MemoMenuInfo {
            char_index,
            byte_index,
            chip,
            has_selection: start != end,
            all_selected: len > 0 && start == 0 && end == len,
            empty: len == 0,
            read_only: self.read_only,
            clipboard_has_text: cx.clipboard_has_text,
            can_undo: self.text.can_undo(),
        };
        let extra = if let Some(source) = &self.context_items {
            source(menu_info, at)
        } else {
            Vec::new()
        };
        let mut menu = Menu::new();
        let has_extra = !extra.is_empty();
        for item in extra {
            menu = menu.item(item);
        }
        if self.context_menu_edit_commands {
            if has_extra {
                menu = menu.separator();
            }
            for item in text_context_menu_items(
                TextMenuState {
                    can_undo: menu_info.can_undo,
                    has_selection: menu_info.has_selection,
                    read_only: menu_info.read_only,
                    clipboard: menu_info.clipboard_has_text,
                    empty: menu_info.empty,
                    all_selected: menu_info.all_selected,
                },
                &cx.strings.edit_menu,
            ) {
                menu = menu.item(item);
            }
        }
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
                    self.sticky = None;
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
                    self.sticky = None;
                    self.changed(cx);
                    self.reveal_now(cx.font, cx.style, cx);
                }
            }
            TEXT_MENU_SELECT_ALL => {
                self.text.select_all();
                self.sticky = None;
                cx.request_redraw();
            }
            _ => {}
        }
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        let frame = self.frame.get();
        let over_bar = frame.vbar.is_some_and(|bar| bar.contains(point))
            || frame.hbar.is_some_and(|bar| bar.contains(point));
        let over_margin = frame.marks.is_some_and(|marks| marks.contains(point))
            || frame.gutter.is_some_and(|gutter| gutter.contains(point));
        if over_bar || over_margin {
            crate::widget::Cursor::Arrow
        } else if self.hovered_link.get().is_some() {
            crate::widget::Cursor::Hand
        } else if self.hovered_chip.get().is_some() && !self.read_only {
            let font = self.paint_font.borrow();
            if self
                .chip_hit(point, font.as_ref(), self.paint_style.get())
                .is_some_and(|(_, arrow)| arrow)
            {
                crate::widget::Cursor::Hand
            } else {
                crate::widget::Cursor::Text
            }
        } else {
            crate::widget::Cursor::Text
        }
    }

    fn tooltip_at(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &crate::theme::ThemeMetrics,
        command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Tooltip> {
        self.refresh_frame();
        let frame = self.frame.get();
        if frame.text.contains(point) {
            let painted_font = self.paint_font.borrow();
            let font = painted_font.as_ref().or(font);
            let painted_style = self.paint_style.get();
            if let Some((index, _)) = self.chip_hit(point, font, painted_style) {
                if let Some(source) = &self.chip_tooltip
                    && let Some(tooltip) = source(index)
                {
                    return Some(tooltip);
                }
                if let Some(chip) = self.chips.borrow().get(index)
                    && let Some(tooltip) = &chip.tooltip
                {
                    return Some(tooltip.clone());
                }
            }
        }
        if let Some(tooltip) = &self.base.tooltip {
            return (!tooltip.is_empty()).then(|| tooltip.clone());
        }
        self.hint_at_owned(point, font, style, metrics, command_bar)
            .filter(|hint| !hint.is_empty())
            .map(Tooltip::new)
    }

    fn tooltip_part_at(
        &self,
        point: Point,
        font: Option<&Font>,
        _style: TextStyle,
        _metrics: &crate::theme::ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Rect> {
        self.refresh_frame();
        let frame = self.frame.get();
        if !frame.text.contains(point) {
            return None;
        }
        let painted_font = self.paint_font.borrow();
        let font = painted_font.as_ref().or(font);
        let style = self.paint_style.get();
        let width = if self.word_wrap {
            frame.text.width.max(1)
        } else {
            i32::MAX
        };
        let layout = self.layout_for(width, font, style);
        let y = point.y - frame.text.y + self.vscroll.get().pos() * layout.line_height;
        let line_index = (y / layout.line_height).clamp(0, layout.lines.len() as i32 - 1) as usize;
        let line = &layout.lines[line_index];
        let top = frame.text.y - self.vscroll.get().pos() * layout.line_height
            + line_index as i32 * layout.line_height;
        let x_local = point.x - frame.text.x + self.hscroll.get().pos();
        let logical = line.logical;
        let (logical_start, _) = layout.logical[logical];
        {
            let chips = self.chips.borrow();
            for chip in chips.iter() {
                let (marked_line, start, end) = chip.range;
                if marked_line != logical {
                    continue;
                }
                let from = (logical_start + start).clamp(line.start, line.end);
                let to = (logical_start + end).clamp(line.start, line.end);
                if to <= from {
                    continue;
                }
                let x0 = line.xs[from - line.start];
                let x1 = line.xs[to - line.start];
                if x_local >= x0 && x_local < x1 {
                    return Some(Rect::new(
                        frame.text.x - self.hscroll.get().pos() + x0,
                        top,
                        (x1 - x0).max(1),
                        layout.line_height,
                    ));
                }
            }
        }
        let index = self.hit(point, font, style);
        let column = index.saturating_sub(layout.logical[line.logical].0);
        let decorations = self.decorations.borrow();
        if let Some(decoration) = decorations.iter().rev().find(|decoration| {
            let (marked, start, end) = decoration.range;
            marked == line.logical && column >= start && column < end
        }) {
            let (marked, start, end) = decoration.range;
            let (logical_start, _) = layout.logical[marked];
            let from = (logical_start + start).clamp(line.start, line.end);
            let to = (logical_start + end).clamp(line.start, line.end);
            if to > from {
                let x0 = line.xs[from - line.start];
                let x1 = line.xs[to - line.start];
                return Some(Rect::new(
                    frame.text.x - self.hscroll.get().pos() + x0,
                    top,
                    (x1 - x0).max(1),
                    layout.line_height,
                ));
            }
        }
        Some(Rect::new(
            frame.text.x,
            top,
            frame.text.width,
            layout.line_height,
        ))
    }

    fn hint_at_owned(
        &self,
        point: Point,
        font: Option<&Font>,
        _style: TextStyle,
        _metrics: &crate::theme::ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<String> {
        self.refresh_frame();
        let frame = self.frame.get();
        if frame.text.contains(point) {
            // Hit-test with the face and style of the last paint, so the row under the
            // pointer is the row the squiggles were drawn on (a memo's own font size can
            // differ from the app's UI style the tooltip passes in).
            let painted_font = self.paint_font.borrow();
            let font = painted_font.as_ref().or(font);
            let style = self.paint_style.get();
            let index = self.hit(point, font, style);
            let width = if self.word_wrap {
                frame.text.width.max(1)
            } else {
                i32::MAX
            };
            let layout = self.layout_for(width, font, style);
            let line = &layout.lines[layout.line_at(index).min(layout.lines.len() - 1)];
            let logical = line.logical;
            let column = index.saturating_sub(layout.logical[logical].0);
            if let Some(hint) = self
                .decorations
                .borrow()
                .iter()
                .rev()
                .find_map(|decoration| {
                    let (marked, start, end) = decoration.range;
                    (marked == logical && column >= start && column < end)
                        .then(|| decoration.hint.clone())
                        .flatten()
                })
            {
                return Some(hint);
            }
            if let Some(source) = &self.hover_hint {
                return source(self.text.text(), index);
            }
        }
        let hint = &self.base.hint;
        (!hint.is_empty()).then(|| hint.clone())
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let enabled = self.base.enabled;
        let part_name = if !enabled {
            "Edit.Field.Disabled"
        } else if self.read_only {
            "Edit.Field.ReadOnly"
        } else {
            "Edit.Field.Normal"
        };
        let themed = cx.nine_slice_named(part_name, rect);
        let style = if themed {
            ContentStyle {
                margins: cx.content_margins_named(part_name),
                inset_text: false,
                bar_border: cx.metrics().field_border,
            }
        } else {
            // Disabled and read-only boxes get the face color (`WM_CTLCOLORSTATIC`).
            let background = if enabled && (!self.read_only || self.window_background) {
                cx.scheme.window
            } else {
                cx.scheme.button_face
            };
            cx.list().fill_rect(rect, background);
            cx.edge(rect, Edge::Sunken);
            ContentStyle::classic()
        };
        let before = self.frame.get();
        self.content_style.set(style);
        self.refresh_frame();
        // The gutter width follows the document's line count and the memo's face, so it is
        // computed here, once per paint, rather than per frame.
        let gutter_width = if self.line_numbers {
            let digits = self
                .text
                .text()
                .split('\n')
                .count()
                .to_string()
                .len()
                .max(2);
            let sample = "0".repeat(digits);
            let width = cx.measure(&sample, cx.ui_style()).width + 12;
            width.clamp(GUTTER_MIN, GUTTER_MAX)
        } else {
            0
        };
        self.gutter_width.set(gutter_width);
        let mark_width = self.mark_margin.max(0);
        self.mark_margin_width.set(mark_width);
        if self.frame.get().rect.size() != rect.size()
            || self.frame.get().gutter.is_some() != (gutter_width > 0)
            || self.frame.get().marks.is_some() != (mark_width > 0)
        {
            self.frame.set(Frame::styled(
                rect.size(),
                style,
                self.scroll_bars,
                self.word_wrap,
                mark_width,
                gutter_width,
            ));
        }
        if self.frame.get() != before {
            self.caret_dirty.set(true);
        }
        let layout = self.sync_scrolls(cx.text.font, cx.ui_style());
        // Settle the scroll position before anything is painted from it, so the mark
        // margin, gutter and text all agree in this frame.
        if self.caret_dirty.get() {
            self.ensure_caret_visible(&layout, cx.text.font, cx.ui_style());
            self.caret_dirty.set(false);
        }
        let frame = self.frame.get();
        if let Some(marks) = frame.marks {
            self.paint_mark_margin(cx, &layout, marks);
        }
        if let Some(gutter) = frame.gutter {
            self.paint_gutter(cx, &layout, gutter);
        }
        self.paint_text(cx, &layout);

        let origin = rect.origin();
        if let Some(bar) = frame.vbar
            && !bar.is_empty()
        {
            self.vscroll.get().paint(cx, bar.translate(origin));
        }
        if let Some(bar) = frame.hbar
            && !bar.is_empty()
        {
            self.hscroll.get().paint(cx, bar.translate(origin));
        }
        if let (Some(v), Some(h)) = (frame.vbar, frame.hbar) {
            // Win32 fills the size box between the two bars with COLOR_3DFACE, and draws the
            // window's size grip in it when the memo owns the window's bottom-right corner.
            let corner = Rect::new(v.x, h.y, v.width, h.height).translate(origin);
            let face = cx.scheme.button_face;
            cx.list().fill_rect(corner, face);
            crate::frame::paint_scroll_corner_grip(cx, corner);
        }
    }

    fn paint_popup(&self, cx: &mut PaintCx<'_>) {
        if let Some(state) = &self.completion {
            if let Some((font, size)) = &self.completion_font {
                cx.with_widget_font(Some(font), Some(*size), |cx| {
                    completion::paint_completion(state, cx);
                });
            } else {
                completion::paint_completion(state, cx);
            }
        }
    }

    fn paint_hint(&self, cx: &mut PaintCx<'_>) {
        if let Some(hint) = &self.hint {
            completion::paint_hint(
                cx,
                &hint.signatures,
                hint.selected,
                hint.argument,
                &hint.counter,
            );
        }
    }

    fn popup_pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let Some(state) = &mut self.completion else {
            return;
        };
        let bar = state.scroll_bar();
        if let Some(bar) = bar
            && (state.scroll.is_pressed()
                || (event.kind == PointerKind::Down && bar.contains(event.position)))
        {
            if state.scroll.pointer(bar, event, cx) {
                cx.redraw_popup();
            }
            return;
        }
        match event.kind {
            PointerKind::Down => {
                if let Some((item, _)) = state.hit(event.position, bar) {
                    let changed = state.selected != Some(item);
                    state.selected = Some(item);
                    state.sync_scroll();
                    if changed {
                        cx.redraw_popup();
                    }
                }
            }
            PointerKind::Up => {
                let hit = state.hit(event.position, bar).map(|(item, _)| item);
                if let Some(item) = hit {
                    if let Some(state) = &mut self.completion {
                        state.selected = Some(item);
                    }
                    self.commit_completion(cx);
                }
            }
            _ => {}
        }
    }

    fn popup_closed(&mut self, cx: &mut EventCx<'_, M>) {
        if self.completion.take().is_some() {
            cx.request_redraw();
        }
    }

    fn hint_closed(&mut self, cx: &mut EventCx<'_, M>) {
        if self.hint.take().is_some() {
            cx.request_redraw();
        }
    }

    fn drag_source(&self, _point: Point) -> Option<crate::DragData> {
        if !self.drag_and_drop || !self.text.has_selection() {
            return None;
        }
        let range = self.text.selection();
        let text = self.text.selected_text();
        Some(crate::DragData::text(text.clone()).custom(crate::TextDrag { text, range }))
    }

    fn can_drop(&self, data: &crate::DragData, _point: Point) -> bool {
        self.drag_and_drop && !self.read_only && !data.text.as_deref().unwrap_or("").is_empty()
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
        let index = self
            .drop_caret
            .take()
            .unwrap_or_else(|| self.hit(point, cx.font, cx.style));
        // A drag inside the memo moves the selection: the source text is still selected here.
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
            self.text.set_caret(start, false);
            self.text.select(start, end);
            self.text.delete(Motion::Left);
        }
        self.text.set_caret(index, false);
        if self.insert_user(&text, false, cx) {
            cx.request_redraw();
        }
    }

    fn accepts_files(&self) -> bool {
        self.on_files_dropped.is_some()
    }

    fn files_dropped(
        &mut self,
        files: &[crate::DroppedFile],
        _point: Point,
        cx: &mut EventCx<'_, M>,
    ) {
        if let Some(handler) = &self.on_files_dropped
            && let Some(message) = handler(files)
        {
            cx.emit(message);
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let frame = self.frame.get();
        if frame.rect.is_empty() {
            return;
        }
        let point = event.position;
        self.sync_scrolls(cx.font, cx.style);
        let mut v = self.vscroll.get();
        let mut h = self.hscroll.get();
        let over_v = frame.vbar.is_some_and(|bar| bar.contains(point));
        let over_h = frame.hbar.is_some_and(|bar| bar.contains(point));
        if matches!(
            event.kind,
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave
        ) && !self.selecting
            && !over_v
            && !over_h
        {
            let hovered = if event.kind == PointerKind::Leave || !event.inside {
                None
            } else {
                self.chip_hit(point, cx.font, cx.style)
                    .map(|(index, _)| index)
            };
            if self.hovered_chip.get() != hovered {
                self.hovered_chip.set(hovered);
                cx.request_redraw();
            }
        }
        if matches!(
            event.kind,
            PointerKind::Move | PointerKind::Enter | PointerKind::Leave
        ) {
            self.pointer_position
                .set((event.kind != PointerKind::Leave && event.inside).then_some(point));
            self.ctrl_down.set(event.command());
            if self.update_hovered_link(cx.font, cx.style) {
                cx.request_redraw();
            }
        }
        // A click in the gutter is the app's (breakpoints, bookmarks); it does not move the
        // caret or start a selection. A double click is left alone so a quick pair toggles
        // once, not twice.
        if event.kind == PointerKind::Down
            && event.clicks == 1
            && !over_v
            && !over_h
            && let Some(strip) = frame.marks.or(frame.gutter)
            && strip.contains(point)
            && let Some(message) = &self.on_gutter_click
        {
            let layout = self.sync_scrolls(cx.font, cx.style);
            let row = self.vscroll.get().pos().max(0) + (point.y - strip.y) / layout.line_height;
            let row = row.max(0) as usize;
            if row < layout.lines.len() {
                let line = layout.lines[row].logical;
                cx.emit(message(line));
            }
            cx.request_redraw();
            return;
        }
        // A held arrow or thumb keeps the pointer until the button is up.
        if v.is_pressed() {
            let changed = frame.vbar.is_some_and(|bar| v.pointer(bar, event, cx));
            self.vscroll.set(v);
            if changed {
                self.notify_scroll(cx);
            }
            return;
        }
        if h.is_pressed() {
            let changed = frame.hbar.is_some_and(|bar| h.pointer(bar, event, cx));
            self.hscroll.set(h);
            if changed {
                self.notify_scroll(cx);
            }
            return;
        }
        if !self.selecting
            && matches!(
                event.kind,
                PointerKind::Move | PointerKind::Enter | PointerKind::Leave
            )
        {
            // Hot tracking, and clearing a hot arrow when the pointer leaves it.
            if let Some(bar) = frame.vbar {
                v.pointer(bar, event, cx);
                self.vscroll.set(v);
            }
            if let Some(bar) = frame.hbar {
                h.pointer(bar, event, cx);
                self.hscroll.set(h);
            }
            if over_v || over_h {
                return;
            }
        }
        if event.kind == PointerKind::Down && (over_v || over_h) {
            let changed = if over_v {
                let changed = frame.vbar.is_some_and(|bar| v.pointer(bar, event, cx));
                self.vscroll.set(v);
                changed
            } else {
                let changed = frame.hbar.is_some_and(|bar| h.pointer(bar, event, cx));
                self.hscroll.set(h);
                changed
            };
            if changed {
                self.notify_scroll(cx);
            }
            return;
        }
        match event.kind {
            PointerKind::Down => {
                self.template = None;
                if let Some((chip_index, arrow)) = self.chip_hit(point, cx.font, cx.style)
                    && let Some(handler) = &self.on_chip_click
                    && (event.clicks >= 2 || (event.clicks == 1 && (arrow || event.command())))
                {
                    let range = self
                        .chips
                        .borrow()
                        .get(chip_index)
                        .map(|chip| chip.range)
                        .unwrap_or((0, 0, 0));
                    let message = handler(ChipEvent {
                        index: chip_index,
                        range,
                        arrow,
                        clicks: event.clicks,
                        ctrl: event.command(),
                        shift: event.shift,
                        alt: event.alt,
                    });
                    cx.emit(message);
                    self.close_completion(cx);
                    cx.request_redraw();
                    return;
                }
                let caret = self.text.caret();
                let index = self.hit(point, cx.font, cx.style);
                if event.command() && event.clicks == 1 && self.on_link_click.is_some() {
                    let byte = byte_at(self.text.text(), index);
                    let message = self.on_link_click.as_ref().map(|handler| handler(byte));
                    self.text.set_caret(index, false);
                    self.sticky = None;
                    self.close_completion(cx);
                    if let Some(message) = message {
                        cx.emit(message);
                    }
                    if self.text.caret() != caret {
                        self.notify_caret(cx);
                    }
                    cx.request_redraw();
                    return;
                }
                // Pressing inside the selection keeps it, as RichEdit does, so the press can
                // turn into a drag of the selected text.
                let (start, end) = self.text.selection();
                if event.clicks == 1
                    && self.drag_and_drop
                    && start != end
                    && index >= start
                    && index <= end
                {
                    self.close_completion(cx);
                    return;
                }
                self.selecting = true;
                self.sticky = None;
                match event.clicks {
                    2 => self.text.select_word_on_line(index),
                    3.. => self.text.select_line(index),
                    _ => self.text.set_caret(index, event.shift),
                }
                self.close_completion(cx);
                self.reveal_now(cx.font, cx.style, cx);
                if self.hint.is_some() {
                    self.sync_hint(cx);
                }
                if self.text.caret() != caret {
                    self.notify_caret(cx);
                }
                cx.request_redraw();
            }
            PointerKind::Move if self.selecting => {
                let caret = self.text.caret();
                let index = self.hit(point, cx.font, cx.style);
                self.text.set_caret(index, true);
                self.sticky = None;
                self.reveal_now(cx.font, cx.style, cx);
                if self.hint.is_some() {
                    self.sync_hint(cx);
                }
                if self.text.caret() != caret {
                    self.notify_caret(cx);
                }
                cx.request_redraw();
            }
            PointerKind::Up => self.selecting = false,
            _ => {}
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if matches!(event.key, Key::Control | Key::Super) {
            let command = if crate::is_macos() {
                event.key == Key::Super
            } else {
                event.key == Key::Control
            };
            self.ctrl_down.set(event.pressed && command);
            if self.update_hovered_link(cx.font, cx.style) {
                cx.request_redraw();
            }
            return false;
        }
        if !event.pressed {
            return false;
        }
        self.edit_key(event, cx)
    }

    fn modifiers_changed(&mut self, modifiers: crate::input::Modifiers, cx: &mut EventCx<'_, M>) {
        self.ctrl_down.set(modifiers.command());
        if self.update_hovered_link(cx.font, cx.style) {
            cx.request_redraw();
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if self.read_only {
            return;
        }
        let text = normalize(text);
        if text.is_empty() {
            return;
        }
        let caret_before = self.text.caret();
        if self.auto_close_braces && text == "{" {
            let (start, end) = self.text.selection();
            let chars: Vec<char> = self.text.text().chars().collect();
            let next_is_close = start == end && chars.get(end) == Some(&'}');
            if !next_is_close {
                let selected = self.text.selected_text();
                let inserted = if start != end {
                    format!("{{{selected}}}")
                } else {
                    "{}".to_owned()
                };
                self.text.select(start, end);
                if self.text.insert(&inserted, self.max_length, false) {
                    if start != end {
                        let inner = start + 1;
                        self.text.select(inner, inner + selected.chars().count());
                    } else {
                        self.text.set_caret(start + 1, false);
                    }
                    self.sticky = None;
                    self.changed(cx);
                    self.reveal_now(cx.font, cx.style, cx);
                    self.close_completion(cx);
                    self.sync_hint(cx);
                    if self.text.caret() != caret_before {
                        self.notify_caret(cx);
                    }
                    cx.request_redraw();
                }
                return;
            }
        }
        let typed = self.insert_user(&text, true, cx);
        // A typed `.`, `->` or `(` asks for code insight; other characters filter an open
        // list by the word now at the caret.
        let last = text.chars().last();
        let auto_trigger = last.is_some_and(|c| self.auto_completion_triggers.contains(&c));
        if typed && last == Some('(') {
            let open = self.text.caret().saturating_sub(1);
            self.open_hint(open, cx);
            if self.auto_completion && auto_trigger {
                self.open_completion(CompletionTrigger::Auto, cx);
            }
        } else if typed
            && (last == Some('.')
                || (last == Some('>') && {
                    let text = self.text.text();
                    let cut = byte_at(text, self.text.caret());
                    text[..cut].ends_with("->")
                }))
        {
            self.open_completion(CompletionTrigger::Dot, cx);
        } else if typed && last.is_some_and(|c| !(c.is_alphanumeric() || c == '_')) {
            if self.auto_completion && auto_trigger {
                self.open_completion(CompletionTrigger::Auto, cx);
            } else {
                // A non-identifier character ends the word: the list goes away, as CB5's does.
                self.close_completion(cx);
            }
        } else if typed && self.auto_completion && self.completion.is_none() {
            self.open_completion(CompletionTrigger::Auto, cx);
        } else {
            self.update_completion(cx);
        }
        if self.hint.is_some() {
            self.sync_hint(cx);
        }
        if self.text.caret() != caret_before {
            self.notify_caret(cx);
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
        let caret = self.text.caret();
        self.insert_user(&normalize(text), false, cx);
        self.close_completion(cx);
        self.sync_hint(cx);
        if self.text.caret() != caret {
            self.notify_caret(cx);
        }
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        // While the completion list is open the wheel scrolls it, as a combo's open list
        // does.
        if let Some(state) = &mut self.completion {
            if event.horizontal {
                return true;
            }
            let lines = event.lines;
            if state.scroll.set_pos(state.scroll.pos() - lines) {
                cx.request_redraw();
            }
            return true;
        }
        let frame = self.frame.get();
        if frame.rect.is_empty() || !self.base.enabled {
            return false;
        }
        self.sync_scrolls(cx.font, cx.style);
        let changed = if event.horizontal {
            let mut h = self.hscroll.get();
            let changed = h.set_pos(h.pos() + event.lines * 8);
            self.hscroll.set(h);
            changed
        } else {
            let mut v = self.vscroll.get();
            let changed = v.set_pos(v.pos() - event.lines);
            self.vscroll.set(v);
            changed
        };
        if changed {
            // A manual scroll wins over a pending caret reveal.
            self.caret_dirty.set(false);
            self.notify_scroll(cx);
            cx.request_redraw();
        }
        changed
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        if let Some(state) = &mut self.completion
            && let Some(bar) = state.scroll_bar()
            && state.scroll.is_pressed()
            && state.scroll.timer(bar, cx)
        {
            cx.request_redraw();
        }
        let frame = self.frame.get();
        let mut changed = false;
        if let Some(bar) = frame.vbar {
            let mut v = self.vscroll.get();
            if v.is_pressed() && v.timer(bar, cx) {
                changed = true;
            }
            self.vscroll.set(v);
        }
        if let Some(bar) = frame.hbar {
            let mut h = self.hscroll.get();
            if h.is_pressed() && h.timer(bar, cx) {
                changed = true;
            }
            self.hscroll.set(h);
        }
        if changed {
            self.notify_scroll(cx);
            cx.request_redraw();
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        if !focused {
            self.selecting = false;
            self.preedit.clear();
            if self.completion.take().is_some() || self.hint.take().is_some() {
                cx.close_popups();
            }
        }
        self.caret_dirty.set(true);
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for Memo<M> {}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::*;
    use crate::text::tiny_font;

    fn layout(text: &str, width: i32) -> Layout {
        let font = tiny_font();
        Layout::new(text, width, true, Some(&font), TextStyle::default())
    }

    #[cfg(bevel_repo_tests)]
    fn mono() -> Font {
        Font::from_bytes(include_bytes!(
            "../../../../crates/bevel-fonts/fonts/bevel-mono.bvf"
        ))
        .expect("the bevel Mono strike")
    }

    #[cfg(bevel_repo_tests)]
    fn mono_style() -> TextStyle {
        TextStyle {
            size: 10,
            ..TextStyle::default()
        }
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn monospace_is_opt_in_and_does_not_override_an_explicit_font() {
        let mut memo = Memo::<()>::new("text");
        assert!(!memo.is_monospace(), "the UI face is the default");
        memo.set_monospace(true);
        assert!(memo.is_monospace());
        memo.set_monospace(false);
        assert!(!memo.is_monospace());
        let memo = Memo::<()>::new("text").monospace(true);
        assert!(memo.is_monospace());
        let font = mono();
        let memo = Memo::<()>::new("text")
            .monospace(true)
            .font(font.clone())
            .font_size(10);
        assert!(memo.is_monospace());
        assert_eq!(memo.base.font.as_ref().map(|f| f.name()), Some(font.name()));
        assert_eq!(memo.base.font_size, Some(10));
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn a_mono_layout_uses_fixed_cells_caret_positions_and_eight_cell_tabs() {
        let font = mono();
        let style = mono_style();
        let l = Layout::new("MM\tM", 1000, false, Some(&font), style);
        // 10 pt bevel Mono is Courier New's 8 px cell; a tab advances to the next 8-cell
        // stop (64 px), and the caret x after each character is exact.
        assert_eq!(l.lines[0].xs, [0, 8, 16, 64, 72]);
        assert_eq!(l.line_height, 15);
        assert_eq!(l.position(2), (0, 16));
        assert_eq!(l.index_at(0, 7), 1);
        assert_eq!(l.index_at(0, 9), 1, "x 9 is still in cell 1");
        assert_eq!(l.index_at(0, 12), 2, "the middle of cell 2 belongs to it");
        assert_eq!(l.index_at(0, 65), 3, "the cell after the tab starts at 64");
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn a_document_line_pitch_overrides_the_face_cell() {
        let font = mono();
        let style = mono_style();
        let memo = Memo::<()>::new("one\ntwo").line_pitch(13);
        assert_eq!(memo.line_height(), 13);
        let layout = memo.layout_for(i32::MAX, Some(&font), style);
        assert_eq!(layout.line_height, 13);
        // The glyph cell is still 15 px; only the line pitch is tighter, as XP Notepad's
        // Lucida Console reference requires.
        assert_eq!(
            Layout::new(memo.text(), i32::MAX, false, Some(&font), style).line_height,
            15
        );
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn a_mono_wrapped_line_keeps_whole_cells() {
        let font = mono();
        let style = mono_style();
        // Four 8 px cells fit in 32 px; "MMMMM" wraps after four.
        let l = Layout::new("MMMMM", 32, true, Some(&font), style);
        assert_eq!(
            l.lines
                .iter()
                .map(|line| line.start..line.end)
                .collect::<Vec<_>>(),
            [0..4, 4..5]
        );
    }

    #[cfg(bevel_repo_tests)]
    #[test]
    fn highlighter_spans_are_cached_per_line_and_invalidated_by_an_edit() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&calls);
        let mut memo = Memo::<()>::new("alpha\nbeta").highlighter(move |line, spans| {
            seen.fetch_add(1, Ordering::Relaxed);
            if line.starts_with("alpha") {
                spans.push(Span::new(0, 5, Color::rgb(0x008000)));
            }
            if line == "beta" {
                spans.push(Span::new(0, 4, Color::rgb(0x000080)).bold());
            }
        });
        let font = mono();
        let layout = Layout::new(memo.text(), i32::MAX, false, Some(&font), mono_style());
        {
            let spans = memo.highlight_spans(&layout, 0).unwrap();
            assert_eq!(spans.len(), 1);
            assert_eq!(spans[0].start..spans[0].end, 0..5);
            assert_eq!(spans[0].color, Some(Color::rgb(0x008000)));
            assert!(!spans[0].bold);
        }
        // A second paint of the same line reuses the cached spans: no new call.
        assert_eq!(memo.highlight_spans(&layout, 0).unwrap().len(), 1);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        {
            let spans = memo.highlight_spans(&layout, 1).unwrap();
            assert_eq!(spans[0].start..spans[0].end, 0..4);
            assert!(spans[0].bold);
        }
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        // An edit clears the cache; the next paint recomputes both visible lines.
        memo.set_text("alpha\nbeta");
        assert_eq!(memo.highlight_spans(&layout, 0).unwrap().len(), 1);
        assert_eq!(memo.highlight_spans(&layout, 1).unwrap().len(), 1);
        assert_eq!(calls.load(Ordering::Relaxed), 4);
        // Removing the highlighter produces no spans and no more calls.
        memo.set_highlighter(None);
        assert!(memo.highlight_spans(&layout, 0).is_none());
        assert_eq!(calls.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn decorations_shift_through_inserts_and_deletes_and_drop_with_their_text() {
        let mut decorations = vec![Decoration::new(
            (0, 4, 7),
            DecorationStyle::Squiggle(Color::rgb(0xff_00_00)),
        )];
        shift_decorations(&mut decorations, "abc def", "Xabc def");
        assert_eq!(decorations[0].range, (0, 5, 8));
        shift_decorations(&mut decorations, "Xabc def", "Xabc d,ef");
        assert_eq!(decorations[0].range, (0, 5, 9), "typing inside grows it");
        shift_decorations(&mut decorations, "Xabc d,ef", "abc d,ef");
        assert_eq!(decorations[0].range, (0, 4, 8), "deleting before shifts it");
        shift_decorations(&mut decorations, "abc d,ef", "abc ");
        assert!(decorations.is_empty(), "deleting its text drops it");
    }

    #[test]
    fn decorations_follow_lines_and_stay_on_their_logical_line() {
        let mut decorations = vec![Decoration::new(
            (1, 0, 3),
            DecorationStyle::Underline(Color::rgb(0x00_80_00)),
        )];
        shift_decorations(&mut decorations, "one\ntwo", "X\none\ntwo");
        assert_eq!(decorations[0].range, (2, 0, 3));
        shift_decorations(&mut decorations, "X\none\ntwo", "X\ntwo");
        assert_eq!(decorations[0].range, (1, 0, 3));
        shift_decorations(&mut decorations, "X\ntwo", "X\ntw");
        assert!(decorations.is_empty());
    }

    #[test]
    fn normalizes_crlf_and_a_lone_cr() {
        assert_eq!(normalize("a\r\nb\rc"), "a\nb\nc");
        assert_eq!(normalize("a\nb"), "a\nb");
    }

    #[test]
    fn lines_break_at_newlines_and_carry_their_offsets() {
        let l = layout("one\ntwo\n\nfour", 100);
        let starts: Vec<_> = l.lines.iter().map(|line| (line.start, line.end)).collect();
        assert_eq!(starts, [(0, 3), (4, 7), (8, 8), (9, 13)]);
        assert_eq!(
            l.position(3),
            (0, l.lines[0].width()),
            "the end of the first line"
        );
        assert_eq!(l.position(4), (1, 0), "the start of the second");
    }

    #[test]
    fn wraps_at_spaces_without_losing_characters() {
        let l = layout("AA AA AA", 15);
        // "AA AA" is 14 wide; the second space stays on the first line.
        assert_eq!(
            l.lines
                .iter()
                .map(|line| line.start..line.end)
                .collect::<Vec<_>>(),
            [0..3, 3..8]
        );
        let covered: usize = l.lines.iter().map(|line| line.end - line.start).sum();
        assert_eq!(covered, "AA AA AA".chars().count());
    }

    #[test]
    fn wraps_words_wider_than_the_line() {
        let l = layout("AAAA", 7);
        assert_eq!(
            l.lines
                .iter()
                .map(|line| line.start..line.end)
                .collect::<Vec<_>>(),
            [0..2, 2..4]
        );
    }

    #[test]
    fn a_wrap_point_belongs_to_the_later_line() {
        let l = layout("AA AA", 15);
        assert_eq!(l.lines.len(), 1, "it fits on one line");
        let l = layout("AA AA AA", 15);
        assert_eq!(l.position(3), (1, 0), "after the break space");
        assert_eq!(l.position(2).0, 0, "the space itself is on the first line");
    }

    #[test]
    fn tabs_advance_to_the_next_stop() {
        let font = tiny_font();
        let xs = line_xs(&['A', '\t', 'A'], 8, Some(&font), TextStyle::default());
        // 'A' is 3 pixels; the tab goes to 8, then another 'A'.
        assert_eq!(xs, [0, 3, 8, 11]);
    }

    #[test]
    fn hit_testing_rounds_to_the_nearest_gap() {
        let l = layout("AAAA", 100);
        assert_eq!(l.index_at(0, -1), 0);
        assert_eq!(l.index_at(0, 0), 0);
        assert_eq!(l.index_at(0, 1), 1);
        assert_eq!(l.index_at(0, 99), 4);
    }

    #[test]
    fn the_empty_text_has_one_line() {
        let l = layout("", 10);
        assert_eq!(l.lines.len(), 1);
        assert_eq!(l.position(0), (0, 0));
    }
}
