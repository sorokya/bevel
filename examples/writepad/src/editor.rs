//! The word processor's document model, line layout, caret hit testing and drawing.
//!
//! A paragraph is a list of styled characters plus its own alignment, indents, bullet style
//! and tab stops. Runs are grouped for drawing only; editing works on characters, so split
//! and join never have to repair a run table. Layout is computed once per width and replayed
//! into the page [`Canvas`](bevel::Canvas), like the help viewer's topic renderer.

use bevel::{Color, Drawing, Font, Point, Rect, theme::classic::Scheme};

/// The ruler strip, measured from the XP capture: 19 px high, one inch every 96 px and an
/// eighth-inch tick every 12 px.
pub const RULER_HEIGHT: i32 = 19;
/// The page's sunken frame, two pixels like an edit control's border.
pub const PAGE_BORDER: i32 = 2;
/// The page's left and right text margins: 14 px, so the ruler's 0 and the text's left
/// edge sit 19 px into the window, as in the XP capture.
pub const MARGIN: i32 = 14;
/// The top text margin inside the page.
pub const TOP_MARGIN: i32 = 24;
/// Logical pixels in an inch at 96 DPI.
pub const INCH: i32 = 96;
/// One eighth of an inch: the ruler's small tick spacing.
pub const EIGHTH: i32 = 12;

/// The four fixed document faces the demo registers. Index 0 is the app's default UI face.
pub const FACE_UI: u8 = 0;
pub const FACE_XP: u8 = 1;
pub const FACE_CAPTION: u8 = 2;
pub const FACE_MONO: u8 = 3;

/// A paragraph's horizontal alignment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

impl Align {
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
        }
    }
}

/// A paragraph's bullet style.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Bullet {
    #[default]
    None,
    Round,
    Square,
    Arrow,
}

impl Bullet {
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Round => "Round bullet",
            Self::Square => "Square bullet",
            Self::Arrow => "Arrow bullet",
        }
    }
}

/// One run's formatting. `face` indexes the app's registered [`Face`] list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub face: u8,
    pub size: u16,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Color,
}

impl Style {
    pub fn new(face: u8, size: u16) -> Self {
        Self {
            face,
            size,
            bold: false,
            italic: false,
            underline: false,
            color: Color::rgb(0x000000),
        }
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    pub fn underline(mut self) -> Self {
        self.underline = true;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
}

/// A caret position: `c` characters into paragraph `p`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub p: usize,
    pub c: usize,
}

impl Pos {
    pub fn new(p: usize, c: usize) -> Self {
        Self { p, c }
    }
}

/// A selection with a fixed anchor and a moving caret.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Pos,
    pub caret: Pos,
}

impl Selection {
    pub fn caret(pos: Pos) -> Self {
        Self {
            anchor: pos,
            caret: pos,
        }
    }

    pub fn range(anchor: Pos, caret: Pos) -> Self {
        Self { anchor, caret }
    }

    pub fn ordered(self) -> (Pos, Pos) {
        if self.anchor <= self.caret {
            (self.anchor, self.caret)
        } else {
            (self.caret, self.anchor)
        }
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.caret
    }
}

/// One styled character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    ch: char,
    style: Style,
}

/// One paragraph: its characters and paragraph-level formatting.
#[derive(Debug, Clone)]
pub struct Paragraph {
    cells: Vec<Cell>,
    pub align: Align,
    pub left: i32,
    pub right: i32,
    pub first: i32,
    pub bullet: Bullet,
    /// Tab stops in pixels from the paragraph's left indent, ascending.
    pub tabs: Vec<i32>,
}

impl Paragraph {
    fn empty(_style: Style) -> Self {
        Self {
            cells: Vec::new(),
            align: Align::Left,
            left: 0,
            right: 0,
            first: 0,
            bullet: Bullet::None,
            tabs: Vec::new(),
        }
    }

    pub fn text(&self) -> String {
        self.cells.iter().map(|cell| cell.ch).collect()
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    fn style_at(&self, index: usize) -> Option<Style> {
        self.cells.get(index).map(|cell| cell.style)
    }
}

/// A whole document.
#[derive(Debug, Clone)]
pub struct Document {
    pub paras: Vec<Paragraph>,
    pub default: Style,
}

impl Document {
    pub fn new(default: Style) -> Self {
        Self {
            paras: vec![Paragraph::empty(default)],
            default,
        }
    }

