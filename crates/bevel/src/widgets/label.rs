use crate::{
    color::TextColor,
    geometry::{Point, Rect, Size},
    image::Image,
    input::{Key, KeyEvent},
    paint::PaintCx,
    text::{Font, TextRole, TextStyle, measure, mnemonic_char, parse_mnemonic},
    widget::{
        Accessible, Base, EventCx, Mnemonic, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

/// Space between a label's optional image and its caption.
const IMAGE_GAP: i32 = 4;
/// Space around a link label's text so its dotted focus rectangle fits inside the widget.
const LINK_PADDING: i32 = 1;

/// Where a label's image and text sit inside `rect`: the image rectangle, the text left edge
/// and the text block's top edge.
fn label_layout(
    rect: Rect,
    image: Option<&Image>,
    alignment: Alignment,
    lines: &[(usize, String)],
    line_height: i32,
    measure_line: impl Fn(&str) -> i32,
) -> (Option<Rect>, i32, i32) {
    let text_width = lines
        .iter()
        .map(|(_, line)| measure_line(line))
        .max()
        .unwrap_or(0);
    let image_width = image.map_or(0, |image| image.width() as i32 + IMAGE_GAP);
    let content_width = image_width + text_width;
    let left = match alignment {
        Alignment::Left => rect.x,
        Alignment::Center => rect.x + (rect.width - content_width) / 2,
        Alignment::Right => rect.right() - content_width,
    };
    let image_rect = image.map(|image| {
        let width = image.width() as i32;
        let height = image.height() as i32;
        Rect::new(left, rect.y + (rect.height - height) / 2, width, height)
    });
    let text_x = left + image_width;
    let text_height = line_height * lines.len() as i32;
    let text_y = if image.is_some() {
        rect.y + (rect.height - text_height).max(0) / 2
    } else {
        rect.y
    };
    (image_rect, text_x, text_y)
}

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
#[doc(alias = "label")]
#[derive(Debug, Clone)]
pub struct Label {
    base: Base,
    caption: String,
    alignment: Alignment,
    word_wrap: bool,
    show_accel_char: bool,
    image: Option<Image>,
    color: Option<TextColor>,
    bold: bool,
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
            image: None,
            color: None,
            bold: false,
        }
    }

    common_widget_methods!();

    /// Where the text sits within the label's width.
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Draws the caption with the bold face (or a synthesized bold when the face has no
    /// bold strike), including word-wrapped lines and AutoSize measurement.
    pub fn bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    /// Sets bold or regular text silently.
    pub fn set_bold(&mut self, bold: bool) {
        self.bold = bold;
    }

    /// Whether the caption is drawn bold.
    pub fn is_bold(&self) -> bool {
        self.bold
    }

    /// The text style with this label's weight applied.
    fn text_style(&self, base: TextStyle) -> TextStyle {
        TextStyle {
            bold: self.bold,
            ..base
        }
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

    /// Draws `image` left of the caption at the image's own size; AutoSize includes it.
    pub fn image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }

    /// Shows or clears the image left of the caption, without sending a message.
    pub fn set_image(&mut self, image: Option<Image>) {
        self.image = image;
    }

    /// Draws the caption in `color`: a scheme role or an explicit RGB color. Without it the
    /// label keeps the active scheme's normal label text color.
    pub fn text_color(mut self, color: impl Into<TextColor>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Alias for [`Label::text_color`].
    pub fn color(self, color: impl Into<TextColor>) -> Self {
        self.text_color(color)
    }

    /// Sets or clears the caption color without sending a message.
    pub fn set_text_color(&mut self, color: Option<TextColor>) {
        self.color = color;
    }

    /// Alias for [`Label::set_text_color`].
    pub fn set_color(&mut self, color: Option<TextColor>) {
        self.set_text_color(color);
    }

    /// The space the image takes before wrapped text.
    fn text_width(&self, width: i32) -> i32 {
        let slot = self
            .image
            .as_ref()
            .map_or(0, |image| image.width() as i32 + IMAGE_GAP);
        (width - slot).max(1)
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
    #[doc(alias = "label")]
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
        let style = self.text_style(style);
        let (text, _) = self.text();
        let line_height = measure(font, "", style).height;
        let image = self.image.as_ref();
        let image_width = image.map_or(0, |image| image.width() as i32 + IMAGE_GAP);
        let image_height = image.map_or(0, |image| image.height() as i32);
        let lines = self.lines(&text, font, style, self.text_width(self.base.bounds.width));
        let height = (line_height * lines.len() as i32).max(image_height);
        if self.word_wrap {
            return Some(Size::new(self.base.bounds.width, height));
        }
        let width = lines
            .iter()
            .map(|(_, line)| measure(font, line, style).width)
            .max()
            .unwrap_or(0);
        Some(Size::new(image_width + width, height))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let (text, underline) = self.text();
        let style = self.text_style(cx.ui_style());
        let font = cx.text.font;
        let line_height = cx.measure("", style).height;
        let themed = cx.theme().is_some();
        let default_color = cx.text_role_color(TextRole::Ui, cx.scheme.button_text);
        let color = self
            .color
            .map_or(default_color, |color| color.resolve(cx.scheme));
        let lines = self.lines(&text, font, style, self.text_width(rect.width));
        let (image_rect, text_x, text_y) = label_layout(
            rect,
            self.image.as_ref(),
            self.alignment,
            &lines,
            line_height,
            |line| cx.measure(line, style).width,
        );
        if let (Some(image), Some(image_rect)) = (self.image.as_ref(), image_rect) {
            cx.list().push_clip(rect);
            cx.image(image_rect, image);
            cx.list().pop_clip();
        }
        for (i, (start, line)) in lines.iter().enumerate() {
            let underline = underline
                .and_then(|u| u.checked_sub(*start))
                .filter(|u| *u < line.chars().count());
            let origin = Point::new(text_x, text_y + i as i32 * line_height);
            if themed && !self.base.enabled {
                // XP disabled labels are flat gray, not Classic's embossed pair.
                cx.text(origin, line, cx.scheme.gray_text, style, underline);
            } else {
                cx.caption_text_styled(origin, line, color, self.base.enabled, style, underline);
            }
        }
    }
}

impl<M: 'static> Widget<M> for Label {}

/// A hyperlink-style label (VCL's `TLabel` with the link look): link-colored text that is
/// underlined on hover (or always), takes the focus with a dotted focus rectangle, shows the
/// hand cursor and sends a message on a click, Enter or Space.
pub struct LinkLabel<M> {
    base: Base,
    caption: String,
    always_underline: bool,
    hovered: bool,
    held: bool,
    on_click: Option<Box<dyn Fn() -> M>>,
    image: Option<Image>,
    color: Option<TextColor>,
}

impl<M> std::fmt::Debug for LinkLabel<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkLabel")
            .field("base", &self.base)
            .field("caption", &self.caption)
            .field("always_underline", &self.always_underline)
            .field("image", &self.image)
            .field("color", &self.color)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> LinkLabel<M> {
    /// A link label showing `caption`; `&` is literal text, not an accelerator.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            base: Base {
                auto_size: true,
                ..Base::with_size(65, 13)
            },
            caption: caption.into(),
            always_underline: false,
            hovered: false,
            held: false,
            on_click: None,
            image: None,
            color: None,
        }
    }

    common_widget_methods!();

    /// Underlines the link all the time instead of only while the pointer is over it.
    pub fn always_underline(mut self, always: bool) -> Self {
        self.always_underline = always;
        self
    }

    /// Sends `message` on a click, Enter or Space.
    #[doc(alias = "OnClick")]
    pub fn on_click(mut self, message: M) -> Self
    where
        M: Clone,
    {
        self.on_click = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes on a click, Enter or Space.
    #[doc(alias = "OnClick")]
    pub fn on_click_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_click = Some(Box::new(message));
        self
    }

    /// Draws `image` left of the caption at the image's own size; AutoSize includes it.
    pub fn image(mut self, image: Image) -> Self {
        self.image = Some(image);
        self
    }

    /// Shows or clears the image left of the caption, without sending a message.
    pub fn set_image(&mut self, image: Option<Image>) {
        self.image = image;
    }

    /// Draws the link in `color`: a scheme role or an explicit RGB color. Without it the
    /// link uses the active scheme's link color.
    pub fn text_color(mut self, color: impl Into<TextColor>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Alias for [`LinkLabel::text_color`].
    pub fn color(self, color: impl Into<TextColor>) -> Self {
        self.text_color(color)
    }

    /// Sets or clears the link color without sending a message.
    pub fn set_text_color(&mut self, color: Option<TextColor>) {
        self.color = color;
    }

    /// Alias for [`LinkLabel::set_text_color`].
    pub fn set_color(&mut self, color: Option<TextColor>) {
        self.set_text_color(color);
    }

    /// The link's text.
    #[doc(alias = "label")]
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Sets the link's text without sending a message.
    pub fn set_caption(&mut self, caption: impl Into<String>) {
        self.caption = caption.into();
    }

    /// Whether the link is underlined even when the pointer is elsewhere.
    pub fn is_always_underlined(&self) -> bool {
        self.always_underline
    }

    /// Chooses whether the link stays underlined.
    pub fn set_always_underline(&mut self, always: bool) {
        self.always_underline = always;
    }

    fn click(&self, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_click {
            cx.emit(message());
        }
    }
}

