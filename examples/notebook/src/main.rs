//! Bevel Notebook: a SysEdit-style MDI text editor built on bevel's [`MdiHost`].
//!
//! Four documents open cascaded at startup. The children are real framed windows using the
//! active theme's caption art; they cascade, tile, minimize to icon-title bars and maximize
//! into the menu bar exactly as Win32 MDI children do. Every caption, glyph and sample text is
//! original.

mod glyphs;

use bevel::{
    Align, Application, BorderStyle, Button, DroppedFile, Font, FormId, Handle, Label, ListBox,
    MdiChild, MdiHost, MdiWindowId, MdiWindowState, Memo, Menu, MenuBarButton, MenuBarButtonKind,
    MenuItem, MessageButtons, MessageIcon, ModalResult, Rect, ScrollBars, Shortcut, StatusBar,
    StatusPanel, ToolBar, ToolButton, Ui,
};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
/// The client size the window asks for, as in the harness.
pub const CLIENT_SIZE: (i32, i32) = (940, 600);
/// The frame the harness opens (client plus the Classic frame and menu).
pub const WINDOW_SIZE: (u32, u32) = (960, 630);

const STATUS_READY: usize = 0;
const STATUS_DOCUMENTS: usize = 2;

/// Four starter documents, in the order they are opened and listed in the Window menu.
const STARTER: [(&str, &str); 4] = [
    (
        "Untitled1",
        "Bevel Notebook\r\n\
         ==============\r\n\r\n\
         This is an MDI text editor in the spirit of the system editors that shipped with\r\n\
         2002-era desktops. The four documents open cascaded.\r\n\r\n\
         Try the Window menu:\r\n\r\n\
         * Cascade\r\n\
         * Tile Horizontally\r\n\
         * Tile Vertically\r\n\
         * Arrange Icons\r\n\r\n\
         Drag a child by its caption or resize it from an edge. Double-click a caption to\r\n\
         maximize it; while maximized its icon and buttons sit in the menu bar.\r\n",
    ),
    (
        "Untitled2",
        "Keyboard\r\n\
         ========\r\n\r\n\
         Ctrl+F6        Next window\r\n\
         Ctrl+Shift+F6  Previous window\r\n\
         Ctrl+F4        Close the active window\r\n\
         Ctrl+N         New document\r\n\
         Ctrl+O         Open a fake file\r\n\
         Ctrl+S         Save (this sample keeps text in memory)\r\n",
    ),
    (
        "Untitled3",
        "Window geometry, as Win32 arranges it\r\n\
         ======================================\r\n\r\n\
         Cascade offsets every child by one caption plus frame, with each window about\r\n\
         three quarters of the client. Tile divides the client into a nearly square grid:\r\n\
         columns for Tile Vertically, rows for Tile Horizontally.\r\n\r\n\
         Minimized children are 160 pixel icon-title bars along the bottom; Arrange Icons\r\n\
         lays them out left to right.\r\n",
    ),
    (
        "Untitled4",
        "About this sample\r\n\
         =================\r\n\r\n\
         Bevel Notebook is MIT-licensed, like bevel itself. It ships no font data: the\r\n\
         native build loads the strikes in crates/bevel-fonts/fonts and the browser build embeds them.\r\n\r\n\
         Every pixel in the child frames comes from the active theme's parts, so Classic,\r\n\
         XP Luna and Vista Basic each draw their own caption, border and buttons.\r\n",
    ),
];

/// A document opened in the fake file dialog.
const FILES: [(&str, &str); 3] = [
    (
        "Welcome.txt",
        "Welcome to Bevel Notebook.\r\n\r\nThis text came from a made-up file list; no file system is involved.\r\n",
    ),
    (
        "Ideas.txt",
        "Ideas for the next version\r\n\r\n- Word wrap\r\n- A real file system\r\n- Recently used files\r\n",
    ),
    (
        "Readme.md",
        "# Bevel Notebook\r\n\r\nAn MDI editor sample. Open a second copy if you like.\r\n",
    ),
];

