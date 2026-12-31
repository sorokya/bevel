//! Common dialogs: Find, Replace, Open and Save As, with the search and file models.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use bevel::testing::Harness;
use bevel::{
    Application, FileDialog, FileDialogAction, FileDialogOptions, FileDialogResult, FileFilter,
    FileView, FindAction, FindDialog, FindDialogOptions, FindDirection, FindRequest, FolderDialog,
    FolderDialogAction, FolderDialogOptions, FolderDialogResult, FormId, Key, MemoryFileSystem,
    Modifiers, Point, Ui, find_next, replace_all,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");
const VISTA_FONT: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] =
    include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");

fn setup_classic(ui: &mut Ui<Msg>) {
    ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
}

fn setup_xp(ui: &mut Ui<Msg>) {
    ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
    ui.set_theme_font(
        "bevel XP Sans",
        bevel::Font::from_bytes(XP_FONT).expect("the XP UI strike is valid"),
    );
    ui.set_theme_font(
        "bevel Caption Sans",
        bevel::Font::from_bytes(CAPTION_FONT).expect("the XP caption strike is valid"),
    );
    ui.set_theme(bevel::Theme::try_xp().expect("the embedded XP theme loads"));
}

fn setup_vista(ui: &mut Ui<Msg>) {
    ui.set_font(bevel::Font::from_bytes(FONT).expect("valid font"));
    ui.set_theme_font(
        "bevel UI Sans",
        bevel::Font::from_bytes(VISTA_FONT).expect("the Vista UI strike is valid"),
    );
    ui.set_theme_font(
        "bevel Vista UI Sans",
        bevel::Font::from_bytes(VISTA_UI_FONT).expect("the Vista UI strike is valid"),
    );
    ui.set_theme(bevel::Theme::try_vista().expect("the embedded Vista theme loads"));
}

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    ShowFind,
    ShowReplace,
    ShowOpen,
    ShowOpenReadOnly,
    ShowSaveAs,
    ShowFolder,
    FocusName,
    Find(FindAction),
    Replace(FindAction),
    File(FileDialogAction),
    FileResult(FileDialogResult),
    Folder(FolderDialogAction),
    FolderResult(FolderDialogResult),
}

struct Dialogs {
    main: FormId,
    fs: MemoryFileSystem,
    find: Option<FindDialog<Msg>>,
    replace: Option<FindDialog<Msg>>,
    file: Option<FileDialog<Msg>>,
    folder: Option<FolderDialog<Msg>>,
    requests: Vec<FindRequest>,
    results: Vec<FileDialogResult>,
    folder_results: Vec<FolderDialogResult>,
    messages: Vec<String>,
}

impl Default for Dialogs {
    fn default() -> Self {
        Self {
            main: FormId::default(),
            fs: MemoryFileSystem::demo(),
            find: None,
            replace: None,
            file: None,
            folder: None,
            requests: Vec::new(),
            results: Vec::new(),
            folder_results: Vec::new(),
            messages: Vec::new(),
        }
    }
}

fn tests_file_filters() -> Vec<FileFilter> {
    vec![
        FileFilter::new("Text Documents (*.txt)", ["*.txt"]),
        FileFilter::new("Bitmap Images (*.bmp)", ["*.bmp"]),
        FileFilter::new("All Files (*.*)", ["*.*"]),
    ]
}

impl Dialogs {
    fn show_find(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.find {
            dialog.focus_find(ui);
            return;
        }
        self.find = Some(
            ui.find_dialog(
                self.main,
                FindDialogOptions::new()
                    .show_whole_word(false)
                    .direction(FindDirection::Down),
                Msg::Find,
            ),
        );
    }

    fn show_replace(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &self.replace {
            dialog.focus_find(ui);
            return;
        }
        self.replace = Some(
            ui.replace_dialog(
                self.main,
                FindDialogOptions::new()
                    .show_whole_word(false)
                    .direction(FindDirection::Down),
                Msg::Replace,
            ),
        );
    }

