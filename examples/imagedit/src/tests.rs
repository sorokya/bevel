//! The Image Editor driven through the headless harness: every tool against the pixel buffer,
//! the rubber-band preview, selections, undo, the BMP round trip, palette clicks, zoom/grid
//! rendering and a snapshot per theme.

use bevel::testing::Harness;
use bevel::{
    Color, FileDialogAction, FileDialogResult, FileSystem, Key, Modifiers, Point, Rect, Scheme,
};

use super::{
    ImageEditor, Msg, PALETTE, SWATCH_STEP_X, SWATCH_STEP_Y, SWATCH_W, SWATCH_X0, SWATCH_Y0, Tool,
};

const WHITE: Color = Color::rgb(0xffffff);
const RED: Color = Color::rgb(0xff0000);
const BLACK: Color = Color::rgb(0x000000);

fn harness() -> Harness<ImageEditor> {
    Harness::new(980, 610).expect("a GPU adapter")
}

/// The desktop point at the centre of image pixel `x, y`.
fn pixel(h: &Harness<ImageEditor>, x: i32, y: i32) -> Point {
    let canvas = h.app().canvas;
    let rect = h.widget_rect(canvas).expect("the canvas is shown");
    let zoom = h.app().zoom;
    Point::new(rect.x + x * zoom + zoom / 2, rect.y + y * zoom + zoom / 2)
}

/// Starts a new `width × height` white image through the New dialog.
fn new_image(h: &mut Harness<ImageEditor>, width: i32, height: i32) {
    h.send(Msg::NewOpen);
    let size = h.app().size_form.as_ref().expect("the New dialog is open");
    let (w, hgt) = (size.width, size.height);
    h.ui()[w].set_value(width);
    h.ui()[hgt].set_value(height);
    h.send(Msg::SizeOk);
    assert_eq!(h.app().doc.size(), (width, height));
}

fn set_primary(h: &mut Harness<ImageEditor>, color: Color) {
    h.send(Msg::ColorPicked(color));
}

fn swatch_point(h: &Harness<ImageEditor>, index: usize) -> Point {
    let palette = h.app().palette;
    let rect = h.widget_rect(palette).expect("the palette strip is shown");
    let column = index as i32 % 14;
    let row = index as i32 / 14;
    Point::new(
        rect.x + SWATCH_X0 + column * SWATCH_STEP_X + SWATCH_W / 2,
        rect.y + SWATCH_Y0 + row * SWATCH_STEP_Y + SWATCH_W / 2,
    )
}

#[test]
fn pencil_brush_and_eraser_paint_pixels() {
    let mut h = harness();
    new_image(&mut h, 16, 16);
    set_primary(&mut h, RED);

    h.send(Msg::Tool(Tool::Pencil));
    h.click(pixel(&h, 3, 4));
    assert_eq!(h.app().doc.pixel(3, 4), RED);
    assert_eq!(h.app().doc.pixel(4, 4), WHITE, "a pencil is one pixel wide");

    // The right button paints the secondary colour (here the default white).
    h.right_click(pixel(&h, 3, 4));
    assert_eq!(h.app().doc.pixel(3, 4), WHITE);

    // The brush paints a square of its size; the default is 4 px.
    h.send(Msg::Tool(Tool::Brush));
    h.click(pixel(&h, 8, 8));
    assert_eq!(h.app().doc.pixel(8, 8), RED);
    assert_eq!(h.app().doc.pixel(7, 7), RED);
    assert_eq!(h.app().doc.pixel(6, 6), WHITE);

    // `[` and `]` change the brush size.
    h.focus_widget(h.app().canvas);
    h.press_key(Key::Char('['), Modifiers::NONE);
    assert_eq!(h.app().brush_size, 3);
    h.press_key(Key::Char(']'), Modifiers::NONE);
    assert_eq!(h.app().brush_size, 4);

    // The eraser paints with the secondary colour.
    h.send(Msg::Tool(Tool::Eraser));
    h.click(pixel(&h, 8, 8));
    assert_eq!(h.app().doc.pixel(8, 8), WHITE);
}

