//! A custom modal dialog and the standard message box.

use bevel::{
    Align, Application, BorderStyle, Button, CheckBox, Edit, FormId, Handle, Label, ModalResult,
    Panel, Ui,
};

const MARGIN: i32 = 11;
const BUTTON_WIDTH: i32 = 75;
const BUTTON_HEIGHT: i32 = 23;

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
    pub dialog: Option<FormId>,
    name: String,
}

fn show_options(ui: &mut Ui<Msg>, owner: FormId) -> FormId {
    let width = 320;
    let mut form = ui
        .form()
        .caption("Options")
        .client_size(width, 110)
        .border(BorderStyle::Dialog)
        .modal(owner)
        .centered()
        .on_result(Msg::OptionsResult);
    let body = form.add(Panel::new().align(Align::Client));
    form.add_to(body, Label::new("Display name:").bounds(MARGIN, 15, 86, 14));
    let edit_width = width - MARGIN - 100;
    form.add_to(body, Edit::new("Reader").bounds(100, 11, edit_width, 21));
    form.add_to(
        body,
        CheckBox::new("Show &finished books").bounds(MARGIN, 44, 220, 19),
    );
    let cancel_x = width - MARGIN - BUTTON_WIDTH;
    let ok_x = cancel_x - 8 - BUTTON_WIDTH;
    form.add_to(
        body,
        Button::new("OK")
            .default(true)
            .modal_result(ModalResult::Ok)
            .bounds(ok_x, 76, BUTTON_WIDTH, BUTTON_HEIGHT),
    );
    form.add_to(
        body,
        Button::new("Cancel")
            .cancel(true)
            .modal_result(ModalResult::Cancel)
            .bounds(cancel_x, 76, BUTTON_WIDTH, BUTTON_HEIGHT),
    );
    form.id()
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let width = 180;
        let mut form = ui.form().caption("Dialogs").client_size(width, 70);
        let form_id = form.id();
        form.add(
            Button::new("&Options...")
                .bounds(MARGIN, MARGIN, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::OpenOptions),
        );
        form.add(
            Button::new("&Message...")
                .bounds(
                    MARGIN + BUTTON_WIDTH + 8,
                    MARGIN,
                    BUTTON_WIDTH,
                    BUTTON_HEIGHT,
                )
                .on_click(Msg::OpenMessage),
        );
        let result = form.add(Label::new("No dialog closed yet.").bounds(
            MARGIN,
            42,
            width - 2 * MARGIN,
            16,
        ));
        App {
            form: form_id,
            result,
            dialog: None,
            name: "Reader".into(),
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
