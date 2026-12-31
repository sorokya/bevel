//! An original file-browser-style demo of bevel's app widgets: a menu bar with submenus,
//! shortcuts and check marks, a toolbar with images and a drop-down button, an address
//! combo box, a folder tree beside a report-mode list view with a splitter between them, a
//! status bar, a context menu, message boxes, a Properties dialog and an Options dialog with
//! a page control and a scroll box.
//!
//! The files are made up ([`fs::Fs::demo`]) so the app behaves the same everywhere,
//! including the browser. `D:\Logs` holds 100 000 files, listed as virtual rows.

mod fs;

use bevel::{
    Align, Alignment, Application, Bevel, BorderStyle, Button, CheckBox, Column, ComboBox,
    ComboStyle, DropPosition, Edit, Font, FormId, Handle, Image, ImageList, ImageView, Key, Label,
    ListBox, ListGroup, ListItem, ListView, ListViewDrag, Menu, MenuItem, MessageButtons,
    MessageIcon, ModalResult, Modifiers, NodeId, PageControl, Panel, Point, ScrollBox, Shortcut,
    Splitter, StatusBar, StatusPanel, TabSheet, Theme, ToolBar, ToolButton, TreeNode, TreeView, Ui,
};
use fs::{Fs, Id, Kind};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const ICONS: &[u8] = include_bytes!("../../../assets/icons/icons16.bmp");

/// The themes the explorer can wear. Classic is the default, so its first frame is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Classic,
    Xp,
    Vista,
}

impl ThemeChoice {
    pub fn name(self) -> &'static str {
        match self {
            ThemeChoice::Classic => "Classic",
            ThemeChoice::Xp => "XP",
            ThemeChoice::Vista => "Vista",
        }
    }

    fn build(self) -> Theme {
        match self {
            ThemeChoice::Classic => Theme::classic(),
            ThemeChoice::Xp => Theme::xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => Theme::vista().expect("the embedded Vista theme loads"),
        }
    }
}

/// Theme faces are not part of the MIT `bevel` crate (`assets/fonts/README.md`). Native builds
/// read them from `crates/bevel-fonts/fonts` (the current directory, the workspace source tree, or beside
/// the executable); the browser embeds them because it has no file system.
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

    const XP: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf");
    const UI: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf");
    const VISTA: &[u8] = include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf");
    const CAPTION: &[u8] =
        include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf");

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        for (family, bytes) in [
            ("bevel XP Sans", XP),
            ("bevel UI Sans", UI),
            ("bevel Vista UI Sans", VISTA),
            ("bevel Caption Sans", CAPTION),
        ] {
            ui.set_theme_font(
                family,
                Font::from_bytes(bytes).expect("the bundled strike is valid"),
            );
        }
        Vec::new()
    }
}

/// Indices in icons16.bmp.
mod icon {
    pub const FOLDER: usize = 0;
    pub const FOLDER_OPEN: usize = 1;
    pub const DOCUMENT: usize = 2;
    pub const APPLICATION: usize = 3;
    pub const DRIVE: usize = 4;
    pub const COMPUTER: usize = 5;
    pub const UP: usize = 6;
    pub const BACK: usize = 7;
    pub const FORWARD: usize = 8;
    pub const CUT: usize = 9;
    pub const COPY: usize = 10;
    pub const PASTE: usize = 11;
    pub const DELETE: usize = 12;
    pub const PROPERTIES: usize = 13;
    pub const VIEWS: usize = 14;
    pub const PICTURE: usize = 15;
}

/// Toolbar button indices.
mod tool {
    pub const BACK: usize = 0;
    pub const FORWARD: usize = 1;
    pub const UP: usize = 2;
    pub const CUT: usize = 4;
    pub const COPY: usize = 5;
    pub const PASTE: usize = 6;
    pub const DELETE: usize = 7;
    pub const PROPERTIES: usize = 9;
}

/// The list's columns.
const COLUMNS: [&str; 4] = ["Name", "Size", "Type", "Modified"];

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    TreeSelect(Option<NodeId>),
    TreeExpand(NodeId),
    ListChange,
    Open(usize),
    OpenSelected,
    ColumnClick(usize),
    SortBy(usize),
    Address(Option<usize>),
    Back,
    Forward,
    Up,
    Cut,
    Copy,
    Paste,
    Delete,
    NewFolder,
    SelectAll,
    Properties,
    Refresh,
    TreeDrop(NodeId, Vec<usize>, DropPosition),
    ToggleToolbar,
    ToggleStatusBar,
    Theme(ThemeChoice),
    Options,
    About,
    Exit,
    ContextMenu(Point),
    DeleteAnswer(Vec<Id>, ModalResult),
    PropertiesDone(ModalResult),
    PropertiesApply,
    OptionsDone(ModalResult),
    OptionsApply,
    Ignore,
}

/// The Properties dialog's widgets.
struct Properties {
    form: FormId,
    entry: Id,
    name: Handle<Edit<Msg>>,
    read_only: Handle<CheckBox<Msg>>,
    hidden: Handle<CheckBox<Msg>>,
}

/// The Options dialog's widgets.
struct Options {
    form: FormId,
    show_hidden: Handle<CheckBox<Msg>>,
    row_select: Handle<CheckBox<Msg>>,
    grid_status: Handle<CheckBox<Msg>>,
    pages: Handle<PageControl<Msg>>,
}