    fn show_open(&mut self, ui: &mut Ui<Msg>, read_only: bool) {
        let options = FileDialogOptions::new()
            .caption("Open")
            .initial_dir("/Documents")
            .filters(tests_file_filters())
            .allow_read_only(read_only)
            .show_encoding(true);
        self.file = Some(FileDialog::open(
            ui,
            self.main,
            options,
            Box::new(self.fs.clone()),
            Msg::File,
            Msg::FileResult,
        ));
    }

    fn show_save_as(&mut self, ui: &mut Ui<Msg>) {
        let options = FileDialogOptions::new()
            .caption("Save As")
            .initial_dir("/Documents")
            .initial_name("letter.txt")
            .filters(tests_file_filters())
            .show_encoding(true);
        self.file = Some(FileDialog::save(
            ui,
            self.main,
            options,
            Box::new(self.fs.clone()),
            Msg::File,
            Msg::FileResult,
        ));
    }

    fn show_folder(&mut self, ui: &mut Ui<Msg>) {
        let options = FolderDialogOptions::new()
            .caption("Browse for Folder")
            .initial_dir("/Documents");
        self.folder = Some(FolderDialog::browse(
            ui,
            self.main,
            options,
            Box::new(self.fs.clone()),
            Msg::Folder,
            Msg::FolderResult,
        ));
    }
}

macro_rules! dialog_app {
    ($name:ident, $setup:ident) => {
        struct $name {
            dialogs: Dialogs,
        }

        impl Application for $name {
            type Message = Msg;

            fn init(ui: &mut Ui<Msg>) -> Self {
                $setup(ui);
                let main = ui
                    .form()
                    .caption("Owner")
                    .position(8, 8)
                    .size(420, 320)
                    .id();
                Self {
                    dialogs: Dialogs {
                        main,
                        ..Dialogs::default()
                    },
                }
            }

            fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
                let dialogs = &mut self.dialogs;
                match message {
                    Msg::ShowFind => dialogs.show_find(ui),
                    Msg::ShowReplace => dialogs.show_replace(ui),
                    Msg::ShowOpen => dialogs.show_open(ui, false),
                    Msg::ShowOpenReadOnly => dialogs.show_open(ui, true),
                    Msg::ShowSaveAs => dialogs.show_save_as(ui),
                    Msg::ShowFolder => dialogs.show_folder(ui),
                    Msg::Find(action) => {
                        if let Some(dialog) = &mut dialogs.find {
                            if let Some(request) = dialog.handle(action, ui) {
                                dialogs.requests.push(request);
                            }
                        }
                        if action == FindAction::Close {
                            dialogs.find = None;
                        }
                    }
                    Msg::Replace(action) => {
                        if let Some(dialog) = &mut dialogs.replace {
                            if let Some(request) = dialog.handle(action, ui) {
                                dialogs.requests.push(request);
                            }
                        }
                        if action == FindAction::Close {
                            dialogs.replace = None;
                        }
                    }
                    Msg::FocusName => {
                        if let Some(dialog) = &dialogs.file {
                            dialog.focus_name(ui);
                        }
                    }
                    Msg::File(action) => {
                        if let Some(dialog) = &mut dialogs.file {
                            dialog.handle(action.clone(), ui);
                        }
                        if action == FileDialogAction::Cancel {
                            dialogs.file = None;
                        }
                    }
                    Msg::FileResult(result) => {
                        dialogs.messages.push(match &result {
                            FileDialogResult::Open { path, .. } => format!("open {path}"),
                            FileDialogResult::Save { path, .. } => format!("save {path}"),
                            FileDialogResult::Cancelled => "canceled".to_owned(),
                            FileDialogResult::Failed { message } => format!("failed {message}"),
                            _ => String::new(),
                        });
                        dialogs.results.push(result);
                        dialogs.file = None;
                    }
                    Msg::Folder(action) => {
                        if let Some(dialog) = &mut dialogs.folder {
                            dialog.handle(action, ui);
                        }
                        if action == FolderDialogAction::Cancel {
                            dialogs.folder = None;
                        }
                    }
                    Msg::FolderResult(result) => {
                        dialogs.messages.push(match &result {
                            FolderDialogResult::Folder { path } => format!("folder {path}"),
                            FolderDialogResult::Cancelled => "canceled".to_owned(),
                            FolderDialogResult::Failed { message } => format!("failed {message}"),
                            _ => String::new(),
                        });
                        dialogs.folder_results.push(result);
                        dialogs.folder = None;
                    }
                }
            }
        }
    };
}

