//! Switches the whole app between the Classic, XP and Vista themes.

use bevel::{
    Application, Button, CheckBox, ComboBox, ComboStyle, Edit, Label, ListBox, ProgressBar, Theme,
    Ui,
};

const WIDTH: i32 = 460;
// Tall enough for the XP and Vista frames too: a theme switch keeps the outer size.
const HEIGHT: i32 = 214;
const MARGIN: i32 = 11;
const BUTTON_WIDTH: i32 = 75;
const BUTTON_HEIGHT: i32 = 23;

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
        let mut form = ui
            .form()
            .caption("Theme")
            .client_size(WIDTH, HEIGHT)
            .menu(menu);
        form.add(
            Label::new("Theme preview")
                .bold(true)
                .bounds(MARGIN, MARGIN, 160, 16),
        );
        form.add(Edit::new("Editable text").bounds(MARGIN, 32, 220, 21));
        let cancel_x = WIDTH - MARGIN - BUTTON_WIDTH;
        let ok_x = cancel_x - 8 - BUTTON_WIDTH;
        form.add(Button::new("&OK").bounds(ok_x, 31, BUTTON_WIDTH, BUTTON_HEIGHT));
        form.add(Button::new("Cancel").bounds(cancel_x, 31, BUTTON_WIDTH, BUTTON_HEIGHT));
        form.add(
            CheckBox::new("&Show details")
                .checked(true)
                .bounds(MARGIN, 64, 180, 19),
        );
        form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Small", "Medium", "Large"])
                .with_selected(1)
                .bounds(WIDTH - MARGIN - 160, 62, 160, 21),
        );
        form.add(
            ListBox::new()
                .items([
                    "The Quiet Garden",
                    "Rivers of the North",
                    "A Field Guide to Birds",
                ])
                .with_selected(0)
                .bounds(MARGIN, 90, WIDTH - 2 * MARGIN, 68),
        );
        form.add(
            ProgressBar::horizontal()
                .with_range(0, 100)
                .with_position(65)
                .bounds(MARGIN, 166, WIDTH - 2 * MARGIN, 18),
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