pub struct Explorer {
    fs: Fs,
    main: FormId,
    toolbar: Handle<ToolBar<Msg>>,
    address_bar: Handle<Panel>,
    address: Handle<ComboBox<Msg>>,
    tree: Handle<TreeView<Msg>>,
    list: Handle<ListView<Msg>>,
    status: Handle<StatusBar<Msg>>,
    current: Id,
    /// The entries the list shows, in row order (empty for a generated folder).
    rows: Vec<Id>,
    back: Vec<Id>,
    forward: Vec<Id>,
    /// The address box's list: My Computer, the drives and the way to the current folder.
    addresses: Vec<Id>,
    /// Cut or copied entries; `true` for cut.
    clipboard: Option<(Vec<Id>, bool)>,
    /// The sort column and whether it's descending.
    sort: (usize, bool),
    show_hidden: bool,
    theme: ThemeChoice,
    properties: Option<Properties>,
    options: Option<Options>,
}

fn icons() -> ImageList {
    let strip = Image::from_bmp(ICONS)
        .expect("the bundled icons are a valid BMP")
        .with_auto_color_key();
    let mut list = ImageList::new(16, 16);
    list.add_strip(&strip);
    list
}

fn entry_icon(entry: &fs::Entry) -> usize {
    match entry.kind {
        Kind::Computer => icon::COMPUTER,
        Kind::Drive => icon::DRIVE,
        Kind::Folder | Kind::Generated(_) => icon::FOLDER,
        Kind::File => {
            let name = entry.name.to_lowercase();
            if name.ends_with(".exe") {
                icon::APPLICATION
            } else if name.ends_with(".bmp") {
                icon::PICTURE
            } else {
                icon::DOCUMENT
            }
        }
    }
}

fn tree_node(fs: &Fs, id: Id, hidden: bool) -> TreeNode {
    let entry = fs.get(id);
    let image = entry_icon(entry);
    let selected = if image == icon::FOLDER {
        icon::FOLDER_OPEN
    } else {
        image
    };
    TreeNode::new(entry.name.clone())
        .key(id.to_string())
        .image(image)
        .selected_image(selected)
        .has_children(!fs.subfolders(id, hidden).is_empty() || matches!(entry.kind, Kind::Drive))
}

fn main_menu() -> Menu<Msg> {
    let arrange = Menu::new()
        .item(
            MenuItem::new("by &Name")
                .radio(true)
                .checked(true)
                .on_click(Msg::SortBy(0)),
        )
        .item(
            MenuItem::new("by &Type")
                .radio(true)
                .on_click(Msg::SortBy(2)),
        )
        .item(
            MenuItem::new("by &Size")
                .radio(true)
                .on_click(Msg::SortBy(1)),
        )
        .item(
            MenuItem::new("by &Date")
                .radio(true)
                .on_click(Msg::SortBy(3)),
        );
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&Open")
                        .default(true)
                        .on_click(Msg::OpenSelected),
                )
                .separator()
                .submenu(
                    "Ne&w",
                    Menu::new().item(MenuItem::new("&Folder").on_click(Msg::NewFolder)),
                )
                .separator()
                .item(
                    MenuItem::new("&Delete")
                        .shortcut(Shortcut::key(Key::Delete))
                        .on_click(Msg::Delete),
                )
                .item(
                    MenuItem::new("P&roperties")
                        .shortcut(Shortcut::new(Key::Enter, Modifiers::ALT))
                        .on_click(Msg::Properties),
                )
                .separator()
                .item(MenuItem::new("&Close").on_click(Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(
                    MenuItem::new("Cu&t")
                        .shortcut(Shortcut::ctrl('x'))
                        .on_click(Msg::Cut),
                )
                .item(
                    MenuItem::new("&Copy")
                        .shortcut(Shortcut::ctrl('c'))
                        .on_click(Msg::Copy),
                )
                .item(
                    MenuItem::new("&Paste")
                        .shortcut(Shortcut::ctrl('v'))
                        .on_click(Msg::Paste),
                )
                .separator()
                .item(
                    MenuItem::new("Select &All")
                        .shortcut(Shortcut::ctrl('a'))
                        .on_click(Msg::SelectAll),
                ),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(
                    MenuItem::new("&Toolbar")
                        .checked(true)
                        .on_click(Msg::ToggleToolbar),
                )
                .item(
                    MenuItem::new("Status &Bar")
                        .checked(true)
                        .on_click(Msg::ToggleStatusBar),
                )
                .separator()
                .submenu("Arrange &Icons", arrange)
                .separator()
                .item(
                    MenuItem::new("&Refresh")
                        .shortcut(Shortcut::key(Key::F(5)))
                        .on_click(Msg::Refresh),
                )
                .item(MenuItem::new("&Options...").on_click(Msg::Options))
                .separator()
                .submenu(
                    "&Theme",
                    Menu::new()
                        .item(
                            MenuItem::new("&Classic")
                                .radio(true)
                                .checked(true)
                                .on_click(Msg::Theme(ThemeChoice::Classic)),
                        )
                        .item(
                            MenuItem::new("&XP")
                                .radio(true)
                                .on_click(Msg::Theme(ThemeChoice::Xp)),
                        )
                        .item(
                            MenuItem::new("&Vista")
                                .radio(true)
                                .on_click(Msg::Theme(ThemeChoice::Vista)),
                        ),
                ),
        )
        .submenu(
            "&Go",
            Menu::new()
                .item(MenuItem::new("&Back").on_click(Msg::Back))
                .item(MenuItem::new("&Forward").on_click(Msg::Forward))
                .item(
                    MenuItem::new("&Up One Level")
                        .shortcut(Shortcut::key(Key::Backspace))
                        .on_click(Msg::Up),
                ),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Explorer").on_click(Msg::About)),
        )
}