impl<M: 'static> WidgetImpl<M> for LinkLabel<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Link,
            name: self.caption.clone(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            enter: true,
            ..Wants::default()
        }
    }

    fn cursor(&self, _point: Point) -> crate::widget::Cursor {
        if self.base.enabled {
            crate::widget::Cursor::Hand
        } else {
            crate::widget::Cursor::Arrow
        }
    }

    fn activate(&mut self, cx: &mut EventCx<'_, M>) {
        if self.base.enabled {
            self.click(cx);
        }
    }

    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        let line_height = measure(font, "", style).height;
        let width = measure(font, &self.caption, style).width;
        let (image_width, height) = self.image.as_ref().map_or((0, line_height), |image| {
            (
                image.width() as i32 + IMAGE_GAP,
                line_height.max(image.height() as i32),
            )
        });
        Some(Size::new(
            image_width + width + 2 * LINK_PADDING,
            height + 2 * LINK_PADDING,
        ))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let style = cx.ui_style();
        let width = cx.measure(&self.caption, style).width;
        let height = cx.measure("", style).height;
        let image = self.image.as_ref();
        let image_width = image.map_or(0, |image| image.width() as i32 + IMAGE_GAP);
        let content_height = image.map_or(height, |image| height.max(image.height() as i32));
        let left = rect.x + LINK_PADDING;
        let top = rect.y + LINK_PADDING;
        let text_origin = if let Some(image) = image {
            let image_width = image.width() as i32;
            let image_height = image.height() as i32;
            let image_rect = Rect::new(
                left,
                top + (content_height - image_height) / 2,
                image_width,
                image_height,
            );
            cx.list().push_clip(rect);
            cx.image(image_rect, image);
            cx.list().pop_clip();
            Point::new(
                left + image_width + IMAGE_GAP,
                top + (content_height - height) / 2,
            )
        } else {
            Point::new(left, top)
        };
        let underlined = self.always_underline || (self.hovered && self.base.enabled);
        let color = if !self.base.enabled {
            cx.scheme.gray_text
        } else {
            self.color
                .map_or(cx.scheme.link, |color| color.resolve(cx.scheme))
        };
        if !self.base.enabled {
            cx.caption_text(text_origin, &self.caption, color, false, None);
        } else {
            cx.text(text_origin, &self.caption, color, style, None);
        }
        if underlined && self.base.enabled {
            cx.list().fill_rect(
                Rect::new(text_origin.x, text_origin.y + height - 1, width.max(1), 1),
                color,
            );
        }
        if cx.focused {
            // A complete dotted rectangle around the content, fully inside the widget bounds.
            cx.focus_rect(Rect::new(
                rect.x,
                rect.y,
                image_width + width + 2 * LINK_PADDING,
                content_height + 2 * LINK_PADDING,
            ));
        }
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let hovered = event.inside;
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.request_redraw();
        }
        match event.kind {
            PointerKind::Down if self.base.enabled => {
                self.held = true;
                cx.request_redraw();
            }
            PointerKind::Up => {
                let clicked = self.held && event.inside && self.base.enabled;
                self.held = false;
                if clicked {
                    self.click(cx);
                }
                cx.request_redraw();
            }
            _ => {}
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        if matches!(event.key, Key::Enter | Key::Space) {
            if self.base.enabled {
                self.click(cx);
            }
            return true;
        }
        false
    }

    fn focus(&mut self, _focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.held = false;
        cx.request_redraw();
    }
}

