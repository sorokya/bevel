//! Bevel Mail: an original 2002-era three-pane mail and news client built from bevel's
//! widgets. The window shape follows the desktop mail clients of 2001–2002 (a large-button
//! toolbar with captions, a folder tree over a contacts pane, a report-view message list, a
//! header band over the preview), but every glyph, name and message is invented for this
//! demo.

mod data;
mod glyphs;

use std::time::Duration;

use bevel::{
    Align, Application, Bevel, BorderStyle, Button, Canvas, CheckBox, Color, Column, ComboBox,
    ComboStyle, Date, DateTimePicker, DtpStyle, Edit, FormId, Handle, Key, Label, ListBox,
    ListItem, ListView, Memo, Menu, MenuItem, MessageButtons, MessageIcon, ModalResult, NodeId,
    PageControl, Panel, Point, ProgressBar, Rect, ScrollBars, Shortcut, SpinEdit, StatusBar,
    StatusPanel, TabSheet, Theme, TimerId, ToolBar, ToolButton, TreeNode, TreeView, Ui,
};

use data::{CONTACTS, Folder, ME_ADDR, ME_NAME, Message, Priority, When};
use glyphs::{compose_toolbar_index, format_index, small_index, toolbar_index, tree_index};

/// The fallback face, embedded so the demo starts even without `crates/bevel-fonts/fonts` on disk.
const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

const MAIN: (i32, i32) = (900, 600);
/// The folder bar's gradient strip above the message list.
const TITLE_HEIGHT: i32 = 20;
/// The folder tree, the contacts pane and the message list's starting heights.
const LEFT_WIDTH: i32 = 210;
const TREE_HEIGHT: i32 = 260;
const LIST_HEIGHT: i32 = 250;
/// The preview's From/To/Subject band.
const HEADER_HEIGHT: i32 = 58;
const COMPOSE: (i32, i32) = (620, 500);

const INK: Color = Color::rgb(0x000000);
const PREVIEW_BAND: Color = Color::rgb(0xeeeeee);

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

    fn next(self) -> Self {
        match self {
            ThemeChoice::Classic => ThemeChoice::Xp,
            ThemeChoice::Xp => ThemeChoice::Vista,
            ThemeChoice::Vista => ThemeChoice::Classic,
        }
    }
}

/// One message the user can ask for.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    FolderSelected(Option<NodeId>),
    ListSelected(Option<usize>),
    ListActivated(usize),
    SortColumn(usize),
    NewMessage,
    Reply,
    ReplyAll,
    Forward,
    Print,
    Delete,
    SendRecv,
    Addresses,
    Find,
    FindNext,
    FindNow,
    FindNewSearch,
    FindClose,
    FindClosed,
    ReadDue(usize),
    ComposeSend,
    ComposeClosed,
    ComposeSubject(String),
    ComposePriority(Priority),
    ComposeCheck,
    ComposeSpelling,
    ComposeAttach,
    ComposeNoOp,
    ContactActivated(usize),
    SendRecvTick,
    SendRecvDetails,
    SendRecvClosed,
    Options,
    OptionsPage(usize),
    OptionsResult(ModalResult),
    AddressBookResult(ModalResult),
    AddressProperties,
    AddressPropertiesResult(ModalResult),
    About,
    NextTheme,
    Theme(ThemeChoice),
    Ignore,
    Exit,
}

/// The fields of the Find Message dialog and the filter they make.
#[derive(Debug, Clone, Default)]
struct Filter {
    from: String,
    sent_to: String,
    subject: String,
    body: String,
    after: Option<Date>,
    before: Option<Date>,
}

impl Filter {
    fn matches(&self, message: &Message) -> bool {
        let contains = |haystack: &str, needle: &str| {
            needle.is_empty() || haystack.to_lowercase().contains(&needle.to_lowercase())
        };
        contains(message.from_name, &self.from)
            && contains(message.from_addr, &self.from)
            && contains(&message.to, &self.sent_to)
            && contains(&message.subject, &self.subject)
            && contains(&message.body, &self.body)
            && self.after.is_none_or(|date| message.when.date() >= date)
            && self.before.is_none_or(|date| message.when.date() <= date)
    }
}

struct FindState {
    form: FormId,
    from: Handle<Edit<Msg>>,
    sent_to: Handle<Edit<Msg>>,
    subject: Handle<Edit<Msg>>,
    body: Handle<Edit<Msg>>,
    after: Handle<DateTimePicker<Msg>>,
    before: Handle<DateTimePicker<Msg>>,
}

struct Compose {
    form: FormId,
    to: Handle<Edit<Msg>>,
    cc: Handle<Edit<Msg>>,
    subject: Handle<Edit<Msg>>,
    body: Handle<Memo<Msg>>,
    status: Handle<StatusBar<Msg>>,
    priority: Priority,
    attachment: Option<&'static str>,
}

struct SendRecv {
    form: FormId,
    bar: Handle<ProgressBar>,
    status: Handle<Label>,
    details: Handle<ListBox<Msg>>,
    details_button: Handle<Button<Msg>>,
    details_shown: bool,
    progress: i32,
    timer: TimerId,
    lines: usize,
}

struct Options {
    form: FormId,
    #[allow(dead_code)] // read by the harness tests
    pages: Handle<PageControl<Msg>>,
}

struct AddressBook {
    form: FormId,
    list: Handle<ListView<Msg>>,
    contacts: Vec<usize>,
}

pub struct Mail {
    main: FormId,
    toolbar: Handle<ToolBar<Msg>>,
    tree: Handle<TreeView<Msg>>,
    list: Handle<ListView<Msg>>,
    title: Handle<Canvas<Msg>>,
    header: Handle<Canvas<Msg>>,
    preview: Handle<Memo<Msg>>,
    status: Handle<StatusBar<Msg>>,
    messages: Vec<Message>,
    folder: Folder,
    /// The column and whether it is ascending. Received descending is the default.
    sort: (usize, bool),
    /// The message indexes shown, in display order.
    visible: Vec<usize>,
    selected_id: Option<usize>,
    collapsed_news: Vec<usize>,
    read_timer: Option<TimerId>,
    /// The read delay: 5 s in the app, shortened by the tests.
    pub read_delay: Duration,
    #[allow(dead_code)] // read by the harness tests
    title_text: String,
    filter: Option<Filter>,
    find: Option<FindState>,
    compose: Option<Compose>,
    sendrecv: Option<SendRecv>,
    options: Option<Options>,
    address_book: Option<AddressBook>,
    theme: ThemeChoice,
}

impl Application for Mail {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(bevel::Font::from_bytes(FONT).expect("the bundled font is valid"));
        register_theme_fonts(ui);

        let theme = initial_theme();
        ui.set_theme(theme.build());
        // Bold dates are wider than the regular face; size the column to
        // "dd/mm/yyyy hh:mm" plus room for the XP sort arrow, taking the space from Subject.
        let received_width = (ui.text_size("14/12/2026 09:12", true).width + 20).max(110);
        let subject_width = (550 - 140 - received_width).max(180);

        let toolbar_images = glyphs::toolbar_images();
        let list_images = glyphs::list_images();
        let tree_images = glyphs::tree_images();

        let mut form = ui
            .form()
            .caption("Bevel Mail")
            .icon(glyphs::app_icon())
            .size(MAIN.0, MAIN.1)
            .menu(main_menu(theme))
            .on_key(|event| {
                if event.pressed
                    && event.modifiers.ctrl
                    && event.modifiers.shift
                    && matches!(event.key, Key::Char('t') | Key::Char('T'))
                {
                    Some(Msg::NextTheme)
                } else {
                    None
                }
            })
            .on_close(Msg::Exit);
        let main = form.id();