#[derive(Debug, Clone)]
pub enum Msg {
    New,
    Open,
    OpenDone(ModalResult),
    FilesDropped(Vec<DroppedFile>),
    CloseDocument,
    Save,
    Exit,
    SelectAll,
    Cut,
    Copy,
    Paste,
    Cascade,
    TileHorizontal,
    TileVertical,
    ArrangeIcons,
    SelectWindow(MdiWindowId),
    CloseWindow(MdiWindowId),
    ActivateWindow(MdiWindowId),
    StateChanged(MdiWindowId, MdiWindowState),
    BoundsChanged(MdiWindowId, Rect),
    MoreWindows,
    MoreWindowsDone(ModalResult),
    MinimizeActive,
    RestoreActive,
    CloseActive,
    About,
    AboutClosed,
    Ignore,
}

pub struct Document {
    pub id: MdiWindowId,
    pub child: Handle<MdiChild>,
    pub memo: Handle<Memo<Msg>>,
}

struct OpenDialog {
    list: Handle<ListBox<Msg>>,
}

struct MoreDialog {
    list: Handle<ListBox<Msg>>,
    order: Vec<MdiWindowId>,
}

/// The themes the sample can wear. The app has no View menu; tests switch themes directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Classic,
    Xp,
    Vista,
}

impl ThemeChoice {
    pub fn build(self) -> bevel::Theme {
        match self {
            ThemeChoice::Classic => bevel::Theme::classic(),
            ThemeChoice::Xp => bevel::Theme::try_xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => {
                bevel::Theme::try_vista().expect("the embedded Vista theme loads")
            }
        }
    }
}

pub struct Notebook {
    pub main: FormId,
    pub host: Handle<MdiHost<Msg>>,
    pub status: Handle<StatusBar<Msg>>,
    pub toolbar: Handle<ToolBar<Msg>>,
    pub docs: Vec<Document>,
    next_document: usize,
    open: Option<OpenDialog>,
    more: Option<MoreDialog>,
}

impl Application for Notebook {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        // The browser test asks for ?noblink so the blinking caret cannot make its
        // screenshots flaky; the caret then stays visible.
        #[cfg(target_arch = "wasm32")]
        if web_sys::window()
            .and_then(|window| window.location().search().ok())
            .is_some_and(|search| search.contains("noblink"))
        {
            ui.set_caret_blink(false);
        }
        let missing = theme_fonts::register(ui);
        if !missing.is_empty() {
            log::warn!(
                "theme fonts not found ({}); falling back to MS Sans Serif",
                missing.join(", ")
            );
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());

