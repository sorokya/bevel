//! The shared touchpad scroll/pinch helper: tiny deltas accumulate into zoom steps and
//! plain two-finger scroll stays a pan.

use bevel::{GesturePhase, Modifiers, MouseKind, ScrollSource, ScrollZoom, ScrollZoomAction};

fn wheel(x: f64, y: f64, source: ScrollSource) -> MouseKind {
    MouseKind::WheelPixels { x, y, source }
}

#[test]
fn ctrl_touchpad_scroll_and_pinch_accumulate_into_few_zoom_steps() {
    let mut gesture = ScrollZoom::new();
    // A gentle swipe: five 2 px events do not zoom; the sixth crosses one step.
    for _ in 0..5 {
        assert_eq!(
            gesture.handle(wheel(0.0, -2.0, ScrollSource::Touchpad), Modifiers::CTRL),
            ScrollZoomAction::None
        );
    }
    assert_eq!(
        gesture.handle(wheel(0.0, -6.0, ScrollSource::Touchpad), Modifiers::CTRL),
        ScrollZoomAction::Zoom { steps: 1 }
    );
    // A long swipe does not jump from 100% to 1600%: 30 px is two steps.
    let mut long = ScrollZoom::new();
    assert_eq!(
        long.handle(wheel(0.0, 30.0, ScrollSource::Touchpad), Modifiers::CTRL),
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
fn plain_two_finger_scroll_pans_while_wheel_pixels_zoom_only_for_the_map_style() {
    let mut touchpad = ScrollZoom::new();
    assert_eq!(
        touchpad.handle(wheel(3.0, -8.0, ScrollSource::Touchpad), Modifiers::NONE),
        ScrollZoomAction::Pan { x: 3.0, y: -8.0 }
    );
    // A high-resolution physical wheel scrolls the view by default...
    let mut preview = ScrollZoom::new();
    assert_eq!(
        preview.handle(wheel(0.0, -8.0, ScrollSource::Wheel), Modifiers::NONE),
        ScrollZoomAction::Pan { x: 0.0, y: -8.0 }
    );
    // ...or zooms on a map-style view when configured.
    let mut map = ScrollZoom::new().wheel_pixels_zoom(true);
    assert_eq!(
        map.handle(wheel(0.0, -8.0, ScrollSource::Wheel), Modifiers::NONE),
        ScrollZoomAction::None
    );
    assert_eq!(
        map.handle(wheel(0.0, -7.0, ScrollSource::Wheel), Modifiers::NONE),
        ScrollZoomAction::Zoom { steps: 1 }
    );
    // Touchpad plain scroll still pans on the map-style view.
    assert_eq!(
        map.handle(wheel(2.0, 4.0, ScrollSource::Touchpad), Modifiers::NONE),
        ScrollZoomAction::Pan { x: 2.0, y: 4.0 }
    );
}