dialog_app!(ClassicDialogs, setup_classic);
dialog_app!(XpDialogs, setup_xp);
dialog_app!(VistaDialogs, setup_vista);

fn harness<A: Application<Message = Msg>>() -> Harness<A> {
    Harness::new(700, 560).expect("a GPU adapter")
}

#[test]
fn find_and_replace_layout_snapshots() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowFind);
    h.assert_snapshot("commdlg_find_classic");
    h.send(Msg::ShowReplace);
    h.assert_snapshot("commdlg_replace_classic");

    let mut h = harness::<XpDialogs>();
    h.send(Msg::ShowFind);
    h.assert_snapshot("commdlg_find_xp");
    h.send(Msg::ShowReplace);
    h.assert_snapshot("commdlg_replace_xp");

    let mut h = harness::<VistaDialogs>();
    h.send(Msg::ShowFind);
    h.assert_snapshot("commdlg_find_vista");
    h.send(Msg::ShowReplace);
    h.assert_snapshot("commdlg_replace_vista");
}

#[test]
fn open_and_save_layout_snapshots() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowOpen);
    h.assert_snapshot("commdlg_open_classic");
    h.send(Msg::ShowSaveAs);
    h.assert_snapshot("commdlg_save_as_classic");

    let mut h = harness::<XpDialogs>();
    h.send(Msg::ShowOpen);
    h.assert_snapshot("commdlg_open_xp");
    h.send(Msg::ShowSaveAs);
    h.assert_snapshot("commdlg_save_as_xp");

    let mut h = harness::<VistaDialogs>();
    h.send(Msg::ShowOpen);
    h.assert_snapshot("commdlg_open_vista");
    h.send(Msg::ShowSaveAs);
    h.assert_snapshot("commdlg_save_as_vista");
}

#[test]
fn folder_picker_layout_snapshots() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowFolder);
    h.assert_snapshot("commdlg_folder_classic");

    let mut h = harness::<XpDialogs>();
    h.send(Msg::ShowFolder);
    h.assert_snapshot("commdlg_folder_xp");

    let mut h = harness::<VistaDialogs>();
    h.send(Msg::ShowFolder);
    h.assert_snapshot("commdlg_folder_vista");
}

#[test]
fn folder_dialog_browses_and_returns_the_chosen_folder() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowFolder);
    let dialog = h.app().dialogs.folder.as_ref().expect("the folder dialog");
    assert_eq!(dialog.directory(), "/Documents");
    let names: Vec<_> = dialog
        .visible_entries()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Archive", "Letters", "Projects"],
        "only folders are listed"
    );

    // Double-click Projects (folders sort alphabetically).
    h.send(Msg::Folder(FolderDialogAction::Activate(2)));
    assert_eq!(
        h.app()
            .dialogs
            .folder
            .as_ref()
            .expect("still open")
            .directory(),
        "/Documents/Projects"
    );
    // Details and List views switch silently.
    h.send(Msg::Folder(FolderDialogAction::View(FileView::Details)));
    assert_eq!(
        h.app().dialogs.folder.as_ref().expect("open").view(),
        FileView::Details
    );
    h.send(Msg::Folder(FolderDialogAction::View(FileView::List)));
    assert_eq!(
        h.app().dialogs.folder.as_ref().expect("open").view(),
        FileView::List
    );
    h.send(Msg::Folder(FolderDialogAction::Up));
    assert_eq!(
        h.app()
            .dialogs
            .folder
            .as_ref()
            .expect("still open")
            .directory(),
        "/Documents"
    );
    h.send(Msg::Folder(FolderDialogAction::Accept));
    assert_eq!(
        h.app().dialogs.folder_results,
        [FolderDialogResult::Folder {
            path: "/Documents".to_owned()
        }]
    );
    assert!(h.app().dialogs.folder.is_none());
}