#[test]
fn rubber_band_shapes_wait_for_mouse_up() {
    let mut h = harness();
    new_image(&mut h, 16, 16);
    set_primary(&mut h, RED);
    h.send(Msg::Tool(Tool::Line));

    h.pointer_move(pixel(&h, 1, 1));
    h.pointer_down();
    h.pointer_move(pixel(&h, 6, 1));
    assert!(h.app().preview_shape.is_some(), "the line is previewed");
    assert_eq!(
        h.app().doc.pixel(3, 1),
        WHITE,
        "the rubber band has not touched the buffer"
    );
    h.pointer_up();
    assert!(h.app().preview_shape.is_none());
    assert_eq!(h.app().doc.pixel(1, 1), RED);
    assert_eq!(h.app().doc.pixel(3, 1), RED);
    assert_eq!(h.app().doc.pixel(6, 1), RED);
    assert_eq!(h.app().doc.pixel(2, 2), WHITE);

    // A filled rectangle covers its interior; an ellipse is round rather than square.
    h.send(Msg::Tool(Tool::RectFilled));
    h.drag(pixel(&h, 2, 4), pixel(&h, 8, 9));
    assert_eq!(h.app().doc.pixel(5, 6), RED);
    assert_eq!(h.app().doc.pixel(1, 4), WHITE);

    h.send(Msg::Tool(Tool::EllipseFilled));
    h.drag(pixel(&h, 2, 11), pixel(&h, 10, 15));
    assert_eq!(
        h.app().doc.pixel(6, 13),
        RED,
        "the ellipse covers its centre"
    );
    assert_eq!(
        h.app().doc.pixel(2, 11),
        WHITE,
        "the bounding box corner is outside the ellipse"
    );
}

#[test]
fn flood_fill_stops_at_borders_and_edges() {
    let mut h = harness();
    new_image(&mut h, 16, 12);
    h.send(Msg::Tool(Tool::Rect));
    set_primary(&mut h, BLACK);
    h.drag(pixel(&h, 2, 2), pixel(&h, 8, 8));
    assert_eq!(h.app().doc.pixel(2, 3), BLACK);

    h.send(Msg::Tool(Tool::Fill));
    set_primary(&mut h, RED);
    h.click(pixel(&h, 5, 5));
    assert_eq!(h.app().doc.pixel(5, 5), RED);
    assert_eq!(h.app().doc.pixel(3, 7), RED);
    assert_eq!(h.app().doc.pixel(2, 5), BLACK, "the border remains");
    assert_eq!(
        h.app().doc.pixel(9, 5),
        WHITE,
        "outside the border is untouched"
    );
    assert_eq!(h.app().doc.pixel(5, 9), WHITE);

    // A fill at the image's edge cannot leave the buffer.
    h.click(pixel(&h, 0, 0));
    assert_eq!(h.app().doc.pixel(0, 0), RED);
    assert_eq!(h.app().doc.pixel(15, 11), RED);
}

#[test]
fn the_selection_moves_copies_pastes_and_deletes() {
    let mut h = harness();
    new_image(&mut h, 16, 16);
    set_primary(&mut h, RED);
    h.send(Msg::Tool(Tool::RectFilled));
    h.drag(pixel(&h, 1, 1), pixel(&h, 3, 3));

    h.send(Msg::Tool(Tool::Select));
    h.drag(pixel(&h, 1, 1), pixel(&h, 3, 3));
    assert_eq!(h.app().selection, Some(Rect::new(1, 1, 3, 3)));

    // Copy, clear and paste brings the block back at the selection's corner.
    h.focus_widget(h.app().canvas);
    h.press_key(Key::Char('c'), Modifiers::CTRL);
    assert!(h.app().clipboard.is_some());
    h.press_key(Key::Delete, Modifiers::NONE);
    assert_eq!(
        h.app().doc.pixel(2, 2),
        WHITE,
        "Delete clears the selection"
    );
    h.press_key(Key::Char('v'), Modifiers::CTRL);
    assert_eq!(h.app().doc.pixel(2, 2), RED, "Paste restores it");

    // The arrow keys shift the selected pixels one image pixel at a time.
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(h.app().selection, Some(Rect::new(2, 1, 3, 3)));
    assert_eq!(h.app().doc.pixel(1, 1), WHITE, "the old corner is cleared");
    assert_eq!(h.app().doc.pixel(4, 1), RED);

    // Dragging inside the selection moves it.
    h.drag(pixel(&h, 3, 2), pixel(&h, 6, 2));
    assert_eq!(h.app().selection, Some(Rect::new(5, 1, 3, 3)));
    assert_eq!(h.app().doc.pixel(7, 1), RED);
    assert_eq!(h.app().doc.pixel(4, 1), WHITE, "the old place is cleared");

    // Cut copies and clears in one step.
    h.press_key(Key::Char('x'), Modifiers::CTRL);
    assert_eq!(h.app().doc.pixel(5, 2), WHITE);
    h.press_key(Key::Char('v'), Modifiers::CTRL);
    assert_eq!(h.app().doc.pixel(5, 2), RED);
}

