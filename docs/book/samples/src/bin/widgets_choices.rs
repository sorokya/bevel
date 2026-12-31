//! List boxes, combo boxes, spin edits, sliders, progress and scroll bars.

use bevel::{
    Application, ComboBox, ComboStyle, Handle, ListBox, ProgressBar, ScrollBar, SpinEdit, TrackBar,
    Ui,
};

const WIDTH: i32 = 440;
const HEIGHT: i32 = 202;
const MARGIN: i32 = 11;

#[derive(Clone)]
pub enum Msg {
    Picked(Option<usize>),
    Size(Option<usize>),
    Count(i32),
    Level(i32),
    Scroll(i32),
}

pub struct App {
    combo: Handle<ComboBox<Msg>>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui
            .form()
            .caption("Choices and ranges")
            .client_size(WIDTH, HEIGHT);

        form.add(
            ListBox::new()
                .items(["Alpha", "Beta", "Gamma", "Delta"])
                .with_selected(1)
                .bounds(MARGIN, MARGIN, 170, 112)
                .on_change(Msg::Picked),
        );
        let middle = 193;
        let scroll_x = WIDTH - MARGIN - 17;
        let combo_width = scroll_x - 8 - middle;
        let combo = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Small", "Medium", "Large"])
                .with_selected(1)
                .bounds(middle, MARGIN, combo_width, 21)
                .on_change(Msg::Size),
        );
        form.add(
            ComboBox::new()
                .style(ComboStyle::DropDown)
                .items(["Chapter 1", "Chapter 2", "Chapter 3"])
                .with_selected(0)
                .bounds(middle, 40, combo_width, 21)
                .on_change(Msg::Size),
        );
        form.add(
            SpinEdit::new()
                .range(0, 100)
                .with_value(25)
                .step(5)
                .bounds(middle, 69, 90, 21)
                .on_change(Msg::Count),
        );
        form.add(
            ScrollBar::vertical()
                .range(100, 20)
                .with_position(30)
                .bounds(scroll_x, MARGIN, 17, 112)
                .on_change(Msg::Scroll),
        );

        form.add(
            TrackBar::horizontal()
                .with_range(0, 100)
                .with_position(60)
                .bounds(MARGIN, 131, WIDTH - 2 * MARGIN, 30)
                .on_change(Msg::Level),
        );
        form.add(
            ProgressBar::horizontal()
                .with_range(0, 100)
                .with_position(60)
                .bounds(MARGIN, 173, WIDTH - 2 * MARGIN, 18),
        );

        App { combo }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        if let Msg::Size(Some(row)) = message {
            let label = format!("Selected row {row}");
            ui[self.combo].set_text(label);
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
