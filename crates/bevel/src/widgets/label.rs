use crate::{
    geometry::{Point, Size},
    paint::PaintCx,
    text::{Font, TextRole, TextStyle, measure, mnemonic_char, parse_mnemonic},
    widget::{Accessible, Base, Mnemonic, Role, Widget, common_widget_methods, sealed::WidgetImpl},
};

/// Horizontal placement of text inside a widget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Alignment {
    #[default]
    /// Text at the left edge.
    Left,
    /// Text centered.
    Center,
    /// Text at the right edge.
    Right,
}

/// Static text (VCL's `TLabel`).
///
/// A `&` in the caption underlines the next character; Alt with that letter moves the focus
/// to the next widget in tab order, as a Win32 static control does for the edit box after it.
/// Labels are transparent and AutoSize by default.
#[derive(Debug, Clone)]
pub struct Label {
    base: Base,
    caption: String,
    alignment: Alignment,
    word_wrap: bool,
    show_accel_char: bool,
}

impl Label {
    /// A label showing `caption`; `&` marks its accelerator letter.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Label, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(Label::new("&Name:").bounds(10, 12, 60, 14));
    /// # }
    /// ```
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base {
                auto_size: true,
                ..Base::with_size(65, 13)
            },
            caption: caption.into(),
            alignment: Alignment::Left,
            word_wrap: false,
            show_accel_char: true,
        }
    }

    common_widget_methods!();

    /// Where the text sits within the label's width.
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Breaks the text into lines at spaces to fit the label's width. With AutoSize, the
    /// label keeps its width and grows downwards.
    pub fn word_wrap(mut self, word_wrap: bool) -> Self {
        self.word_wrap = word_wrap;
        self
    }

    /// Whether `&` marks an accelerator (VCL's `ShowAccelChar`, on by default). Off, the
    /// text shows as it is, `&` included.
    pub fn show_accel_char(mut self, show: bool) -> Self {
        self.show_accel_char = show;
        self
    }

    /// The text to show and the accelerator's position in it.
    fn text(&self) -> (String, Option<usize>) {
        if self.show_accel_char {
            parse_mnemonic(&self.caption)
        } else {
            (self.caption.clone(), None)
        }
    }

    /// The caption, with its `&` accelerator marker.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Sets the caption without sending a message.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    /// Sets the text alignment.
    pub fn set_alignment(&mut self, alignment: Alignment) {
        self.alignment = alignment;
    }

    /// Chooses whether long text wraps onto more lines.
    pub fn set_word_wrap(&mut self, word_wrap: bool) {
        self.word_wrap = word_wrap;
    }

    /// The caption broken into lines for `width`, with each line's character offset into the
    /// caption text (for placing the accelerator underline).
    pub(crate) fn lines(
        &self,
        text: &str,
        font: Option<&Font>,
        style: TextStyle,
        width: i32,
    ) -> Vec<(usize, String)> {
        let mut lines = Vec::new();
        for (start, paragraph) in split_lines(text) {
            if !self.word_wrap {
                lines.push((start, paragraph.to_owned()));
                continue;
            }
            wrap(paragraph, start, font, style, width, &mut lines);
        }
        lines
    }
}

/// Splits at `\n`, returning each line with the char offset where it starts. A `\r` before
/// the `\n` is part of a CRLF line break, not text, so it is dropped (Win32 multiline text
/// uses CRLF; bevel's own RON writer always uses LF).
fn split_lines(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let next = start + line.chars().count() + 1;
        let line = line.strip_suffix('\r').unwrap_or(line);
        out.push((start, line));
        start = next;
    }
    out
}

/// Greedy word wrap like `DrawText` with `DT_WORDBREAK`: breaks after spaces, and breaks a
/// word that is wider than the line by itself.
fn wrap(
    paragraph: &str,
    start: usize,
    font: Option<&Font>,
    style: TextStyle,
    width: i32,
    lines: &mut Vec<(usize, String)>,
) {
    let chars: Vec<char> = paragraph.chars().collect();
    if chars.is_empty() {
        lines.push((start, String::new()));
        return;
    }
    let mut line_start = 0;
    while line_start < chars.len() {
        let mut end = line_start;
        let mut last_break = None;
        while end < chars.len() {
            let candidate: String = chars[line_start..=end].iter().collect();
            if measure(font, candidate.trim_end(), style).width > width && end > line_start {
                break;
            }
            if chars[end] == ' ' {
                last_break = Some(end + 1);
            }
            end += 1;
        }
        let stop = if end < chars.len() {
            last_break.filter(|b| *b > line_start).unwrap_or(end)
        } else {
            end
        };
        let line: String = chars[line_start..stop].iter().collect();
        lines.push((start + line_start, line.trim_end().to_owned()));
        line_start = stop;
        // Spaces at the start of a wrapped line are dropped.
        while line_start < chars.len() && chars[line_start] == ' ' {
            line_start += 1;
        }
    }
}

