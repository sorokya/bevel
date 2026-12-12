//! Test helper for `tools/linux-ui`: creates one Wayland virtual pointer (the wlroots
//! `zwlr_virtual_pointer_v1` protocol) and keeps it alive, so the compositor's seat has a
//! pointer and clients see ordinary pointer events. Tools like `wlrctl` create a pointer per
//! command, which makes the seat's pointer capability come and go.
//!
//! Reads commands from stdin, one per line, and prints `ok` after each:
//!
//! ```text
//! move <x> <y>     absolute position in output pixels
//! down / up        left button
//! click            down and up
//! right-click      the right button, down and up
//! right-down / right-up
//! wheel <notches>  turns the wheel: positive is away from the user (scrolls up)
//! hwheel <notches> turns the horizontal wheel: positive is to the right
//! ```

#[cfg(target_os = "linux")]
fn main() {
    if let Err(error) = linux::run() {
        eprintln!("wl-input: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("wl-input only runs on Linux");
    std::process::exit(1);
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        io::{BufRead, Write},
        time::Instant,
    };

    use wayland_client::{
        Connection, Dispatch, QueueHandle, delegate_noop,
        globals::{GlobalListContents, registry_queue_init},
        protocol::{
            wl_pointer::{Axis, AxisSource, ButtonState},
            wl_registry,
        },
    };
    use wayland_protocols_wlr::virtual_pointer::v1::client::{
        zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
        zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
    };

    /// Linux's `BTN_LEFT` and `BTN_RIGHT`.
    const BTN_LEFT: u32 = 0x110;
    const BTN_RIGHT: u32 = 0x111;

    struct State;

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut Self,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    delegate_noop!(State: ignore ZwlrVirtualPointerManagerV1);
    delegate_noop!(State: ignore ZwlrVirtualPointerV1);

    type Error = Box<dyn std::error::Error>;

    pub fn run() -> Result<(), Error> {
        let width: u32 = std::env::var("WL_INPUT_WIDTH").map_or(Ok(1024), |v| v.parse())?;
        let height: u32 = std::env::var("WL_INPUT_HEIGHT").map_or(Ok(768), |v| v.parse())?;

        let connection = Connection::connect_to_env()?;
        let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
        let handle = queue.handle();
        let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&handle, 1..=2, ())?;
        let pointer = manager.create_virtual_pointer(None, &handle, ());
        queue.roundtrip(&mut State)?;

        let started = Instant::now();
        let time = || started.elapsed().as_millis() as u32;
        let button = |which, state| {
            pointer.button(time(), which, state);
            pointer.frame();
        };
        let mut stdout = std::io::stdout();
        for line in std::io::stdin().lock().lines() {
            let line = line?;
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["move", x, y] => {
                    pointer.motion_absolute(time(), x.parse()?, y.parse()?, width, height);
                    pointer.frame();
                }
                ["down"] => button(BTN_LEFT, ButtonState::Pressed),
                ["up"] => button(BTN_LEFT, ButtonState::Released),
                ["click"] => {
                    button(BTN_LEFT, ButtonState::Pressed);
                    button(BTN_LEFT, ButtonState::Released);
                }
                ["right-click"] => {
                    button(BTN_RIGHT, ButtonState::Pressed);
                    button(BTN_RIGHT, ButtonState::Released);
                }
                ["right-down"] => button(BTN_RIGHT, ButtonState::Pressed),
                ["right-up"] => button(BTN_RIGHT, ButtonState::Released),
                ["wheel", notches] => {
                    // Wayland's axis runs the other way: positive scrolls down. One notch is
                    // 15 units, as libinput reports a wheel's.
                    let notches: i32 = notches.parse()?;
                    pointer.axis_source(AxisSource::Wheel);
                    pointer.axis_discrete(
                        time(),
                        Axis::VerticalScroll,
                        f64::from(-15 * notches),
                        -notches,
                    );
                    pointer.frame();
                }
                ["hwheel", notches] => {
                    // Positive is to the right on Wayland's horizontal axis.
                    let notches: i32 = notches.parse()?;
                    pointer.axis_source(AxisSource::Wheel);
                    pointer.axis_discrete(
                        time(),
                        Axis::HorizontalScroll,
                        f64::from(15 * notches),
                        notches,
                    );
                    pointer.frame();
                }
                [] => continue,
                _ => return Err(format!("unknown command `{line}`").into()),
            }
            queue.roundtrip(&mut State)?;
            writeln!(stdout, "ok")?;
            stdout.flush()?;
        }
        Ok(())
    }
}
