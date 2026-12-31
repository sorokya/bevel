//! Find and Replace: the modeless common dialogs.
//!
//! Measured from Notepad on Windows XP (Luna Blue and Windows Classic) and laid out in
//! logical pixels: the Find client is 354×100, the fields start on the second row and the
//! Direction group sits in a 99×55 frame. The Replace client is 345×151. The Notepad
//! template has only "Match case"; the whole-word row is WordPad's and sits above it, and
//! Replace has no Direction group in either template. The dialogs stay open and send typed
//! actions; they never search a document themselves.

use std::rc::Rc;

use crate::Handle;
use crate::{
    app::{FormId, Ui},
    frame::BorderStyle,
    geometry::Size,
    widgets::{Button, CheckBox, Edit, GroupBox, Label, RadioButton},
};

use super::search::{FindDirection, FindRequest};

/// What a button or field in a Find or Replace dialog asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FindAction {
    /// The text changed: update the enabled buttons.
    Changed,
    /// Find Next was pressed.
    FindNext,
    /// Only the Replace dialog sends these.
    Replace,
    /// Replace All was pressed.
    ReplaceAll,
    /// Esc, Cancel or the close button.
    Close,
}

/// The options a Find or Replace dialog opens with.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct FindDialogOptions {
    /// The text in the Find what field.
    pub find_what: String,
    /// The text in the Replace with field.
    pub replace_what: String,
    /// Whether Match case starts checked.
    pub match_case: bool,
    /// Whether Whole word starts checked.
    pub whole_word: bool,
    /// Draw the whole-word row. Notepad's own dialog has none; WordPad's does.
    pub show_whole_word: bool,
    /// The direction the dialog starts on.
    pub direction: FindDirection,
}

impl Default for FindDialogOptions {
    fn default() -> Self {
        Self {
            find_what: String::new(),
            replace_what: String::new(),
            match_case: false,
            whole_word: false,
            show_whole_word: true,
            direction: FindDirection::Down,
        }
    }
}

impl FindDialogOptions {
    /// The Win32 defaults: no text, Match case off, whole-word row shown, search down.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the text in the Find what field.
    pub fn find_what(mut self, text: impl Into<String>) -> Self {
        self.find_what = text.into();
        self
    }

    /// Sets the text in the Replace with field.
    pub fn replace_what(mut self, text: impl Into<String>) -> Self {
        self.replace_what = text.into();
        self
    }

    /// Chooses whether Match case starts checked.
    pub fn match_case(mut self, match_case: bool) -> Self {
        self.match_case = match_case;
        self
    }

    /// Chooses whether Whole word starts checked.
    pub fn whole_word(mut self, whole_word: bool) -> Self {
        self.whole_word = whole_word;
        self
    }

    /// Chooses whether the whole-word row is drawn.
    pub fn show_whole_word(mut self, show: bool) -> Self {
        self.show_whole_word = show;
        self
    }

    /// Sets the direction the dialog starts on.
    pub fn direction(mut self, direction: FindDirection) -> Self {
        self.direction = direction;
        self
    }
}

/// A live Find or Replace dialog and the controls it reads when the user acts.
#[derive(Debug)]
pub struct FindDialog<M> {
    form: FormId,
    find: Handle<Edit<M>>,
    replace: Option<Handle<Edit<M>>>,
    whole_word: Option<Handle<CheckBox<M>>>,
    match_case: Handle<CheckBox<M>>,
    up: Option<Handle<RadioButton<M>>>,
    next: Handle<Button<M>>,
    replace_button: Option<Handle<Button<M>>>,
    replace_all: Option<Handle<Button<M>>>,
}