    /// All text with one newline per paragraph boundary.
    pub fn plain(&self) -> String {
        let mut text = String::new();
        for (index, paragraph) in self.paras.iter().enumerate() {
            if index > 0 {
                text.push('\n');
            }
            text.push_str(&paragraph.text());
        }
        text
    }

    pub fn flat_index(&self, pos: Pos) -> usize {
        let mut index = 0;
        for paragraph in &self.paras[..pos.p.min(self.paras.len())] {
            index += paragraph.len() + 1;
        }
        index + pos.c
    }

    pub fn pos_at_flat(&self, mut index: usize) -> Pos {
        for (p, paragraph) in self.paras.iter().enumerate() {
            if index <= paragraph.len() {
                return Pos::new(p, index);
            }
            index -= paragraph.len() + 1;
        }
        let p = self.paras.len() - 1;
        Pos::new(p, self.paras[p].len())
    }

    pub fn clamp(&self, pos: Pos) -> Pos {
        let p = pos.p.min(self.paras.len() - 1);
        Pos::new(p, pos.c.min(self.paras[p].len()))
    }

    /// The style at a caret: the character before it, then after it, then the default.
    pub fn style_at(&self, pos: Pos) -> Style {
        let pos = self.clamp(pos);
        let paragraph = &self.paras[pos.p];
        if pos.c > 0
            && let Some(style) = paragraph.style_at(pos.c - 1)
        {
            return style;
        }
        paragraph.style_at(pos.c).unwrap_or(self.default)
    }

    /// Inserts `text` at `at` with `style`; newlines split paragraphs and copy formatting.
    pub fn insert_text(&mut self, at: Pos, text: &str, style: Style) -> Pos {
        let at = self.clamp(at);
        let mut p = at.p;
        let mut c = at.c;
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                let tail = self.paras[p].cells.split_off(c);
                let next = Paragraph {
                    cells: tail,
                    align: self.paras[p].align,
                    left: self.paras[p].left,
                    right: self.paras[p].right,
                    first: self.paras[p].first,
                    bullet: self.paras[p].bullet,
                    tabs: self.paras[p].tabs.clone(),
                };
                self.paras.insert(p + 1, next);
                p += 1;
                c = 0;
            }
            let cells: Vec<Cell> = line.chars().map(|ch| Cell { ch, style }).collect();
            let count = cells.len();
            self.paras[p].cells.splice(c..c, cells);
            c += count;
        }
        Pos::new(p, c)
    }

    /// Deletes every character between `from` and `to`, joining paragraphs at the ends.
    pub fn delete(&mut self, from: Pos, to: Pos) {
        let (a, b) = if from <= to { (from, to) } else { (to, from) };
        let a = self.clamp(a);
        let b = self.clamp(b);
        if a == b {
            return;
        }
        if a.p == b.p {
            let end = b.c.min(self.paras[a.p].len());
            self.paras[a.p].cells.drain(a.c..end);
            return;
        }
        let b_len = self.paras[b.p].len();
        let tail: Vec<Cell> = self.paras[b.p].cells[b.c.min(b_len)..].to_vec();
        let a_len = self.paras[a.p].len();
        self.paras[a.p].cells.truncate(a.c.min(a_len));
        self.paras[a.p].cells.extend(tail);
        self.paras.drain(a.p + 1..=b.p);
    }

    /// Runs `f` over every character touched by `range`.
    pub fn style_range(&mut self, range: Selection, mut f: impl FnMut(&mut Style)) {
        let (a, b) = range.ordered();
        let a = self.clamp(a);
        let b = self.clamp(b);
        for (offset, paragraph) in self.paras[a.p..=b.p].iter_mut().enumerate() {
            let p = a.p + offset;
            let start = if p == a.p { a.c } else { 0 };
            let end = if p == b.p { b.c } else { paragraph.len() };
            let end = end.min(paragraph.len());
            for cell in &mut paragraph.cells[start..end] {
                f(&mut cell.style);
            }
        }
    }

    /// The paragraph indices a selection touches (one when empty).
    pub fn paragraph_range(&self, sel: Selection) -> std::ops::RangeInclusive<usize> {
        let (a, b) = sel.ordered();
        self.clamp(a).p..=self.clamp(b).p
    }

    pub fn selected_text(&self, sel: Selection) -> String {
        let (a, b) = sel.ordered();
        if a == b {
            return String::new();
        }
        let mut text = String::new();
        for p in a.p..=b.p {
            let start = if p == a.p { a.c } else { 0 };
            let end = if p == b.p { b.c } else { self.paras[p].len() };
            if p > a.p {
                text.push('\n');
            }
            text.extend(
                self.paras[p].cells[start..end.min(self.paras[p].len())]
                    .iter()
                    .map(|cell| cell.ch),
            );
        }
        text
    }

    /// Replaces `range` with `text`; used by Replace.
    pub fn replace(&mut self, range: Selection, text: &str, style: Style) -> Pos {
        let (a, b) = range.ordered();
        self.delete(a, b);
        self.insert_text(a, text, style)
    }

    /// Adds a paragraph to the sample builder.
    pub fn push(&mut self, paragraph: Paragraph) -> &mut Paragraph {
        if self.paras.len() == 1 && self.paras[0].is_empty() {
            self.paras.clear();
        }
        self.paras.push(paragraph);
        self.paras.last_mut().expect("a paragraph was just pushed")
    }

    /// Builds a sample paragraph.
    pub fn paragraph(text: &str, style: Style) -> Paragraph {
        Paragraph {
            cells: text.chars().map(|ch| Cell { ch, style }).collect(),
            align: Align::Left,
            left: 0,
            right: 0,
            first: 0,
            bullet: Bullet::None,
            tabs: Vec::new(),
        }
    }

    /// Applies `style` to a character range of a builder paragraph.
    pub fn style_part(paragraph: &mut Paragraph, from: usize, to: usize, style: Style) {
        let len = paragraph.cells.len();
        for cell in &mut paragraph.cells[from..to.min(len)] {
            cell.style = style;
        }
    }
}

