//! Track bars and progress bars: their look in both schemes, keys, dragging and paging.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Handle, Key, Label, Modifiers, Point, ProgressBar, Scheme, TickMarks, TrackBar,
    Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Changed(i32),
}

struct App {
    log: Vec<Msg>,
    vcl: Handle<TrackBar<Msg>>,
    thin: Handle<TrackBar<Msg>>,
    progress: Handle<ProgressBar>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Ranges").position(4, 4).size(472, 312);
        // VCL's default track bar first: it has the focus.
        let vcl = form.add(
            TrackBar::horizontal()
                .bounds(8, 8, 150, 45)
                .with_position(3)
                .on_change(Msg::Changed),
        );
        // Control Panel's Keyboard dialog: 4 positions, the 4-pixel groove.
        let thin = form.add(
            TrackBar::horizontal()
                .bounds(166, 8, 201, 29)
                .wide_channel(false)
                .with_range(0, 3)
                .with_position(3)
                .on_change(Msg::Changed),
        );
        form.add(
            TrackBar::horizontal()
                .bounds(166, 44, 201, 29)
                .wide_channel(false)
                .with_range(0, 31)
                .with_position(12),
        );
        form.add(
            TrackBar::horizontal()
                .bounds(8, 60, 150, 45)
                .tick_marks(TickMarks::Both)
                .wide_channel(false)
                .with_position(5),
        );
        form.add(
            TrackBar::horizontal()
                .bounds(8, 110, 150, 45)
                .tick_marks(TickMarks::TopLeft)
                .with_position(10),
        );
        form.add(
            TrackBar::horizontal()
                .bounds(166, 80, 201, 29)
                .tick_marks(TickMarks::None)
                .wide_channel(false)
                .with_position(7),
        );
        form.add(
            TrackBar::horizontal()
                .bounds(166, 116, 201, 29)
                .wide_channel(false)
                .with_range(0, 3)
                .with_position(1)
                .enabled(false),
        );
        form.add(
            TrackBar::vertical()
                .bounds(376, 8, 45, 150)
                .with_position(4),
        );
        form.add(
            TrackBar::vertical()
                .bounds(424, 8, 36, 150)
                .tick_marks(TickMarks::Both)
                .wide_channel(false)
                .with_range(0, 5)
                .with_position(2),
        );
        form.add(Label::new("Copying files...").bounds(8, 166, 200, 13));
        let progress = form.add(
            ProgressBar::horizontal()
                .bounds(8, 184, 150, 16)
                .with_position(42),
        );
        form.add(
            ProgressBar::horizontal()
                .bounds(166, 184, 201, 16)
                .with_position(100),
        );
        form.add(
            ProgressBar::horizontal()
                .bounds(8, 208, 150, 18)
                .with_position(10)
                .smooth(true),
        );
        form.add(
            ProgressBar::horizontal()
                .bounds(166, 208, 201, 13)
                .with_position(63),
        );
        form.add(
            ProgressBar::vertical()
                .bounds(376, 166, 16, 100)
                .with_position(55),
        );
        Self {
            log: Vec::new(),
            vcl,
            thin,
            progress,
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        self.log.push(message);
    }
}

fn harness() -> Harness<App> {
    Harness::<App>::new(480, 320).unwrap()
}

#[test]
fn track_and_progress_bars_in_both_schemes() {
    let mut h = harness();
    // Keyboard use shows the focus rectangle.
    h.press_key(Key::Tab, Modifiers::NONE);
    h.press_key(Key::Tab, Modifiers::SHIFT);
    h.assert_snapshot("ranges_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("ranges_classic");
}

#[test]
fn keys_move_the_thumb() {
    let mut h = harness();
    let vcl = h.app().vcl;
    assert!(h.has_focus(vcl));
    for (key, position) in [
        (Key::Right, 4),
        (Key::Down, 5),
        (Key::Left, 4),
        (Key::PageDown, 6),
        (Key::PageUp, 4),
        (Key::End, 10),
        (Key::Right, 10),
        (Key::Home, 0),
        (Key::Up, 0),
    ] {
        h.press_key(key, Modifiers::NONE);
        assert_eq!(h.ui()[vcl].position(), position, "after {key:?}");
    }
    // A message for every change, none for keys that change nothing.
    assert_eq!(
        h.app().log,
        [4, 5, 4, 6, 4, 10, 0].map(Msg::Changed).to_vec()
    );
}

#[test]
fn dragging_the_thumb() {
    let mut h = harness();
    let rect = h.widget_rect(h.app().thin).unwrap();
    let thin = h.app().thin;
    // The thumb at 3 is 182..193 across; grab its middle and drag to the second tick.
    let from = rect.origin() + Point::new(187, 12);
    h.drag(from, rect.origin() + Point::new(71, 12));
    assert_eq!(h.ui()[thin].position(), 1);
    assert!(h.has_focus(thin));
    // Dragging past the end stops there.
    h.drag(
        rect.origin() + Point::new(71, 12),
        rect.origin() + Point::new(-100, 40),
    );
    assert_eq!(h.ui()[thin].position(), 0);
    assert_eq!(h.app().log, [Msg::Changed(1), Msg::Changed(0)]);
}

#[test]
fn holding_the_groove_pages_to_the_pointer() {
    let mut h = harness();
    let vcl = h.app().vcl;
    let rect = h.widget_rect(vcl).unwrap();
    // Thumb at 3; press near position 9 on the groove.
    h.pointer_move(rect.origin() + Point::new(124, 10));
    h.pointer_down();
    assert_eq!(h.ui()[vcl].position(), 5);
    h.run_timers();
    assert_eq!(h.ui()[vcl].position(), 7);
    h.run_timers();
    assert_eq!(h.ui()[vcl].position(), 9);
    // The thumb is under the pointer now: it stays.
    h.run_timers();
    assert_eq!(h.ui()[vcl].position(), 9);
    h.pointer_up();
    // Below the thumb's reach is not the groove.
    h.click(rect.origin() + Point::new(20, 30));
    assert_eq!(h.ui()[vcl].position(), 9);
}

#[test]
fn progress_steps() {
    let mut h = harness();
    let progress = h.app().progress;
    let bar = &mut h.ui()[progress];
    assert_eq!(bar.range(), (0, 100));
    bar.set_position(95);
    bar.step_it();
    assert_eq!(bar.position(), 4);
    bar.set_position(250);
    assert_eq!(bar.position(), 100);
}