impl<M: Send + Clone + 'static> FindDialog<M> {
    /// The dialog's form.
    pub fn form(&self) -> FormId {
        self.form
    }

    /// Puts the keyboard focus in the Find what box.
    pub fn focus_find(&self, ui: &mut Ui<M>) {
        ui.focus(self.find);
    }

    /// The current field values, as the user has them now.
    pub fn request(&mut self, ui: &mut Ui<M>) -> FindRequest {
        let what = ui
            .get(self.find)
            .map(|combo| combo.text().to_owned())
            .unwrap_or_default();
        let replace = self
            .replace
            .and_then(|handle| ui.get(handle))
            .map(|combo| combo.text().to_owned())
            .unwrap_or_default();
        let match_case = ui
            .get(self.match_case)
            .is_some_and(|check| check.is_checked());
        let whole_word = self
            .whole_word
            .and_then(|handle| ui.get(handle))
            .is_some_and(|check| check.is_checked());
        let direction = if self
            .up
            .and_then(|handle| ui.get(handle))
            .is_some_and(|radio| radio.is_checked())
        {
            FindDirection::Up
        } else {
            FindDirection::Down
        };
        FindRequest {
            what,
            replace,
            match_case,
            whole_word,
            direction,
        }
    }

    /// Applies a user action. `Close` closes the dialog; `Changed` updates the buttons; the
    /// search actions return the request for the app's document.
    pub fn handle(&mut self, action: FindAction, ui: &mut Ui<M>) -> Option<FindRequest> {
        match action {
            FindAction::Close => {
                ui.close(self.form);
                None
            }
            FindAction::Changed => {
                self.update_buttons(ui);
                None
            }
            FindAction::FindNext | FindAction::Replace | FindAction::ReplaceAll => {
                self.update_buttons(ui);
                let request = self.request(ui);
                (!request.what.is_empty()).then_some(request)
            }
        }
    }

    fn update_buttons(&self, ui: &mut Ui<M>) {
        let enabled = ui
            .get(self.find)
            .is_some_and(|combo| !combo.text().is_empty());
        if let Some(next) = ui.get(self.next) {
            next.set_enabled(enabled);
        }
        if let Some(button) = self.replace_button.and_then(|handle| ui.get(handle)) {
            button.set_enabled(enabled);
        }
        if let Some(button) = self.replace_all.and_then(|handle| ui.get(handle)) {
            button.set_enabled(enabled);
        }
    }
}

