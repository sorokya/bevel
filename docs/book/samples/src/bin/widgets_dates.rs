//! Calendar, date and time pickers, and a picture view.

use bevel::{
    Application, Date, DateTimePicker, DateTimeValue, DtpStyle, Image, ImageView, MonthCalendar,
    Time, Ui,
};

#[derive(Clone)]
pub enum Msg {
    Date(Date),
    When(DateTimeValue),
}

fn picture() -> Image {
    let (width, height) = (64i32, 64i32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let dx = x - 32;
            let dy = y - 32;
            let circle = dx * dx + dy * dy < 24 * 24;
            let stripe = (x + y) / 8 % 2 == 0;
            pixels.extend_from_slice(if circle {
                if stripe {
                    &[0x30, 0x70, 0xc0, 0xff]
                } else {
                    &[0xe8, 0xf0, 0xff, 0xff]
                }
            } else {
                &[0xd4, 0xd0, 0xc8, 0xff]
            });
        }
    }
    Image::from_rgba(width as u32, height as u32, pixels).expect("a 64×64 picture")
}

pub struct App;

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Dates and pictures").size(460, 340);

        form.add(
            MonthCalendar::new()
                .with_date(Date::new(2026, 12, 31))
                .today(Date::new(2026, 12, 31))
                .bounds(12, 12, 220, 180)
                .on_change(Msg::Date),
        );
        form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .with_date(Some(Date::new(2026, 12, 31)))
                .bounds(250, 16, 160, 21)
                .on_change(Msg::When),
        );
        form.add(
            DateTimePicker::new(DtpStyle::Time)
                .with_time(Some(Time::new(9, 30, 0)))
                .bounds(250, 46, 160, 21)
                .on_change(Msg::When),
        );
        form.add(
            ImageView::new(picture())
                .center(true)
                .bounds(250, 92, 96, 96),
        );

        App
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
