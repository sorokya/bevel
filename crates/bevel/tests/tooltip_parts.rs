//! Tooltips near the pointer over large widgets: each widget reports the row,
//! cell, node, line, tool, canvas or palette item under the pointer, so the
//! tooltip stands beside the pointer instead of outside the whole widget.

#![cfg(not(target_arch = "wasm32"))]

use std::path::Path;
use std::time::Duration;

use bevel::{
    Application, Canvas, ComponentPalette, Font, FormId, Grid, GridColumn, Handle, ListItem,
    ListView, ListViewStyle, Memo, PaletteItem, PalettePage, Panel, Point, Rect, ToolBar,
    ToolButton, TooltipOptions, TreeNode, TreeView, Ui, testing::Harness,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Clone, PartialEq)]
enum Msg {}

struct Widgets {
    form: FormId,
    list: Handle<ListView<Msg>>,
    tree: Handle<TreeView<Msg>>,
    grid: Handle<Grid<Msg>>,
    memo: Handle<Memo<Msg>>,
    toolbar: Handle<ToolBar<Msg>>,
    canvas: Handle<Canvas<Msg>>,
    palette: Handle<ComponentPalette<Msg>>,
}

impl Application for Widgets {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("valid Classic font"));
        let mut form = ui
            .form()
            .caption("Tooltip parts")
            .position(0, 0)
            .size(900, 720);
        let form_id = form.id();
        let list = form.add(
            ListView::new()
                .with_style(ListViewStyle::List)
                .items((0..200).map(|i| ListItem::new(format!("Row {i}")).hint("Row hint")))
                .bounds(10, 10, 400, 250),
        );
        let mut tree = TreeView::new().bounds(430, 10, 400, 250);
        for i in 0..200 {
            tree = tree.root(TreeNode::new(format!("Node {i}")).hint("Node hint"));
        }
        let tree = form.add(tree);
        let mut grid = Grid::new()
            .header(false)
            .indicator(false)
            .column(GridColumn::new("Item").with_width(500))
            .bounds(10, 270, 400, 250);
        grid.set_cells((0..200).map(|i| vec![format!("Cell {i}")]));
        for row in 0..200 {
            grid.set_cell_hint(row, 0, Some("Cell hint".to_owned()));
        }
        let grid = form.add(grid);
        let memo_text = (0..200)
            .map(|i| format!("line {i:03} some words here"))
            .collect::<Vec<_>>()
            .join("\n");
        let memo = form.add(
            Memo::new(memo_text)
                .hover_hint(|_, _| Some("Line hint".to_owned()))
                .bounds(430, 270, 400, 250),
        );
        let mut toolbar = ToolBar::new();
        for i in 0..12 {
            toolbar =
                toolbar.button(ToolButton::new(format!("Tool {i}")).hint(format!("Tool hint {i}")));
        }
        let toolbar_panel = form.add(Panel::new().bounds(10, 535, 400, 29));
        let toolbar = form.add_to(toolbar_panel, toolbar.bounds(0, 0, 400, 29));
        let canvas = form.add(
            Canvas::new()
                .with_hint("Canvas hint")
                .bounds(430, 535, 400, 115),
        );
        let palette_panel = form.add(Panel::new().bounds(10, 575, 220, 90));
        let palette = form.add_to(
            palette_panel,
            ComponentPalette::new()
                .pages([PalettePage::new("Standard").components((0..8).map(|i| {
                    PaletteItem::new(format!("Part {i}")).hint(format!("Palette hint {i}"))
                }))])
                .bounds(0, 0, 220, 90),
        );
        Widgets {
            form: form_id,
            list,
            tree,
            grid,
            memo,
            toolbar,
            canvas,
            palette,
        }
    }

    fn update(&mut self, never: Msg, _ui: &mut Ui<Msg>) {
        match never {}
    }
}

fn harness() -> Harness<Widgets> {
    let mut h = Harness::<Widgets>::new(900, 720).expect("a GPU adapter");
    h.ui().set_tooltip_options(
        TooltipOptions::default()
            .initial(Duration::ZERO)
            .reshow(Duration::ZERO)
            .autopop(Duration::ZERO)
            .max_width(0),
    );
    h
}

fn review_dir() -> std::path::PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("target")
        .join("review");
    std::fs::create_dir_all(&dir).expect("review directory");
    dir
}

fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.right() && a.right() > b.x && a.y < b.bottom() && a.bottom() > b.y
}