/// One drawing run on a laid-out line.
#[derive(Debug, Clone)]
pub struct Run {
    pub text: String,
    pub x: i32,
    pub width: i32,
    pub height: i32,
    pub style: Style,
    /// Character offsets in the paragraph, `[start, end)`.
    pub start: usize,
    pub end: usize,
    /// x offsets of the run's character boundaries, relative to `x`, length `end-start+1`.
    pub boundaries: Vec<i32>,
}

/// One laid-out line.
#[derive(Debug, Clone)]
pub struct Line {
    pub y: i32,
    pub height: i32,
    pub p: usize,
    pub start: usize,
    pub end: usize,
    pub runs: Vec<Run>,
    /// Where the line's content begins (after the first-line indent).
    pub x: i32,
}

/// The laid-out document for one width.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub lines: Vec<Line>,
}

impl Layout {
    pub fn line_for(&self, pos: Pos) -> Option<usize> {
        let mut found = None;
        for (index, line) in self.lines.iter().enumerate() {
            if line.p == pos.p && pos.c >= line.start && pos.c <= line.end {
                found = Some(index);
            }
        }
        found.or_else(|| {
            self.lines
                .iter()
                .rposition(|line| line.p == pos.p)
                .or_else(|| self.lines.len().checked_sub(1))
        })
    }

    /// The x of a caret at `pos` on `line`.
    pub fn x_at(&self, line: usize, pos: Pos) -> i32 {
        let Some(info) = self.lines.get(line) else {
            return 0;
        };
        if pos.c <= info.start {
            return info.x;
        }
        for run in &info.runs {
            if pos.c <= run.start {
                return run.x;
            }
            if pos.c <= run.end {
                let offset = pos.c - run.start;
                return run.x + run.boundaries.get(offset).copied().unwrap_or(run.width);
            }
        }
        info.runs.last().map_or(info.x, |run| run.x + run.width)
    }

