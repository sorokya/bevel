//! Lock keys, files dropped from the OS and in-app drag and drop: through the headless
//! harness, so the same hit testing and dispatch as a real window runs.

#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;

use bevel::{
    Application, Canvas, DragData, DropEffect, DroppedFile, Font, Handle, Key, ListItem,
    ListViewDrag, LockKeyState, LockKeys, Memo, Modifiers, NodeId, Point, TreeView, Ui,
    testing::{Harness, command_modifiers},
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Locks(LockKeys),
    Files(usize, Vec<DroppedFile>),
    Dropped { rows: Vec<usize>, node: NodeId },
}

struct App {
    tree: Handle<TreeView<Msg>>,
    plain: Handle<TreeView<Msg>>,
    list: Handle<bevel::ListView<Msg>>,
    memo: Handle<Memo<Msg>>,
    root: NodeId,
    locks: Vec<LockKeys>,
    files: Vec<(usize, Vec<DroppedFile>)>,
    drops: Vec<(Vec<usize>, NodeId)>,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let mut form = ui
            .form()
            .caption("DnD")
            .position(0, 0)
            .size(600, 400)
            .on_lock_keys(Msg::Locks);

        let mut tree = TreeView::new().bounds(8, 8, 180, 250);
        let root = tree.add_root(bevel::TreeNode::new("Root"));
        let folder = tree
            .add_child(root, bevel::TreeNode::new("Folder"))
            .unwrap();
        let _ = folder;
        tree.expand(root);
        let tree = form.add(tree.on_drop(|data, node, _position| {
            let rows = data.downcast_ref::<ListViewDrag>()?.rows.clone();
            Some(Msg::Dropped { rows, node })
        }));

        let mut plain_tree = TreeView::new().bounds(200, 8, 120, 120);
        let plain_root = plain_tree.add_root(bevel::TreeNode::new("Plain"));
        plain_tree.expand(plain_root);
        let plain = form.add(plain_tree);

        let list = form.add(
            bevel::ListView::new()
                .bounds(330, 8, 260, 250)
                .items([
                    ListItem::new("alpha"),
                    ListItem::new("beta"),
                    ListItem::new("gamma"),
                ])
                .draggable(true),
        );

        let memo = form.add(
            Memo::new("abcdef")
                .bounds(8, 270, 580, 120)
                .drag_and_drop(true),
        );

        let canvas_one = form.add(
            Canvas::new()
                .bounds(200, 150, 100, 100)
                .on_files_dropped(|files| Some(Msg::Files(1, files.to_vec()))),
        );
        let canvas_two = form.add(
            Canvas::new()
                .bounds(340, 150, 100, 100)
                .on_files_dropped(|files| Some(Msg::Files(2, files.to_vec()))),
        );
        let _ = (canvas_one, canvas_two);

        App {
            tree,
            plain,
            list,
            memo,
            root,
            locks: Vec::new(),
            files: Vec::new(),
            drops: Vec::new(),
        }
    }

    fn update(&mut self, message: Msg, _ui: &mut Ui<Msg>) {
        match message {
            Msg::Locks(locks) => self.locks.push(locks),
            Msg::Files(widget, files) => self.files.push((widget, files)),
            Msg::Dropped { rows, node } => self.drops.push((rows, node)),
        }
    }
}

fn harness() -> Harness<App> {
    let mut h = Harness::<App>::new(620, 420).expect("a GPU adapter (or a software one)");
    h.render();
    h
}

#[test]
fn lock_keys_track_presses_and_say_they_are_inferred() {
    let mut h = harness();
    let start = h.lock_keys();
    assert_eq!(start.caps_state, LockKeyState::Unknown);
    assert!(!start.caps);

    h.press_key(Key::CapsLock, Modifiers::NONE);
    let locks = h.lock_keys();
    assert!(locks.caps);
    assert_eq!(locks.caps_state, LockKeyState::Inferred);
    assert_eq!(h.app().locks.last(), Some(&locks));

    h.press_key(Key::NumLock, Modifiers::NONE);
    assert!(h.lock_keys().num);
    h.press_key(Key::NumLock, Modifiers::NONE);
    assert!(!h.lock_keys().num);
    assert_eq!(h.lock_keys().num_state, LockKeyState::Inferred);

    h.press_key(Key::ScrollLock, Modifiers::NONE);
    assert!(h.lock_keys().scroll);
}

