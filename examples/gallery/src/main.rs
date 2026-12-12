//! Every M1 widget on one form: buttons, check boxes, radio buttons, edit boxes, group
//! boxes, panels and labels, laid out with Align, Anchors, AutoSize (the labels) and
//! Constraints, with a scheme switcher.
//!
//! The third scheme is read from a RON file at run time: `assets/schemes/sandstone.ron`
//! (built in), or the file named on the command line (`cargo run -p gallery -- my.ron`).

use bevel::{
    Align, Anchors, Application, Bevel, Button, CheckBox, CheckState, Constraints, Edit, Font,
    FormId, GroupBox, Handle, KeyboardCues, Label, Menu, MenuItem, Panel, Point, RadioButton,
    Scheme, Ui,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const SANDSTONE: &str = include_str!("../../../assets/schemes/sandstone.ron");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Standard,
    Classic,
    File,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Scheme(Which),
    Pushed,
    Default,
    Cancel,
    Bold(bool),
    Italic(CheckState),
    Size(&'static str),
    Name(String),
    Password(String),
    Cues(bool),
    ContextMenu(Point),
    About,
    Exit,
}

pub struct Gallery {
    form: FormId,
    /// The scheme radio buttons, in `Which` order.
    schemes: [Handle<RadioButton<Msg>>; 3],
    scheme: Which,
    status: Handle<Label>,
    echo: Handle<Edit<Msg>>,
    /// The scheme from the RON file, or why it didn't load.
    file_scheme: Result<Scheme, String>,
}

/// The scheme file named on the command line, or the built-in example.
fn file_scheme() -> Result<Scheme, String> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = std::env::args_os().nth(1) {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("{}: {e}", path.to_string_lossy()))?;
        return Scheme::from_ron(&text).map_err(|e| e.to_string());
    }
    Scheme::from_ron(SANDSTONE).map_err(|e| e.to_string())
}

impl Application for Gallery {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let file_scheme = file_scheme();
        let file_caption = match &file_scheme {
            Ok(scheme) => format!("&{} (RON file)", scheme.name),
            Err(_) => "RON file (failed)".to_string(),
        };

        let file_ok = file_scheme.is_ok();
        let mut form = ui
            .form()
            .caption("Bevel Gallery")
            .size(520, 400)
            .menu(menu_bar(Which::Standard, file_ok))
            .on_context_menu(Msg::ContextMenu);

        // Top: the scheme switcher.
        let top = form.add(Panel::new().align(Align::Top).bounds(0, 0, 0, 31));
        form.add_to(top, Label::new("Scheme:").bounds(8, 9, 44, 13));
        let standard = form.add_to(
            top,
            RadioButton::new("&Windows Standard")
                .checked(true)
                .bounds(60, 7, 120, 17)
                .on_select(Msg::Scheme(Which::Standard)),
        );
        let classic = form.add_to(
            top,
            RadioButton::new("Windows C&lassic")
                .bounds(184, 7, 112, 17)
                .on_select(Msg::Scheme(Which::Classic)),
        );
        let file = form.add_to(
            top,
            RadioButton::new(file_caption)
                .enabled(file_scheme.is_ok())
                .bounds(300, 7, 200, 17)
                .on_select(Msg::Scheme(Which::File)),
        );

