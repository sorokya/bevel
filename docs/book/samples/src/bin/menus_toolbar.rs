//! Menus, a toolbar with images, a status bar and a context menu.

use bevel::{
    Align, Application, FormId, Handle, Image, ImageList, Memo, Menu, MenuItem, Point, ScrollBars,
    Shortcut, StatusBar, StatusPanel, ToolBar, ToolButton, Ui,
};

#[derive(Clone)]
pub enum Msg {
    New,
    Open,
    Save,
    Bold(bool),
    ToggleStatus,
    ToggleToolbar,
    About,
    ContextMenu(Point),
    InsertNote,
}

fn icon(foreground: [u8; 4], background: [u8; 4]) -> Image {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let mark = (x == 3 && (3..13).contains(&y))
                || (y == 12 && (3..13).contains(&x))
                || (x + y > 18 && x + y < 24 && (5..11).contains(&x));
            pixels.extend_from_slice(if mark { &foreground } else { &background });
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

fn icons() -> ImageList {
    let mut list = ImageList::new(16, 16);
    list.push(icon([0xff, 0xff, 0xff, 0xff], [0x20, 0x50, 0x90, 0xff]));
    list.push(icon([0x20, 0x20, 0x20, 0xff], [0xe8, 0xd8, 0x80, 0xff]));
    list.push(icon([0xff, 0xff, 0xff, 0xff], [0x30, 0x80, 0x40, 0xff]));
    list
}

fn menu_bar() -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&New")
                        .with_shortcut(Shortcut::ctrl('n'))
                        .image(0)
                        .on_click(Msg::New),
                )
                .item(
                    MenuItem::new("&Open...")
                        .with_shortcut(Shortcut::ctrl('o'))
                        .image(1)
                        .on_click(Msg::Open),
                )
                .item(
                    MenuItem::new("&Save")
                        .with_shortcut(Shortcut::ctrl('s'))
                        .image(2)
                        .on_click(Msg::Save),
                )
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::New)),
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
                    MenuItem::new("&Status bar")
                        .checked(true)
                        .on_click(Msg::ToggleStatus),
                ),
        )
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About").on_click(Msg::About)),
        )
}

pub struct App {
    form: FormId,
    toolbar: Handle<ToolBar<Msg>>,
    status: Handle<StatusBar<Msg>>,
    memo: Handle<Memo<Msg>>,
    show_status: bool,
    show_toolbar: bool,
}

impl Application for App {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        let mut form = ui
            .form()
            .caption("Notes - menus and toolbars")
            .size(640, 420)
            .menu(menu_bar())
            .on_context_menu(Msg::ContextMenu);
        let form_id = form.id();
        let list = icons();
        form.ui().set_menu_images(list.clone());

        let toolbar = form.add(
            ToolBar::new()
                .align(Align::Top)
                .with_images(list)
                .show_captions(true)
                .button(
                    ToolButton::new("New")
                        .image(0)
                        .hint("New note")
                        .on_click(Msg::New),
                )
                .button(
                    ToolButton::new("Open")
                        .image(1)
                        .hint("Open")
                        .on_click(Msg::Open),
                )
                .button(
                    ToolButton::check("Bold")
                        .image(2)
                        .hint("Bold")
                        .on_click(Msg::Bold(true)),
                )
                .button(ToolButton::separator())
                .button(ToolButton::drop_down(
                    "Insert",
                    Menu::new().item(MenuItem::new("Note").on_click(Msg::InsertNote)),
                )),
        );
        let memo = form.add(
            Memo::new("A short note about the release.\n")
                .align(Align::Client)
                .with_scroll_bars(ScrollBars::Both)
                .on_change(|_| Msg::Save),
        );
        let status = form.add(
            StatusBar::new()
                .align(Align::Bottom)
                .panel(StatusPanel::new("Ready").spring())
                .panel(StatusPanel::new("Ln 1, Col 1").width(110)),
        );

        App {
            form: form_id,
            toolbar,
            status,
            memo,
            show_status: true,
            show_toolbar: true,
        }
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        match message {
            Msg::New => ui[self.memo].set_text(""),
            Msg::Open | Msg::Save => {}
            Msg::Bold(on) => ui[self.toolbar].set_down(2, on),
            Msg::ToggleStatus => {
                self.show_status = !self.show_status;
                let show = self.show_status;
                ui[self.status].set_visible(show);
                if let Some(file) = ui
                    .menu_mut(self.form)
                    .and_then(|menu| menu.items_mut().get_mut(1))
                    && let Some(items) = file.submenu_mut()
                {
                    items.items_mut()[1].set_checked(show);
                }
            }
            Msg::ToggleToolbar => {
                self.show_toolbar = !self.show_toolbar;
                let show = self.show_toolbar;
                ui[self.toolbar].set_visible(show);
                if let Some(file) = ui
                    .menu_mut(self.form)
                    .and_then(|menu| menu.items_mut().get_mut(1))
                    && let Some(items) = file.submenu_mut()
                {
                    items.items_mut()[0].set_checked(show);
                }
            }
            Msg::About => {
                let form = self.form;
                ui.message_dialog(
                    form,
                    "Notes 1.0\nA small bevel example.",
                    "About Notes",
                    bevel::MessageIcon::Information,
                    bevel::MessageButtons::Ok,
                    |_| Msg::Save,
                );
            }
            Msg::ContextMenu(point) => {
                let menu = Menu::new()
                    .item(MenuItem::new("&Insert note").on_click(Msg::InsertNote))
                    .separator()
                    .item(MenuItem::new("&About").on_click(Msg::About));
                ui.popup_menu(self.form, menu, point);
            }
            Msg::InsertNote => {}
        }
    }
}

fn main() -> Result<(), bevel::Error> {
    bevel::run::<App>()
}
