//! Code-completion data and the editor's completion and parameter-hint popups
//! (C++Builder 5's Code Insight and VS.NET 2002's IntelliSense).
//!
//! `bevel` knows nothing about a language: an app gives the [`Memo`](crate::Memo) a
//! completion source (candidates for the word at the caret) and a signature source (the
//! overloads of the function before an open parenthesis), and the memo filters, navigates,
//! commits and paints the popups. The list is one of the memo's popups, anchored at the
//! caret and flipped above when the window's bottom leaves no room; the parameter hint is a
//! non-interactive annotation popup drawn in the tooltip's look.
//!
//! Two looks are available. [`CompletionStyle::CodeInsight`] is the 2002 Borland list: a
//! plain white list with a right-hand kind word ("procedure", "property", …) in the kind's
//! colour. [`CompletionStyle::IntelliSense`] is the VS.NET list: a 16×16 original kind
//! glyph, the name, and an optional grey detail column (the member's type).

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::Image,
    paint::PaintCx,
    scroll::Scroll,
    text::{Font, TextStyle, measure},
};

/// The kind of a completion item: it chooses the kind word and colour in the Borland look,
/// and the 16×16 glyph in the VS.NET look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompletionKind {
    /// A procedure, function or method.
    Method,
    /// A property.
    Property,
    /// A data field or variable.
    Field,
    /// A type or class.
    Type,
    /// A language keyword.
    Keyword,
    /// A code template (Ctrl+J).
    Template,
}

impl CompletionKind {
    /// The kind word the Borland list shows in its right-hand column. C++Builder's list
    /// uses the VCL vocabulary, so a method is a "procedure" (its C++ `void` members) or a
    /// "function"; one generic word keeps the column narrow.
    pub fn label(self) -> &'static str {
        match self {
            Self::Method => "procedure",
            Self::Property => "property",
            Self::Field => "field",
            Self::Type => "type",
            Self::Keyword => "keyword",
            Self::Template => "template",
        }
    }

    /// The colour of the kind word. **Derived** from the documented 2002 ide defaults:
    /// procedures/properties teal, keywords navy, field and type names in the editor's
    /// normal colours, templates the code-template purple. The scheme's code colours carry
    /// these defaults and adapt to dark schemes.
    fn color(self, scheme: &crate::theme::classic::Scheme) -> Color {
        match self {
            Self::Method | Self::Property => scheme.code_function,
            Self::Field | Self::Keyword => scheme.code_keyword,
            Self::Type => scheme.code_type,
            Self::Template => scheme.code_template,
        }
    }

    /// The letter printed in the 16×16 badge for this kind (`None` draws the template page).
    fn letter(self) -> Option<&'static str> {
        match self {
            Self::Method => Some("M"),
            Self::Property => Some("P"),
            Self::Field => Some("F"),
            Self::Type => Some("T"),
            Self::Keyword => Some("K"),
            Self::Template => None,
        }
    }

    fn badge(self, scheme: &crate::theme::classic::Scheme) -> Color {
        match self {
            Self::Method => scheme.code_template,
            Self::Property => scheme.code_keyword,
            Self::Field => scheme.code_function,
            Self::Type => scheme.code_type,
            Self::Keyword => scheme.code_keyword,
            Self::Template => scheme.code_muted,
        }
    }
}

/// One candidate in a completion list.
#[derive(Debug, Clone, PartialEq)]
pub struct CompletionItem {
    /// The name shown in the list and, unless [`insert`](Self::insert) says otherwise, the
    /// text committed into the editor.
    pub text: String,
    /// What kind of symbol it is.
    pub kind: CompletionKind,
    /// The optional right-hand detail column: the member's type, a short description, or
    /// nothing. The Borland look shows the kind word instead and ignores this.
    pub detail: Option<String>,
    /// Text inserted instead of [`text`](Self::text), for a code template: the whole block
    /// with its line breaks and indentation.
    pub insert: Option<String>,
    /// Where the caret goes inside the committed text, in characters from its start.
    /// `None` puts it at the end.
    pub caret: Option<usize>,
    /// The picture shown in the IntelliSense glyph column instead of the kind badge (a
    /// record's item or NPC icon, for example).
    pub image: Option<Image>,
    /// The text the popup filters against instead of [`text`](Self::text), for candidates
    /// whose displayed spelling has a prefix or sigil the user is not typing (for example
    /// `@item:gold` filtered by `gold`).
    pub match_text: Option<String>,
    /// The character range the item replaces when accepted; `None` replaces the word at
    /// the caret (`base..caret`). Languages whose tokens include punctuation outside an
    /// identifier set the whole token here.
    pub replace: Option<(usize, usize)>,
    /// Whether accepting the item inserts anything. A command item (for example a picker)
    /// sets this to `false`, leaves the text alone and still reports the accepted text
    /// through `on_completion`.
    pub insert_on_accept: bool,
}