/// Shows the tooltip at a desktop point and checks it stands inside the window,
/// near the pointer, and never covers the pointer hotspot.
fn check_near(h: &mut Harness<Widgets>, at: Point, label: &str) {
    h.pointer_move(Point::new(2, 2));
    h.pointer_move(at);
    h.run_timers_after(Duration::from_millis(1));
    assert!(
        h.ui().has_tooltip(),
        "{label}: tooltip is showing at {at:?}"
    );
    let client = h.form_client_rect(h.app().form).expect("client rectangle");
    let bounds = Rect::new(0, 0, client.width, client.height);
    let tip = h.ui().popup_rect(0).expect("tooltip popup");
    assert!(
        tip.x >= bounds.x
            && tip.y >= bounds.y
            && tip.right() <= bounds.right()
            && tip.bottom() <= bounds.bottom(),
        "{label}: tooltip {tip:?} stays inside {bounds:?}"
    );
    let pointer = Point::new(at.x - client.x, at.y - client.y);
    let pointer_rect = Rect::new(pointer.x - 2, pointer.y - 2, 5, 5);
    assert!(
        !intersects(tip, pointer_rect),
        "{label}: tooltip {tip:?} hides the pointer {pointer:?}"
    );
    let dx = if pointer.x < tip.x {
        tip.x - pointer.x
    } else if pointer.x >= tip.right() {
        pointer.x - tip.right() + 1
    } else {
        0
    };
    let dy = if pointer.y < tip.y {
        tip.y - pointer.y
    } else if pointer.y >= tip.bottom() {
        pointer.y - tip.bottom() + 1
    } else {
        0
    };
    assert!(
        dx <= 28 && dy <= 32,
        "{label}: tooltip {tip:?} is far from pointer {pointer:?} (dx {dx}, dy {dy})"
    );
}

