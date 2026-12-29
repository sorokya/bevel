//! Deterministic headless time: timers and tooltip delays read only the virtual clock.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{Application, Button, Font, FormId, Handle, Label, Point, Ui, testing::Harness};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

struct ClockApp {
    #[allow(dead_code)]
    form: FormId,
    label: Handle<Label>,
    ticks: u32,
}

impl Application for ClockApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid font"));
        ui.set_timer(std::time::Duration::from_millis(100), ());
        let mut form = ui.form().caption("Clock").position(10, 10).size(240, 140);
        let label = form.add(Label::new("0").bounds(8, 8, 100, 14));
        form.add(Button::new("OK").bounds(8, 40, 75, 23));
        Self {
            form: form.id(),
            label,
            ticks: 0,
        }
    }

    fn update(&mut self, _message: (), ui: &mut Ui<()>) {
        self.ticks += 1;
        ui[self.label].set_caption(self.ticks.to_string());
    }
}

#[test]
fn virtual_clock_drives_timers_and_tooltips_without_wall_time() {
    let mut h = Harness::<ClockApp>::new(320, 220).expect("a GPU adapter");
    h.use_virtual_clock();
    let label = h.app().label;
    let button = h.widgets::<Button<()>>()[0];
    h.ui()[button].set_hint("A hint");
    let point = Point::new(
        h.widget_rect(button).expect("button shown").x + 4,
        h.widget_rect(button).expect("button shown").y + 4,
    );
    assert_eq!(h.ui()[label].caption(), "0");
    h.fire_due_timers();
    assert_eq!(
        h.ui()[label].caption(),
        "0",
        "no timer fires before its interval"
    );

    h.set_elapsed(std::time::Duration::from_millis(100));
    h.fire_due_timers();
    assert_eq!(h.ui()[label].caption(), "1");
    assert!(!h.ui().has_tooltip());

    h.set_elapsed(std::time::Duration::from_millis(200));
    h.pointer_move(point);
    h.fire_due_timers();
    assert!(!h.ui().has_tooltip(), "tooltip waits for its delay");
    h.set_elapsed(std::time::Duration::from_millis(800));
    h.fire_due_timers();
    assert!(
        h.ui().has_tooltip(),
        "tooltip shows once the virtual delay passes"
    );
    assert_eq!(h.ui()[label].caption(), "3");
    h.set_elapsed(std::time::Duration::from_millis(900));
    h.fire_due_timers();
    assert_eq!(h.ui()[label].caption(), "4");
}