#[test]
fn folder_dialog_creates_and_selects_a_new_folder_and_cancels() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowFolder);
    h.send(Msg::Folder(FolderDialogAction::NewFolder));
    let dialog = h.app().dialogs.folder.as_ref().expect("still open");
    assert!(
        dialog
            .visible_entries()
            .iter()
            .any(|entry| entry.name == "New Folder")
    );
    h.send(Msg::Folder(FolderDialogAction::Accept));
    assert_eq!(
        h.app().dialogs.folder_results,
        [FolderDialogResult::Folder {
            path: "/Documents/New Folder".to_owned()
        }]
    );

    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowFolder);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(
        h.app().dialogs.folder_results,
        [FolderDialogResult::Cancelled]
    );
    assert!(h.app().dialogs.folder.is_none());
}

#[test]
fn find_enter_sends_the_request_and_escape_closes() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowFind);
    h.type_text("alpha");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().dialogs.requests.len(), 1);
    assert_eq!(h.app().dialogs.requests[0].what, "alpha");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(h.app().dialogs.find.is_none());
}

#[test]
fn replace_accelerators_and_escape() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowReplace);
    h.type_text("one");
    h.press_key(Key::Tab, Modifiers::NONE);
    h.type_text("two");
    h.press_key(Key::Enter, Modifiers::NONE);
    assert_eq!(h.app().dialogs.requests.len(), 1);
    let request = &h.app().dialogs.requests[0];
    assert_eq!(request.what, "one");
    // Enter on Find Next leaves the Replace field's text available to the dialog.
    assert_eq!(request.replace, "two");
    h.press_key(Key::Escape, Modifiers::NONE);
    assert!(h.app().dialogs.replace.is_none());
}

#[test]
fn search_semantics() {
    let down = FindRequest::new("alpha");
    assert_eq!(
        find_next("alpha beta alpha", 0, &down).map(|m| m.start),
        Some(0)
    );
    assert_eq!(
        find_next("alpha beta alpha", 5, &down).map(|m| m.start),
        Some(11)
    );
    let wrapped = find_next("alpha beta alpha", 16, &down).expect("wraps");
    assert_eq!((wrapped.start, wrapped.wrapped), (0, true));

    let up = FindRequest::new("alpha").direction(FindDirection::Up);
    assert_eq!(
        find_next("alpha beta alpha", 16, &up).map(|m| m.start),
        Some(11)
    );
    assert_eq!(
        find_next("alpha beta alpha", 11, &up).map(|m| m.start),
        Some(0)
    );
    assert_eq!(
        find_next("alpha beta alpha", 0, &up).map(|m| (m.start, m.wrapped)),
        Some((11, true))
    );

    let case = FindRequest::new("cat").match_case(true);
    assert!(find_next("Cat CAT", 0, &case).is_none());
    assert_eq!(
        find_next("Cat CAT", 0, &FindRequest::new("cat")).map(|m| m.start),
        Some(0)
    );

    let whole = FindRequest::new("cat").whole_word(true);
    assert_eq!(find_next("concat cat", 0, &whole).map(|m| m.start), Some(7));
    assert!(find_next("concatenate", 0, &whole).is_none());

    let (text, count) = replace_all(
        "Cat cat catalog",
        &FindRequest::new("cat").replace("dog").whole_word(true),
    );
    assert_eq!((text.as_str(), count), ("dog dog catalog", 2));
    let (text, count) = replace_all("aaaa", &FindRequest::new("aa").replace("b"));
    assert_eq!((text.as_str(), count), ("bb", 2));
}

