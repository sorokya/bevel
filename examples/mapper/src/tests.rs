//! The mapper in the test harness: its map view, palette, overview, background generation
//! and loading.

use std::time::Duration;

use bevel::{Key, Modifiers, MouseButton, Point, testing::Harness};

use super::*;

fn harness() -> Harness<Mapper> {
    Harness::<Mapper>::new(660, 500).unwrap()
}

/// Holds the next background generation at its start until the returned gate is opened.
fn generation_gate() -> std::sync::Arc<GenerationGate> {
    let gate = std::sync::Arc::new(GenerationGate::default());
    GENERATION_GATE.with(|cell| *cell.borrow_mut() = Some(gate.clone()));
    gate
}

/// The middle of tile (x, y) of the map view, on the desktop.
fn tile_point(h: &mut Harness<Mapper>, x: i32, y: i32) -> Point {
    let view = h.widget_rect(h.app().view).unwrap();
    let app = h.app();
    let size = TILE * app.zoom;
    view.origin() + Point::new(x * size + size / 2, y * size + size / 2) - app.scroll
}

/// Waits for background work to reach the state `done` describes, with a long overall
/// deadline. Background work runs on real threads and tasks, so it cannot be stepped by the
/// harness; polling until the condition holds keeps a loaded machine from turning a slow
/// message into a failed test.
fn wait_until(h: &mut Harness<Mapper>, done: impl Fn(&Harness<Mapper>) -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while !done(h) {
        assert!(
            std::time::Instant::now() < deadline,
            "timed out after 60 s waiting for the background work"
        );
        h.wait_for_message(Duration::from_millis(40));
    }
}

#[test]
fn the_sample_map() {
    let mut h = harness();
    h.assert_snapshot("mapper");
}

#[test]
fn painting_tiles_with_the_mouse() {
    let mut h = harness();
    let palette = h.widget_rect(h.app().palette).unwrap();
    // Rock is the fifth row of the palette.
    h.click(palette.origin() + Point::new(40, 2 + PALETTE_ROW * 4 + 10));
    assert_eq!(h.app().selected, Tile::Rock);
    let from = tile_point(&mut h, 10, 10);
    let to = tile_point(&mut h, 13, 10);
    h.drag(from, to);
    for x in 10..=13 {
        assert_eq!(h.app().map.get(x, 10), Some(Tile::Rock), "tile {x}, 10");
    }
    assert_eq!(h.app().map.get(14, 10), Some(Tile::Grass));
    h.assert_snapshot("mapper_painted");
}

#[test]
fn hovering_shows_the_tile() {
    let mut h = harness();
    let point = tile_point(&mut h, 3, 3);
    h.pointer_move(point);
    let view = h.app().view;
    assert_eq!(h.ui()[view].renderer().hover, Some((3, 3)));
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(0), Some("X: 3  Y: 3"));
    assert_eq!(h.ui()[status].text(1), Some("Water"));
}

#[test]
fn dragging_with_the_right_button_scrolls() {
    let mut h = harness();
    let view = h.widget_rect(h.app().view).unwrap();
    let start = view.origin() + Point::new(200, 200);
    h.pointer_move(start);
    h.mouse_button(MouseButton::Right, true);
    h.pointer_move(start - Point::new(50, 30));
    h.mouse_button(MouseButton::Right, false);
    assert_eq!(h.app().scroll, Point::new(50, 30));
    let hbar = h.app().hbar;
    assert_eq!(h.ui()[hbar].get_position(), 50);
}

#[test]
fn zoom_keeps_the_middle() {
    let mut h = harness();
    let view = h.app().view;
    h.focus_widget(view);
    // Scroll away from the corner first, at 200 %.
    let middle = |h: &Harness<Mapper>| {
        let app = h.app();
        let size = TILE * app.zoom;
        let center = app.scroll + Point::new(app.view_size.width / 2, app.view_size.height / 2);
        (center.x / size, center.y / size)
    };
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::NONE);
    let tile = middle(&h);
    h.press_key(Key::Char('='), Modifiers::NONE);
    assert_eq!(h.app().zoom, 3);
    assert_eq!(middle(&h), tile);
    h.press_key(Key::Char('-'), Modifiers::NONE);
    h.press_key(Key::Char('-'), Modifiers::NONE);
    assert_eq!(h.app().zoom, 1);
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(2), Some("Zoom: 100%"));
}

