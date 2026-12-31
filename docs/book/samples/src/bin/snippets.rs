//! Compiling excerpts used by the guide in addition to the complete sample programs.
#![allow(dead_code)]

mod form_ui {
    use bevel::{FormBuilder, Handle, TreeNode, TreeView};

    enum Msg {
        Selected(Option<bevel::NodeId>),
    }

    // ANCHOR: form-ui
    fn fill(form: &mut FormBuilder<'_, Msg>) -> Handle<TreeView<Msg>> {
        let tree = form.add(TreeView::new().on_change(Msg::Selected));
        let root = form.ui()[tree].add_root(TreeNode::new("Documents").key("root"));
        form.ui()[tree].add_child(root, TreeNode::new("Notes.txt").key("notes"));
        form.ui()[tree].expand(root);
        tree
    }
    // ANCHOR_END: form-ui
}

mod tree_guide {
    use bevel::{FormBuilder, Handle, TreeNode, TreeView};

    enum Msg {
        Selected(Option<bevel::NodeId>),
    }

    // ANCHOR: tree-build
    fn add_tree(form: &mut FormBuilder<'_, Msg>) -> Handle<TreeView<Msg>> {
        let tree = form.add(
            TreeView::new()
                .align(bevel::Align::Left)
                .bounds(0, 0, 190, 0)
                .on_change(Msg::Selected),
        );
        let root = form.ui()[tree].add_root(TreeNode::new("Categories").key("all"));
        form.ui()[tree].add_child(root, TreeNode::new("Fiction").key("Fiction"));
        form.ui()[tree].expand(root);
        form.ui()[tree].set_selected(Some(root));
        tree
    }
    // ANCHOR_END: tree-build
}

mod file_dialog {
    use bevel::{
        FileDialog, FileDialogAction, FileDialogOptions, FileDialogResult, FileFilter, FileView,
        FormId, MemoryFileSystem, Ui,
    };

    #[derive(Clone)]
    enum Msg {
        Action(FileDialogAction),
        Result(FileDialogResult),
    }

    struct App {
        form: FormId,
        dialog: Option<FileDialog<Msg>>,
        path: String,
    }

    impl App {
        // ANCHOR: file-dialog
        fn open_file(&mut self, ui: &mut Ui<Msg>) {
            let options = FileDialogOptions::new()
                .caption("Open")
                .initial_dir("/Documents")
                .initial_name("notes.txt")
                .view(FileView::List)
                .filters([
                    FileFilter::new("Text Documents (*.txt)", ["*.txt"]),
                    FileFilter::new("All Files (*.*)", ["*.*"]),
                ]);
            self.dialog = Some(FileDialog::open(
                ui,
                self.form,
                options,
                Box::new(MemoryFileSystem::demo()),
                Msg::Action,
                Msg::Result,
            ));
        }
        // ANCHOR_END: file-dialog

        fn handle_action(&mut self, action: FileDialogAction, ui: &mut Ui<Msg>) {
            if let Some(dialog) = &mut self.dialog {
                dialog.handle(action, ui);
            }
        }

        // ANCHOR: file-result
        fn handle_result(&mut self, result: FileDialogResult) {
            match result {
                FileDialogResult::Open { path, .. } => self.path = path,
                FileDialogResult::Save { path, .. } => self.path = path,
                FileDialogResult::Canceled => {}
                FileDialogResult::Failed { message } => {
                    eprintln!("Could not open the file: {message}");
                }
                _ => {}
            }
        }
        // ANCHOR_END: file-result
    }
}

mod folder_dialog {
    use bevel::{
        FileView, FolderDialog, FolderDialogAction, FolderDialogOptions, FolderDialogResult,
        FormId, MemoryFileSystem, Ui,
    };

    #[derive(Clone)]
    enum Msg {
        Action(FolderDialogAction),
        Result(FolderDialogResult),
    }

    struct App {
        form: FormId,
        dialog: Option<FolderDialog<Msg>>,
        folder: String,
    }

    impl App {
        // ANCHOR: folder-dialog
        fn browse(&mut self, ui: &mut Ui<Msg>) {
            let options = FolderDialogOptions::new()
                .caption("Browse for Folder")
                .initial_dir("/Documents")
                .view(FileView::List);
            self.dialog = Some(FolderDialog::browse(
                ui,
                self.form,
                options,
                Box::new(MemoryFileSystem::demo()),
                Msg::Action,
                Msg::Result,
            ));
        }
        // ANCHOR_END: folder-dialog

        fn handle_action(&mut self, action: FolderDialogAction, ui: &mut Ui<Msg>) {
            if let Some(dialog) = &mut self.dialog {
                dialog.handle(action, ui);
            }
        }

