//! Message boxes and modal results (Win32's `MessageBox`, VCL's `ModalResult`).
//!
//! Message box geometry, measured on Windows 98 and 2000: a 32×32 icon at (11, 11) in the
//! client area, the text at x 60 (vertically centered on the icon when shorter than it, else
//! from y 11), 75×23 buttons 6 px apart centered in the client area, 17 px below the icon or
//! the text, whichever reaches lower, and 11 px above the bottom.

use std::sync::OnceLock;

use crate::{
    app::{FormId, Ui},
    frame::BorderStyle,
    image::Image,
    text::measure,
    widgets::{Button, ImageView, Label},
};

/// How a modal form ended (VCL's `ModalResult`): the button that closed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ModalResult {
    /// The OK button.
    Ok,
    /// The Cancel button, Esc or the close button.
    Cancel,
    /// The Abort button.
    Abort,
    /// The Retry button.
    Retry,
    /// The Ignore button.
    Ignore,
    /// The Yes button.
    Yes,
    /// The No button.
    No,
}

impl ModalResult {
    /// The default English caption of the message box button that gives this result.
    pub fn caption(self) -> &'static str {
        match self {
            Self::Ok => crate::strings::BUTTON_OK,
            Self::Cancel => crate::strings::BUTTON_CANCEL,
            Self::Abort => crate::strings::BUTTON_ABORT,
            Self::Retry => crate::strings::BUTTON_RETRY,
            Self::Ignore => crate::strings::BUTTON_IGNORE,
            Self::Yes => crate::strings::BUTTON_YES,
            Self::No => crate::strings::BUTTON_NO,
        }
    }

    /// The caption of the message box button in `strings`.
    pub fn caption_with(self, strings: &crate::Strings) -> &str {
        match self {
            Self::Ok => &strings.buttons.ok,
            Self::Cancel => &strings.buttons.cancel,
            Self::Abort => &strings.buttons.abort,
            Self::Retry => &strings.buttons.retry,
            Self::Ignore => &strings.buttons.ignore,
            Self::Yes => &strings.buttons.yes,
            Self::No => &strings.buttons.no,
        }
    }
}

/// The icon of a message box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageIcon {
    /// No icon.
    #[default]
    None,
    /// A red disc with a white cross (`MB_ICONERROR`).
    Error,
    /// A yellow triangle with an exclamation mark (`MB_ICONWARNING`).
    Warning,
    /// A speech bubble with an "i" (`MB_ICONINFORMATION`).
    Information,
    /// A speech bubble with a question mark (`MB_ICONQUESTION`).
    Question,
}

impl MessageIcon {
    /// bevel's 32×32 image of the icon.
    pub fn image(self) -> Option<Image> {
        static ICONS: OnceLock<[Image; 4]> = OnceLock::new();
        let icons = ICONS.get_or_init(|| {
            [
                icons::error(),
                icons::warning(),
                icons::bubble('i'),
                icons::bubble('?'),
            ]
        });
        let index = match self {
            Self::None => return None,
            Self::Error => 0,
            Self::Warning => 1,
            Self::Information => 2,
            Self::Question => 3,
        };
        Some(icons[index].clone())
    }
}

/// The buttons of a message box, in Win32's order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageButtons {
    /// One OK button.
    #[default]
    Ok,
    /// OK and Cancel.
    OkCancel,
    /// Abort, Retry and Ignore.
    AbortRetryIgnore,
    /// Yes, No and Cancel.
    YesNoCancel,
    /// Yes and No.
    YesNo,
    /// Retry and Cancel.
    RetryCancel,
}