        // The large-button toolbar: 24×24 glyphs with captions underneath.
        let toolbar = form.add(
            ToolBar::new()
                .with_images(toolbar_images)
                .flat(true)
                .show_captions(true)
                .button_size(64, 44)
                .button(
                    ToolButton::drop_down("Create Mail", create_menu())
                        .image(toolbar_index::CREATE)
                        .on_click(Msg::NewMessage),
                )
                .button(
                    ToolButton::new("Reply")
                        .image(toolbar_index::REPLY)
                        .on_click(Msg::Reply),
                )
                .button(
                    ToolButton::new("Reply All")
                        .image(toolbar_index::REPLY_ALL)
                        .on_click(Msg::ReplyAll),
                )
                .button(
                    ToolButton::new("Forward")
                        .image(toolbar_index::FORWARD)
                        .on_click(Msg::Forward),
                )
                .button(
                    ToolButton::new("Print")
                        .image(toolbar_index::PRINT)
                        .on_click(Msg::Print),
                )
                .button(
                    ToolButton::new("Delete")
                        .image(toolbar_index::DELETE)
                        .on_click(Msg::Delete),
                )
                .button(
                    ToolButton::drop_down("Send/Recv", send_recv_menu())
                        .image(toolbar_index::SEND_RECV)
                        .on_click(Msg::SendRecv),
                )
                .button(
                    ToolButton::new("Addresses")
                        .image(toolbar_index::ADDRESSES)
                        .on_click(Msg::Addresses),
                )
                .button(
                    ToolButton::drop_down("Find", find_menu())
                        .image(toolbar_index::FIND)
                        .on_click(Msg::Find),
                ),
        );

        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("").spring())
                .panel(StatusPanel::new("0 unread").width(92))
                .panel(StatusPanel::new("Online").width(88)),
        );

        let workspace = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));
        let left = form.add_to(
            workspace,
            Panel::new()
                .align(Align::Left)
                .bounds(0, 0, LEFT_WIDTH, 100)
                .bevel_outer(Bevel::None),
        );
        let tree = form.add_to(
            left,
            TreeView::new()
                .with_images(tree_images)
                .align(Align::Top)
                .bounds(0, 0, LEFT_WIDTH, TREE_HEIGHT)
                .hide_selection(false)
                .on_change(Msg::FolderSelected),
        );
        form.add_to(
            left,
            bevel::Splitter::new()
                .align(Align::Top)
                .min_size(80)
                .grip(false),
        );
        let contacts_pane = form.add_to(
            left,
            Panel::new().align(Align::Client).bevel_outer(Bevel::None),
        );
        let contacts_title = form.add_to(
            contacts_pane,
            Canvas::new().align(Align::Top).bounds(0, 0, LEFT_WIDTH, 18),
        );
        let contact_items: Vec<ListItem> = sorted_contacts()
            .into_iter()
            .map(|index| {
                ListItem::new(CONTACTS[index].name)
                    .image(small_index::CONTACT)
                    .subitem(CONTACTS[index].email)
            })
            .collect();
        let contacts = form.add_to(
            contacts_pane,
            ListView::new()
                .with_images(glyphs::list_images())
                .items(contact_items)
                .align(Align::Client)
                .row_select(true)
                .show_header(false)
                .column(Column::new("Name").with_width(190))
                .on_activate(Msg::ContactActivated),
        );
        let _ = contacts;
        form.add_to(
            workspace,
            bevel::Splitter::new().align(Align::Left).min_size(120),
        );

        let right = form.add_to(
            workspace,
            Panel::new().align(Align::Client).bevel_outer(Bevel::None),
        );
        let list_pane = form.add_to(
            right,
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 100, LIST_HEIGHT)
                .bevel_outer(Bevel::None),
        );
        let title = form.add_to(
            list_pane,
            Canvas::new()
                .align(Align::Top)
                .bounds(0, 0, 100, TITLE_HEIGHT),
        );
        let mut list = ListView::new()
            .with_images(list_images.clone())
            .align(Align::Client)
            .row_select(true)
            .on_change(Msg::ListSelected)
            .on_activate(Msg::ListActivated)
            .on_column_click(Msg::SortColumn);
        for (caption, width, alignment) in [
            ("", 22, bevel::Alignment::Center),
            ("!", 20, bevel::Alignment::Center),
            ("", 20, bevel::Alignment::Center),
            ("", 20, bevel::Alignment::Center),
            ("From", 140, bevel::Alignment::Left),
            ("Subject", subject_width, bevel::Alignment::Left),
            ("Received", received_width, bevel::Alignment::Left),
        ] {
            list = list.column(
                Column::new(caption)
                    .with_width(width)
                    .with_alignment(alignment),
            );
        }
        let list = form.add_to(list_pane, list);
        form.add_to(
            right,
            bevel::Splitter::new()
                .align(Align::Top)
                .min_size(90)
                .grip(false),
        );
        let preview_pane = form.add_to(
            right,
            Panel::new().align(Align::Client).bevel_outer(Bevel::None),
        );
        let header = form.add_to(
            preview_pane,
            Canvas::new()
                .align(Align::Top)
                .bounds(0, 0, 100, HEADER_HEIGHT),
        );
        let preview = form.add_to(
            preview_pane,
            Memo::new("")
                .read_only(true)
                .word_wrap(true)
                .with_scroll_bars(ScrollBars::Vertical)
                .align(Align::Client),
        );

        let contacts_draw = contacts_title;
        let mut app = Mail {
            main,
            toolbar,
            tree,
            list,
            title,
            header,
            preview,
            status,
            messages: data::sample_messages(),
            folder: Folder::Inbox,
            sort: (6, false),
            visible: Vec::new(),
            selected_id: None,
            collapsed_news: Vec::new(),
            read_timer: None,
            read_delay: Duration::from_secs(5),
            title_text: String::new(),
            filter: None,
            find: None,
            compose: None,
            sendrecv: None,
            options: None,
            address_book: None,
            theme,
        };

        app.build_tree(ui);
        app.draw_contacts_title(ui, contacts_draw);
        app.rebuild_list(ui);
        app.update_title(ui);
        app.update_status(ui);
        app.update_header(ui, None);
        if !app.visible.is_empty() {
            app.select_row(ui, 0, true);
        }
        ui.focus(tree);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        log::info!("{message:?}");
        match message {
            Msg::FolderSelected(node) => self.folder_selected(ui, node),
            Msg::ListSelected(row) => self.select_row(ui, row.unwrap_or(usize::MAX), true),
            Msg::ListActivated(row) => self.activate_row(ui, row),
            Msg::SortColumn(column) => self.sort_column(ui, column),
            Msg::NewMessage => self.open_compose(ui, ComposeKind::New),
            Msg::Reply => self.open_compose(ui, ComposeKind::Reply),
            Msg::ReplyAll => self.open_compose(ui, ComposeKind::ReplyAll),
            Msg::Forward => self.open_compose(ui, ComposeKind::Forward),
            Msg::Print => self.print_message(ui),
            Msg::Delete => self.delete_message(ui),
            Msg::SendRecv => self.start_send_recv(ui),
            Msg::Addresses => self.open_address_book(ui),
            Msg::Find | Msg::FindNext => self.open_find(ui),
            Msg::FindNow => self.apply_find(ui),
            Msg::FindNewSearch => self.new_search(ui),
            Msg::FindClose => self.close_find(ui),
            Msg::FindClosed => self.find = None,
            Msg::ReadDue(id) => self.read_due(ui, id),
            Msg::ComposeSend => self.send_compose(ui),
            Msg::ComposeClosed => self.compose = None,
            Msg::ComposeSubject(text) => {
                if let Some(compose) = &self.compose {
                    let caption = if text.trim().is_empty() {
                        "New Message".to_owned()
                    } else {
                        text
                    };
                    ui.set_caption(compose.form, caption);
                }
            }
            Msg::ComposePriority(priority) => self.set_priority(ui, priority),
            Msg::ComposeCheck | Msg::ComposeSpelling => {
                if let Some(compose) = &self.compose {
                    ui.message_dialog(
                        compose.form,
                        "No spelling errors were found in this message.",
                        "Spelling",
                        MessageIcon::Information,
                        MessageButtons::Ok,
                        |_| Msg::Ignore,
                    );
                }
            }
            Msg::ComposeAttach => self.attach(ui),
            Msg::ComposeNoOp => {}
            Msg::ContactActivated(row) => self.contact_compose(ui, row),
            Msg::SendRecvTick => self.send_recv_tick(ui),
            Msg::SendRecvDetails => self.toggle_details(ui),
            Msg::SendRecvClosed => {
                if let Some(dialog) = self.sendrecv.take() {
                    ui.kill_timer(dialog.timer);
                }
            }
            Msg::Options => self.open_options(ui),
            Msg::OptionsPage(_) => {}
            Msg::OptionsResult(_) => self.close_options(ui),
            Msg::AddressBookResult(_) => self.address_book = None,
            Msg::AddressProperties => self.open_address_properties(ui),
            Msg::AddressPropertiesResult(_) => {}
            Msg::About => {
                ui.message_dialog(
                    self.main,
                    "Bevel Mail\n\nAn original three-pane mail and news client built with the \
                     bevel widget library. The sample messages, contacts, folders and glyphs \
                     are invented for this demo.",
                    "About Bevel Mail",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::NextTheme => {
                let next = self.theme.next();
                self.apply_theme(ui, next);
            }
            Msg::Theme(choice) => self.apply_theme(ui, choice),
            Msg::Ignore => {}
            Msg::Exit => ui.close(self.main),
        }
    }
}