impl Application for Explorer {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let missing_fonts = theme_fonts::register(ui);
        if !missing_fonts.is_empty() {
            log::warn!(
                "theme fonts not found ({}); falling back to MS Sans Serif (crates/bevel-fonts/fonts)",
                missing_fonts.join(", ")
            );
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());
        let fs = Fs::demo();
        let images = icons();
        let sort_menu = Menu::new()
            .item(MenuItem::new("by &Name").on_click(Msg::SortBy(0)))
            .item(MenuItem::new("by &Size").on_click(Msg::SortBy(1)))
            .item(MenuItem::new("by &Type").on_click(Msg::SortBy(2)))
            .item(MenuItem::new("by &Date").on_click(Msg::SortBy(3)));

        let mut form = ui
            .form()
            .caption("Exploring - My Computer")
            .icon(app_icons::explorer())
            .size(640, 460)
            .menu(main_menu())
            .on_context_menu(Msg::ContextMenu)
            .on_close(Msg::Exit);
        let main = form.id();
        let toolbar = form.add(
            ToolBar::new()
                .images(images.clone())
                .flat(true)
                .button(
                    ToolButton::new("Back")
                        .image(icon::BACK)
                        .on_click(|| Msg::Back),
                )
                .button(
                    ToolButton::new("Forward")
                        .image(icon::FORWARD)
                        .on_click(|| Msg::Forward),
                )
                .button(ToolButton::new("Up").image(icon::UP).on_click(|| Msg::Up))
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Cut")
                        .image(icon::CUT)
                        .on_click(|| Msg::Cut),
                )
                .button(
                    ToolButton::new("Copy")
                        .image(icon::COPY)
                        .on_click(|| Msg::Copy),
                )
                .button(
                    ToolButton::new("Paste")
                        .image(icon::PASTE)
                        .on_click(|| Msg::Paste),
                )
                .button(
                    ToolButton::new("Delete")
                        .image(icon::DELETE)
                        .on_click(|| Msg::Delete),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Properties")
                        .image(icon::PROPERTIES)
                        .on_click(|| Msg::Properties),
                )
                .button(ToolButton::drop_down("Views", sort_menu).image(icon::VIEWS)),
        );
        let address_bar = form.add(
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 100, 26)
                .bevel_outer(Bevel::None),
        );
        form.add_to(address_bar, Label::new("A&ddress").bounds(6, 7, 40, 13));
        let address = form.add_to(
            address_bar,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .bounds(52, 3, 572, 21)
                .anchors(bevel::Anchors::LEFT | bevel::Anchors::TOP | bevel::Anchors::RIGHT)
                .on_change(Msg::Address),
        );
        form.add_to(
            address_bar,
            Button::new("Go")
                .bounds(628, 3, 40, 21)
                .anchors(bevel::Anchors::TOP | bevel::Anchors::RIGHT)
                .on_click(Msg::Refresh),
        );
        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("").width(180))
                .panel(StatusPanel::new("").width(120))
                .panel(StatusPanel::new("My Computer")),
        );
        let tree = form.add(
            TreeView::new()
                .images(images.clone())
                .hide_selection(false)
                .align(Align::Left)
                .bounds(0, 0, 180, 100)
                .on_change(Msg::TreeSelect)
                .on_expand(Msg::TreeExpand)
                .on_drop(|data, node, position| {
                    let rows = data.downcast_ref::<ListViewDrag>()?.rows.clone();
                    Some(Msg::TreeDrop(node, rows, position))
                }),
        );
        form.add(Splitter::new());
        let mut list_view = ListView::new()
            .images(images)
            .align(Align::Client)
            .multi_select(true)
            .draggable(true)
            .on_change(|_| Msg::ListChange)
            .on_activate(Msg::Open)
            .on_column_click(Msg::ColumnClick);
        for (i, caption) in COLUMNS.iter().enumerate() {
            let column = Column::new(*caption).width([170, 70, 130, 110][i]);
            list_view = list_view.column(if i == 1 {
                column.alignment(Alignment::Right)
            } else {
                column
            });
        }
        let list = form.add(list_view);

        let mut app = Explorer {
            fs,
            main,
            toolbar,
            address_bar,
            address,
            tree,
            list,
            status,
            current: Fs::ROOT,
            rows: Vec::new(),
            back: Vec::new(),
            forward: Vec::new(),
            addresses: Vec::new(),
            clipboard: None,
            sort: (0, false),
            show_hidden: false,
            theme,
            properties: None,
            options: None,
        };
        let root = tree_node(&app.fs, Fs::ROOT, false);
        ui[tree].add_root(root);
        // Open on C:\ like Explorer opens on the system drive.
        let c = app.fs.drive('C').expect("the demo has a C: drive");
        app.navigate(ui, c, false);
        // Explorer opens with the starting drive expanded.
        if let Some(node) = ui[tree].selection() {
            app.load_children(ui, node);
            ui[tree].expand(node);
        }
        ui.focus(tree);
        if theme != ThemeChoice::Classic {
            app.apply_theme(ui, theme);
        }
        if !missing_fonts.is_empty() {
            ui[status].set_text(1, format!("Fonts missing: {}", missing_fonts.join(", ")));
        }
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        // The OS-level tests (tools/linux-ui) follow the app through these lines.
        log::info!("{message:?}");
        match message {
            Msg::TreeSelect(Some(node)) => {
                if let Some(id) = ui[self.tree].key(node).and_then(|k| k.parse().ok())
                    && id != self.current
                {
                    self.navigate(ui, id, true);
                }
            }
            Msg::TreeSelect(None) => {}
            Msg::TreeExpand(node) => self.load_children(ui, node),
            Msg::ListChange => self.update_status(ui),
            Msg::Open(row) => self.open_row(ui, row),
            Msg::OpenSelected => {
                if let Some(row) = ui[self.list].selection() {
                    self.open_row(ui, row);
                }
            }
            Msg::ColumnClick(column) | Msg::SortBy(column) => {
                // Clicking the sort column again reverses it.
                let descending =
                    matches!(message, Msg::ColumnClick(_)) && self.sort.0 == column && !self.sort.1;
                self.sort = (column, descending);
                self.fill_list(ui);
                if let Some(arrange) = ui
                    .menu_mut(self.main)
                    .and_then(|m| m.items_mut()[2].submenu_mut())
                    .and_then(|view| view.items_mut()[3].submenu_mut())
                {
                    for (i, item) in arrange.items_mut().iter_mut().enumerate() {
                        item.set_checked([0, 2, 1, 3][i] == column);
                    }
                }
            }
            Msg::Address(Some(index)) => {
                if let Some(id) = self.addresses.get(index).copied()
                    && id != self.current
                {
                    self.navigate(ui, id, true);
                }
            }
            Msg::Address(None) => {}
            Msg::Back => {
                if let Some(id) = self.back.pop() {
                    self.forward.push(self.current);
                    self.navigate(ui, id, false);
                }
            }
            Msg::Forward => {
                if let Some(id) = self.forward.pop() {
                    self.back.push(self.current);
                    self.navigate(ui, id, false);
                }
            }
            Msg::Up => {
                if let Some(parent) = self.fs.get(self.current).parent {
                    self.navigate(ui, parent, true);
                }
            }
            Msg::Cut | Msg::Copy => {
                let selected = self.selected(ui);
                if !selected.is_empty() {
                    self.clipboard = Some((selected, message == Msg::Cut));
                    self.update_tools(ui);
                }
            }
            Msg::Paste => self.paste(ui),
            Msg::Delete => {
                let selected = self.selected(ui);
                let text = match selected.as_slice() {
                    [] => return,
                    [one] => format!(
                        "Are you sure you want to delete '{}'?",
                        self.fs.get(*one).name
                    ),
                    many => format!(
                        "Are you sure you want to delete these {} items?",
                        many.len()
                    ),
                };
                let caption = if selected.len() == 1 {
                    "Confirm File Delete"
                } else {
                    "Confirm Multiple File Delete"
                };
                ui.message_box(
                    self.main,
                    &text,
                    caption,
                    MessageIcon::Question,
                    MessageButtons::YesNo,
                    move |result| Msg::DeleteAnswer(selected.clone(), result),
                );
            }
            Msg::DeleteAnswer(ids, ModalResult::Yes) => {
                for id in ids {
                    if self.fs.get(id).read_only {
                        let text = format!(
                            "Cannot delete {}: Access is denied.\n\nThe file is read-only.",
                            self.fs.get(id).name
                        );
                        ui.message_box(
                            self.main,
                            &text,
                            "Error Deleting File",
                            MessageIcon::Error,
                            MessageButtons::Ok,
                            |_| Msg::Ignore,
                        );
                        continue;
                    }
                    self.fs.delete(id);
                }
                self.refresh(ui);
            }
            Msg::DeleteAnswer(..) => {}
            Msg::NewFolder => {
                if matches!(self.fs.get(self.current).kind, Kind::Folder | Kind::Drive) {
                    let id = self.fs.new_folder(self.current);
                    self.refresh(ui);
                    if let Some(row) = self.rows.iter().position(|r| *r == id) {
                        ui[self.list].select(Some(row));
                        ui.focus(self.list);
                    }
                }
            }
            Msg::SelectAll => {
                let list = &mut ui[self.list];
                for row in 0..list.len().min(self.rows.len()) {
                    list.set_row_selected(row, true);
                }
                self.update_status(ui);
            }
            Msg::Properties => self.show_properties(ui),
            Msg::PropertiesApply => self.apply_properties(ui),
            Msg::PropertiesDone(result) => {
                if result == ModalResult::Ok {
                    self.apply_properties(ui);
                }
                self.properties = None;
            }
            Msg::TreeDrop(node, rows, _position) => {
                let Some(folder) = ui[self.tree]
                    .key(node)
                    .and_then(|key| key.parse::<Id>().ok())
                else {
                    return;
                };
                if !self.fs.get(folder).is_container() {
                    return;
                }
                let ids: Vec<Id> = rows
                    .iter()
                    .filter_map(|row| self.rows.get(*row).copied())
                    .collect();
                for id in ids {
                    if id == folder {
                        continue;
                    }
                    if !self.fs.move_to(id, folder) {
                        ui.message_box(
                            self.main,
                            "Cannot move a folder into itself.",
                            "Error Moving File",
                            MessageIcon::Error,
                            MessageButtons::Ok,
                            |_| Msg::Ignore,
                        );
                        break;
                    }
                }
                self.refresh(ui);
            }
            Msg::Refresh => self.refresh(ui),
            Msg::ToggleToolbar | Msg::ToggleStatusBar => {
                let (index, shown) = if message == Msg::ToggleToolbar {
                    let shown = !ui[self.toolbar].is_visible();
                    ui[self.toolbar].set_visible(shown);
                    ui[self.address_bar].set_visible(shown);
                    (0, shown)
                } else {
                    let shown = !ui[self.status].is_visible();
                    ui[self.status].set_visible(shown);
                    (1, shown)
                };
                if let Some(view) = ui
                    .menu_mut(self.main)
                    .and_then(|m| m.items_mut()[2].submenu_mut())
                {
                    view.items_mut()[index].set_checked(shown);
                }
            }
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::Options => self.show_options(ui),
            Msg::OptionsApply => self.apply_options(ui),
            Msg::OptionsDone(result) => {
                if result == ModalResult::Ok {
                    self.apply_options(ui);
                }
                self.options = None;
            }
            Msg::About => {
                ui.message_box(
                    self.main,
                    "Explorer\nA demo of the bevel toolkit's app widgets.\n\nThe files you see are made up.",
                    "About Explorer",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Exit => ui.close(self.main),
            Msg::ContextMenu(point) => {
                let any = !self.selected(ui).is_empty();
                let paste = self.clipboard.is_some();
                let menu = Menu::new()
                    .item(
                        MenuItem::new("&Open")
                            .default(true)
                            .enabled(any)
                            .on_click(Msg::OpenSelected),
                    )
                    .separator()
                    .item(MenuItem::new("Cu&t").enabled(any).on_click(Msg::Cut))
                    .item(MenuItem::new("&Copy").enabled(any).on_click(Msg::Copy))
                    .item(MenuItem::new("&Paste").enabled(paste).on_click(Msg::Paste))
                    .separator()
                    .item(MenuItem::new("&Delete").enabled(any).on_click(Msg::Delete))
                    .separator()
                    .item(MenuItem::new("New &Folder").on_click(Msg::NewFolder))
                    .item(
                        MenuItem::new("P&roperties")
                            .enabled(any)
                            .on_click(Msg::Properties),
                    );
                ui.popup_menu(self.main, menu, point);
            }
            Msg::Ignore => {}
        }
    }
}

