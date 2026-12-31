//! Bevel Help Viewer: a 2002-era compiled-help viewer built from bevel's widgets.
//!
//! A four-tab navigation pane (Contents, Index, Search, Favorites), a splitter and a topic
//! pane holding a small rich-text renderer: a `Canvas` lays out wrapped paragraphs, bold and
//! italic runs and underlined links, while each code block is a read-only mono `Memo`. The
//! toolbar, menus and topics are original; the window's shape is the only historical
//! reference.

#[path = "../../shared/help_content.rs"]
mod content;
mod glyphs;
mod topic;

use bevel::{
    Align, Application, Bevel, BorderStyle, Button, Canvas, CheckBox, Color, Column, Edit, FormId,
    Handle, Key, Label, ListBox, ListView, Memo, Menu, MenuItem, MessageButtons, MessageIcon,
    Modifiers, MouseButton, MouseEvent, MouseKind, NodeId, PageControl, Panel, Point, Rect,
    ScrollBar, ScrollBars, Shortcut, Size, Splitter, StatusBar, TabSheet, Theme, ToolBar,
    ToolButton, TreeNode, TreeView, Ui,
};

use content::{INDEX, TOPICS};
use glyphs::{icon, tree_icon};
use topic::{Doc, Layout, Style};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const MONO_FILE: &str = "bevel-mono.bvf";

/// The themes the viewer can wear. Classic is the default, so its first frame is the Classic
/// snapshots.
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
            ThemeChoice::Xp => Theme::try_xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => Theme::try_vista().expect("the embedded Vista theme loads"),
        }
    }
}

/// Theme faces are not part of the MIT `bevel` crate (`assets/fonts/README.md`). Native builds
/// read them from `crates/bevel-fonts/fonts`; the browser embeds them.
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

    pub fn candidates(file: &str) -> Vec<PathBuf> {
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

    pub fn load(file: &str) -> Option<Font> {
        candidates(file).into_iter().find_map(|path| {
            let bytes = std::fs::read(path).ok()?;
            Font::from_bytes(&bytes).ok()
        })
    }

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for (family, file) in FAMILIES {
            match load(file) {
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

    pub fn load(file: &str) -> Option<Font> {
        let bytes: &[u8] = match file {
            "bevel-xp-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-xp-sans.bvf")
            }
            "bevel-ui-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-ui-sans.bvf")
            }
            "bevel-vista-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-vista-sans.bvf")
            }
            "bevel-caption-sans.bvf" => {
                include_bytes!("../../../crates/bevel-fonts/fonts/bevel-caption-sans.bvf")
            }
            "bevel-mono.bvf" => include_bytes!("../../../crates/bevel-fonts/fonts/bevel-mono.bvf"),
            _ => return None,
        };
        Font::from_bytes(bytes).ok()
    }

    pub fn register<M: Send + 'static>(ui: &mut bevel::Ui<M>) -> Vec<&'static str> {
        let families = [
            ("bevel XP Sans", "bevel-xp-sans.bvf"),
            ("bevel UI Sans", "bevel-ui-sans.bvf"),
            ("bevel Vista UI Sans", "bevel-vista-sans.bvf"),
            ("bevel Caption Sans", "bevel-caption-sans.bvf"),
        ];
        for (family, file) in families {
            if let Some(font) = load(file) {
                ui.set_theme_font(family, font);
            }
        }
        Vec::new()
    }
}

/// A toolbar command. Options is a drop-down button instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Hide,
    Back,
    Forward,
    Stop,
    Refresh,
    Home,
    Print,
}

/// The three search check boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFlag {
    Previous,
    Similar,
    Titles,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Tool(Tool),
    ToggleNav,
    NavPage(usize),
    Contents(Option<NodeId>),
    IndexTyped(String),
    IndexPicked(Option<usize>),
    IndexDisplay,
    SearchTyped(String),
    SearchRun,
    SearchPicked(Option<usize>),
    SearchDisplay,
    SearchFlag(SearchFlag, bool),
    FavoriteTyped(String),
    FavoriteAdd,
    FavoritePicked(Option<usize>),
    FavoriteDisplay,
    FavoriteRemove,
    TopicMouse(MouseEvent),
    TopicResize(Size),
    TopicScroll(i32),
    TopicsDisplay,
    TopicsClose,
    Theme(ThemeChoice),
    ToggleHighlight,
    About,
    Ignore,
    Exit,
}

/// One index row: the main keyword or an indented subentry.
struct IndexRow {
    label: String,
    indent: bool,
    topics: Vec<usize>,
}

/// A favorite: the label the user typed and the topic it opens.
struct Favorite {
    label: String,
    topic: usize,
}

/// The "Topics Found" dialog for a keyword that maps to several pages.
struct TopicsDialog {
    form: FormId,
    list: Handle<ListView<Msg>>,
    topics: Vec<usize>,
}

/// One search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub topic: usize,
    pub rank: i32,
}