impl Mail {
    /// Builds the folder tree with the unread and unsent counts.
    fn build_tree(&mut self, ui: &mut Ui<Msg>) {
        let tree = self.tree;
        ui[tree].clear();
        let local = ui[tree].add_root(
            TreeNode::new("Local Folders")
                .key("local")
                .image(tree_index::FOLDER_OPEN),
        );
        for folder in [
            Folder::Inbox,
            Folder::Outbox,
            Folder::Sent,
            Folder::Deleted,
            Folder::Drafts,
        ] {
            let image = match folder {
                Folder::Inbox => tree_index::INBOX,
                Folder::Outbox => tree_index::OUTBOX,
                Folder::Sent => tree_index::SENT,
                Folder::Deleted => tree_index::DELETED,
                Folder::Drafts => tree_index::DRAFTS,
                _ => tree_index::FOLDER,
            };
            ui[tree].add_child(
                local,
                TreeNode::new(folder.title()).key(folder.key()).image(image),
            );
        }
        let news = ui[tree].add_root(
            TreeNode::new("bevel.public")
                .key("news")
                .image(tree_index::NEWS),
        );
        for folder in [Folder::NewsGeneral, Folder::NewsAnnouncements] {
            ui[tree].add_child(
                news,
                TreeNode::new(folder.title())
                    .key(folder.key())
                    .image(tree_index::GROUP),
            );
        }
        ui[tree].expand(local);
        ui[tree].expand(news);
        self.refresh_tree(ui);
        if let Some(node) = ui[tree].find(self.folder.key()) {
            ui[tree].set_selected(Some(node));
        }
    }

    /// Updates the folder captions and their bold unread counts.
    fn refresh_tree(&mut self, ui: &mut Ui<Msg>) {
        let tree = self.tree;
        for folder in Folder::ALL {
            let Some(node) = ui[tree].find(folder.key()) else {
                continue;
            };
            let count = match folder {
                Folder::Inbox | Folder::NewsGeneral | Folder::NewsAnnouncements => self
                    .messages
                    .iter()
                    .filter(|m| m.folder == folder && m.unread)
                    .count(),
                Folder::Outbox | Folder::Drafts => {
                    self.messages.iter().filter(|m| m.folder == folder).count()
                }
                _ => 0,
            };
            let caption = if count > 0 {
                format!("{} ({count})", folder.title())
            } else {
                folder.title().to_owned()
            };
            ui[tree].set_caption(node, caption);
            ui[tree].set_bold(node, count > 0 && !matches!(folder, Folder::Drafts));
        }
    }

    fn folder_selected(&mut self, ui: &mut Ui<Msg>, node: Option<NodeId>) {
        let key = node
            .and_then(|node| ui[self.tree].key(node))
            .map(str::to_owned);
        let Some(folder) = key.as_deref().and_then(Folder::from_key) else {
            return;
        };
        self.folder = folder;
        self.filter = None;
        self.selected_id = None;
        if let Some(timer) = self.read_timer.take() {
            ui.kill_timer(timer);
        }
        self.rebuild_list(ui);
        self.update_title(ui);
        self.update_status(ui);
        self.update_header(ui, None);
        ui[self.preview].set_text("");
    }

    fn sort_column(&mut self, ui: &mut Ui<Msg>, column: usize) {
        let column = column.min(6);
        if self.sort.0 == column {
            self.sort.1 = !self.sort.1;
        } else {
            self.sort = (column, !matches!(column, 1 | 2 | 3 | 6));
        }
        self.rebuild_list(ui);
        self.update_status(ui);
    }

    /// Rebuilds the message rows for the current folder or find filter.
    fn rebuild_list(&mut self, ui: &mut Ui<Msg>) {
        let messages = &self.messages;
        let mut filtered: Vec<usize> = messages
            .iter()
            .enumerate()
            .filter(|(_, message)| {
                if let Some(filter) = &self.filter {
                    filter.matches(message)
                } else {
                    message.folder == self.folder
                }
            })
            .map(|(id, _)| id)
            .collect();
        let (column, ascending) = self.sort;
        if self.folder.is_news() && self.filter.is_none() {
            let mut roots: Vec<usize> = filtered
                .iter()
                .copied()
                .filter(|&id| messages[id].thread_root.is_none())
                .collect();
            roots.sort_by(|&a, &b| {
                let order = compare_messages(messages, a, b, column);
                if ascending { order } else { order.reverse() }
            });
            let mut ordered = Vec::with_capacity(filtered.len());
            for root in roots {
                ordered.push(root);
                if self.collapsed_news.contains(&root) {
                    continue;
                }
                let mut replies: Vec<usize> = filtered
                    .iter()
                    .copied()
                    .filter(|&id| messages[id].thread_root == Some(root))
                    .collect();
                replies.sort_by_key(|&id| messages[id].when);
                ordered.extend(replies);
            }
            self.visible = ordered;
        } else {
            filtered.sort_by(|&a, &b| {
                let order = compare_messages(messages, a, b, column);
                if ascending { order } else { order.reverse() }
            });
            self.visible = filtered;
        }

        let items: Vec<ListItem> = self
            .visible
            .iter()
            .map(|&id| {
                let message = &self.messages[id];
                let mut item = ListItem::new("")
                    .image(if message.unread {
                        small_index::CLOSED
                    } else {
                        small_index::OPEN
                    })
                    .bold(message.unread)
                    .subitem("")
                    .subitem("")
                    .subitem("")
                    .subitem(if self.folder == Folder::Outbox {
                        message.to.clone()
                    } else {
                        message.from_name.to_owned()
                    })
                    .subitem(display_subject(self, id, message))
                    .subitem(message.when.label());
                item = match message.priority {
                    Priority::High => item.subitem_image(1, small_index::HIGH),
                    Priority::Low => item.subitem_image(1, small_index::LOW),
                    Priority::Normal => item,
                };
                if message.attachment.is_some() {
                    item = item.subitem_image(2, small_index::PAPERCLIP);
                }
                if message.flagged {
                    item = item.subitem_image(3, small_index::FLAG);
                }
                item
            })
            .collect();
        let selected = self
            .selected_id
            .and_then(|id| self.visible.iter().position(|&row| row == id));
        ui[self.list].set_items(items);
        ui[self.list].set_sort_indicator(Some(self.sort));
        ui[self.list].set_selected(selected);
        if selected.is_none() && self.selected_id.is_some() {
            self.selected_id = None;
        }
    }

