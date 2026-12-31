//! Mouse-wheel scrolling: the lines-per-notch rule in every scrolling widget,
//! high-resolution/smooth deltas accumulating across events, and repeated notches.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Application, Button, Column, Grid, GridColumn, Handle, ListBox, ListItem, ListView, Memo,
    Point, Rect, ScrollBars, ScrollBox, TreeNode, TreeView, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

struct WheelApp {
    list_box: Handle<ListBox<()>>,
    list_view: Handle<ListView<()>>,
    tree_view: Handle<TreeView<()>>,
    grid: Handle<Grid<()>>,
    memo: Handle<Memo<()>>,
    scroll_box: Handle<ScrollBox>,
}

impl Application for WheelApp {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Wheel").size(720, 680);
        let list_box = form.add(
            ListBox::new()
                .virtual_rows(100, |row| format!("Row {row}"))
                .bounds(8, 8, 200, 120),
        );
        let list_view = form.add(
            ListView::new()
                .column(Column::new("Name").with_width(150))
                .items((0..40).map(|i| ListItem::new(format!("File {i}"))))
                .bounds(216, 8, 240, 150),
        );
        let tree_view = form.add(TreeView::new().bounds(464, 8, 240, 150));

        let mut grid = Grid::new()
            .with_row_height(24)
            .column(GridColumn::new("Name").with_width(150))
            .column(GridColumn::new("Kind").with_width(90))
            .bounds(8, 166, 450, 160);
        grid.set_cells(
            (0..40)
                .map(|i| vec![format!("Item {i}"), "Part".to_owned()])
                .collect::<Vec<_>>(),
        );
        let grid = form.add(grid);

        let text: String = (0..60).map(|i| format!("line {i}\r\n")).collect();
        let memo = form.add(
            Memo::new(text)
                .with_scroll_bars(ScrollBars::Both)
                .bounds(464, 166, 240, 160),
        );
        let scroll_box = form.add(ScrollBox::new().bounds(8, 334, 696, 300));
        form.add_to(
            scroll_box,
            Button::new("Tall and wide").bounds(8, 8, 1200, 1200),
        );