    /// The caret position nearest `point` (canvas coordinates).
    pub fn hit(&self, point: Point) -> Pos {
        let Some(first) = self.lines.first() else {
            return Pos::default();
        };
        let line = self
            .lines
            .iter()
            .find(|line| point.y >= line.y && point.y < line.y + line.height)
            .or_else(|| {
                if point.y < first.y {
                    self.lines.first()
                } else {
                    self.lines.last()
                }
            })
            .unwrap_or(first);
        let mut best = Pos::new(line.p, line.start);
        let mut best_distance = (point.x - line.x).abs();
        for run in &line.runs {
            for (offset, advance) in run.boundaries.iter().enumerate() {
                let x = run.x + advance;
                let distance = (point.x - x).abs();
                if distance < best_distance {
                    best_distance = distance;
                    best = Pos::new(line.p, run.start + offset);
                }
            }
        }
        if point.x < line.x {
            return Pos::new(line.p, line.start);
        }
        if let Some(last) = line.runs.last()
            && point.x > last.x + last.width
        {
            return Pos::new(line.p, last.end);
        }
        best
    }
}

fn finish(
    line: &mut Line,
    y: &mut i32,
    result: &mut Layout,
    paragraph: &Paragraph,
    origin: i32,
    right_margin: i32,
    next_x: i32,
) {
    line.end = line.runs.last().map_or(paragraph.len(), |run| run.end);
    if line.runs.is_empty() {
        line.start = line.end;
    } else {
        line.start = line.runs[0].start;
    }
    line.height = line.height.max(1);
    let first = line.runs.first().map_or(line.x, |run| run.x);
    let end = line.runs.last().map_or(line.x, |run| run.x + run.width);
    let left = origin + paragraph.left;
    let right = right_margin - paragraph.right;
    let shift = match paragraph.align {
        Align::Left => 0,
        Align::Center => (left + right - first - end) / 2,
        Align::Right => right - end,
    };
    if shift != 0 {
        for run in &mut line.runs {
            run.x += shift;
        }
    }
    line.x = first + shift;
    line.y = *y;
    *y += line.height;
    let p = line.p;
    let finished = std::mem::replace(
        line,
        Line {
            y: *y,
            height: 0,
            p,
            start: 0,
            end: 0,
            runs: Vec::new(),
            x: next_x,
        },
    );
    result.lines.push(finished);
}

/// Lays a document out for `width` canvas pixels.
pub fn layout(
    doc: &Document,
    width: i32,
    measure: impl Fn(&Style, &str) -> i32,
    line_height: impl Fn(&Style) -> i32,
) -> Layout {
    let mut result = Layout {
        width,
        height: 0,
        lines: Vec::new(),
    };
    let origin = PAGE_BORDER + MARGIN;
    let right_margin = width - PAGE_BORDER - MARGIN;
    let mut y = PAGE_BORDER + TOP_MARGIN;

    for (p, paragraph) in doc.paras.iter().enumerate() {
        let content_x = origin + paragraph.left;
        let right = right_margin - paragraph.right;
        let mut x = content_x + paragraph.first;
        let mut line = Line {
            y,
            height: 0,
            p,
            start: 0,
            end: 0,
            runs: Vec::new(),
            x,
        };
        let mut pending: Vec<Cell> = Vec::new();
        let mut index = 0;
        while index < paragraph.cells.len() {
            let cell = paragraph.cells[index];
            if cell.ch == ' ' {
                pending.push(cell);
                index += 1;
                continue;
            }
            if cell.ch == '\t' {
                pending.clear();
                x = content_x + next_tab(paragraph, x - content_x);
                line.height = line.height.max(line_height(&cell.style) + 2);
                line.end = index + 1;
                index += 1;
                continue;
            }
            let word_start = index;
            let mut chunks: Vec<(Style, String)> = Vec::new();
            while index < paragraph.cells.len() {
                let cell = paragraph.cells[index];
                if cell.ch == ' ' || cell.ch == '\t' || cell.ch == '\n' {
                    break;
                }
                if let Some(last) = chunks.last_mut()
                    && last.0 == cell.style
                {
                    last.1.push(cell.ch);
                } else {
                    chunks.push((cell.style, cell.ch.to_string()));
                }
                index += 1;
            }
            let word_width: i32 = chunks
                .iter()
                .map(|(style, text)| measure(style, text))
                .sum();
            let spaces: String = pending.iter().map(|cell| cell.ch).collect();
            let spaces_width = pending
                .first()
                .map(|cell| measure(&cell.style, &spaces))
                .unwrap_or(0);
            if !line.runs.is_empty() && x + spaces_width + word_width > right {
                finish(
                    &mut line,
                    &mut y,
                    &mut result,
                    paragraph,
                    origin,
                    right_margin,
                    content_x,
                );
                x = content_x;
                pending.clear();
            }
            if !line.runs.is_empty() && !pending.is_empty() {
                let style = pending[0].style;
                let start = word_start.saturating_sub(pending.len());
                let width = measure(&style, &spaces);
                let height = line_height(&style) + 2;
                line.height = line.height.max(height);
                push_run(
                    &mut line,
                    style,
                    &spaces,
                    start,
                    word_start,
                    &mut x,
                    width,
                    line_height(&style),
                    boundaries(&style, &spaces, &measure, width),
                );
            }
            pending.clear();
            let mut offset = word_start;
            for (style, text) in chunks {
                let width = measure(&style, &text);
                let end = offset + text.chars().count();
                line.height = line.height.max(line_height(&style) + 2);
                push_run(
                    &mut line,
                    style,
                    &text,
                    offset,
                    end,
                    &mut x,
                    width,
                    line_height(&style),
                    boundaries(&style, &text, &measure, width),
                );
                offset = end;
            }
            line.end = index;
        }
        line.end = paragraph.len();
        if line.height == 0 {
            line.height = line_height(&doc.default) + 2;
        }
        finish(
            &mut line,
            &mut y,
            &mut result,
            paragraph,
            origin,
            right_margin,
            content_x,
        );
    }
    result.height = y + 8;
    result
}

