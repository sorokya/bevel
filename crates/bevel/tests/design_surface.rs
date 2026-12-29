//! The `DesignSurface` widget: selection, dragging, resizing, rubber band, keyboard edits,
//! palette creation, scrolling and themed snapshots.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, CheckBox, DesignCreate, DesignEvent, DesignId, DesignItem, DesignKeyboard,
    DesignSurface, Menu, MenuItem, Modifiers, Point, Rect, ScrollBox, Theme, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

const FORM: (i32, i32) = (360, 250);

struct Design {
    surface: bevel::Handle<DesignSurface<DesignEvent>>,
    events: Vec<DesignEvent>,
}

fn surface_items() -> Vec<DesignItem<DesignEvent>> {
    // Surface coordinates on the form's grid: the form's client origin is (26, 48) and the
    // first grid point is 4 px inside it, at (30, 52).
    vec![
        DesignItem::control(1, Rect::new(46, 60, 64, 40), Button::new("OK")),
        DesignItem::control(2, Rect::new(142, 60, 64, 40), CheckBox::new("Show grid")),
        DesignItem::component(3, Rect::new(257, 204, 32, 32), "Timer1"),
    ]
}

impl Application for Design {
    type Message = DesignEvent;

    fn init(ui: &mut Ui<DesignEvent>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("a font"));
        let mut form = ui.form().caption("Designer").position(4, 4).size(560, 460);
        let surface = form.add(
            DesignSurface::new()
                .bounds(8, 8, 520, 420)
                .form_caption("Form1")
                .form_size(FORM.0, FORM.1)
                .on_event(|event| event),
        );
        ui[surface].set_items(surface_items());
        Design {
            surface,
            events: Vec::new(),
        }
    }

    fn update(&mut self, message: DesignEvent, _ui: &mut Ui<DesignEvent>) {
        self.events.push(message);
    }
}

fn harness() -> Harness<Design> {
    Harness::new(600, 500).expect("a GPU adapter")
}

fn surface_rect(h: &Harness<Design>) -> Rect {
    h.widget_rect(h.app().surface)
        .expect("the surface is shown")
}

fn item_point(h: &mut Harness<Design>, id: u32) -> Point {
    let surface = h.app().surface;
    let local = h.ui()[surface]
        .item_rect(DesignId::new(id))
        .expect("the item exists");
    let origin = surface_rect(h).origin();
    Point::new(
        origin.x + local.x + local.width / 2,
        origin.y + local.y + local.height / 2,
    )
}

fn local_point(h: &Harness<Design>, local: Point) -> Point {
    let origin = surface_rect(h).origin();
    Point::new(origin.x + local.x, origin.y + local.y)
}

fn item_rect(h: &mut Harness<Design>, id: u32) -> Rect {
    let surface = h.app().surface;
    h.ui()[surface]
        .item_rect(DesignId::new(id))
        .expect("the item exists")
}

fn client_origin(h: &mut Harness<Design>) -> Point {
    let surface = h.app().surface;
    h.ui()[surface].form_client_origin()
}

fn selection(h: &mut Harness<Design>) -> Vec<DesignId> {
    let surface = h.app().surface;
    h.ui()[surface].selection().to_vec()
}

fn last_event(h: &Harness<Design>) -> Option<&DesignEvent> {
    h.app().events.last()
}

#[test]
fn click_selects_and_shift_click_toggles() {
    let mut h = harness();
    let point = item_point(&mut h, 1);
    h.click(point);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);
    assert_eq!(
        last_event(&h),
        Some(&DesignEvent::Select(vec![DesignId::new(1)]))
    );

    h.hold(Modifiers::SHIFT);
    let point = item_point(&mut h, 2);
    h.click(point);
    h.hold(Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(1), DesignId::new(2)]);

    // Shift+click again removes it.
    h.hold(Modifiers::SHIFT);
    let point = item_point(&mut h, 2);
    h.click(point);
    h.hold(Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);

    // A click on the form's background selects the form (empty selection).
    let origin = client_origin(&mut h);
    let point = local_point(&h, Point::new(origin.x + 20, origin.y + 200));
    h.click(point);
    assert!(selection(&mut h).is_empty());
}

#[test]
fn rubber_band_selects_touched_items() {
    let mut h = harness();
    let origin = client_origin(&mut h);
    let start = local_point(&h, Point::new(origin.x + 10, origin.y + 10));
    let end = local_point(&h, Point::new(origin.x + 220, origin.y + 100));
    h.drag(start, end);
    assert_eq!(selection(&mut h), [DesignId::new(1), DesignId::new(2)]);
    assert_eq!(
        last_event(&h),
        Some(&DesignEvent::Select(vec![
            DesignId::new(1),
            DesignId::new(2)
        ]))
    );
}

#[test]
fn dragging_snaps_to_the_grid_and_alt_bypasses_it() {
    let mut h = harness();
    let start = item_point(&mut h, 1);
    h.drag(start, Point::new(start.x + 5, start.y + 5));
    let event = last_event(&h).cloned().expect("a message");
    let DesignEvent::Move(changes) = event else {
        panic!("expected a move, got {event:?}");
    };
    assert_eq!(changes.len(), 1);
    let change = changes[0];
    assert_eq!(change.id, DesignId::new(1));
    assert_eq!(change.before, Rect::new(20, 12, 64, 40));
    assert_eq!(change.after, Rect::new(28, 20, 64, 40));

    // Alt bypasses snapping.
    let start = item_point(&mut h, 1);
    h.hold(Modifiers::ALT);
    h.drag(start, Point::new(start.x + 3, start.y + 3));
    h.hold(Modifiers::NONE);
    let DesignEvent::Move(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a move");
    };
    assert_eq!(changes[0].after, Rect::new(31, 23, 64, 40));
}

