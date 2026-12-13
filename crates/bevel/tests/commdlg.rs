//! Common dialogs: Find, Replace, Open and Save As, with the search and file models.

#![cfg(all(
    not(target_arch = "wasm32"),
    feature = "theme-xp",
    feature = "theme-vista"
))]

use bevel::testing::Harness;
use bevel::{
    Application, FileDialog, FileDialogAction, FileDialogOptions, FileDialogResult, FileFilter,
    FileView, FindAction, FindDialog, FindDialogOptions, FindDirection, FindRequest, FormId, Key,
    MemoryFileSystem, Modifiers, Point, Ui, find_next, replace_all,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const XP_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-xp-sans.bvf");
const CAPTION_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-caption-sans.bvf");
const VISTA_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-ui-sans.bvf");
const VISTA_UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/bevel-vista-sans.bvf");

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
    ui.set_theme(bevel::Theme::xp().expect("the embedded XP theme loads"));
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
    ui.set_theme(bevel::Theme::vista().expect("the embedded Vista theme loads"));
}

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    ShowFind,
    ShowReplace,
    ShowOpen,
    ShowSaveAs,
    FocusName,
    Find(FindAction),
    Replace(FindAction),
    File(FileDialogAction),
    FileResult(FileDialogResult),
}

struct Dialogs {
    main: FormId,
    fs: MemoryFileSystem,
    find: Option<FindDialog<Msg>>,
    replace: Option<FindDialog<Msg>>,
    file: Option<FileDialog<Msg>>,
    requests: Vec<FindRequest>,
    results: Vec<FileDialogResult>,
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
            requests: Vec::new(),
            results: Vec::new(),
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
                    .show_whole_word(true)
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
                    .show_whole_word(true)
                    .direction(FindDirection::Down),
                Msg::Replace,
            ),
        );
    }

    fn show_open(&mut self, ui: &mut Ui<Msg>) {
        let options = FileDialogOptions::new()
            .title("Open")
            .initial_dir("/Documents")
            .filters(tests_file_filters())
            .allow_read_only(true);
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
            .title("Save As")
            .initial_dir("/Documents")
            .initial_name("letter.txt")
            .filters(tests_file_filters());
        self.file = Some(FileDialog::save(
            ui,
            self.main,
            options,
            Box::new(self.fs.clone()),
            Msg::File,
            Msg::FileResult,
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
                    Msg::ShowOpen => dialogs.show_open(ui),
                    Msg::ShowSaveAs => dialogs.show_save_as(ui),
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
                            FileDialogResult::Cancelled => "cancelled".to_owned(),
                        });
                        dialogs.results.push(result);
                        dialogs.file = None;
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
    h.send(Msg::ShowOpen);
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