#[allow(clippy::too_many_arguments)]
fn push_run(
    line: &mut Line,
    style: Style,
    text: &str,
    start: usize,
    end: usize,
    x: &mut i32,
    width: i32,
    height: i32,
    boundaries: Vec<i32>,
) {
    if let Some(last) = line.runs.last_mut()
        && last.style == style
        && last.end == start
    {
        let base = last.width;
        last.text.push_str(text);
        last.width += width;
        last.end = end;
        last.height = last.height.max(height);
        last.boundaries
            .extend(boundaries.into_iter().skip(1).map(|x| base + x));
    } else {
        line.runs.push(Run {
            text: text.to_owned(),
            x: *x,
            width,
            height,
            style,
            start,
            end,
            boundaries,
        });
    }
    *x += width;
}

fn boundaries(
    style: &Style,
    text: &str,
    measure: &impl Fn(&Style, &str) -> i32,
    width: i32,
) -> Vec<i32> {
    let mut out = Vec::with_capacity(text.chars().count() + 1);
    out.push(0);
    let mut prefix = String::new();
    for ch in text.chars() {
        prefix.push(ch);
        out.push(measure(style, &prefix));
    }
    if let Some(last) = out.last_mut() {
        *last = width;
    }
    out
}

fn next_tab(paragraph: &Paragraph, from: i32) -> i32 {
    if let Some(stop) = paragraph.tabs.iter().find(|stop| **stop > from) {
        return *stop;
    }
    let base = paragraph.tabs.last().copied().unwrap_or(0);
    let half = INCH / 2;
    let start = from.max(base);
    ((start / half) + 1) * half
}

