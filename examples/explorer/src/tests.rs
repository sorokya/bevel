//! Explorer driven through the test harness: the main window, navigating by tree, list,
//! toolbar and keyboard, deleting with a confirmation, and the two dialogs.

use bevel::{Key, Modifiers, Point, Scheme, testing::Harness};

use super::Explorer;

fn harness() -> Harness<Explorer> {
    Harness::new(660, 480).expect("a GPU adapter")
}

fn current_name(h: &Harness<Explorer>) -> String {
    h.app().fs.get(h.app().current).name.clone()
}

/// The list's row `row`, inside the name column.
fn row_point(h: &Harness<Explorer>, row: usize) -> Point {
    let list = h.widget_rect(h.app().list).unwrap();
    // 2 px border, a 17 px header, 17 px rows (16 px icons + 1).
    Point::new(list.x + 40, list.y + 2 + 17 + row as i32 * 17 + 8)
}

const ALT: Modifiers = Modifiers::ALT;

#[test]
fn opens_on_the_c_drive() {
    let mut h = harness();
    assert_eq!(current_name(&h), "Local Disk (C:)");
    h.assert_snapshot("explorer");
    h.ui().set_scheme(Scheme::windows_classic());
    h.assert_snapshot("explorer_classic");
}

#[test]
fn switching_themes_and_back_restores_classic() {
    use super::{Msg, ThemeChoice};
    let mut h = harness();
    let classic = h.render();
    h.send(Msg::Theme(ThemeChoice::Xp));
    let status = h.app().status;
    assert_eq!(
        h.ui()[status].text(0),
        Some("Theme: XP, scheme: Luna Blue"),
        "the status bar reports the switch"
    );
    h.assert_snapshot("explorer_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("explorer_vista");
    h.send(Msg::Theme(ThemeChoice::Classic));
    assert_eq!(
        classic,
        h.render(),
        "Classic renders exactly as it did before the switch"
    );
}

#[test]
fn double_click_opens_folders_and_back_returns() {
    let mut h = harness();
    // Folders first, by name: My Documents, Program Files, System.
    h.double_click(row_point(&h, 0));
    assert_eq!(current_name(&h), "My Documents");
    let path = h.app().fs.path(h.app().current);
    assert_eq!(path, "C:\\My Documents");
    h.press_key(Key::Backspace, Modifiers::NONE);
    assert_eq!(current_name(&h), "Local Disk (C:)");
    h.press_key(Key::Left, ALT);
    // Alt+Left isn't bound; the toolbar's Back is.
    let toolbar = h.widget_rect(h.app().toolbar).unwrap();
    h.click(Point::new(toolbar.x + 11, toolbar.y + 13));
    assert_eq!(
        current_name(&h),
        "My Documents",
        "back to where Up came from"
    );
    h.assert_snapshot("explorer_documents");
}

#[test]
fn the_tree_follows_and_leads() {
    let mut h = harness();
    let tree = h.app().tree;
    // Down from the C: node selects the next folder: My Documents.
    h.focus_widget(tree);
    h.press_key(Key::Down, Modifiers::NONE);
    assert_eq!(current_name(&h), "My Documents");
    h.press_key(Key::Right, Modifiers::NONE);
    h.press_key(Key::Right, Modifiers::NONE);
    assert_eq!(current_name(&h), "Recipes");
    assert_eq!(
        {
            let w = h.app().list;
            h.ui()[w].len()
        },
        3
    );
}

#[test]
fn the_big_folder_is_virtual() {
    let mut h = harness();
    // Up to My Computer, then Data (D:) (the drives sort by name: A:, D:, C:), then Logs.
    h.send(super::Msg::Up);
    h.send(super::Msg::Open(1));
    assert_eq!(current_name(&h), "Data (D:)");
    h.send(super::Msg::Open(0));
    assert_eq!(current_name(&h), "Logs");
    h.render();
    let list = h.app().list;
    assert_eq!(h.ui()[list].len(), 100_000);
    h.focus_widget(list);
    h.press_key(Key::End, Modifiers::NONE);
    assert_eq!(h.ui()[list].selected(), Some(99_999));
    h.assert_snapshot("explorer_logs_end");
}

#[test]
fn delete_asks_first() {
    let mut h = harness();
    let before = {
        let w = h.app().list;
        h.ui()[w].len()
    };
    // The last row is autoexec.bat (pagefile.sys is hidden).
    h.click(row_point(&h, before - 1));
    h.press_key(Key::Delete, Modifiers::NONE);
    h.assert_snapshot("explorer_confirm_delete");
    // No: nothing happens.
    h.press_key(Key::Char('n'), Modifiers::NONE);
    assert_eq!(
        {
            let w = h.app().list;
            h.ui()[w].len()
        },
        before
    );
    h.press_key(Key::Delete, Modifiers::NONE);
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        {
            let w = h.app().list;
            h.ui()[w].len()
        },
        before - 1
    );
}

