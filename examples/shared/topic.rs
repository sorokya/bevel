//! The help viewers' small rich-text model: markup parsing, word wrapping and link hit
//! rectangles. Layout is computed once per pane width; painting replays the cached lines.
//!
//! Both the standalone help viewer and the workbench's topic tabs include this file. The
//! parser takes a resolver so each app maps `[[id|label]]` links to its own topic table
//! without this module knowing either catalogue.

use bevel::Rect;

/// One inline run's appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Normal,
    Bold,
    Italic,
    /// Inline code: the UI face with a tinted background (block code uses a mono memo).
    Code,
    Link(&'static str),
}

/// A run of text with one style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inline {
    pub text: String,
    pub style: Style,
}

/// One block of a topic body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Subheading(Vec<Inline>),
    Paragraph(Vec<Inline>),
    Bullet(Vec<Inline>),
    Code(String),
    SeeAlso(Vec<Inline>),
}

/// A parsed topic.
#[derive(Debug, Clone, Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
    /// All visible text, for the word search.
    pub plain: String,
}

/// Parses a topic body written in the markup described in the app's topic module.
/// `resolve` maps a link id to the canonical static id its app's topic table uses.
pub fn parse_with(body: &str, resolve: impl Fn(&str) -> &'static str) -> Doc {
    let mut blocks = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut code: Vec<&str> = Vec::new();
    let mut in_code = false;

    let flush = |paragraph: &mut Vec<&str>, blocks: &mut Vec<Block>| {
        if paragraph.is_empty() {
            return;
        }
        let text = paragraph.join(" ");
        paragraph.clear();
        if let Some(rest) = text.strip_prefix("See also") {
            let rest = rest.trim_start_matches(':').trim();
            blocks.push(Block::SeeAlso(parse_inline_with(rest, &resolve)));
        } else {
            blocks.push(Block::Paragraph(parse_inline_with(&text, &resolve)));
        }
    };

    for line in body.lines() {
        let trimmed = line.trim_end();
        if trimmed.trim_start().starts_with("```") {
            if in_code {
                blocks.push(Block::Code(code.join("\n")));
                code.clear();
                in_code = false;
            } else {
                flush(&mut paragraph, &mut blocks);
                in_code = true;
            }
            continue;
        }
        if in_code {
            code.push(trimmed);
            continue;
        }
        if trimmed.trim().is_empty() {
            flush(&mut paragraph, &mut blocks);
            continue;
        }
        if let Some(rest) = trimmed.trim_start().strip_prefix("## ") {
            flush(&mut paragraph, &mut blocks);
            blocks.push(Block::Subheading(parse_inline_with(rest.trim(), &resolve)));
            continue;
        }
        if let Some(rest) = trimmed.trim_start().strip_prefix("- ") {
            flush(&mut paragraph, &mut blocks);
            blocks.push(Block::Bullet(parse_inline_with(rest.trim(), &resolve)));
            continue;
        }
        paragraph.push(trimmed.trim_start());
    }
    flush(&mut paragraph, &mut blocks);

    let mut plain = String::new();
    for block in &blocks {
        match block {
            Block::Subheading(runs)
            | Block::Paragraph(runs)
            | Block::Bullet(runs)
            | Block::SeeAlso(runs) => {
                for run in runs {
                    plain.push_str(&run.text);
                    plain.push(' ');
                }
            }
            Block::Code(text) => {
                plain.push_str(text);
                plain.push(' ');
            }
        }
    }
    Doc { blocks, plain }
}