impl CompletionItem {
    /// An item that commits `text`.
    pub fn new(text: impl Into<String>, kind: CompletionKind) -> Self {
        Self {
            text: text.into(),
            kind,
            detail: None,
            insert: None,
            caret: None,
            image: None,
            match_text: None,
            replace: None,
            insert_on_accept: true,
        }
    }

    /// The right-hand detail column (a type or a short description).
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The text to insert instead of the shown name (a template's whole block).
    pub fn insert(mut self, insert: impl Into<String>) -> Self {
        self.insert = Some(insert.into());
        self
    }

    /// Where the caret goes inside the inserted text, in characters from its start.
    pub fn caret(mut self, offset: usize) -> Self {
        self.caret = Some(offset);
        self
    }

    /// The picture shown in the IntelliSense glyph column.
    pub fn image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }

    /// The text the popup filters against instead of the displayed name.
    pub fn match_text(mut self, text: impl Into<String>) -> Self {
        self.match_text = Some(text.into());
        self
    }

    /// The character range to replace on acceptance (for tokens with punctuation).
    pub fn replace_range(mut self, start: usize, end: usize) -> Self {
        self.replace = Some((start, end));
        self
    }

    /// Leave the text unchanged when accepted; `on_completion` still reports the item.
    pub fn without_insert(mut self) -> Self {
        self.insert_on_accept = false;
        self
    }
}

/// What opened a completion list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompletionTrigger {
    /// The user typed `.` or `->`.
    Dot,
    /// Ctrl+Space.
    Explicit,
    /// Ctrl+J (code templates).
    Template,
    /// Typing in a position the memo opens completion at automatically.
    Auto,
}

/// What the app's completion source gets: the text, the caret and the word being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompletionContext<'a> {
    /// The memo's text, with `\n` line breaks.
    pub text: &'a str,
    /// The caret's character index.
    pub caret: usize,
    /// The identifier characters between the start of the typed word and the caret (the
    /// filter prefix; empty right after a `.` or `->`).
    pub prefix: &'a str,
    /// The expression before a `.` or `->` immediately before the typed word: `Button1` in
    /// `Button1->Cap|`. `None` when the word does not follow a member access.
    pub receiver: Option<&'a str>,
    /// What opened the list.
    pub trigger: CompletionTrigger,
}

/// A completion list's look.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CompletionStyle {
    /// C++Builder 5's Code Insight: a plain list with a coloured kind word on the right.
    #[default]
    CodeInsight,
    /// VS.NET 2002's IntelliSense: a 16×16 kind glyph, the name and a grey detail column.
    IntelliSense,
}

/// One overload of a function, shown by a parameter hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// The name as shown, for example `Message` or `Form1::SetBounds`.
    pub name: String,
    /// The parameters, each already formatted (`const char* text`, `int count`).
    pub parameters: Vec<String>,
    /// An optional second line shown under the signature: documentation or a dialect note.
    pub doc: Option<String>,
}

impl Signature {
    /// A signature with no parameters yet.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            parameters: Vec::new(),
            doc: None,
        }
    }

    /// Adds one parameter.
    pub fn parameter(mut self, parameter: impl Into<String>) -> Self {
        self.parameters.push(parameter.into());
        self
    }

    /// Adds the second-line documentation or dialect note.
    pub fn doc(mut self, doc: impl Into<String>) -> Self {
        self.doc = Some(doc.into());
        self
    }
}

/// What the app's signature source gets when a parameter hint opens or the caret enters
/// another argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureContext<'a> {
    /// The memo's text, with `\n` line breaks.
    pub text: &'a str,
    /// The caret's character index.
    pub caret: usize,
    /// The identifier immediately before the open parenthesis (it may contain `::`, `.`,
    /// `->` and `~`).
    pub name: &'a str,
    /// The zero-based argument the caret is in (commas at the call's own nesting level).
    pub argument: usize,
}