impl MessageButtons {
    /// The results of the buttons, in Win32's left-to-right order.
    pub fn results(self) -> &'static [ModalResult] {
        use ModalResult::*;
        match self {
            Self::Ok => &[Ok],
            Self::OkCancel => &[Ok, Cancel],
            Self::AbortRetryIgnore => &[Abort, Retry, Ignore],
            Self::YesNoCancel => &[Yes, No, Cancel],
            Self::YesNo => &[Yes, No],
            Self::RetryCancel => &[Retry, Cancel],
        }
    }

    /// What Esc and the close button give: Cancel if there is one, OK when it is alone;
    /// otherwise the close button is grayed and Esc does nothing, as in Win32.
    pub fn cancel(self) -> Option<ModalResult> {
        match self {
            Self::Ok => Some(ModalResult::Ok),
            Self::OkCancel | Self::YesNoCancel | Self::RetryCancel => Some(ModalResult::Cancel),
            Self::AbortRetryIgnore | Self::YesNo => None,
        }
    }
}

impl<M: Send + 'static> Ui<M> {
    /// Shows a message box over `owner`, which takes no input until it closes, and sends
    /// `on_result` with the button chosen. The box sizes itself to its text and is centered
    /// on the screen; the first button is the default, and Esc and the close button give
    /// [`MessageButtons::cancel`].
    #[doc(alias = "MessageBox")]
    #[doc(alias = "message_box")]
    pub fn message_dialog(
        &mut self,
        owner: FormId,
        text: &str,
        caption: &str,
        icon: MessageIcon,
        buttons: MessageButtons,
        on_result: impl Fn(ModalResult) -> M + 'static,
    ) -> FormId {
        let results = buttons.results();
        let button_captions: Vec<String> = results
            .iter()
            .map(|result| result.caption_with(&self.strings).to_owned())
            .collect();
        self.message_dialog_with(
            owner,
            text,
            caption,
            icon,
            results,
            &button_captions,
            buttons.cancel(),
            Some(Box::new(on_result)),
        )
    }

    /// A message box with explicit button captions and an optional result callback. Used by
    /// the internal picker watchdog, which closes itself without an app message.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn message_dialog_with(
        &mut self,
        owner: FormId,
        text: &str,
        caption: &str,
        icon: MessageIcon,
        results: &[ModalResult],
        button_captions: &[String],
        cancel: Option<ModalResult>,
        on_result: Option<Box<dyn Fn(ModalResult) -> M>>,
    ) -> FormId {
        let font = self.ui_font().cloned();
        let font = font.as_ref();
        let style = self.ui_text_style();
        let image = icon.image();
        let label = Label::new(text).show_accel_char(false).word_wrap(true);
        let metrics = self.metrics();
        let (
            margin,
            icon_size,
            text_x,
            right_margin,
            button_width,
            button_height,
            button_gap,
            content_to_buttons,
        ) = (
            metrics.dialog_margin,
            metrics.dialog_icon,
            metrics.dialog_text_x,
            metrics.dialog_right_margin,
            metrics.dialog_button_width,
            metrics.dialog_button_height,
            metrics.dialog_button_gap,
            metrics.dialog_content_to_buttons,
        );
        let max_text_width: i32 = 800 * 4 / 5 - text_x - right_margin;
        let lines = label.lines(text, font, style, max_text_width);
        let text_width = lines
            .iter()
            .map(|(_, line)| measure(font, line, style).width)
            .max()
            .unwrap_or(0);
        let text_height = measure(font, "", style).height * lines.len() as i32;

        let (text_x, text_y, content_bottom) = match image {
            Some(_) if text_height < icon_size => (
                text_x,
                margin + (icon_size - text_height) / 2,
                margin + icon_size,
            ),
            Some(_) => (text_x, margin, margin + text_height),
            None => (margin, margin, margin + text_height),
        };
        let count = results.len() as i32;
        let row = count * button_width + (count - 1).max(0) * button_gap;
        let caption_style = self.text_style(crate::TextRole::Caption);
        let caption_font = self.font_for(crate::TextRole::Caption);
        // Room for the caption beside the close button.
        let themed = self.theme.as_ref().is_some_and(|theme| {
            theme.resolve("Window.Frame.Fixed").is_some()
                || theme.resolve("Window.Frame.Resizable").is_some()
        });
        let caption_button = if themed {
            metrics.caption_button_width
        } else {
            self.scheme.metrics.caption_button_width
        };
        let caption_width =
            measure(caption_font, caption, caption_style).width + caption_button + 8;
        let client_width = (text_x + text_width + right_margin)
            .max(row + 2 * margin)
            .max(caption_width);
        let button_top = content_bottom.max(text_y + text_height) + content_to_buttons;
        let client_height = button_top + button_height + margin;
        let (frame, caption_height) = if themed {
            let caption = if metrics.fixed_caption_height > 0 {
                metrics.fixed_caption_height
            } else {
                metrics.caption_height
            };
            (metrics.fixed_border_width.max(1), caption)
        } else {
            (3, metrics.caption_height + 1)
        };
        let outer_width = client_width + 2 * frame;
        let outer_height = client_height + 2 * frame + caption_height;

        let mut form = self
            .form()
            .caption(caption)
            .size(outer_width, outer_height)
            .border(BorderStyle::Dialog)
            .modal(owner)
            .centered();
        if let Some(on_result) = on_result {
            form = form.on_result(on_result);
        }
        if let Some(image) = image {
            form.add(ImageView::new(image).bounds(margin, margin, icon_size, icon_size));
        }
        form.add(
            label
                .auto_size(false)
                .bounds(text_x, text_y, text_width.max(1), text_height),
        );
        let mut x = (client_width - row) / 2;
        for (i, result) in results.iter().enumerate() {
            form.add(
                Button::new(button_captions[i].clone())
                    .bounds(x, button_top, button_width, button_height)
                    .modal_result(*result)
                    .default(i == 0)
                    .cancel(cancel == Some(*result)),
            );
            x += button_width + button_gap;
        }
        let id = form.id();
        let f = &mut self.forms[id];
        f.close_result = cancel;
        id
    }

    /// A picker watchdog message box with one button; closing it in any way ends the box
    /// and lets the native picker code abandon the waiting picker.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    pub(crate) fn picker_watch_box(
        &mut self,
        owner: FormId,
        caption: &str,
        text: &str,
        button_caption: &str,
    ) -> FormId {
        let captions = [button_caption.to_owned()];
        self.message_dialog_with(
            owner,
            text,
            caption,
            MessageIcon::Warning,
            &[ModalResult::Ok],
            &captions,
            Some(ModalResult::Ok),
            None,
        )
    }
}