/// Parses `**bold**`, `*italic*`, `` `code` `` and `[[id|label]]` inline markup.
pub fn parse_inline_with(text: &str, resolve: &impl Fn(&str) -> &'static str) -> Vec<Inline> {
    let mut runs = Vec::new();
    let mut buffer = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let flush = |buffer: &mut String, style: Style, runs: &mut Vec<Inline>| {
        if !buffer.is_empty() {
            runs.push(Inline {
                text: std::mem::take(buffer),
                style,
            });
        }
    };
    while i < chars.len() {
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            flush(&mut buffer, Style::Normal, &mut runs);
            i += 2;
            let start = i;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '*') {
                i += 1;
            }
            let bold: String = chars[start..i].iter().collect();
            runs.push(Inline {
                text: bold,
                style: Style::Bold,
            });
            i = (i + 2).min(chars.len());
            continue;
        }
        if chars[i] == '*' {
            flush(&mut buffer, Style::Normal, &mut runs);
            i += 1;
            let start = i;
            while i < chars.len() && chars[i] != '*' {
                i += 1;
            }
            let italic: String = chars[start..i].iter().collect();
            runs.push(Inline {
                text: italic,
                style: Style::Italic,
            });
            i = (i + 1).min(chars.len());
            continue;
        }
        if chars[i] == '`' {
            flush(&mut buffer, Style::Normal, &mut runs);
            i += 1;
            let start = i;
            while i < chars.len() && chars[i] != '`' {
                i += 1;
            }
            let code: String = chars[start..i].iter().collect();
            runs.push(Inline {
                text: code,
                style: Style::Code,
            });
            i = (i + 1).min(chars.len());
            continue;
        }
        if chars[i] == '[' && i + 1 < chars.len() && chars[i + 1] == '[' {
            flush(&mut buffer, Style::Normal, &mut runs);
            i += 2;
            let start = i;
            while i < chars.len() && chars[i] != ']' {
                i += 1;
            }
            let body: String = chars[start..i].iter().collect();
            i = (i + 1).min(chars.len());
            if i < chars.len() && chars[i] == ']' {
                i += 1;
            }
            if let Some((id, label)) = body.split_once('|') {
                // The id is resolved by the app; an unknown one is shown but does nothing.
                runs.push(Inline {
                    text: label.to_owned(),
                    style: Style::Link(resolve(id)),
                });
            }
            continue;
        }
        buffer.push(chars[i]);
        i += 1;
    }
    flush(&mut buffer, Style::Normal, &mut runs);
    runs
}

/// A run placed on a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub x: i32,
    pub width: i32,
    pub text: String,
    pub style: Style,
}

/// One wrapped line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub y: i32,
    pub runs: Vec<Run>,
    /// The first line of a bulleted item: the renderer draws its dot.
    pub bullet: bool,
}

/// A link's clickable rectangle, in topic-canvas coordinates (before scrolling).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    pub rect: Rect,
    pub target: &'static str,
}

/// Where a code block sits, for the mono `Memo` the app puts over the canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBlock {
    pub y: i32,
    pub height: i32,
    pub text: String,
}

/// The cached layout of one topic at one width.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub lines: Vec<Line>,
    pub links: Vec<Link>,
    pub code: Vec<CodeBlock>,
}

pub const MARGIN: i32 = 14;
pub const HEADING_HEIGHT: i32 = 30;
pub const BULLET_INDENT: i32 = 16;

/// Lays a topic out at `width`. `measure` returns the width of a run (bold selects the bold
/// strike) and the three line heights come from the theme's fonts, so the result matches
/// what the canvas will paint.
pub fn layout(
    doc: &Doc,
    width: i32,
    measure: impl Fn(&str, bool) -> i32,
    line_height: i32,
    mono_line_height: i32,
) -> Layout {
    let width = width.max(MARGIN * 2 + 40);
    let right = width - MARGIN;
    let mut result = Layout {
        width,
        height: 0,
        lines: Vec::new(),
        links: Vec::new(),
        code: Vec::new(),
    };
    let mut y = HEADING_HEIGHT + 6;

    for (index, block) in doc.blocks.iter().enumerate() {
        match block {
            Block::Subheading(runs) => {
                if index > 0 {
                    y += 6;
                }
                let mut pen = MARGIN;
                let mut line_runs = Vec::new();
                for run in runs {
                    let w = measure(&run.text, true);
                    line_runs.push(Run {
                        x: pen,
                        width: w,
                        text: run.text.clone(),
                        style: Style::Bold,
                    });
                    pen += w;
                }
                y = push_line(&mut result, y, line_runs, false, line_height) + 3;
            }
            Block::Paragraph(runs) | Block::SeeAlso(runs) => {
                if matches!(block, Block::SeeAlso(_)) {
                    y += 7;
                    let label = "See also";
                    result.lines.push(Line {
                        y,
                        runs: vec![Run {
                            x: MARGIN,
                            width: measure(label, true),
                            text: label.to_owned(),
                            style: Style::Bold,
                        }],
                        bullet: false,
                    });
                    y += line_height;
                }
                y = paragraph(&mut result, runs, MARGIN, right, y, line_height, &measure);
                y += 8;
            }
            Block::Bullet(runs) => {
                let mut first = true;
                y = paragraph_with_first(
                    &mut result,
                    runs,
                    MARGIN + BULLET_INDENT,
                    right,
                    y,
                    line_height,
                    &measure,
                    &mut first,
                );
                y += 3;
            }
            Block::Code(text) => {
                let trimmed = text.trim_matches('\n');
                let lines = trimmed.lines().count().max(1) as i32;
                let height = lines * mono_line_height + 6;
                result.code.push(CodeBlock {
                    y,
                    height,
                    text: trimmed.to_owned(),
                });
                y += height + 8;
            }
        }
    }
    result.height = (y + 10).max(HEADING_HEIGHT + 10);
    result
}

