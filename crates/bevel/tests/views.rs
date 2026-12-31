//! List views, tree views and headers: their look in both schemes, children loaded on
//! demand, column clicks and resizing, selection from the mouse and the keyboard, and a
//! virtual list of a hundred thousand rows.

#![cfg(not(target_arch = "wasm32"))]

use std::{cell::Cell, rc::Rc};

use bevel::{
    Alignment, Application, Column, Handle, Image, ImageList, Key, ListGroup, ListItem, ListView,
    Modifiers, NodeId, Point, Rect, Scheme, Tooltip, TreeNode, TreeView, Ui,
    testing::{Harness, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const ICONS: &[u8] = include_bytes!("../../../assets/icons/icons16.bmp");
const FOLDER: usize = 0;
const FOLDER_OPEN: usize = 1;
const DOCUMENT: usize = 2;
const DRIVE: usize = 4;
const COMPUTER: usize = 5;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Expand(NodeId),
    Collapse(NodeId),
    Folder(Option<NodeId>),
    Rename(NodeId, String),
    File(Option<usize>),
    Open(usize),
    Sort(usize),
    Big(Option<usize>),
    Context(usize, Point),
}

struct Views {
    log: Vec<Msg>,
    tree: Handle<TreeView<Msg>>,
    list: Handle<ListView<Msg>>,
    big: Handle<ListView<Msg>>,
    files: Vec<(String, u32, &'static str)>,
}

fn icons() -> ImageList {
    let strip = Image::from_bmp(ICONS)
        .expect("a valid BMP")
        .with_auto_color_key();
    let mut list = ImageList::new(16, 16);
    list.add_strip(&strip);
    list
}

fn folder(name: &str, path: &str) -> TreeNode {
    TreeNode::new(name)
        .key(path)
        .image(FOLDER)
        .selected_image(FOLDER_OPEN)
        .has_children(true)
}

impl Views {
    fn items(&self) -> Vec<ListItem> {
        self.files
            .iter()
            .map(|(name, size, kind)| {
                ListItem::new(name.clone())
                    .image(DOCUMENT)
                    .subitem(format!("{size} KB"))
                    .subitem(*kind)
            })
            .collect()
    }
}

impl Application for Views {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let images = icons();
        let mut form = ui.form().caption("Views").position(4, 4).size(392, 292);
        let tree = form.add(
            TreeView::new()
                .with_images(images.clone())
                .hide_selection(false)
                .root(
                    TreeNode::new("My Computer")
                        .key("/")
                        .image(COMPUTER)
                        .has_children(true),
                )
                .on_change(Msg::Folder)
                .on_expand(Msg::Expand)
                .on_collapse(Msg::Collapse)
                .editable_labels(true)
                .on_label_edit(Msg::Rename)
                .bounds(8, 8, 140, 150),
        );
        let list = form.add(
            ListView::new()
                .with_images(images)
                .column(Column::new("Name").with_width(100))
                .column(
                    Column::new("Size")
                        .with_width(60)
                        .with_alignment(Alignment::Right),
                )
                .column(Column::new("Type").with_width(90))
                .on_change(Msg::File)
                .on_activate(Msg::Open)
                .on_column_click(Msg::Sort)
                .on_context_menu(Msg::Context)
                .bounds(156, 8, 220, 150),
        );
        let big = form.add(
            ListView::new()
                .column(Column::new("Row").with_width(120))
                .column(Column::new("Square").with_width(120))
                .row_select(true)
                .virtual_rows(100_000, |row| {
                    ListItem::new(format!("Row {row}")).subitem(format!("{}", row * row))
                })
                .on_change(Msg::Big)
                .bounds(8, 166, 368, 90),
        );
        let files = vec![
            ("readme.txt".to_owned(), 4, "Text Document"),
            ("letter.doc".to_owned(), 22, "Document"),
            ("budget.xls".to_owned(), 18, "Worksheet"),
            ("a very long file name.txt".to_owned(), 1, "Text Document"),
        ];
        let app = Views {
            log: Vec::new(),
            tree,
            list,
            big,
            files,
        };
        let items = app.items();
        ui[app.list].set_items(items);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match &message {
            // Children arrive when a folder first expands, as from a slow disk.
            Msg::Expand(id) if ui[self.tree].children(*id).is_none() => {
                let key = ui[self.tree].key(*id).unwrap_or_default().to_owned();
                let children = match key.as_str() {
                    "/" => vec![
                        TreeNode::new("Floppy (A:)").key("a:").image(DRIVE),
                        TreeNode::new("Disk (C:)")
                            .key("c:")
                            .image(DRIVE)
                            .has_children(true),
                    ],
                    "c:" => vec![folder("Program Files", "c:/p"), folder("Windows", "c:/w")],
                    _ => Vec::new(),
                };
                ui[self.tree].set_children(*id, children);
            }
            Msg::Sort(column) => {
                match column {
                    1 => self.files.sort_by_key(|f| f.1),
                    _ => self.files.sort(),
                }
                let items = self.items();
                ui[self.list].set_items(items);
            }
            _ => {}
        }
        self.log.push(message);
    }
}

fn harness() -> Harness<Views> {
    Harness::new(400, 320).expect("a GPU adapter")
}

/// The middle of row `row` of the tree (16 px rows inside the 2 px border).
fn tree_row(h: &Harness<Views>, x: i32, row: i32) -> Point {
    let r = h.widget_rect(h.app().tree).unwrap();
    Point::new(r.x + 2 + x, r.y + 2 + 16 * row + 8)
}

#[test]
fn renders_in_both_schemes() {
    let mut h = harness();
    // Open My Computer and C:, select Windows; select a file in the list.
    h.click(tree_row(&h, 8, 0));
    h.click(tree_row(&h, 27, 2));
    h.click(tree_row(&h, 70, 4));
    let list = h.widget_rect(h.app().list).unwrap();
    h.click(Point::new(list.x + 40, list.y + 2 + 17 + 17 + 8));
    h.assert_snapshot("views_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("views_classic");
}

#[test]
fn folders_load_when_they_expand() {
    let mut h = harness();
    let tree = h.app().tree;
    let root = h.ui()[tree].roots()[0];
    assert_eq!(h.ui()[tree].children(root), None);
    // The + box of a root sits 8 px into the first indent.
    h.click(tree_row(&h, 8, 0));
    assert_eq!(h.app().log, [Msg::Expand(root)]);
    assert_eq!(h.ui()[tree].visible_nodes().len(), 3);
    // Keyboard: select the root, Down to C:, Right expands it, Right again enters it.
    h.focus_widget(tree);
    h.click(tree_row(&h, 30, 0));
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::NONE);
    let selected = h.ui()[tree].selected().unwrap();
    assert_eq!(h.ui()[tree].caption(selected), Some("Program Files"));
    // Left goes to the parent, Left again collapses it.
    h.press_key(Key::Left, Modifiers::NONE);
    h.press_key(Key::Left, Modifiers::NONE);
    let selected = h.ui()[tree].selected().unwrap();
    assert_eq!(h.ui()[tree].key(selected), Some("c:"));
    assert!(!h.ui()[tree].is_expanded(selected));
    assert!(matches!(h.app().log.last(), Some(Msg::Collapse(_))));
    h.assert_snapshot("tree_keyboard");
}

#[test]
fn labels_edit_in_place() {
    let mut h = harness();
    let tree = h.app().tree;
    h.click(tree_row(&h, 40, 0));
    h.focus_widget(tree);
    h.press_key(Key::F(2), Modifiers::NONE);
    assert_eq!(
        h.ui()[tree].editing(),
        Some(h.ui()[tree].roots()[0]),
        "F2 starts an in-place edit"
    );
    h.type_text("Renamed");
    h.assert_snapshot("tree_label_edit");
    h.press_key(Key::Enter, Modifiers::NONE);
    let root = h.ui()[tree].roots()[0];
    assert_eq!(h.ui()[tree].editing(), None);
    assert_eq!(h.ui()[tree].caption(root), Some("Renamed"));
    assert_eq!(
        h.app().log.last(),
        Some(&Msg::Rename(root, "Renamed".to_owned()))
    );

    // Esc discards the typed text and sends nothing.
    let before = h.app().log.len();
    h.press_key(Key::F(2), Modifiers::NONE);
    h.type_text("Discarded");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.ui()[tree].editing(), None);
    assert_eq!(h.ui()[tree].caption(root), Some("Renamed"));
    assert_eq!(h.app().log.len(), before, "Esc sends no label message");
}