/// The rows a completion list starts with before it scrolls, and its minimum width, by look.
pub(crate) const DEFAULT_ROWS: usize = 10;
const MIN_WIDTH: i32 = 120;
const VS_MIN_WIDTH: i32 = 160;
const MAX_WIDTH: i32 = 480;
const BORDER: i32 = 1;
const TEXT_LEFT: i32 = 3;
const DETAIL_GAP: i32 = 10;

/// Whether `text` matches a lowercase filter prefix: the text starts with it, or one of
/// its words (split at any non-alphanumeric character) starts with it.
fn matches_prefix_filter(text: &str, lower_prefix: &str) -> bool {
    if lower_prefix.is_empty() {
        return true;
    }
    let lower = text.to_lowercase();
    if lower.starts_with(lower_prefix) {
        return true;
    }
    let mut word_start = true;
    for (index, ch) in lower.char_indices() {
        if ch.is_alphanumeric() {
            if word_start && lower[index..].starts_with(lower_prefix) {
                return true;
            }
            word_start = false;
        } else {
            word_start = true;
        }
    }
    false
}

/// The open completion list's state. The memo owns it; the popup only paints it.
pub(crate) struct CompletionState {
    pub items: Vec<CompletionItem>,
    /// Indices into `items` that start with the typed prefix, in the app's order.
    pub filtered: Vec<usize>,
    /// Character index where the typed prefix starts; committing replaces `base..caret`.
    pub base: usize,
    /// The caret when the list opened, so the app's replacement ranges can follow typing.
    pub open_caret: usize,
    /// The selected item's index into `items`.
    pub selected: Option<usize>,
    /// The first visible row of `filtered`.
    pub scroll: Scroll,
    pub rows: usize,
    pub row_height: i32,
    pub style: CompletionStyle,
    /// Whether any item has a detail (the VS look shows the right column only then).
    pub any_detail: bool,
    pub width: i32,
}

impl CompletionState {
    /// Picks the best match for `prefix` (an exact match, else the shortest name) and
    /// filters the list case-insensitively by prefix: either the start of the text or the
    /// start of any word in it (so "Guard" finds "Aeven Guard" and "sword" finds
    /// "wooden_sword").
    pub fn retune(&mut self, prefix: &str) -> bool {
        self.filtered.clear();
        let lower = prefix.to_lowercase();
        for (index, item) in self.items.iter().enumerate() {
            let text = item.match_text.as_deref().unwrap_or(&item.text);
            if matches_prefix_filter(text, &lower) {
                self.filtered.push(index);
            }
        }
        let exact = self.filtered.iter().copied().find(|index| {
            let item = &self.items[*index];
            item.text.eq_ignore_ascii_case(prefix)
                || item
                    .match_text
                    .as_deref()
                    .is_some_and(|text| text.eq_ignore_ascii_case(prefix))
        });
        let best = if prefix.is_empty() {
            self.filtered.first().copied()
        } else {
            exact.or_else(|| {
                self.filtered
                    .iter()
                    .copied()
                    .min_by_key(|index| self.items[*index].text.chars().count())
            })
        };
        let before = self.selected;
        // Typing resets the selection to the best match (an exact name, else the shortest).
        self.selected = best;
        self.sync_scroll();
        self.selected != before
    }

    /// Scrolls so the selection is visible and keeps the range in step with the filter.
    pub fn sync_scroll(&mut self) {
        self.scroll
            .set_range(self.filtered.len() as i32, self.rows as i32);
        let Some(selected) = self.selected else {
            return;
        };
        let Some(position) = self.filtered.iter().position(|index| *index == selected) else {
            return;
        };
        let page = self.rows.max(1) as i32;
        let top = self.scroll.pos();
        let position = position as i32;
        if position < top {
            self.scroll.set_pos(position);
        } else if position >= top + page {
            self.scroll.set_pos(position + 1 - page);
        }
    }

    /// Moves the selection by `delta` rows and makes it visible. Returns whether it moved.
    pub fn move_selection(&mut self, delta: i32) -> bool {
        if self.filtered.is_empty() {
            return false;
        }
        let position = self
            .selected
            .and_then(|selected| self.filtered.iter().position(|index| *index == selected))
            .map_or(0, |position| position as i32);
        let last = self.filtered.len() as i32 - 1;
        let position = (position + delta).clamp(0, last);
        let selected = self.filtered[position as usize];
        let changed = self.selected != Some(selected);
        self.selected = Some(selected);
        self.sync_scroll();
        changed
    }

