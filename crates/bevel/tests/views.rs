//! List views, tree views and headers: their look in both schemes, children loaded on
//! demand, column clicks and resizing, selection from the mouse and the keyboard, and a
//! virtual list of a hundred thousand rows.

#![cfg(not(target_arch = "wasm32"))]

use bevel::{
    Alignment, Application, Column, Handle, Image, ImageList, Key, ListGroup, ListItem, ListView,
    Modifiers, NodeId, Point, Scheme, TreeNode, TreeView, Ui, testing::Harness,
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
                .images(images.clone())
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
                .images(images)
                .column(Column::new("Name").width(100))
                .column(Column::new("Size").width(60).alignment(Alignment::Right))
                .column(Column::new("Type").width(90))
                .on_change(Msg::File)
                .on_activate(Msg::Open)
                .on_column_click(Msg::Sort)
                .on_context_menu(Msg::Context)
                .bounds(156, 8, 220, 150),
        );
        let big = form.add(
            ListView::new()
                .column(Column::new("Row").width(120))
                .column(Column::new("Square").width(120))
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
    let selected = h.ui()[tree].selection().unwrap();
    assert_eq!(h.ui()[tree].caption(selected), Some("Program Files"));
    // Left goes to the parent, Left again collapses it.
    h.press_key(Key::Left, Modifiers::NONE);
    h.press_key(Key::Left, Modifiers::NONE);
    let selected = h.ui()[tree].selection().unwrap();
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
    assert_eq!(h.ui()[list].selection(), None);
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
    h.ui()[list].select(Some(1));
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
    assert_eq!(h.ui()[list].columns()[0].get_width(), 140);
    assert_eq!(h.app().log.len(), 1, "resizing doesn't click");
    h.assert_snapshot("list_view_resized");
}

#[test]
fn selecting_a_list_view_row_scrolls_it_into_view_immediately() {
    let mut h = harness();
    let big = h.app().big;
    let log_before = h.app().log.len();
    h.ui()[big].set_virtual_rows(1000, |row| ListItem::new(format!("Row {row}")));
    h.ui()[big].select(Some(900));
    let top = h.ui()[big].top_row();
    assert!(top > 0, "select scrolled without a key or paint: top {top}");
    assert!(top <= 900);
    h.ui()[big].select(Some(0));
    assert_eq!(h.ui()[big].top_row(), 0);
    assert!(h.ui()[big].ensure_visible(900));
    assert_eq!(
        h.ui()[big].selection(),
        Some(0),
        "ensure_visible does not change the selection"
    );
    assert!(h.ui()[big].top_row() > 0);
    h.ui()[big].set_virtual_rows(8, |row| ListItem::new(format!("Row {row}")));
    h.ui()[big].select(Some(7));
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
    assert_eq!(h.ui()[big].selection(), Some(99_998));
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
                .column(Column::new("Name").width(120))
                .column(Column::new("Type").width(90))
                .column(Column::new("Size").width(60).alignment(Alignment::Right))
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
