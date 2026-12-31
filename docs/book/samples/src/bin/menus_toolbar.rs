//! Menus, a toolbar with images, a status bar and a context menu.

use bevel::{
    Align, Application, Bevel, FormId, Handle, Image, ImageList, Memo, Menu, MenuItem, Panel,
    Point, ScrollBars, Shortcut, StatusBar, StatusPanel, ToolBar, ToolButton, Ui,
};

const WIDTH: i32 = 560;
const HEIGHT: i32 = 330;
const MARGIN: i32 = 11;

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

fn put(pixels: &mut [u8], x: i32, y: i32, color: [u8; 4]) {
    if (0..16).contains(&x) && (0..16).contains(&y) {
        let at = ((y * 16 + x) * 4) as usize;
        pixels[at..at + 4].copy_from_slice(&color);
    }
}

fn icon(kind: &str) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    let outline = [0x40, 0x40, 0x40, 0xff];
    match kind {
        "new" => {
            for y in 2..14 {
                for x in 3..12 {
                    put(&mut pixels, x, y, [0xf8, 0xf8, 0xf8, 0xff]);
                }
            }
            for y in 2..14 {
                put(&mut pixels, 3, y, outline);
                put(&mut pixels, 11, y, outline);
            }
            for x in 3..12 {
                put(&mut pixels, x, 2, outline);
                put(&mut pixels, x, 13, outline);
            }
            for i in 0..4 {
                put(&mut pixels, 7 + i, 4 + i, [0x30, 0x60, 0xb0, 0xff]);
                put(&mut pixels, 8 + i, 4 + i, [0x30, 0x60, 0xb0, 0xff]);
            }
            for y in 9..12 {
                put(&mut pixels, 7, y, [0x20, 0x80, 0x30, 0xff]);
            }
            for x in 6..10 {
                put(&mut pixels, x, 10, [0x20, 0x80, 0x30, 0xff]);
            }
        }
        "open" => {
            for x in 2..8 {
                put(&mut pixels, x, 4, outline);
                put(&mut pixels, x, 5, [0xe8, 0xc0, 0x50, 0xff]);
            }
            for y in 5..13 {
                for x in 1..14 {
                    put(&mut pixels, x, y, [0xf0, 0xd0, 0x60, 0xff]);
                }
                put(&mut pixels, 1, y, outline);
                put(&mut pixels, 13, y, outline);
            }
            for x in 1..14 {
                put(&mut pixels, x, 13, outline);
            }
            for y in 7..12 {
                for x in 3..12 {
                    put(&mut pixels, x, y, [0xff, 0xf0, 0xa0, 0xff]);
                }
            }
        }
        "save" => {
            for y in 2..14 {
                for x in 2..14 {
                    put(&mut pixels, x, y, [0x28, 0x50, 0x98, 0xff]);
                }
            }
            for y in 5..12 {
                for x in 4..12 {
                    put(&mut pixels, x, y, [0xe8, 0xf0, 0xff, 0xff]);
                }
            }
            for x in 4..12 {
                put(&mut pixels, x, 5, [0x20, 0x20, 0x20, 0xff]);
                put(&mut pixels, x, 11, [0x20, 0x20, 0x20, 0xff]);
            }
            for y in 7..10 {
                put(&mut pixels, 7, y, [0x20, 0x80, 0x30, 0xff]);
                put(&mut pixels, 8, y, [0x20, 0x80, 0x30, 0xff]);
            }
        }
        _ => {
            let blue = [0x18, 0x40, 0x90, 0xff];
            for y in 3..13 {
                put(&mut pixels, 4, y, blue);
                put(&mut pixels, 5, y, blue);
            }
            for x in 4..9 {
                put(&mut pixels, x, 3, blue);
                put(&mut pixels, x, 7, blue);
                put(&mut pixels, x, 12, blue);
            }
            for y in 4..6 {
                put(&mut pixels, 9, y, blue);
                put(&mut pixels, 10, y, blue);
            }
            for y in 8..12 {
                put(&mut pixels, 9, y, blue);
                put(&mut pixels, 10, y, blue);
            }
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

fn icons() -> ImageList {
    let mut list = ImageList::new(16, 16);
    list.push(icon("new"));
    list.push(icon("open"));
    list.push(icon("save"));
    list.push(icon("bold"));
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
            .client_size(WIDTH, HEIGHT)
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
                        .image(3)
                        .hint("Bold")
                        .on_click(Msg::Bold(true)),
                )
                .button(ToolButton::separator())
                .button(ToolButton::drop_down(
                    "Insert",
                    Menu::new().item(MenuItem::new("Note").on_click(Msg::InsertNote)),
                )),
        );
        let body = form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None));
        for spacer in [
            Panel::new()
                .align(Align::Top)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, MARGIN),
            Panel::new()
                .align(Align::Bottom)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, 0, MARGIN),
            Panel::new()
                .align(Align::Left)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, MARGIN, 0),
            Panel::new()
                .align(Align::Right)
                .bevel_outer(Bevel::None)
                .bounds(0, 0, MARGIN, 0),
        ] {
            form.add_to(body, spacer);
        }
        let memo = form.add_to(
            body,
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