        let mut form = ui
            .form()
            .caption("Bevel Notebook")
            .icon(app_icons::notebook())
            .size(CLIENT_SIZE.0, CLIENT_SIZE.1)
            .menu(main_menu(Vec::new()))
            .on_close(Msg::Exit);
        let main = form.id();
        let toolbar = form.add(
            ToolBar::new()
                .with_images(glyphs::images())
                .button(
                    ToolButton::new("New")
                        .image(glyphs::icon::NEW)
                        .hint("New document")
                        .on_click(Msg::New),
                )
                .button(
                    ToolButton::new("Open")
                        .image(glyphs::icon::OPEN)
                        .hint("Open a file")
                        .on_click(Msg::Open),
                )
                .button(
                    ToolButton::new("Save")
                        .image(glyphs::icon::SAVE)
                        .hint("Save the active document")
                        .on_click(Msg::Save),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Cut")
                        .image(glyphs::icon::CUT)
                        .hint("Cut the selection")
                        .on_click(Msg::Cut),
                )
                .button(
                    ToolButton::new("Copy")
                        .image(glyphs::icon::COPY)
                        .hint("Copy the selection")
                        .on_click(Msg::Copy),
                )
                .button(
                    ToolButton::new("Paste")
                        .image(glyphs::icon::PASTE)
                        .hint("Paste")
                        .on_click(Msg::Paste),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Cascade")
                        .image(glyphs::icon::CASCADE)
                        .hint("Cascade windows")
                        .on_click(Msg::Cascade),
                )
                .button(
                    ToolButton::new("Tile Horizontal")
                        .image(glyphs::icon::TILE_HORIZONTAL)
                        .hint("Tile windows horizontally")
                        .on_click(Msg::TileHorizontal),
                )
                .button(
                    ToolButton::new("Tile Vertical")
                        .image(glyphs::icon::TILE_VERTICAL)
                        .hint("Tile windows vertically")
                        .on_click(Msg::TileVertical),
                ),
        );
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("Ln 1, Col 1").width(120))
                .panel(StatusPanel::new("4 windows").width(110)),
        );
        let host = form.add(
            MdiHost::new()
                .align(Align::Client)
                .on_activate(Msg::ActivateWindow)
                .on_close(Msg::CloseWindow)
                .on_state_changed(Msg::StateChanged)
                .on_bounds_changed(Msg::BoundsChanged),
        );

        let mut app = Notebook {
            main,
            host,
            status,
            toolbar,
            docs: Vec::new(),
            next_document: STARTER.len() + 1,
            open: None,
            more: None,
        };
        for (title, text) in STARTER {
            app.add_document(ui, title, text);
        }
        ui[host].cascade();
        app.refresh(ui);
        app
    }

    fn update(&mut self, msg: Msg, ui: &mut Ui<Msg>) {
        match msg {
            Msg::New => {
                let title = format!("Untitled{}", self.next_document);
                self.next_document += 1;
                if let Some(id) = self.add_document(ui, &title, "") {
                    ui.mdi_activate(self.host, id);
                }
            }
            Msg::Open => self.show_open_dialog(ui),
            Msg::FilesDropped(files) => {
                let mut last = None;
                for file in files {
                    let text = if file.bytes.is_some() {
                        file.text()
                    } else {
                        file.path
                            .as_ref()
                            .and_then(|path| std::fs::read_to_string(path).ok())
                    };
                    let Some(text) = text else {
                        ui.message_dialog(
                            self.main,
                            &format!("Cannot open {} as text.", file.name),
                            "Bevel Notebook",
                            MessageIcon::Error,
                            MessageButtons::Ok,
                            |_| Msg::Ignore,
                        );
                        continue;
                    };
                    last = self.add_document(ui, &file.name, &text);
                }
                if let Some(id) = last {
                    ui.mdi_activate(self.host, id);
                }
                self.refresh(ui);
            }
            Msg::OpenDone(result) => {
                let Some(dialog) = self.open.take() else {
                    return;
                };
                if result == ModalResult::Ok
                    && let Some(index) = ui.get(dialog.list).and_then(|list| list.selected())
                    && let Some((title, text)) = FILES.get(index)
                {
                    self.add_document(ui, title, text);
                }
            }
            Msg::CloseDocument => {
                if let Some(id) = ui[self.host].active_window() {
                    self.close_document(ui, id);
                }
            }
            Msg::Save => {
                if let Some(doc) = self.active_document(ui) {
                    let title = ui[doc.child].caption().to_owned();
                    ui[self.status].set_text(STATUS_READY, format!("Saved {title}"));
                    return;
                }
            }
            Msg::Exit => {
                ui.close(self.main);
                return;
            }
            Msg::SelectAll => {
                if let Some(doc) = self.active_document(ui) {
                    ui.focus(doc.memo);
                    ui[doc.memo].select_all();
                }
            }
            Msg::Cut => self.cut_memo(ui),
            Msg::Copy => self.copy_memo(ui),
            Msg::Paste => self.paste_memo(ui),
            Msg::Cascade => {
                ui[self.host].cascade();
            }
            Msg::TileHorizontal => {
                ui[self.host].tile_horizontal();
            }
            Msg::TileVertical => {
                ui[self.host].tile_vertical();
            }
            Msg::ArrangeIcons => {
                ui[self.host].arrange_icons();
            }
            Msg::SelectWindow(id) => {
                ui.mdi_activate(self.host, id);
            }
            Msg::CloseWindow(id) => self.close_document(ui, id),
            Msg::ActivateWindow(_) | Msg::StateChanged(..) | Msg::BoundsChanged(..) => {}
            Msg::MoreWindows => self.show_more_dialog(ui),
            Msg::MoreWindowsDone(result) => {
                let Some(dialog) = self.more.take() else {
                    return;
                };
                if result == ModalResult::Ok
                    && let Some(index) = ui.get(dialog.list).and_then(|list| list.selected())
                    && let Some(id) = dialog.order.get(index).copied()
                {
                    ui.mdi_activate(self.host, id);
                }
            }
            Msg::MinimizeActive => {
                if let Some(id) = ui[self.host].active_window() {
                    ui.mdi_set_window_state(self.host, id, MdiWindowState::Minimized);
                }
            }
            Msg::RestoreActive => {
                if let Some(id) = ui[self.host].active_window() {
                    ui.mdi_set_window_state(self.host, id, MdiWindowState::Normal);
                }
            }
            Msg::CloseActive => {
                if let Some(id) = ui[self.host].active_window() {
                    self.close_document(ui, id);
                }
            }
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Bevel Notebook\n\nAn MDI text editor built on bevel's MdiHost.",
                    "About Bevel Notebook",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::AboutClosed,
                );
            }
            Msg::AboutClosed | Msg::Ignore => {}
        }
        self.refresh(ui);
    }
}