impl<M: 'static> WidgetImpl<M> for Label {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Label,
            name: self.text().0,
            value: None,
            checked: None,
            description: None,
        }
    }

    fn mnemonic(&self) -> Option<(char, Mnemonic)> {
        if !self.show_accel_char {
            return None;
        }
        mnemonic_char(&self.caption).map(|c| (c, Mnemonic::FocusNext))
    }

    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        let (text, _) = self.text();
        let line_height = measure(font, "", style).height;
        let lines = self.lines(&text, font, style, self.base.bounds.width);
        if self.word_wrap {
            return Some(Size::new(
                self.base.bounds.width,
                line_height * lines.len() as i32,
            ));
        }
        let width = lines
            .iter()
            .map(|(_, line)| measure(font, line, style).width)
            .max()
            .unwrap_or(0);
        Some(Size::new(width, line_height * lines.len() as i32))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let (text, underline) = self.text();
        let style = cx.ui_style();
        let font = cx.text.font;
        let line_height = cx.measure("", style).height;
        let themed = cx.theme().is_some();
        let color = cx.text_role_color(TextRole::Ui, cx.scheme.button_text);
        for (i, (start, line)) in self
            .lines(&text, font, style, rect.width)
            .iter()
            .enumerate()
        {
            let width = cx.measure(line, style).width;
            let x = match self.alignment {
                Alignment::Left => rect.x,
                Alignment::Center => rect.x + (rect.width - width) / 2,
                Alignment::Right => rect.right() - width,
            };
            let underline = underline
                .and_then(|u| u.checked_sub(*start))
                .filter(|u| *u < line.chars().count());
            let origin = Point::new(x, rect.y + i as i32 * line_height);
            if themed && !self.base.enabled {
                // XP disabled labels are flat gray, not Classic's embossed pair.
                cx.text(origin, line, cx.scheme.gray_text, style, underline);
            } else {
                cx.caption_text(origin, line, color, self.base.enabled, underline);
            }
        }
    }
}

impl<M: 'static> Widget<M> for Label {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tiny_font;

    #[test]
    fn auto_size_fits_the_text() {
        let font = tiny_font();
        let label = Label::new("A&A");
        // Two 'A's, 3 pixels each; the tiny font is 4 pixels high.
        assert_eq!(
            WidgetImpl::<()>::preferred_size(&label, Some(&font), TextStyle::default()),
            Some(Size::new(6, 4))
        );
        let two_lines = Label::new("AAA\nA");
        assert_eq!(
            WidgetImpl::<()>::preferred_size(&two_lines, Some(&font), TextStyle::default()),
            Some(Size::new(9, 8))
        );
    }

    #[test]
    fn split_lines_drops_the_cr_of_crlf() {
        let lines = split_lines("one\r\ntwo\r\n");
        assert_eq!(lines, [(0, "one"), (5, "two"), (10, "")]);
    }

    #[test]
    fn word_wrap_breaks_at_spaces_and_keeps_the_width() {
        let font = tiny_font();
        // "AA AA AA": each word is 6 wide, a space 2; 15 fits "AA AA" (14).
        let label = Label::new("AA AA AA").bounds(0, 0, 15, 4).word_wrap(true);
        let lines = label.lines("AA AA AA", Some(&font), TextStyle::default(), 15);
        assert_eq!(
            lines,
            [(0, "AA AA".to_owned()), (6, "AA".to_owned())],
            "the second line starts after the dropped space"
        );
        assert_eq!(
            WidgetImpl::<()>::preferred_size(&label, Some(&font), TextStyle::default()),
            Some(Size::new(15, 8))
        );
    }

    #[test]
    fn word_wrap_splits_words_wider_than_the_line() {
        let font = tiny_font();
        let label = Label::new("").word_wrap(true);
        let lines = label.lines("AAAA", Some(&font), TextStyle::default(), 7);
        assert_eq!(lines, [(0, "AA".to_owned()), (2, "AA".to_owned())]);
    }

    #[test]
    fn accelerator_focuses_the_next_widget() {
        assert_eq!(
            WidgetImpl::<()>::mnemonic(&Label::new("&Name:")),
            Some(('n', Mnemonic::FocusNext))
        );
    }
}
