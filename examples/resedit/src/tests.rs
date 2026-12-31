//! The Resource Editor driven through the harness: opening resources from the tree, editing
//! a dialog's properties, Format alignment, Ctrl+D tab order, the modal Test Dialog, string
//! and accelerator edits with key capture, the resource-script dump, and a snapshot per theme.

use bevel::testing::Harness;
use bevel::{DesignEvent, Key, Modifiers, Point, PropertyId, Value};

use super::{DesignId, FormatCmd, Msg, ResourceEditor, ThemeChoice, model};

fn harness() -> Harness<ResourceEditor> {
    Harness::new(920, 640).expect("a GPU adapter")
}

fn control(id: u32) -> DesignId {
    id.into()
}

fn select(h: &mut Harness<ResourceEditor>, index: usize, ids: &[u32]) {
    h.send(Msg::Design(
        index,
        DesignEvent::Select(ids.iter().map(|id| control(*id)).collect()),
    ));
}

fn dialog_control(h: &Harness<ResourceEditor>, index: usize, control: usize) -> &model::Control {
    match &h.app().resources[index].value {
        model::Value::Dialog(dialog) => &dialog.controls[control],
        _ => panic!("dialog resource"),
    }
}

#[test]
fn tree_opens_documents() {
    let mut h = harness();
    let tree = h.app().tree;
    let root = h.ui()[tree].roots()[0];
    assert_eq!(h.ui()[tree].caption(root), Some("Project1.rc"));
    let folders = h.ui()[tree].children(root).expect("folders").to_vec();
    assert_eq!(folders.len(), 6);
    let captions: Vec<String> = folders
        .iter()
        .filter_map(|node| h.ui()[tree].caption(*node).map(str::to_owned))
        .collect();
    assert_eq!(
        captions,
        [
            "Accelerator".to_owned(),
            "Dialog".to_owned(),
            "Icon".to_owned(),
            "Menu".to_owned(),
            "String Table".to_owned(),
            "Version".to_owned()
        ]
    );
    let dialog_folder = h.ui()[tree].find("folder:Dialog").expect("dialog folder");
    let items = h.ui()[tree]
        .children(dialog_folder)
        .expect("dialogs")
        .to_vec();
    assert_eq!(h.ui()[tree].caption(items[0]), Some("IDD_ABOUTBOX"));
    assert_eq!(h.ui()[tree].caption(items[1]), Some("IDD_SETTINGS"));

    // The About dialog starts open; Settings opens on a tree activation.
    assert_eq!(h.app().active, Some(1));
    assert_eq!(h.app().docs.len(), 7);
    let settings = h.ui()[tree].find("res:2").expect("the Settings item");
    h.send(Msg::Activate(settings));
    assert_eq!(h.app().active, Some(2));
    let host = h.app().host;
    assert_eq!(h.ui()[host].active_document_id(), Some("doc2"));
    assert!(h.app().docs[2].dialog.is_some());

    // A real double click on the String Table row opens its editor too.
    let tree = h.app().tree;
    let node = h.ui()[tree].find("res:5").expect("the String Table item");
    let row = h.ui()[tree]
        .visible_nodes()
        .iter()
        .position(|candidate| *candidate == node)
        .expect("a visible row");
    let rect = h.widget_rect(tree).expect("the tree is shown");
    h.focus_widget(tree);
    h.double_click(Point::new(rect.x + 60, rect.y + row as i32 * 16 + 8));
    assert_eq!(h.app().active, Some(5));
    assert_eq!(h.ui()[host].active_document_id(), Some("doc5"));
}

#[test]
fn dialog_properties_align_tab_order_and_test_dialog() {
    let mut h = harness();
    h.send(Msg::Open(1));
    let props = h.app().props;
    let names: Vec<&str> = h.ui()[props].rows().iter().map(|row| row.name()).collect();
    assert_eq!(
        &names[5..],
        &[
            "System menu",
            "Minimize box",
            "Maximize box",
            "Context help"
        ]
    );
    assert_eq!(h.ui()[props].rows()[5].display_text(), "True");
    assert_eq!(h.ui()[props].rows()[6].display_text(), "False");
    h.send(Msg::DialogProperty(PropertyId::new(11), Value::Bool(false)));
    match &h.app().resources[1].value {
        model::Value::Dialog(dialog) => assert!(!dialog.system_menu),
        _ => panic!("dialog resource"),
    }
    h.send(Msg::DialogProperty(PropertyId::new(11), Value::Bool(true)));
    h.send(Msg::DialogProperty(PropertyId::new(14), Value::Bool(true)));
    match &h.app().resources[1].value {
        model::Value::Dialog(dialog) => {
            assert!(dialog.system_menu);
            assert!(dialog.context_help);
        }
        _ => panic!("dialog resource"),
    }
    select(&mut h, 1, &[5]);
    assert_eq!(
        h.ui()[props].rows()[0].display_text(),
        "IDOK",
        "the Properties grid follows the selected control"
    );
    assert_eq!(h.ui()[props].rows()[1].display_text(), "OK");

    // The live Properties grid edits the model and the designed control.
    h.send(Msg::DialogProperty(
        PropertyId::new(2),
        Value::Text("Close".into()),
    ));
    assert_eq!(dialog_control(&h, 1, 4).caption, "Close");

    // Align Left uses the primary (last selected) control's left edge.
    select(&mut h, 1, &[1, 2]);
    h.send(Msg::Format(FormatCmd::AlignLeft));
    let left = dialog_control(&h, 1, 1).rect.x;
    assert_eq!(dialog_control(&h, 1, 0).rect.x, left);
    h.send(Msg::Format(FormatCmd::SameWidth));
    let width = dialog_control(&h, 1, 1).rect.width;
    assert_eq!(dialog_control(&h, 1, 0).rect.width, width);

    // Center in Dialog centres on the dialog's own width and height.
    select(&mut h, 1, &[2]);
    h.send(Msg::Format(FormatCmd::CenterInDialog));
    let control = dialog_control(&h, 1, 1);
    assert_eq!(control.rect.x, (220 - control.rect.width) / 2);
    assert_eq!(control.rect.y, (120 - control.rect.height) / 2);

    // Ctrl+D shows numbered badges; clicking a control assigns the next order.
    h.send(Msg::TabOrder);
    assert!(h.app().tab_mode);
    let surface = h.app().docs[1].dialog.expect("surface").surface;
    let items = h.ui()[surface].items().len();
    assert!(
        items > 5,
        "the badge items are part of the surface: {items} items"
    );
    select(&mut h, 1, &[1]);
    assert_eq!(dialog_control(&h, 1, 0).order, 1);
    select(&mut h, 1, &[2]);
    assert_eq!(dialog_control(&h, 1, 1).order, 2);
    h.send(Msg::TabOrder);
    assert!(!h.app().tab_mode);

    // Test Dialog opens the designed dialog as a real modal bevel window.
    h.send(Msg::TestDialog);
    let form = h.app().test_form.expect("the test dialog opened");
    assert!(h.ui().form_rect(form).is_some());
    h.send(Msg::TestResult);
    assert!(h.app().test_form.is_none());
}