#[test]
fn generating_in_the_background() {
    let mut h = harness();
    let gate = generation_gate();
    h.press_key(Key::Char('g'), Modifiers::CTRL);
    assert!(h.app().generation.is_some());
    // The thread is still waiting at the gate, so the bar shows its initial progress.
    h.assert_snapshot("mapper_generating");
    gate.open();
    // Progress messages, then the map.
    wait_until(&mut h, |h| h.app().generation.is_none());
    assert_eq!((h.app().map.width, h.app().map.height), GENERATED);
    assert_eq!(h.app().name, "Generated #1");
}

#[test]
fn cancelling_generation() {
    let mut h = harness();
    let gate = generation_gate();
    h.press_key(Key::Char('g'), Modifiers::CTRL);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(h.app().generation.is_none());
    // Release the thread so it can see the cancel and stop.
    gate.open();
    // Late messages from the stopped thread change nothing.
    while h.wait_for_message(Duration::from_millis(100)) {}
    assert_eq!(h.app().name, "sample.map");
}

#[test]
fn opening_the_sample_with_a_task() {
    let mut h = harness();
    h.press_key(Key::Char('n'), Modifiers::CTRL);
    assert_eq!(h.app().name, "Untitled");
    h.press_key(Key::Char('o'), Modifiers::CTRL);
    wait_until(&mut h, |h| h.app().name == "sample.map");
    assert_eq!(h.app().name, "sample.map");
}

#[test]
fn the_overview_moves_the_view() {
    let mut h = harness();
    let overview = h.widget_rect(h.app().overview).unwrap();
    let (scale, origin) = h.app().overview_scale();
    // The far bottom-right corner: the view scrolls as far as it goes.
    h.click(overview.origin() + origin + Point::new(47 * scale, 31 * scale));
    let total = h.app().map_pixels();
    let size = h.app().view_size;
    assert_eq!(
        h.app().scroll,
        Point::new(total.width - size.width, total.height - size.height)
    );
}

#[test]
fn the_menu_works_while_the_view_has_the_focus() {
    let mut h = harness();
    let point = tile_point(&mut h, 4, 4);
    h.click(point);
    assert!(h.has_focus(h.app().view));
    h.press_key(Key::Char('v'), Modifiers::ALT);
    h.press_key(Key::Char('a'), Modifiers::NONE);
    assert!(h.app().animate);
    let view = h.app().view;
    assert!(h.ui()[view].is_animating());
}

#[test]
fn the_zoom_track_bar() {
    let mut h = harness();
    let zoom_bar = h.app().zoom_bar;
    let rect = h.widget_rect(zoom_bar).unwrap();
    // Positions 1..4 over a 124-pixel bar: the thumb's middle at 13, 45, 78, 110.
    h.drag(
        rect.origin() + Point::new(45, 10),
        rect.origin() + Point::new(110, 10),
    );
    assert_eq!(h.app().zoom, 4);
    assert!(h.has_focus(zoom_bar));
    h.press_key(Key::Left, Modifiers::NONE);
    assert_eq!(h.app().zoom, 3);
    // Zooming another way moves the thumb.
    h.press_key(Key::Char('-'), Modifiers::CTRL);
    assert_eq!(h.ui()[zoom_bar].get_position(), 2);
}

/// The View menu drops down over the map: the viewport's texture is layered like any widget.
#[test]
fn a_menu_over_the_map() {
    let mut h = harness();
    h.press_key(Key::Char('v'), Modifiers::ALT);
    h.assert_snapshot("mapper_menu");
}

#[test]
fn the_wheel_scrolls_both_ways_and_zooms() {
    let mut h = harness();
    let point = tile_point(&mut h, 5, 5);
    // A notch toward the user: 3 lines, a tile each.
    h.wheel(point, -1);
    assert_eq!(h.app().scroll, Point::new(0, 48));
    // The horizontal wheel, rightward.
    h.hwheel(point, 1);
    assert_eq!(h.app().scroll, Point::new(48, 48));
    // Shift and the wheel scroll sideways too, as on Windows.
    h.hold(Modifiers::SHIFT);
    h.wheel(point, 1);
    assert_eq!(h.app().scroll, Point::new(0, 48));
    // Ctrl and the wheel zoom.
    h.hold(Modifiers::CTRL);
    h.wheel(point, 1);
    assert_eq!(h.app().zoom, 3);
}