impl Notebook {
    fn active_document(&self, ui: &Ui<Msg>) -> Option<&Document> {
        let active = ui[self.host].active_window()?;
        self.docs.iter().find(|doc| doc.id == active)
    }

    /// Puts the active memo's selection on the system clipboard.
    fn copy_memo(&mut self, ui: &mut Ui<Msg>) {
        let Some(memo) = self.active_document(ui).map(|doc| doc.memo) else {
            return;
        };
        let selected = ui[memo].selected_text();
        if !selected.is_empty() {
            ui.set_clipboard_text(selected);
        }
    }

    /// Copies the active memo's selection to the system clipboard and deletes it.
    fn cut_memo(&mut self, ui: &mut Ui<Msg>) {
        let Some(memo) = self.active_document(ui).map(|doc| doc.memo) else {
            return;
        };
        let selected = ui[memo].selected_text();
        if selected.is_empty() {
            return;
        }
        ui.set_clipboard_text(selected);
        let text = ui[memo].text().to_owned();
        let (start, end) = ui[memo].selection();
        let chars: Vec<char> = text.chars().collect();
        let mut kept: String = chars[..start].iter().collect();
        kept.extend(chars[end..].iter());
        ui[memo].set_text(kept);
        ui[memo].set_selection(start, start);
        ui.focus(memo);
    }

    /// Reads the system clipboard into the active memo at its caret, through the widget's
    /// own paste path (so the platform's asynchronous clipboard is used).
    fn paste_memo(&mut self, ui: &mut Ui<Msg>) {
        let Some(memo) = self.active_document(ui).map(|doc| doc.memo) else {
            return;
        };
        ui.focus(memo);
        ui.paste_into(memo);
    }

    fn add_document(&mut self, ui: &mut Ui<Msg>, title: &str, text: &str) -> Option<MdiWindowId> {
        let (child, memo) = ui.mdi_add(
            self.host,
            MdiChild::new(title),
            Memo::new(text)
                .with_scroll_bars(ScrollBars::Both)
                .on_files_dropped(|files| Some(Msg::FilesDropped(files.to_vec()))),
        );
        let id = ui.mdi_windows(self.host).last()?.id;
        self.docs.push(Document { id, child, memo });
        Some(id)
    }

    fn close_document(&mut self, ui: &mut Ui<Msg>, id: MdiWindowId) {
        if !self.docs.iter().any(|doc| doc.id == id) {
            return;
        }
        ui.mdi_close(self.host, id);
        self.docs.retain(|doc| doc.id != id);
        ui[self.status].set_text(STATUS_READY, "Ready".to_owned());
    }