    fn select_row(&mut self, ui: &mut Ui<Msg>, row: usize, arm_timer: bool) {
        let Some(&id) = self.visible.get(row) else {
            self.selected_id = None;
            if let Some(timer) = self.read_timer.take() {
                ui.kill_timer(timer);
            }
            ui[self.list].set_selected(None);
            self.update_header(ui, None);
            ui[self.preview].set_text("");
            return;
        };
        self.selected_id = Some(id);
        ui[self.list].set_selected(Some(row));
        self.update_header(ui, Some(id));
        if arm_timer {
            if let Some(timer) = self.read_timer.take() {
                ui.kill_timer(timer);
            }
            if self.messages[id].unread {
                let delay = self.read_delay;
                self.read_timer = Some(ui.set_timer(delay, Msg::ReadDue(id)));
            }
        }
    }

    fn activate_row(&mut self, ui: &mut Ui<Msg>, row: usize) {
        let Some(&id) = self.visible.get(row) else {
            return;
        };
        if self.folder.is_news()
            && self.messages[id].thread_root.is_none()
            && self
                .messages
                .iter()
                .any(|message| message.thread_root == Some(id))
        {
            if let Some(index) = self.collapsed_news.iter().position(|&root| root == id) {
                self.collapsed_news.remove(index);
            } else {
                self.collapsed_news.push(id);
            }
            self.rebuild_list(ui);
        }
    }

    fn read_due(&mut self, ui: &mut Ui<Msg>, id: usize) {
        self.read_timer = None;
        if let Some(message) = self.messages.get_mut(id)
            && message.unread
        {
            message.unread = false;
            self.refresh_tree(ui);
            self.rebuild_list(ui);
            self.update_title(ui);
            self.update_status(ui);
        }
    }

    fn delete_message(&mut self, ui: &mut Ui<Msg>) {
        let Some(id) = self.selected_id else {
            return;
        };
        if self.messages[id].folder == Folder::Deleted {
            return;
        }
        self.messages[id].folder = Folder::Deleted;
        self.messages[id].unread = false;
        self.selected_id = None;
        if let Some(timer) = self.read_timer.take() {
            ui.kill_timer(timer);
        }
        self.refresh_tree(ui);
        self.rebuild_list(ui);
        self.update_title(ui);
        self.update_status(ui);
        self.update_header(ui, None);
        ui[self.preview].set_text("");
        ui[self.status].set_text(0, "The message was moved to Deleted Items.");
    }

    fn print_message(&mut self, ui: &mut Ui<Msg>) {
        let text = if self.selected_id.is_some() {
            "The selected message would be printed now. Printing is not part of this demo."
        } else {
            "Select a message to print."
        };
        ui.message_dialog(
            self.main,
            text,
            "Print",
            MessageIcon::Information,
            MessageButtons::Ok,
            |_| Msg::Ignore,
        );
    }

    fn update_title(&mut self, ui: &mut Ui<Msg>) {
        let unread = if self.filter.is_some() {
            0
        } else {
            self.visible
                .iter()
                .filter(|&&id| self.messages[id].unread)
                .count()
        };
        self.title_text = if self.filter.is_some() {
            format!("Find Results - {} messages", self.visible.len())
        } else if unread > 0 {
            format!("{} - {} unread", self.folder.title(), unread)
        } else {
            self.folder.title().to_owned()
        };
        let text = self.title_text.clone();
        let theme = self.theme;
        let height = TITLE_HEIGHT;
        ui[self.title].draw(move |d| {
            let (top, bottom, ink) = match theme {
                ThemeChoice::Classic => (
                    Color::rgb(0x0a246a),
                    Color::rgb(0x3a6ea5),
                    Color::rgb(0xffffff),
                ),
                ThemeChoice::Xp => (
                    Color::rgb(0x1c4f9c),
                    Color::rgb(0x5b8fd4),
                    Color::rgb(0xffffff),
                ),
                ThemeChoice::Vista => (
                    Color::rgb(0xf4f8fc),
                    Color::rgb(0xd6e4f2),
                    Color::rgb(0x1a1a1a),
                ),
            };
            for y in 0..height {
                let t = y as f32 / (height - 1).max(1) as f32;
                d.fill_rect(Rect::new(0, y, 1600, 1), mix(top, bottom, t));
            }
            d.bold_text(Point::new(10, 2), text.clone(), ink);
        });
    }

    fn update_status(&mut self, ui: &mut Ui<Msg>) {
        let total = self.visible.len();
        let unread = self
            .visible
            .iter()
            .filter(|&&id| self.messages[id].unread)
            .count();
        let (first, second) = if self.filter.is_some() {
            (
                format!("{total} messages match the search"),
                format!("{unread} unread"),
            )
        } else if self.folder == Folder::Outbox {
            (
                format!("{} message(s) waiting to be sent", total),
                format!("{total} in Outbox"),
            )
        } else {
            (format!("{total} message(s)"), format!("{unread} unread"))
        };
        ui[self.status].set_text(0, first);
        ui[self.status].set_text(1, second);
        ui[self.status].set_text(2, "Online");
    }

    fn update_header(&mut self, ui: &mut Ui<Msg>, id: Option<usize>) {
        let has_message = id.is_some();
        for index in [1, 2, 3, 4, 5] {
            ui[self.toolbar].set_button_enabled(index, has_message);
        }
        let message = id.and_then(|id| self.messages.get(id)).cloned();
        let height = HEADER_HEIGHT;
        let draw = self.header;
        if let Some(message) = message {
            ui[self.preview].set_text(preview_body(&message));
            ui[draw].draw(move |d| {
                d.fill_rect(Rect::new(0, 0, 1600, height), PREVIEW_BAND);
                d.fill_rect(Rect::new(0, height - 1, 1600, 1), Color::rgb(0xa0a0a0));
                let line = |d: &mut bevel::Drawing, y: i32, label: &str, value: &str, x: i32| {
                    d.bold_text(Point::new(8, y), label, INK);
                    d.text(Point::new(x, y), value, INK);
                };
                line(
                    d,
                    6,
                    "From:",
                    &format!("{} <{}>", message.from_name, message.from_addr),
                    48,
                );
                line(d, 24, "To:", &message.to, 40);
                line(d, 42, "Subject:", &message.subject, 68);
            });
        } else {
            ui[self.preview].set_text("");
            ui[draw].draw(move |d| {
                d.fill_rect(Rect::new(0, 0, 1600, height), PREVIEW_BAND);
                d.fill_rect(Rect::new(0, height - 1, 1600, 1), Color::rgb(0xa0a0a0));
                d.bold_text(Point::new(8, 20), "No message selected", INK);
            });
        }
    }

    fn draw_contacts_title(&self, ui: &mut Ui<Msg>, canvas: Handle<Canvas<Msg>>) {
        ui[canvas].draw(|d| {
            d.fill_rect(Rect::new(0, 0, LEFT_WIDTH, 18), Color::rgb(0xe8e8e0));
            d.fill_rect(Rect::new(0, 17, LEFT_WIDTH, 1), Color::rgb(0xa0a0a0));
            d.bold_text(Point::new(6, 2), "Contacts", INK);
        });
    }