        // ANCHOR: folder-result
        fn handle_result(&mut self, result: FolderDialogResult) {
            match result {
                FolderDialogResult::Folder { path } => self.folder = path,
                FolderDialogResult::Canceled => {}
                FolderDialogResult::Failed { message } => {
                    eprintln!("Could not open the folder: {message}");
                }
                _ => {}
            }
        }
        // ANCHOR_END: folder-result
    }
}

mod find_dialog {
    use bevel::{FindAction, FindDialog, FindDialogOptions, FindRequest, FormId, Ui};

    #[derive(Clone)]
    enum Msg {
        Find(FindAction),
    }

    struct App {
        form: FormId,
        find: Option<FindDialog<Msg>>,
    }

    impl App {
        // ANCHOR: find-dialog
        fn open_find(&mut self, ui: &mut Ui<Msg>) {
            let options = FindDialogOptions::new()
                .find_what("")
                .match_case(false)
                .show_whole_word(true);
            self.find = Some(ui.find_dialog(self.form, options, Msg::Find));
        }
        // ANCHOR_END: find-dialog

        // ANCHOR: find-handle
        fn handle_find(&mut self, action: FindAction, ui: &mut Ui<Msg>) {
            let request = self
                .find
                .as_mut()
                .and_then(|dialog| dialog.handle(action, ui));
            if let Some(FindRequest { what, .. }) = request {
                // Search the active document for `what`.
                let _ = what;
            }
        }
        // ANCHOR_END: find-handle
    }
}

mod color_font {
    use bevel::{Color, FontChoice, FormId, Ui};

    enum Msg {
        Color(Color),
        Font(FontChoice),
    }

    // ANCHOR: color-font
    fn show(ui: &mut Ui<Msg>, owner: FormId) {
        ui.color_dialog(owner, Color::rgb(0xffffff), Msg::Color);
        ui.font_dialog(owner, FontChoice::new("bevel Classic Sans", 8), Msg::Font);
    }
    // ANCHOR_END: color-font
}

mod keyboard_extras {
    use bevel::{
        Edit, FormId, Handle, Key, KeyEvent, LockKeys, Menu, MenuItem, Modifiers, Shortcut, Ui,
    };

    #[derive(Clone)]
    enum Msg {
        Undo,
        ClearFilter,
        OpenFile,
        Properties,
        LockKeys(LockKeys),
    }

    // ANCHOR: accelerators-first
    fn editor(ui: &mut Ui<Msg>) -> FormId {
        let edit_menu = Menu::new().item(
            MenuItem::new("&Undo")
                .with_shortcut(Shortcut::command('z'))
                .on_click(Msg::Undo),
        );
        let mut form = ui
            .form()
            .caption("Editor")
            .size(720, 480)
            .menu(Menu::new().submenu("&Edit", edit_menu))
            .accelerators_first(true);
        form.add(Edit::new("").bounds(8, 8, 300, 21));
        form.id()
    }
    // ANCHOR_END: accelerators-first

    // ANCHOR: filter-escape
    fn filter(form: &mut bevel::FormBuilder<'_, Msg>) -> Handle<Edit<Msg>> {
        form.add(
            Edit::new("")
                .with_placeholder("Filter")
                .on_escape(Msg::ClearFilter)
                .bounds(8, 8, 180, 21),
        )
    }
    // ANCHOR_END: filter-escape

    // ANCHOR: widget-context-menu
    fn set_edit_menu(ui: &mut Ui<Msg>, edit: Handle<Edit<Msg>>) {
        ui.set_widget_context_menu(
            edit,
            Some(
                Menu::new()
                    .item(MenuItem::new("&Open File...").on_click(Msg::OpenFile))
                    .item(MenuItem::new("&Properties").on_click(Msg::Properties)),
            ),
        );
        // None restores the built-in Undo/Cut/Copy/Paste/Delete/Select All menu.
        ui.set_widget_context_menu(edit, None);
    }
    // ANCHOR_END: widget-context-menu

    // ANCHOR: ime
    fn composing(ui: &Ui<Msg>, edit: Handle<Edit<Msg>>) -> bool {
        !ui[edit].preedit_text().is_empty()
    }
    // ANCHOR_END: ime

    // ANCHOR: lock-keys
    fn form(ui: &mut Ui<Msg>) -> FormId {
        let mut form = ui
            .form()
            .caption("Editor")
            .size(640, 420)
            .on_lock_keys(Msg::LockKeys);
        let id = form.id();
        form.add(bevel::StatusBar::new().align(bevel::Align::Bottom));
        id
    }