/// bevel's own message box icons, drawn from shapes in the 16-color palette.
mod icons {
    use crate::image::Image;

    const SIZE: usize = 32;
    type Rgba = [u8; 4];
    const CLEAR: Rgba = [0, 0, 0, 0];
    const BLACK: Rgba = [0, 0, 0, 255];
    const WHITE: Rgba = [255, 255, 255, 255];
    const GRAY: Rgba = [128, 128, 128, 255];
    const RED: Rgba = [255, 0, 0, 255];
    const MAROON: Rgba = [128, 0, 0, 255];
    const YELLOW: Rgba = [255, 255, 0, 255];
    const BLUE: Rgba = [0, 0, 255, 255];

    struct Canvas([Rgba; SIZE * SIZE]);

    impl Canvas {
        fn new() -> Self {
            Self([CLEAR; SIZE * SIZE])
        }

        fn set(&mut self, x: i32, y: i32, color: Rgba) {
            if (0..SIZE as i32).contains(&x) && (0..SIZE as i32).contains(&y) {
                self.0[y as usize * SIZE + x as usize] = color;
            }
        }

        /// Fills the pixels whose centers `inside` accepts, with a 1 px `outline` on the
        /// ones next to the outside.
        fn shape(&mut self, inside: impl Fn(f32, f32) -> bool, fill: Rgba, outline: Rgba) {
            let at = |x: i32, y: i32| inside(x as f32 + 0.5, y as f32 + 0.5);
            for y in 0..SIZE as i32 {
                for x in 0..SIZE as i32 {
                    if !at(x, y) {
                        continue;
                    }
                    let edge = !(at(x - 1, y) && at(x + 1, y) && at(x, y - 1) && at(x, y + 1));
                    self.set(x, y, if edge { outline } else { fill });
                }
            }
        }