#[test]
fn a_group_drag_moves_every_selected_control_by_one_delta() {
    let mut h = harness();
    let point = item_point(&mut h, 1);
    h.click(point);
    h.hold(Modifiers::SHIFT);
    let point = item_point(&mut h, 2);
    h.click(point);
    h.hold(Modifiers::NONE);
    let start = item_point(&mut h, 2);
    h.drag(start, Point::new(start.x, start.y + 17));
    let DesignEvent::Move(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a move");
    };
    assert_eq!(changes.len(), 2);
    let first = changes[0].after.y - changes[0].before.y;
    assert!(first > 0);
    for change in changes {
        assert_eq!(change.after.y - change.before.y, first);
    }
}

#[test]
fn every_handle_resizes_with_a_minimum_size() {
    for (handle_x, handle_y, dx, dy) in [
        (-1i32, -1, -16, -16),
        (0, -1, 0, -16),
        (1, -1, 16, -16),
        (-1, 0, -16, 0),
        (1, 0, 16, 0),
        (-1, 1, -16, 16),
        (0, 1, 0, 16),
        (1, 1, 16, 16),
    ] {
        let mut h = harness();
        let before = item_rect(&mut h, 1);
        let point = item_point(&mut h, 1);
        h.click(point);
        let xs = [before.x, before.x + before.width / 2, before.right() - 1];
        let ys = [before.y, before.y + before.height / 2, before.bottom() - 1];
        let x = xs[(handle_x + 1) as usize];
        let y = ys[(handle_y + 1) as usize];
        let start = local_point(&h, Point::new(x, y));
        h.drag(start, Point::new(start.x + dx, start.y + dy));
        let DesignEvent::Resize(changes) = last_event(&h).cloned().unwrap() else {
            panic!("expected a resize for handle {handle_x},{handle_y}");
        };
        let change = changes[0];
        let before = change.before;
        let after = change.after;
        match handle_x {
            -1 => assert_eq!(after.x, before.x + dx, "west edge follows the mouse"),
            1 => assert_eq!(
                after.width,
                before.width + dx,
                "east edge follows the mouse"
            ),
            _ => assert_eq!(
                after.width, before.width,
                "a north/south handle keeps the width"
            ),
        }
        match handle_y {
            -1 => assert_eq!(after.y, before.y + dy),
            1 => assert_eq!(after.height, before.height + dy),
            _ => assert_eq!(after.height, before.height),
        }
    }
}

#[test]
fn resizing_stops_at_the_items_minimum_size() {
    let mut h = harness();
    let before = item_rect(&mut h, 1);
    let point = item_point(&mut h, 1);
    h.click(point);
    let start = local_point(
        &h,
        Point::new(before.right() - 1, before.y + before.height / 2),
    );
    h.drag(start, Point::new(start.x - 200, start.y));
    let DesignEvent::Resize(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a resize");
    };
    assert_eq!(changes[0].after.width, 8);
}

#[test]
fn arrow_keys_nudge_and_shift_arrows_resize() {
    let mut h = harness();
    let point = item_point(&mut h, 1);
    h.click(point);
    let surface = h.app().surface;
    h.focus_widget(surface);
    h.press_key(bevel::Key::Right, Modifiers::NONE);
    let DesignEvent::Move(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a move");
    };
    assert_eq!(changes[0].after.x, changes[0].before.x + 1);

    h.press_key(bevel::Key::Right, Modifiers::SHIFT);
    let DesignEvent::Resize(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a resize");
    };
    assert_eq!(changes[0].after.width, changes[0].before.width + 1);

    // VCL's grid move.
    h.press_key(
        bevel::Key::Right,
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        },
    );
    let DesignEvent::Move(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a move");
    };
    assert_eq!(changes[0].after.x, changes[0].before.x + 8);

    // VS.NET's Ctrl+arrow moves a grid step; Ctrl+Shift+arrow resizes one pixel.
    h.ui()[surface].set_keyboard_style(DesignKeyboard::Windows);
    h.press_key(bevel::Key::Down, Modifiers::CTRL);
    let DesignEvent::Move(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a move");
    };
    assert_eq!(changes[0].after.y, changes[0].before.y + 8);
    h.press_key(
        bevel::Key::Down,
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        },
    );
    let DesignEvent::Resize(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a resize");
    };
    assert_eq!(changes[0].after.height, changes[0].before.height + 1);
}

#[test]
fn delete_clears_the_selection_and_reports_the_ids() {
    let mut h = harness();
    let point = item_point(&mut h, 1);
    h.click(point);
    h.focus_widget(h.app().surface);
    h.press_key(bevel::Key::Delete, Modifiers::NONE);
    assert_eq!(
        last_event(&h),
        Some(&DesignEvent::Delete(vec![DesignId::new(1)]))
    );
    assert!(selection(&mut h).is_empty());
}

#[test]
fn palette_creation_uses_the_default_size_for_a_click() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_creation_size(60, 24);
    h.ui()[surface].set_creating(true);
    let origin = client_origin(&mut h);
    let point = local_point(&h, Point::new(origin.x + 27, origin.y + 27));
    h.click(point);
    let Some(DesignEvent::Create(DesignCreate { rect, clicked })) = last_event(&h).cloned() else {
        panic!("expected a create");
    };
    assert!(clicked);
    assert_eq!(rect, Rect::new(28, 28, 60, 24));
    assert!(
        !h.ui()[surface].is_creating(),
        "the tool disarms after a drop"
    );
}

#[test]
fn palette_creation_uses_a_drag_rectangle() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_creating(true);
    let origin = client_origin(&mut h);
    let start = local_point(&h, Point::new(origin.x + 12, origin.y + 12));
    h.drag(start, Point::new(start.x + 91, start.y + 61));
    let Some(DesignEvent::Create(DesignCreate { rect, clicked })) = last_event(&h).cloned() else {
        panic!("expected a create");
    };
    assert!(!clicked);
    assert_eq!(rect, Rect::new(12, 12, 88, 64));
}