impl<M: Send + Clone + 'static> Ui<M> {
    /// Opens the Find dialog, modeless like Win32's `FindText`, over `owner`.
    pub fn find_dialog(
        &mut self,
        owner: FormId,
        options: FindDialogOptions,
        message: impl Fn(FindAction) -> M + 'static,
    ) -> FindDialog<M> {
        self.show_find(owner, options, message, false)
    }

    /// Opens the Replace dialog, modeless like Win32's `ReplaceText`, over `owner`.
    pub fn replace_dialog(
        &mut self,
        owner: FormId,
        options: FindDialogOptions,
        message: impl Fn(FindAction) -> M + 'static,
    ) -> FindDialog<M> {
        self.show_find(owner, options, message, true)
    }

    fn show_find(
        &mut self,
        owner: FormId,
        options: FindDialogOptions,
        message: impl Fn(FindAction) -> M + 'static,
        replace: bool,
    ) -> FindDialog<M> {
        let strings = self.strings.find_dialog.clone();
        let message: Rc<dyn Fn(FindAction) -> M> = Rc::new(message);
        let client = Size::new(
            if replace { 345 } else { 354 },
            if replace { 151 } else { 100 },
        );
        let themed = self.theme().is_some_and(|theme| {
            theme.resolve("Window.Frame.Fixed").is_some()
                || theme.resolve("Window.Frame.Resizable").is_some()
        });
        let (frame, caption) = dialog_chrome(self);
        let position = self
            .form_rect(owner)
            .map(|rect| (rect.x + 50, rect.y + rect.height / 4))
            .unwrap_or((80, 80));
        let mut form = self
            .form()
            .caption(if replace {
                strings.replace.as_ref()
            } else {
                strings.find.as_ref()
            })
            .position(position.0, position.1)
            .size(
                client.width + 2 * frame,
                client.height + 2 * frame + caption,
            )
            .border(BorderStyle::Dialog)
            .help(true);

        let (word_pos, group, up_pos, down_pos) = if themed {
            ((7, 46), (161, 43, 102, 45), (167, 63), (207, 63))
        } else {
            ((8, 49), (161, 46, 103, 45), (168, 64), (206, 64))
        };
        let dy = if themed { 1 } else { 0 };
        let dx = if !themed && replace { 1 } else { 0 };
        form.add(Label::new(strings.find_what.as_ref()).bounds(5 + dx, 10 + dy, 64, 17));
        let find = form.add(
            Edit::<M>::new(options.find_what.clone())
                .bounds(
                    if replace { 81 } else { 71 } + dx,
                    11 + dy,
                    if replace { 171 } else { 192 },
                    20,
                )
                .on_change({
                    let message = message.clone();
                    move |_| message(FindAction::Changed)
                }),
        );

        let mut replace_field = None;
        let mut replace_button = None;
        let mut replace_all = None;
        if replace {
            form.add(Label::new(strings.replace_with.as_ref()).bounds(4 + dx, 39 + dy, 72, 17));
            let field = form.add(
                Edit::<M>::new(options.replace_what.clone())
                    .bounds(81 + dx, 39 + dy, 171, 20)
                    .on_change({
                        let message = message.clone();
                        move |_| message(FindAction::Changed)
                    }),
            );
            replace_field = Some(field);
        }

        let whole_word = options.show_whole_word.then(|| {
            form.add(
                CheckBox::new(strings.whole_word.as_ref())
                    .checked(options.whole_word)
                    .bounds(word_pos.0, if replace { 86 } else { word_pos.1 }, 155, 17),
            )
        });
        // The Notepad template has one check row; the WordPad template adds the whole-word
        // row above it and moves Match case down by the extra row.
        let (case_x, case_y) = if replace {
            let y = if options.show_whole_word {
                if themed { 105 } else { 104 }
            } else if themed {
                103
            } else {
                102
            };
            (if themed { 8 } else { 9 }, y)
        } else if options.show_whole_word {
            (6, if themed { 65 } else { 71 })
        } else {
            (6, if themed { 70 } else { 69 })
        };
        let match_case = form.add(
            CheckBox::new(strings.match_case.as_ref())
                .checked(options.match_case)
                .bounds(case_x, case_y, 120, 17),
        );

        let up = if replace {
            None
        } else {
            form.add(GroupBox::new(strings.direction.as_ref()).bounds(
                group.0 + dx,
                group.1 + dy,
                group.2,
                group.3,
            ));
            let up = form.add(
                RadioButton::new(strings.up.as_ref())
                    .checked(options.direction == FindDirection::Up)
                    .bounds(up_pos.0 + dx, up_pos.1 + dy, 40, 17),
            );
            let _down = form.add(
                RadioButton::new(strings.down.as_ref())
                    .checked(options.direction == FindDirection::Down)
                    .bounds(down_pos.0 + dx, down_pos.1 + dy, 48, 17),
            );
            Some(up)
        };

        let (button_x, button_width) = if replace { (262, 73) } else { (273, 75) };
        let next_y = if replace {
            8
        } else if themed {
            9
        } else {
            8
        };
        let next = form.add(
            Button::new(strings.find_next.as_ref())
                .default(true)
                .enabled(!options.find_what.is_empty())
                .bounds(button_x + dx, next_y + dy, button_width, 23)
                .on_click(message(FindAction::FindNext)),
        );
        if replace {
            replace_button = Some(
                form.add(
                    Button::new(strings.replace_button.as_ref())
                        .enabled(!options.find_what.is_empty())
                        .bounds(button_x + dx, 35 + dy, button_width, 23)
                        .on_click(message(FindAction::Replace)),
                ),
            );
            replace_all = Some(
                form.add(
                    Button::new(strings.replace_all.as_ref())
                        .enabled(!options.find_what.is_empty())
                        .bounds(button_x + dx, 63 + dy, button_width, 23)
                        .on_click(message(FindAction::ReplaceAll)),
                ),
            );
        }
        form.add(
            Button::new(strings.cancel.as_ref())
                .cancel(true)
                .bounds(
                    button_x,
                    if themed && replace {
                        90
                    } else if themed {
                        38
                    } else if replace {
                        89
                    } else {
                        37
                    },
                    button_width,
                    23,
                )
                .on_click(message(FindAction::Close)),
        );
        let form = form.id();
        self.focus(find);
        FindDialog {
            form,
            find,
            replace: replace_field,
            whole_word,
            match_case,
            up,
            next,
            replace_button,
            replace_all,
        }
    }
}

/// The frame and caption sizes for a fixed dialog in the active theme, as the message box
/// uses.
fn dialog_chrome<M: Send + 'static>(ui: &Ui<M>) -> (i32, i32) {
    let metrics = ui.metrics();
    let themed = ui.theme().is_some_and(|theme| {
        theme.resolve("Window.Frame.Fixed").is_some()
            || theme.resolve("Window.Frame.Resizable").is_some()
    });
    if themed {
        let caption = if metrics.fixed_caption_height > 0 {
            metrics.fixed_caption_height
        } else {
            metrics.caption_height
        };
        (metrics.fixed_border_width.max(1), caption)
    } else {
        (3, metrics.caption_height + 1)
    }
}
