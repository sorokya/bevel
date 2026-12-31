//! Built-in strings and date locale.

use bevel::{
    Application, Date, DateOrder, DateTimePicker, DtpStyle, Label, Locale, MonthCalendar, Strings,
    Time, Ui, Weekday,
};

const WIDTH: i32 = 410;
const HEIGHT: i32 = 218;
const MARGIN: i32 = 11;

#[derive(Clone)]
pub enum Msg {
    Date(Date),
    When(bevel::DateTimeValue),
}

pub struct App;

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut strings = Strings::default();
        strings.buttons.ok = "Valider".into();
        strings.buttons.cancel = "Annuler".into();
        strings.calendar.months[0] = "janvier".into();
        strings.calendar.today = "Aujourd'hui :".into();
        ui.set_strings(strings);
        ui.set_locale(
            Locale::default()
                .first_weekday(Weekday::Monday)
                .date_order(DateOrder::Dmy)
                .date_separator("."),
        );

        let mut form = ui
            .form()
            .caption("Translation and locale")
            .client_size(WIDTH, HEIGHT);
        form.add(
            Label::new(
                "Month and weekday names come from Strings; the grid and short date come from Locale.",
            )
            .word_wrap(true)
            .bounds(MARGIN, MARGIN, WIDTH - 2 * MARGIN, 30),
        );
        form.add(
            MonthCalendar::new()
                .with_date(Date::new(2026, 1, 15))
                .today(Date::new(2026, 1, 15))
                .bounds(MARGIN, 47, 220, 160)
                .on_change(Msg::Date),
        );
        let column_x = 245;
        let column_width = WIDTH - MARGIN - column_x;
        form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .with_date(Some(Date::new(2026, 1, 15)))
                .bounds(column_x, 51, column_width, 21)
                .on_change(Msg::When),
        );
        form.add(
            DateTimePicker::new(DtpStyle::Time)
                .with_time(Some(Time::new(18, 5, 0)))
                .bounds(column_x, 79, column_width, 21)
                .on_change(Msg::When),
        );
        App
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