struct ScrollDesign {
    surface: bevel::Handle<DesignSurface<DesignEvent>>,
    scroll: bevel::Handle<ScrollBox>,
    events: Vec<DesignEvent>,
}

impl Application for ScrollDesign {
    type Message = DesignEvent;

    fn init(ui: &mut Ui<DesignEvent>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("a font"));
        let mut form = ui.form().caption("Scrolling").position(4, 4).size(300, 260);
        let scroll = form.add(ScrollBox::new().bounds(8, 8, 220, 170));
        let surface = form.add_to(
            scroll,
            DesignSurface::new()
                .auto_size(true)
                .form_size(600, 500)
                .form_caption("BigForm")
                .on_event(|event| event),
        );
        ui[surface].set_items(vec![DesignItem::control(
            1,
            Rect::new(46, 60, 64, 40),
            Button::new("OK"),
        )]);
        ScrollDesign {
            surface,
            scroll,
            events: Vec::new(),
        }
    }

    fn update(&mut self, message: DesignEvent, _ui: &mut Ui<DesignEvent>) {
        self.events.push(message);
    }
}

#[test]
fn a_large_form_scrolls_in_a_scroll_box_and_clicks_still_hit() {
    let mut h = Harness::<ScrollDesign>::new(400, 300).expect("a GPU adapter");
    let scroll = h.app().scroll;
    h.render();
    let before = h.ui()[scroll].position();
    let rect = h.widget_rect(scroll).unwrap();
    h.wheel(Point::new(rect.x + 50, rect.y + 50), -1);
    let after = h.ui()[scroll].position();
    assert!(after.y > before.y, "the wheel scrolls the form down");

    let surface = h.app().surface;
    let item = h.ui()[surface].item_rect(DesignId::new(1)).unwrap();
    let origin = h.widget_rect(surface).unwrap().origin();
    h.click(Point::new(origin.x + item.x + 5, origin.y + item.y + 5));
    assert_eq!(
        h.app().events.last(),
        Some(&DesignEvent::Select(vec![DesignId::new(1)]))
    );
}

#[test]
fn tray_components_are_laid_out_and_selectable() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::control(1, Rect::new(46, 60, 64, 40), Button::new("OK")),
        DesignItem::tray(4, "timer1"),
        DesignItem::tray(5, "toolTip1"),
    ]);
    h.ui()[surface].set_tray(true);
    h.render();
    let tray = h.ui()[surface].tray_rect().expect("the tray shows");
    let first = h.ui()[surface].item_rect(DesignId::new(4)).unwrap();
    let second = h.ui()[surface].item_rect(DesignId::new(5)).unwrap();
    assert_eq!(first.y, tray.y + 4);
    assert!(second.x > first.x);
    let point = local_point(&h, Point::new(first.x + 8, first.y + 8));
    h.click(point);
    assert_eq!(selection(&mut h), [DesignId::new(4)]);
}

fn selected_fixture(theme: Theme) -> Harness<Design> {
    let mut h = Harness::<Design>::new(600, 500).expect("a GPU adapter");
    h.ui().set_theme(theme);
    let point = item_point(&mut h, 1);
    h.click(point);
    h
}

#[test]
fn classic_surface_with_a_selection() {
    let mut h = selected_fixture(Theme::classic());
    h.assert_snapshot("design_surface_classic");
}

#[cfg(feature = "theme-xp")]
#[test]
fn xp_surface_with_a_selection() {
    let mut h = selected_fixture(Theme::xp().expect("the embedded XP theme"));
    h.assert_snapshot("design_surface_xp");
}

#[cfg(feature = "theme-vista")]
#[test]
fn vista_surface_with_a_selection() {
    let mut h = selected_fixture(Theme::vista().expect("the embedded Vista theme"));
    h.assert_snapshot("design_surface_vista");
}

#[test]
fn optional_guides_align_a_dragged_control_with_another() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_snap(false);
    h.ui()[surface].set_guides(true);
    // Button 2 starts 96 px right of Button 1; drag it until its left edge is 3 px away.
    let start = item_point(&mut h, 2);
    h.drag(start, Point::new(start.x - 93, start.y));
    let DesignEvent::Move(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a move");
    };
    let after = changes[0].after;
    assert_eq!(
        after.x, 20,
        "the guides pull the left edge onto Button 1's left edge"
    );
}

struct SmallScrollDesign {
    surface: bevel::Handle<DesignSurface<DesignEvent>>,
    scroll: bevel::Handle<ScrollBox>,
    events: Vec<DesignEvent>,
}

impl Application for SmallScrollDesign {
    type Message = DesignEvent;

    fn init(ui: &mut Ui<DesignEvent>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("a font"));
        let mut form = ui.form().caption("Small").position(4, 4).size(300, 260);
        let scroll = form.add(ScrollBox::new().bounds(8, 8, 220, 170).fill_viewport(true));
        let surface = form.add_to(
            scroll,
            DesignSurface::new()
                .auto_size(true)
                .form_size(80, 60)
                .form_caption("SmallForm")
                .on_event(|event| event),
        );
        ui[surface].set_items(vec![DesignItem::control(
            1,
            Rect::new(46, 60, 40, 24),
            Button::new("OK"),
        )]);
        SmallScrollDesign {
            surface,
            scroll,
            events: Vec::new(),
        }
    }

    fn update(&mut self, message: DesignEvent, _ui: &mut Ui<DesignEvent>) {
        self.events.push(message);
    }
}