    fn show(ui: &mut Ui<Msg>, status: Handle<bevel::StatusBar<Msg>>, locks: LockKeys) {
        ui[status].set_text(1, if locks.num { "NUM" } else { "" });
        ui[status].set_text(2, if locks.caps { "CAPS" } else { "" });
        ui[status].set_text(3, if locks.scroll { "SCRL" } else { "" });
    }
    // ANCHOR_END: lock-keys

    // ANCHOR: form-key
    fn on_key(event: &KeyEvent) -> Option<Msg> {
        if event.key == Key::Escape && event.modifiers == Modifiers::NONE {
            Some(Msg::ClearFilter)
        } else {
            None
        }
    }
    // ANCHOR_END: form-key
}

mod clipboard {
    use bevel::{Canvas, DroppedFile, Handle, Image, ListView, Memo, Ui};

    enum Msg {
        FilesDropped(Vec<DroppedFile>),
        Picture(Image),
    }

    // ANCHOR: clipboard-text
    fn copy_memo(ui: &mut Ui<Msg>, memo: Handle<Memo<Msg>>) {
        let text = ui[memo].selected_text();
        if !text.is_empty() {
            ui.set_clipboard_text(text);
        }
        ui.paste_into(memo);
    }
    // ANCHOR_END: clipboard-text

    // ANCHOR: clipboard-image
    fn copy_picture(ui: &mut Ui<Msg>, picture: Image) {
        ui.set_clipboard_image(picture);
        if let Some(pasted) = ui.clipboard_image() {
            let _ = pasted;
        }
    }
    // ANCHOR_END: clipboard-image

    // ANCHOR: files-dropped
    fn drop_targets(ui: &mut Ui<Msg>) -> Handle<Canvas<Msg>> {
        let mut form = ui.form().caption("Drop").size(400, 300);
        form.add(Memo::new("").on_files_dropped(|files| Some(Msg::FilesDropped(files.to_vec()))));
        let canvas = form.add(Canvas::new().on_files_dropped(|files| {
            files
                .first()
                .and_then(|file| file.text())
                .map(|_| Msg::FilesDropped(files.to_vec()))
        }));
        form.add(
            ListView::new()
                .on_files_dropped(|_item, files| Some(Msg::FilesDropped(files.to_vec()))),
        );
        canvas
    }
    // ANCHOR_END: files-dropped
}

mod memo_advanced {
    use bevel::{
        Color, CompletionContext, CompletionItem, CompletionKind, CompletionStyle, Decoration,
        DecorationStyle, Memo, Signature, Span,
    };

    // ANCHOR: memo-tools
    fn highlight(line: &str, spans: &mut Vec<Span>) {
        if let Some(index) = line.find("//") {
            spans.push(Span::new(index, line.chars().count(), Color::rgb(0x008000)));
        }
    }

    fn editor() -> Memo<()> {
        Memo::new("// Script\nmove_to(target)\n")
            .monospace(true)
            .line_numbers(true)
            .highlighter(highlight)
            .completion_style(CompletionStyle::CodeInsight)
            .completion_source(|ctx: &CompletionContext<'_>| {
                vec![
                    CompletionItem::new("InputNpc", CompletionKind::Method)
                        .detail("npc_behavior")
                        .match_text(ctx.prefix),
                ]
            })
            .signature_source(|ctx| {
                vec![Signature::new(ctx.name).parameter("npc_behavior behavior")]
            })
            .with_decorations(vec![
                Decoration::new((0, 0, 2), DecorationStyle::Squiggle(Color::rgb(0xcc0000)))
                    .hint("Unknown command"),
            ])
    }
    // ANCHOR_END: memo-tools
}

mod themes_extra {
    use bevel::{Font, Scheme, Theme, Ui};

    // ANCHOR: scheme-switch
    fn switch_scheme(ui: &mut Ui<()>) -> Result<(), bevel::Error> {
        ui.set_scheme(Scheme::windows_classic());
        let text = include_str!("../../../../../assets/schemes/sandstone.ron");
        let scheme = Scheme::from_ron(text)?;
        ui.set_scheme(scheme);
        Ok(())
    }
    // ANCHOR_END: scheme-switch

    // ANCHOR: theme-switch
    fn switch_theme(ui: &mut Ui<()>) {
        if let Ok(theme) = Theme::try_xp() {
            ui.set_theme(theme);
        }
        if let Ok(theme) = Theme::try_vista() {
            ui.set_theme(theme);
        }
    }
    // ANCHOR_END: theme-switch