        // Bottom: a status bar.
        let bottom = form.add(
            Panel::new()
                .bevel_outer(Bevel::Lowered)
                .align(Align::Bottom)
                .bounds(0, 0, 0, 19),
        );
        let status = form.add_to(
            bottom,
            Label::new("Tab, arrows, Alt+letters, Enter and Esc all work.")
                .auto_size(false)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT)
                .bounds(4, 2, 400, 13),
        );

        // The rest: the widgets, in a client-aligned panel.
        let client = form.add(Panel::new().bevel_outer(Bevel::None).align(Align::Client));

        let buttons = form.add_to(client, GroupBox::new("Buttons").bounds(8, 4, 180, 112));
        form.add_to(
            buttons,
            Button::new("&Push me")
                .bounds(12, 20, 75, 25)
                .on_click(Msg::Pushed),
        );
        form.add_to(
            buttons,
            Button::new("&Default")
                .default(true)
                .bounds(94, 20, 75, 25)
                .on_click(Msg::Default),
        );
        form.add_to(
            buttons,
            Button::new("Disabled")
                .enabled(false)
                .bounds(12, 52, 75, 25),
        );
        form.add_to(
            buttons,
            Button::new("Cancel")
                .cancel(true)
                .bounds(94, 52, 75, 25)
                .on_click(Msg::Cancel),
        );
        form.add_to(
            buttons,
            Label::new("Enter clicks Default, Esc clicks Cancel.")
                .word_wrap(true)
                .bounds(12, 82, 160, 26),
        );

        let checks = form.add_to(client, GroupBox::new("Check boxes").bounds(8, 122, 180, 84));
        form.add_to(
            checks,
            CheckBox::new("&Bold")
                .bounds(12, 18, 150, 17)
                .on_change(Msg::Bold),
        );
        form.add_to(
            checks,
            CheckBox::new("&Italic (three states)")
                .allow_grayed(true)
                .bounds(12, 38, 150, 17)
                .on_state(Msg::Italic),
        );
        form.add_to(
            checks,
            CheckBox::new("Disabled")
                .checked(true)
                .enabled(false)
                .bounds(12, 58, 150, 17),
        );

        let sizes = form.add_to(client, GroupBox::new("Si&ze").bounds(8, 212, 180, 84));
        for (i, (caption, size)) in [
            ("S&mall", "small"),
            ("M&edium", "medium"),
            ("La&rge", "large"),
        ]
        .into_iter()
        .enumerate()
        {
            form.add_to(
                sizes,
                RadioButton::new(caption)
                    .checked(size == "medium")
                    .bounds(12, 18 + 20 * i as i32, 150, 17)
                    .on_select(Msg::Size(size)),
            );
        }

        // Right column: stretches with the form.
        let stretch = Anchors::LEFT | Anchors::TOP | Anchors::RIGHT;
        let edits = form.add_to(
            client,
            GroupBox::new("Edit boxes")
                .anchors(stretch)
                .bounds(196, 4, 308, 128),
        );
        let rows = [
            ("&Name:", 0),
            ("Pass&word:", 1),
            ("Echo:", 2),
            ("Disabled:", 3),
        ];
        let mut echo = None;
        for (caption, row) in rows {
            let y = 20 + 26 * row;
            form.add_to(edits, Label::new(caption).bounds(12, y + 3, 64, 13));
            let edit = Edit::new("").anchors(stretch).bounds(80, y, 216, 21);
            let edit = match row {
                // Stretches with the form, but no wider than 320 pixels (Constraints).
                0 => edit.on_change(Msg::Name).constraints(Constraints {
                    max_width: 320,
                    ..Constraints::default()
                }),
                1 => edit.password('*').on_change(Msg::Password),
                2 => edit.read_only(true),
                _ => Edit::new("Can't touch this")
                    .enabled(false)
                    .anchors(stretch)
                    .bounds(80, y, 216, 21),
            };
            let handle = form.add_to(edits, edit);
            if row == 2 {
                echo = Some(handle);
            }
        }

        let panels = form.add_to(
            client,
            GroupBox::new("Panels and labels")
                .anchors(Anchors::ALL)
                .bounds(196, 138, 308, 132),
        );
        form.add_to(
            panels,
            Panel::new().caption("Raised").bounds(12, 20, 90, 32),
        );
        form.add_to(
            panels,
            Panel::new()
                .caption("Lowered")
                .bevel_outer(Bevel::Lowered)
                .bounds(108, 20, 90, 32),
        );
        form.add_to(
            panels,
            Panel::new()
                .caption("Frame")
                .bevel_inner(Bevel::Lowered)
                .border_width(2)
                .bounds(204, 20, 90, 32),
        );
        form.add_to(
            panels,
            Label::new(
                "Labels wrap at word boundaries when WordWrap is on. This group box is \
                 anchored on all four sides, so it grows with the form.",
            )
            .word_wrap(true)
            .anchors(Anchors::ALL)
            .bounds(12, 60, 282, 64),
        );

        form.add_to(
            client,
            CheckBox::new("Always show &keyboard cues")
                .anchors(Anchors::LEFT | Anchors::BOTTOM)
                .bounds(196, 278, 200, 17)
                .on_change(Msg::Cues),
        );

        Gallery {
            form: form.id(),
            schemes: [standard, classic, file],
            scheme: Which::Standard,
            status,
            echo: echo.expect("the echo row"),
            file_scheme,
        }
    }

    fn update(&mut self, msg: Msg, ui: &mut Ui<Msg>) {
        let status = match &msg {
            Msg::Scheme(which) => {
                let scheme = match which {
                    Which::Standard => Scheme::windows_standard(),
                    Which::Classic => Scheme::windows_classic(),
                    Which::File => match &self.file_scheme {
                        Ok(scheme) => scheme.clone(),
                        Err(error) => {
                            ui[self.status].set_caption(error.clone());
                            return;
                        }
                    },
                };
                let text = format!("Scheme: {}", scheme.name);
                ui.set_scheme(scheme);
                // The radio buttons and the menu show the choice, whichever was used.
                self.scheme = *which;
                ui[self.schemes[*which as usize]].set_checked(true);
                ui.set_menu(self.form, Some(menu_bar(*which, self.file_scheme.is_ok())));
                text
            }
            Msg::Pushed => "Push me was clicked.".into(),
            Msg::Default => "Default was clicked.".into(),
            Msg::Cancel => "Cancel was clicked.".into(),
            Msg::Bold(on) => format!("Bold: {}", if *on { "on" } else { "off" }),
            Msg::Italic(state) => format!("Italic: {state:?}"),
            Msg::Size(size) => format!("Size: {size}"),
            Msg::Name(name) => {
                ui[self.echo].set_text(name.clone());
                format!("Name: {name}")
            }
            Msg::Password(password) => format!("Password: {} characters", password.chars().count()),
            Msg::Cues(always) => {
                ui.set_keyboard_cues(if *always {
                    KeyboardCues::Always
                } else {
                    KeyboardCues::WhenUsed
                });
                "Keyboard cues changed.".into()
            }
            Msg::ContextMenu(point) => {
                let menu = scheme_menu(self.scheme, self.file_scheme.is_ok())
                    .separator()
                    .item(MenuItem::new("&About Bevel Gallery").on_click(Msg::About));
                ui.popup_menu(self.form, menu, *point);
                format!("Context menu at {}, {}", point.x, point.y)
            }
            Msg::About => format!("Bevel Gallery, bevel {}", bevel::VERSION),
            Msg::Exit => {
                ui.close(self.form);
                "Exit".into()
            }
        };
        // Logged too, for the OS-level input tests (tools/linux-ui, tools/desktop-drive).
        log::info!(target: "gallery", "{status}");
        ui[self.status].set_caption(status);
    }
}

