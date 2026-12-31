//! Calendar, date and time pickers, and a picture view.

use bevel::{
    Application, Date, DateTimePicker, DateTimeValue, DtpStyle, Image, ImageView, MonthCalendar,
    Time, Ui,
};

const WIDTH: i32 = 420;
const HEIGHT: i32 = 202;
const MARGIN: i32 = 11;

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
            let sun = (dx - 10) * (dx - 10) + (dy + 12) * (dy + 12) < 9 * 9;
            let hill = y > 34 + (x - 20) / 5 && y > 38 - (x - 40) / 4;
            let color = if sun {
                [0xf0, 0xc0, 0x30, 0xff]
            } else if hill {
                [0x40, 0x90, 0x60, 0xff]
            } else if y < 40 {
                [0x88, 0xb8, 0xf0, 0xff]
            } else {
                [0x40, 0x78, 0xc0, 0xff]
            };
            pixels.extend_from_slice(&color);
        }
    }
    Image::from_rgba(width as u32, height as u32, pixels).expect("a 64×64 picture")
}

pub struct App;

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui
            .form()
            .caption("Dates and pictures")
            .client_size(WIDTH, HEIGHT);

        form.add(
            MonthCalendar::new()
                .with_date(Date::new(2026, 12, 31))
                .today(Date::new(2026, 12, 31))
                .bounds(MARGIN, MARGIN, 220, 180)
                .on_change(Msg::Date),
        );
        let column_x = 246;
        let column_width = WIDTH - MARGIN - column_x;
        form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .with_date(Some(Date::new(2026, 12, 31)))
                .bounds(column_x, MARGIN, column_width, 21)
                .on_change(Msg::When),
        );
        form.add(
            DateTimePicker::new(DtpStyle::Time)
                .with_time(Some(Time::new(9, 30, 0)))
                .bounds(column_x, 39, column_width, 21)
                .on_change(Msg::When),
        );
        form.add(
            ImageView::new(picture())
                .center(true)
                .bounds(column_x, 72, column_width, 96),
        );

        App
    }

    fn update(&mut self, _message: Msg, _ui: &mut Ui<Msg>) {}
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