        /// Draws rows of `#` from `origin`.
        fn pattern(&mut self, x0: i32, y0: i32, rows: &[&str], color: Rgba) {
            for (dy, row) in rows.iter().enumerate() {
                for (dx, c) in row.chars().enumerate() {
                    if c == '#' {
                        self.set(x0 + dx as i32, y0 + dy as i32, color);
                    }
                }
            }
        }

        fn image(self) -> Image {
            let rgba = self.0.iter().flatten().copied().collect();
            Image::from_rgba(SIZE as u32, SIZE as u32, rgba).expect("32×32 pixels")
        }
    }

    fn disc(cx: f32, cy: f32, r: f32) -> impl Fn(f32, f32) -> bool {
        move |x, y| (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    }

    /// A red disc with a white cross and a gray shadow.
    pub fn error() -> Image {
        let mut c = Canvas::new();
        c.shape(disc(17.5, 17.5, 13.3), GRAY, GRAY);
        c.shape(disc(15.0, 15.0, 13.3), RED, MAROON);
        for i in 0..11 {
            for t in -1..=1 {
                c.set(10 + i + t, 10 + i, WHITE);
                c.set(20 - i + t, 10 + i, WHITE);
            }
        }
        c.image()
    }

    /// A yellow triangle with a black outline and a black exclamation mark.
    pub fn warning() -> Image {
        let mut c = Canvas::new();
        let triangle = |x: f32, y: f32| {
            let half = (y - 1.5) * 14.5 / 27.0;
            (1.5..29.5).contains(&y) && (x - 16.0).abs() <= half + 0.6
        };
        c.shape(triangle, YELLOW, BLACK);
        c.pattern(
            14,
            9,
            &[
                "####", "####", "####", "####", "####", ".##.", ".##.", ".##.", ".##.", ".##.",
                "....", "....", "####", "####", "####",
            ],
            BLACK,
        );
        c.image()
    }

    /// A white speech bubble with a blue "i" or "?" and a gray shadow.
    pub fn bubble(sign: char) -> Image {
        let mut c = Canvas::new();
        let body = |dx: f32, dy: f32| {
            move |x: f32, y: f32| {
                let (x, y) = (x - dx, y - dy);
                let ellipse = ((x - 15.5) / 13.8).powi(2) + ((y - 12.5) / 10.8).powi(2) <= 1.0;
                // The tail, down and to the left.
                let tail = (20.0..30.0).contains(&y)
                    && x >= 6.0 + (y - 20.0) * 0.1
                    && x <= 13.0 - (y - 20.0) * 0.7;
                ellipse || tail
            }
        };
        c.shape(body(2.0, 2.0), GRAY, GRAY);
        c.shape(body(0.0, 0.0), WHITE, BLACK);
        let rows: &[&str] = if sign == 'i' {
            &[
                ".###.", ".###.", ".....", "####.", ".###.", ".###.", ".###.", ".###.", ".###.",
                ".###.", "#####",
            ]
        } else {
            &[
                ".#####.", "###.###", "###.###", "....###", "...###.", "..###..", "..###..",
                ".......", "..###..", "..###..",
            ]
        };
        let width = rows[0].len() as i32;
        c.pattern(16 - width / 2, 7, rows, BLUE);
        c.image()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_32_pixels() {
        for icon in [
            MessageIcon::Error,
            MessageIcon::Warning,
            MessageIcon::Information,
            MessageIcon::Question,
        ] {
            let image = icon.image().unwrap();
            assert_eq!((image.width(), image.height()), (32, 32));
        }
        assert!(MessageIcon::None.image().is_none());
    }

    #[test]
    fn cancel_follows_win32() {
        assert_eq!(MessageButtons::Ok.cancel(), Some(ModalResult::Ok));
        assert_eq!(MessageButtons::YesNo.cancel(), None);
        assert_eq!(
            MessageButtons::YesNoCancel.cancel(),
            Some(ModalResult::Cancel)
        );
    }
}