impl Explorer {
    /// Switches the whole app to a theme and reports it in the status bar, where the OS-level
    /// tests can assert it.
    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        ui.set_theme(choice.build());
        if let Some(theme) = ui
            .menu_mut(self.main)
            .and_then(|menu| menu.items_mut()[2].submenu_mut())
            .and_then(|view| view.items_mut()[8].submenu_mut())
        {
            for (index, item) in theme.items_mut().iter_mut().enumerate() {
                item.set_checked(index == choice as usize);
            }
        }
        let text = format!("Theme: {}, scheme: {}", choice.name(), ui.scheme().name);
        log::info!(target: "explorer", "{text}");
        if choice == ThemeChoice::Classic {
            // Restore the ordinary object-count panels so the frame is pixel-identical to a
            // fresh Classic window; the log line above still records the switch.
            self.update_status(ui);
        } else {
            ui[self.status].set_text(0, text);
        }
    }

    /// Shows `id`'s contents, remembering where we were for Back when `record`.
    fn navigate(&mut self, ui: &mut Ui<Msg>, id: Id, record: bool) {
        if record && id != self.current {
            self.back.push(self.current);
            self.forward.clear();
        }
        self.current = id;
        ui[self.list].select(None);
        self.fill_list(ui);
        self.addresses = self.address_list(id);
        let paths: Vec<String> = self.addresses.iter().map(|v| self.fs.path(*v)).collect();
        let index = self.addresses.iter().position(|v| *v == id);
        let combo = &mut ui[self.address];
        combo.set_items(paths);
        combo.select(index);
        let title = format!("Exploring - {}", self.fs.path(id));
        ui.set_caption(self.main, title);
        self.reveal_in_tree(ui, id);
        self.update_tools(ui);
    }

    /// What the address box lists for `id`, as Windows 98 does: My Computer, its drives, and
    /// under the drive that holds `id` the folders down to it.
    fn address_list(&self, id: Id) -> Vec<Id> {
        let mut chain = vec![id];
        while let Some(parent) = self.fs.get(*chain.last().unwrap()).parent {
            chain.push(parent);
        }
        chain.reverse();
        let mut out = vec![Fs::ROOT];
        for drive in self.fs.subfolders(Fs::ROOT, true) {
            out.push(drive);
            if chain.get(1) == Some(&drive) {
                out.extend(chain.iter().skip(2));
            }
        }
        out
    }

    /// Selects the folder's node in the tree, loading and expanding its parents.
    fn reveal_in_tree(&mut self, ui: &mut Ui<Msg>, id: Id) {
        let mut chain = vec![id];
        while let Some(parent) = self.fs.get(*chain.last().unwrap()).parent {
            chain.push(parent);
        }
        chain.reverse();
        let mut node = ui[self.tree].roots().first().copied();
        for i in 0..chain.len() {
            let Some(current) = node else { return };
            if i + 1 == chain.len() {
                if ui[self.tree].selection() != Some(current) {
                    ui[self.tree].select(Some(current));
                }
                return;
            }
            if ui[self.tree].children(current).is_none() {
                self.load_children(ui, current);
            }
            ui[self.tree].expand(current);
            let next = chain[i + 1];
            node = ui[self.tree].children(current).and_then(|children| {
                children
                    .iter()
                    .copied()
                    .find(|c| ui[self.tree].key(*c) == Some(next.to_string().as_str()))
            });
        }
    }

    /// Gives a tree node its subfolders, the first time it opens.
    fn load_children(&mut self, ui: &mut Ui<Msg>, node: NodeId) {
        let Some(id) = ui[self.tree].key(node).and_then(|k| k.parse::<Id>().ok()) else {
            return;
        };
        let children: Vec<TreeNode> = self
            .fs
            .subfolders(id, self.show_hidden)
            .into_iter()
            .map(|c| tree_node(&self.fs, c, self.show_hidden))
            .collect();
        ui[self.tree].set_children(node, children);
    }

    /// Fills the list with the current folder, sorted.
    fn fill_list(&mut self, ui: &mut Ui<Msg>) {
        let entry = self.fs.get(self.current);
        if let Kind::Generated(count) = entry.kind {
            self.rows.clear();
            let base = entry.modified;
            let (column, descending) = self.sort;
            ui[self.list].set_virtual_rows(count, move |row| {
                // Only the name order can be reversed: the generated files all look alike.
                let n = if descending && column == 0 {
                    count - row
                } else {
                    row + 1
                };
                ListItem::new(format!("log{n:06}.txt"))
                    .image(icon::DOCUMENT)
                    .subitem("2KB")
                    .subitem("Text Document")
                    .subitem(fs::date_text(base + n as u32 * 3))
            });
            self.update_status(ui);
            return;
        }
        let mut rows = self.fs.children(self.current, self.show_hidden);
        let (column, descending) = self.sort;
        rows.sort_by(|a, b| {
            let (a, b) = (self.fs.get(*a), self.fs.get(*b));
            let order = match column {
                1 => self.fs.total_size_of(a).cmp(&self.fs.total_size_of(b)),
                2 => fs::type_name(a).cmp(&fs::type_name(b)),
                3 => a.modified.cmp(&b.modified),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            };
            let order = if descending { order.reverse() } else { order };
            // Folders stay before files.
            a.is_container()
                .cmp(&b.is_container())
                .reverse()
                .then(order)
        });
        let items: Vec<ListItem> = rows
            .iter()
            .map(|id| {
                let e = self.fs.get(*id);
                let size = if e.kind == Kind::File {
                    fs::size_text(e.size)
                } else {
                    String::new()
                };
                let date = if matches!(e.kind, Kind::Computer | Kind::Drive) {
                    String::new()
                } else {
                    fs::date_text(e.modified)
                };
                ListItem::new(e.name.clone())
                    .image(entry_icon(e))
                    .subitem(size)
                    .subitem(fs::type_name(e))
                    .subitem(date)
            })
            .collect();
        self.rows = rows;
        ui[self.list].set_items(items);
        // My Computer is grouped the way Explorer groups drives: removable storage and
        // hard disks get their own headings. Other folders stay a plain list.
        let groups = if self.current == Fs::ROOT {
            let mut groups = Vec::new();
            let mut removable = 0;
            let mut disks = 0;
            for id in &self.rows {
                let entry = self.fs.get(*id);
                if entry.name.contains("Floppy") {
                    removable += 1;
                } else if entry.kind == Kind::Drive {
                    disks += 1;
                }
            }
            if removable > 0 {
                groups.push(ListGroup::new("Devices with Removable Storage").items(removable));
            }
            if disks > 0 {
                groups.push(ListGroup::new("Hard Disk Drives").items(disks));
            }
            groups
        } else {
            Vec::new()
        };
        ui[self.list].set_groups(groups);
        self.update_status(ui);
    }

    /// The selected entries.
    fn selected(&self, ui: &Ui<Msg>) -> Vec<Id> {
        ui[self.list]
            .selected_rows()
            .into_iter()
            .filter_map(|row| self.rows.get(row).copied())
            .collect()
    }

    fn open_row(&mut self, ui: &mut Ui<Msg>, row: usize) {
        let Some(id) = self.rows.get(row).copied() else {
            return;
        };
        let entry = self.fs.get(id);
        if entry.is_container() {
            self.navigate(ui, id, true);
        } else {
            let text = format!(
                "This is a demo: '{}' can't be opened.\n\nIt is {} long.",
                entry.name,
                fs::status_size(entry.size)
            );
            ui.message_box(
                self.main,
                &text,
                &entry.name,
                MessageIcon::Information,
                MessageButtons::Ok,
                |_| Msg::Ignore,
            );
        }
    }

    fn paste(&mut self, ui: &mut Ui<Msg>) {
        let Some((ids, cut)) = self.clipboard.clone() else {
            return;
        };
        if !matches!(self.fs.get(self.current).kind, Kind::Folder | Kind::Drive) {
            return;
        }
        for id in ids {
            if cut {
                if !self.fs.move_to(id, self.current) {
                    ui.message_box(
                        self.main,
                        "Cannot move a folder into itself.",
                        "Error Moving File",
                        MessageIcon::Error,
                        MessageButtons::Ok,
                        |_| Msg::Ignore,
                    );
                }
            } else {
                self.fs.copy(id, self.current);
            }
        }
        if cut {
            self.clipboard = None;
        }
        self.refresh(ui);
    }

    /// Lists the folder again and reloads the tree's loaded folders.
    fn refresh(&mut self, ui: &mut Ui<Msg>) {
        let selected = self.selected(ui);
        self.fill_list(ui);
        let list = &mut ui[self.list];
        for (row, id) in self.rows.iter().enumerate() {
            if selected.contains(id) {
                list.set_row_selected(row, true);
            }
        }
        // Reload every loaded tree folder, keeping which were open.
        let open: Vec<String> = ui[self.tree]
            .visible_nodes()
            .into_iter()
            .filter(|n| ui[self.tree].is_expanded(*n))
            .filter_map(|n| ui[self.tree].key(n).map(String::from))
            .collect();
        let root = ui[self.tree].roots()[0];
        self.load_children(ui, root);
        ui[self.tree].expand(root);
        let mut queue = vec![root];
        while let Some(node) = queue.pop() {
            for child in ui[self.tree].children(node).unwrap_or_default().to_vec() {
                let key = ui[self.tree].key(child).map(String::from);
                if key.is_some_and(|k| open.contains(&k)) {
                    self.load_children(ui, child);
                    ui[self.tree].expand(child);
                    queue.push(child);
                }
            }
        }
        if self.fs.get(self.current).deleted {
            let parent = self.fs.get(self.current).parent.unwrap_or(Fs::ROOT);
            self.navigate(ui, parent, false);
        } else {
            self.reveal_in_tree(ui, self.current);
        }
        self.update_tools(ui);
    }

    /// Enables the toolbar buttons that apply.
    fn update_tools(&mut self, ui: &mut Ui<Msg>) {
        let any = !self.selected(ui).is_empty();
        let writable = matches!(self.fs.get(self.current).kind, Kind::Folder | Kind::Drive);
        let up = self.fs.get(self.current).parent.is_some();
        let toolbar = &mut ui[self.toolbar];
        toolbar.set_button_enabled(tool::BACK, !self.back.is_empty());
        toolbar.set_button_enabled(tool::FORWARD, !self.forward.is_empty());
        toolbar.set_button_enabled(tool::UP, up);
        toolbar.set_button_enabled(tool::CUT, any);
        toolbar.set_button_enabled(tool::COPY, any);
        toolbar.set_button_enabled(tool::DELETE, any);
        toolbar.set_button_enabled(tool::PROPERTIES, any);
        toolbar.set_button_enabled(tool::PASTE, writable && self.clipboard.is_some());
    }

    fn update_status(&mut self, ui: &mut Ui<Msg>) {
        let selected = self.selected(ui);
        let entry = self.fs.get(self.current);
        let (objects, bytes) = if selected.is_empty() {
            let count = match entry.kind {
                Kind::Generated(n) => n,
                _ => self.rows.len(),
            };
            let hidden = self.fs.children(self.current, true).len()
                - self.fs.children(self.current, false).len();
            let mut text = format!("{} object(s)", fs::thousands(count as u64));
            if hidden > 0 && !self.show_hidden {
                text.push_str(&format!(" (plus {hidden} hidden)"));
            }
            (text, self.fs.total_size(self.current))
        } else {
            let bytes = selected.iter().map(|id| self.fs.total_size(*id)).sum();
            (format!("{} object(s) selected", selected.len()), bytes)
        };
        let status = &mut ui[self.status];
        status.set_text(0, objects);
        status.set_text(1, fs::status_size(bytes));
        self.update_tools(ui);
    }

    fn show_properties(&mut self, ui: &mut Ui<Msg>) {
        let Some(id) = self.selected(ui).first().copied() else {
            return;
        };
        let entry = self.fs.get(id).clone();
        let caption = format!("{} Properties", entry.name);
        let mut form = ui
            .form()
            .caption(caption)
            .size(360, 420)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::PropertiesDone);
        let form_id = form.id();
        let pages = form.add(PageControl::new().bounds(6, 6, 342, 345));
        let general = form.add_to(pages, TabSheet::new("General"));
        let image = icons().get(entry_icon(&entry)).cloned().expect("an icon");
        form.add_to(
            general,
            ImageView::new(image).stretch(true).bounds(14, 12, 32, 32),
        );
        let name = form.add_to(
            general,
            Edit::new(entry.name.clone()).bounds(80, 17, 230, 21),
        );
        form.add_to(general, line().bounds(14, 54, 300, 2));
        let rows = [
            ("Type:", fs::type_name(&entry)),
            (
                "Location:",
                entry.parent.map(|p| self.fs.path(p)).unwrap_or_default(),
            ),
            (
                "Size:",
                format!(
                    "{} ({} bytes)",
                    fs::status_size(self.fs.total_size(id)),
                    fs::thousands(self.fs.total_size(id))
                ),
            ),
            ("Modified:", fs::date_text(entry.modified)),
        ];
        for (i, (label, value)) in rows.into_iter().enumerate() {
            let y = 68 + i as i32 * 24;
            form.add_to(general, Label::new(label).bounds(14, y, 60, 13));
            form.add_to(
                general,
                Label::new(value)
                    .show_accel_char(false)
                    .auto_size(false)
                    .bounds(80, y, 230, 13),
            );
        }
        form.add_to(general, line().bounds(14, 166, 300, 2));
        form.add_to(general, Label::new("Attributes:").bounds(14, 182, 60, 13));
        let read_only = form.add_to(
            general,
            CheckBox::new("&Read-only")
                .checked(entry.read_only)
                .bounds(80, 180, 100, 17),
        );
        let hidden = form.add_to(
            general,
            CheckBox::new("H&idden")
                .checked(entry.hidden)
                .bounds(190, 180, 100, 17),
        );
        let summary = form.add_to(pages, TabSheet::new("Summary"));
        form.add_to(
            summary,
            Label::new(format!(
                "'{}' is part of the demo file system: nothing is stored on disk.",
                entry.name
            ))
            .show_accel_char(false)
            .word_wrap(true)
            .auto_size(false)
            .bounds(14, 14, 300, 60),
        );
        add_dialog_buttons(&mut form, 360, 420, Msg::PropertiesApply);
        self.properties = Some(Properties {
            form: form_id,
            entry: id,
            name,
            read_only,
            hidden,
        });
    }

    fn apply_properties(&mut self, ui: &mut Ui<Msg>) {
        let Some(p) = &self.properties else { return };
        let name = ui[p.name].text().trim().to_string();
        let (read_only, hidden) = (ui[p.read_only].is_checked(), ui[p.hidden].is_checked());
        let (entry, form) = (p.entry, p.form);
        let e = self.fs.get_mut(entry);
        if !name.is_empty() {
            e.name = name.clone();
        }
        e.read_only = read_only;
        e.hidden = hidden;
        ui.set_caption(form, format!("{name} Properties"));
        self.refresh(ui);
    }

    fn show_options(&mut self, ui: &mut Ui<Msg>) {
        let status_shown = ui[self.status].is_visible();
        let row_selected = ui[self.list].is_row_select();
        let mut form = ui
            .form()
            .caption("Options")
            .size(380, 380)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::OptionsDone);
        let form_id = form.id();
        let pages = form.add(PageControl::new().bounds(6, 6, 362, 305));

        let view = form.add_to(pages, TabSheet::new("View"));
        form.add_to(view, Label::new("Hidden files:").bounds(12, 12, 200, 13));
        let show_hidden = form.add_to(
            view,
            CheckBox::new("&Show all files")
                .checked(self.show_hidden)
                .bounds(24, 32, 200, 17),
        );
        form.add_to(
            view,
            Label::new("Advanced settings:").bounds(12, 62, 200, 13),
        );
        let advanced = form.add_to(view, ScrollBox::new().bounds(12, 80, 328, 180));
        let row_select = form.add_to(
            advanced,
            CheckBox::new("Select the whole &row in Details view")
                .checked(row_selected)
                .bounds(8, 6, 290, 17),
        );
        let grid_status = form.add_to(
            advanced,
            CheckBox::new("Show the &status bar")
                .checked(status_shown)
                .bounds(8, 28, 290, 17),
        );
        let extra = [
            "Remember each folder's view settings",
            "Display the full path in the title bar",
            "Hide file extensions for known file types",
            "Show Map Network Drive button in toolbar",
            "Show file attributes in Detail View",
            "Show pop-up description for folder items",
            "Allow all uppercase names",
            "Smooth edges of screen fonts",
            "Show window contents while dragging",
        ];
        for (i, caption) in extra.iter().enumerate() {
            form.add_to(
                advanced,
                CheckBox::new(*caption)
                    .checked(i % 3 != 2)
                    .bounds(8, 50 + i as i32 * 22, 290, 17),
            );
        }

        let types = form.add_to(pages, TabSheet::new("File Types"));
        form.add_to(
            types,
            Label::new("Registered file &types:").bounds(12, 12, 200, 13),
        );
        form.add_to(
            types,
            ListBox::new()
                .items([
                    "Application",
                    "Bitmap Image",
                    "Comma Separated Values",
                    "Configuration Settings",
                    "Help File",
                    "MS-DOS Batch File",
                    "System File",
                    "Text Document",
                ])
                .bounds(12, 30, 200, 160),
        );
        form.add_to(
            types,
            Button::new("&New Type...")
                .bounds(224, 30, 100, 23)
                .enabled(false),
        );
        form.add_to(
            types,
            Button::new("&Remove")
                .bounds(224, 58, 100, 23)
                .enabled(false),
        );

        add_dialog_buttons(&mut form, 380, 380, Msg::OptionsApply);
        self.options = Some(Options {
            form: form_id,
            show_hidden,
            row_select,
            grid_status,
            pages,
        });
    }

    fn apply_options(&mut self, ui: &mut Ui<Msg>) {
        let Some(o) = &self.options else { return };
        let show_hidden = ui[o.show_hidden].is_checked();
        let row_select = ui[o.row_select].is_checked();
        let status = ui[o.grid_status].is_checked();
        let _ = (o.form, o.pages);
        ui[self.list].set_row_select(row_select);
        if ui[self.status].is_visible() != status {
            self.update(Msg::ToggleStatusBar, ui);
        }
        if show_hidden != self.show_hidden {
            self.show_hidden = show_hidden;
            self.refresh(ui);
        }
    }
}