#[test]
fn string_and_accelerator_edits_and_key_capture() {
    let mut h = harness();
    h.send(Msg::Open(5));
    let grid = h.app().docs[5].grid.expect("string grid");
    assert_eq!(h.ui()[grid].rows(), 3);
    assert_eq!(h.ui()[grid].cell(0, 0), "IDS_APP_TITLE");
    assert_eq!(h.ui()[grid].cell(0, 1), "103");
    assert!(
        model::symbols(&h.app().resources)
            .iter()
            .any(|(name, value)| name == "IDS_APP_TITLE" && *value == 103),
        "Resource Symbols includes the string symbols"
    );
    h.send(Msg::StringEdit(5, 0, 2, "Hello strings".into()));
    match &h.app().resources[5].value {
        model::Value::Strings(rows) => assert_eq!(rows[0].caption, "Hello strings"),
        _ => panic!("string table"),
    }
    h.send(Msg::NewString(5));
    assert_eq!(h.ui()[grid].rows(), 4);
    let new_row = (0..4)
        .find(|row| h.ui()[grid].cell(*row, 0) == "IDS_STRING106")
        .expect("the new symbol");
    assert_eq!(h.ui()[grid].cell(new_row, 1), "106");
    h.send(Msg::DeleteString(5));
    assert_eq!(h.ui()[grid].rows(), 3);

    h.send(Msg::Open(0));
    let grid = h.app().docs[0].grid.expect("accelerator grid");
    h.send(Msg::AccelEdit(0, 1, 1, "Alt".into()));
    match &h.app().resources[0].value {
        model::Value::Accelerators(rows) => assert_eq!(rows[1].modifiers, "Alt"),
        _ => panic!("accelerator table"),
    }
    h.ui()[grid].set_selected(Some((0, 1)));
    h.send(Msg::NextKey(0));
    assert_eq!(h.app().capturing, Some(0));
    h.press_key(Key::Char('p'), Modifiers::CTRL);
    match &h.app().resources[0].value {
        model::Value::Accelerators(rows) => {
            assert_eq!(rows[0].modifiers, "Ctrl");
            assert_eq!(rows[0].key, "P");
        }
        _ => panic!("accelerator table"),
    }
    assert!(h.app().capturing.is_none());
    let _ = grid;
}

#[test]
fn rc_dump_matches_the_model() {
    let h = harness();
    let text = model::rc_text(&h.app().resources);
    for line in [
        "#include \"resource.h\"",
        "IDD_ABOUTBOX DIALOGEX 0, 0, 220, 120",
        "CAPTION \"About Project1\"",
        "PUSHBUTTON \"OK\", IDOK, 84, 92, 50, 16",
        "IDR_MAINFRAME MENU",
        "MENUITEM \"&New...\", 40001",
        "STRINGTABLE",
        "IDS_APP_TITLE \"Bevel Resource Editor\"",
        "IDR_MAINFRAME ACCELERATORS",
        "\"S\", 40003, CTRL, VIRTKEY",
        "IDI_APP",
        "ICON \"app.ico\"",
        "VS_VERSION_INFO VERSIONINFO",
        "FILEVERSION 1,0,0,1",
        "VALUE \"ProductName\", \"Bevel Resource Editor\"",
    ] {
        assert!(text.contains(line), "missing `{line}` in:\n{text}");
    }
}

#[test]
fn dialog_editor_snapshots_per_theme() {
    let mut h = harness();
    h.send(Msg::Open(1));
    select(&mut h, 1, &[5]);
    h.assert_snapshot("resedit");
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("resedit_xp");
    h.send(Msg::Theme(ThemeChoice::Vista));
    h.assert_snapshot("resedit_vista");
}

#[test]
fn string_table_snapshot() {
    let mut h = harness();
    h.send(Msg::Open(5));
    let grid = h.app().docs[5].grid.expect("string grid");
    h.ui()[grid].set_selected(Some((1, 2)));
    h.send(Msg::Theme(ThemeChoice::Xp));
    h.assert_snapshot("resedit_strings");
}
