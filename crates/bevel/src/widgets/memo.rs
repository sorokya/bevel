//! The multiline edit box (Win32 `ES_MULTILINE`, VCL's `TMemo`).

use std::cell::{Cell, RefCell, RefMut};

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    paint::PaintCx,
    scroll::{Orientation, SIZE as BAR, Scroll},
    text::{Font, TextStyle, measure},
    theme::{Edge, PartMargins},
    widget::{
        Accessible, Base, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

use super::edit::{EditText, Motion};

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

/// Makes input text use `\n` line breaks: `\r\n` and a lone `\r` become `\n`.
fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// A styled range of a line from a [`Memo`]'s highlighter, in character offsets within the
/// line (the text a [`Memo::highlighter`] callback receives).
///
/// A span replaces the text colour and/or weight of the characters it covers; characters
/// outside every span keep the memo's normal text style. Spans may overlap, in which case a
/// later span wins. Invalid or empty ranges are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// First character, zero-based.
    pub start: usize,
    /// One past the last character.
    pub end: usize,
    /// The text colour, or `None` to keep the memo's normal colour.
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

/// The highlighter's cached spans, one entry per logical line. Cleared when the text changes;
/// lines that have scrolled into view are computed lazily and kept until the next edit.
#[derive(Default)]
struct HighlightCache {
    lines: Vec<Option<Vec<Span>>>,
}

/// The colour and weight a memo draws one run of text with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RunStyle {
    color: Color,
    bold: bool,
}

/// One display line: a range of characters, and the x of each caret position in it.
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