#[test]
fn open_navigates_a_fake_file_system() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowOpen);
    let dialog = h.app().dialogs.file.as_ref().expect("the dialog is open");
    assert_eq!(dialog.directory(), "/Documents");
    assert_eq!(dialog.view(), FileView::List);
    let names: Vec<_> = dialog
        .visible_entries()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Archive", "Letters", "Projects", "letter.txt", "thesis.txt"]
    );

    // Double-click Projects (folders sort first).
    h.send(Msg::File(FileDialogAction::Activate(2)));
    assert_eq!(
        h.app()
            .dialogs
            .file
            .as_ref()
            .expect("still open")
            .directory(),
        "/Documents/Projects"
    );
    h.send(Msg::File(FileDialogAction::Up));
    assert_eq!(
        h.app()
            .dialogs
            .file
            .as_ref()
            .expect("still open")
            .directory(),
        "/Documents"
    );

    h.send(Msg::File(FileDialogAction::NewFolder));
    let dialog = h.app().dialogs.file.as_ref().expect("still open");
    assert!(
        dialog
            .visible_entries()
            .iter()
            .any(|entry| entry.name == "New Folder")
    );

    h.send(Msg::File(FileDialogAction::View(FileView::Details)));
    assert_eq!(
        h.app().dialogs.file.as_ref().expect("open").view(),
        FileView::Details
    );
    h.send(Msg::File(FileDialogAction::View(FileView::List)));
    assert_eq!(
        h.app().dialogs.file.as_ref().expect("open").view(),
        FileView::List
    );
}

#[test]
fn open_accepts_a_typed_path_and_sends_the_result() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowOpen);
    h.send(Msg::FocusName);
    h.type_text("Projects/plan.txt");
    h.press_key(Key::Enter, Modifiers::NONE);
    let results = &h.app().dialogs.results;
    assert_eq!(results.len(), 1);
    match &results[0] {
        FileDialogResult::Open {
            path,
            filter,
            read_only,
        } => {
            assert_eq!(path, "/Documents/Projects/plan.txt");
            assert_eq!(*filter, 0);
            assert!(!read_only);
        }
        other => panic!("expected Open, got {other:?}"),
    }
    assert!(h.app().dialogs.file.is_none());
}

#[test]
fn open_as_read_only_and_escape_cancel() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowOpenReadOnly);
    // The checkbox is on the last row, left of the buttons.
    h.click(Point::new(225, 480));
    h.send(Msg::FocusName);
    h.type_text("letter.txt");
    h.press_key(Key::Enter, Modifiers::NONE);
    match h.app().dialogs.results.first() {
        Some(FileDialogResult::Open { read_only, .. }) => assert!(read_only),
        other => panic!("expected a read-only Open, got {other:?}"),
    }

    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowOpen);
    h.press_key(Key::Escape, Modifiers::NONE);
    assert_eq!(h.app().dialogs.results, [FileDialogResult::Cancelled]);
    assert!(h.app().dialogs.file.is_none());
}

#[test]
fn save_as_confirms_overwrite() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowSaveAs);
    // Click Save (it sits above Cancel in the button column).
    h.click(Point::new(570, 426));
    // No result yet: the overwrite prompt is up.
    assert!(h.app().dialogs.results.is_empty());
    h.press_key(Key::Enter, Modifiers::NONE);
    match h.app().dialogs.results.first() {
        Some(FileDialogResult::Save { path, .. }) => assert_eq!(path, "/Documents/letter.txt"),
        other => panic!("expected Save, got {other:?}"),
    }
}

#[test]
fn filters_limit_the_list() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowOpen);
    h.send(Msg::File(FileDialogAction::FilterChanged(1)));
    let dialog = h.app().dialogs.file.as_ref().expect("open");
    assert_eq!(dialog.filter_index(), 1);
    let names: Vec<_> = dialog
        .visible_entries()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, ["Archive", "Letters", "Projects", "holiday.bmp"]);
    h.send(Msg::File(FileDialogAction::FilterChanged(2)));
    assert!(
        h.app()
            .dialogs
            .file
            .as_ref()
            .expect("open")
            .visible_entries()
            .len()
            >= 7
    );
}

#[test]
fn typing_a_wildcard_updates_the_list() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowOpen);
    h.send(Msg::FocusName);
    h.type_text("*.bmp");
    h.press_key(Key::Enter, Modifiers::NONE);
    let dialog = h.app().dialogs.file.as_ref().expect("still open");
    let files: Vec<_> = dialog
        .visible_entries()
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(files, ["holiday.bmp"]);
}