#[test]
fn a_filled_scroll_box_keeps_the_surface_at_least_viewport_sized() {
    let mut h = Harness::<SmallScrollDesign>::new(340, 300).expect("a GPU adapter");
    h.render();
    let scroll = h.app().scroll;
    let surface = h.app().surface;
    let view = h.widget_rect(scroll).unwrap();
    let designed = h.widget_rect(surface).expect("the surface is shown");
    assert!(
        designed.width >= view.width - 4,
        "the surface fills the width"
    );
    assert!(
        designed.height >= view.height - 4,
        "the surface fills the height"
    );

    // Select the control, then click the workspace below and right of the small form. The
    // click only clears the selection if the surface covers the whole viewport.
    let id = DesignId::new(1);
    let item = h.ui()[surface].item_rect(id).unwrap();
    let origin = designed.origin();
    h.click(Point::new(origin.x + item.x + 5, origin.y + item.y + 5));
    assert_eq!(h.app().events.last(), Some(&DesignEvent::Select(vec![id])));
    h.click(Point::new(view.x + 180, view.y + 140));
    assert_eq!(
        h.app().events.last(),
        Some(&DesignEvent::Select(Vec::new()))
    );
}

#[test]
fn a_multi_selection_fills_the_primarys_handles_black() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_handle_style(bevel::HandleStyle::Outline);
    let point = item_point(&mut h, 1);
    h.click(point);
    h.hold(Modifiers::SHIFT);
    let point = item_point(&mut h, 2);
    h.click(point);
    h.hold(Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(1), DesignId::new(2)]);
    // Both controls use 5×5 outline handles. The primary (item 2, selected last) is filled
    // black; item 1 stays hollow: a white centre with a black border.
    assert_eq!(pixel_at(&mut h, Point::new(142, 60)), (0, 0, 0));
    assert_eq!(pixel_at(&mut h, Point::new(46, 60)), (0xff, 0xff, 0xff));
    assert_eq!(pixel_at(&mut h, Point::new(44, 58)), (0, 0, 0));
}

#[test]
fn tab_order_view_reports_clicks_and_escape() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_tab_order_view(true);
    h.render();
    let point = item_point(&mut h, 1);
    h.click(point);
    assert_eq!(
        last_event(&h),
        Some(&DesignEvent::TabOrder(DesignId::new(1)))
    );

    h.focus_widget(surface);
    h.press_key(bevel::Key::Escape, Modifiers::NONE);
    assert_eq!(last_event(&h), Some(&DesignEvent::TabOrderDone));
    assert!(!h.ui()[surface].is_tab_order_view());
}

#[test]
fn a_locked_control_shows_a_padlock_and_does_not_move() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::control(1, Rect::new(46, 60, 64, 40), Button::new("OK")).locked(true),
        DesignItem::control(2, Rect::new(142, 60, 64, 40), CheckBox::new("Show grid")),
    ]);
    let point = item_point(&mut h, 1);
    h.click(point);
    let events = h.app().events.len();
    let start = item_point(&mut h, 1);
    h.drag(start, Point::new(start.x + 20, start.y + 20));
    assert!(
        h.app().events[events..]
            .iter()
            .all(|event| !matches!(event, DesignEvent::Move(_) | DesignEvent::Resize(_))),
        "a locked control sends no move: {:?}",
        &h.app().events[events..]
    );
    assert_eq!(item_rect(&mut h, 1), Rect::new(46, 60, 64, 40));
    // The lock glyph occupies the north-west handle: black outline, white body, keyhole.
    assert_eq!(pixel_at(&mut h, Point::new(46, 58)), (0, 0, 0));
    assert_eq!(pixel_at(&mut h, Point::new(45, 62)), (0xff, 0xff, 0xff));
    assert_eq!(pixel_at(&mut h, Point::new(47, 63)), (0, 0, 0));
}

fn pixel_at(h: &mut Harness<Design>, surface_local: Point) -> (u8, u8, u8) {
    let origin = surface_rect(h).origin();
    let image = h.render();
    let x = (origin.x + surface_local.x) as u32;
    let y = (origin.y + surface_local.y) as u32;
    let i = ((y * image.width + x) * 4) as usize;
    (image.pixels[i], image.pixels[i + 1], image.pixels[i + 2])
}

#[test]
fn the_form_client_defaults_to_the_theme_face_with_black_grid_dots() {
    let mut h = harness();
    let face = h.ui().scheme().button_face;
    let dot = h.ui().scheme().button_text;
    assert_eq!(
        pixel_at(&mut h, Point::new(327, 249)),
        (face.r, face.g, face.b),
        "an unset form colour is the theme face (clBtnFace/Control)"
    );
    assert_eq!(
        pixel_at(&mut h, Point::new(30, 52)),
        (dot.r, dot.g, dot.b),
        "the CB5 grid dot is black (button_text)"
    );

    let surface = h.app().surface;
    h.ui()[surface].set_form_color(Some(bevel::Color::rgb(0x123456)));
    assert_eq!(
        pixel_at(&mut h, Point::new(327, 249)),
        (0x12, 0x34, 0x56),
        "the app's form colour wins"
    );
}

#[test]
fn an_empty_menu_reserves_no_bar_and_shifts_no_control() {
    let mut h = harness();
    let surface = h.app().surface;
    let before_origin = client_origin(&mut h);
    let before_content = h.ui()[surface].form_content_rect();
    let before_button = item_rect(&mut h, 1);

    // A designed form with an empty menu model: the preview reserves no bar row, even when
    // the app hands it the normal menu height.
    h.ui()[surface].set_menu_display_only(true);
    h.ui()[surface].set_menu(Menu::new());
    let row = h.ui().menu_bar_height();
    h.ui()[surface].set_menu_bar_height(row);
    h.render();
    assert_eq!(h.ui()[surface].menu_bar_height(), 0);
    assert_eq!(client_origin(&mut h), before_origin);
    assert_eq!(h.ui()[surface].form_content_rect(), before_content);
    assert_eq!(item_rect(&mut h, 1), before_button);

    // Once the first top-level item exists the bar appears and the controls move down by
    // exactly its measured height.
    h.ui()[surface].set_menu(Menu::new().item(MenuItem::new("&File")));
    assert_eq!(h.ui()[surface].menu_bar_height(), row);
    let after_origin = client_origin(&mut h);
    assert_eq!(after_origin.y, before_origin.y + row);
}