    /// Moves the selection to the first or last matching row.
    pub fn select_edge(&mut self, last: bool) -> bool {
        let Some(&item) = self.filtered.get(if last {
            self.filtered.len().saturating_sub(1)
        } else {
            0
        }) else {
            return false;
        };
        let changed = self.selected != Some(item);
        self.selected = Some(item);
        self.sync_scroll();
        changed
    }

    /// The row at `y` in the list's rows area.
    pub fn row_at(&self, y: i32) -> Option<usize> {
        if self.filtered.is_empty() {
            return None;
        }
        let offset = y.div_euclid(self.row_height.max(1));
        let index = self.scroll.pos() as i64 + i64::from(offset);
        Some((index as usize).min(self.filtered.len() - 1))
    }

    /// The item under a popup-relative point in `point`, and the row it is on.
    pub fn hit(&self, point: Point, bar: Option<Rect>) -> Option<(usize, usize)> {
        let area = self.rows_area();
        if bar.is_some_and(|bar| bar.contains(point)) || !area.contains(point) {
            return None;
        }
        let row = self.row_at(point.y - area.y)?;
        self.filtered.get(row).map(|item| (*item, row))
    }

    /// The rows' area, relative to the popup. It leaves the scroll bar's column out when the
    /// filtered list scrolls.
    pub fn rows_area(&self) -> Rect {
        let bar = if self.filtered.len() as i32 > self.rows as i32 {
            crate::scroll::SIZE
        } else {
            0
        };
        let height = self.rows as i32 * self.row_height;
        Rect::new(
            BORDER,
            BORDER,
            (self.width - 2 * BORDER - bar).max(1),
            height,
        )
    }

    /// The scroll bar's rectangle, relative to the popup, when the filtered list scrolls.
    pub fn scroll_bar(&self) -> Option<Rect> {
        (self.filtered.len() as i32 > self.rows as i32).then(|| {
            let size = crate::scroll::SIZE;
            Rect::new(
                self.width - BORDER - size,
                BORDER,
                size,
                self.rows as i32 * self.row_height,
            )
        })
    }
}

/// The open parameter hint's state: the call it belongs to and the app's overloads.
pub(crate) struct HintState {
    /// Character index of the open parenthesis that started the hint.
    pub open: usize,
    pub signatures: Vec<Signature>,
    /// The overload shown.
    pub selected: usize,
    /// The argument the caret is in, zero-based.
    pub argument: usize,
    /// The `1 of 3` text, kept here so painting allocates nothing.
    pub counter: String,
}

impl HintState {
    /// Recomputes the counter after an overload change.
    pub fn update_counter(&mut self) {
        self.counter = if self.signatures.len() > 1 {
            format!("{} of {}", self.selected + 1, self.signatures.len())
        } else {
            String::new()
        };
    }
}

/// Measures a completion list: its popup size, row height and visible row count.
pub(crate) fn popup_size(
    items: &[CompletionItem],
    style: CompletionStyle,
    wanted_rows: usize,
    font: Option<&Font>,
    text_style: TextStyle,
    metrics: &crate::theme::ThemeMetrics,
) -> (Size, i32, usize) {
    let base_row = match measure(font, "Ag", text_style).height {
        0 => 13,
        height => height,
    } + metrics.list_row_extra;
    let row_height = match style {
        CompletionStyle::CodeInsight => base_row.max(14),
        CompletionStyle::IntelliSense => (base_row + 4).max(18),
    };
    let row_count = items.len().clamp(1, wanted_rows.max(1));
    let mut name_width = 0;
    let mut right_width = 0;
    let mut any_detail = false;
    for item in items {
        let name_style = TextStyle {
            bold: matches!(item.kind, CompletionKind::Method | CompletionKind::Property),
            ..text_style
        };
        name_width = name_width.max(measure(font, &item.text, name_style).width);
        let right = match style {
            CompletionStyle::CodeInsight => measure(font, item.kind.label(), text_style).width,
            CompletionStyle::IntelliSense => {
                if let Some(detail) = &item.detail {
                    any_detail = true;
                    measure(font, detail, text_style).width
                } else {
                    0
                }
            }
        };
        right_width = right_width.max(right);
    }
    let (left, min_width) = match style {
        CompletionStyle::CodeInsight => (TEXT_LEFT, MIN_WIDTH),
        CompletionStyle::IntelliSense => (TEXT_LEFT + 16 + 3, VS_MIN_WIDTH),
    };
    let right = match style {
        CompletionStyle::CodeInsight => right_width + 8,
        CompletionStyle::IntelliSense if any_detail => right_width + DETAIL_GAP,
        CompletionStyle::IntelliSense => 0,
    };
    let width = (left + name_width + right + TEXT_LEFT)
        .max(min_width)
        .min(MAX_WIDTH);
    // A list that scrolls keeps a column for the bar so the columns still fit.
    let bar = if items.len() > row_count {
        crate::scroll::SIZE
    } else {
        0
    };
    let size = Size::new(
        (width + bar).min(MAX_WIDTH + crate::scroll::SIZE),
        row_count as i32 * row_height + 2 * BORDER,
    );
    (size, row_height, row_count)
}