#[test]
fn options_dialog_shows_hidden_files() {
    let mut h = harness();
    let before = {
        let w = h.app().list;
        h.ui()[w].len()
    };
    h.send(super::Msg::Options);
    h.render();
    h.assert_snapshot("explorer_options");
    // Space toggles the focused "Show all files" check box... after Tab from the tabs.
    let options = h.app().options.as_ref().unwrap();
    let (show_hidden, pages) = (options.show_hidden, options.pages);
    h.focus_widget(show_hidden);
    h.press_key(Key::Space, Modifiers::NONE);
    h.press_key(Key::Tab, Modifiers::CTRL);
    assert_eq!(h.ui()[pages].selected_index(), 1);
    h.assert_snapshot("explorer_options_types");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        {
            let w = h.app().list;
            h.ui()[w].len()
        },
        before + 1
    );
    assert!(h.app().options.is_none());
}

#[test]
fn properties_rename() {
    let mut h = harness();
    h.click(row_point(&h, 0));
    h.press_key(Key::Enter, ALT);
    h.assert_snapshot("explorer_properties");
    let name = h.app().properties.as_ref().unwrap().name;
    h.focus_widget(name);
    h.type_text("Papers");
    h.press_key(Key::Enter, Modifiers::NONE);
    // It sorts first now, before Program Files.
    let first = h.app().rows[0];
    assert_eq!(h.app().fs.get(first).name, "Papers");
    assert!(h.app().properties.is_none(), "Enter pressed OK");
}

#[test]
fn context_menu_and_new_folder() {
    let mut h = harness();
    let list = h.widget_rect(h.app().list).unwrap();
    let empty = Point::new(list.x + 100, list.bottom() - 30);
    h.right_click(empty);
    h.assert_snapshot("explorer_context_menu");
    // "New Folder" is the second to last item; W picks it by its accelerator.
    h.press_key(Key::Char('f'), Modifiers::NONE);
    let names: Vec<String> = h
        .app()
        .rows
        .iter()
        .map(|id| h.app().fs.get(*id).name.clone())
        .collect();
    assert!(names.contains(&"New Folder".to_string()), "{names:?}");
}

#[test]
fn dropping_a_list_row_on_a_tree_node_moves_it() {
    use super::{DropPosition, Fs, Kind, Msg};
    let mut h = harness();
    let list = h.app().list;
    let tree = h.app().tree;
    let row = (0..h.ui()[list].len())
        .find(|row| h.app().fs.get(h.app().rows[*row]).kind == Kind::File)
        .expect("C: has files");
    let id = h.app().rows[row];
    assert_ne!(h.app().fs.get(id).parent, Some(Fs::ROOT));
    let root = h.ui()[tree].roots()[0];
    h.send(Msg::TreeDrop(root, vec![row], DropPosition::On));
    assert_eq!(h.app().fs.get(id).parent, Some(Fs::ROOT));
}