/// The wrapped (or unwrapped) text of a memo at one width.
#[derive(Debug, Clone)]
struct Layout {
    /// The text's characters, for slicing display lines without re-iterating the string.
    chars: Vec<char>,
    lines: Vec<VisualLine>,
    /// The logical lines' character ranges, without their `\n`, for the highlighter.
    logical: Vec<(usize, usize)>,
    line_height: i32,
    /// The widest display line, for horizontal scrolling.
    max_width: i32,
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

/// The width of a space, and the width of one tab stop.
fn tab_width(font: Option<&Font>, style: TextStyle) -> i32 {
    (measure(font, " ", style).width.max(1)) * TAB_STOPS
}

/// The caret x positions in `chars`, starting at 0. Tabs advance to the next stop.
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

/// Greedy word wrap: breaks after the last space that fits, and splits a word wider than the
/// line. The ranges cover every character exactly once; a space at a break stays at the end
/// of the earlier line.
fn wrap_ranges(
    chars: &[char],
    width: i32,
    tab: i32,
    font: Option<&Font>,
    style: TextStyle,
) -> Vec<(usize, usize)> {
    let width = width.max(1);
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let mut x = 0;
        let mut end = start;
        let mut last_space = None;
        while end < chars.len() {
            let next = advance(chars[end], x, tab, font, style);
            if next > width && end > start {
                break;
            }
            x = next;
            end += 1;
            if chars[end - 1] == ' ' {
                last_space = Some(end);
            }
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
    fn new(text: &str, width: i32, word_wrap: bool, font: Option<&Font>, style: TextStyle) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let tab = tab_width(font, style);
        let mut lines = Vec::new();
        let mut logical = Vec::new();
        let mut logical_start = 0;
        for (index, &c) in chars.iter().enumerate() {
            if c == '\n' {
                logical.push((logical_start, index));
                Self::push_line(
                    &mut lines,
                    &chars,
                    logical_start,
                    index,
                    logical.len() - 1,
                    width,
                    word_wrap,
                    tab,
                    font,
                    style,
                );
                logical_start = index + 1;
            }
        }
        logical.push((logical_start, chars.len()));
        Self::push_line(
            &mut lines,
            &chars,
            logical_start,
            chars.len(),
            logical.len() - 1,
            width,
            word_wrap,
            tab,
            font,
            style,
        );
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
            line_height: measure(font, "", style).height.max(1),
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
    ) {
        if !word_wrap || end <= start {
            let xs = line_xs(&chars[start..end], tab, font, style);
            lines.push(VisualLine {
                start,
                end,
                logical,
                xs,
            });
            return;
        }
        for (from, to) in wrap_ranges(&chars[start..end], width, tab, font, style) {
            let xs = line_xs(&chars[start + from..start + to], tab, font, style);
            lines.push(VisualLine {
                start: start + from,
                end: start + to,
                logical,
                xs,
            });
        }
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

/// Draws characters `from..to` of `line` at their layout positions, in `spans`' colours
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
        if layout.chars[start] == '\t' {
            start += 1;
            continue;
        }
        let current = run_style(start);
        let mut end = start + 1;
        while end < to && layout.chars[end] != '\t' && run_style(end) == current {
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

/// How the field's content is inset: themed part margins, or Classic's 2 px border plus 1 px
/// text margin. Kept from the last paint so input can compute the text area before the next
/// frame is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ContentStyle {
    margins: PartMargins,
    inset_text: bool,
}

impl ContentStyle {
    fn classic() -> Self {
        Self {
            margins: PartMargins::all(BORDER),
            inset_text: true,
        }
    }
}

/// The rectangles a memo paints and hit-tests: the text area and the bars, all relative to
/// the widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    rect: Rect,
    text: Rect,
    vbar: Option<Rect>,
    hbar: Option<Rect>,
}

impl Frame {
    fn new(
        size: Size,
        content: Rect,
        scroll_bars: ScrollBars,
        word_wrap: bool,
        inset_text: bool,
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
        let vbar = vertical.then(|| {
            Rect::new(
                (content.right() - BAR).max(content.x),
                content.y,
                BAR.min(content.width.max(1)),
                content.height.max(1),
            )
        });
        if vertical {
            body.width -= BAR;
        }
        let hbar = horizontal.then(|| {
            Rect::new(
                content.x,
                (content.bottom() - BAR).max(content.y),
                body.width.max(1),
                BAR.min(content.height.max(1)),
            )
        });
        if horizontal {
            body.height -= BAR;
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
            text,
            vbar,
            hbar,
        }
    }

    fn styled(size: Size, style: ContentStyle, scroll_bars: ScrollBars, word_wrap: bool) -> Self {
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
        )
    }

    fn classic(size: Size, scroll_bars: ScrollBars, word_wrap: bool) -> Self {
        Self::styled(size, ContentStyle::classic(), scroll_bars, word_wrap)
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
    /// The left button is down: dragging extends the selection.
    selecting: bool,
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
    /// Optional per-line syntax highlighting, called once per logical line when it is first
    /// painted after an edit.
    highlighter: Option<Highlighter>,
    highlight: RefCell<HighlightCache>,
}

impl<M> std::fmt::Debug for Memo<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Memo")
            .field("base", &self.base)
            .field("text", &self.text.text())
            .field("read_only", &self.read_only)
            .field("word_wrap", &self.word_wrap)
            .field("scroll_bars", &self.scroll_bars)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> Memo<M> {
    /// An empty memo with word wrap on, no bars and a 185×89 box (VCL's `TMemo` default
    /// size; its scroll bars default to `ssNone`).
    pub fn new(text: impl Into<String>) -> Self {
        let text: String = text.into();
        let mut text = EditText::new(&normalize(&text));
        // Win32's WM_SETTEXT leaves the caret at the start; Edit puts it at the end.
        text.set_caret(0, false);
        let frame = Frame::classic(Size::new(185, 89), ScrollBars::None, true);
        let mut hscroll = Scroll::new(Orientation::Horizontal);
        hscroll.line = 8;
        Self {
            base: Base::with_size(185, 89),
            text,
            read_only: false,
            word_wrap: true,
            scroll_bars: ScrollBars::None,
            max_length: 0,
            want_tab: false,
            want_return: true,
            on_change: None,
            on_scroll: None,
            selecting: false,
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
            highlighter: None,
            highlight: RefCell::new(HighlightCache::default()),
        }
    }

    common_widget_methods!();

    /// Breaks lines at spaces to fit the width. On by default, as VCL's `TMemo.WordWrap`.
    /// With wrap on, a horizontal scroll bar is not shown and is not used.
    pub fn word_wrap(mut self, word_wrap: bool) -> Self {
        self.word_wrap = word_wrap;
        self
    }

    /// Which scroll bars to show (VCL's `TMemo.ScrollBars`).
    pub fn scroll_bars(mut self, scroll_bars: ScrollBars) -> Self {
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

    /// Whether Tab inserts a tab (VCL's `TMemo.WantTabs`). Off by default: Tab moves the
    /// focus. Shift+Tab still moves the focus.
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

    /// Sends `message()` after a user action scrolls the text (a key that moves the caret
    /// out of view, the wheel, or a scroll bar). Read [`first_visible_line`](Self::first_visible_line)
    /// and [`line_height`](Self::line_height) in `update` to redraw a gutter or ruler.
    pub fn on_scroll(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_scroll = Some(Box::new(message));
        self
    }

    /// Colours the text line by line. `highlight` is called with one logical line (without
    /// its `\n`) and fills `spans` with the styled character ranges it wants; one colour or
    /// weight per range. The result is cached per line and recomputed only for lines that
    /// scroll into view after the text changes, so it is not called per frame and needs no
    /// per-frame allocation while the text is unchanged.
    ///
    /// This is the minimal editor hook behind Bevel Studio's C++ colouring: the app decides
    /// the tokens, colours and weights. Spans are character offsets within the line. Word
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

    /// The lines, without their `\n`. An empty memo has one empty line.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.text().split('\n')
    }

    /// Replaces the text without sending a message, clears the undo step and puts the caret
    /// at the start. `\r\n` is normalized to `\n`.
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text: String = text.into();
        self.text.set_text(&normalize(&text));
        self.text.set_caret(0, false);
        self.sticky = None;
        self.preedit.clear();
        self.caret_dirty.set(true);
        self.highlight.get_mut().lines.clear();
    }

    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    pub fn set_word_wrap(&mut self, word_wrap: bool) {
        self.word_wrap = word_wrap;
        if word_wrap {
            let mut hscroll = Scroll::new(Orientation::Horizontal);
            hscroll.line = 8;
            self.hscroll.set(hscroll);
        }
        self.caret_dirty.set(true);
    }

    pub fn word_wrap_on(&self) -> bool {
        self.word_wrap
    }

    pub fn set_scroll_bars(&mut self, scroll_bars: ScrollBars) {
        self.scroll_bars = scroll_bars;
        self.caret_dirty.set(true);
    }

    pub fn scroll_bars_value(&self) -> ScrollBars {
        self.scroll_bars
    }

    pub fn set_max_length(&mut self, max_length: usize) {
        self.max_length = max_length;
    }

    pub fn set_want_tab(&mut self, want_tab: bool) {
        self.want_tab = want_tab;
    }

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

    /// Moves the caret to `index` without sending a message.
    pub fn set_caret(&mut self, index: usize) {
        self.text.set_caret(index, false);
        self.sticky = None;
        self.caret_dirty.set(true);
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
    pub fn select(&mut self, start: usize, end: usize) {
        self.text.select(start, end);
        self.sticky = None;
        self.caret_dirty.set(true);
    }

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

    fn changed(&self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_change {
            cx.emit(message(self.text.text().to_owned()));
        }
        self.highlight.borrow_mut().lines.clear();
        self.caret_dirty.set(true);
        cx.request_redraw();
    }

    fn notify_scroll(&self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_scroll {
            cx.emit(message());
        }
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
        let mut layout = Layout::new(self.text.text(), width, self.word_wrap, font, style);
        if let Some(pitch) = self.line_pitch {
            layout.line_height = pitch.max(1);
        }
        layout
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

    fn insert_user(&mut self, text: &str, typing: bool, cx: &mut EventCx<'_, M>) {
        if self.read_only {
            return;
        }
        if self.text.insert(text, self.max_length, typing) {
            self.sticky = None;
            self.changed(cx);
            self.reveal_now(cx.font, cx.style, cx);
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
        let mac_line = cfg!(target_os = "macos") && m.logo;
        let before = (self.text.caret(), self.text.selection());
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
            Key::Insert if m.ctrl => self.copy(cx),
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
                self.insert_user("\n", false, cx);
            }
            Key::Tab
                if self.want_tab && !m.shift && !m.ctrl && !m.alt && !m.logo && !self.read_only =>
            {
                self.insert_user("\t", false, cx);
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
        cx.request_redraw();
        true
    }

    /// Paints the text, its selection and the composition text, then the bars and caret.
    fn paint_text(&self, cx: &mut PaintCx<'_>, layout: &Layout) {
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

        cx.list().push_clip(frame.text.translate(origin));
        for (index, line) in layout.lines.iter().enumerate().take(last).skip(first) {
            let y = frame.text.y + (index as i32 - pos) * line_height;
            let origin_line = Point::new(origin.x + frame.text.x - scroll_x, origin.y + y);
            let spans = self.highlight_spans(layout, line.logical);
            let spans = spans.as_deref();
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

            if show_selection {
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
        }

        let caret = Rect::new(
            frame.text.x - scroll_x + caret_x + preedit_width,
            frame.text.y + (caret_line as i32 - pos) * line_height,
            1,
            line_height,
        );
        self.caret_rect.set(Some(caret));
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

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            arrows: true,
            chars: true,
            all_keys: false,
            enter: self.want_return && !self.read_only,
            tabs: self.want_tab && !self.read_only,
        }
    }

    fn caret(&self) -> Option<Rect> {
        self.caret_rect.get()
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        let frame = self.frame.get();
        let over_bar = frame.vbar.is_some_and(|bar| bar.contains(point))
            || frame.hbar.is_some_and(|bar| bar.contains(point));
        if over_bar {
            crate::widget::Cursor::Arrow
        } else {
            crate::widget::Cursor::Text
        }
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
            }
        } else {
            // Disabled and read-only boxes get the face color (`WM_CTLCOLORSTATIC`).
            let background = if enabled && !self.read_only {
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
        if self.frame.get().rect.size() != rect.size() {
            self.frame.set(Frame::styled(
                rect.size(),
                style,
                self.scroll_bars,
                self.word_wrap,
            ));
        }
        if self.frame.get() != before {
            self.caret_dirty.set(true);
        }
        let frame = self.frame.get();
        let layout = self.sync_scrolls(cx.text.font, cx.ui_style());
        if self.caret_dirty.get() {
            self.ensure_caret_visible(&layout, cx.text.font, cx.ui_style());
            self.caret_dirty.set(false);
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
                self.selecting = true;
                self.sticky = None;
                let index = self.hit(point, cx.font, cx.style);
                match event.clicks {
                    2 => self.text.select_word_on_line(index),
                    3.. => self.text.select_all(),
                    _ => self.text.set_caret(index, event.shift),
                }
                self.reveal_now(cx.font, cx.style, cx);
                cx.request_redraw();
            }
            PointerKind::Move if self.selecting => {
                let index = self.hit(point, cx.font, cx.style);
                self.text.set_caret(index, true);
                self.sticky = None;
                self.reveal_now(cx.font, cx.style, cx);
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
        let text = normalize(text);
        if !text.is_empty() {
            self.insert_user(&text, true, cx);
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
        self.insert_user(&normalize(text), false, cx);
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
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

    fn mono() -> Font {
        Font::from_bytes(include_bytes!("../../../../assets/fonts/bevel-mono.bvf"))
            .expect("the bevel Mono strike")
    }

    fn mono_style() -> TextStyle {
        TextStyle {
            size: 10,
            ..TextStyle::default()
        }
    }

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