/// Measures one line of a parameter hint: the widest overload, with each parameter as wide
/// as its bold and regular forms, plus the "1 of 3" counter.
pub(crate) fn hint_size(
    signatures: &[Signature],
    font: Option<&Font>,
    text_style: TextStyle,
    counter: &str,
) -> (Size, i32) {
    let line_height = measure(font, "Ag", text_style).height.max(1);
    let bold = TextStyle {
        bold: true,
        ..text_style
    };
    let mut width = 0;
    let mut has_doc = false;
    for signature in signatures {
        let mut line =
            measure(font, &signature.name, bold).width + measure(font, "()", text_style).width;
        for (index, parameter) in signature.parameters.iter().enumerate() {
            if index > 0 {
                line += measure(font, ", ", text_style).width;
            }
            line += measure(font, parameter, text_style)
                .width
                .max(measure(font, parameter, bold).width);
        }
        width = width.max(line);
        if let Some(doc) = &signature.doc {
            has_doc = true;
            width = width.max(measure(font, doc, text_style).width);
        }
    }
    let counter = measure(font, counter, text_style).width;
    if counter > 0 {
        width += DETAIL_GAP + counter;
    }
    let height = if has_doc {
        line_height * 2 + 5
    } else {
        line_height + 4
    };
    (Size::new(width + 6, height), line_height)
}

/// Paints a completion list into `cx.rect`.
pub(crate) fn paint_completion(state: &CompletionState, cx: &mut PaintCx<'_>) {
    let s = cx.scheme;
    let rect = cx.rect;
    let style = cx.ui_style();
    cx.list().fill_rect(rect, s.window);
    cx.frame_rect(rect, s.window_frame);
    let area = state.rows_area().translate(rect.origin());
    let bar = state.scroll_bar().map(|bar| bar.translate(rect.origin()));
    cx.list().push_clip(area);
    let row = state.row_height;
    let top = state.scroll.pos().max(0) as usize;
    let count = state.rows.max(1);
    for visible in 0..count {
        let index = top + visible;
        let Some(&item_index) = state.filtered.get(index) else {
            break;
        };
        let item = &state.items[item_index];
        let y = area.y + visible as i32 * row;
        let row_rect = Rect::new(area.x, y, area.width, row);
        let selected = state.selected == Some(item_index);
        if selected {
            cx.list().fill_rect(row_rect, s.highlight);
        }
        cx.list().push_clip(row_rect);
        let color = if selected {
            s.highlight_text
        } else {
            s.window_text
        };
        match state.style {
            CompletionStyle::CodeInsight => {
                let name_style = TextStyle {
                    bold: matches!(item.kind, CompletionKind::Method | CompletionKind::Property),
                    ..style
                };
                cx.text(
                    Point::new(row_rect.x + TEXT_LEFT, y),
                    &item.text,
                    color,
                    name_style,
                    None,
                );
                let kind = item.kind.label();
                let width = cx.measure(kind, style).width;
                let kind_color = if selected {
                    s.highlight_text
                } else {
                    item.kind.color(s)
                };
                cx.text(
                    Point::new(row_rect.right() - TEXT_LEFT - width, y),
                    kind,
                    kind_color,
                    style,
                    None,
                );
            }
            CompletionStyle::IntelliSense => {
                let glyph = Rect::new(row_rect.x + TEXT_LEFT, y + (row - 16) / 2, 16, 16);
                if let Some(image) = &item.image {
                    cx.image(glyph, image);
                } else {
                    paint_glyph(cx, glyph, item.kind);
                }
                let left = row_rect.x + TEXT_LEFT + 16 + 3;
                cx.text(Point::new(left, y), &item.text, color, style, None);
                if state.any_detail
                    && let Some(detail) = &item.detail
                {
                    let width = cx.measure(detail, style).width;
                    let detail_color = if selected {
                        s.highlight_text
                    } else {
                        s.gray_text
                    };
                    cx.text(
                        Point::new(row_rect.right() - TEXT_LEFT - width, y),
                        detail,
                        detail_color,
                        style,
                        None,
                    );
                }
            }
        }
        cx.list().pop_clip();
    }
    cx.list().pop_clip();
    if let Some(bar) = bar
        && !bar.is_empty()
    {
        state.scroll.paint(cx, bar);
    }
}