impl Fs {
    /// The size the Size column sorts by: files' sizes; folders sort as 0.
    fn total_size_of(&self, entry: &fs::Entry) -> u64 {
        if entry.kind == Kind::File {
            entry.size
        } else {
            0
        }
    }
}

/// An etched line (VCL's `TBevel` with `bsTopLine`): a 2 px lowered panel.
fn line() -> Panel {
    Panel::new().bevel_outer(Bevel::Lowered)
}

/// OK, Cancel and Apply at the bottom right of a `width`×`height` dialog, as property
/// sheets have them: 75×23, 6 px apart.
fn add_dialog_buttons(form: &mut bevel::FormBuilder<'_, Msg>, width: i32, height: i32, apply: Msg) {
    let client = (width - 6, height - 25);
    let y = client.1 - 23 - 8;
    let x = client.0 - 3 * 75 - 2 * 6 - 6;
    form.add(
        Button::new("OK")
            .bounds(x, y, 75, 23)
            .default(true)
            .modal_result(ModalResult::Ok),
    );
    form.add(
        Button::new("Cancel")
            .bounds(x + 81, y, 75, 23)
            .cancel(true)
            .modal_result(ModalResult::Cancel),
    );
    form.add(
        Button::new("&Apply")
            .bounds(x + 162, y, 75, 23)
            .on_click(apply),
    );
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_EXPLORER_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_EXPLORER_THEME")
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
    bevel::run::<Explorer>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Explorer>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