#[test]
fn ctrl_and_shift_select_multiple_tree_rows() {
    let mut h = harness();
    let tree = h.app().tree;
    // Expand My Computer, then Disk (C:) so its two folders are visible.
    h.click(tree_row(&h, 8, 0));
    h.click(tree_row(&h, 27, 2));
    h.click(tree_row(&h, 80, 3));
    let first = h.ui()[tree].selected().expect("selected row");
    assert_eq!(h.ui()[tree].caption(first), Some("Program Files"));

    // Command+click adds another row; Command+click again removes it.
    h.hold(command_modifiers());
    h.click(tree_row(&h, 80, 4));
    h.hold(Modifiers::NONE);
    let selected = h.ui()[tree].selected_rows();
    assert_eq!(selected.len(), 2, "Command+click adds to the selection");
    assert_eq!(h.ui()[tree].caption(selected[1]), Some("Windows"));
    h.hold(command_modifiers());
    h.click(tree_row(&h, 80, 4));
    h.hold(Modifiers::NONE);
    assert_eq!(
        h.ui()[tree].selected_rows(),
        vec![first],
        "Command+click toggles the row off"
    );

    // Shift+click selects the visible range from the anchor.
    h.click(tree_row(&h, 80, 1));
    h.hold(Modifiers::SHIFT);
    h.click(tree_row(&h, 80, 4));
    h.hold(Modifiers::NONE);
    let range = h.ui()[tree].selected_rows();
    assert_eq!(range.len(), 4, "Shift+click selects the range");
    assert_eq!(h.ui()[tree].caption(range[0]), Some("Floppy (A:)"));
    assert_eq!(h.ui()[tree].caption(range[3]), Some("Windows"));
    assert_eq!(
        h.ui()[tree].selected(),
        range.last().copied(),
        "the clicked row is the primary selection"
    );

    // Command+A selects every visible row.
    h.focus_widget(tree);
    h.press_key(Key::Char('a'), command_modifiers());
    assert_eq!(
        h.ui()[tree].selected_rows().len(),
        h.ui()[tree].visible_nodes().len()
    );
}

