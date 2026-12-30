//! The shared touchpad scroll/pinch helper: tiny deltas accumulate into zoom steps,
//! plain scroll pans by default and zooms on views configured with `scroll_zooms(true)`.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    GesturePhase, Modifiers, MouseKind, ScrollSource, ScrollZoom, ScrollZoomAction,
    testing::command_modifiers,
};

fn wheel(x: f64, y: f64, source: ScrollSource) -> MouseKind {
    MouseKind::WheelPixels { x, y, source }
}

#[test]
fn ctrl_touchpad_scroll_and_pinch_accumulate_into_few_zoom_steps() {
    let mut gesture = ScrollZoom::new();
    // A gentle swipe: five 2 px events do not zoom; the sixth crosses one step.
    for _ in 0..5 {
        assert_eq!(
            gesture.handle(
                wheel(0.0, -2.0, ScrollSource::Touchpad),
                command_modifiers()
            ),
            ScrollZoomAction::None
        );
    }
    assert_eq!(
        gesture.handle(
            wheel(0.0, -6.0, ScrollSource::Touchpad),
            command_modifiers()
        ),
        ScrollZoomAction::Zoom { steps: 1 }
    );
    // A long swipe does not jump from 100% to 1600%: 30 px is two steps.
    let mut long = ScrollZoom::new();
    assert_eq!(
        long.handle(
            wheel(0.0, 30.0, ScrollSource::Touchpad),
            command_modifiers()
        ),
        ScrollZoomAction::Zoom { steps: -2 }
    );

    // Pinch works without Ctrl and accumulates small scale changes; start/end reset.
    assert_eq!(
        gesture.handle(
            MouseKind::Zoom {
                delta: 0.0,
                phase: GesturePhase::Started
            },
            Modifiers::NONE
        ),
        ScrollZoomAction::None
    );
    let mut steps = 0;
    for _ in 0..4 {
        if let ScrollZoomAction::Zoom { steps: step } = gesture.handle(
            MouseKind::Zoom {
                delta: 0.05,
                phase: GesturePhase::Moved,
            },
            Modifiers::NONE,
        ) {
            steps += step;
        }
    }
    assert_eq!(steps, 1, "four 0.05 pinches make one step, not four");
    assert_eq!(
        gesture.handle(
            MouseKind::Zoom {
                delta: 0.5,
                phase: GesturePhase::Ended
            },
            Modifiers::NONE
        ),
        ScrollZoomAction::None
    );
}

#[test]
fn plain_scroll_pans_by_default_and_zooms_with_scroll_zooms() {
    let mut touchpad = ScrollZoom::new();
    assert_eq!(
        touchpad.handle(wheel(3.0, -8.0, ScrollSource::Touchpad), Modifiers::NONE),
        ScrollZoomAction::Pan { x: 3.0, y: -8.0 }
    );
    // A high-resolution physical wheel scrolls the view by default...
    let mut view = ScrollZoom::new();
    assert_eq!(
        view.handle(wheel(0.0, -8.0, ScrollSource::Wheel), Modifiers::NONE),
        ScrollZoomAction::Pan { x: 0.0, y: -8.0 }
    );

    // ...or zooms on a view without scroll bars when configured.
    // Turned away from the user (positive y) it zooms in, like a notched wheel.
    let mut map = ScrollZoom::new().scroll_zooms(true);
    assert_eq!(
        map.handle(wheel(0.0, 8.0, ScrollSource::Wheel), Modifiers::NONE),
        ScrollZoomAction::None
    );
    assert_eq!(
        map.handle(wheel(0.0, 7.0, ScrollSource::Wheel), Modifiers::NONE),
        ScrollZoomAction::Zoom { steps: 1 }
    );
    // A touchpad has the opposite sign: with natural scrolling, fingers moving up give
    // negative y, which zooms in.
    assert_eq!(
        map.handle(wheel(2.0, 15.0, ScrollSource::Touchpad), Modifiers::NONE),
        ScrollZoomAction::Zoom { steps: -1 }
    );
    assert_eq!(
        map.handle(wheel(2.0, -30.0, ScrollSource::Touchpad), Modifiers::NONE),
        ScrollZoomAction::Zoom { steps: 2 }
    );
    // Ctrl+scroll still zooms on a default scroll-bar view.
    assert_eq!(
        touchpad.handle(
            wheel(0.0, -15.0, ScrollSource::Touchpad),
            command_modifiers()
        ),
        ScrollZoomAction::Zoom { steps: 1 }
    );
}