#[test]
fn file_drops_go_to_the_widget_under_the_pointer() {
    let mut h = harness();
    // The two canvases have no captions; index the widgets in creation order.
    let canvases: Vec<Handle<Canvas<Msg>>> = h.widgets();
    assert_eq!(canvases.len(), 2);
    let first = h.widget_rect(canvases[0]).unwrap();
    let second = h.widget_rect(canvases[1]).unwrap();
    let at_first = Point::new(first.x + first.width / 2, first.y + first.height / 2);
    let at_second = Point::new(second.x + second.width / 2, second.y + second.height / 2);

    assert!(h.file_dropped(at_first, PathBuf::from("/tmp/one.txt")));
    assert!(h.file_dropped(at_second, PathBuf::from("/tmp/two.txt")));
    assert_eq!(h.app().files.len(), 2);
    assert_eq!(h.app().files[0].0, 1);
    assert_eq!(h.app().files[0].1[0].name, "one.txt");
    assert_eq!(
        h.app().files[0].1[0].path.as_deref(),
        Some(std::path::Path::new("/tmp/one.txt"))
    );
    assert_eq!(h.app().files[1].0, 2);
    assert_eq!(h.app().files[1].1[0].name, "two.txt");
}

/// Starts a drag from the list's first row once the pointer has left it by `dx` pixels.
fn start_list_drag(h: &mut Harness<App>, dx: i32) -> Point {
    let list = h.app().list;
    let rect = h.widget_rect(list).unwrap();
    let from = Point::new(rect.x + 20, rect.y + 40);
    h.pointer_move(from);
    h.pointer_down();
    h.ui()[list].set_selected_row(0, true);
    let to = Point::new(from.x + dx, from.y);
    h.pointer_move(to);
    to
}

#[test]
fn drag_starts_only_past_the_win32_threshold() {
    let mut h = harness();
    let to = start_list_drag(&mut h, 4);
    assert!(!h.drag_active(), "4 px is still a click");
    h.pointer_move(Point::new(to.x + 1, to.y));
    assert!(h.drag_active(), "5 px starts the drag");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.drag_active(), "Esc cancels");
}

#[test]
fn a_list_row_drops_its_payload_on_a_tree_node() {
    let mut h = harness();
    let _ = start_list_drag(&mut h, 10);
    let tree = h.app().tree;
    let rect = h.widget_rect(tree).unwrap();
    let over = Point::new(rect.x + 30, rect.y + 10);
    h.pointer_move(over);
    assert_eq!(h.drag_effect(), DropEffect::Move);
    h.pointer_up();
    assert!(!h.drag_active());
    assert_eq!(h.app().drops.len(), 1);
    assert_eq!(h.app().drops[0].0, vec![0]);
    assert_eq!(h.app().drops[0].1, h.app().root);
}

#[test]
fn a_target_that_refuses_shows_no_drop_and_gets_nothing() {
    let mut h = harness();
    let _ = start_list_drag(&mut h, 10);
    let plain = h.app().plain;
    let rect = h.widget_rect(plain).unwrap();
    h.pointer_move(Point::new(rect.x + 30, rect.y + 10));
    assert_eq!(h.drag_effect(), DropEffect::None);
    h.pointer_up();
    assert!(h.app().drops.is_empty());
}

#[test]
fn esc_cancels_a_drag_without_dropping() {
    let mut h = harness();
    let _ = start_list_drag(&mut h, 10);
    let tree = h.app().tree;
    let rect = h.widget_rect(tree).unwrap();
    h.pointer_move(Point::new(rect.x + 30, rect.y + 10));
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(!h.drag_active());
    h.pointer_up();
    assert!(h.app().drops.is_empty());
}

/// Drags the memo's `0..3` selection to the end of its text, holding `modifier` if given.
fn drag_memo_selection(h: &mut Harness<App>, modifier: Option<Modifiers>, expected: DropEffect) {
    let memo = h.app().memo;
    let rect = h.widget_rect(memo).unwrap();
    let from = Point::new(rect.x + 2, rect.y + 6);
    h.ui()[memo].set_selection(0, 3);
    h.pointer_move(from);
    h.pointer_down();
    // Leave the start point so the drag starts.
    h.pointer_move(Point::new(from.x + 20, from.y + 6));
    if let Some(modifier) = modifier {
        h.hold(modifier);
    }
    let to = Point::new(rect.x + rect.width - 20, from.y + 6);
    h.pointer_move(to);
    assert_eq!(h.drag_effect(), expected);
    h.pointer_up();
    h.hold(Modifiers::NONE);
}

#[test]
fn memo_text_drag_moves_the_selection() {
    let mut h = harness();
    drag_memo_selection(&mut h, None, DropEffect::Move);
    let memo = h.app().memo;
    assert_eq!(h.ui()[memo].text(), "defabc");
}

#[test]
fn ctrl_makes_the_memo_drag_a_copy() {
    let mut h = harness();
    drag_memo_selection(&mut h, Some(command_modifiers()), DropEffect::Copy);
    let memo = h.app().memo;
    assert_eq!(h.ui()[memo].text(), "abcdefabc");
}

