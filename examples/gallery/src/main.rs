//! Every core widget on one form: buttons, check boxes, radio buttons, edit boxes, group
//! boxes, panels and labels, laid out with Align, Anchors, AutoSize (the labels) and
//! Constraints, with a theme and scheme switcher.
//!
//! Classic is the default and its row is unchanged; selecting XP or Vista from the
//! View menu shows the theme row. The third Classic scheme is read from a RON file at run
//! time: `assets/schemes/sandstone.ron` (built in), or the file named on the command line
//! (`cargo run -p gallery -- my.ron`).

use bevel::{
    Align, Anchors, Application, Bevel, Button, CheckBox, CheckState, Color, ColorRole, ComboBox,
    Constraints, Date, DateTimePicker, DateTimeValue, DtpStyle, Edit, FileDialog, FileDialogAction,
    FileDialogOptions, FileDialogResult, FileFilter, FileSystem, FileView, Font, FormId, Grid,
    GridColumn, GroupBox, Handle, Image, ImageList, KeyboardCues, Label, LinkLabel, Memo,
    MemoryFileSystem, Menu, MenuItem, MonthCalendar, Panel, PickList, PickRow, Point, RadioButton,
    Scheme, ScrollBars, Shortcut, SpinEdit, TextColor, Theme, Time, TreeNode, TreeView, Ui,
};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
const SANDSTONE: &str = include_str!("../../../assets/schemes/sandstone.ron");

const DEMO_ITEMS: [(&str, &str); 8] = [
    ("Wooden sword", "Weapon"),
    ("Iron shield", "Armor"),
    ("Health potion", "Consumable"),
    ("Mana potion", "Consumable"),
    ("Gold coins", "Currency"),
    ("Leather boots", "Armor"),
    ("Fire staff", "Weapon"),
    ("Silver ring", "Accessory"),
];

fn demo_icon(color: [u8; 4]) -> Image {
    let mut pixels = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let pixel = if x == 0 || y == 0 || x == 15 || y == 15 {
                [0, 0, 0, 255]
            } else if (x + y) % 4 == 0 {
                [255, 255, 255, 255]
            } else {
                color
            };
            let at = ((y * 16 + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&pixel);
        }
    }
    Image::from_rgba(16, 16, pixels).expect("a 16×16 icon")
}

/// The themes the gallery can show. Classic is the default and needs no data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Classic,
    Xp,
    Vista,
}

