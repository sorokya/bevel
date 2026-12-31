//! Built-in strings and date locale.

use bevel::{
    Align, Application, Date, DateOrder, DateTimePicker, DtpStyle, Label, Locale, MonthCalendar,
    Strings, Ui, Weekday,
};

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

        let mut form = ui.form().caption("Translation and locale").size(480, 340);
        form.add(
            Label::new("Month and weekday names come from Strings; the grid and short date come from Locale.")
                .word_wrap(true)
                .align(Align::Top)
                .bounds(0, 0, 0, 34),
        );
        form.add(
            MonthCalendar::new()
                .with_date(Date::new(2026, 1, 15))
                .today(Date::new(2026, 1, 15))
                .bounds(12, 44, 230, 190)
                .on_change(Msg::Date),
        );
        form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .with_date(Some(Date::new(2026, 1, 15)))
                .bounds(256, 44, 170, 21)
                .on_change(Msg::When),
        );
        form.add(
            DateTimePicker::new(DtpStyle::Time)
                .with_time(Some(bevel::Time::new(18, 5, 0)))
                .bounds(256, 76, 170, 21)
                .on_change(Msg::When),
        );
        App
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