#[test]
fn wheel_zooms_at_the_pointer_and_events_stay_unzoomed() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_zoom(1);
    let item_before = item_rect(&mut h, 1);
    let origin = surface_rect(&h).origin();
    // Point inside the item, away from its centre.
    let local = h.ui()[surface].item_rect(DesignId::new(1)).unwrap();
    let point = Point::new(origin.x + local.x + 12, origin.y + local.y + 10);
    h.wheel(point, 1);
    assert_eq!(h.ui()[surface].zoom_value(), 2);
    assert_eq!(last_event(&h), Some(&DesignEvent::Zoom(2)));
    assert_eq!(
        item_rect(&mut h, 1),
        item_before,
        "item rects stay unzoomed"
    );
    // The logical point under the pointer stayed under it, so clicking the scaled item
    // centre still selects it and reports the same form rectangle.
    let rect = item_rect(&mut h, 1);
    let view = h.ui()[surface].view_offset();
    let scaled_center = Point::new(
        origin.x + view.x + (rect.x + rect.width / 2) * 2,
        origin.y + view.y + (rect.y + rect.height / 2) * 2,
    );
    h.click(scaled_center);
    assert_eq!(
        last_event(&h),
        Some(&DesignEvent::Select(vec![DesignId::new(1)]))
    );
    // Dragging at 2× still snaps in logical (unzoomed) grid steps and reports form coords.
    h.focus_widget(surface);
    h.press_key(bevel::Key::Right, Modifiers::NONE);
    let DesignEvent::Move(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a move");
    };
    assert_eq!(changes[0].after.x, changes[0].before.x + 1);
}

#[test]
fn fractional_zoom_scales_content_smoothly_and_keeps_events_logical() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_zoom(1);
    let full = h.ui()[surface].content_size();
    assert_eq!(h.ui()[surface].zoom_percent(), 100);

    h.ui()[surface].set_zoom_percent(75);
    assert_eq!(h.ui()[surface].zoom_percent(), 75);
    assert_eq!(h.ui()[surface].zoom_value(), 1);
    let scaled = h.ui()[surface].content_size();
    assert_eq!(scaled.width, (full.width as f32 * 0.75).round() as i32);
    assert_eq!(scaled.height, (full.height as f32 * 0.75).round() as i32);

    // Clicking the scaled item centre still selects it and reports logical form coords.
    let origin = surface_rect(&h).origin();
    let view = h.ui()[surface].view_offset();
    let rect = item_rect(&mut h, 1);
    let scaled_center = Point::new(
        origin.x + view.x + ((rect.x + rect.width / 2) as f32 * 0.75).round() as i32,
        origin.y + view.y + ((rect.y + rect.height / 2) as f32 * 0.75).round() as i32,
    );
    h.click(scaled_center);
    assert_eq!(
        last_event(&h),
        Some(&DesignEvent::Select(vec![DesignId::new(1)]))
    );
    assert_eq!(item_rect(&mut h, 1), rect, "item rects stay logical");

    // The legacy whole zoom stays in step and driving percent from it still works.
    h.ui()[surface].set_zoom(2);
    assert_eq!(h.ui()[surface].zoom_percent(), 200);
    h.ui()[surface].set_zoom_percent(150);
    assert_eq!(h.ui()[surface].zoom_percent(), 150);
    assert_eq!(h.ui()[surface].zoom_value(), 1);
    h.ui()[surface].set_zoom_percent(5);
    assert_eq!(
        h.ui()[surface].zoom_percent(),
        25,
        "percent clamps to 25..800"
    );
}

#[test]
fn keyboard_zoom_controls_clamp_to_whole_steps() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_zoom(1);
    h.focus_widget(surface);
    h.press_key(bevel::Key::Char('+'), Modifiers::CTRL);
    assert_eq!(h.ui()[surface].zoom_value(), 2);
    h.press_key(bevel::Key::Char('-'), Modifiers::CTRL);
    assert_eq!(h.ui()[surface].zoom_value(), 1);
    for _ in 0..12 {
        h.press_key(bevel::Key::Char('+'), Modifiers::CTRL);
    }
    assert_eq!(h.ui()[surface].zoom_value(), 8);
    h.press_key(bevel::Key::Char('0'), Modifiers::CTRL);
    assert_eq!(h.ui()[surface].zoom_value(), 1);
}

#[test]
fn bare_form_paints_a_hard_pixel_background_at_zoom() {
    let mut h = harness();
    let surface = h.app().surface;
    let image = bevel::Image::from_rgba(
        2,
        2,
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ],
    )
    .unwrap();
    h.ui()[surface].set_bare(true);
    h.ui()[surface].set_form_size(16, 16);
    h.ui()[surface].set_background(Some(image));
    h.ui()[surface].set_items(Vec::new());
    h.ui()[surface].set_zoom(4);
    h.render();
    let origin = surface_rect(&h).origin();
    let pixel = |h: &mut Harness<Design>, x: i32, y: i32| {
        let image = h.render();
        let sx = origin.x + x;
        let sy = origin.y + y;
        let i = ((sy * image.width as i32 + sx) * 4) as usize;
        (image.pixels[i], image.pixels[i + 1], image.pixels[i + 2])
    };
    // A 2×2 picture becomes 8×8 screen pixels: each 4×4 block is one hard pixel.
    assert_eq!(pixel(&mut h, 2, 2), (255, 0, 0));
    assert_eq!(pixel(&mut h, 6, 2), (0, 255, 0));
    assert_eq!(pixel(&mut h, 2, 6), (0, 0, 255));
    assert_eq!(pixel(&mut h, 6, 6), (255, 255, 255));
}