    /// Rebuilds the Window menu, the parent caption, the menu-bar MDI controls and the
    /// status bar from the host's current state. Programmatic changes make no messages; this
    /// is the app reflecting them.
    fn refresh(&mut self, ui: &mut Ui<Msg>) {
        let windows = ui.mdi_windows(self.host);
        let active = windows.iter().find(|window| window.active).cloned();
        let menu_items = ui[self.host].window_menu_items(Msg::SelectWindow, Some(Msg::MoreWindows));
        ui.set_menu(self.main, Some(main_menu(menu_items)));
        let (caption, icon, buttons) = match &active {
            Some(window) if window.state == MdiWindowState::Maximized => {
                let icon = self
                    .docs
                    .iter()
                    .find(|doc| doc.id == window.id)
                    .map(|doc| ui[doc.child].icon().clone());
                (
                    format!("Bevel Notebook - [{}]", window.caption),
                    icon,
                    vec![
                        MenuBarButton::new(MenuBarButtonKind::Minimize, Msg::MinimizeActive),
                        MenuBarButton::new(MenuBarButtonKind::Restore, Msg::RestoreActive),
                        MenuBarButton::new(MenuBarButtonKind::Close, Msg::CloseActive),
                    ],
                )
            }
            _ => ("Bevel Notebook".to_owned(), None, Vec::new()),
        };
        ui.set_caption(self.main, caption);
        ui.set_menu_bar_icon(self.main, icon);
        ui.set_menu_bar_buttons(self.main, buttons);
        let count = windows.len();
        let state = match active.as_ref().map(|window| window.state) {
            Some(MdiWindowState::Maximized) => "Maximized",
            Some(MdiWindowState::Minimized) => "Minimized",
            _ => "Ready",
        };
        ui[self.status].set_text(STATUS_READY, state);
        ui[self.status].set_text(
            STATUS_DOCUMENTS,
            match count {
                1 => "1 window".to_owned(),
                count => format!("{count} windows"),
            },
        );
    }

    fn show_open_dialog(&mut self, ui: &mut Ui<Msg>) {
        let mut form = ui
            .form()
            .caption("Open")
            .size(360, 250)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::OpenDone);
        form.add(Label::new("&File name:").bounds(10, 10, 120, 14));
        let list = form.add(
            ListBox::new()
                .items(FILES.iter().map(|(name, _)| *name))
                .with_selected(0)
                .bounds(10, 28, 330, 150),
        );
        form.add(
            Button::new("&Open")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(185, 196, 75, 23),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(270, 196, 75, 23),
        );
        self.open = Some(OpenDialog { list });
    }

    fn show_more_dialog(&mut self, ui: &mut Ui<Msg>) {
        let windows = ui.mdi_windows(self.host);
        let order: Vec<MdiWindowId> = windows.iter().map(|window| window.id).collect();
        let active = windows.iter().position(|window| window.active);
        let mut form = ui
            .form()
            .caption("More Windows")
            .size(320, 300)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::MoreWindowsDone);
        form.add(Label::new("Select a &window:").bounds(10, 10, 140, 14));
        let mut list = ListBox::new()
            .items(windows.iter().map(|window| window.caption.clone()))
            .bounds(10, 28, 290, 200);
        if let Some(active) = active {
            list = list.with_selected(active);
        }
        let list = form.add(list);
        form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(140, 242, 75, 23),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(225, 242, 75, 23),
        );
        self.more = Some(MoreDialog { list, order });
    }
}