fn push_line(layout: &mut Layout, y: i32, runs: Vec<Run>, bullet: bool, line_height: i32) -> i32 {
    if !runs.is_empty() {
        layout.lines.push(Line { y, runs, bullet });
    }
    y + if layout.lines.is_empty() {
        0
    } else {
        line_height
    }
}

#[allow(clippy::too_many_arguments)]
fn paragraph(
    layout: &mut Layout,
    runs: &[Inline],
    x0: i32,
    right: i32,
    y: i32,
    line_height: i32,
    measure: &impl Fn(&str, bool) -> i32,
) -> i32 {
    let mut first = false;
    paragraph_with_first(layout, runs, x0, right, y, line_height, measure, &mut first)
}

/// A word or a space between words. A space keeps the style of the span it came from, so a
/// space inside a link stays part of the link, while a space at a span boundary is normal text
/// and is never underlined.
enum Token {
    Word { text: String, style: Style },
    Space(Style),
}

fn tokenize(runs: &[Inline]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let push_space = |tokens: &mut Vec<Token>, style: Style| {
        if !matches!(tokens.last(), Some(Token::Space(_))) {
            tokens.push(Token::Space(style));
        }
    };
    for run in runs {
        let trimmed = run.text.trim();
        if trimmed.is_empty() {
            if !run.text.is_empty() {
                push_space(&mut tokens, Style::Normal);
            }
            continue;
        }
        let start = run.text.find(trimmed).unwrap_or(0);
        let end = start + trimmed.len();
        let mut word = String::new();
        for (index, c) in run.text.char_indices() {
            if c.is_whitespace() {
                if !word.is_empty() {
                    tokens.push(Token::Word {
                        text: std::mem::take(&mut word),
                        style: run.style,
                    });
                }
                let boundary = index < start || index >= end;
                let style = if boundary { Style::Normal } else { run.style };
                push_space(&mut tokens, style);
            } else {
                word.push(c);
            }
        }
        if !word.is_empty() {
            tokens.push(Token::Word {
                text: word,
                style: run.style,
            });
        }
    }
    tokens
}

#[allow(clippy::too_many_arguments)]
fn paragraph_with_first(
    layout: &mut Layout,
    runs: &[Inline],
    x0: i32,
    right: i32,
    mut y: i32,
    line_height: i32,
    measure: &impl Fn(&str, bool) -> i32,
    first_line: &mut bool,
) -> i32 {
    let mut x = x0;
    let mut line: Vec<Run> = Vec::new();
    let mut pending: Option<Style> = None;
    let space_width = measure(" ", false);

    for token in tokenize(runs) {
        match token {
            Token::Space(style) => pending = Some(style),
            Token::Word { text, style } => {
                let bold = style == Style::Bold;
                let word_width = measure(&text, bold);
                let lead = if pending.is_some() { space_width } else { 0 };
                if !line.is_empty() && x + lead + word_width > right {
                    y = flush_line(layout, y, line, line_height, first_line);
                    line = Vec::new();
                    x = x0;
                    pending = None;
                }
                if let Some(space_style) = pending
                    && !line.is_empty()
                {
                    if let Some(last) = line.last_mut()
                        && last.style == space_style
                    {
                        last.text.push(' ');
                        last.width += space_width;
                    } else {
                        line.push(Run {
                            x,
                            width: space_width,
                            text: " ".to_owned(),
                            style: space_style,
                        });
                    }
                    x += space_width;
                }
                if let Some(last) = line.last_mut()
                    && last.style == style
                {
                    last.text.push_str(&text);
                    last.width += word_width;
                } else {
                    line.push(Run {
                        x,
                        width: word_width,
                        text,
                        style,
                    });
                }
                x += word_width;
                pending = None;
            }
        }
    }
    if !line.is_empty() {
        y = flush_line(layout, y, line, line_height, first_line);
    }
    y
}

fn flush_line(
    layout: &mut Layout,
    y: i32,
    runs: Vec<Run>,
    line_height: i32,
    first_line: &mut bool,
) -> i32 {
    for run in &runs {
        if let Style::Link(target) = run.style {
            layout.links.push(Link {
                rect: Rect::new(run.x, y - 1, run.width.max(1), line_height),
                target,
            });
        }
    }
    layout.lines.push(Line {
        y,
        runs,
        bullet: *first_line,
    });
    *first_line = false;
    y + line_height
}