    /// The compose window opened by Create Mail and the three reply commands.
    fn open_compose(&mut self, ui: &mut Ui<Msg>, kind: ComposeKind) {
        if let Some(compose) = self.compose.take() {
            ui.close(compose.form);
        }
        let original = self.selected_id.map(|id| self.messages[id].clone());
        let (to, cc, subject, body) = self.compose_fields(kind, original.as_ref());
        let caption = if subject.trim().is_empty() {
            "New Message".to_owned()
        } else {
            subject.clone()
        };
        let images = glyphs::compose_toolbar_images();
        let mut form = ui
            .form()
            .caption(caption)
            .icon(glyphs::app_icon())
            .size(COMPOSE.0, COMPOSE.1)
            .position(60, 30)
            .on_close(Msg::ComposeClosed);
        let form_id = form.id();

        let toolbar = form.add(
            ToolBar::new()
                .with_images(images)
                .flat(true)
                .show_captions(true)
                .button_size(64, 44)
                .button(
                    ToolButton::new("Send")
                        .image(compose_toolbar_index::SEND)
                        .on_click(Msg::ComposeSend),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Cut")
                        .image(compose_toolbar_index::CUT)
                        .on_click(Msg::ComposeNoOp),
                )
                .button(
                    ToolButton::new("Copy")
                        .image(compose_toolbar_index::COPY)
                        .on_click(Msg::ComposeNoOp),
                )
                .button(
                    ToolButton::new("Paste")
                        .image(compose_toolbar_index::PASTE)
                        .on_click(Msg::ComposeNoOp),
                )
                .button(
                    ToolButton::new("Undo")
                        .image(compose_toolbar_index::UNDO)
                        .on_click(Msg::ComposeNoOp),
                )
                .button(ToolButton::separator())
                .button(
                    ToolButton::new("Check")
                        .image(compose_toolbar_index::CHECK)
                        .on_click(Msg::ComposeCheck),
                )
                .button(
                    ToolButton::new("Spelling")
                        .image(compose_toolbar_index::SPELLING)
                        .on_click(Msg::ComposeSpelling),
                )
                .button(
                    ToolButton::new("Attach")
                        .image(compose_toolbar_index::ATTACH)
                        .on_click(Msg::ComposeAttach),
                )
                .button(
                    ToolButton::drop_down("Priority", priority_menu())
                        .image(compose_toolbar_index::PRIORITY),
                ),
        );

        let fields = form.add(
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 100, 94)
                .bevel_outer(Bevel::None),
        );
        form.add_to(fields, Label::new("&To:").bounds(8, 9, 30, 14));
        let to_edit = form.add_to(fields, Edit::new(to).bounds(42, 6, 472, 21));
        form.add_to(
            fields,
            Button::new("&Address Book")
                .bounds(520, 5, 84, 23)
                .on_click(Msg::ComposeNoOp),
        );
        form.add_to(fields, Label::new("&Cc:").bounds(8, 37, 30, 14));
        let cc_edit = form.add_to(fields, Edit::new(cc).bounds(42, 34, 472, 21));
        form.add_to(
            fields,
            Button::new("&Address Book")
                .bounds(520, 33, 84, 23)
                .on_click(Msg::ComposeNoOp),
        );
        form.add_to(fields, Label::new("S&ubject:").bounds(8, 65, 54, 14));
        let subject_edit = form.add_to(
            fields,
            Edit::new(subject)
                .bounds(62, 62, 542, 21)
                .on_change(Msg::ComposeSubject),
        );