#[test]
fn file_name_accelerator_focuses_the_field() {
    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowOpen);
    h.press_key(
        Key::Char('n'),
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    h.type_text("letter.txt");
    h.press_key(Key::Enter, Modifiers::NONE);
    match h.app().dialogs.results.first() {
        Some(FileDialogResult::Open { path, .. }) => assert_eq!(path, "/Documents/letter.txt"),
        other => panic!("expected Open from the File name accelerator, got {other:?}"),
    }
}

fn assert_outer<A: Application<Message = Msg>, W: bevel::Widget<Msg>>(
    h: &Harness<A>,
    form: FormId,
    handle: bevel::Handle<W>,
    label: &str,
    expected: bevel::Rect,
) {
    let outer = h.form_rect(form).expect("the dialog has an outer rect");
    let rect = h.widget_rect(handle).expect("the control is shown");
    let actual = bevel::Rect::new(rect.x - outer.x, rect.y - outer.y, rect.width, rect.height);
    let delta = |a: i32, b: i32| (a - b).abs();
    assert!(
        delta(actual.x, expected.x) <= 1
            && delta(actual.y, expected.y) <= 1
            && delta(actual.width, expected.width) <= 1
            && delta(actual.height, expected.height) <= 1,
        "{label}: got {actual:?}, expected {expected:?} (dialog-outer coordinates)"
    );
}

fn assert_find_geometry<A: Application<Message = Msg>>(
    h: &mut Harness<A>,
    form: FormId,
    classic: bool,
) {
    use bevel::widgets::{Button, CheckBox, Edit, GroupBox, Label, RadioButton};
    let (label_y, edit_y, next_y, cancel_y, match_y, up, down, group_y) = if classic {
        (32, 33, 30, 59, 91, (171, 86), (209, 86), 68)
    } else {
        (40, 41, 39, 67, 99, (170, 93), (210, 93), 73)
    };
    let label = h.find::<Label>("Find what:").expect("the Find what label");
    assert_outer(
        h,
        form,
        label,
        "Find what label",
        bevel::Rect::new(8, label_y, 49, 13),
    );
    let edit = h.widgets::<Edit<Msg>>()[0];
    assert_outer(
        h,
        form,
        edit,
        "Find what edit",
        bevel::Rect::new(74, edit_y, 192, 21),
    );
    let next = h.find::<Button<Msg>>("Find Next").expect("Find Next");
    assert_outer(
        h,
        form,
        next,
        "Find Next",
        bevel::Rect::new(276, next_y, 75, 23),
    );
    let cancel = h.find::<Button<Msg>>("Cancel").expect("Cancel");
    assert_outer(
        h,
        form,
        cancel,
        "Find Cancel",
        bevel::Rect::new(276, cancel_y, 75, 23),
    );
    let match_case = h.find::<CheckBox<Msg>>("Match case").expect("Match case");
    assert_outer(
        h,
        form,
        match_case,
        "Find Match case",
        bevel::Rect::new(9, match_y, 120, 17),
    );
    let up_radio = h.find::<RadioButton<Msg>>("Up").expect("Up");
    assert_outer(
        h,
        form,
        up_radio,
        "Find Up",
        bevel::Rect::new(up.0, up.1, 40, 17),
    );
    let down_radio = h.find::<RadioButton<Msg>>("Down").expect("Down");
    assert_outer(
        h,
        form,
        down_radio,
        "Find Down",
        bevel::Rect::new(down.0, down.1, 48, 17),
    );
    let group = h.find::<GroupBox>("Direction").expect("Direction");
    assert_outer(
        h,
        form,
        group,
        "Find Direction",
        bevel::Rect::new(164, group_y, 102, 45),
    );
}

#[test]
fn find_control_rects_match_the_xp_captures() {
    let mut h = harness::<XpDialogs>();
    h.send(Msg::ShowFind);
    let form = h.app().dialogs.find.as_ref().expect("Find").form();
    assert_find_geometry(&mut h, form, false);

    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowFind);
    let form = h.app().dialogs.find.as_ref().expect("Find").form();
    assert_find_geometry(&mut h, form, true);
}

