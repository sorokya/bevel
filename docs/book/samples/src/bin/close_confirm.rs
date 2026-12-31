//! Closing a window with unsaved text: ask first with a message box.

use bevel::{Application, FormId, Memo, MessageButtons, MessageIcon, ModalResult, Ui};

#[derive(Clone)]
pub enum Msg {
    Changed,
    CloseRequested,
    CloseAnswer(ModalResult),
}

pub struct App {
    form: FormId,
    dirty: bool,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui
            .form()
            .caption("Notes")
            .size(460, 320)
            .on_close(Msg::CloseRequested);
        form.add(
            Memo::new("Remember to water the plants on Tuesday.")
                .bounds(8, 8, 428, 260)
                .on_change(|_| Msg::Changed),
        );
        App {
            form: form.id(),
            dirty: false,
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Changed => self.dirty = true,
            Msg::CloseRequested => {
                if self.dirty {
                    let form = self.form;
                    ui.message_dialog(
                        form,
                        "Save changes to Notes before closing?",
                        "Notes",
                        MessageIcon::Warning,
                        MessageButtons::YesNoCancel,
                        Msg::CloseAnswer,
                    );
                } else {
                    let form = self.form;
                    ui.close(form);
                }
            }
            Msg::CloseAnswer(result) => {
                if matches!(result, ModalResult::Yes | ModalResult::No) {
                    self.dirty = false;
                    let form = self.form;
                    ui.close(form);
                }
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
