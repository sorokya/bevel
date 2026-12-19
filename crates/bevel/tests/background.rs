//! Background work: messages from threads, tasks and timers reach `update` (DESIGN.md §3.4).

#![cfg(not(target_arch = "wasm32"))]

use std::{sync::mpsc, time::Duration};

use bevel::{Application, Label, Task, Ui, testing::Harness};

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Start,
    FromThread(u32),
    Loaded(String),
    Tick,
    Abort,
}

struct App {
    log: Vec<Msg>,
    label: bevel::Handle<Label>,
    task: Option<Task>,
    release: Option<mpsc::Sender<()>>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui.form().caption("Background").size(200, 80);
        let label = form.add(Label::new("Idle").bounds(8, 8, 150, 13));
        Self {
            log: Vec::new(),
            label,
            task: None,
            release: None,
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        self.log.push(message.clone());
        match message {
            Msg::Start => {
                let sender = ui.sender();
                std::thread::spawn(move || {
                    for n in 1..=3 {
                        sender.send(Msg::FromThread(n));
                    }
                });
            }
            Msg::Loaded(text) => ui[self.label].set_caption(text),
            Msg::Abort => {
                let (release, wait) = mpsc::channel::<()>();
                self.release = Some(release);
                self.task = Some(ui.spawn(async move {
                    let _ = wait.recv();
                    Msg::Loaded("too late".into())
                }));
            }
            _ => {}
        }
    }
}

/// Waits for `count` messages from real threads, with a long overall deadline: a loaded
/// machine can delay a thread, but it cannot turn a slow message into a failure.
fn wait_for(h: &mut Harness<App>, count: usize) {
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while h.app().log.len() < count {
        assert!(
            std::time::Instant::now() < deadline,
            "no message came within 60 s"
        );
        h.wait_for_message(Duration::from_millis(40));
    }
}

#[test]
fn a_thread_sends_messages_in_order() {
    let mut h = Harness::<App>::new(220, 100).unwrap();
    h.send(Msg::Start);
    wait_for(&mut h, 4);
    assert_eq!(
        h.app().log,
        [
            Msg::Start,
            Msg::FromThread(1),
            Msg::FromThread(2),
            Msg::FromThread(3)
        ]
    );
}

#[test]
fn a_task_delivers_its_output() {
    let mut h = Harness::<App>::new(220, 100).unwrap();
    let task = h.ui().spawn(async {
        let text = String::from("Loaded ") + "map";
        Msg::Loaded(text)
    });
    wait_for(&mut h, 1);
    assert_eq!(h.app().log, [Msg::Loaded("Loaded map".into())]);
    assert!(task.is_finished());
    let label = h.app().label;
    assert_eq!(h.ui()[label].caption(), "Loaded map");
}

#[test]
fn an_aborted_task_sends_nothing() {
    let mut h = Harness::<App>::new(220, 100).unwrap();
    h.send(Msg::Abort);
    let task = h.app().task.clone().unwrap();
    task.abort();
    // The future is still blocked in `recv`: releasing it lets it finish, but its message
    // is dropped.
    if let Some(release) = &h.app().release {
        // The aborted task may already have finished under load, so the receiver can be
        // gone; the test only cares that nothing reaches the app.
        let _ = release.send(());
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while !task.is_finished() {
        assert!(
            std::time::Instant::now() < deadline,
            "the aborted task did not finish within 60 s"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(task.is_finished());
    assert!(!h.wait_for_message(Duration::from_millis(50)));
    assert_eq!(h.app().log, [Msg::Abort]);
}

#[test]
fn timers_tick_until_killed() {
    let mut h = Harness::<App>::new(220, 100).unwrap();
    let timer = h.ui().set_timer(Duration::from_millis(50), Msg::Tick);
    // `run_timers` fires each pending timer once.
    h.run_timers();
    h.run_timers();
    assert_eq!(h.app().log, [Msg::Tick, Msg::Tick]);
    assert!(h.ui().kill_timer(timer));
    assert!(!h.ui().kill_timer(timer));
    h.run_timers();
    assert_eq!(h.app().log.len(), 2);
}

#[test]
fn a_real_timer_coalesces_missed_ticks() {
    let mut h = Harness::<App>::new(220, 100).unwrap();
    h.ui().set_timer(Duration::from_millis(10), Msg::Tick);
    // Busy for ten intervals: the next check fires one tick, not ten.
    std::thread::sleep(Duration::from_millis(100));
    h.fire_due_timers();
    assert_eq!(h.app().log, [Msg::Tick]);
    h.fire_due_timers();
    assert_eq!(h.app().log, [Msg::Tick]);
}
