//! Background work: a spawned future plus a timer that reports progress.

use std::time::Duration;

use bevel::{Application, Button, Handle, Label, ProgressBar, Task, TimerId, Ui};

const WIDTH: i32 = 300;
const HEIGHT: i32 = 95;
const MARGIN: i32 = 11;
const BUTTON_WIDTH: i32 = 75;
const BUTTON_HEIGHT: i32 = 23;

#[derive(Clone)]
pub enum Msg {
    Start,
    Tick,
    Done(u64),
    Stop,
}

pub struct App {
    status: Handle<Label>,
    bar: Handle<ProgressBar>,
    task: Option<Task>,
    timer: Option<TimerId>,
    ticks: u32,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui
            .form()
            .caption("Background work")
            .client_size(WIDTH, HEIGHT);
        form.add(
            Button::new("&Start")
                .default(true)
                .bounds(MARGIN, MARGIN, BUTTON_WIDTH, BUTTON_HEIGHT)
                .on_click(Msg::Start),
        );
        form.add(
            Button::new("S&top")
                .bounds(
                    MARGIN + BUTTON_WIDTH + 8,
                    MARGIN,
                    BUTTON_WIDTH,
                    BUTTON_HEIGHT,
                )
                .on_click(Msg::Stop),
        );
        let bar = form.add(
            ProgressBar::horizontal()
                .with_range(0, 100)
                .with_position(0)
                .bounds(MARGIN, 42, WIDTH - 2 * MARGIN, 18),
        );
        let status = form.add(Label::new("Ready.").bounds(MARGIN, 68, WIDTH - 2 * MARGIN, 16));
        App {
            status,
            bar,
            task: None,
            timer: None,
            ticks: 0,
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::Start => {
                if let Some(timer) = self.timer.take() {
                    ui.kill_timer(timer);
                }
                if let Some(task) = self.task.take() {
                    task.abort();
                }
                self.ticks = 0;
                ui[self.bar].set_position(0);
                ui[self.status].set_caption("Working...");
                self.task = Some(ui.spawn(async {
                    let sum: u64 = (1..=20_000_000u64).sum();
                    Msg::Done(sum)
                }));
                self.timer = Some(ui.set_timer(Duration::from_millis(100), Msg::Tick));
            }
            Msg::Tick => {
                self.ticks = self.ticks.saturating_add(1);
                ui[self.bar].set_position((self.ticks as i32 * 4).min(95));
                ui[self.status].set_caption(format!("Working... {} ms", self.ticks * 100));
            }
            Msg::Done(sum) => {
                if let Some(timer) = self.timer.take() {
                    ui.kill_timer(timer);
                }
                self.task = None;
                ui[self.bar].set_position(100);
                ui[self.status].set_caption(format!("Finished: sum is {sum}."));
            }
            Msg::Stop => {
                if let Some(task) = self.task.take() {
                    task.abort();
                }
                if let Some(timer) = self.timer.take() {
                    ui.kill_timer(timer);
                }
                ui[self.status].set_caption("Stopped.");
            }
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