/// Draws one original 16×16 kind glyph: a coloured badge with a white letter, or a small
/// page for a template. Painted from rectangles and text, not copied from any product art.
fn paint_glyph(cx: &mut PaintCx<'_>, rect: Rect, kind: CompletionKind) {
    let scheme = cx.scheme;
    if kind == CompletionKind::Template {
        let page = Rect::new(rect.x + 3, rect.y + 1, 10, 14);
        cx.list().fill_rect(page, scheme.window);
        cx.frame_rect(page, scheme.code_muted);
        for line in 0..3 {
            let y = page.y + 3 + line * 3;
            cx.list()
                .fill_rect(Rect::new(page.x + 2, y, 6, 1), kind.color(scheme));
        }
        return;
    }
    let badge = Rect::new(rect.x + 2, rect.y + 2, 12, 12);
    cx.list().fill_rect(badge, kind.badge(scheme));
    let Some(letter) = kind.letter() else {
        return;
    };
    let style = TextStyle {
        bold: true,
        size: 8,
        ..TextStyle::default()
    };
    let width = cx.measure(letter, style).width;
    cx.text(
        Point::new(badge.x + (badge.width - width) / 2, badge.y + 2),
        letter,
        scheme.code_badge_text,
        style,
        None,
    );
}

/// Paints a parameter hint into `cx.rect`: the tooltip's box and shadow, the signature with
/// the current argument bold, and the `1 of 3` overload counter.
pub(crate) fn paint_hint(
    cx: &mut PaintCx<'_>,
    signatures: &[Signature],
    selected: usize,
    argument: usize,
    counter: &str,
) {
    let rect = cx.rect;
    let shadow = cx.metrics().tooltip_shadow.max(0);
    if shadow > 0 {
        // The measured tooltip/menu ramp: 113, 84, 43, 14, 3 over white.
        let alphas = [113u8, 84, 43, 14, 3];
        for d in 0..shadow {
            let alpha = alphas[(d as usize).min(alphas.len() - 1)];
            let color = Color::new(0, 0, 0, alpha);
            cx.list().fill_rect(
                Rect::new(rect.right() + d, rect.y + shadow, 1, rect.height),
                color,
            );
            cx.list().fill_rect(
                Rect::new(rect.x + shadow, rect.bottom() + d, rect.width - shadow, 1),
                color,
            );
        }
    }
    let scheme = cx.scheme;
    let themed = cx.nine_slice_named("ToolTip.Background.Normal", rect);
    if !themed {
        cx.list().fill_rect(rect, scheme.info_background);
        cx.frame_rect(rect, scheme.window_frame);
    }
    let Some(signature) = signatures.get(selected) else {
        return;
    };
    let style = cx.ui_style();
    let color = cx.text_color_named("ToolTip.Background.Normal", scheme.info_text);
    let bold = TextStyle {
        bold: true,
        ..style
    };
    let mut x = rect.x + 3;
    let y = rect.y + 2;
    x += cx.text(Point::new(x, y), &signature.name, color, bold, None);
    x += cx.text(Point::new(x, y), "(", color, style, None);
    for (index, parameter) in signature.parameters.iter().enumerate() {
        if index > 0 {
            x += cx.text(Point::new(x, y), ", ", color, style, None);
        }
        let style = if index == argument { bold } else { style };
        x += cx.text(Point::new(x, y), parameter, color, style, None);
    }
    cx.text(Point::new(x, y), ")", color, style, None);
    if let Some(doc) = &signature.doc {
        let doc_color = if themed {
            cx.text_color_named("ToolTip.Background.Normal", scheme.gray_text)
        } else {
            scheme.gray_text
        };
        cx.text(
            Point::new(rect.x + 3, y + cx.measure("Ag", style).height + 1),
            doc,
            doc_color,
            style,
            None,
        );
    }
    if !counter.is_empty() {
        let width = cx.measure(counter, style).width;
        let color = if themed {
            cx.text_color_named("ToolTip.Background.Normal", scheme.gray_text)
        } else {
            scheme.gray_text
        };
        cx.text(
            Point::new(rect.right() - 3 - width, y),
            counter,
            color,
            style,
            None,
        );
    }
}
