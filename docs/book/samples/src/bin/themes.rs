//! Switches the whole app between the Classic, XP and Vista themes.

use bevel::{
    Application, Button, CheckBox, ComboBox, ComboStyle, Edit, Label, ListBox, ProgressBar, Theme,
    Ui,
};

#[derive(Clone, Copy)]
pub enum ThemeChoice {
    Classic,
    Xp,
    Vista,
}

#[derive(Clone)]
pub enum Msg {
    Theme(ThemeChoice),
}

pub struct App;

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_theme(Theme::classic());
        let menu = bevel::Menu::new().submenu(
            "&View",
            bevel::Menu::new()
                .item(
                    bevel::MenuItem::new("&Classic")
                        .checked(true)
                        .on_click(Msg::Theme(ThemeChoice::Classic)),
                )
                .item(bevel::MenuItem::new("&XP").on_click(Msg::Theme(ThemeChoice::Xp)))
                .item(bevel::MenuItem::new("&Vista").on_click(Msg::Theme(ThemeChoice::Vista))),
        );
        let mut form = ui.form().caption("Theme").size(500, 320).menu(menu);
        form.add(
            Label::new("Theme preview")
                .bold(true)
                .bounds(12, 12, 160, 16),
        );
        form.add(Edit::new("Editable text").bounds(12, 36, 220, 21));
        form.add(Button::new("&OK").bounds(260, 34, 84, 25));
        form.add(Button::new("Cancel").bounds(352, 34, 84, 25));
        form.add(
            CheckBox::new("&Show details")
                .checked(true)
                .bounds(12, 72, 180, 19),
        );
        form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Small", "Medium", "Large"])
                .with_selected(1)
                .bounds(260, 72, 120, 21),
        );
        form.add(
            ListBox::new()
                .items([
                    "The Quiet Garden",
                    "Rivers of the North",
                    "A Field Guide to Birds",
                ])
                .with_selected(0)
                .bounds(12, 104, 220, 96),
        );
        form.add(
            ProgressBar::horizontal()
                .with_range(0, 100)
                .with_position(65)
                .bounds(12, 220, 300, 20),
        );
        App
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        let Msg::Theme(choice) = message;
        let theme = match choice {
            ThemeChoice::Classic => Theme::classic(),
            ThemeChoice::Xp => Theme::try_xp().expect("the XP theme data loads"),
            ThemeChoice::Vista => Theme::try_vista().expect("the Vista theme data loads"),
        };
        ui.set_theme(theme);
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