#[test]
fn replace_control_rects_match_the_xp_captures() {
    let mut h = harness::<XpDialogs>();
    h.send(Msg::ShowReplace);
    let form = h.app().dialogs.replace.as_ref().expect("Replace").form();
    assert_replace_geometry(&mut h, form, false);

    let mut h = harness::<ClassicDialogs>();
    h.send(Msg::ShowReplace);
    let form = h.app().dialogs.replace.as_ref().expect("Replace").form();
    assert_replace_geometry(&mut h, form, true);
}

fn assert_replace_geometry<A: Application<Message = Msg>>(
    h: &mut Harness<A>,
    form: FormId,
    classic: bool,
) {
    use bevel::widgets::{Button, CheckBox, Edit, Label};
    let (label_y, replace_label_y, edit_y, replace_edit_y, match_y, buttons, button_x) = if classic
    {
        (32, 61, 33, 61, 124, [30, 57, 85, 111], 266)
    } else {
        (40, 69, 41, 69, 132, [38, 65, 93, 119], 265)
    };
    let label = h.find::<Label>("Find what:").expect("Find what");
    assert_outer(
        h,
        form,
        label,
        "Replace Find what",
        bevel::Rect::new(if classic { 9 } else { 8 }, label_y, 49, 13),
    );
    let label = h.find::<Label>("Replace with:").expect("Replace with");
    assert_outer(
        h,
        form,
        label,
        "Replace with label",
        bevel::Rect::new(if classic { 8 } else { 7 }, replace_label_y, 65, 13),
    );
    let edits = h.widgets::<Edit<Msg>>();
    assert_outer(
        h,
        form,
        edits[0],
        "Replace Find what edit",
        bevel::Rect::new(if classic { 85 } else { 84 }, edit_y, 171, 21),
    );
    assert_outer(
        h,
        form,
        edits[1],
        "Replace with edit",
        bevel::Rect::new(if classic { 85 } else { 84 }, replace_edit_y, 171, 21),
    );
    for (index, title) in ["Find Next", "Replace", "Replace All", "Cancel"]
        .into_iter()
        .enumerate()
    {
        let button = h.find::<Button<Msg>>(title).expect("Replace button");
        assert_outer(
            h,
            form,
            button,
            title,
            bevel::Rect::new(button_x, buttons[index], 73, 23),
        );
    }
    let match_case = h.find::<CheckBox<Msg>>("Match case").expect("Match case");
    assert_outer(
        h,
        form,
        match_case,
        "Replace Match case",
        bevel::Rect::new(if classic { 12 } else { 11 }, match_y, 120, 17),
    );
}

#[test]
fn open_and_save_control_rects_match_the_xp_captures() {
    for save_as in [false, true] {
        let mut h = harness::<XpDialogs>();
        h.send(if save_as {
            Msg::ShowSaveAs
        } else {
            Msg::ShowOpen
        });
        let form = h
            .app()
            .dialogs
            .file
            .as_ref()
            .expect("file dialog")
            .form()
            .expect("bevel dialog form");
        assert_open_geometry(&mut h, form, false, save_as);

        let mut h = harness::<ClassicDialogs>();
        h.send(if save_as {
            Msg::ShowSaveAs
        } else {
            Msg::ShowOpen
        });
        let form = h
            .app()
            .dialogs
            .file
            .as_ref()
            .expect("file dialog")
            .form()
            .expect("bevel dialog form");
        assert_open_geometry(&mut h, form, true, save_as);
    }
}