pub struct HelpViewer {
    main: FormId,
    toolbar_hide: Handle<ToolBar<Msg>>,
    toolbar_show: Handle<ToolBar<Msg>>,
    nav: Handle<Panel>,
    splitter: Handle<Splitter>,
    pages: Handle<PageControl<Msg>>,
    contents: Handle<TreeView<Msg>>,
    index_list: Handle<ListBox<Msg>>,
    search_edit: Handle<Edit<Msg>>,
    results: Handle<ListView<Msg>>,
    search_previous: Handle<CheckBox<Msg>>,
    search_similar: Handle<CheckBox<Msg>>,
    search_titles: Handle<CheckBox<Msg>>,
    favorites_edit: Handle<Edit<Msg>>,
    favorites_list: Handle<ListBox<Msg>>,
    vbar: Handle<ScrollBar<Msg>>,
    canvas: Handle<Canvas<Msg>>,
    code_memos: Vec<Handle<Memo<Msg>>>,
    mono: Option<bevel::Font>,
    status: Handle<StatusBar<Msg>>,
    /// A `NodeId` per topic, in content order.
    nodes: Vec<NodeId>,
    docs: Vec<Doc>,
    index_rows: Vec<IndexRow>,
    favorites: Vec<Favorite>,
    hits: Vec<Hit>,
    /// Topic indices from the last search, for "Search previous results".
    previous: Vec<usize>,
    topic: usize,
    history: Vec<usize>,
    at: usize,
    layout: Option<Layout>,
    view: Option<Size>,
    scroll: i32,
    hover: Option<&'static str>,
    search_highlight: bool,
    highlight_query: String,
    query: String,
    similar: bool,
    titles_only: bool,
    previous_only: bool,
    topics: Option<TopicsDialog>,
    message: String,
}

/// The text height used for prose lines, from the active theme's UI face.
fn line_height(ui: &Ui<Msg>) -> i32 {
    ui.text_size("Ag", false).height + 2
}

/// The mono line height for code blocks.
fn mono_height(ui: &Ui<Msg>, mono: Option<&bevel::Font>) -> i32 {
    match mono {
        Some(font) => ui.text_size_with(font, "Ag", 8, false).height + 2,
        None => line_height(ui),
    }
}

fn toolbar(show: bool) -> ToolBar<Msg> {
    let first = if show { "Show" } else { "Hide" };
    let mut bar = ToolBar::new()
        .show_captions(true)
        .flat(true)
        .button_size(56, 52)
        .with_images(glyphs::images());
    bar = bar.button(
        ToolButton::new(first)
            .image(icon::HIDE)
            .hint(first)
            .on_click(Msg::Tool(Tool::Hide)),
    );
    for (tool, caption, image) in [
        (Tool::Back, "Back", icon::BACK),
        (Tool::Forward, "Forward", icon::FORWARD),
        (Tool::Stop, "Stop", icon::STOP),
        (Tool::Refresh, "Refresh", icon::REFRESH),
        (Tool::Home, "Home", icon::HOME),
        (Tool::Print, "Print", icon::PRINT),
    ] {
        bar = bar.button(
            ToolButton::new(caption)
                .image(image)
                .hint(caption)
                .on_click_with(move || Msg::Tool(tool)),
        );
    }
    bar.button(ToolButton::drop_down("Options", options_menu()).image(icon::OPTIONS))
}

fn options_menu() -> Menu<Msg> {
    Menu::new()
        .item(MenuItem::new("&Hide Tabs").on_click(Msg::ToggleNav))
        .item(MenuItem::new("&Back").on_click(Msg::Tool(Tool::Back)))
        .item(MenuItem::new("&Forward").on_click(Msg::Tool(Tool::Forward)))
        .item(MenuItem::new("&Home").on_click(Msg::Tool(Tool::Home)))
        .item(MenuItem::new("&Stop").on_click(Msg::Tool(Tool::Stop)))
        .item(MenuItem::new("&Refresh").on_click(Msg::Tool(Tool::Refresh)))
        .item(MenuItem::new("&Internet Options...").enabled(false))
        .item(MenuItem::new("&Print...").on_click(Msg::Tool(Tool::Print)))
        .item(MenuItem::new("Search &Highlight On/Off").on_click(Msg::ToggleHighlight))
}