    // ANCHOR: scheme-by-name
    fn choose_scheme(ui: &mut Ui<()>) {
        ui.set_theme(Theme::try_xp().expect("the XP theme data is compiled in"));
        let olive = ui
            .theme()
            .and_then(|theme| theme.scheme("Luna Olive Green"))
            .cloned();
        if let Some(olive) = olive {
            ui.set_scheme(olive);
        }
    }
    // ANCHOR_END: scheme-by-name

    // ANCHOR: font-set
    fn set_fonts(ui: &mut Ui<()>) -> Result<(), bevel::Error> {
        let ui_face =
            include_bytes!("../../../../../crates/bevel-fonts/fonts/bevel-classic-sans.bvf");
        ui.set_font(Font::from_bytes(ui_face)?);
        let xp_face = include_bytes!("../../../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
        ui.set_theme_font("bevel XP Sans", Font::from_bytes(xp_face)?);
        Ok(())
    }
    // ANCHOR_END: font-set
}

mod dock_layout {
    use bevel::{DockHost, Handle, Ui};

    // ANCHOR: dock-layout
    fn save_and_restore(ui: &mut Ui<()>, dock: Handle<DockHost<()>>, path: &str) {
        if let Some(text) = ui.save_dock_layout(dock) {
            let _ = std::fs::write(path, text);
        }
        if let Ok(text) = std::fs::read_to_string(path)
            && let Ok(layout) = bevel::DockLayout::load(&text)
        {
            ui.apply_dock_layout(dock, &layout);
        }
    }
    // ANCHOR_END: dock-layout
}

#[cfg(not(target_arch = "wasm32"))]
mod background_sender {
    use bevel::Ui;

    #[derive(Clone)]
    enum Msg {
        Loaded(Vec<u8>),
    }

    // ANCHOR: sender
    fn start_worker(ui: &mut Ui<Msg>) {
        let sender = ui.sender();
        std::thread::spawn(move || {
            let bytes = std::fs::read("data.bin").unwrap_or_default();
            sender.send(Msg::Loaded(bytes));
        });
    }
    // ANCHOR_END: sender
}

mod mdi {
    use bevel::{FormId, MdiChild, MdiHost, Memo, ScrollBars, Ui};

    #[derive(Clone)]
    enum Msg {
        Activate(bevel::MdiWindowId),
        Close(bevel::MdiWindowId),
    }

    // ANCHOR: mdi
    fn build(ui: &mut Ui<Msg>) -> FormId {
        let mut form = ui.form().caption("Editor").size(720, 480);
        let mdi = form.add(
            MdiHost::new()
                .align(bevel::Align::Client)
                .on_activate(Msg::Activate)
                .on_close(Msg::Close),
        );
        let (_child, _memo) = form.ui().mdi_add(
            mdi,
            MdiChild::new("Untitled"),
            Memo::new("").with_scroll_bars(ScrollBars::Both),
        );
        let id = form.ui().mdi_windows(mdi).last().map(|window| window.id);
        if let Some(id) = id {
            form.ui().mdi_set_caption(mdi, id, "Notes.txt");
        }
        form.id()
    }
    // ANCHOR_END: mdi
}

mod dropdown_panel {
    use bevel::{Color, DropDownPanel, Point, Rect, Ui};

    #[derive(Clone)]
    enum Msg {
        PanelClick(Point),
    }

    // ANCHOR: dropdown-panel
    fn panel(ui: &mut Ui<Msg>) -> bevel::Handle<DropDownPanel<Msg>> {
        let mut form = ui.form().caption("Tools").size(420, 300);
        let button = form.add(
            DropDownPanel::new("Shape")
                .with_panel_size(160, 90)
                .on_click(Msg::PanelClick)
                .bounds(12, 12, 96, 23),
        );
        form.ui()[button].draw(|d| {
            d.fill_rect(Rect::new(0, 0, 160, 90), Color::rgb(0xf0f0f0));
            d.rectangle(
                Rect::new(8, 8, 32, 32),
                Color::rgb(0x404040),
                Color::rgb(0x90c0f0),
            );
            d.text(Point::new(48, 16), "Square", Color::rgb(0x202020));
        });
        button
    }
    // ANCHOR_END: dropdown-panel
}

#[cfg(target_arch = "wasm32")]
mod web {
    use bevel::{Application, Ui};
    use wasm_bindgen::JsCast;

    struct App;

    impl Application for App {
        type Message = ();

        fn init(_ui: &mut Ui<()>) -> Self {
            App
        }

        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    // ANCHOR: web-run-in
    fn main() {
        let element = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("app"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
            .expect("the page has a #app element");
        if let Err(error) = bevel::run_in::<App>(element) {
            web_sys::console::error_1(&format!("{error}").into());
        }
    }
    // ANCHOR_END: web-run-in
}

fn main() {}
