//! Tabs with independent pages (TabControl and PageControl).

use bevel::{Align, Application, Button, CheckBox, Edit, Label, PageControl, TabSheet, Ui};

#[derive(Clone)]
pub enum Msg {
    Page(usize),
    Ok,
}

pub struct App;

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Tabs").client_size(340, 114);

        let pages = form.add(
            PageControl::new()
                .align(Align::Top)
                .bounds(0, 0, 0, 106)
                .on_change(Msg::Page),
        );
        let general = form.add_to(pages, TabSheet::new("&General"));
        form.add_to(general, CheckBox::new("&Read only").bounds(11, 14, 200, 19));
        form.add_to(general, Label::new("Name:").bounds(11, 50, 60, 14));
        form.add_to(general, Edit::new("Report").bounds(76, 46, 246, 21));
        let advanced = form.add_to(pages, TabSheet::new("&Advanced"));
        form.add_to(
            advanced,
            CheckBox::new("Show hidden files").bounds(11, 14, 220, 19),
        );
        form.add_to(
            advanced,
            Button::new("Reset")
                .bounds(11, 46, 75, 23)
                .on_click(Msg::Ok),
        );

        App
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