#[test]
fn undo_and_redo_walk_each_stroke() {
    let mut h = harness();
    new_image(&mut h, 16, 16);
    set_primary(&mut h, RED);
    h.send(Msg::Tool(Tool::Pencil));
    h.click(pixel(&h, 2, 2));
    h.click(pixel(&h, 4, 4));
    h.focus_widget(h.app().canvas);

    h.press_key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(h.app().doc.pixel(4, 4), WHITE, "the last stroke is undone");
    assert_eq!(h.app().doc.pixel(2, 2), RED);
    h.press_key(Key::Char('z'), Modifiers::CTRL);
    assert_eq!(h.app().doc.pixel(2, 2), WHITE);
    h.press_key(Key::Char('y'), Modifiers::CTRL);
    assert_eq!(h.app().doc.pixel(2, 2), RED);
    h.press_key(Key::Char('y'), Modifiers::CTRL);
    assert_eq!(h.app().doc.pixel(4, 4), RED);
}

#[test]
fn keyboard_tools_and_zoom() {
    let mut h = harness();
    h.focus_widget(h.app().canvas);
    for (key, tool) in [
        ('p', Tool::Pencil),
        ('b', Tool::Brush),
        ('e', Tool::Eraser),
        ('f', Tool::Fill),
        ('l', Tool::Line),
        ('r', Tool::Rect),
        ('o', Tool::Ellipse),
        ('s', Tool::Select),
        ('k', Tool::Picker),
    ] {
        h.press_key(Key::Char(key), Modifiers::NONE);
        assert_eq!(h.app().tool, tool, "{key} selects {tool:?}");
    }
    let before = h.app().zoom;
    h.press_key(Key::Char('+'), Modifiers::NONE);
    assert!(h.app().zoom > before);
    h.press_key(Key::Char('-'), Modifiers::NONE);
    assert_eq!(h.app().zoom, before);
}

#[test]
fn zoom_resizes_the_canvas_and_the_grid_draws_at_four_times() {
    let mut h = harness();
    let canvas = h.app().canvas;
    assert_eq!(h.app().zoom, 6);
    let rect = h.widget_rect(canvas).unwrap();
    assert_eq!(rect.width, 64 * 6);
    h.focus_widget(canvas);
    h.press_key(Key::Char('+'), Modifiers::NONE);
    assert_eq!(h.app().zoom, 8);
    let rect = h.widget_rect(canvas).unwrap();
    assert_eq!(rect.width, 64 * 8);
    assert_eq!(rect.height, 48 * 8);

    // With the grid on, the pixel boundary is a grey line; with it off, the image shows.
    let (x, y) = (rect.x + 8, rect.y + 4 * 8 + 4);
    let grid = h.render().pixel(x as u32, y as u32);
    h.send(Msg::ToggleGrid);
    let image = h.render().pixel(x as u32, y as u32);
    assert_eq!(grid[0], 0x80, "the grid line is drawn: {grid:?}");
    assert_ne!(grid, image);
    assert!(image[0].abs_diff(0x9e) <= 2, "the sky shows: {image:?}");
}

#[test]
fn the_palette_sets_primary_and_secondary_and_opens_the_color_dialog() {
    let mut h = harness();
    h.click(swatch_point(&h, 9));
    assert_eq!(h.app().primary, PALETTE[9]);
    h.right_click(swatch_point(&h, 3));
    assert_eq!(h.app().secondary, PALETTE[3]);

    // A double click opens bevel's Color dialog; its OK sends the chosen colour here.
    h.double_click(swatch_point(&h, 5));
    assert!(h.app().color_form.is_some(), "the Color dialog is open");
    let form = h.app().color_form.unwrap();
    assert!(h.form_rect(form).is_some());
    h.send(Msg::ColorPicked(Color::rgb(0x123456)));
    assert_eq!(h.app().primary, Color::rgb(0x123456));
    assert!(h.app().color_form.is_none());
}

