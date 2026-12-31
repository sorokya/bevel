//! A custom modal dialog and the standard message box.

use bevel::{
    Align, Application, BorderStyle, Button, CheckBox, Edit, FormId, Handle, Label, ModalResult,
    Panel, Ui,
};

#[derive(Clone)]
pub enum Msg {
    OpenOptions,
    OpenMessage,
    OptionsResult(ModalResult),
    MessageResult(ModalResult),
}

pub struct App {
    form: FormId,
    result: Handle<Label>,
    name: String,
    pub dialog: Option<FormId>,
}

fn show_options(ui: &mut Ui<Msg>, owner: FormId) -> FormId {
    let mut form = ui
        .form()
        .caption("Options")
        .client_size(320, 160)
        .border(BorderStyle::Dialog)
        .modal(owner)
        .centered()
        .on_result(Msg::OptionsResult);
    let body = form.add(Panel::new().align(Align::Client));
    form.add_to(body, Label::new("Display name:").bounds(12, 14, 90, 14));
    form.add_to(body, Edit::new("Reader").bounds(106, 10, 198, 21));
    form.add_to(
        body,
        CheckBox::new("Show &finished books").bounds(12, 46, 220, 19),
    );
    form.add_to(
        body,
        Button::new("OK")
            .default(true)
            .modal_result(ModalResult::Ok)
            .bounds(134, 120, 78, 23),
    );
    form.add_to(
        body,
        Button::new("Cancel")
            .cancel(true)
            .modal_result(ModalResult::Cancel)
            .bounds(222, 120, 78, 23),
    );
    form.id()
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Dialogs").size(400, 220);
        let form_id = form.id();
        form.add(
            Button::new("&Options...")
                .bounds(16, 16, 110, 25)
                .on_click(Msg::OpenOptions),
        );
        form.add(
            Button::new("&Message...")
                .bounds(136, 16, 110, 25)
                .on_click(Msg::OpenMessage),
        );
        let result = form.add(Label::new("No dialog closed yet.").bounds(16, 64, 340, 16));
        App {
            form: form_id,
            result,
            name: "Reader".into(),
            dialog: None,
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::OpenOptions => {
                self.dialog = Some(show_options(ui, self.form));
            }
            Msg::OpenMessage => {
                let owner = self.form;
                ui.message_dialog(
                    owner,
                    "The reading list is up to date.",
                    "Reading List",
                    bevel::MessageIcon::Information,
                    bevel::MessageButtons::Ok,
                    Msg::MessageResult,
                );
            }
            Msg::OptionsResult(result) => {
                ui[self.result].set_caption(match result {
                    ModalResult::Ok => "Options: OK",
                    ModalResult::Cancel => "Options: Cancel",
                    _ => "Options: closed",
                });
            }
            Msg::MessageResult(result) => {
                ui[self.result].set_caption(format!("Message: {result:?} for {}", self.name));
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