#[test]
fn option_drag_copy_is_macos_only() {
    let mut h = harness();
    let expected = if bevel::is_macos() {
        DropEffect::Copy
    } else {
        DropEffect::Move
    };
    drag_memo_selection(&mut h, Some(Modifiers::ALT), expected);
    let memo = h.app().memo;
    assert_eq!(
        h.ui()[memo].text(),
        if bevel::is_macos() {
            "abcdefabc"
        } else {
            "defabc"
        }
    );
}

#[test]
fn the_payload_carries_app_data() {
    let data = DragData::text("alpha").custom(7usize);
    assert_eq!(data.text.as_deref(), Some("alpha"));
    assert_eq!(data.downcast_ref::<usize>(), Some(&7));
    assert!(data.downcast_ref::<u8>().is_none());
}

#[derive(Debug, Clone, PartialEq)]
enum FileMsg {
    List(Option<usize>, Vec<String>),
    Canvas(Point, Vec<String>),
}

struct FileDropApp {
    list: Handle<bevel::ListView<FileMsg>>,
    canvas: Handle<Canvas<FileMsg>>,
    list_drops: Vec<(Option<usize>, Vec<String>)>,
    canvas_drops: Vec<(Point, Vec<String>)>,
}

impl Application for FileDropApp {
    type Message = FileMsg;

    fn init(ui: &mut Ui<FileMsg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let mut form = ui
            .form()
            .caption("File Drops")
            .position(0, 0)
            .size(500, 300);
        let list = form.add(
            bevel::ListView::new()
                .bounds(8, 8, 200, 150)
                .column(bevel::Column::new("Name").with_width(180))
                .items([
                    ListItem::new("alpha"),
                    ListItem::new("beta"),
                    ListItem::new("gamma"),
                ])
                .on_files_dropped(|item, files| {
                    Some(FileMsg::List(
                        item,
                        files.iter().map(|f| f.name.clone()).collect(),
                    ))
                }),
        );
        let canvas = form.add(Canvas::new().bounds(220, 8, 120, 120).on_files_dropped_at(
            |point, files| {
                Some(FileMsg::Canvas(
                    point,
                    files.iter().map(|f| f.name.clone()).collect(),
                ))
            },
        ));
        Self {
            list,
            canvas,
            list_drops: Vec::new(),
            canvas_drops: Vec::new(),
        }
    }

    fn update(&mut self, message: FileMsg, _ui: &mut Ui<FileMsg>) {
        match message {
            FileMsg::List(item, files) => self.list_drops.push((item, files)),
            FileMsg::Canvas(point, files) => self.canvas_drops.push((point, files)),
        }
    }
}

fn file_harness() -> Harness<FileDropApp> {
    let mut h = Harness::<FileDropApp>::new(520, 320).expect("a GPU adapter (or a software one)");
    h.render();
    h
}

#[test]
fn list_view_file_drop_reports_the_item_or_empty_space() {
    let mut h = file_harness();
    let list = h.app().list;
    let rect = h.widget_rect(list).unwrap();
    let row_one = Point::new(rect.x + 30, rect.y + 40);
    let empty = Point::new(rect.x + 30, rect.y + 120);
    let header = Point::new(rect.x + 30, rect.y + 6);

    assert!(h.files_dropped(
        row_one,
        vec![
            DroppedFile::from_path(PathBuf::from("/tmp/a.png")),
            DroppedFile::from_path(PathBuf::from("/tmp/b.png")),
        ]
    ));
    assert!(h.file_dropped(empty, PathBuf::from("/tmp/c.png")));
    assert!(h.file_dropped(header, PathBuf::from("/tmp/d.png")));
    assert_eq!(
        h.app().list_drops,
        vec![
            (Some(1), vec!["a.png".to_owned(), "b.png".to_owned()]),
            (None, vec!["c.png".to_owned()]),
            (None, vec!["d.png".to_owned()]),
        ]
    );
}

#[test]
fn list_view_highlights_the_item_under_a_file_drag() {
    let mut h = file_harness();
    let list = h.app().list;
    let rect = h.widget_rect(list).unwrap();
    let row_one = Point::new(rect.x + 30, rect.y + 40);
    let before = h.render();
    assert!(h.files_hover(row_one, true));
    let hovering = h.render();
    assert_ne!(
        before.pixels, hovering.pixels,
        "the drop target is highlighted"
    );
    h.files_hover(row_one, false);
    let after = h.render();
    assert_eq!(before.pixels, after.pixels, "leaving clears the highlight");
}

#[test]
fn canvas_on_files_dropped_at_reports_the_drop_point() {
    let mut h = file_harness();
    let canvas = h.app().canvas;
    let rect = h.widget_rect(canvas).unwrap();
    let at = Point::new(rect.x + 23, rect.y + 41);
    assert!(h.file_dropped(at, PathBuf::from("/tmp/one.png")));
    assert_eq!(
        h.app().canvas_drops,
        vec![(Point::new(23, 41), vec!["one.png".to_owned()])]
    );
}