        let format_panel = form.add(
            Panel::new()
                .align(Align::Top)
                .bounds(0, 0, 100, 28)
                .bevel_outer(Bevel::None),
        );
        form.add_to(
            format_panel,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["bevel UI Sans", "bevel XP Sans", "bevel Caption Sans"])
                .with_selected(0)
                .bounds(4, 3, 130, 21)
                .on_change(|_| Msg::Ignore),
        );
        form.add_to(
            format_panel,
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["8", "9", "10", "11", "12", "14"])
                .with_selected(2)
                .bounds(138, 3, 52, 21)
                .on_change(|_| Msg::Ignore),
        );
        let format = form.add_to(
            format_panel,
            ToolBar::new()
                .with_images(glyphs::format_images())
                .flat(true)
                .align(Align::None)
                .bounds(198, 3, 400, 22)
                .button(ToolButton::check("Bold").image(format_index::BOLD))
                .button(ToolButton::check("Italic").image(format_index::ITALIC))
                .button(ToolButton::check("Underline").image(format_index::UNDERLINE))
                .button(ToolButton::separator())
                .button(
                    ToolButton::check("Align Left")
                        .image(format_index::ALIGN_LEFT)
                        .grouped(true),
                )
                .button(
                    ToolButton::check("Align Center")
                        .image(format_index::ALIGN_CENTER)
                        .grouped(true),
                )
                .button(
                    ToolButton::check("Align Right")
                        .image(format_index::ALIGN_RIGHT)
                        .grouped(true),
                )
                .button(ToolButton::separator())
                .button(ToolButton::check("Bullets").image(format_index::BULLETS)),
        );

        let status = form.add(
            StatusBar::new()
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("Priority: Normal").width(120)),
        );
        let body = form.add(
            Memo::new(body)
                .word_wrap(true)
                .with_scroll_bars(ScrollBars::Vertical)
                .align(Align::Client),
        );

        if let Some(compose) = &mut self.compose {
            compose.form = form_id;
        }
        let priority = Priority::Normal;
        let attachment = None;
        self.compose = Some(Compose {
            form: form_id,
            to: to_edit,
            cc: cc_edit,
            subject: subject_edit,
            body,
            status,
            priority,
            attachment,
        });
        let _ = toolbar;
        let _ = format;
        if let Some(compose) = &self.compose {
            ui.focus(compose.to);
        }
    }

    /// The To/Cc/Subject/body a new compose starts with.
    fn compose_fields(
        &self,
        kind: ComposeKind,
        original: Option<&Message>,
    ) -> (String, String, String, String) {
        let Some(original) = original else {
            return (String::new(), String::new(), String::new(), String::new());
        };
        let prefix = match kind {
            ComposeKind::New => {
                return (String::new(), String::new(), String::new(), String::new());
            }
            ComposeKind::Reply | ComposeKind::ReplyAll => "Re: ",
            ComposeKind::Forward => "Fwd: ",
        };
        let subject = if original
            .subject
            .to_lowercase()
            .starts_with(&prefix.to_lowercase())
        {
            original.subject.clone()
        } else {
            format!("{prefix}{}", original.subject)
        };
        let to = if kind == ComposeKind::Forward {
            String::new()
        } else {
            original.from_addr.to_owned()
        };
        let cc = if kind == ComposeKind::ReplyAll
            && !original.to.contains(ME_ADDR)
            && !original.to.contains(original.from_addr)
        {
            original.to.clone()
        } else {
            String::new()
        };
        let mut quoted = String::new();
        quoted.push_str("\n\n----- Original Message -----\n");
        quoted.push_str(&format!(
            "From: {} <{}>\nSent: {}\nTo: {}\nSubject: {}\n\n",
            original.from_name,
            original.from_addr,
            original.when.label(),
            original.to,
            original.subject
        ));
        for line in original.body.lines() {
            quoted.push_str("> ");
            quoted.push_str(line);
            quoted.push('\n');
        }
        (to, cc.clone(), subject, quoted)
    }

    fn send_compose(&mut self, ui: &mut Ui<Msg>) {
        let Some(compose) = self.compose.take() else {
            return;
        };
        let to = ui[compose.to].text().trim().to_owned();
        let cc = ui[compose.cc].text().trim().to_owned();
        let subject = ui[compose.subject].text().to_owned();
        let body = ui[compose.body].text().to_owned();
        if to.is_empty() {
            self.compose = Some(compose);
            if let Some(compose) = &self.compose {
                ui.message_dialog(
                    compose.form,
                    "Please specify at least one recipient before sending this message.",
                    "Bevel Mail",
                    MessageIcon::Warning,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            return;
        }
        let message = Message {
            folder: Folder::Outbox,
            from_name: ME_NAME,
            from_addr: ME_ADDR,
            to: if cc.is_empty() {
                to
            } else {
                format!("{to}, {cc}")
            },
            subject: if subject.trim().is_empty() {
                "(no subject)".to_owned()
            } else {
                subject
            },
            body,
            when: When::NOW,
            unread: false,
            flagged: false,
            priority: compose.priority,
            attachment: compose.attachment,
            thread_root: None,
        };
        self.messages.push(message);
        ui.close(compose.form);
        self.refresh_tree(ui);
        self.rebuild_list(ui);
        self.update_title(ui);
        self.update_status(ui);
        ui[self.status].set_text(0, "The message was placed in your Outbox.");
    }

    fn set_priority(&mut self, ui: &mut Ui<Msg>, priority: Priority) {
        if let Some(compose) = &mut self.compose {
            compose.priority = priority;
            ui[compose.status].set_text(
                1,
                format!(
                    "Priority: {}",
                    match priority {
                        Priority::High => "High",
                        Priority::Normal => "Normal",
                        Priority::Low => "Low",
                    }
                ),
            );
        }
    }

    fn attach(&mut self, ui: &mut Ui<Msg>) {
        if let Some(compose) = &mut self.compose {
            compose.attachment = Some("bevel-notes.txt");
            ui[compose.status].set_text(0, "Attached: bevel-notes.txt");
        }
    }

    fn contact_compose(&mut self, ui: &mut Ui<Msg>, row: usize) {
        let Some(&index) = sorted_contacts().get(row) else {
            return;
        };
        let contact = CONTACTS[index];
        self.open_compose(ui, ComposeKind::New);
        if let Some(compose) = &self.compose {
            ui[compose.to].set_text(contact.email);
        }
    }

    fn start_send_recv(&mut self, ui: &mut Ui<Msg>) {
        if self.sendrecv.is_some() {
            return;
        }
        let mut form = ui
            .form()
            .caption("Send and Receive")
            .icon(glyphs::app_icon())
            .size(400, 300)
            .position(280, 150)
            .on_close(Msg::SendRecvClosed);
        let form_id = form.id();
        form.add(
            Label::new("Tasks")
                .show_accel_char(false)
                .bounds(12, 10, 120, 16),
        );
        let bar = form.add(ProgressBar::horizontal().bounds(12, 32, 376, 16));
        let status = form.add(
            Label::new("Connecting to mail.bevel.example...")
                .show_accel_char(false)
                .bounds(12, 54, 376, 26),
        );
        form.add(
            CheckBox::new("&Hang up when finished")
                .checked(true)
                .bounds(12, 86, 180, 17),
        );
        let details_button = form.add(
            Button::new("Details >>")
                .bounds(300, 82, 88, 23)
                .on_click(Msg::SendRecvDetails),
        );
        let details = form.add(
            ListBox::new()
                .bounds(12, 112, 376, 176)
                .visible(false)
                .on_change(|_| Msg::Ignore),
        );
        let timer = ui.set_timer(Duration::from_millis(80), Msg::SendRecvTick);
        self.sendrecv = Some(SendRecv {
            form: form_id,
            bar,
            status,
            details,
            details_button,
            details_shown: false,
            progress: 0,
            timer,
            lines: 0,
        });
    }

    fn send_recv_tick(&mut self, ui: &mut Ui<Msg>) {
        let Some(dialog) = &mut self.sendrecv else {
            return;
        };
        dialog.progress = (dialog.progress + 10).min(100);
        let progress = dialog.progress;
        ui[dialog.bar].set_position(progress);
        let outbox = self
            .messages
            .iter()
            .filter(|message| message.folder == Folder::Outbox)
            .count();
        let lines = if progress >= 90 {
            vec![
                "Connecting to mail.bevel.example...".to_owned(),
                "Checking for new messages...".to_owned(),
                format!("Sending {outbox} message(s) from the Outbox..."),
                "Updating the folder list...".to_owned(),
            ]
        } else if progress >= 60 {
            vec![
                "Connecting to mail.bevel.example...".to_owned(),
                "Checking for new messages...".to_owned(),
                format!("Sending {outbox} message(s) from the Outbox..."),
            ]
        } else if progress >= 30 {
            vec![
                "Connecting to mail.bevel.example...".to_owned(),
                "Checking for new messages...".to_owned(),
            ]
        } else {
            vec!["Connecting to mail.bevel.example...".to_owned()]
        };
        if lines.len() != dialog.lines {
            dialog.lines = lines.len();
            ui[dialog.details].set_items(lines);
        }
        ui[dialog.status].set_caption(match progress {
            0..30 => "Connecting to mail.bevel.example...",
            30..60 => "Checking for new messages...",
            60..90 => "Sending messages from the Outbox...",
            _ => "Updating the folder list...",
        });
        if progress >= 100 {
            ui.kill_timer(dialog.timer);
            let form = dialog.form;
            self.sendrecv = None;
            ui.close(form);
            for message in &mut self.messages {
                if message.folder == Folder::Outbox {
                    message.folder = Folder::Sent;
                    message.unread = false;
                }
            }
            self.refresh_tree(ui);
            self.rebuild_list(ui);
            self.update_title(ui);
            self.update_status(ui);
            ui[self.status].set_text(
                0,
                "Send and receive is complete. Messages were moved to Sent Items.",
            );
        }
    }

    fn toggle_details(&mut self, ui: &mut Ui<Msg>) {
        if let Some(dialog) = &mut self.sendrecv {
            dialog.details_shown = !dialog.details_shown;
            ui[dialog.details].set_visible(dialog.details_shown);
            ui[dialog.details_button].set_caption(if dialog.details_shown {
                "Details <<"
            } else {
                "Details >>"
            });
        }
    }

    fn open_find(&mut self, ui: &mut Ui<Msg>) {
        if let Some(find) = &self.find {
            ui.focus(find.subject);
            return;
        }
        let mut form = ui
            .form()
            .caption("Find Message")
            .size(430, 330)
            .border(BorderStyle::Dialog)
            .centered()
            .on_close(Msg::FindClosed);
        let form_id = form.id();
        form.add(bevel::GroupBox::new("Look for").bounds(10, 8, 406, 190));
        let field = |form: &mut bevel::FormBuilder<'_, Msg>,
                     y: i32,
                     label: &str,
                     value: &str|
         -> Handle<Edit<Msg>> {
            form.add(Label::new(label).bounds(20, y + 4, 70, 14));
            form.add(
                Edit::new(value)
                    .bounds(92, y, 314, 21)
                    .on_change(|_| Msg::Ignore),
            )
        };
        let from = field(&mut form, 30, "&From:", "");
        let sent_to = field(&mut form, 58, "Sent &to:", "");
        let subject = field(&mut form, 86, "S&ubject:", "");
        let body = field(&mut form, 114, "&Message:", "");
        form.add(bevel::GroupBox::new("Received").bounds(10, 204, 406, 56));
        form.add(Label::new("&After:").bounds(20, 224, 44, 14));
        let after = form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .with_date(Some(Date::new(2026, 12, 1)))
                .today(Date::new(2026, 12, 14))
                .bounds(70, 220, 140, 21)
                .on_change(|_| Msg::Ignore),
        );
        form.add(Label::new("&Before:").bounds(222, 224, 48, 14));
        let before = form.add(
            DateTimePicker::new(DtpStyle::ShortDate)
                .with_date(Some(Date::new(2026, 12, 31)))
                .today(Date::new(2026, 12, 14))
                .bounds(274, 220, 140, 21)
                .on_change(|_| Msg::Ignore),
        );
        form.add(
            Button::new("Find &Now")
                .default(true)
                .bounds(10, 268, 88, 23)
                .on_click(Msg::FindNow),
        );
        form.add(
            Button::new("&New Search")
                .bounds(104, 268, 88, 23)
                .on_click(Msg::FindNewSearch),
        );
        form.add(
            Button::new("&Close")
                .cancel(true)
                .bounds(332, 268, 84, 23)
                .on_click(Msg::FindClose),
        );
        self.find = Some(FindState {
            form: form_id,
            from,
            sent_to,
            subject,
            body,
            after,
            before,
        });
        if let Some(find) = &self.find {
            ui.focus(find.subject);
        }
    }

    fn apply_find(&mut self, ui: &mut Ui<Msg>) {
        let Some(find) = &self.find else {
            return;
        };
        self.filter = Some(Filter {
            from: ui[find.from].text().to_owned(),
            sent_to: ui[find.sent_to].text().to_owned(),
            subject: ui[find.subject].text().to_owned(),
            body: ui[find.body].text().to_owned(),
            after: ui[find.after].date(),
            before: ui[find.before].date(),
        });
        self.rebuild_list(ui);
        self.update_title(ui);
        self.update_status(ui);
        ui[self.tree].set_selected(None);
        self.selected_id = None;
        self.update_header(ui, None);
        ui[self.preview].set_text("");
    }

    fn new_search(&mut self, ui: &mut Ui<Msg>) {
        if let Some(find) = &self.find {
            ui[find.from].set_text("");
            ui[find.sent_to].set_text("");
            ui[find.subject].set_text("");
            ui[find.body].set_text("");
            ui.focus(find.subject);
        }
        self.filter = None;
        self.rebuild_list(ui);
        self.update_title(ui);
        self.update_status(ui);
    }

    fn close_find(&mut self, ui: &mut Ui<Msg>) {
        if let Some(find) = self.find.take() {
            ui.close(find.form);
        }
    }

    fn open_options(&mut self, ui: &mut Ui<Msg>) {
        if self.options.is_some() {
            return;
        }
        let mut form = ui
            .form()
            .caption("Options")
            .icon(glyphs::app_icon())
            .size(480, 440)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::OptionsResult);
        let form_id = form.id();
        let pages = form.add(
            PageControl::new()
                .bounds(6, 6, 468, 366)
                .on_change(Msg::OptionsPage),
        );
        for tab in [
            "General",
            "Read",
            "Send",
            "Compose",
            "Signatures",
            "Security",
            "Connection",
            "Maintenance",
        ] {
            let sheet = form.add_to(pages, TabSheet::new(tab));
            let page = form.add_to(
                sheet,
                Panel::new().align(Align::Client).bevel_outer(Bevel::None),
            );
            match tab {
                "General" => {
                    form.add_to(
                        page,
                        CheckBox::new("Check for new messages every")
                            .checked(true)
                            .bounds(14, 16, 220, 17),
                    );
                    form.add_to(
                        page,
                        SpinEdit::new()
                            .range(1, 120)
                            .with_value(10)
                            .bounds(238, 14, 50, 21),
                    );
                    form.add_to(page, Label::new("minutes").bounds(294, 18, 60, 14));
                    form.add_to(
                        page,
                        CheckBox::new("Play a sound when new mail arrives")
                            .checked(true)
                            .bounds(14, 46, 260, 17),
                    );
                    form.add_to(
                        page,
                        CheckBox::new("Make Bevel Mail the default mail program")
                            .bounds(14, 72, 300, 17),
                    );
                }
                "Read" => {
                    form.add_to(
                        page,
                        CheckBox::new("Mark messages read after")
                            .checked(true)
                            .bounds(14, 16, 190, 17),
                    );
                    form.add_to(
                        page,
                        SpinEdit::new()
                            .range(1, 60)
                            .with_value(5)
                            .bounds(208, 14, 50, 21),
                    );
                    form.add_to(page, Label::new("seconds").bounds(264, 18, 60, 14));
                    form.add_to(
                        page,
                        CheckBox::new("Automatically show the message preview")
                            .checked(true)
                            .bounds(14, 46, 280, 17),
                    );
                    form.add_to(
                        page,
                        bevel::RadioButton::new("Read all messages as plain text")
                            .checked(true)
                            .bounds(14, 78, 280, 17),
                    );
                }
                _ => {
                    form.add_to(
                        page,
                        Label::new("These settings are not part of this demo.")
                            .show_accel_char(false)
                            .bounds(14, 20, 320, 14),
                    );
                }
            }
        }
        form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(297, 384, 75, 23),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(379, 384, 75, 23),
        );
        self.options = Some(Options {
            form: form_id,
            pages,
        });
    }

    fn close_options(&mut self, ui: &mut Ui<Msg>) {
        if let Some(options) = self.options.take() {
            ui.close(options.form);
        }
    }

    fn open_address_book(&mut self, ui: &mut Ui<Msg>) {
        if self.address_book.is_some() {
            return;
        }
        let mut contacts: Vec<usize> = (0..CONTACTS.len()).collect();
        contacts.sort_by_key(|&index| CONTACTS[index].name);
        let mut form = ui
            .form()
            .caption("Address Book")
            .icon(glyphs::app_icon())
            .size(520, 340)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::AddressBookResult);
        let form_id = form.id();
        form.add(Label::new("&Show names from:").bounds(10, 10, 120, 14));
        form.add(
            ComboBox::new()
                .style(ComboStyle::DropDownList)
                .items(["Main Identity"])
                .with_selected(0)
                .bounds(134, 6, 200, 21)
                .on_change(|_| Msg::Ignore),
        );
        let items = contacts.iter().map(|&index| {
            let contact = CONTACTS[index];
            ListItem::new(contact.name)
                .image(small_index::CONTACT)
                .subitem(contact.email)
                .subitem(contact.phone)
        });
        let list = form.add(
            ListView::new()
                .with_images(glyphs::list_images())
                .row_select(true)
                .items(items)
                .column(Column::new("Name").with_width(150))
                .column(Column::new("E-mail Address").with_width(200))
                .column(Column::new("Phone").with_width(110))
                .bounds(10, 34, 500, 238)
                .on_change(|_| Msg::Ignore)
                .on_activate(|_| Msg::AddressProperties),
        );
        form.add(
            Button::new("&Properties")
                .bounds(10, 280, 88, 23)
                .on_click(Msg::AddressProperties),
        );
        form.add(
            Button::new("&New Contact")
                .enabled(false)
                .bounds(104, 280, 96, 23)
                .on_click(Msg::AddressProperties),
        );
        form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(335, 280, 75, 23),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(417, 280, 75, 23),
        );
        self.address_book = Some(AddressBook {
            form: form_id,
            list,
            contacts,
        });
    }

    fn open_address_properties(&mut self, ui: &mut Ui<Msg>) {
        let Some(book) = &self.address_book else {
            return;
        };
        let Some(row) = ui[book.list].selected() else {
            return;
        };
        let Some(&index) = book.contacts.get(row) else {
            return;
        };
        let contact = CONTACTS[index];
        let owner = book.form;
        let mut form = ui
            .form()
            .caption("Properties")
            .size(360, 210)
            .border(BorderStyle::Dialog)
            .modal(owner)
            .centered()
            .on_result(Msg::AddressPropertiesResult);
        form.add(Label::new("&Name:").bounds(12, 16, 60, 14));
        form.add(
            Edit::new(contact.name)
                .read_only(true)
                .bounds(78, 12, 264, 21),
        );
        form.add(Label::new("&E-mail:").bounds(12, 48, 60, 14));
        form.add(
            Edit::new(contact.email)
                .read_only(true)
                .bounds(78, 44, 264, 21),
        );
        form.add(Label::new("&Phone:").bounds(12, 80, 60, 14));
        form.add(
            Edit::new(contact.phone)
                .read_only(true)
                .bounds(78, 76, 140, 21),
        );
        form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .cancel(true)
                .bounds(265, 138, 75, 23),
        );
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, theme: ThemeChoice) {
        self.theme = theme;
        ui.set_theme(theme.build());
        ui.set_menu(self.main, Some(main_menu(theme)));
        self.update_title(ui);
        self.update_header(ui, self.selected_id);
    }
}