fn main_menu() -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&Print...")
                        .with_shortcut(Shortcut::ctrl('p'))
                        .on_click(Msg::Tool(Tool::Print)),
                )
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&View",
            Menu::new()
                .item(MenuItem::new("&Hide Tabs").on_click(Msg::ToggleNav))
                .item(
                    MenuItem::new("&Refresh")
                        .with_shortcut(Shortcut::key(Key::F(5)))
                        .on_click(Msg::Tool(Tool::Refresh)),
                )
                .item(MenuItem::new("Search &Highlight").on_click(Msg::ToggleHighlight))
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
                            MenuItem::new("&XP Luna")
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
                .item(
                    MenuItem::new("&Back")
                        .with_shortcut(Shortcut::new(
                            Key::Left,
                            Modifiers {
                                alt: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .on_click(Msg::Tool(Tool::Back)),
                )
                .item(
                    MenuItem::new("&Forward")
                        .with_shortcut(Shortcut::new(
                            Key::Right,
                            Modifiers {
                                alt: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .on_click(Msg::Tool(Tool::Forward)),
                )
                .item(
                    MenuItem::new("&Home")
                        .with_shortcut(Shortcut::new(
                            Key::Home,
                            Modifiers {
                                alt: true,
                                ..Modifiers::NONE
                            },
                        ))
                        .on_click(Msg::Tool(Tool::Home)),
                ),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Bevel Help").on_click(Msg::About)),
        )
}

fn index_rows() -> Vec<IndexRow> {
    let mut rows = Vec::new();
    for group in INDEX {
        rows.push(IndexRow {
            label: group.label.to_owned(),
            indent: false,
            topics: topic_indices(group.topics),
        });
        for child in group.children {
            rows.push(IndexRow {
                label: child.label.to_owned(),
                indent: true,
                topics: topic_indices(child.topics),
            });
        }
    }
    rows
}

fn topic_indices(ids: &[&str]) -> Vec<usize> {
    ids.iter()
        .filter_map(|id| TOPICS.iter().position(|topic| topic.id == *id))
        .collect()
}

fn topic_index(id: &str) -> Option<usize> {
    TOPICS.iter().position(|topic| topic.id == id)
}

fn has_children(index: usize) -> bool {
    let id = TOPICS[index].id;
    TOPICS.iter().any(|topic| topic.parent == Some(id))
}

fn location(index: usize) -> String {
    format!("bevel.chm::/{}.htm", TOPICS[index].id)
}

fn find_next_index(rows: &[IndexRow], text: &str) -> Option<usize> {
    let needle = text.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    rows.iter()
        .position(|row| row.label.to_lowercase().starts_with(&needle))
}

impl Application for HelpViewer {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        let missing = theme_fonts::register(ui);
        if !missing.is_empty() {
            log::warn!(
                "theme fonts not found ({}); falling back to MS Sans Serif",
                missing.join(", ")
            );
        }
        let mono = theme_fonts::load(MONO_FILE);
        if mono.is_none() {
            log::warn!("{MONO_FILE} not found; code blocks use the UI face");
        }
        let theme = initial_theme();
        ui.set_theme(theme.build());

        let mut form = ui
            .form()
            .caption("Bevel Help - Getting started")
            .icon(app_icons::helpview())
            .size(740, 510)
            .menu(main_menu())
            .on_close(Msg::Exit);
        let main = form.id();

        let toolbar_hide = form.add(toolbar(false));
        let toolbar_show = form.add(toolbar(true));
        let status = form.add(StatusBar::new().panel(bevel::StatusPanel::new("Ready")));

        // The navigation pane, splitter and topic pane, in alignment order.
        let nav = form.add(
            Panel::new()
                .align(Align::Left)
                .bounds(0, 0, 260, 100)
                .bevel_outer(Bevel::None),
        );
        let pages = form.add_to(
            nav,
            PageControl::new()
                .align(Align::Client)
                .on_change(Msg::NavPage),
        );

        let contents_page = form.add_to(pages, TabSheet::new("Contents"));
        let contents = form.add_to(
            contents_page,
            TreeView::new()
                .align(Align::Client)
                .show_lines(false)
                .with_images(glyphs::tree_images())
                .on_change(Msg::Contents),
        );

        let index_page = form.add_to(pages, TabSheet::new("Index"));
        let index_top = form.add_to(
            index_page,
            Panel::new().align(Align::Top).bounds(0, 0, 100, 50),
        );
        form.add_to(
            index_top,
            Label::new("Type in the keyword to find:").bounds(6, 6, 240, 14),
        );
        let _index_edit = form.add_to(
            index_top,
            Edit::new("")
                .bounds(6, 23, 246, 21)
                .on_change(Msg::IndexTyped),
        );
        let index_bottom = form.add_to(
            index_page,
            Panel::new().align(Align::Bottom).bounds(0, 0, 100, 32),
        );
        form.add_to(
            index_bottom,
            Button::new("&Display")
                .bounds(178, 5, 75, 23)
                .default(true)
                .on_click(Msg::IndexDisplay),
        );
        let index_list = form.add_to(
            index_page,
            ListBox::new()
                .align(Align::Client)
                .on_change(Msg::IndexPicked),
        );

        let search_page = form.add_to(pages, TabSheet::new("Search"));
        let search_top = form.add_to(
            search_page,
            Panel::new().align(Align::Top).bounds(0, 0, 100, 50),
        );
        form.add_to(
            search_top,
            Label::new("Type in the word(s) to search for:").bounds(6, 6, 240, 14),
        );
        let search_edit = form.add_to(
            search_top,
            Edit::new("")
                .bounds(6, 23, 160, 21)
                .on_change(Msg::SearchTyped),
        );
        form.add_to(
            search_top,
            Button::new("&List Topics")
                .bounds(172, 22, 80, 23)
                .default(true)
                .on_click(Msg::SearchRun),
        );
        let search_bottom = form.add_to(
            search_page,
            Panel::new().align(Align::Bottom).bounds(0, 0, 100, 64),
        );
        let search_previous = form.add_to(
            search_bottom,
            CheckBox::new("Search &previous results")
                .bounds(6, 2, 168, 14)
                .on_change(|on| Msg::SearchFlag(SearchFlag::Previous, on)),
        );
        let search_similar = form.add_to(
            search_bottom,
            CheckBox::new("Match si&milar words")
                .bounds(6, 17, 168, 14)
                .on_change(|on| Msg::SearchFlag(SearchFlag::Similar, on)),
        );
        let search_titles = form.add_to(
            search_bottom,
            CheckBox::new("Search &titles only")
                .bounds(6, 32, 168, 14)
                .on_change(|on| Msg::SearchFlag(SearchFlag::Titles, on)),
        );
        form.add_to(
            search_bottom,
            Button::new("D&isplay")
                .bounds(178, 37, 75, 23)
                .on_click(Msg::SearchDisplay),
        );
        let results = form.add_to(
            search_page,
            ListView::new()
                .align(Align::Client)
                .column(Column::new("Title").with_width(88))
                .column(Column::new("Location").with_width(100))
                .column(Column::new("Rank").with_width(42))
                .row_select(true)
                .on_change(Msg::SearchPicked)
                .on_activate(|_| Msg::SearchDisplay),
        );

        let favorites_page = form.add_to(pages, TabSheet::new("Favorites"));
        let favorites_top = form.add_to(
            favorites_page,
            Panel::new().align(Align::Top).bounds(0, 0, 100, 50),
        );
        form.add_to(
            favorites_top,
            Label::new("Current topic:").bounds(6, 6, 120, 14),
        );
        let favorites_edit = form.add_to(
            favorites_top,
            Edit::new("")
                .bounds(6, 23, 176, 21)
                .on_change(Msg::FavoriteTyped),
        );
        form.add_to(
            favorites_top,
            Button::new("&Add")
                .bounds(188, 22, 64, 23)
                .on_click(Msg::FavoriteAdd),
        );
        let favorites_bottom = form.add_to(
            favorites_page,
            Panel::new().align(Align::Bottom).bounds(0, 0, 100, 32),
        );
        form.add_to(
            favorites_bottom,
            Button::new("&Remove")
                .bounds(6, 5, 75, 23)
                .on_click(Msg::FavoriteRemove),
        );
        form.add_to(
            favorites_bottom,
            Button::new("&Display")
                .bounds(88, 5, 75, 23)
                .on_click(Msg::FavoriteDisplay),
        );
        let favorites_list = form.add_to(
            favorites_page,
            ListBox::new()
                .align(Align::Client)
                .on_change(Msg::FavoritePicked),
        );

        let splitter = form.add(Splitter::new());
        let topic_panel = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));
        let vbar = form.add_to(
            topic_panel,
            ScrollBar::vertical()
                .align(Align::Right)
                .range(100, 10)
                .small_change(16)
                .large_change(80)
                .on_change(Msg::TopicScroll),
        );
        let canvas = form.add_to(
            topic_panel,
            Canvas::new()
                .align(Align::Client)
                .on_mouse(|event| Some(Msg::TopicMouse(event)))
                .on_resize(Msg::TopicResize),
        );
        let mut code_memos = Vec::new();
        for _ in 0..4 {
            let mut memo = Memo::new("")
                .bounds(8, 0, 100, 60)
                .read_only(true)
                .word_wrap(false)
                .with_scroll_bars(ScrollBars::None)
                .tab_stop(false)
                .visible(false);
            if let Some(font) = mono.clone() {
                memo = memo.font(font);
            }
            code_memos.push(form.add_to(topic_panel, memo));
        }

        // The Contents tree: one node per topic; the top-level books are the roots.
        let mut nodes = vec![NodeId::default(); TOPICS.len()];
        for (index, topic) in TOPICS.iter().enumerate() {
            if topic.parent.is_none() {
                add_topic(ui, contents, None, index, &mut nodes);
            }
        }

        let docs: Vec<Doc> = TOPICS
            .iter()
            .map(|topic| topic::parse(topic.body))
            .collect();
        let index_rows = index_rows();
        let labels: Vec<String> = index_rows
            .iter()
            .map(|row| {
                if row.indent {
                    format!("    {}", row.label)
                } else {
                    row.label.clone()
                }
            })
            .collect();
        ui[index_list].set_items(labels);

        let start = topic_index("getting-started").unwrap_or(0);
        let mut app = HelpViewer {
            main,
            toolbar_hide,
            toolbar_show,
            nav,
            splitter,
            pages,
            contents,
            index_list,
            search_edit,
            results,
            search_previous,
            search_similar,
            search_titles,
            favorites_edit,
            favorites_list,
            vbar,
            canvas,
            code_memos,
            mono,
            status,
            nodes,
            docs,
            index_rows,
            favorites: Vec::new(),
            hits: Vec::new(),
            previous: Vec::new(),
            topic: start,
            history: vec![start],
            at: 0,
            layout: None,
            view: None,
            scroll: 0,
            hover: None,
            search_highlight: true,
            highlight_query: String::new(),
            query: String::new(),
            similar: false,
            titles_only: false,
            previous_only: false,
            topics: None,
            message: "Ready".to_owned(),
        };
        app.update_toolbars(ui);
        ui[toolbar_show].set_visible(false);
        app.set_topic(ui, start);
        if theme != ThemeChoice::Classic {
            app.apply_theme(ui, theme);
        }
        ui.focus(contents);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        log::info!("{message:?}");
        match message {
            Msg::Tool(tool) => self.tool(ui, tool),
            Msg::ToggleNav => self.toggle_nav(ui),
            Msg::NavPage(_) => {}
            Msg::Contents(node) => self.contents_picked(ui, node),
            Msg::IndexTyped(text) => {
                if let Some(row) = find_next_index(&self.index_rows, &text) {
                    ui[self.index_list].set_selected(Some(row));
                }
            }
            Msg::IndexPicked(_) => {}
            Msg::IndexDisplay => self.index_display(ui),
            Msg::SearchTyped(text) => self.query = text,
            Msg::SearchRun => self.search(ui),
            Msg::SearchPicked(_) => {}
            Msg::SearchDisplay => self.search_display(ui, self.results),
            Msg::SearchFlag(flag, on) => match flag {
                SearchFlag::Previous => {
                    self.previous_only = on;
                    ui[self.search_previous].set_checked(on);
                }
                SearchFlag::Similar => {
                    self.similar = on;
                    ui[self.search_similar].set_checked(on);
                }
                SearchFlag::Titles => {
                    self.titles_only = on;
                    ui[self.search_titles].set_checked(on);
                }
            },
            Msg::FavoriteTyped(_) => {}
            Msg::FavoriteAdd => self.favorite_add(ui),
            Msg::FavoritePicked(_) => self.favorite_picked(ui),
            Msg::FavoriteDisplay => self.favorite_display(ui),
            Msg::FavoriteRemove => self.favorite_remove(ui),
            Msg::TopicMouse(event) => self.topic_mouse(ui, event),
            Msg::TopicResize(size) => self.topic_resized(ui, size),
            Msg::TopicScroll(position) => {
                self.scroll = position;
                self.hover = None;
                self.render_topic(ui);
            }
            Msg::TopicsDisplay => self.topics_display(ui),
            Msg::TopicsClose => self.topics_close(ui),
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::ToggleHighlight => {
                self.search_highlight = !self.search_highlight;
                self.message = format!(
                    "Search highlight: {}",
                    if self.search_highlight { "on" } else { "off" }
                );
                self.render_topic(ui);
            }
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Bevel Help Viewer\nAn original compiled-help demo built with bevel.\n\nEvery topic, icon and color is original.",
                    "About Bevel Help",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Ignore => {}
            Msg::Exit => ui.close(self.main),
        }
        self.sync_status(ui);
    }
}

impl HelpViewer {
    fn tool(&mut self, ui: &mut Ui<Msg>, tool: Tool) {
        match tool {
            Tool::Hide => self.toggle_nav(ui),
            Tool::Back => self.back(ui),
            Tool::Forward => self.forward(ui),
            Tool::Stop => {
                self.message = "Stopped".to_owned();
                log::info!("navigation stopped");
            }
            Tool::Refresh => {
                let topic = self.topic;
                self.set_topic(ui, topic);
                self.message = format!("Refreshed: {}", TOPICS[topic].title);
            }
            Tool::Home => {
                let start = topic_index("getting-started").unwrap_or(0);
                self.navigate(ui, start, true);
            }
            Tool::Print => {
                self.message = "Printing is not available in this demo".to_owned();
                ui.message_dialog(
                    self.main,
                    "Printing is not available in the demo.\n\nBevel Help Viewer is a widget demonstration, not a help compiler.",
                    "Print",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
        }
    }

    fn toggle_nav(&mut self, ui: &mut Ui<Msg>) {
        let hide = ui[self.nav].is_visible();
        ui[self.nav].set_visible(!hide);
        ui[self.splitter].set_visible(!hide);
        ui[self.toolbar_hide].set_visible(!hide);
        ui[self.toolbar_show].set_visible(hide);
        self.message = if hide {
            "Navigation pane hidden".to_owned()
        } else {
            "Navigation pane shown".to_owned()
        };
    }

    /// Shows a topic and, when `push`, adds it to the history.
    fn navigate(&mut self, ui: &mut Ui<Msg>, topic: usize, push: bool) {
        if topic >= TOPICS.len() {
            return;
        }
        if push && self.history.get(self.at) != Some(&topic) {
            self.history.truncate(self.at + 1);
            self.history.push(topic);
            self.at = self.history.len() - 1;
        }
        self.set_topic(ui, topic);
        self.update_toolbars(ui);
    }

    fn set_topic(&mut self, ui: &mut Ui<Msg>, topic: usize) {
        self.topic = topic;
        self.scroll = 0;
        self.hover = None;
        ui[self.vbar].set_position(0);
        self.rebuild_layout(ui);
        self.render_topic(ui);
        ui.set_caption(self.main, format!("Bevel Help - {}", TOPICS[topic].title));
        let node = self.nodes[topic];
        ui[self.contents].set_selected(Some(node));
        let title = TOPICS[topic].title.to_owned();
        ui[self.favorites_edit].set_text(title);
        self.message = TOPICS[topic].title.to_owned();
    }

    fn back(&mut self, ui: &mut Ui<Msg>) {
        if self.at > 0 {
            self.at -= 1;
            let topic = self.history[self.at];
            self.set_topic(ui, topic);
            self.update_toolbars(ui);
        }
    }

    fn forward(&mut self, ui: &mut Ui<Msg>) {
        if self.at + 1 < self.history.len() {
            self.at += 1;
            let topic = self.history[self.at];
            self.set_topic(ui, topic);
            self.update_toolbars(ui);
        }
    }

    fn update_toolbars(&mut self, ui: &mut Ui<Msg>) {
        let back = self.at > 0;
        let forward = self.at + 1 < self.history.len();
        for bar in [self.toolbar_hide, self.toolbar_show] {
            ui[bar].set_button_enabled(1, back);
            ui[bar].set_button_enabled(2, forward);
        }
    }

    fn contents_picked(&mut self, ui: &mut Ui<Msg>, node: Option<NodeId>) {
        let Some(node) = node else {
            return;
        };
        let Some(index) = self.nodes.iter().position(|candidate| *candidate == node) else {
            return;
        };
        if has_children(index) {
            ui[self.contents].expand(node);
        }
        self.navigate(ui, index, true);
    }

    fn index_display(&mut self, ui: &mut Ui<Msg>) {
        let Some(row) = ui[self.index_list].selected() else {
            self.message = "Select a keyword first".to_owned();
            return;
        };
        let topics = self.index_rows[row].topics.clone();
        match topics.as_slice() {
            [] => self.message = "No topics for this keyword".to_owned(),
            [only] => self.navigate(ui, *only, true),
            many => self.open_topics(ui, many.to_vec()),
        }
    }

    fn open_topics(&mut self, ui: &mut Ui<Msg>, topics: Vec<usize>) {
        if let Some(dialog) = &self.topics
            && ui.form_rect(dialog.form).is_none()
        {
            self.topics = None;
        }
        if self.topics.is_some() {
            return;
        }
        let mut form = ui
            .form()
            .caption("Topics Found")
            .size(430, 300)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_close(Msg::TopicsClose);
        let form_id = form.id();
        form.add(Label::new("Click a topic, then click Display:").bounds(8, 8, 300, 14));
        let list = form.add(
            ListView::new()
                .bounds(8, 26, 414, 214)
                .column(Column::new("Title").with_width(250))
                .column(Column::new("Location").with_width(155))
                .row_select(true)
                .on_activate(|_| Msg::TopicsDisplay),
        );
        form.add(
            Button::new("&Display")
                .bounds(244, 250, 75, 23)
                .default(true)
                .on_click(Msg::TopicsDisplay),
        );
        form.add(
            Button::new("Cancel")
                .bounds(325, 250, 75, 23)
                .cancel(true)
                .on_click(Msg::TopicsClose),
        );
        let items: Vec<bevel::ListItem> = topics
            .iter()
            .map(|index| bevel::ListItem::new(TOPICS[*index].title).subitem(location(*index)))
            .collect();
        ui[list].set_items(items);
        ui[list].set_selected(Some(0));
        self.topics = Some(TopicsDialog {
            form: form_id,
            list,
            topics,
        });
    }

    fn topics_display(&mut self, ui: &mut Ui<Msg>) {
        let Some(dialog) = &self.topics else {
            return;
        };
        let Some(row) = ui[dialog.list].selected() else {
            return;
        };
        let topic = dialog.topics[row];
        let form = dialog.form;
        self.topics = None;
        ui.close(form);
        self.navigate(ui, topic, true);
    }

    fn topics_close(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = self.topics.take() {
            ui.close(dialog.form);
        }
    }

    fn search_display(&mut self, ui: &mut Ui<Msg>, list: Handle<ListView<Msg>>) {
        let Some(row) = ui[list].selected() else {
            self.message = "Select a topic first".to_owned();
            return;
        };
        let Some(hit) = self.hits.get(row) else {
            return;
        };
        let topic = hit.topic;
        self.navigate(ui, topic, true);
    }

    fn search(&mut self, ui: &mut Ui<Msg>) {
        let query = self.search_edit_text(ui);
        self.previous_only = ui[self.search_previous].is_checked();
        self.similar = ui[self.search_similar].is_checked();
        self.titles_only = ui[self.search_titles].is_checked();
        self.query = query.clone();
        let words = topic::words(&query);
        if words.is_empty() {
            self.hits.clear();
            self.previous.clear();
            ui[self.results].set_items(Vec::new());
            self.message = "Type a word to search for".to_owned();
            return;
        }
        ui[self.pages].set_selected_index(2);
        let candidates: Vec<usize> = if self.previous_only && !self.previous.is_empty() {
            self.previous.clone()
        } else {
            (0..TOPICS.len()).collect()
        };
        let mut hits = Vec::new();
        for index in candidates {
            let title = TOPICS[index].title.to_lowercase();
            let body = self.docs[index].plain.to_lowercase();
            let mut total = 0;
            let mut matched = true;
            for word in &words {
                let in_title = topic::words(&title)
                    .iter()
                    .filter(|candidate| topic::word_matches(candidate, word, self.similar))
                    .count();
                let in_body = if self.titles_only {
                    0
                } else {
                    topic::words(&body)
                        .iter()
                        .filter(|candidate| topic::word_matches(candidate, word, self.similar))
                        .count()
                };
                if in_title + in_body == 0 {
                    matched = false;
                    break;
                }
                total += in_title * 45 + in_body * 22;
            }
            if matched {
                let rank = (10 + total).min(100);
                hits.push(Hit {
                    topic: index,
                    rank: rank as i32,
                });
            }
        }
        hits.sort_by(|a, b| {
            b.rank
                .cmp(&a.rank)
                .then_with(|| TOPICS[a.topic].title.cmp(TOPICS[b.topic].title))
        });
        self.previous = hits.iter().map(|hit| hit.topic).collect();
        self.highlight_query = query.clone();
        let items: Vec<bevel::ListItem> = hits
            .iter()
            .map(|hit| {
                bevel::ListItem::new(TOPICS[hit.topic].title)
                    .subitem(location(hit.topic))
                    .subitem(hit.rank.to_string())
            })
            .collect();
        ui[self.results].set_items(items);
        if !hits.is_empty() {
            ui[self.results].set_selected(Some(0));
            self.message = format!("{} topic(s) found", hits.len());
        } else {
            self.message = "No topics found".to_owned();
        }
        self.hits = hits;
        self.render_topic(ui);
    }

    fn search_edit_text(&self, ui: &Ui<Msg>) -> String {
        ui[self.search_edit].text().to_owned()
    }

    fn favorite_add(&mut self, ui: &mut Ui<Msg>) {
        let typed = ui[self.favorites_edit].text().trim().to_owned();
        let label = if typed.is_empty() {
            TOPICS[self.topic].title.to_owned()
        } else {
            typed
        };
        self.favorites.push(Favorite {
            label,
            topic: self.topic,
        });
        self.rebuild_favorites(ui);
        let last = self.favorites.len().saturating_sub(1);
        ui[self.favorites_list].set_selected(Some(last));
        self.message = "Favorite added".to_owned();
    }

    fn rebuild_favorites(&mut self, ui: &mut Ui<Msg>) {
        let items: Vec<String> = self
            .favorites
            .iter()
            .map(|favorite| favorite.label.clone())
            .collect();
        ui[self.favorites_list].set_items(items);
    }

    fn favorite_picked(&mut self, ui: &mut Ui<Msg>) {
        if let Some(row) = ui[self.favorites_list].selected()
            && let Some(favorite) = self.favorites.get(row)
        {
            let label = favorite.label.clone();
            ui[self.favorites_edit].set_text(label);
        }
    }

    fn favorite_display(&mut self, ui: &mut Ui<Msg>) {
        let Some(row) = ui[self.favorites_list].selected() else {
            self.message = "Select a favorite first".to_owned();
            return;
        };
        let Some(favorite) = self.favorites.get(row) else {
            return;
        };
        let topic = favorite.topic;
        self.navigate(ui, topic, true);
    }

    fn favorite_remove(&mut self, ui: &mut Ui<Msg>) {
        let Some(row) = ui[self.favorites_list].selected() else {
            self.message = "Select a favorite first".to_owned();
            return;
        };
        if row < self.favorites.len() {
            self.favorites.remove(row);
            self.rebuild_favorites(ui);
            if !self.favorites.is_empty() {
                let next = row.min(self.favorites.len() - 1);
                ui[self.favorites_list].set_selected(Some(next));
            }
            self.message = "Favorite removed".to_owned();
        }
    }

    fn topic_mouse(&mut self, ui: &mut Ui<Msg>, event: MouseEvent) {
        match event.kind {
            MouseKind::Down(MouseButton::Left) => {
                if let Some(target) = self.link_at(event.position)
                    && let Some(topic) = topic_index(target)
                {
                    self.navigate(ui, topic, true);
                }
            }
            MouseKind::Move | MouseKind::Enter => {
                let target = self.link_at(event.position);
                if target != self.hover {
                    self.hover = target;
                    self.render_topic(ui);
                }
            }
            MouseKind::Leave => {
                if self.hover.is_some() {
                    self.hover = None;
                    self.render_topic(ui);
                }
            }
            MouseKind::Wheel(lines) => self.wheel(ui, lines),
            _ => {}
        }
    }

    fn link_at(&self, point: Point) -> Option<&'static str> {
        let layout = self.layout.as_ref()?;
        let point = Point::new(point.x, point.y + self.scroll);
        layout
            .links
            .iter()
            .find(|link| link.rect.contains(point))
            .map(|link| link.target)
    }

    fn wheel(&mut self, ui: &mut Ui<Msg>, lines: i32) {
        let step = line_height(ui) * 3;
        self.scroll = (self.scroll - lines * step).max(0);
        self.clamp_scroll();
        self.hover = None;
        ui[self.vbar].set_position(self.scroll);
        self.render_topic(ui);
    }

    fn topic_resized(&mut self, ui: &mut Ui<Msg>, size: Size) {
        let width_changed = self.view.is_none_or(|view| view.width != size.width);
        self.view = Some(size);
        if width_changed {
            self.rebuild_layout(ui);
        } else {
            self.update_scroll_range(ui);
        }
        self.clamp_scroll();
        self.render_topic(ui);
    }

    fn rebuild_layout(&mut self, ui: &mut Ui<Msg>) {
        let Some(view) = self.view else {
            return;
        };
        let line = line_height(ui);
        let mono_line = mono_height(ui, self.mono.as_ref());
        let layout = topic::layout(
            &self.docs[self.topic],
            view.width,
            |text, bold| ui.text_size(text, bold).width,
            line,
            mono_line,
        );
        self.layout = Some(layout);
        self.update_scroll_range(ui);
        self.clamp_scroll();
        self.sync_code_memos(ui);
    }

    fn update_scroll_range(&mut self, ui: &mut Ui<Msg>) {
        let Some(layout) = &self.layout else {
            return;
        };
        let page = self.view.map_or(1, |view| view.height.max(1));
        ui[self.vbar].set_range(layout.height.max(1), page);
    }

    fn clamp_scroll(&mut self) {
        let max = match (&self.layout, self.view) {
            (Some(layout), Some(view)) => (layout.height - view.height).max(0),
            _ => 0,
        };
        self.scroll = self.scroll.clamp(0, max);
    }

    fn sync_code_memos(&mut self, ui: &mut Ui<Msg>) {
        let Some(layout) = &self.layout else {
            for memo in self.code_memos.clone() {
                ui[memo].set_visible(false);
            }
            return;
        };
        let width = layout.width;
        let view_height = self.view.map_or(0, |view| view.height);
        for (index, memo) in self.code_memos.clone().into_iter().enumerate() {
            let Some(block) = layout.code.get(index) else {
                ui[memo].set_visible(false);
                continue;
            };
            let top = block.y - self.scroll;
            if ui[memo].text() != block.text {
                ui[memo].set_text(block.text.clone());
            }
            ui[memo].set_bounds(12, top, (width - 24).max(80), block.height);
            ui[memo].set_visible(top + block.height > 0 && top < view_height);
        }
    }

    fn render_topic(&mut self, ui: &mut Ui<Msg>) {
        let Some(layout) = self.layout.as_ref() else {
            return;
        };
        let scheme = ui.scheme().clone();
        let line = line_height(ui);
        let highlights = if self.search_highlight && !self.highlight_query.is_empty() {
            highlight_rects(ui, layout, &self.highlight_query, line)
        } else {
            Vec::new()
        };
        let scroll = self.scroll;
        let hover = self.hover;
        let view = self.view.unwrap_or(Size::new(layout.width, 400));
        let title = TOPICS[self.topic].title;
        let link = Color::rgb(0x0000cc);
        let link_hot = Color::rgb(0x990000);
        let code_bg = Color::rgb(0xf2f2f2);
        let highlight = Color::rgb(0xfff080);
        let canvas = self.canvas;
        {
            ui[canvas].draw(|d| {
                d.fill_rect(Rect::new(0, 0, view.width, view.height), scheme.window);
                d.fill_rect(
                    Rect::new(0, -scroll, layout.width, topic::HEADING_HEIGHT),
                    scheme.info_background,
                );
                d.fill_rect(
                    Rect::new(0, topic::HEADING_HEIGHT - 1 - scroll, layout.width, 1),
                    scheme.button_shadow,
                );
                d.bold_text(
                    Point::new(topic::MARGIN, 8 - scroll),
                    title,
                    scheme.window_text,
                );
                for rect in &highlights {
                    d.fill_rect(rect.translate(Point::new(0, -scroll)), highlight);
                }
                for line_info in &layout.lines {
                    let y = line_info.y - scroll;
                    if line_info.bullet {
                        d.fill_rect(
                            Rect::new(topic::MARGIN + 4, y + 5, 3, 3),
                            scheme.window_text,
                        );
                    }
                    for run in &line_info.runs {
                        let x = run.x;
                        let color = match run.style {
                            Style::Link(target) if hover == Some(target) => link_hot,
                            Style::Link(_) => link,
                            Style::Code => Color::rgb(0x000080),
                            _ => scheme.window_text,
                        };
                        match run.style {
                            Style::Bold => {
                                d.bold_text(Point::new(x, y), &run.text, color);
                            }
                            Style::Italic => {
                                // There is no italic strike: shear the upper half of the run by
                                // two pixels and the middle by one, in three clipped bands.
                                for (from, to, shift) in [(0, 5, 2), (5, 9, 1), (9, line, 0)] {
                                    d.push_clip(Rect::new(
                                        x - 1,
                                        y + from,
                                        run.width + 5,
                                        to - from,
                                    ));
                                    d.text(Point::new(x + shift, y), &run.text, color);
                                    d.pop_clip();
                                }
                            }
                            Style::Code => {
                                d.fill_rect(Rect::new(x - 2, y, run.width + 4, line - 2), code_bg);
                                d.text(Point::new(x, y), &run.text, color);
                            }
                            _ => {
                                d.text(Point::new(x, y), &run.text, color);
                            }
                        }
                        if matches!(run.style, Style::Link(_)) {
                            let underline = y + line - 4;
                            d.line(
                                Point::new(x, underline),
                                Point::new(x + run.width, underline),
                                color,
                            );
                        }
                    }
                }
            });
        }
        self.sync_code_memos(ui);
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        ui.set_theme(choice.build());
        // The UI face and its metrics change with the theme, so the cached layout and the
        // mono code blocks have to be measured again.
        self.rebuild_layout(ui);
        if let Some(theme) = ui
            .menu_mut(self.main)
            .and_then(|menu| menu.items_mut().get_mut(1))
            .and_then(|view| view.submenu_mut())
            .and_then(|view| view.items_mut().get_mut(3))
            .and_then(|theme| theme.submenu_mut())
        {
            for (index, item) in theme.items_mut().iter_mut().enumerate() {
                item.set_checked(index == choice as usize);
            }
        }
        self.message = format!("Theme: {}, scheme: {}", choice.name(), ui.scheme().name);
        self.render_topic(ui);
        self.sync_status(ui);
    }

    fn sync_status(&mut self, ui: &mut Ui<Msg>) {
        let status = self.status;
        ui[status].set_text(0, self.message.clone());
    }
}

/// Adds one topic, and its children below it, recording every node id.
fn add_topic(
    ui: &mut Ui<Msg>,
    tree: Handle<TreeView<Msg>>,
    parent: Option<NodeId>,
    index: usize,
    nodes: &mut [NodeId],
) {
    let topic = &TOPICS[index];
    let book = has_children(index);
    let node = TreeNode::new(topic.title)
        .key(topic.id)
        .has_children(book)
        .image(if book {
            tree_icon::BOOK_CLOSED
        } else {
            tree_icon::PAGE
        })
        .selected_image(if book {
            tree_icon::BOOK_OPEN
        } else {
            tree_icon::PAGE
        });
    let id = match parent {
        Some(parent) => ui[tree].add_child(parent, node),
        None => Some(ui[tree].add_root(node)),
    };
    let Some(id) = id else {
        return;
    };
    nodes[index] = id;
    for (child, topic) in TOPICS.iter().enumerate() {
        if topic.parent == Some(TOPICS[index].id) {
            add_topic(ui, tree, Some(id), child, nodes);
        }
    }
}

/// Background rectangles behind the search query's words in the topic pane.
fn highlight_rects(ui: &Ui<Msg>, layout: &Layout, query: &str, line: i32) -> Vec<Rect> {
    let words = topic::words(query);
    if words.is_empty() {
        return Vec::new();
    }
    let mut rects = Vec::new();
    for line_info in &layout.lines {
        for run in &line_info.runs {
            let bold = matches!(run.style, Style::Bold);
            for (from, to) in topic::word_ranges(&run.text) {
                let word = run.text[from..to].to_lowercase();
                if !words
                    .iter()
                    .any(|query| topic::word_matches(&word, query, false))
                {
                    continue;
                }
                let x = run.x + ui.text_size(&run.text[..from], bold).width;
                let width = ui.text_size(&run.text[from..to], bold).width;
                rects.push(Rect::new(x - 1, line_info.y - 1, width + 2, line));
            }
        }
    }
    rects
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_HELPVIEW_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_HELPVIEW_THEME")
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
    bevel::run::<HelpViewer>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<HelpViewer>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