#[test]
fn new_and_resize_change_the_document() {
    let mut h = harness();
    new_image(&mut h, 20, 10);
    assert_eq!(h.app().doc.size(), (20, 10));
    assert_eq!(h.app().doc.pixel(0, 0), WHITE);

    set_primary(&mut h, RED);
    h.send(Msg::Tool(Tool::Pencil));
    h.click(pixel(&h, 1, 1));

    h.send(Msg::ResizeOpen);
    let size = h
        .app()
        .size_form
        .as_ref()
        .expect("the Resize dialog is open");
    let (w, ht) = (size.width, size.height);
    h.ui()[w].set_value(40);
    h.ui()[ht].set_value(20);
    h.send(Msg::SizeOk);
    assert_eq!(h.app().doc.size(), (40, 20));
    assert_eq!(
        h.app().doc.pixel(2, 2),
        RED,
        "nearest neighbour keeps the pixel"
    );
    assert_eq!(
        h.app().doc.pixel(3, 3),
        RED,
        "the source pixel became a 2×2 block"
    );
    assert_eq!(h.app().doc.pixel(4, 4), WHITE);
}

#[test]
fn bmp_saves_and_opens_through_the_demo_file_system() {
    let mut h = harness();
    new_image(&mut h, 8, 5);
    set_primary(&mut h, RED);
    h.send(Msg::Tool(Tool::Pencil));
    h.click(pixel(&h, 2, 2));

    h.send(Msg::FileResult(FileDialogResult::Save {
        path: "/Documents/test.bmp".to_owned(),
        filter: 0,
    }));
    assert_eq!(h.app().file_name, "test.bmp");
    assert!(h.app().files.exists("/Documents/test.bmp"));

    new_image(&mut h, 16, 16);
    h.send(Msg::FileResult(FileDialogResult::Open {
        path: "/Documents/test.bmp".to_owned(),
        filter: 0,
        read_only: false,
    }));
    assert_eq!(h.app().doc.size(), (8, 5));
    assert_eq!(h.app().doc.pixel(2, 2), RED);
    assert_eq!(h.app().doc.pixel(1, 1), WHITE);
    assert_eq!(h.app().file_name, "test.bmp");

    // The Save As dialog itself is bevel's common dialog; cancelling closes it.
    h.send(Msg::SaveFile);
    assert!(h.app().file.is_some());
    h.send(Msg::FileDialog(FileDialogAction::Cancel));
    assert!(h.app().file.is_none());
}

#[test]
fn renders_in_every_theme() {
    let mut h = harness();
    // A small drawing so the snapshot shows pixels, not just the demo landscape.
    set_primary(&mut h, Color::rgb(0x000080));
    h.send(Msg::Tool(Tool::Pencil));
    h.drag(pixel(&h, 6, 6), pixel(&h, 18, 18));
    h.send(Msg::Tool(Tool::Line));
    set_primary(&mut h, Color::rgb(0xff0000));
    h.drag(pixel(&h, 8, 30), pixel(&h, 56, 30));

    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("imagedit_classic");
    h.send(Msg::Theme(super::ThemeChoice::Xp));
    h.assert_snapshot("imagedit_xp");
    h.send(Msg::Theme(super::ThemeChoice::Vista));
    h.assert_snapshot("imagedit_vista");
    h.send(Msg::Theme(super::ThemeChoice::Classic));
    assert_eq!(h.app().theme, super::ThemeChoice::Classic);
    assert_eq!(h.app().doc.size(), (64, 48));
}

#[test]
fn the_demo_starts_with_a_drawing_and_sane_status() {
    let mut h = harness();
    assert_eq!(h.app().doc.size(), (64, 48));
    assert_eq!(h.app().doc.pixel(2, 2), Color::rgb(0x9ec2e0), "sky");
    let status = h.app().status;
    assert_eq!(h.ui()[status].text(2), Some("64 x 48"));
    assert_eq!(h.ui()[status].text(3), Some("Zoom: 6x"));
    assert_eq!(h.app().file_name, "untitled.bmp");
    assert_eq!(h.app().tool, Tool::Pencil);
    assert_eq!(h.app().primary, BLACK);
    assert_eq!(h.app().secondary, WHITE);
    assert_eq!(h.app().depth, 24);
}