/// The File, Edit, Window and Help menus. `window_items` comes from the host's window-list
/// helper (or is empty while the form is being built).
fn main_menu(window_items: Vec<MenuItem<Msg>>) -> Menu<Msg> {
    let mut window = Menu::new()
        .item(MenuItem::new("&Cascade").on_click(Msg::Cascade))
        .item(MenuItem::new("Tile &Horizontally").on_click(Msg::TileHorizontal))
        .item(MenuItem::new("Tile &Vertically").on_click(Msg::TileVertical))
        .item(MenuItem::new("&Arrange Icons").on_click(Msg::ArrangeIcons));
    for item in window_items {
        window = window.item(item);
    }
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New")
                        .with_shortcut(Shortcut::ctrl('N'))
                        .on_click(Msg::New),
                )
                .item(
                    MenuItem::new("&Open...")
                        .with_shortcut(Shortcut::ctrl('O'))
                        .on_click(Msg::Open),
                )
                .separator()
                .item(
                    MenuItem::new("&Close")
                        .enabled(true)
                        .on_click(Msg::CloseDocument),
                )
                .item(
                    MenuItem::new("&Save")
                        .with_shortcut(Shortcut::ctrl('S'))
                        .on_click(Msg::Save),
                )
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(MenuItem::new("&Undo").enabled(false))
                .separator()
                .item(
                    MenuItem::new("Cu&t")
                        .with_shortcut(Shortcut::ctrl('X'))
                        .on_click(Msg::Cut),
                )
                .item(
                    MenuItem::new("&Copy")
                        .with_shortcut(Shortcut::ctrl('C'))
                        .on_click(Msg::Copy),
                )
                .item(
                    MenuItem::new("&Paste")
                        .with_shortcut(Shortcut::ctrl('V'))
                        .on_click(Msg::Paste),
                )
                .separator()
                .item(
                    MenuItem::new("Select &All")
                        .with_shortcut(Shortcut::ctrl('A'))
                        .on_click(Msg::SelectAll),
                ),
        )
        .submenu("&Window", window)
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Bevel Notebook...").on_click(Msg::About)),
        )
}

#[cfg(not(target_arch = "wasm32"))]
mod theme_fonts {
    use std::path::PathBuf;

    use bevel::Font;

    pub const FAMILIES: [(&str, &str); 4] = [
        ("bevel XP Sans", "bevel-xp-sans.bvf"),
        ("bevel UI Sans", "bevel-ui-sans.bvf"),
        ("bevel Vista UI Sans", "bevel-vista-sans.bvf"),
        ("bevel Caption Sans", "bevel-caption-sans.bvf"),
    ];

    fn candidates(file: &str) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Some(dir) = std::env::var_os("BEVEL_FONTS") {
            dirs.push(PathBuf::from(dir));
        }
        dirs.push(PathBuf::from("crates/bevel-fonts/fonts"));
        dirs.push(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/bevel-fonts/fonts"
        )));
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            dirs.push(dir.join("crates/bevel-fonts/fonts"));
            dirs.push(dir.join("fonts"));
        }
        dirs.into_iter().map(|dir| dir.join(file)).collect()
    }

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for (family, file) in FAMILIES {
            let font = candidates(file).into_iter().find_map(|path| {
                let bytes = std::fs::read(path).ok()?;
                Font::from_bytes(&bytes).ok()
            });
            match font {
                Some(font) => ui.set_theme_font(family, font),
                None => missing.push(family),
            }
        }
        missing
    }
}

#[cfg(target_arch = "wasm32")]
mod theme_fonts {
    use bevel::Font;

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let families = [
            (
                "bevel XP Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf")[..],
            ),
            (
                "bevel UI Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf")[..],
            ),
            (
                "bevel Vista UI Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf")[..],
            ),
            (
                "bevel Caption Sans",
                &include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf")[..],
            ),
        ];
        for (family, bytes) in families {
            if let Ok(font) = Font::from_bytes(bytes) {
                ui.set_theme_font(family, font);
            }
        }
        Vec::new()
    }
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_NOTEBOOK_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_NOTEBOOK_THEME")
        && let Some(theme) = theme_named(&name)
    {
        return theme;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        for arg in std::env::args().skip(1) {
            if let Some(name) = arg.strip_prefix("--theme=")
                && let Some(theme) = theme_named(name)
            {
                return theme;
            }
        }
    }
    ThemeChoice::Classic
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<Notebook>()
}

/// Sends `log` output to the browser console.
#[cfg(target_arch = "wasm32")]
struct ConsoleLogger;

#[cfg(target_arch = "wasm32")]
impl log::Log for ConsoleLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let text = format!("{}: {}", record.target(), record.args()).into();
        match record.level() {
            log::Level::Error => web_sys::console::error_1(&text),
            log::Level::Warn => web_sys::console::warn_1(&text),
            _ => web_sys::console::log_1(&text),
        }
    }

    fn flush(&self) {}
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    static LOGGER: ConsoleLogger = ConsoleLogger;
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }

    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Notebook>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