/// Which compose command opened the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ComposeKind {
    New,
    Reply,
    ReplyAll,
    Forward,
}

fn display_subject(mail: &Mail, id: usize, message: &Message) -> String {
    if mail.folder.is_news() && mail.filter.is_none() {
        if message.thread_root.is_none()
            && mail
                .messages
                .iter()
                .any(|candidate| candidate.thread_root == Some(id))
        {
            return format!(
                "{} {}",
                if mail.collapsed_news.contains(&id) {
                    "+"
                } else {
                    "-"
                },
                message.subject
            );
        }
        if message.thread_root.is_some() {
            return format!("      {}", message.subject);
        }
    }
    message.subject.clone()
}

fn sorted_contacts() -> Vec<usize> {
    let mut contacts: Vec<usize> = (0..CONTACTS.len()).collect();
    contacts.sort_by_key(|&index| CONTACTS[index].name);
    contacts
}

fn compare_messages(messages: &[Message], a: usize, b: usize, column: usize) -> std::cmp::Ordering {
    let (a, b) = (&messages[a], &messages[b]);
    match column {
        0 => a.unread.cmp(&b.unread),
        1 => a.priority.cmp(&b.priority),
        2 => a.attachment.is_some().cmp(&b.attachment.is_some()),
        3 => a.flagged.cmp(&b.flagged),
        4 => a.from_name.to_lowercase().cmp(&b.from_name.to_lowercase()),
        5 => a.subject.to_lowercase().cmp(&b.subject.to_lowercase()),
        _ => a.when.cmp(&b.when),
    }
}