        let root = form.ui()[tree_view].add_root(TreeNode::new("Workspace").has_children(true));
        for i in 0..20 {
            form.ui()[tree_view].add_child(root, TreeNode::new(format!("Node {i}")));
        }
        form.ui()[tree_view].expand(root);
        Self {
            list_box,
            list_view,
            tree_view,
            grid,
            memo,
            scroll_box,
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

fn harness() -> Harness<WheelApp> {
    let mut h = Harness::new(740, 700).expect("a GPU adapter");
    h.render();
    h
}

fn point_in(rect: Rect) -> Point {
    Point::new(
        rect.x + rect.width.min(60) / 2,
        rect.y + rect.height.min(80) / 2,
    )
}

#[test]
fn one_notch_scrolls_three_lines_in_every_scrolling_widget() {
    let mut h = harness();

    let list_box = h.app().list_box;
    let point = point_in(h.widget_rect(list_box).unwrap());
    h.wheel(point, -1);
    assert_eq!(
        h.ui()[list_box].top_row(),
        3,
        "ListBox: one notch is 3 rows"
    );

    let list_view = h.app().list_view;
    let point = point_in(h.widget_rect(list_view).unwrap());
    h.wheel(point, -1);
    assert_eq!(
        h.ui()[list_view].top_row(),
        3,
        "ListView: one notch is 3 rows"
    );

    let tree_view = h.app().tree_view;
    let point = point_in(h.widget_rect(tree_view).unwrap());
    h.wheel(point, -1);
    assert_eq!(
        h.ui()[tree_view].top_row(),
        3,
        "TreeView: one notch is 3 rows"
    );

    let grid = h.app().grid;
    let point = point_in(h.widget_rect(grid).unwrap());
    h.wheel(point, -1);
    assert_eq!(h.ui()[grid].top_row(), 3, "Grid: one notch is 3 rows");

    let memo = h.app().memo;
    let point = point_in(h.widget_rect(memo).unwrap());
    h.wheel(point, -1);
    assert_eq!(
        h.ui()[memo].scroll_position().y,
        3,
        "Memo: one notch is 3 lines"
    );

    let scroll_box = h.app().scroll_box;
    let point = point_in(h.widget_rect(scroll_box).unwrap());
    h.wheel(point, -1);
    assert_eq!(
        h.ui()[scroll_box].scroll_position().y,
        24,
        "ScrollBox: one notch is 3 lines of 8 px"
    );
}

#[test]
fn lines_per_notch_setting_controls_every_widget() {
    let mut h = harness();
    assert_eq!(h.ui().wheel_lines(), 3, "the Win32 default");
    h.ui().set_wheel_lines(5);
    assert_eq!(h.ui().wheel_lines(), 5);

    let list_view = h.app().list_view;
    let point = point_in(h.widget_rect(list_view).unwrap());
    h.wheel(point, -1);
    assert_eq!(
        h.ui()[list_view].top_row(),
        5,
        "ListView follows the setting"
    );

    let scroll_box = h.app().scroll_box;
    let point = point_in(h.widget_rect(scroll_box).unwrap());
    h.wheel(point, -1);
    assert_eq!(
        h.ui()[scroll_box].scroll_position().y,
        40,
        "ScrollBox follows the setting"
    );

    let memo = h.app().memo;
    let point = point_in(h.widget_rect(memo).unwrap());
    h.wheel(point, -1);
    assert_eq!(
        h.ui()[memo].scroll_position().y,
        5,
        "Memo follows the setting"
    );

    h.ui().set_wheel_lines(1);
    let grid = h.app().grid;
    let point = point_in(h.widget_rect(grid).unwrap());
    h.wheel(point, -1);
    assert_eq!(h.ui()[grid].top_row(), 1, "Grid follows the setting");
}

#[test]
fn many_small_high_resolution_deltas_sum_to_one_notch() {
    let mut h = harness();

    let list_view = h.app().list_view;
    let point = point_in(h.widget_rect(list_view).unwrap());
    for _ in 0..10 {
        h.wheel_notches(point, -0.1);
    }
    assert_eq!(
        h.ui()[list_view].top_row(),
        3,
        "ten 1/10-notch smooth events scroll the same as one notch"
    );

    let tree_view = h.app().tree_view;
    let point = point_in(h.widget_rect(tree_view).unwrap());
    for _ in 0..10 {
        h.wheel_notches(point, -0.1);
    }
    assert_eq!(
        h.ui()[tree_view].top_row(),
        3,
        "TreeView accumulates fractions"
    );

    let grid = h.app().grid;
    let point = point_in(h.widget_rect(grid).unwrap());
    for _ in 0..10 {
        h.wheel_notches(point, -0.1);
    }
    assert_eq!(h.ui()[grid].top_row(), 3, "Grid accumulates fractions");

    let memo = h.app().memo;
    let point = point_in(h.widget_rect(memo).unwrap());
    for _ in 0..10 {
        h.wheel_notches(point, -0.1);
    }
    assert_eq!(
        h.ui()[memo].scroll_position().y,
        3,
        "Memo accumulates fractions"
    );

    let scroll_box = h.app().scroll_box;
    let point = point_in(h.widget_rect(scroll_box).unwrap());
    for _ in 0..10 {
        h.wheel_notches(point, -0.1);
    }
    assert_eq!(
        h.ui()[scroll_box].scroll_position().y,
        24,
        "ScrollBox accumulates fractions"
    );
}

#[test]
fn pixel_deltas_accumulate_into_lines() {
    let mut h = harness();
    let list_view = h.app().list_view;
    let point = point_in(h.widget_rect(list_view).unwrap());
    // On Linux/Wayland/X11 a fallback wheel notch is 15 logical pixels and must map to
    // wheel_lines lines (3 rows at the default); elsewhere a text line is 13 px, so one
    // notch is 39 px. Send the deltas one pixel at a time to prove they accumulate.
    #[cfg(target_os = "linux")]
    let pixels = 15;
    #[cfg(not(target_os = "linux"))]
    let pixels = 39;
    for _ in 0..pixels {
        h.wheel_pixels(point, 0.0, -1.0);
    }
    assert_eq!(
        h.ui()[list_view].top_row(),
        3,
        "one notch-equivalent of smooth pixel deltas is 3 rows"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn linux_pixel_notch_follows_the_wheel_lines_setting() {
    let mut h = harness();
    h.ui().set_wheel_lines(5);
    let list_view = h.app().list_view;
    let point = point_in(h.widget_rect(list_view).unwrap());
    // 15 logical pixels is one Linux notch, which is now 5 lines/rows.
    for _ in 0..15 {
        h.wheel_pixels(point, 0.0, -1.0);
    }
    assert_eq!(
        h.ui()[list_view].top_row(),
        5,
        "15 px stays one notch when the app changes lines per notch"
    );
}

#[test]
fn fast_repeated_notches_are_not_lost() {
    let mut h = harness();
    let list_view = h.app().list_view;
    let point = point_in(h.widget_rect(list_view).unwrap());
    for _ in 0..5 {
        h.wheel(point, -1);
    }
    assert_eq!(h.ui()[list_view].top_row(), 15, "five back-to-back notches");

    let list_box = h.app().list_box;
    let point = point_in(h.widget_rect(list_box).unwrap());
    for _ in 0..4 {
        h.wheel_notches(point, -1.0);
    }
    assert_eq!(h.ui()[list_box].top_row(), 12, "four quick notches");

    let scroll_box = h.app().scroll_box;
    let point = point_in(h.widget_rect(scroll_box).unwrap());
    h.wheel(point, -3);
    assert_eq!(
        h.ui()[scroll_box].scroll_position().y,
        72,
        "a three-notch event"
    );
}

#[test]
fn horizontal_wheel_uses_the_same_lines_per_notch() {
    let mut h = harness();
    let scroll_box = h.app().scroll_box;
    let point = point_in(h.widget_rect(scroll_box).unwrap());
    h.hwheel(point, 1);
    assert_eq!(
        h.ui()[scroll_box].scroll_position().x,
        24,
        "one notch is 3 lines of 8 px"
    );
    h.hwheel(point, -1);
    assert_eq!(h.ui()[scroll_box].scroll_position().x, 0);

    h.ui().set_wheel_lines(5);
    h.hwheel(point, 1);
    assert_eq!(
        h.ui()[scroll_box].scroll_position().x,
        40,
        "the setting applies sideways too"
    );
}