#[test]
fn a_double_click_expands() {
    let mut h = harness();
    let tree = h.app().tree;
    h.double_click(tree_row(&h, 40, 0));
    let root = h.ui()[tree].roots()[0];
    assert!(h.ui()[tree].is_expanded(root));
    // `-` collapses, `*` expands everything loaded.
    h.focus_widget(tree);
    h.type_text("-");
    assert!(!h.ui()[tree].is_expanded(root));
    h.type_text("*");
    assert!(h.ui()[tree].is_expanded(root));
}

#[test]
fn report_header_has_no_empty_stub_after_the_last_column() {
    let mut h = Harness::<Views>::new(420, 320).expect("a GPU adapter");
    let image = h.render();
    let r = h.widget_rect(h.app().big).expect("the list is laid out");
    // The two columns total 240 px inside a 348 px header; the rest is plain face.
    let x = (r.x + 2 + 240 + 20) as u32;
    assert_eq!(
        image.pixel(x, (r.y + 2) as u32),
        image.pixel(x, (r.y + 2 + 5) as u32),
        "the header face continues flat past the last column"
    );
}

#[test]
fn report_header_face_continues_over_the_vertical_scrollbar() {
    let mut h = harness();
    let image = h.render();
    let r = h.widget_rect(h.app().big).expect("the list is laid out");
    let header_y = (r.y + 2 + 5) as u32;
    let face = image.pixel((r.x + 250) as u32, header_y);
    // The vertical scrollbar is at the right edge; its top corner is painted as header face
    // rather than a scrollbar arrow or a blank cell.
    let bar_x = (r.x + r.width - 2 - 10) as u32;
    assert_eq!(
        image.pixel(bar_x, header_y),
        face,
        "the header face continues above the vertical scrollbar"
    );
    let bar_y = (r.y + 2 + 17 + 8) as u32;
    assert_ne!(
        image.pixel(bar_x, bar_y),
        face,
        "the scrollbar starts below the header"
    );
}

#[test]
fn rows_select_and_open() {
    let mut h = harness();
    let list = h.app().list;
    let r = h.widget_rect(list).unwrap();
    // Rows are 17 px under the 17 px header.
    let row = |i: i32| Point::new(r.x + 40, r.y + 2 + 17 + 17 * i + 8);
    h.click(row(2));
    assert_eq!(h.app().log, [Msg::File(Some(2))]);
    h.double_click(row(1));
    assert_eq!(h.app().log[1..], [Msg::File(Some(1)), Msg::Open(1)]);
    // Enter opens; Down moves; a click below the rows clears the selection.
    h.press_key(Key::Down, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().log[3..], [Msg::File(Some(2)), Msg::Open(2)]);
    // (Row 5: the columns are wider than the view, so a scroll bar takes the bottom.)
    h.click(row(5));
    assert_eq!(h.app().log.last(), Some(&Msg::File(None)));
    assert_eq!(h.ui()[list].selected(), None);
}

struct SubitemIcons {
    icon_only: Handle<ListView<()>>,
    with_text: Handle<ListView<()>>,
}