fn assert_open_geometry<A: Application<Message = Msg>>(
    h: &mut Harness<A>,
    form: FormId,
    classic: bool,
    save_as: bool,
) {
    use bevel::widgets::{Button, ComboBox, Label, ListView, ToolBar};
    let (look_label, combo_y, name_y, filter_y, encoding_y, button_y, label_x) = if classic {
        (33, 27, 357, 385, 413, 357, 106)
    } else {
        (39, 34, 355, 383, 412, 355, 106)
    };
    let title = if save_as { "Save in:" } else { "Look in:" };
    let label = h.find::<Label>(title).expect("the Look in label");
    assert_outer(
        h,
        form,
        label,
        title,
        bevel::Rect::new(59, look_label, 38, 13),
    );
    let combos = h.widgets::<ComboBox<Msg>>();
    assert_outer(
        h,
        form,
        combos[0],
        "Look in combo",
        bevel::Rect::new(103, combo_y, 261, 22),
    );
    assert_outer(
        h,
        form,
        combos[1],
        "File name combo",
        bevel::Rect::new(199, name_y, 246, 22),
    );
    assert_outer(
        h,
        form,
        combos[2],
        "Type combo",
        bevel::Rect::new(199, filter_y, 246, 22),
    );
    assert_outer(
        h,
        form,
        combos[3],
        "Encoding combo",
        bevel::Rect::new(199, encoding_y, 246, 22),
    );
    let name = h.find::<Label>("File name:").expect("File name label");
    assert_outer(
        h,
        form,
        name,
        "File name label",
        bevel::Rect::new(label_x, name_y + 3, 48, 13),
    );
    let kind = h
        .find::<Label>(if save_as {
            "Save as type:"
        } else {
            "Files of type:"
        })
        .expect("type label");
    assert_outer(
        h,
        form,
        kind,
        "Type label",
        bevel::Rect::new(label_x, filter_y + 3, if save_as { 65 } else { 59 }, 13),
    );
    let encoding = h.find::<Label>("Encoding:").expect("Encoding label");
    assert_outer(
        h,
        form,
        encoding,
        "Encoding label",
        bevel::Rect::new(label_x, encoding_y + 3, 48, 13),
    );
    let accept = h
        .find::<Button<Msg>>(if save_as { "Save" } else { "Open" })
        .expect("accept");
    assert_outer(
        h,
        form,
        accept,
        "accept",
        bevel::Rect::new(478, button_y, 75, 22),
    );
    let cancel = h.find::<Button<Msg>>("Cancel").expect("Cancel");
    assert_outer(
        h,
        form,
        cancel,
        "Open Cancel",
        bevel::Rect::new(478, filter_y, 75, 22),
    );
    let list = h.widgets::<ListView<Msg>>()[0];
    assert_outer(
        h,
        form,
        list,
        "file list",
        bevel::Rect::new(
            if classic { 102 } else { 103 },
            if classic { 56 } else { 62 },
            if classic { 450 } else { 449 },
            if classic { 292 } else { 284 },
        ),
    );
    let places = h.widgets::<bevel::PlacesBar<Msg>>()[0];
    assert_outer(
        h,
        form,
        places,
        "places",
        bevel::Rect::new(
            9,
            if classic { 55 } else { 65 },
            if classic { 88 } else { 85 },
            if classic { 344 } else { 338 },
        ),
    );
    let toolbar = h.widgets::<ToolBar<Msg>>()[0];
    assert_outer(
        h,
        form,
        toolbar,
        "toolbar",
        bevel::Rect::new(
            if classic { 375 } else { 371 },
            if classic { 25 } else { 32 },
            108,
            if classic { 27 } else { 29 },
        ),
    );
    if classic {
        let outer = h.form_rect(form).unwrap();
        let rects = h
            .toolbar_button_rects(toolbar)
            .expect("the toolbar's buttons");
        let expected = [
            bevel::Rect::new(375, 27, 23, 22),
            bevel::Rect::new(398, 27, 23, 22),
            bevel::Rect::new(421, 27, 23, 22),
            bevel::Rect::new(444, 27, 34, 22),
        ];
        for (index, (rect, expected)) in rects.into_iter().zip(expected).enumerate() {
            let actual =
                bevel::Rect::new(rect.x - outer.x, rect.y - outer.y, rect.width, rect.height);
            let delta = |a: i32, b: i32| (a - b).abs();
            assert!(
                delta(actual.x, expected.x) <= 1
                    && delta(actual.y, expected.y) <= 1
                    && delta(actual.width, expected.width) <= 1
                    && delta(actual.height, expected.height) <= 1,
                "toolbar button {index}: got {actual:?}, expected {expected:?}"
            );
        }
    }
}