fn preview_body(message: &Message) -> String {
    if let Some(name) = message.attachment {
        format!("{}\n\n[Attachment: {name}]", message.body)
    } else {
        message.body.clone()
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color::new(f(a.r, b.r), f(a.g, b.g), f(a.b, b.b), 255)
}

fn priority_menu() -> Menu<Msg> {
    Menu::new()
        .item(MenuItem::new("&High").on_click(Msg::ComposePriority(Priority::High)))
        .item(MenuItem::new("&Normal").on_click(Msg::ComposePriority(Priority::Normal)))
        .item(MenuItem::new("&Low").on_click(Msg::ComposePriority(Priority::Low)))
}

fn create_menu() -> Menu<Msg> {
    Menu::new()
        .item(MenuItem::new("&New Message").on_click(Msg::NewMessage))
        .item(MenuItem::new("New &News Message").on_click(Msg::NewMessage))
}

fn send_recv_menu() -> Menu<Msg> {
    Menu::new()
        .item(MenuItem::new("Send and Receive &All").on_click(Msg::SendRecv))
        .item(MenuItem::new("&Send All").on_click(Msg::SendRecv))
}

fn find_menu() -> Menu<Msg> {
    Menu::new()
        .item(MenuItem::new("&Find Message...").on_click(Msg::Find))
        .item(MenuItem::new("Find &Next").on_click(Msg::FindNext))
}

fn theme_item(caption: &str, choice: ThemeChoice, current: ThemeChoice) -> MenuItem<Msg> {
    MenuItem::new(caption)
        .checked(choice == current)
        .on_click(Msg::Theme(choice))
}

fn main_menu(theme: ThemeChoice) -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New Message")
                        .with_shortcut(Shortcut::ctrl('n'))
                        .on_click(Msg::NewMessage),
                )
                .item(
                    MenuItem::new("Send and &Receive")
                        .with_shortcut(Shortcut::key(Key::F(5)))
                        .on_click(Msg::SendRecv),
                )
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&Edit",
            Menu::new()
                .item(
                    MenuItem::new("&Find Message...")
                        .with_shortcut(Shortcut::ctrl('f'))
                        .on_click(Msg::Find),
                )
                .item(
                    MenuItem::new("&Delete Message")
                        .with_shortcut(Shortcut::ctrl('d'))
                        .on_click(Msg::Delete),
                ),
        )
        .submenu(
            "&View",
            Menu::new().submenu(
                "&Theme",
                Menu::new()
                    .item(theme_item("&Classic", ThemeChoice::Classic, theme))
                    .item(theme_item("&XP Luna", ThemeChoice::Xp, theme))
                    .item(theme_item("&Vista", ThemeChoice::Vista, theme)),
            ),
        )
        .submenu(
            "&Tools",
            Menu::new()
                .item(MenuItem::new("&Address Book...").on_click(Msg::Addresses))
                .item(MenuItem::new("&Options...").on_click(Msg::Options)),
        )
        .submenu(
            "&Message",
            Menu::new()
                .item(
                    MenuItem::new("&Reply")
                        .with_shortcut(Shortcut::ctrl('r'))
                        .on_click(Msg::Reply),
                )
                .item(
                    MenuItem::new("Reply to &All")
                        .with_shortcut(Shortcut::ctrl('e'))
                        .on_click(Msg::ReplyAll),
                )
                .item(MenuItem::new("&Forward").on_click(Msg::Forward))
                .separator()
                .item(MenuItem::new("&Delete").on_click(Msg::Delete))
                .item(MenuItem::new("&Print").on_click(Msg::Print)),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Bevel Mail").on_click(Msg::About)),
        )
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_MAIL_THEME")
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
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(search) = web_sys::window().and_then(|window| window.location().search().ok()) {
            for pair in search.trim_start_matches('?').split('&') {
                if let Some(name) = pair.strip_prefix("theme=")
                    && let Some(theme) = theme_named(&name.replace("%20", " "))
                {
                    return theme;
                }
            }
        }
    }
    ThemeChoice::Classic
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

    pub fn load(file: &str) -> Option<Font> {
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
        dirs.into_iter().find_map(|dir| {
            let bytes = std::fs::read(dir.join(file)).ok()?;
            Font::from_bytes(&bytes).ok()
        })
    }
}

#[cfg(target_arch = "wasm32")]
mod theme_fonts {
    use bevel::Font;

    pub const FAMILIES: [(&str, &str); 4] = [
        ("bevel XP Sans", "bevel-xp-sans.bvf"),
        ("bevel UI Sans", "bevel-ui-sans.bvf"),
        ("bevel Vista UI Sans", "bevel-vista-sans.bvf"),
        ("bevel Caption Sans", "bevel-caption-sans.bvf"),
    ];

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
            _ => return None,
        };
        Font::from_bytes(bytes).ok()
    }
}

fn register_theme_fonts<M: Send + 'static>(ui: &mut Ui<M>) {
    let mut missing = Vec::new();
    for (family, file) in theme_fonts::FAMILIES {
        match theme_fonts::load(file) {
            Some(font) => ui.set_theme_font(family, font),
            None => missing.push(family),
        }
    }
    if !missing.is_empty() {
        log::warn!(
            "theme fonts not found ({}); falling back to the bundled face",
            missing.join(", ")
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<Mail>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Mail>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