impl ThemeChoice {
    /// The theme's name for the status line and menu checks.
    pub fn name(self) -> &'static str {
        match self {
            ThemeChoice::Classic => "Classic",
            ThemeChoice::Xp => "XP",
            ThemeChoice::Vista => "Vista",
        }
    }

    /// Builds the theme. Classic is a data-less value so switching back needs no special case;
    /// XP and Vista are compiled in by the features the example enables.
    fn build(self) -> Theme {
        match self {
            ThemeChoice::Classic => Theme::classic(),
            ThemeChoice::Xp => Theme::try_xp().expect("the embedded XP theme loads"),
            ThemeChoice::Vista => Theme::try_vista().expect("the embedded Vista theme loads"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Standard,
    Classic,
    Dark,
    File,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Scheme(Which),
    /// Switches the whole app to Classic, XP or Vista. Its default scheme is applied, or for
    /// Classic the scheme the user last chose there.
    Theme(ThemeChoice),
    /// Selects one of the active theme's schemes by index; the last row is the RON file when
    /// it loaded.
    ThemeScheme(Option<usize>),
    Pushed,
    Default,
    Cancel,
    Bold(bool),
    Italic(CheckState),
    Size(&'static str),
    Name(String),
    Password(String),
    Spin(i32),
    Calendar(Date),
    Picked(DateTimeValue),
    Cues(bool),
    ContextMenu(Point),
    About,
    ShowOpen,
    ShowSaveAs,
    FileDialog(FileDialogAction),
    FileResult(FileDialogResult),
    ShowNewWidgets,
    OpenDemoPick,
    DemoPick(usize),
    DemoCancel,
    DemoLink,
    DemoToggle(bool),
    DemoClosed,
    Exit,
}

/// The extra form opened by Help → New widgets..., showing `PickList`, `LinkLabel` (with
/// images), colored text and grid cells, tree details and push-like toggle buttons.
struct DemoWidgets {
    form: FormId,
    pick: Handle<PickList<Msg>>,
    open_button: Handle<Button<Msg>>,
    status: Handle<Label>,
    /// Kept for the harness test that clicks it.
    #[allow(dead_code)]
    toggle: Handle<Button<Msg>>,
}

pub struct Gallery {
    form: FormId,
    /// The scheme radio buttons, in `Which` order (Classic only).
    schemes: [Handle<RadioButton<Msg>>; 4],
    scheme: Which,
    /// The controls that make up the Classic scheme row; hidden while a data theme is active.
    classic_row: Vec<ClassicRow>,
    /// The controls that only make sense with a data theme: theme radios and the scheme box.
    theme_row: [Handle<RadioButton<Msg>>; 3],
    theme_label: Handle<Label>,
    scheme_label: Handle<Label>,
    scheme_box: Handle<ComboBox<Msg>>,
    theme: ThemeChoice,
    /// The active theme's scheme names, in menu and combo-box order.
    theme_schemes: Vec<String>,
    /// Whether the RON file's scheme is the one showing in the themed selector.
    file_selected: bool,
    /// The text the Classic status line shows when no theme message is being reported.
    idle_status: String,
    status: Handle<Label>,
    echo: Handle<Edit<Msg>>,
    /// Kept for the harness test that steps it; the widget itself needs no message plumbing.
    #[allow(dead_code)]
    spin: Handle<SpinEdit<Msg>>,
    /// The scheme from the RON file, or why it didn't load.
    file_scheme: Result<Scheme, String>,
    file: Option<FileDialog<Msg>>,
    files: MemoryFileSystem,
    demo: Option<DemoWidgets>,
}

/// One widget of the Classic scheme row, so the row can be hidden and shown as a unit.
#[derive(Clone, Copy)]
enum ClassicRow {
    Label(Handle<Label>),
    Radio(Handle<RadioButton<Msg>>),
}

impl ClassicRow {
    fn set_visible(self, ui: &mut Ui<Msg>, visible: bool) {
        match self {
            ClassicRow::Label(handle) => ui[handle].set_visible(visible),
            ClassicRow::Radio(handle) => ui[handle].set_visible(visible),
        }
    }
}

/// The theme faces the examples use. Fonts are not part of the MIT `bevel` crate
/// (`assets/fonts/README.md`); an app that embeds one must ship its license.
///
/// Native builds read the `.bvf` strikes from `crates/bevel-fonts/fonts/` (the current directory, the
/// workspace beside this source tree, or next to the executable). The browser build embeds
/// them with `include_bytes!` because it has no file system.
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

    /// Where an asset may be, in the order they are tried. `BEVEL_FONTS` wins so a packaged
    /// app can point at its own directory; then the workspace layout (`cargo run` from the
    /// root and `cargo test` from the example crate), then a copy installed beside the exe.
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

    /// Loads and registers the four theme faces, returning the families not found.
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

/// The browser has no file system, so the example embeds the strikes (not bevel: the crate
/// stays MIT and font-free).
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

/// The scheme file named on the command line, or the built-in example.
fn file_scheme() -> Result<Scheme, String> {
    // Not under `cargo test`: the test binary's own arguments (`--quiet`, filters) would be
    // read as a path and the built-in scheme would never load.
    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    if let Some(path) = std::env::args_os().nth(1) {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("{}: {e}", path.to_string_lossy()))?;
        return Scheme::from_ron(&text).map_err(|e| e.to_string());
    }
    Scheme::from_ron(SANDSTONE).map_err(|e| e.to_string())
}

impl Gallery {
    /// Rebuilds the menu so its radio marks follow the active theme and scheme.
    fn refresh_menu(&mut self, ui: &mut Ui<Msg>) {
        let current_name = ui.scheme().name.clone();
        let menu = menu_bar(
            self.theme,
            self.scheme,
            &current_name,
            &self.theme_schemes,
            self.file_scheme.is_ok(),
        );
        ui.set_menu(self.form, Some(menu));
    }

    /// Shows either the Classic scheme row or the theme row, so Classic's default layout and
    /// every existing snapshot stay exactly as they were.
    fn show_theme_row(&mut self, ui: &mut Ui<Msg>, themed: bool) {
        for row in &self.classic_row {
            row.set_visible(ui, !themed);
        }
        ui[self.theme_label].set_visible(themed);
        for radio in self.theme_row {
            ui[radio].set_visible(themed);
        }
        ui[self.scheme_label].set_visible(themed);
        ui[self.scheme_box].set_visible(themed);
    }

    /// Checks the theme radio and selects the scheme in the combo box.
    fn sync_theme_controls(&mut self, ui: &mut Ui<Msg>, scheme_name: &str) {
        let choice = self.theme;
        for (radio, theme) in self.theme_row.into_iter().zip([
            ThemeChoice::Classic,
            ThemeChoice::Xp,
            ThemeChoice::Vista,
        ]) {
            ui[radio].set_checked(theme == choice);
        }
        let file_name = self
            .file_scheme
            .as_ref()
            .ok()
            .map(|scheme| format!("{} (RON file)", scheme.name));
        let mut items = self.theme_schemes.clone();
        if let Some(name) = &file_name {
            items.push(name.clone());
        }
        let selected = if self.file_selected {
            file_name.as_ref().map(|_| items.len() - 1)
        } else {
            items.iter().position(|item| item == scheme_name)
        };
        ui[self.scheme_box].set_items(items);
        ui[self.scheme_box].set_selected(selected);
    }

    fn change_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) -> String {
        self.theme = choice;
        match choice {
            ThemeChoice::Classic => {
                ui.set_theme(Theme::classic());
                self.theme_schemes.clear();
                self.show_theme_row(ui, false);
                // Restore the Classic scheme the user had chosen before leaving Classic, not
                // the theme's default, so switching back is visually exact.
                let which = self.scheme;
                let scheme = match which {
                    Which::Standard => Scheme::windows_standard(),
                    Which::Classic => Scheme::windows_classic(),
                    Which::Dark => Scheme::classic_dark(),
                    Which::File => self
                        .file_scheme
                        .clone()
                        .unwrap_or_else(|_| Scheme::windows_standard()),
                };
                let name = scheme.name.clone();
                ui.set_scheme(scheme);
                self.file_selected = which == Which::File;
                for (index, radio) in self.schemes.into_iter().enumerate() {
                    ui[radio].set_checked(index == which as usize);
                }
                self.refresh_menu(ui);
                format!("Theme: Classic, scheme: {name}")
            }
            ThemeChoice::Xp | ThemeChoice::Vista => {
                let theme = choice.build();
                self.theme_schemes = theme.schemes().map(|s| s.name.clone()).collect();
                ui.set_theme(theme);
                self.file_selected = false;
                self.show_theme_row(ui, true);
                let name = ui.scheme().name.clone();
                self.sync_theme_controls(ui, &name);
                self.refresh_menu(ui);
                format!("Theme: {}, scheme: {name}", choice.name())
            }
        }
    }

    fn change_theme_scheme(&mut self, ui: &mut Ui<Msg>, index: Option<usize>) -> String {
        let Some(index) = index else {
            return "No scheme selected.".to_string();
        };
        if index < self.theme_schemes.len() {
            let name = self.theme_schemes[index].clone();
            let Some(scheme) = ui.theme().and_then(|theme| theme.scheme(&name)).cloned() else {
                return format!("No scheme named {name:?} in {}", self.theme.name());
            };
            let name = scheme.name.clone();
            ui.set_scheme(scheme);
            self.file_selected = false;
            self.sync_theme_controls(ui, &name);
            self.refresh_menu(ui);
            return format!("Theme: {}, scheme: {name}", self.theme.name());
        }
        match &self.file_scheme {
            Ok(scheme) => {
                let text = format!(
                    "Theme: {}, scheme: {} (RON file)",
                    self.theme.name(),
                    scheme.name
                );
                ui.set_scheme(scheme.clone());
                self.file_selected = true;
                let name = scheme.name.clone();
                self.sync_theme_controls(ui, &name);
                self.refresh_menu(ui);
                text
            }
            Err(error) => error.clone(),
        }
    }
}

impl Gallery {
    fn show_file_dialog(&mut self, save: bool, ui: &mut Ui<Msg>) {
        if self.file.is_some() {
            return;
        }
        let options = FileDialogOptions::new()
            .caption(if save { "Save As" } else { "Open" })
            .initial_dir("/Documents")
            .initial_name("readme.txt")
            .view(FileView::List)
            .filters([
                FileFilter::new("Text Documents (*.txt)", ["*.txt"]),
                FileFilter::new("All Files (*.*)", ["*.*"]),
            ]);
        let files = Box::new(self.files.clone());
        self.file = Some(if save {
            FileDialog::save(
                ui,
                self.form,
                options,
                files,
                Msg::FileDialog,
                Msg::FileResult,
            )
        } else {
            FileDialog::open(
                ui,
                self.form,
                options,
                files,
                Msg::FileDialog,
                Msg::FileResult,
            )
        });
    }

    fn open_demo(&mut self, ui: &mut Ui<Msg>) {
        if self.demo.is_some() {
            return;
        }
        let rows: Vec<PickRow> = DEMO_ITEMS
            .iter()
            .enumerate()
            .map(|(index, (name, detail))| {
                PickRow::new(*name).detail(*detail).image(demo_icon([
                    ((60 + index as i32 * 24) % 256) as u8,
                    130,
                    220u8.saturating_sub(index as u8 * 15),
                    255,
                ]))
            })
            .collect();
        let (form, pick, open_button, status, toggle) = {
            let mut form = ui
                .form()
                .caption("Pickers and links")
                .size(540, 400)
                .on_close(Msg::DemoClosed);
            let pick = form.add(
                PickList::new()
                    .rows(rows)
                    .visible_rows(6)
                    .width(280)
                    .on_pick(Msg::DemoPick)
                    .on_cancel(Msg::DemoCancel),
            );
            form.add(
                Label::new("Label with an image")
                    .image(demo_icon([180, 60, 60, 255]))
                    .bounds(12, 12, 10, 10),
            );
            let open_button = form.add(
                Button::new("&Open pick list...")
                    .image(demo_icon([60, 150, 80, 255]))
                    .bounds(12, 42, 150, 25)
                    .on_click(Msg::OpenDemoPick),
            );
            form.add(
                Button::new("Disabled")
                    .image(demo_icon([170, 140, 60, 255]))
                    .enabled(false)
                    .bounds(176, 42, 100, 25),
            );
            form.add(
                LinkLabel::new("Documentation link")
                    .bounds(12, 82, 10, 10)
                    .on_click(Msg::DemoLink),
            );
            form.add(
                LinkLabel::new("Always underlined")
                    .always_underline(true)
                    .bounds(150, 82, 10, 10)
                    .on_click(Msg::DemoLink),
            );
            form.add(
                LinkLabel::new("Link with image")
                    .image(demo_icon([90, 90, 190, 255]))
                    .bounds(300, 79, 10, 10)
                    .on_click(Msg::DemoLink),
            );
            let status =
                form.add(Label::new("Pick a row or click the link.").bounds(300, 12, 220, 13));

            let text_group =
                form.add(GroupBox::new("Text colors and toggles").bounds(12, 132, 516, 104));
            form.add_to(
                text_group,
                Label::new("Error: missing reference")
                    .text_color(ColorRole::ErrorText)
                    .bounds(12, 20, 180, 14),
            );
            form.add_to(
                text_group,
                Label::new("Explicit color")
                    .text_color(Color::rgb(0x0000aa))
                    .bounds(206, 20, 140, 14),
            );
            form.add_to(
                text_group,
                Label::new("Secondary gray")
                    .text_color(ColorRole::GrayText)
                    .bounds(360, 20, 140, 14),
            );
            let toggle = form.add_to(
                text_group,
                Button::new("&Bold")
                    .toggle(true)
                    .bounds(12, 48, 84, 25)
                    .on_toggle(Msg::DemoToggle),
            );
            form.add_to(
                text_group,
                Button::new("&Italic")
                    .toggle(true)
                    .checked(true)
                    .bounds(104, 48, 84, 25)
                    .on_toggle(Msg::DemoToggle),
            );
            form.add_to(
                text_group,
                Button::new("Disabled")
                    .toggle(true)
                    .enabled(false)
                    .bounds(196, 48, 90, 25)
                    .on_toggle(Msg::DemoToggle),
            );
            form.add_to(
                text_group,
                Label::new("Invalid value")
                    .text_color(TextColor::Role(ColorRole::ErrorText))
                    .bounds(304, 56, 100, 14),
            );

            let mut images = ImageList::new(16, 16);
            let first = images.push(demo_icon([190, 70, 70, 255]));
            let mut tree = TreeView::new()
                .with_images(images)
                .hide_selection(false)
                .bounds(12, 248, 230, 130);
            let gold = tree.add_root(
                TreeNode::new("Gold")
                    .detail("#1")
                    .image(first)
                    .has_children(true),
            );
            tree.expand(gold);
            let silver = tree
                .add_child(gold, TreeNode::new("Silver").detail("#2").image(first))
                .expect("the root exists");
            tree.add_root(TreeNode::new("Bronze").detail("#3").image(first));
            let mut images = tree.images().expect("images were set").clone();
            let second = images.push(demo_icon([70, 100, 210, 255]));
            tree.set_images(images);
            tree.set_node_image(silver, second);
            form.add(tree);

            let mut grid = Grid::new()
                .row_select(true)
                .hide_selection(false)
                .bounds(252, 248, 276, 130)
                .column(GridColumn::new("Name").with_width(150))
                .column(GridColumn::new("State").with_width(90));
            grid.set_cells([
                vec!["normal".into(), "ready".into()],
                vec!["missing: key".into(), "error".into()],
                vec!["dangling #3".into(), "error".into()],
                vec!["warning".into(), "check".into()],
            ]);
            grid.set_cell_color(1, 0, Some(TextColor::Role(ColorRole::ErrorText)));
            grid.set_cell_color(1, 1, Some(TextColor::Role(ColorRole::ErrorText)));
            grid.set_cell_color(2, 0, Some(TextColor::Rgb(Color::rgb(0xaa0033))));
            grid.set_cell_color(3, 0, Some(TextColor::Rgb(Color::rgb(0x996600))));
            grid.set_selected(Some((1, 0)));
            form.add(grid);
            (form.id(), pick, open_button, status, toggle)
        };
        self.demo = Some(DemoWidgets {
            form,
            pick,
            open_button,
            status,
            toggle,
        });
    }

    fn file_result(&mut self, result: FileDialogResult, ui: &mut Ui<Msg>) {
        match result {
            FileDialogResult::Open { path, .. } => match self.files.read(&path) {
                Ok(text) => {
                    ui[self.echo].set_text(text);
                    ui[self.status].set_caption(format!("Opened {path}"));
                }
                Err(error) => {
                    ui[self.status].set_caption(format!("Cannot read {path}: {error}"));
                }
            },
            FileDialogResult::Save { path, .. } => {
                let text = ui[self.echo].text().to_owned();
                match self.files.write(&path, &text) {
                    Ok(()) => ui[self.status].set_caption(format!("Saved {path}")),
                    Err(error) => {
                        ui[self.status].set_caption(format!("Cannot save {path}: {error}"));
                    }
                }
            }
            FileDialogResult::Canceled => {
                ui[self.status].set_caption("File dialog canceled");
            }
            FileDialogResult::Failed { message } => {
                ui[self.status].set_caption(message);
            }
            _ => {}
        }
    }
}

impl Application for Gallery {
    type Message = Msg;

    fn init(ui: &mut Ui<Msg>) -> Self {
        ui.set_font(Font::from_bytes(FONT).expect("the bundled font is valid"));
        let missing_fonts = theme_fonts::register(ui);
        let file_scheme = file_scheme();
        let file_caption = match &file_scheme {
            Ok(scheme) => format!("&{} (RON file)", scheme.name),
            Err(_) => "RON file (failed)".to_string(),
        };

        let file_ok = file_scheme.is_ok();
        let mut form = ui
            .form()
            .caption("Bevel Gallery")
            .icon(app_icons::gallery())
            .size(720, 400)
            .menu(menu_bar(
                ThemeChoice::Classic,
                Which::Standard,
                "",
                &[],
                file_ok,
            ))
            .on_context_menu(Msg::ContextMenu);

        // Top: the scheme switcher (Classic). A data theme hides this row and shows the theme
        // row in its place, so Classic's rendering is unchanged.
        let top = form.add(Panel::new().align(Align::Top).bounds(0, 0, 0, 31));
        let scheme_label = form.add_to(top, Label::new("Scheme:").bounds(8, 9, 44, 13));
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
        let dark = form.add_to(
            top,
            RadioButton::new("Classic Dar&k")
                .bounds(300, 7, 110, 17)
                .on_select(Msg::Scheme(Which::Dark)),
        );
        let file = form.add_to(
            top,
            RadioButton::new(file_caption)
                .enabled(file_scheme.is_ok())
                .bounds(414, 7, 190, 17)
                .on_select(Msg::Scheme(Which::File)),
        );
        let classic_row = vec![
            ClassicRow::Label(scheme_label),
            ClassicRow::Radio(standard),
            ClassicRow::Radio(classic),
            ClassicRow::Radio(dark),
            ClassicRow::Radio(file),
        ];

        // The data-theme row, hidden until one is selected.
        let theme_label = form.add_to(
            top,
            Label::new("Theme:").visible(false).bounds(8, 9, 44, 13),
        );
        let classic_theme = form.add_to(
            top,
            RadioButton::new("&Classic")
                .visible(false)
                .bounds(56, 7, 68, 17)
                .on_select(Msg::Theme(ThemeChoice::Classic)),
        );
        let xp_theme = form.add_to(
            top,
            RadioButton::new("&XP")
                .visible(false)
                .bounds(128, 7, 44, 17)
                .on_select(Msg::Theme(ThemeChoice::Xp)),
        );
        let vista_theme = form.add_to(
            top,
            RadioButton::new("&Vista")
                .visible(false)
                .bounds(176, 7, 58, 17)
                .on_select(Msg::Theme(ThemeChoice::Vista)),
        );
        let scheme_label2 = form.add_to(
            top,
            Label::new("Scheme:").visible(false).bounds(252, 9, 48, 13),
        );
        let scheme_box = form.add_to(
            top,
            ComboBox::new()
                .visible(false)
                .bounds(304, 3, 196, 21)
                .on_change(Msg::ThemeScheme),
        );

        // Bottom: a status bar.
        let bottom = form.add(
            Panel::new()
                .bevel_outer(Bevel::Lowered)
                .align(Align::Bottom)
                .bounds(0, 0, 0, 19),
        );
        let status_text = if missing_fonts.is_empty() {
            "Tab, arrows, Alt+letters, Enter and Esc all work.".to_string()
        } else {
            format!(
                "Fonts not found ({}); using MS Sans Serif. See crates/bevel-fonts/fonts/.",
                missing_fonts.join(", ")
            )
        };
        let status = form.add_to(
            bottom,
            Label::new(status_text.clone())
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
                .anchors(Anchors::LEFT | Anchors::TOP)
                .bounds(196, 4, 308, 150),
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
        form.add_to(edits, Label::new("Number:").bounds(12, 127, 64, 13));
        let spin = form.add_to(
            edits,
            SpinEdit::new()
                .range(0, 100)
                .with_value(42)
                .anchors(stretch)
                .bounds(80, 124, 216, 21)
                .on_change(Msg::Spin),
        );

        let panels = form.add_to(
            client,
            GroupBox::new("Panels and labels")
                .anchors(Anchors::LEFT | Anchors::TOP)
                .bounds(196, 158, 308, 112),
        );
        form.add_to(
            panels,
            Panel::new().with_caption("Raised").bounds(12, 20, 90, 32),
        );
        form.add_to(
            panels,
            Panel::new()
                .with_caption("Lowered")
                .bevel_outer(Bevel::Lowered)
                .bounds(108, 20, 90, 32),
        );
        form.add_to(
            panels,
            Panel::new()
                .with_caption("Frame")
                .bevel_inner(Bevel::Lowered)
                .border_width(2)
                .bounds(204, 20, 90, 32),
        );
        form.add_to(
            panels,
            // The label sizes itself to the wrapped text (whose measured height grows with
            // the theme's UI face), so it must not also stretch with the box: anchoring the
            // bottom edge shrank it by the larger XP/Vista captions and clipped the last
            // line. The box itself keeps all four anchors.
            Label::new("Labels wrap at word boundaries when WordWrap is on.")
                .word_wrap(true)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT)
                .bounds(12, 60, 130, 48),
        );
        form.add_to(
            panels,
            Memo::new(
                "A Memo keeps the caret in view.\r\nArrows, Home/End, the wheel and Ctrl+Z \
                 all work.",
            )
            .with_scroll_bars(ScrollBars::Vertical)
            .bounds(150, 60, 138, 48),
        );

        // Appended to the right of the core widgets so no existing control moves: the
        // calendar at the measured 160x147, the three picker styles and a DTS_SHOWNONE box.
        let dates = form.add_to(
            client,
            GroupBox::new("Date and &time").bounds(516, 4, 196, 300),
        );
        form.add_to(
            dates,
            MonthCalendar::new()
                .today(Date::new(2026, 12, 12))
                .with_date(Date::new(2026, 12, 12))
                .bounds(18, 16, 160, 147)
                .on_change(Msg::Calendar),
        );
        form.add_to(
            dates,
            DateTimePicker::new(DtpStyle::ShortDate)
                .today(Date::new(2026, 12, 12))
                .with_date(Some(Date::new(2026, 12, 12)))
                .bounds(18, 172, 160, 21)
                .on_change(Msg::Picked),
        );
        form.add_to(
            dates,
            DateTimePicker::new(DtpStyle::LongDate)
                .today(Date::new(2026, 12, 12))
                .with_date(Some(Date::new(2026, 12, 12)))
                .bounds(18, 202, 160, 21)
                .on_change(Msg::Picked),
        );
        form.add_to(
            dates,
            DateTimePicker::new(DtpStyle::Time)
                .with_time(Some(Time::new(10, 4, 1)))
                .bounds(18, 232, 160, 21)
                .on_change(Msg::Picked),
        );
        form.add_to(
            dates,
            DateTimePicker::new(DtpStyle::ShortDate)
                .today(Date::new(2026, 12, 12))
                .with_date(Some(Date::new(2026, 12, 12)))
                .show_none(true)
                .bounds(18, 262, 160, 21)
                .on_change(Msg::Picked),
        );

        form.add_to(
            client,
            CheckBox::new("Always show keyboard c&ues")
                .anchors(Anchors::LEFT | Anchors::BOTTOM)
                .bounds(196, 278, 200, 17)
                .on_change(Msg::Cues),
        );

        let mut gallery = Gallery {
            form: form.id(),
            schemes: [standard, classic, dark, file],
            scheme: Which::Standard,
            classic_row,
            theme_row: [classic_theme, xp_theme, vista_theme],
            theme_label,
            scheme_label: scheme_label2,
            scheme_box,
            theme: ThemeChoice::Classic,
            theme_schemes: Vec::new(),
            file_selected: false,
            idle_status: status_text.clone(),
            status,
            echo: echo.expect("the echo row"),
            spin,
            file_scheme,
            file: None,
            files: MemoryFileSystem::demo(),
            demo: None,
        };
        // Measurement hook (docs/performance.md): let `cargo xtask measure` start with XP or
        // Vista active so idle memory and CPU can be sampled with a theme uploaded. Ignored
        // in normal runs and on the web, where the variable is unset.
        if let Ok(theme) = std::env::var("BEVEL_GALLERY_THEME") {
            let choice = match theme.to_ascii_lowercase().as_str() {
                "xp" => ThemeChoice::Xp,
                "vista" => ThemeChoice::Vista,
                _ => ThemeChoice::Classic,
            };
            let status = gallery.change_theme(ui, choice);
            ui[gallery.status].set_caption(status);
        }
        gallery
    }

    fn update(&mut self, msg: Msg, ui: &mut Ui<Msg>) {
        match msg.clone() {
            Msg::ShowOpen => self.show_file_dialog(false, ui),
            Msg::ShowSaveAs => self.show_file_dialog(true, ui),
            Msg::FileDialog(action) => {
                if let Some(dialog) = &mut self.file {
                    dialog.handle(action, ui);
                }
            }
            Msg::FileResult(result) => {
                self.file = None;
                self.file_result(result, ui);
            }
            _ => {}
        }
        let status = match &msg {
            Msg::Scheme(which) => {
                let scheme = match which {
                    Which::Standard => Scheme::windows_standard(),
                    Which::Classic => Scheme::windows_classic(),
                    Which::Dark => Scheme::classic_dark(),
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
                self.file_selected = *which == Which::File;
                ui[self.schemes[*which as usize]].set_checked(true);
                if self.theme != ThemeChoice::Classic {
                    let name = ui.scheme().name.clone();
                    self.sync_theme_controls(ui, &name);
                }
                self.refresh_menu(ui);
                text
            }
            Msg::Theme(choice) => self.change_theme(ui, *choice),
            Msg::ThemeScheme(index) => self.change_theme_scheme(ui, *index),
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
            Msg::Spin(value) => format!("Spin: {value}"),
            Msg::Calendar(date) => format!("Date: {}", date.short()),
            Msg::Picked(DateTimeValue::Date(date)) => {
                format!("Date and time: {}", date.long())
            }
            Msg::Picked(DateTimeValue::Time(time)) => format!("Time: {}", time.format()),
            Msg::Picked(DateTimeValue::None) => "Date and time: none".to_string(),
            Msg::Cues(always) => {
                ui.set_keyboard_cues(if *always {
                    KeyboardCues::Always
                } else {
                    KeyboardCues::WhenUsed
                });
                "Keyboard cues changed.".into()
            }
            Msg::ContextMenu(point) => {
                let menu = scheme_menu(
                    self.theme,
                    self.scheme,
                    &ui.scheme().name.clone(),
                    &self.theme_schemes,
                    self.file_scheme.is_ok(),
                )
                .separator()
                .item(MenuItem::new("&About Bevel Gallery").on_click(Msg::About));
                ui.popup_menu(self.form, menu, *point);
                format!("Context menu at {}, {}", point.x, point.y)
            }
            Msg::About => format!("Bevel Gallery, bevel {}", bevel::VERSION),
            Msg::ShowOpen => "Open".into(),
            Msg::ShowSaveAs => "Save As".into(),
            Msg::FileDialog(_) | Msg::FileResult(_) => self.idle_status.clone(),
            Msg::ShowNewWidgets => {
                self.open_demo(ui);
                "Opened the pick list and links demo.".into()
            }
            Msg::OpenDemoPick => {
                if let Some(demo) = &self.demo {
                    let (pick, button) = (demo.pick, demo.open_button);
                    ui.open_pick_list_below(pick, button);
                }
                "Pick list opened.".into()
            }
            Msg::DemoPick(index) => {
                if let Some(demo) = &self.demo {
                    let status = demo.status;
                    let name = DEMO_ITEMS.get(*index).map_or("row", |row| row.0);
                    ui[status].set_caption(format!("Picked #{index}: {name}"));
                }
                "Picked a row.".into()
            }
            Msg::DemoCancel => {
                if let Some(demo) = &self.demo {
                    let status = demo.status;
                    ui[status].set_caption("Pick list canceled.");
                }
                "Pick list canceled.".into()
            }
            Msg::DemoLink => {
                if let Some(demo) = &self.demo {
                    let status = demo.status;
                    ui[status].set_caption("Link clicked.");
                }
                "Link clicked.".into()
            }
            Msg::DemoToggle(on) => {
                if let Some(demo) = &self.demo {
                    let status = demo.status;
                    ui[status].set_caption(format!("Toggle: {}.", if *on { "on" } else { "off" }));
                }
                format!("Toggle: {on}.")
            }
            Msg::DemoClosed => {
                if let Some(demo) = self.demo.take() {
                    ui.close(demo.form);
                }
                "Closed the demo form.".into()
            }
            Msg::Exit => {
                ui.close(self.form);
                "Exit".into()
            }
        };
        // Logged too, for the OS-level input tests (tools/linux-ui, tools/desktop-drive).
        log::info!(target: "gallery", "{status}");
        // Switching back to Classic restores the frame exactly, status line included; the log
        // still records the theme change.
        if matches!(msg, Msg::Theme(ThemeChoice::Classic)) {
            ui[self.status].set_caption(self.idle_status.clone());
        } else {
            ui[self.status].set_caption(status);
        }
    }
}

/// The scheme choices for the active theme, as radio items. Classic keeps the two built-in
/// schemes and the RON file in the positions the example has always used.
fn scheme_menu(
    theme: ThemeChoice,
    current: Which,
    current_name: &str,
    theme_schemes: &[String],
    file_ok: bool,
) -> Menu<Msg> {
    let item = |caption: &str, which: Which| {
        MenuItem::new(caption)
            .on_click(Msg::Scheme(which))
            .radio(true)
            .checked(current == which)
    };
    if theme == ThemeChoice::Classic {
        return Menu::new()
            .item(item("Windows &Standard", Which::Standard))
            .item(item("Windows &Classic", Which::Classic))
            .item(item("Classic Dar&k", Which::Dark))
            .item(item("&RON File", Which::File).enabled(file_ok));
    }
    let mut menu = Menu::new();
    for (index, name) in theme_schemes.iter().enumerate() {
        menu = menu.item(
            MenuItem::new(name.clone())
                .on_click(Msg::ThemeScheme(Some(index)))
                .radio(true)
                .checked(name == current_name),
        );
    }
    if file_ok {
        menu = menu
            .separator()
            .item(MenuItem::new("&RON File").on_click(Msg::Scheme(Which::File)));
    }
    menu
}

/// Class, XP and Vista, as radio items under View → Theme.
fn theme_menu(current: ThemeChoice) -> Menu<Msg> {
    let item = |name: &str, theme: ThemeChoice| {
        MenuItem::new(name)
            .on_click(Msg::Theme(theme))
            .radio(true)
            .checked(current == theme)
    };
    Menu::new()
        .item(item("&Classic", ThemeChoice::Classic))
        .item(item("&XP", ThemeChoice::Xp))
        .item(item("&Vista", ThemeChoice::Vista))
}

fn menu_bar(
    theme: ThemeChoice,
    current: Which,
    current_name: &str,
    theme_schemes: &[String],
    file_ok: bool,
) -> Menu<Msg> {
    Menu::new()
        .submenu(
            "&File",
            Menu::new()
                .item(
                    MenuItem::new("&Open...")
                        .with_shortcut(Shortcut::ctrl('o'))
                        .on_click(Msg::ShowOpen),
                )
                .item(
                    MenuItem::new("Save &As...")
                        .with_shortcut(Shortcut::ctrl('s'))
                        .on_click(Msg::ShowSaveAs),
                )
                .separator()
                .item(MenuItem::new("E&xit").on_click(Msg::Exit)),
        )
        .submenu(
            "&View",
            scheme_menu(theme, current, current_name, theme_schemes, file_ok)
                .separator()
                .submenu("&Theme", theme_menu(theme)),
        )
        .submenu(
            "&Help",
            Menu::new()
                .item(MenuItem::new("&New widgets...").on_click(Msg::ShowNewWidgets))
                .separator()
                .item(MenuItem::new("&About Bevel Gallery").on_click(Msg::About)),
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

    use super::{Gallery, Msg, ThemeChoice};

    fn harness() -> Harness<Gallery> {
        Harness::<Gallery>::new(740, 420).expect("a GPU adapter")
    }

    #[test]
    fn the_sandstone_file_parses() {
        let scheme = bevel::Scheme::from_ron(super::SANDSTONE).expect("valid scheme file");
        assert_eq!(scheme.name, "Sandstone");
        assert_eq!(scheme.metrics.caption_height, 20);
    }

    /// The Classic frame readback is byte-exact sRGB, independent of the OS display profile
    /// or compositor color management: the fixed button face and the calendar's highlight
    /// title band must come out as their scheme values. This is the readback counterpart of
    /// the desktop-drive screenshot comparison (see docs/themes.md).
    #[test]
    fn classic_colors_are_exact_in_offscreen_readback() {
        let mut h = Harness::<Gallery>::scaled(740, 420, 2).expect("a GPU adapter");
        let image = h.render();
        let has = |rgb: [u8; 3]| {
            image
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[..3] == rgb)
        };
        assert!(
            has([212, 208, 200]),
            "Classic button face d4d0c8 must read back as (212,208,200)"
        );
        assert!(
            has([10, 36, 106]),
            "Classic calendar header 0a246a must read back as (10,36,106)"
        );
    }

    #[test]
    fn renders_in_every_scheme() {
        let mut h = harness();
        h.assert_snapshot("gallery_standard");
        // Alt+L picks Windows Classic, Alt+K Classic Dark, Alt+S the scheme file (its
        // caption is "&Sandstone (RON file)").
        h.press_key(Key::Char('l'), Modifiers::ALT);
        h.assert_snapshot("gallery_classic");
        h.press_key(Key::Char('k'), Modifiers::ALT);
        let status = h.app().status;
        assert_eq!(h.ui()[status].caption(), "Scheme: Classic Dark");
        h.assert_snapshot("gallery_classic_dark");
        h.press_key(Key::Char('s'), Modifiers::ALT);
        h.assert_snapshot("gallery_sandstone");
    }

    #[test]
    fn the_spin_edit_steps() {
        let mut h = harness();
        let spin = h.app().spin;
        let rect = h.widget_rect(spin).expect("the spin is laid out");
        assert!(
            rect.y + rect.height < 420,
            "the spin is on screen: {rect:?}"
        );
        h.focus_widget(spin);
        h.press_key(Key::Up, Modifiers::NONE);
        h.render();
        assert_eq!(h.ui()[spin].value(), 43);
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
    fn the_menu_switches_themes() {
        let mut h = harness();
        // Alt+V opens View; skip the four scheme items and the separator, open Theme, then
        // pick the second item: XP.
        h.press_key(Key::Char('v'), Modifiers::ALT);
        for _ in 0..4 {
            h.press_key(Key::Down, Modifiers::NONE);
        }
        h.press_key(Key::Right, Modifiers::NONE);
        h.press_key(Key::Down, Modifiers::NONE);
        h.press_key(Key::Enter, Modifiers::NONE);
        let status = h.app().status;
        assert_eq!(h.ui()[status].caption(), "Theme: XP, scheme: Luna Blue");
        // The theme row appeared and the Classic row is hidden.
        let xp_radio = h.app().theme_row[1];
        assert!(h.ui()[xp_radio].is_visible());
        assert!(h.ui()[xp_radio].is_checked());
        let classic_radio = h.app().schemes[0];
        assert!(!h.ui()[classic_radio].is_visible());
    }

    #[test]
    fn switching_themes_and_back_restores_classic() {
        let mut h = harness();
        let classic = h.render();
        h.send(Msg::Theme(ThemeChoice::Xp));
        h.assert_snapshot("gallery_xp");
        h.send(Msg::ThemeScheme(Some(1)));
        h.assert_snapshot("gallery_xp_olive");
        h.send(Msg::ThemeScheme(Some(2)));
        h.assert_snapshot("gallery_xp_silver");
        h.send(Msg::ThemeScheme(Some(3)));
        h.assert_snapshot("gallery_xp_dark");
        h.send(Msg::Theme(ThemeChoice::Vista));
        h.assert_snapshot("gallery_vista");
        h.send(Msg::ThemeScheme(Some(1)));
        h.assert_snapshot("gallery_vista_dark");
        h.send(Msg::Theme(ThemeChoice::Classic));
        assert_eq!(
            classic,
            h.render(),
            "Classic renders exactly as it did before the switch"
        );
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

    #[test]
    fn new_widgets_demo_toggles_and_has_details() {
        let mut h = harness();
        h.send(Msg::ShowNewWidgets);
        let (toggle, status) = {
            let demo = h.app().demo.as_ref().expect("the demo form opened");
            (demo.toggle, demo.status)
        };
        h.click_widget(toggle);
        assert!(h.ui()[toggle].is_checked());
        assert_eq!(h.ui()[status].caption(), "Toggle: on.");
    }

    #[test]
    fn new_widgets_demo_picks_a_row() {
        let mut h = harness();
        h.send(Msg::ShowNewWidgets);
        let (pick, status) = {
            let demo = h.app().demo.as_ref().expect("the demo form opened");
            (demo.pick, demo.status)
        };
        h.send(Msg::OpenDemoPick);
        assert!(h.ui()[pick].is_open());
        h.type_text("potion");
        assert_eq!(h.ui()[pick].selected(), Some(2));
        h.press_key(Key::Enter, Modifiers::NONE);
        assert!(!h.ui()[pick].is_open());
        assert_eq!(h.ui()[status].caption(), "Picked #2: Health potion");
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