impl<M: 'static> Widget<M> for LinkLabel<M> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tiny_font;

    #[test]
    fn bold_text_wraps_with_bold_measurement() {
        let font = tiny_font();
        let regular = Label::new("AA AA AA").bounds(0, 0, 15, 4).word_wrap(true);
        let bold = Label::new("AA AA AA")
            .bounds(0, 0, 15, 4)
            .word_wrap(true)
            .bold(true);
        // Synthetic bold widens each glyph by 1 px, so the regular break is narrower.
        assert_eq!(
            WidgetImpl::<()>::preferred_size(&regular, Some(&font), TextStyle::default()),
            Some(Size::new(15, 8))
        );
        let lines = bold.lines(
            "AA AA AA",
            Some(&font),
            TextStyle {
                bold: true,
                ..TextStyle::default()
            },
            15,
        );
        assert!(lines.len() >= 2, "bold text still wraps");
        let regular = Label::new("AAAA").bounds(0, 0, 100, 4);
        let bold = regular.clone().bold(true);
        let regular_width =
            WidgetImpl::<()>::preferred_size(&regular, Some(&font), TextStyle::default())
                .unwrap()
                .width;
        let bold_width = WidgetImpl::<()>::preferred_size(&bold, Some(&font), TextStyle::default())
            .unwrap()
            .width;
        assert!(bold_width > regular_width);
    }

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

    #[test]
    fn an_image_label_autosizes_to_image_plus_gap_plus_text() {
        let font = tiny_font();
        let image = Image::from_rgba(10, 8, vec![0; 10 * 8 * 4]).expect("a 10×8 image");
        let label = Label::new("AA").image(image);
        assert_eq!(
            WidgetImpl::<()>::preferred_size(&label, Some(&font), TextStyle::default()),
            Some(Size::new(10 + 4 + 6, 8))
        );
    }

    #[test]
    fn link_label_has_a_hand_cursor_and_always_underline_setting() {
        let link = LinkLabel::<()>::new("Docs").always_underline(true);
        assert!(link.is_always_underlined());
        assert_eq!(
            WidgetImpl::<()>::cursor(&link, Point::default()),
            crate::widget::Cursor::Hand
        );
        let disabled = link.enabled(false);
        assert_eq!(
            WidgetImpl::<()>::cursor(&disabled, Point::default()),
            crate::widget::Cursor::Arrow
        );
        assert_eq!(
            WidgetImpl::<()>::accessible(&LinkLabel::<()>::new("Docs")).role,
            Role::Link
        );
        let font = tiny_font();
        assert_eq!(
            WidgetImpl::<()>::preferred_size(
                &LinkLabel::<()>::new("AA"),
                Some(&font),
                TextStyle::default()
            ),
            Some(Size::new(6 + 2, 4 + 2))
        );
        let image = Image::from_rgba(10, 8, vec![0; 10 * 8 * 4]).expect("a 10×8 image");
        let with_image = LinkLabel::<()>::new("AA").image(image);
        assert_eq!(
            WidgetImpl::<()>::preferred_size(&with_image, Some(&font), TextStyle::default()),
            Some(Size::new(10 + 4 + 6 + 2, 8 + 2))
        );
    }
}