#[test]
fn fractional_zoom_area_averages_the_background_while_whole_zoom_stays_exact() {
    let mut h = harness();
    let surface = h.app().surface;
    let mut rgba = Vec::new();
    for y in 0..4u32 {
        for x in 0..4u32 {
            let value = if (x + y) % 2 == 0 { 0 } else { 255 };
            rgba.extend_from_slice(&[value, value, value, 255]);
        }
    }
    let image = bevel::Image::from_rgba(4, 4, rgba).unwrap();
    h.ui()[surface].set_bare(true);
    h.ui()[surface].set_form_size(4, 4);
    h.ui()[surface].set_view_offset(Point::default());
    h.ui()[surface].set_background(Some(image));
    h.ui()[surface].set_items(Vec::new());
    let origin = surface_rect(&h).origin();
    let pixel = |h: &mut Harness<Design>, x: i32, y: i32| {
        let image = h.render();
        let sx = origin.x + x;
        let sy = origin.y + y;
        let i = ((sy * image.width as i32 + sx) * 4) as usize;
        (image.pixels[i], image.pixels[i + 1], image.pixels[i + 2])
    };

    h.ui()[surface].set_zoom_percent(50);
    let averaged = pixel(&mut h, 0, 0).0;
    assert!(
        (127..=128).contains(&averaged),
        "50% averages a 2x2 checker block to mid grey, got {averaged}"
    );

    h.ui()[surface].set_zoom_percent(100);
    assert_eq!(pixel(&mut h, 0, 0), (0, 0, 0), "100% keeps hard pixels");
    assert_eq!(
        pixel(&mut h, 1, 0),
        (255, 255, 255),
        "100% keeps hard pixels"
    );
}

#[test]
fn the_pixel_grid_is_off_by_default_and_thin_only_from_6x() {
    let mut h = harness();
    let surface = h.app().surface;
    let face = h.ui().scheme().button_face;
    h.ui()[surface].set_bare(true);
    h.ui()[surface].set_form_size(16, 16);
    h.ui()[surface].set_items(Vec::new());
    h.ui()[surface].set_zoom(6);
    let origin = surface_rect(&h).origin();
    let pixel = |h: &mut Harness<Design>, x: i32, y: i32| {
        let image = h.render();
        let sx = origin.x + x;
        let sy = origin.y + y;
        let i = ((sy * image.width as i32 + sx) * 4) as usize;
        (image.pixels[i], image.pixels[i + 1], image.pixels[i + 2])
    };
    assert!(!h.ui()[surface].pixel_grid_on());
    // Off by default: a logical pixel boundary (x = 6 at 6×) stays plain face.
    assert_eq!(pixel(&mut h, 6, 7), (face.r, face.g, face.b));
    // Below 6× the option still draws nothing.
    h.ui()[surface].set_pixel_grid(true);
    h.ui()[surface].set_zoom(5);
    let face_pixel = pixel(&mut h, 7, 7);
    assert_ne!(face_pixel, (0, 0, 0), "no grid dots over this point");
    h.ui()[surface].set_zoom(6);
    let line = pixel(&mut h, 6, 7);
    assert_ne!(line, (face.r, face.g, face.b), "the pixel grid shows at 6×");
    assert_eq!(
        pixel(&mut h, 7, 7),
        (face.r, face.g, face.b),
        "the pixel grid is one screen pixel thick"
    );
}

#[test]
fn right_drag_pans_and_right_click_opens_the_context_menu_event() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_zoom(1);
    let origin = surface_rect(&h).origin();
    let start = Point::new(origin.x + 120, origin.y + 120);
    h.pointer_move(start);
    h.mouse_button(bevel::MouseButton::Right, true);
    h.pointer_move(Point::new(start.x + 25, start.y + 15));
    h.mouse_button(bevel::MouseButton::Right, false);
    eprintln!(
        "origin={origin:?} start={start:?} offset={:?}",
        h.ui()[surface].view_offset()
    );
    assert_eq!(
        h.ui()[surface].view_offset(),
        Point::new(25, 15),
        "right drag pans the view"
    );
    assert!(
        h.app()
            .events
            .iter()
            .all(|event| !matches!(event, DesignEvent::ContextMenu(..))),
        "a right drag is not a context-menu click"
    );

    // A right click without drag reports the context menu event at the item.
    h.ui()[surface].set_view_offset(Point::default());
    let point = item_point(&mut h, 1);
    h.right_click(point);
    let Some(DesignEvent::ContextMenu(at, item)) = last_event(&h).cloned() else {
        panic!("expected a context menu event");
    };
    assert_eq!(item, Some(DesignId::new(1)));
    let content = h.ui()[surface].form_content_rect();
    let local = h.ui()[surface].item_rect(DesignId::new(1)).unwrap();
    let expected = Point::new(
        local.x + local.width / 2 - content.x,
        local.y + local.height / 2 - content.y,
    );
    assert_eq!(at, expected);
}

