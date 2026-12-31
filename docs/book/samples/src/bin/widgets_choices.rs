//! List boxes, combo boxes, spin edits, sliders, progress and scroll bars.

use bevel::{
    Application, ComboBox, ComboStyle, Handle, ListBox, ProgressBar, ScrollBar, SpinEdit, TrackBar,
    Ui,
};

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
        let mut form = ui.form().caption("Choices and ranges").size(520, 360);

        form.add(
            ListBox::new()
                .items(["Alpha", "Beta", "Gamma", "Delta"])
                .with_selected(1)
                .bounds(12, 12, 180, 126)
                .on_change(Msg::Picked),
        );
        let combo = form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Small", "Medium", "Large"])
                .with_selected(1)
                .bounds(212, 12, 180, 21)
                .on_change(Msg::Size),
        );
        form.add(
            ComboBox::new()
                .style(ComboStyle::DropDown)
                .items(["Chapter 1", "Chapter 2", "Chapter 3"])
                .with_selected(0)
                .bounds(212, 44, 180, 21)
                .on_change(Msg::Size),
        );
        form.add(
            SpinEdit::new()
                .range(0, 100)
                .with_value(25)
                .step(5)
                .bounds(212, 76, 90, 21)
                .on_change(Msg::Count),
        );

        form.add(
            TrackBar::horizontal()
                .with_range(0, 100)
                .with_position(60)
                .bounds(12, 168, 280, 32)
                .on_change(Msg::Level),
        );
        form.add(
            ProgressBar::horizontal()
                .with_range(0, 100)
                .with_position(60)
                .bounds(12, 212, 280, 20),
        );
        form.add(
            ScrollBar::vertical()
                .range(100, 20)
                .with_position(30)
                .bounds(430, 12, 17, 120)
                .on_change(Msg::Scroll),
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