const SUBITEM_ICON_COLORS: [[u8; 4]; 7] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 0, 255],
    [0, 255, 255, 255],
    [255, 0, 255, 255],
    [128, 0, 255, 255],
];

impl Application for SubitemIcons {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Subitem Icons")
            .position(4, 4)
            .size(300, 190);
        let mut images = ImageList::new(16, 16);
        for color in SUBITEM_ICON_COLORS {
            images.push(solid(16, color));
        }
        let mut item = ListItem::new("Row")
            .subitem("")
            .subitem("")
            .subitem("")
            .subitem("")
            .subitem("");
        for column in 1..=5 {
            item = item.subitem_image(column, column - 1);
        }
        let icon_only = form.add(
            ListView::new()
                .with_images(images.clone())
                .column(Column::new("Name").with_width(60))
                .column(
                    Column::new("18")
                        .with_width(18)
                        .with_alignment(Alignment::Center),
                )
                .column(
                    Column::new("19")
                        .with_width(19)
                        .with_alignment(Alignment::Center),
                )
                .column(
                    Column::new("20")
                        .with_width(20)
                        .with_alignment(Alignment::Center),
                )
                .column(
                    Column::new("21")
                        .with_width(21)
                        .with_alignment(Alignment::Center),
                )
                .column(
                    Column::new("22")
                        .with_width(22)
                        .with_alignment(Alignment::Center),
                )
                .items([item])
                .bounds(10, 10, 270, 70),
        );
        let with_text = form.add(
            ListView::new()
                .with_images(images)
                .column(Column::new("Name").with_width(60))
                .column(Column::new("Narrow").with_width(20))
                .column(Column::new("Wide").with_width(90))
                .items([ListItem::new("Row")
                    .subitem("Hello")
                    .subitem_image(1, 5)
                    .subitem("Hello")
                    .subitem_image(2, 6)])
                .bounds(10, 90, 270, 70),
        );
        Self {
            icon_only,
            with_text,
        }
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn subitem_icons_center_alone_and_keep_their_pixels_with_text() {
    let mut h = Harness::<SubitemIcons>::new(340, 240).expect("a GPU adapter");
    let image = h.render();
    let border = h.ui().theme_metrics().field_border.max(0);
    let bbox = |rect: Rect, color: [u8; 4]| {
        let (mut count, mut min_x, mut max_x, mut min_y, mut max_y) =
            (0usize, u32::MAX, 0u32, u32::MAX, 0u32);
        for y in rect.y.max(0) as u32..(rect.bottom().min(image.height as i32)).max(0) as u32 {
            for x in rect.x.max(0) as u32..(rect.right().min(image.width as i32)).max(0) as u32 {
                if image.pixel(x, y) == color {
                    count += 1;
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        (count, min_x, max_x, min_y, max_y)
    };

    let rect = h
        .widget_rect(h.app().icon_only)
        .expect("the list is laid out");
    let mut cell_x = rect.x + border + 60;
    for (width, color) in [18, 19, 20, 21, 22].into_iter().zip(SUBITEM_ICON_COLORS) {
        let (count, min_x, max_x, min_y, max_y) = bbox(rect, color);
        assert_eq!(
            count,
            16 * 16,
            "the {width} px column draws every icon pixel"
        );
        assert_eq!(
            min_x as i32,
            cell_x + ((width - 16) / 2).max(0),
            "the icon is centered in the {width} px column"
        );
        assert_eq!(max_x - min_x + 1, 16);
        assert_eq!(max_y - min_y + 1, 16);
        cell_x += width;
    }

    let rect = h
        .widget_rect(h.app().with_text)
        .expect("the list is laid out");
    let narrow_x = rect.x + border + 60;
    let (count, min_x, max_x, min_y, max_y) = bbox(rect, SUBITEM_ICON_COLORS[5]);
    assert_eq!(
        count,
        16 * 16,
        "the narrow text cell draws every icon pixel"
    );
    assert_eq!(
        min_x as i32,
        narrow_x + 4,
        "the left padding shrinks to the room a 20 px column has"
    );
    assert_eq!(max_x - min_x + 1, 16);
    assert_eq!(max_y - min_y + 1, 16);

    let wide_x = narrow_x + 20;
    let (count, min_x, max_x, min_y, max_y) = bbox(rect, SUBITEM_ICON_COLORS[6]);
    assert_eq!(count, 16 * 16, "the wide text cell draws every icon pixel");
    assert_eq!(
        min_x as i32,
        wide_x + 6,
        "a wide cell puts the icon at its content edge"
    );
    assert_eq!(max_x - min_x + 1, 16);
    let mut text_pixels = 0;
    for y in min_y..=max_y {
        for x in (max_x + 1)..(wide_x + 90) as u32 {
            let pixel = image.pixel(x, y);
            if pixel[0] < 100 && pixel[1] < 100 && pixel[2] < 100 {
                text_pixels += 1;
            }
        }
    }
    assert!(text_pixels > 0, "the text draws to the right of the icon");
}

#[test]
fn list_hit_test_and_row_context_menu() {
    let mut h = harness();
    let list = h.app().list;
    let r = h.widget_rect(list).unwrap();
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    // A point in the third row (17 px header + 17 px rows).
    let local_row2 = Point::new(40, 2 + 17 + 17 * 2 + 8);
    assert_eq!(
        h.ui()[list].hit_test(local_row2, font.as_ref(), &metrics),
        Some(2)
    );
    assert_eq!(
        h.ui()[list].hit_test(Point::new(40, 5), font.as_ref(), &metrics),
        None,
        "the header is not a row"
    );
    assert_eq!(
        h.ui()[list].hit_test(Point::new(40, 140), font.as_ref(), &metrics),
        None,
        "empty space past the rows is not a row"
    );

    // Right click gives the row under the pointer and widget-local point.
    let point = Point::new(r.x + 40, r.y + local_row2.y);
    h.right_click(point);
    assert_eq!(h.app().log, [Msg::Context(2, local_row2)]);

    // Shift+F10 / Menu key use the caret row.
    h.focus_widget(list);
    h.ui()[list].set_selected(Some(1));
    h.render();
    h.press_key(Key::F(10), Modifiers::SHIFT);
    let last = h.app().log.last().cloned().expect("a context message");
    match last {
        Msg::Context(row, at) => {
            assert_eq!(row, 1);
            assert_eq!(
                h.ui()[list].hit_test(at, font.as_ref(), &metrics),
                Some(1),
                "the keyboard anchor is on the caret row"
            );
        }
        other => panic!("expected a list context message, got {other:?}"),
    }
    h.press_key(Key::ContextMenu, Modifiers::NONE);
    assert_eq!(h.app().log.len(), 3);
}

#[test]
fn column_headers_sort_and_resize() {
    let mut h = harness();
    let list = h.app().list;
    let r = h.widget_rect(list).unwrap();
    h.click(Point::new(r.x + 2 + 120, r.y + 10));
    assert_eq!(h.app().log, [Msg::Sort(1)]);
    assert_eq!(h.ui()[list].item(0).caption(), "a very long file name.txt");
    // Drag the Name divider 40 px right.
    h.drag(
        Point::new(r.x + 2 + 99, r.y + 10),
        Point::new(r.x + 2 + 139, r.y + 10),
    );
    assert_eq!(h.ui()[list].columns()[0].width(), 140);
    assert_eq!(h.app().log.len(), 1, "resizing doesn't click");
    h.assert_snapshot("list_view_resized");
}

#[test]
fn selecting_a_list_view_row_scrolls_it_into_view_immediately() {
    let mut h = harness();
    let big = h.app().big;
    let log_before = h.app().log.len();
    h.ui()[big].set_virtual_rows(1000, |row| ListItem::new(format!("Row {row}")));
    h.ui()[big].set_selected(Some(900));
    let top = h.ui()[big].top_row();
    assert!(top > 0, "select scrolled without a key or paint: top {top}");
    assert!(top <= 900);
    h.ui()[big].set_selected(Some(0));
    assert_eq!(h.ui()[big].top_row(), 0);
    assert!(h.ui()[big].ensure_visible(900));
    assert_eq!(
        h.ui()[big].selected(),
        Some(0),
        "ensure_visible does not change the selection"
    );
    assert!(h.ui()[big].top_row() > 0);
    h.ui()[big].set_virtual_rows(8, |row| ListItem::new(format!("Row {row}")));
    h.ui()[big].set_selected(Some(7));
    assert!(h.ui()[big].top_row() > 0, "the range fits after filtering");
    assert_eq!(h.app().log.len(), log_before, "the setters are silent");
}

#[test]
fn a_hundred_thousand_rows() {
    let mut h = harness();
    let big = h.app().big;
    h.focus_widget(big);
    let start = std::time::Instant::now();
    h.press_key(Key::End, Modifiers::NONE);
    h.press_key(Key::Up, Modifiers::NONE);
    assert!(start.elapsed().as_millis() < 2000);
    assert_eq!(h.ui()[big].selected(), Some(99_998));
    h.assert_snapshot("list_view_virtual");
}

/// A grouped details list: Classic and XP/Vista group styles are exercised by the themes
/// sheet; this app gives the Classic pair its own snapshot.
struct Grouped;

impl Application for Grouped {
    type Message = ();

    fn init(ui: &mut Ui<()>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Grouped").position(4, 4).size(320, 200);
        form.add(
            ListView::<()>::new()
                .column(Column::new("Name").with_width(120))
                .column(Column::new("Type").with_width(90))
                .column(
                    Column::new("Size")
                        .with_width(60)
                        .with_alignment(Alignment::Right),
                )
                .items([
                    ListItem::new("Shared Documents").subitem("File Folder"),
                    ListItem::new("John's Documents").subitem("File Folder"),
                    ListItem::new("Local Disk (C:)")
                        .subitem("Local Disk")
                        .subitem("15.9 GB"),
                    ListItem::new("Floppy (A:)")
                        .subitem("3½ Floppy")
                        .subitem("589 MB"),
                    ListItem::new("CD Drive (D:)")
                        .subitem("CD Drive")
                        .subitem("0 bytes"),
                ])
                .groups([
                    ListGroup::new("Files Stored on This Computer").items(2),
                    ListGroup::new("Hard Disk Drives").items(1),
                    ListGroup::new("Devices with Removable Storage").items(2),
                ])
                .bounds(8, 8, 300, 168),
        );
        Grouped
    }

    fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
}

#[test]
fn grouped_list_uses_the_theme_group_style() {
    let mut h = Harness::<Grouped>::new(330, 220).expect("a GPU adapter");
    h.assert_snapshot("grouped_list_standard");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("grouped_list_classic");
}

fn solid(size: u32, rgba: [u8; 4]) -> Image {
    Image::from_rgba(size, size, rgba.repeat((size * size) as usize)).expect("a solid RGBA image")
}

#[derive(Debug, Clone, PartialEq)]
enum HoverMsg {
    TreeHover(Option<NodeId>),
    ListHover(Option<usize>),
}

struct HoverViews {
    tree: Handle<TreeView<HoverMsg>>,
    list: Handle<ListView<HoverMsg>>,
    lazy_tree: Handle<TreeView<HoverMsg>>,
    node_a: NodeId,
    node_b: NodeId,
    lazy_node: NodeId,
    lazy_calls: Rc<Cell<usize>>,
    log: Vec<HoverMsg>,
}

impl Application for HoverViews {
    type Message = HoverMsg;

    fn init(ui: &mut Ui<HoverMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui
            .form()
            .caption("Hover views")
            .position(0, 0)
            .size(600, 260);
        let tree = form.add(
            TreeView::new()
                .on_hover(HoverMsg::TreeHover)
                .bounds(10, 10, 180, 180),
        );
        let node_a = form.ui()[tree].add_root(TreeNode::new("Alpha").hint("Alpha hint"));
        let node_b = form.ui()[tree].add_root(
            TreeNode::new("Beta").tooltip(
                Tooltip::new("Beta rich")
                    .line("With picture")
                    .with_image(solid(16, [220, 40, 40, 255])),
            ),
        );
        let list = form.add(
            ListView::new()
                .column(Column::new("Name").with_width(150))
                .column(Column::new("Size").with_width(60))
                .with_images({
                    let mut images = ImageList::new(16, 16);
                    images.push(solid(16, [210, 30, 30, 255]));
                    images
                })
                .items([
                    ListItem::new("One")
                        .image(0)
                        .subitem("1 KB")
                        .hint("Row one hint"),
                    ListItem::new("Two").image(0).subitem("2 KB").tooltip(
                        Tooltip::new("Row two rich")
                            .line("Second line")
                            .with_image(solid(16, [40, 90, 210, 255])),
                    ),
                ])
                .on_hover(HoverMsg::ListHover)
                .bounds(200, 10, 180, 180),
        );
        let lazy_calls = Rc::new(Cell::new(0));
        let calls = lazy_calls.clone();
        let lazy_tree = form.add(
            TreeView::new()
                .on_hover(HoverMsg::TreeHover)
                .tooltip_for(move |_node| {
                    calls.set(calls.get() + 1);
                    Some(Tooltip::new("Lazy tip"))
                })
                .bounds(390, 10, 180, 180),
        );
        let lazy_node = form.ui()[lazy_tree].add_root(TreeNode::new("Lazy").hint("Static ignores"));
        HoverViews {
            tree,
            list,
            lazy_tree,
            node_a,
            node_b,
            lazy_node,
            lazy_calls,
            log: Vec::new(),
        }
    }

    fn update(&mut self, message: HoverMsg, _ui: &mut Ui<HoverMsg>) {
        self.log.push(message);
    }
}

fn tree_node_point(
    h: &mut Harness<HoverViews>,
    tree: Handle<TreeView<HoverMsg>>,
    node: NodeId,
) -> Point {
    let rect = h.widget_rect(tree).expect("the tree is shown");
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    for y in 0..rect.height {
        let local = Point::new(rect.width / 2, y);
        if h.ui()[tree].hit_test(local, font.as_ref(), &metrics) == Some(node) {
            return Point::new(rect.x + rect.width / 2, rect.y + y);
        }
    }
    panic!("the node is not hit-testable");
}

fn list_row_point(
    h: &mut Harness<HoverViews>,
    list: Handle<ListView<HoverMsg>>,
    row: usize,
) -> Point {
    let rect = h.widget_rect(list).expect("the list is shown");
    let font = h.ui().font().cloned();
    let metrics = h.ui().theme_metrics();
    for y in 0..rect.height {
        let local = Point::new(rect.width / 2, y);
        if h.ui()[list].hit_test(local, font.as_ref(), &metrics) == Some(row) {
            return Point::new(rect.x + rect.width / 2, rect.y + y);
        }
    }
    panic!("the row is not hit-testable");
}

#[test]
fn tree_and_list_hover_messages_and_tooltips() {
    let mut h = Harness::<HoverViews>::new(600, 260).expect("a GPU adapter");
    let (tree, node_a, node_b) = (h.app().tree, h.app().node_a, h.app().node_b);

    let at = tree_node_point(&mut h, tree, node_a);
    h.pointer_move(at);
    assert_eq!(h.app().log, [HoverMsg::TreeHover(Some(node_a))]);
    assert_eq!(h.ui().hovered(), Some(tree.id()));
    assert_eq!(h.ui()[tree].hovered_node(), Some(node_a));
    assert_eq!(h.ui().tooltip_text(), Some("Alpha hint"));

    let at = tree_node_point(&mut h, tree, node_b);
    h.pointer_move(at);
    assert_eq!(
        h.app().log,
        [
            HoverMsg::TreeHover(Some(node_a)),
            HoverMsg::TreeHover(Some(node_b))
        ]
    );
    assert_eq!(h.ui().tooltip_text(), Some("Beta rich\nWith picture"));

    // Moving off the tree clears its hover and its tooltip.
    h.pointer_move(Point::new(190, 240));
    assert_eq!(h.app().log.last(), Some(&HoverMsg::TreeHover(None)));
    assert_eq!(h.ui().hovered(), None);
    assert_eq!(h.ui()[tree].hovered_node(), None);
    assert_eq!(h.ui().tooltip_text(), None);

    let (list, log_len) = (h.app().list, h.app().log.len());
    let at = list_row_point(&mut h, list, 0);
    h.pointer_move(at);
    assert_eq!(h.app().log[log_len..], [HoverMsg::ListHover(Some(0))]);
    assert_eq!(h.ui().hovered(), Some(list.id()));
    assert_eq!(h.ui()[list].hovered_row(), Some(0));
    assert_eq!(h.ui().tooltip_text(), Some("Row one hint"));

    let at = list_row_point(&mut h, list, 1);
    h.pointer_move(at);
    assert_eq!(
        h.app().log[log_len..],
        [HoverMsg::ListHover(Some(0)), HoverMsg::ListHover(Some(1))]
    );
    assert_eq!(h.ui().tooltip_text(), Some("Row two rich\nSecond line"));

    // The header is not a row: hovering it reports None.
    let rect = h.widget_rect(list).unwrap();
    h.pointer_move(Point::new(rect.x + 60, rect.y + 10));
    assert_eq!(h.app().log.last(), Some(&HoverMsg::ListHover(None)));
    assert_eq!(h.ui()[list].hovered_row(), None);
    assert_eq!(h.ui().tooltip_text(), None);
}

#[test]
fn tree_and_list_tooltip_callbacks_run_on_hover() {
    let mut h = Harness::<HoverViews>::new(600, 260).expect("a GPU adapter");
    let (lazy_tree, lazy_node) = (h.app().lazy_tree, h.app().lazy_node);
    assert_eq!(h.app().lazy_calls.get(), 0, "not evaluated before hover");

    let at = tree_node_point(&mut h, lazy_tree, lazy_node);
    h.pointer_move(at);
    assert!(h.app().lazy_calls.get() > 0);
    assert_eq!(h.ui().tooltip_text(), Some("Lazy tip"));
    assert_eq!(h.ui()[lazy_tree].hovered_node(), Some(lazy_node));
}

#[test]
fn list_view_set_images_replaces_the_pictures_silently() {
    let mut h = Harness::<HoverViews>::new(600, 260).expect("a GPU adapter");
    let list = h.app().list;
    let rect = h.widget_rect(list).unwrap();
    let count_color = |image: &bevel::testing::Screenshot, rgb: [u8; 3]| {
        let mut count = 0;
        for y in rect.y.max(0) as u32..(rect.bottom().min(image.height as i32)).max(0) as u32 {
            for x in rect.x.max(0) as u32..(rect.right().min(image.width as i32)).max(0) as u32 {
                let p = image.pixel(x, y);
                if p[..3] == rgb && p[3] == 255 {
                    count += 1;
                }
            }
        }
        count
    };
    let image = h.render();
    assert!(
        count_color(&image, [210, 30, 30]) > 100,
        "the red icons draw"
    );
    assert_eq!(count_color(&image, [30, 210, 60]), 0);

    let snapshot = h.app().log.clone();
    let mut images = ImageList::new(16, 16);
    images.push(solid(16, [30, 210, 60, 255]));
    h.ui()[list].set_images(images);
    let image = h.render();
    assert_eq!(count_color(&image, [210, 30, 30]), 0, "red icons replaced");
    assert!(count_color(&image, [30, 210, 60]) > 100, "green icons draw");
    assert_eq!(h.app().log, snapshot, "set_images is silent");
    assert_eq!(h.ui()[list].images().unwrap().len(), 1);
}

// --- Single-click hooks (preview tabs) separate from activate (double-click / Enter) ---

#[derive(Debug, Clone, PartialEq)]
enum ClickMsg {
    ListClick(usize),
    ListActivate(usize),
    TreeClick(NodeId),
    TreeActivate(NodeId),
}

struct ClickApp {
    log: Vec<ClickMsg>,
    list: Handle<ListView<ClickMsg>>,
    tree: Handle<TreeView<ClickMsg>>,
}

impl Application for ClickApp {
    type Message = ClickMsg;

    fn init(ui: &mut Ui<ClickMsg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
        let mut form = ui.form().caption("Clicks").position(4, 4).size(340, 200);
        let list = form.add(
            ListView::new()
                .column(Column::new("Name").with_width(120))
                .items([
                    ListItem::new("One"),
                    ListItem::new("Two"),
                    ListItem::new("Three"),
                ])
                .on_click(ClickMsg::ListClick)
                .on_activate(ClickMsg::ListActivate)
                .bounds(10, 10, 140, 120),
        );
        let tree = form.add(
            TreeView::new()
                .root(TreeNode::new("Root").key("/"))
                .on_click(ClickMsg::TreeClick)
                .on_activate(ClickMsg::TreeActivate)
                .bounds(170, 10, 140, 120),
        );
        Self {
            log: Vec::new(),
            list,
            tree,
        }
    }

    fn update(&mut self, message: ClickMsg, _ui: &mut Ui<ClickMsg>) {
        self.log.push(message);
    }
}

#[test]
fn single_click_and_activate_are_distinct_callbacks() {
    let mut h = Harness::<ClickApp>::new(360, 220).expect("a GPU adapter");
    let list = h.app().list;
    let tree = h.app().tree;
    let lr = h.widget_rect(list).expect("list laid out");
    let row = |index: i32| Point::new(lr.x + 40, lr.y + 2 + 17 + 17 * index + 8);
    h.click(row(1));
    assert_eq!(
        h.app().log,
        [ClickMsg::ListClick(1)],
        "a single click only reports the clicked row"
    );
    h.double_click(row(0));
    assert_eq!(
        h.app().log[1..],
        [ClickMsg::ListClick(0), ClickMsg::ListActivate(0)],
        "the first press of a double-click clicks, the second activates"
    );

    let root = h.ui()[tree].roots()[0];
    let tr = h.widget_rect(tree).expect("tree laid out");
    let tree_row = Point::new(tr.x + 30, tr.y + 2 + 8);
    h.click(tree_row);
    assert_eq!(
        h.app().log.last(),
        Some(&ClickMsg::TreeClick(root)),
        "a single tree click reports the node"
    );
    let before = h.app().log.len();
    h.double_click(tree_row);
    assert_eq!(
        h.app().log[before..],
        [ClickMsg::TreeClick(root), ClickMsg::TreeActivate(root)]
    );
}