/// Draws the ruler: a white 12 px strip across the writable width, single-dot eighth
/// ticks, short half-inch lines, inch numbers, the three indent markers and tab stops.
pub fn paint_ruler(
    d: &mut Drawing,
    width: i32,
    paragraph: &Paragraph,
    scheme: &Scheme,
    edge: (Color, Color),
) {
    let origin = PAGE_BORDER + MARGIN;
    let right = width - PAGE_BORDER - MARGIN;
    let strip_left = origin - 4;
    let strip_right = right + 4;
    let ink = Color::rgb(0x000000);
    d.fill_rect(Rect::new(0, 0, width, RULER_HEIGHT), scheme.button_face);
    d.fill_rect(Rect::new(0, 0, width, 1), edge.0);
    d.fill_rect(
        Rect::new(strip_left, 2, strip_right - strip_left, 12),
        scheme.window,
    );
    d.line(Point::new(strip_left, 2), Point::new(strip_right, 2), ink);

    for x in (origin..right).step_by(EIGHTH as usize) {
        let tick = (x - origin) / EIGHTH;
        if tick % 8 == 0 {
            d.text(Point::new(x - 2, 3), (tick / 8).to_string(), ink);
        } else if tick % 4 == 0 {
            d.line(Point::new(x, 6), Point::new(x, 10), ink);
        } else {
            d.fill_rect(Rect::new(x, 8, 1, 2), ink);
        }
    }
    // The narrow band below the scale has a short mark at each half inch.
    for x in (origin..right).step_by((2 * EIGHTH) as usize) {
        let tick = (x - origin) / EIGHTH;
        if tick % 4 == 0 {
            d.fill_rect(Rect::new(x, 14, 1, 2), scheme.button_highlight);
        }
    }
    for stop in &paragraph.tabs {
        let x = origin + stop;
        if x < right {
            d.line(Point::new(x, 13), Point::new(x, 17), ink);
            d.line(Point::new(x, 17), Point::new(x + 3, 17), ink);
        }
    }

    let left = origin + paragraph.left;
    let first = left + paragraph.first;
    let right_marker = right - paragraph.right;
    marker(d, first, true, ink, scheme.button_face);
    marker(d, left, false, ink, scheme.button_face);
    marker(d, right_marker, false, ink, scheme.button_face);
}

/// A downward first-line marker or an upward left/right marker; at zero indent they meet
/// as the capture's hourglass.
fn marker(d: &mut Drawing, x: i32, down: bool, ink: Color, face: Color) {
    for row in 0..9 {
        let half = (8 - row) / 2;
        let y = if down { row } else { RULER_HEIGHT - 1 - row };
        d.fill_rect(Rect::new(x - half, y, half * 2 + 1, 1), face);
        d.line(Point::new(x - half, y), Point::new(x - half, y), ink);
        d.line(Point::new(x + half, y), Point::new(x + half, y), ink);
    }
    let (top, bottom) = if down {
        (0, 8)
    } else {
        (RULER_HEIGHT - 1, RULER_HEIGHT - 9)
    };
    d.line(Point::new(x - 4, top), Point::new(x, bottom), ink);
    d.line(Point::new(x + 4, top), Point::new(x, bottom), ink);
}

/// What the pointer picked on the ruler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulerHit {
    First,
    Left,
    Right,
    Tab(i32),
}

/// Picks an indent marker within six pixels, or the nearest eighth-inch tab stop.
pub fn ruler_hit(point: Point, paragraph: &Paragraph, width: i32) -> RulerHit {
    let origin = PAGE_BORDER + MARGIN;
    let right = width - PAGE_BORDER - MARGIN;
    let left = origin + paragraph.left;
    let first = left + paragraph.first;
    let right_marker = right - paragraph.right;
    if (point.x - right_marker).abs() <= 6 {
        return RulerHit::Right;
    }
    if (point.x - first).abs() <= 6 && point.y <= RULER_HEIGHT / 2 {
        return RulerHit::First;
    }
    if (point.x - left).abs() <= 5 {
        return RulerHit::Left;
    }
    RulerHit::Tab((point.x - origin).max(0) / EIGHTH * EIGHTH)
}