fn edge_points(rect: Rect) -> [(&'static str, Point); 4] {
    [
        ("top-left", Point::new(rect.x + 8, rect.y + 8)),
        ("top-right", Point::new(rect.right() - 24, rect.y + 8)),
        ("bottom-left", Point::new(rect.x + 8, rect.bottom() - 24)),
        (
            "bottom-right",
            Point::new(rect.right() - 24, rect.bottom() - 24),
        ),
    ]
}

fn check_widget_edges(h: &mut Harness<Widgets>, rect: Rect, name: &str, save_picture: bool) {
    for (corner, point) in edge_points(rect) {
        check_near(h, point, &format!("{name} {corner}"));
        if save_picture && corner == "top-left" {
            let path = review_dir().join(format!("r12-bugs-tooltip-{name}.png"));
            h.render().save_png(&path).expect("save tooltip picture");
        }
    }
}

#[test]
fn every_large_widget_shows_its_tooltip_beside_the_pointer_near_all_edges() {
    let mut h = harness();
    let app = &h.app();
    let list = h.widget_rect(app.list).expect("list");
    let tree = h.widget_rect(app.tree).expect("tree");
    let grid = h.widget_rect(app.grid).expect("grid");
    let memo = h.widget_rect(app.memo).expect("memo");
    let canvas = h.widget_rect(app.canvas).expect("canvas");
    let toolbar_buttons = h
        .toolbar_button_rects(h.app().toolbar)
        .expect("toolbar buttons");
    check_widget_edges(&mut h, list, "list", true);
    check_widget_edges(&mut h, tree, "tree", true);
    check_widget_edges(&mut h, grid, "grid", true);
    check_widget_edges(&mut h, memo, "memo", true);
    check_widget_edges(&mut h, canvas, "canvas", true);
    // The palette's first and last items sit at the left and right ends of
    // its strip; test each near its top and bottom.
    let palette_handle = h.app().palette;
    let palette_rect = h.widget_rect(palette_handle).expect("palette");
    let first_rel = h.ui()[palette_handle]
        .button_rect(0, 0)
        .expect("first palette item");
    let last_rel = (0..8)
        .filter_map(|index| h.ui()[palette_handle].button_rect(0, index))
        .last()
        .expect("last palette item");
    let first_item = first_rel.translate(palette_rect.origin());
    let last_item = last_rel.translate(palette_rect.origin());
    for (label, at) in [
        (
            "palette first top",
            Point::new(first_item.x + 4, first_item.y + 4),
        ),
        (
            "palette last top",
            Point::new(last_item.right() - 4, last_item.y + 4),
        ),
        (
            "palette first bottom",
            Point::new(first_item.x + 4, first_item.bottom() - 4),
        ),
        (
            "palette last bottom",
            Point::new(last_item.right() - 4, last_item.bottom() - 4),
        ),
    ] {
        check_near(&mut h, at, label);
    }
    let at = Point::new(first_item.x + 6, first_item.y + 8);
    h.pointer_move(Point::new(2, 2));
    h.pointer_move(at);
    h.run_timers_after(Duration::from_millis(1));
    let path = review_dir().join("r12-bugs-tooltip-palette.png");
    h.render().save_png(&path).expect("save palette picture");
    // Toolbar buttons: the first and last buttons near the left and right,
    // each near its top and bottom.
    let first = toolbar_buttons[0];
    let last = *toolbar_buttons.last().expect("last tool button");
    for (label, at) in [
        (
            "toolbar first top",
            Point::new(first.x + first.width / 2, first.y + 2),
        ),
        (
            "toolbar first bottom",
            Point::new(first.x + first.width / 2, first.bottom() - 2),
        ),
        (
            "toolbar last top",
            Point::new(last.x + last.width / 2, last.y + 2),
        ),
        (
            "toolbar last bottom",
            Point::new(last.x + last.width / 2, last.bottom() - 2),
        ),
    ] {
        check_near(&mut h, at, label);
    }
    let path = review_dir().join("r12-bugs-tooltip-toolbar.png");
    h.pointer_move(Point::new(2, 2));
    let at = Point::new(first.x + first.width / 2, first.y + 8);
    h.pointer_move(at);
    h.run_timers_after(Duration::from_millis(1));
    h.render().save_png(&path).expect("save toolbar picture");
}

#[test]
fn moving_to_another_row_with_the_same_text_moves_the_tooltip() {
    let mut h = harness();
    let list = h.widget_rect(h.app().list).expect("list");
    let first = Point::new(list.x + 40, list.y + 12);
    h.pointer_move(first);
    h.run_timers_after(Duration::from_millis(1));
    assert!(h.ui().has_tooltip());
    assert_eq!(h.ui().tooltip_text(), Some("Row hint"));
    let before = h.ui().popup_rect(0).expect("first tooltip");
    let second = Point::new(list.x + 40, list.y + 132);
    h.pointer_move(second);
    assert!(h.ui().has_tooltip(), "same text keeps the tooltip showing");
    let after = h.ui().popup_rect(0).expect("moved tooltip");
    assert!(
        after.y >= before.y + 90,
        "the tooltip moved down with the pointer: {before:?} -> {after:?}"
    );
    let client = h.form_client_rect(h.app().form).expect("client");
    let pointer = Point::new(second.x - client.x, second.y - client.y);
    let pointer_rect = Rect::new(pointer.x - 2, pointer.y - 2, 5, 5);
    assert!(!intersects(after, pointer_rect));
    let path = review_dir().join("r12-bugs-tooltip-moved-row.png");
    h.render()
        .save_png(&path)
        .expect("save moved tooltip picture");
}

#[test]
fn a_plain_button_still_places_its_tooltip_below_it_as_before() {
    struct Plain {
        form: FormId,
        button: Handle<bevel::Button<()>>,
    }
    impl Application for Plain {
        type Message = ();
        fn init(ui: &mut Ui<()>) -> Self {
            ui.set_font(Font::from_bytes(FONT).expect("valid font"));
            let mut form = ui.form().caption("Plain").position(0, 0).size(400, 300);
            let form_id = form.id();
            let button = form.add(
                bevel::Button::new("Press")
                    .with_hint("Plain button hint")
                    .bounds(180, 140, 80, 24),
            );
            Plain {
                form: form_id,
                button,
            }
        }
        fn update(&mut self, _: (), _: &mut Ui<()>) {}
    }
    let mut h = Harness::<Plain>::new(400, 300).expect("a GPU adapter");
    h.ui().set_tooltip_options(
        TooltipOptions::default()
            .initial(Duration::ZERO)
            .reshow(Duration::ZERO)
            .autopop(Duration::ZERO)
            .max_width(0),
    );
    let rect = h.widget_rect(h.app().button).expect("button");
    let at = Point::new(rect.x + 20, rect.y + 12);
    h.pointer_move(at);
    h.run_timers_after(Duration::from_millis(1));
    let tip = h.ui().popup_rect(0).expect("tooltip");
    let client = h.form_client_rect(h.app().form).expect("client");
    let button = rect.translate(Point::new(-client.x, -client.y));
    assert!(
        !intersects(tip, button),
        "a plain button's tooltip still stands clear of the whole button: {tip:?} {button:?}"
    );
}