#[test]
fn fit_and_scroll_to_adjust_the_view() {
    struct FitDesign {
        surface: bevel::Handle<DesignSurface<DesignEvent>>,
    }
    impl Application for FitDesign {
        type Message = DesignEvent;
        fn init(ui: &mut Ui<DesignEvent>) -> Self {
            let surface = ui.form().size(500, 400).add(
                DesignSurface::new()
                    .bounds(0, 0, 480, 360)
                    .bare(true)
                    .form_size(100, 80)
                    .on_event(|event| event),
            );
            ui[surface].set_items(vec![DesignItem::component(
                7,
                Rect::new(400, 300, 60, 40),
                "Part",
            )]);
            FitDesign { surface }
        }
        fn update(&mut self, _: DesignEvent, _: &mut Ui<DesignEvent>) {}
    }
    let mut h = Harness::<FitDesign>::new(520, 420).expect("a GPU adapter");
    let surface = h.app().surface;
    assert_eq!(h.ui()[surface].fit_zoom(), 4);
    assert_eq!(h.ui()[surface].fit(), 4);
    assert_eq!(h.ui()[surface].zoom_value(), 4);
    let offset = h.ui()[surface].view_offset();
    // Fitted content is centred: 100*4=400 wide in 480 -> x=(480-400)/2=40.
    assert_eq!(offset, Point::new(40, 20));
    assert!(h.ui()[surface].scroll_to(DesignId::new(7)));
    let after = h.ui()[surface].view_offset();
    assert_ne!(after, offset);
    // The item's centre now sits at the surface centre.
    let item = h.ui()[surface].item_rect(DesignId::new(7)).unwrap();
    let zoom = h.ui()[surface].zoom_value();
    let screen_center = Point::new(
        after.x + (item.x + item.width / 2) * zoom,
        after.y + (item.y + item.height / 2) * zoom,
    );
    assert_eq!(screen_center, Point::new(240, 180));
}

#[test]
fn nested_items_pick_smallest_then_cycle_below() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::outline(1, Rect::new(46, 60, 160, 80)),
        DesignItem::outline(2, Rect::new(60, 70, 50, 30)).parent(1),
        DesignItem::outline(3, Rect::new(60, 70, 20, 20)).parent(2),
    ]);
    let origin = surface_rect(&h).origin();
    let point = Point::new(origin.x + 66, origin.y + 76);
    h.click(point);
    assert_eq!(selection(&mut h), [DesignId::new(3)]);
    h.click(point);
    assert_eq!(
        selection(&mut h),
        [DesignId::new(2)],
        "second click goes below"
    );
    h.click(point);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);

    // Alt+click also goes to the item below.
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::outline(1, Rect::new(46, 60, 160, 80)),
        DesignItem::outline(2, Rect::new(60, 70, 50, 30)).parent(1),
        DesignItem::outline(3, Rect::new(60, 70, 20, 20)).parent(2),
    ]);
    // Click somewhere else first so the next click starts a fresh cycle.
    h.click(Point::new(origin.x + 400, origin.y + 300));
    h.click(point);
    assert_eq!(selection(&mut h), [DesignId::new(3)]);
    h.hold(Modifiers::ALT);
    h.click(point);
    h.hold(Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(2)]);
    h.hold(Modifiers::ALT);
    h.click(point);
    h.hold(Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);
}

#[test]
fn double_click_activates_the_hit_item() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::outline(1, Rect::new(46, 60, 160, 80)),
        DesignItem::outline(2, Rect::new(60, 70, 50, 30)).parent(1),
    ]);
    let origin = surface_rect(&h).origin();
    let point = Point::new(origin.x + 66, origin.y + 76);
    h.double_click(point);
    assert!(
        h.app()
            .events
            .iter()
            .any(|event| matches!(event, DesignEvent::Activate(ids) if ids == &[DesignId::new(2)])),
        "{:?}",
        h.app().events
    );
}

#[test]
fn moving_a_parent_previews_and_moves_its_children() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::outline(1, Rect::new(46, 60, 160, 80)),
        DesignItem::outline(2, Rect::new(60, 70, 50, 30)).parent(1),
        DesignItem::outline(3, Rect::new(60, 70, 20, 20)).parent(2),
    ]);
    let origin = surface_rect(&h).origin();
    h.click(Point::new(origin.x + 190, origin.y + 120));
    assert_eq!(selection(&mut h), [DesignId::new(1)]);
    let start = Point::new(origin.x + 190, origin.y + 120);
    h.drag(start, Point::new(start.x + 16, start.y + 16));
    let DesignEvent::Move(changes) = last_event(&h).cloned().unwrap() else {
        panic!("expected a move");
    };
    assert_eq!(
        changes.len(),
        3,
        "parent and two descendants moved: {changes:?}"
    );
    for id in [1u32, 2, 3] {
        let before = h.ui()[surface].item_rect(DesignId::new(id)).unwrap();
        assert!(
            before.x != 46 && before.y != 60,
            "item {id} moved with the parent: {before:?}"
        );
    }
}

#[test]
fn rubber_band_requires_items_completely_inside_and_skips_hidden() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::component(1, Rect::new(60, 60, 40, 30), "Inside"),
        DesignItem::component(2, Rect::new(90, 60, 60, 30), "Partial"),
        DesignItem::component(3, Rect::new(70, 70, 10, 10), "Hidden").hidden(true),
    ]);
    let origin = surface_rect(&h).origin();
    // Band from (52,52) logical to (210,110) contains item 1 wholly, crosses item 2's
    // right edge, and contains hidden item 3.
    let start = Point::new(origin.x + 52, origin.y + 52);
    let end = Point::new(origin.x + 130, origin.y + 110);
    h.drag(start, end);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);
}

#[test]
fn hidden_items_are_not_hit_and_handles_can_be_suppressed() {
    let mut h = harness();
    let surface = h.app().surface;
    let face = h.ui().scheme().button_face;
    h.ui()[surface].set_items(vec![
        DesignItem::control(1, Rect::new(46, 60, 64, 40), Button::new("Hidden")).hidden(true),
        DesignItem::outline(2, Rect::new(130, 60, 90, 40)).handles(false),
    ]);
    let origin = surface_rect(&h).origin();
    let hidden_center = Point::new(origin.x + 78, origin.y + 80);
    h.click(hidden_center);
    assert!(selection(&mut h).is_empty(), "hidden item is not hit");
    let hidden_pixel = pixel_at(&mut h, Point::new(64, 74));
    assert_eq!(hidden_pixel, (face.r, face.g, face.b));

    let outline_center = Point::new(origin.x + 175, origin.y + 80);
    h.click(outline_center);
    assert_eq!(selection(&mut h), [DesignId::new(2)]);
    // The outline shows its thin highlight edge, and with handles(false) the north-west
    // handle spot outside the corner stays workspace, not a black handle.
    assert_eq!(
        pixel_at(&mut h, Point::new(130, 60)),
        (
            h.ui().scheme().highlight.r,
            h.ui().scheme().highlight.g,
            h.ui().scheme().highlight.b
        )
    );
    let corner = pixel_at(&mut h, Point::new(128, 58));
    let workspace = h.ui().scheme().app_workspace;
    assert_ne!(corner, (0, 0, 0));
    let _ = workspace;
}