/// Draws the sunken page, its white paper and every laid-out line.
#[allow(clippy::too_many_arguments)]
pub fn paint_document(
    d: &mut Drawing,
    layout: &Layout,
    doc: &Document,
    faces: &[Face],
    scheme: &Scheme,
    selection: Selection,
    caret: Pos,
    show_caret: bool,
    height: i32,
    edge: (Color, Color, Color),
) {
    let width = layout.width;
    let height = height.max(layout.height + PAGE_BORDER);
    d.fill_rect(Rect::new(0, 0, width, height), scheme.button_face);
    d.fill_rect(
        Rect::new(
            PAGE_BORDER,
            PAGE_BORDER,
            width - 2 * PAGE_BORDER,
            height - 2 * PAGE_BORDER,
        ),
        scheme.window,
    );
    // The captured document view's client edge: a light outer row/column and a dark inner
    // one at the top and left, and one highlight row along the bottom.
    d.fill_rect(Rect::new(0, 0, width, 1), edge.0);
    d.fill_rect(Rect::new(0, 1, width, 1), edge.1);
    d.fill_rect(Rect::new(0, 0, 1, height), edge.0);
    d.fill_rect(Rect::new(1, 0, 1, height), edge.1);
    d.fill_rect(Rect::new(0, height - 1, width, 1), edge.2);

    let (from, to) = selection.ordered();
    for line in &layout.lines {
        let paragraph = &doc.paras[line.p];
        if paragraph.bullet != Bullet::None && !line.runs.is_empty() {
            let x = PAGE_BORDER + MARGIN + paragraph.left - 14;
            let y = line.y + line.height / 2;
            match paragraph.bullet {
                Bullet::Round => {
                    for (dx, dy) in [(-1, 0), (0, -1), (0, 0), (0, 1), (1, 0)] {
                        d.pixel(Point::new(x + dx, y + dy), scheme.window_text);
                    }
                }
                Bullet::Square => {
                    d.fill_rect(Rect::new(x - 2, y - 2, 4, 4), scheme.window_text);
                }
                Bullet::Arrow => {
                    d.fill_rect(Rect::new(x - 3, y, 5, 1), scheme.window_text);
                    d.fill_rect(Rect::new(x - 1, y - 2, 1, 5), scheme.window_text);
                }
                Bullet::None => {}
            }
        }
        for run in &line.runs {
            if run.text.is_empty() {
                continue;
            }
            let style = run.style;
            let start = if line.p == from.p {
                run.start.max(from.c)
            } else if line.p > from.p {
                run.start
            } else {
                run.end
            };
            let end = if line.p == to.p {
                run.end.min(to.c)
            } else if line.p < to.p {
                run.end
            } else {
                run.start
            };
            let selected = line.p >= from.p && line.p <= to.p && start < end;
            if selected {
                let from_x = run.boundaries.get(start - run.start).copied().unwrap_or(0);
                let to_x = run
                    .boundaries
                    .get(end - run.start)
                    .copied()
                    .unwrap_or(run.width);
                d.fill_rect(
                    Rect::new(
                        run.x + from_x,
                        line.y,
                        (to_x - from_x).max(1),
                        line.height.saturating_sub(2),
                    ),
                    scheme.highlight,
                );
            }
            let fully = selected && start == run.start && end == run.end;
            let color = if fully {
                scheme.highlight_text
            } else {
                style.color
            };
            let height = run.height.max(1);
            let y = line.y + (line.height - height).max(0) - 1;
            let font = &faces
                .get(style.face as usize)
                .or_else(|| faces.first())
                .expect("the app registers at least one face")
                .font;
            if style.italic {
                let third = (height / 3).max(1);
                for (band, shift) in [(0, 2), (third, 1), (third * 2, 0)] {
                    let clip_height = if band == third * 2 {
                        (height - band).max(1)
                    } else {
                        third
                    };
                    d.push_clip(Rect::new(run.x - 2, y + band, run.width + 5, clip_height));
                    d.text_with(
                        Point::new(run.x + shift, y),
                        &run.text,
                        color,
                        font,
                        style.size,
                        style.bold,
                    );
                    d.pop_clip();
                }
            } else {
                d.text_with(
                    Point::new(run.x, y),
                    &run.text,
                    color,
                    font,
                    style.size,
                    style.bold,
                );
            }
            if style.underline {
                d.line(
                    Point::new(run.x, y + height - 2),
                    Point::new(run.x + run.width, y + height - 2),
                    color,
                );
            }
        }
    }

    if show_caret
        && selection.is_empty()
        && let Some(index) = layout.line_for(caret)
    {
        let x = layout.x_at(index, caret);
        let info = &layout.lines[index];
        d.fill_rect(
            Rect::new(x, info.y, 1, info.height.saturating_sub(2)),
            scheme.window_text,
        );
    }
}

/// A registered face: the name the Font dialog and the format bar show, and its strike.
#[derive(Debug, Clone)]
pub struct Face {
    pub name: String,
    pub font: Font,
}