/// Byte ranges of the alphanumeric words in `text`.
pub fn word_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(from) = start.take() {
            ranges.push((from, i));
        }
    }
    if let Some(from) = start {
        ranges.push((from, text.len()));
    }
    ranges
}

/// The lowercase words in `text`.
pub fn words(text: &str) -> Vec<String> {
    word_ranges(text)
        .into_iter()
        .map(|(from, to)| text[from..to].to_lowercase())
        .collect()
}

/// The simple stem used by "Match similar words": plural, past and participle endings.
pub fn stem(word: &str) -> String {
    let word = word.to_lowercase();
    for suffix in ["ing", "ers", "ies", "ed", "es", "er", "s"] {
        if let Some(base) = word.strip_suffix(suffix)
            && base.len() >= 3
        {
            return if suffix == "ies" {
                format!("{base}y")
            } else {
                base.to_owned()
            };
        }
    }
    word
}

/// Whether `candidate` matches `query`, with or without the similar-word rule.
pub fn word_matches(candidate: &str, query: &str, similar: bool) -> bool {
    candidate == query || (similar && stem(candidate) == stem(query))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Doc {
        // The tests only need link ids to survive; keep the id itself.
        parse_with(text, |id| Box::leak(id.to_owned().into_boxed_str()))
    }

    fn measure(text: &str, bold: bool) -> i32 {
        text.chars().count() as i32 * if bold { 6 } else { 5 }
    }

    fn laid_out(text: &str) -> Layout {
        layout(&parse(text), 420, measure, 15, 13)
    }

    fn runs(text: &str) -> Vec<Run> {
        let layout = laid_out(text);
        layout
            .lines
            .into_iter()
            .flat_map(|line| line.runs)
            .collect()
    }

    #[test]
    fn boundary_spaces_are_normal_and_links_have_no_leading_space() {
        let runs =
            runs("It starts with [[first-window|Your first window]], then [[widgets|Widgets]].");
        assert!(
            runs[0].text.ends_with("with "),
            "the boundary space belongs to the normal text: {:?}",
            runs[0]
        );
        for run in runs
            .iter()
            .filter(|run| matches!(run.style, Style::Link(_)))
        {
            assert!(!run.text.starts_with(' '), "link run {run:?}");
            assert!(!run.text.ends_with(' '), "link run {run:?}");
            assert!(!run.text.contains(" ,"), "link run {run:?}");
        }
        assert!(
            !runs
                .iter()
                .any(|run| run.text.contains(" ,") || run.text.contains(" .")),
            "no space before punctuation"
        );
    }

    #[test]
    fn punctuation_directly_after_a_link_has_no_gap() {
        let runs = runs("See [[themes|Themes]].");
        let link = runs
            .iter()
            .position(|run| matches!(run.style, Style::Link(_)))
            .expect("the link");
        let next = &runs[link + 1];
        assert_eq!(next.text, ".");
        assert_eq!(next.x, runs[link].x + runs[link].width);
        assert_eq!(next.style, Style::Normal);
    }

    #[test]
    fn inline_code_keeps_one_normal_space_on_each_side() {
        let spaced = runs("Press `Run` now.");
        let code = spaced
            .iter()
            .position(|run| run.style == Style::Code)
            .expect("the code run");
        assert_eq!(spaced[code].text, "Run");
        assert!(spaced[code - 1].text.ends_with(' '));
        assert!(spaced[code + 1].text.starts_with(' '));
        assert_eq!(spaced[code].x, spaced[code - 1].x + spaced[code - 1].width);
        assert_eq!(spaced[code + 1].x, spaced[code].x + spaced[code].width);

        let tight = runs("Press`Run`now.");
        let code = tight
            .iter()
            .position(|run| run.style == Style::Code)
            .expect("the code run");
        assert_eq!(tight[code].text, "Run");
        assert!(!tight[code - 1].text.ends_with(' '));
        assert!(!tight[code + 1].text.starts_with(' '));
    }

    #[test]
    fn paragraphs_are_not_bulleted_and_bullet_items_are() {
        let plain = layout(&parse("A plain paragraph."), 420, measure, 15, 13);
        assert!(!plain.lines[0].bullet);

        let bullet = layout(&parse("- A bullet item."), 420, measure, 15, 13);
        assert!(bullet.lines[0].bullet);
    }
}