#[test]
fn area_outlines_paint_a_fill_dashed_border_and_label() {
    let mut h = harness();
    let surface = h.app().surface;
    let face = h.ui().scheme().button_face;
    let highlight = h.ui().scheme().highlight;
    h.ui()[surface].set_items(vec![DesignItem::area(
        4,
        Rect::new(130, 60, 100, 50),
        "Buy",
    )]);
    h.render();
    let inner = pixel_at(&mut h, Point::new(160, 80));
    assert_ne!(inner, (face.r, face.g, face.b), "translucent fill shows");
    assert_eq!(
        pixel_at(&mut h, Point::new(130, 60)),
        (highlight.r, highlight.g, highlight.b),
        "dashed border starts at the corner"
    );
    // The label's backplate sits in the top-left corner inside the border.
    let info = h.ui().scheme().info_background;
    let label_pixel = pixel_at(&mut h, Point::new(132, 62));
    assert_eq!(
        (label_pixel.0, label_pixel.1, label_pixel.2),
        (info.r, info.g, info.b)
    );
}

#[test]
fn a_drag_readout_follows_the_pointer() {
    let mut h = harness();
    let surface = h.app().surface;
    let origin = surface_rect(&h).origin();
    let local = h.ui()[surface].item_rect(DesignId::new(1)).unwrap();
    let start = Point::new(
        origin.x + local.x + local.width / 2,
        origin.y + local.y + local.height / 2,
    );
    h.pointer_move(start);
    h.pointer_down();
    h.pointer_move(Point::new(start.x + 24, start.y + 16));
    let image = h.render();
    let info = h.ui().scheme().info_background;
    let mut found = false;
    for y in (start.y + 16)..(start.y + 70).min(image.height as i32) {
        for x in (start.x + 24)..(start.x + 140).min(image.width as i32) {
            let i = ((y * image.width as i32 + x) * 4) as usize;
            if (image.pixels[i], image.pixels[i + 1], image.pixels[i + 2])
                == (info.r, info.g, info.b)
            {
                found = true;
                break;
            }
        }
        if found {
            break;
        }
    }
    assert!(
        found,
        "a readout box appears near the pointer while dragging"
    );
    h.pointer_up();
}

#[test]
fn tab_cycles_items_and_escape_walks_to_the_parent_then_none() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::outline(1, Rect::new(46, 60, 100, 60)),
        DesignItem::outline(2, Rect::new(60, 70, 60, 30)).parent(1),
        DesignItem::outline(3, Rect::new(142, 60, 60, 30)),
        DesignItem::outline(4, Rect::new(142, 100, 10, 10)).hidden(true),
    ]);
    h.focus_widget(surface);
    h.press_key(bevel::Key::Tab, Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);
    h.press_key(bevel::Key::Tab, Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(2)]);
    h.press_key(bevel::Key::Tab, Modifiers::SHIFT);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);
    h.press_key(bevel::Key::Tab, Modifiers::SHIFT);
    assert_eq!(
        selection(&mut h),
        [DesignId::new(3)],
        "Shift+Tab wraps and skips hidden items"
    );

    // Esc selects the parent, then clears to none, then leaves Esc for the form.
    h.press_key(bevel::Key::Tab, Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);
    h.press_key(bevel::Key::Tab, Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(2)]);
    h.press_key(bevel::Key::Escape, Modifiers::NONE);
    assert_eq!(selection(&mut h), [DesignId::new(1)]);
    h.press_key(bevel::Key::Escape, Modifiers::NONE);
    assert!(selection(&mut h).is_empty());
}

#[test]
fn keyboard_focus_draws_a_focus_cue_and_names_the_selection() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::outline(1, Rect::new(46, 60, 100, 60)).handles(false),
    ]);
    h.focus_widget(surface);
    let before = pixel_at(&mut h, Point::new(2, 1));
    h.press_key(bevel::Key::Tab, Modifiers::NONE);
    let after = pixel_at(&mut h, Point::new(2, 1));
    assert_ne!(before, after, "the keyboard focus shows a dotted cue");
    assert!(h.cues().1);
    let info = h.accessible(surface).expect("accessible surface");
    assert_eq!(info.role, bevel::Role::DesignSurface);
    assert!(
        info.value.as_deref().unwrap_or("").contains("Outline"),
        "{info:?}"
    );
}

#[test]
fn align_selection_returns_form_coordinate_changes() {
    let mut h = harness();
    let surface = h.app().surface;
    h.ui()[surface].set_items(vec![
        DesignItem::outline(1, Rect::new(46, 60, 40, 20)),
        DesignItem::outline(2, Rect::new(142, 100, 60, 30)),
        DesignItem::outline(3, Rect::new(142, 140, 20, 10)).locked(true),
    ]);
    h.ui()[surface].set_selection(vec![DesignId::new(1), DesignId::new(2), DesignId::new(3)]);
    let changes = h.ui()[surface].align_selection(bevel::DesignAlignment::Left);
    // Primary (last visible, unlocked) is item 2 at x=142 logical; item 1 moves to 142.
    // Logical x=142 minus form content origin x=26 gives form x=116.
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].id, DesignId::new(1));
    assert_eq!(changes[0].before.x, 20);
    assert_eq!(changes[0].after.x, 116);
    assert_eq!(changes[0].before.y, 12);
}