/// The scheme choices, as radio items.
fn scheme_menu(current: Which, file_ok: bool) -> Menu<Msg> {
    let item = |caption: &str, which: Which| {
        MenuItem::new(caption)
            .on_click(Msg::Scheme(which))
            .radio(true)
            .checked(current == which)
    };
    Menu::new()
        .item(item("Windows &Standard", Which::Standard))
        .item(item("Windows &Classic", Which::Classic))
        .item(item("&RON File", Which::File).enabled(file_ok))
}

fn menu_bar(current: Which, file_ok: bool) -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new().item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu("&View", scheme_menu(current, file_ok))
        .submenu(
            "&Help",
            Menu::new().item(MenuItem::new("&About Bevel Gallery").on_click(Msg::About)),
        )
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<Gallery>()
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
    if let Err(error) = bevel::run_in::<Gallery>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use bevel::{Key, Modifiers, Point, testing::Harness};

    use super::{Gallery, Msg};

    fn harness() -> Harness<Gallery> {
        Harness::<Gallery>::new(540, 420).expect("a GPU adapter")
    }

    #[test]
    fn the_sandstone_file_parses() {
        let scheme = bevel::Scheme::from_ron(super::SANDSTONE).expect("valid scheme file");
        assert_eq!(scheme.name, "Sandstone");
        assert_eq!(scheme.metrics.caption_height, 20);
    }

    #[test]
    fn renders_in_every_scheme() {
        let mut h = harness();
        h.assert_snapshot("gallery_standard");
        // Alt+L picks Windows Classic, Alt+S the scheme file (its caption is "&Sandstone").
        h.press_key(Key::Char('l'), Modifiers::ALT);
        h.assert_snapshot("gallery_classic");
        h.press_key(Key::Char('s'), Modifiers::ALT);
        h.assert_snapshot("gallery_sandstone");
    }

    #[test]
    fn typing_a_name_echoes_it() {
        let mut h = harness();
        h.press_key(Key::Char('n'), Modifiers::ALT);
        h.type_text("Ada");
        h.press_key(Key::Enter, Modifiers::NONE);
        let echo = h.app().echo;
        assert_eq!(h.ui()[echo].text(), "Ada");
        let status = h.app().status;
        assert_eq!(h.ui()[status].caption(), "Default was clicked.");
    }

    /// Where the menu bar's View item and its Windows Classic item are, in the harness.
    fn view_menu(h: &Harness<Gallery>) -> (Point, Point) {
        let form = h.form_rect(h.app().form).expect("the form is open");
        // Frame 4 + caption 19; "File" is 28 px wide and "View" 35.
        let view = Point::new(form.x + 4 + 28 + 17, form.y + 4 + 19 + 9);
        // The drop-down starts below the 18 px bar item; frame 3, then 17 px items.
        let classic = Point::new(view.x + 20, form.y + 4 + 19 + 18 + 3 + 17 + 8);
        (view, classic)
    }

    #[test]
    fn the_view_menu_switches_schemes() {
        let mut h = harness();
        let (view, classic) = view_menu(&h);
        h.click(view);
        h.assert_snapshot("gallery_menu");
        h.click(classic);
        let status = h.app().status;
        assert_eq!(h.ui()[status].caption(), "Scheme: Windows Classic");
        // The radio button follows the menu.
        let classic_radio = h.app().schemes[1];
        assert!(h.ui()[classic_radio].is_checked());
    }

    #[test]
    fn right_click_shows_a_context_menu() {
        let mut h = harness();
        let form = h.form_rect(h.app().form).expect("the form is open");
        h.right_click(Point::new(form.x + 300, form.y + 250));
        assert!(h.ui().has_popup());
        h.press_key(Key::Escape, Modifiers::NONE);
        assert!(!h.ui().has_popup());
        let status = h.app().status;
        assert!(h.ui()[status].caption().starts_with("Context menu at"));
    }

    #[test]
    fn esc_clicks_cancel() {
        let mut h = harness();
        h.press_key(Key::Escape, Modifiers::NONE);
        let status = h.app().status;
        assert_eq!(h.ui()[status].caption(), "Cancel was clicked.");
        let _ = Msg::Pushed;
    }
}
