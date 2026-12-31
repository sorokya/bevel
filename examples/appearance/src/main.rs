//! The Appearance editor: a sample form in the middle, and the Win32 Display Properties →
//! Appearance → Advanced controls beside it. Pick a theme (Classic, XP or Vista), pick an
//! element, change its two colors or its metrics, then save the scheme as RON and load it
//! back. The browser build shows the RON in a read-only edit box instead of writing a file.
//!
//! Fonts: the XP and Vista faces are not part of the MIT `bevel` crate. Native builds read the
//! `.bvf` strikes from `crates/bevel-fonts/fonts` (the current directory, the workspace source tree, or
//! beside the executable); the browser embeds them. See `README.md` for the license duty.

use std::path::Path;

use bevel::{
    Align, Application, Button, Canvas, CheckBox, Color, ComboBox, Drawing, Edit, Font, FormId,
    GroupBox, Handle, Label, ListBox, MouseButton, MouseKind, PageControl, Panel, ProgressBar,
    RadioButton, Scheme, StatusBar, StatusPanel, TabSheet, Theme, ToolBar, ToolButton, Ui,
};

#[path = "../../shared/app_icons.rs"]
mod app_icons;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The themes the editor can preview.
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

/// The five Win98 Appearance metrics, in field order.
const METRICS: [&str; 5] = [
    "Active Window Border",
    "Active Title Bar",
    "Caption Buttons",
    "Scrollbar",
    "Menu",
];

/// A small palette in the spirit of the Win32 color picker.
const PALETTE: [Color; 14] = [
    Color::rgb(0x000000),
    Color::rgb(0x808080),
    Color::rgb(0xc0c0c0),
    Color::rgb(0xffffff),
    Color::rgb(0x800000),
    Color::rgb(0xff0000),
    Color::rgb(0x808000),
    Color::rgb(0xffff00),
    Color::rgb(0x008000),
    Color::rgb(0x00ff00),
    Color::rgb(0x000080),
    Color::rgb(0x0000ff),
    Color::rgb(0x008080),
    Color::rgb(0x00ffff),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Theme(ThemeChoice),
    /// An element from either the combo box or the list.
    Element(Option<usize>),
    /// A scheme from the active theme's scheme list.
    Scheme(Option<usize>),
    /// A `#rrggbb` field: 0 is Color 1, 1 is Color 2.
    ColorText(usize, String),
    /// One of the five metric fields.
    Metric(usize, String),
    /// A swatch was clicked; it sets Color 1.
    Palette(Color),
    Load,
    Save,
}

/// How one color field reads and writes a [`Scheme`].
#[derive(Clone)]
enum Access {
    /// A Classic system color, through a getter and setter pair.
    Classic {
        get: fn(&Scheme) -> Color,
        set: fn(&mut Scheme, Color),
    },
    /// A named theme role. `default` is the value the theme's default scheme gives it.
    Role { name: String, default: Color },
}

impl Access {
    fn get(&self, scheme: &Scheme) -> Color {
        match self {
            Access::Classic { get, .. } => get(scheme),
            Access::Role { name, default } => scheme.roles.get(name).copied().unwrap_or(*default),
        }
    }

    fn set(&self, scheme: &mut Scheme, color: Color) {
        match self {
            Access::Classic { set, .. } => set(scheme, color),
            Access::Role { name, .. } => {
                scheme.roles.insert(name.clone(), color);
            }
        }
    }
}

/// One Appearance "item": a label and the one or two colors it edits.
#[derive(Clone)]
struct Element {
    label: String,
    first: Access,
    second: Option<Access>,
}

impl Element {
    fn classic(
        label: &str,
        get: fn(&Scheme) -> Color,
        set: fn(&mut Scheme, Color),
        second: Option<Access>,
    ) -> Self {
        Self {
            label: label.to_owned(),
            first: Access::Classic { get, set },
            second,
        }
    }
}

/// The `<label>:` + edit rows the editor shows.
pub struct Appearance {
    form: FormId,
    theme: ThemeChoice,
    /// The scheme being edited and previewed.
    scheme: Scheme,
    elements: Vec<Element>,
    element: usize,
    status: Handle<StatusBar<Msg>>,
    item_box: Handle<ComboBox<Msg>>,
    item_list: Handle<ListBox<Msg>>,
    colors: [Handle<Edit<Msg>>; 2],
    metrics: [Handle<Edit<Msg>>; 5],
    path: Handle<Edit<Msg>>,
    ron: Handle<Edit<Msg>>,
    theme_radios: [Handle<RadioButton<Msg>>; 3],
    scheme_box: Handle<ComboBox<Msg>>,
    scheme_names: Vec<String>,
    toolbar: Handle<ToolBar<Msg>>,
}

/// The theme faces the example uses. Fonts are not part of the MIT `bevel` crate
/// (`assets/fonts/README.md`); an app that embeds one must ship its license.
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

/// The Classic system colors, Win98 Appearance order and labels.
fn classic_elements() -> Vec<Element> {
    let gradient = |field: fn(&Scheme) -> Color, set: fn(&mut Scheme, Color)| Access::Classic {
        get: field,
        set,
    };
    vec![
        Element::classic(
            "Active Title Bar",
            |s| s.active_caption,
            |s, c| s.active_caption = c,
            Some(gradient(
                |s| s.gradient_active_caption,
                |s, c| s.gradient_active_caption = c,
            )),
        ),
        Element::classic(
            "Inactive Title Bar",
            |s| s.inactive_caption,
            |s, c| s.inactive_caption = c,
            Some(gradient(
                |s| s.gradient_inactive_caption,
                |s, c| s.gradient_inactive_caption = c,
            )),
        ),
        Element::classic("Menu", |s| s.menu, |s, c| s.menu = c, None),
        Element::classic(
            "Selected Items",
            |s| s.highlight,
            |s, c| s.highlight = c,
            None,
        ),
        Element::classic(
            "ToolTip",
            |s| s.info_background,
            |s, c| s.info_background = c,
            None,
        ),
        Element::classic("Window", |s| s.window, |s, c| s.window = c, None),
        Element::classic(
            "3D Objects",
            |s| s.button_face,
            |s, c| s.button_face = c,
            None,
        ),
        Element::classic(
            "Active Window Border",
            |s| s.active_border,
            |s, c| s.active_border = c,
            None,
        ),
        Element::classic(
            "Inactive Window Border",
            |s| s.inactive_border,
            |s, c| s.inactive_border = c,
            None,
        ),
        Element::classic(
            "Application Background",
            |s| s.app_workspace,
            |s, c| s.app_workspace = c,
            None,
        ),
        Element::classic("Desktop", |s| s.desktop, |s, c| s.desktop = c, None),
        Element::classic(
            "Button Text",
            |s| s.button_text,
            |s, c| s.button_text = c,
            None,
        ),
        Element::classic(
            "Window Text",
            |s| s.window_text,
            |s, c| s.window_text = c,
            None,
        ),
        Element::classic(
            "Highlight Text",
            |s| s.highlight_text,
            |s, c| s.highlight_text = c,
            None,
        ),
        Element::classic("Gray Text", |s| s.gray_text, |s, c| s.gray_text = c, None),
        Element::classic(
            "Caption Text",
            |s| s.caption_text,
            |s, c| s.caption_text = c,
            None,
        ),
        Element::classic(
            "Inactive Caption Text",
            |s| s.inactive_caption_text,
            |s, c| s.inactive_caption_text = c,
            None,
        ),
        Element::classic(
            "Button Highlight",
            |s| s.button_highlight,
            |s, c| s.button_highlight = c,
            None,
        ),
        Element::classic(
            "Button Light",
            |s| s.button_light,
            |s, c| s.button_light = c,
            None,
        ),
        Element::classic(
            "Button Shadow",
            |s| s.button_shadow,
            |s, c| s.button_shadow = c,
            None,
        ),
        Element::classic(
            "Button Dark Shadow",
            |s| s.button_dark_shadow,
            |s, c| s.button_dark_shadow = c,
            None,
        ),
        Element::classic("Scrollbar", |s| s.scrollbar, |s, c| s.scrollbar = c, None),
        Element::classic("Hotlight", |s| s.hot_light, |s, c| s.hot_light = c, None),
        Element::classic("Info Text", |s| s.info_text, |s, c| s.info_text = c, None),
        Element::classic(
            "Window Frame",
            |s| s.window_frame,
            |s, c| s.window_frame = c,
            None,
        ),
        Element::classic("Menu Text", |s| s.menu_text, |s, c| s.menu_text = c, None),
    ]
}

/// The theme's own roles, as Appearance items. Their default values come from the theme's
/// default scheme, so a role the current scheme does not override still shows a color.
fn role_elements(theme: &Theme) -> Vec<Element> {
    let defaults = &theme.default_scheme().roles;
    theme
        .role_names()
        .map(|name| Element {
            label: pretty_name(name),
            first: Access::Role {
                name: name.to_owned(),
                default: defaults
                    .get(name)
                    .copied()
                    .unwrap_or_else(|| Color::rgb(0xc0c0c0)),
            },
            second: None,
        })
        .collect()
}

fn pretty_name(name: &str) -> String {
    let mut out = String::new();
    for part in name.split('_') {
        if !out.is_empty() {
            out.push(' ');
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.extend(chars);
        }
    }
    out
}

fn elements_for(theme: ThemeChoice) -> Vec<Element> {
    match theme {
        ThemeChoice::Classic => classic_elements(),
        ThemeChoice::Xp => role_elements(&Theme::try_xp().expect("the embedded XP theme loads")),
        ThemeChoice::Vista => {
            role_elements(&Theme::try_vista().expect("the embedded Vista theme loads"))
        }
    }
}

fn draw_palette(drawing: &mut Drawing) {
    for (index, color) in PALETTE.into_iter().enumerate() {
        let rect = palette_rect(index);
        drawing.rectangle(rect, Color::rgb(0x000000), color);
    }
}

fn palette_rect(index: usize) -> bevel::Rect {
    bevel::Rect::new(2 + index as i32 * 18, 2, 14, 14)
}

fn palette_at(point: bevel::Point) -> Option<Color> {
    PALETTE
        .iter()
        .enumerate()
        .find(|(index, _)| palette_rect(*index).contains(point))
        .map(|(_, color)| *color)
}

#[cfg(not(target_arch = "wasm32"))]
fn save_scheme(path: &Path, scheme: &Scheme) -> Result<(), String> {
    std::fs::write(path, scheme.to_ron())
        .map_err(|error| format!("{}: {error}", path.to_string_lossy()))
}

fn load_scheme(path: &Path) -> Result<Scheme, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("{}: {error}", path.to_string_lossy()))?;
    Scheme::from_ron(&text).map_err(|error| format!("{}: {error}", path.to_string_lossy()))
}

impl Appearance {
    /// Repaints the sample and the editor after `self.scheme` changed.
    fn apply(&mut self, ui: &mut Ui<Msg>, action: impl Into<String>) {
        let action = action.into();
        ui.set_scheme(self.scheme.clone());
        self.refresh_ron(ui);
        let status = format!("Theme: {}, scheme: {}", self.theme.name(), self.scheme.name);
        ui[self.status].set_text(0, status.clone());
        ui[self.status].set_text(1, action.clone());
        log::info!(target: "appearance", "{status}; {action}");
    }

    fn refresh_ron(&self, ui: &mut Ui<Msg>) {
        let ron = self.scheme.to_ron();
        ui[self.ron].set_text(ron);
        ui[self.ron].set_selection(0, 0);
    }

    fn refresh_items(&mut self, ui: &mut Ui<Msg>) {
        let labels: Vec<String> = self.elements.iter().map(|e| e.label.clone()).collect();
        ui[self.item_box].set_items(labels.clone());
        ui[self.item_box].set_selected(Some(self.element));
        ui[self.item_list].set_items(labels);
        ui[self.item_list].set_selected(Some(self.element));
    }

    fn refresh_element_fields(&self, ui: &mut Ui<Msg>) {
        let element = &self.elements[self.element];
        let first = element.first.get(&self.scheme);
        let second = element
            .second
            .as_ref()
            .map(|access| access.get(&self.scheme));
        ui[self.colors[0]].set_text(first.to_hex());
        ui[self.colors[1]].set_text(
            second
                .map(|color| color.to_hex())
                .unwrap_or_else(|| "-- disabled --".to_owned()),
        );
        ui[self.colors[1]].set_enabled(second.is_some());
    }

    fn refresh_metrics(&self, ui: &mut Ui<Msg>) {
        let metrics = self.scheme.metrics;
        let values = [
            metrics.border_width,
            metrics.caption_height,
            metrics.caption_button_width,
            metrics.scrollbar_size,
            metrics.menu_height,
        ];
        for (handle, value) in self.metrics.iter().zip(values) {
            ui[*handle].set_text(value.to_string());
        }
    }

    fn refresh_theme_radios(&self, ui: &mut Ui<Msg>) {
        for (radio, choice) in self.theme_radios.into_iter().zip([
            ThemeChoice::Classic,
            ThemeChoice::Xp,
            ThemeChoice::Vista,
        ]) {
            ui[radio].set_checked(choice == self.theme);
        }
        // The toolbar's three grouped check buttons mirror the same choice.
        for index in 0..3 {
            ui[self.toolbar].set_down(index, index == self.theme as usize);
        }
    }

    fn refresh_scheme_box(&self, ui: &mut Ui<Msg>) {
        ui[self.scheme_box].set_items(self.scheme_names.clone());
        let selected = self
            .scheme_names
            .iter()
            .position(|name| name == &self.scheme.name);
        ui[self.scheme_box].set_selected(selected);
    }

    fn set_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) -> String {
        self.theme = choice;
        let theme = choice.build();
        self.scheme_names = theme.schemes().map(|scheme| scheme.name.clone()).collect();
        ui.set_theme(theme);
        self.scheme = ui.scheme().clone();
        self.elements = elements_for(choice);
        self.element = 0;
        self.refresh_items(ui);
        self.refresh_element_fields(ui);
        self.refresh_metrics(ui);
        self.refresh_ron(ui);
        self.refresh_theme_radios(ui);
        self.refresh_scheme_box(ui);
        let status = format!("Theme: {}, scheme: {}", choice.name(), self.scheme.name);
        ui[self.status].set_text(0, status.clone());
        status
    }

    fn select_scheme(&mut self, ui: &mut Ui<Msg>, index: Option<usize>) -> String {
        let Some(index) = index else {
            return "No scheme selected.".to_owned();
        };
        let Some(scheme) = ui
            .theme()
            .and_then(|theme| theme.schemes().nth(index))
            .cloned()
        else {
            return "No such scheme.".to_owned();
        };
        self.scheme = scheme.clone();
        self.apply(ui, format!("Scheme: {}", scheme.name));
        format!("Scheme: {}", scheme.name)
    }

    fn select_element(&mut self, ui: &mut Ui<Msg>, index: Option<usize>) -> String {
        let Some(index) = index.filter(|index| *index < self.elements.len()) else {
            return "No element selected.".to_owned();
        };
        self.element = index;
        ui[self.item_box].set_selected(Some(index));
        ui[self.item_list].set_selected(Some(index));
        self.refresh_element_fields(ui);
        format!("Element: {}", self.elements[index].label)
    }

    fn edit_color(&mut self, ui: &mut Ui<Msg>, slot: usize, text: &str) {
        let Ok(color) = Color::from_hex(text.trim()) else {
            ui[self.status].set_text(1, format!("Color {}: {text:?} is not #rrggbb", slot + 1));
            return;
        };
        let element = self.elements[self.element].clone();
        let access = if slot == 0 {
            Some(&element.first)
        } else {
            element.second.as_ref()
        };
        let Some(access) = access else {
            return;
        };
        access.set(&mut self.scheme, color);
        self.apply(ui, format!("Color {}: {}", slot + 1, color.to_hex()));
    }

    fn edit_metric(&mut self, ui: &mut Ui<Msg>, index: usize, text: &str) {
        let Ok(value) = text.trim().parse::<i32>() else {
            ui[self.status].set_text(1, format!("{}: {text:?} is not a number", METRICS[index]));
            return;
        };
        if value < 0 {
            ui[self.status].set_text(1, format!("{}: must not be negative", METRICS[index]));
            return;
        }
        match index {
            0 => self.scheme.metrics.border_width = value,
            1 => self.scheme.metrics.caption_height = value,
            2 => self.scheme.metrics.caption_button_width = value,
            3 => self.scheme.metrics.scrollbar_size = value,
            _ => self.scheme.metrics.menu_height = value,
        }
        self.apply(ui, format!("{}: {value}", METRICS[index]));
    }

    fn pick_palette(&mut self, ui: &mut Ui<Msg>, color: Color) {
        let element = self.elements[self.element].clone();
        element.first.set(&mut self.scheme, color);
        ui[self.colors[0]].set_text(color.to_hex());
        self.apply(ui, format!("Color 1: {}", color.to_hex()));
    }

    fn load(&mut self, ui: &mut Ui<Msg>) -> String {
        let path = ui[self.path].text().to_owned();
        match load_scheme(Path::new(&path)) {
            Ok(scheme) => {
                self.scheme = scheme;
                self.elements = elements_for(self.theme);
                self.element = 0;
                self.refresh_items(ui);
                self.refresh_element_fields(ui);
                self.refresh_metrics(ui);
                self.refresh_scheme_box(ui);
                self.apply(ui, format!("Loaded {path}"));
                format!("Loaded {path}")
            }
            Err(error) => {
                ui[self.status].set_text(1, error.clone());
                error
            }
        }
    }

    fn save(&mut self, ui: &mut Ui<Msg>) -> String {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = ui[self.path].text().to_owned();
            match save_scheme(Path::new(&path), &self.scheme) {
                Ok(()) => {
                    let text = format!("Saved {path}");
                    ui[self.status].set_text(1, text.clone());
                    log::info!(target: "appearance", "{text}");
                    text
                }
                Err(error) => {
                    ui[self.status].set_text(1, error.clone());
                    error
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.refresh_ron(ui);
            ui[self.ron].select_all();
            ui.focus(self.ron);
            let text = "The scheme RON is in the box; select and copy it.";
            ui[self.status].set_text(1, text);
            log::info!(target: "appearance", "{text}");
            text.to_owned()
        }
    }
}

impl Application for Appearance {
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
        let built_theme = theme.build();
        let scheme_names: Vec<String> = built_theme
            .schemes()
            .map(|scheme| scheme.name.clone())
            .collect();
        ui.set_theme(built_theme);
        let scheme = ui.scheme().clone();
        let elements = elements_for(theme);
        let labels: Vec<String> = elements.iter().map(|e| e.label.clone()).collect();

        let mut form = ui
            .form()
            .caption("Display Properties - Appearance")
            .icon(app_icons::appearance())
            .size(720, 600);

        // The toolbar: the three themes, then Load and Save. The theme buttons are grouped
        // check buttons, so exactly one is down.
        let toolbar = form.add(
            ToolBar::new()
                .show_captions(true)
                .list(true)
                .button_size(64, 22)
                .button(
                    ToolButton::check("Classic")
                        .grouped(true)
                        .down(theme == ThemeChoice::Classic)
                        .on_click(Msg::Theme(ThemeChoice::Classic)),
                )
                .button(
                    ToolButton::check("XP")
                        .grouped(true)
                        .down(theme == ThemeChoice::Xp)
                        .on_click(Msg::Theme(ThemeChoice::Xp)),
                )
                .button(
                    ToolButton::check("Vista")
                        .grouped(true)
                        .down(theme == ThemeChoice::Vista)
                        .on_click(Msg::Theme(ThemeChoice::Vista)),
                )
                .button(ToolButton::divider())
                .button(ToolButton::new("Load").on_click(Msg::Load))
                .button(ToolButton::new("Save").on_click(Msg::Save)),
        );

        // Left: the sample form, built from ordinary bevel widgets.
        let preview = form.add(GroupBox::new("Preview").bounds(8, 34, 356, 498));
        let sample = form.add_to(
            preview,
            Panel::new()
                .bevel_outer(bevel::Bevel::Raised)
                .bounds(10, 20, 336, 466),
        );
        form.add_to(
            sample,
            ToolBar::new()
                .auto_size(false)
                .bounds(4, 4, 328, 25)
                .show_captions(true)
                .list(true)
                .button_size(58, 22)
                .button(ToolButton::new("New"))
                .button(ToolButton::new("Open"))
                .button(ToolButton::new("Save")),
        );
        let pages = form.add_to(sample, PageControl::new().bounds(8, 34, 320, 348));
        let general = form.add_to(pages, TabSheet::new("General"));
        form.add_to(general, Label::new("Name:").bounds(12, 14, 50, 13));
        form.add_to(general, Edit::new("Sample").bounds(64, 12, 150, 21));
        form.add_to(general, Label::new("Type:").bounds(12, 44, 50, 13));
        form.add_to(
            general,
            ComboBox::new()
                .items(["Document", "Picture", "Application"])
                .with_selected(0)
                .bounds(64, 42, 150, 21),
        );
        form.add_to(general, CheckBox::new("&Bold").bounds(12, 74, 140, 17));
        form.add_to(
            general,
            CheckBox::new("&Italic")
                .checked(true)
                .bounds(12, 96, 140, 17),
        );
        form.add_to(
            general,
            CheckBox::new("Disabled")
                .enabled(false)
                .bounds(12, 118, 140, 17),
        );
        form.add_to(general, RadioButton::new("S&mall").bounds(180, 74, 120, 17));
        form.add_to(
            general,
            RadioButton::new("&Medium")
                .checked(true)
                .bounds(180, 96, 120, 17),
        );
        form.add_to(
            general,
            RadioButton::new("&Large").bounds(180, 118, 120, 17),
        );
        form.add_to(
            general,
            ListBox::new()
                .items([
                    "First item",
                    "Second item",
                    "Third item",
                    "Fourth item",
                    "Fifth item",
                ])
                .with_selected(1)
                .bounds(12, 146, 296, 120),
        );
        form.add_to(
            general,
            Button::new("OK").default(true).bounds(112, 274, 80, 23),
        );
        form.add_to(general, Button::new("Cancel").bounds(200, 274, 80, 23));

        let details = form.add_to(pages, TabSheet::new("Details"));
        form.add_to(
            details,
            ListBox::new()
                .items(["Alpha", "Beta", "Gamma", "Delta"])
                .bounds(12, 12, 296, 150),
        );
        form.add_to(details, Label::new("Progress:").bounds(12, 178, 60, 13));
        form.add_to(
            details,
            ProgressBar::horizontal()
                .with_range(0, 100)
                .with_position(62)
                .bounds(78, 176, 230, 18),
        );

        form.add_to(
            sample,
            StatusBar::new()
                .align(Align::None)
                .bounds(4, 442, 328, 20)
                .simple_text("Ready"),
        );

        // Right: the Appearance item, size, color and scheme controls.
        let theme_box = form.add(GroupBox::new("Theme").bounds(372, 34, 340, 64));
        let classic_theme = form.add_to(
            theme_box,
            RadioButton::new("&Classic")
                .checked(theme == ThemeChoice::Classic)
                .bounds(12, 18, 84, 17)
                .on_select(Msg::Theme(ThemeChoice::Classic)),
        );
        let xp_theme = form.add_to(
            theme_box,
            RadioButton::new("&XP")
                .checked(theme == ThemeChoice::Xp)
                .bounds(104, 18, 52, 17)
                .on_select(Msg::Theme(ThemeChoice::Xp)),
        );
        let vista_theme = form.add_to(
            theme_box,
            RadioButton::new("&Vista")
                .checked(theme == ThemeChoice::Vista)
                .bounds(164, 18, 66, 17)
                .on_select(Msg::Theme(ThemeChoice::Vista)),
        );
        form.add_to(theme_box, Label::new("&Scheme:").bounds(12, 41, 48, 13));
        let scheme_box = form.add_to(
            theme_box,
            ComboBox::new()
                .items(scheme_names.clone())
                .with_selected(0)
                .with_hint("Classic, XP and Vista each offer light and dark schemes.")
                .bounds(64, 37, 264, 21)
                .on_change(Msg::Scheme),
        );

        let item_box = form.add(GroupBox::new("Item").bounds(372, 106, 340, 140));
        form.add_to(item_box, Label::new("&Item:").bounds(12, 18, 50, 13));
        let item_combo = form.add_to(
            item_box,
            ComboBox::new()
                .items(labels.clone())
                .with_selected(0)
                .bounds(64, 16, 264, 21)
                .on_change(Msg::Element),
        );
        let item_list = form.add_to(
            item_box,
            ListBox::new()
                .items(labels)
                .with_selected(0)
                .bounds(12, 44, 316, 84)
                .on_change(Msg::Element),
        );

        let size_box = form.add(GroupBox::new("Size").bounds(372, 254, 340, 86));
        let metric_rows = [
            (0, "Active Window &Border:", 12, 18, 138, 16),
            (1, "Active &Title Bar:", 12, 42, 138, 40),
            (2, "Caption &Buttons:", 184, 18, 280, 16),
            (3, "&Scrollbar:", 184, 42, 280, 40),
            (4, "&Menu:", 12, 66, 138, 64),
        ];
        let mut metric_handles = Vec::new();
        for (index, caption, lx, ly, ex, ey) in metric_rows {
            form.add_to(size_box, Label::new(caption).bounds(lx, ly, 100, 13));
            let edit = form.add_to(
                size_box,
                Edit::new("")
                    .bounds(ex, ey, 38, 21)
                    .on_change(move |text| Msg::Metric(index, text)),
            );
            metric_handles.push(edit);
        }

        let color_box = form.add(GroupBox::new("Color").bounds(372, 348, 340, 88));
        form.add_to(color_box, Label::new("Color &1:").bounds(12, 20, 50, 13));
        let color1 = form.add_to(
            color_box,
            Edit::new("")
                .bounds(64, 18, 80, 21)
                .on_change(|text| Msg::ColorText(0, text)),
        );
        form.add_to(color_box, Label::new("Color &2:").bounds(154, 20, 50, 13));
        let color2 = form.add_to(
            color_box,
            Edit::new("")
                .bounds(206, 18, 80, 21)
                .on_change(|text| Msg::ColorText(1, text)),
        );
        form.add_to(color_box, Label::new("&Palette:").bounds(12, 52, 50, 13));
        let palette = form.add_to(
            color_box,
            Canvas::new()
                .focusable(true)
                .bounds(64, 48, 260, 20)
                .on_mouse(|event| {
                    if matches!(event.kind, MouseKind::Down(MouseButton::Left)) {
                        palette_at(event.position).map(Msg::Palette)
                    } else {
                        None
                    }
                }),
        );

        let file_box = form.add(GroupBox::new("Scheme file").bounds(372, 444, 340, 88));
        form.add_to(file_box, Label::new("Scheme &file:").bounds(12, 18, 74, 13));
        let path = form.add_to(
            file_box,
            Edit::new("appearance-scheme.ron").bounds(90, 16, 176, 21),
        );
        form.add_to(
            file_box,
            Button::new("&Load")
                .bounds(272, 15, 56, 23)
                .on_click(Msg::Load),
        );
        form.add_to(
            file_box,
            Button::new("&Save")
                .bounds(272, 42, 56, 23)
                .on_click(Msg::Save),
        );
        form.add_to(file_box, Label::new("&RON:").bounds(12, 44, 40, 13));
        let ron = form.add_to(
            file_box,
            Edit::new("").read_only(true).bounds(12, 62, 316, 21),
        );

        let status = form.add(
            StatusBar::new()
                .auto_size(false)
                .bounds(0, 0, 0, 20)
                .panel(StatusPanel::new(format!("Theme: {}", theme.name())).width(220))
                .panel(StatusPanel::new(format!("Scheme: {}", scheme.name))),
        );

        form.ui()[palette].draw(draw_palette);

        let theme_radios = [classic_theme, xp_theme, vista_theme];
        let colors = [color1, color2];
        let metrics: [Handle<Edit<Msg>>; 5] =
            metric_handles.try_into().expect("five metric fields");
        let app = Appearance {
            form: form.id(),
            theme,
            scheme,
            elements,
            element: 0,
            status,
            item_box: item_combo,
            item_list,
            colors,
            metrics,
            path,
            ron,
            theme_radios,
            scheme_box,
            scheme_names,
            toolbar,
        };
        {
            let ui = form.ui();
            app.refresh_scheme_box(ui);
            app.refresh_element_fields(ui);
            app.refresh_metrics(ui);
            app.refresh_ron(ui);
            if !missing_fonts.is_empty() {
                ui[status].set_text(1, format!("Fonts missing: {}", missing_fonts.join(", ")));
            }
        }
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        let _ = self.form;
        let status = match message {
            Msg::Theme(choice) => self.set_theme(ui, choice),
            Msg::Element(index) => self.select_element(ui, index),
            Msg::Scheme(index) => self.select_scheme(ui, index),
            Msg::ColorText(slot, text) => {
                self.edit_color(ui, slot, &text);
                ui[self.status].text(1).unwrap_or_default().to_owned()
            }
            Msg::Metric(index, text) => {
                self.edit_metric(ui, index, &text);
                ui[self.status].text(1).unwrap_or_default().to_owned()
            }
            Msg::Palette(color) => {
                self.pick_palette(ui, color);
                ui[self.status].text(1).unwrap_or_default().to_owned()
            }
            Msg::Load => self.load(ui),
            Msg::Save => self.save(ui),
        };
        // The theme/scheme panels were updated by `apply`; keep the action panel in step.
        ui[self.status].set_text(1, status);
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

/// The theme named by `BEVEL_APPEARANCE_THEME` or `--theme=<name>`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_APPEARANCE_THEME")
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
    bevel::run::<Appearance>()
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
    if let Err(error) = bevel::run_in::<Appearance>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{Appearance, Color, Msg, ThemeChoice, load_scheme, save_scheme};
    use bevel::{Scheme, testing::Harness};

    fn harness() -> Harness<Appearance> {
        Harness::<Appearance>::new(740, 620).expect("a GPU adapter")
    }

    #[test]
    fn editor_renders_in_every_theme() {
        let mut h = harness();
        h.assert_snapshot("appearance");
        h.send(Msg::Theme(ThemeChoice::Xp));
        h.assert_snapshot("appearance_xp");
        h.send(Msg::Theme(ThemeChoice::Vista));
        h.assert_snapshot("appearance_vista");
        h.send(Msg::Theme(ThemeChoice::Classic));
    }

    #[test]
    fn scheme_box_offers_and_applies_the_dark_schemes() {
        let mut h = harness();
        let names = h.app().scheme_names.clone();
        assert!(names.contains(&"Classic Dark".to_owned()), "{names:?}");
        let dark = names
            .iter()
            .position(|name| name == "Classic Dark")
            .expect("Classic Dark in the list");
        h.send(Msg::Scheme(Some(dark)));
        assert_eq!(h.app().scheme.name, "Classic Dark");
        assert!(h.app().scheme.is_dark());

        h.send(Msg::Theme(ThemeChoice::Xp));
        let names = h.app().scheme_names.clone();
        let dark = names
            .iter()
            .position(|name| name == "Luna Dark")
            .expect("Luna Dark in the list");
        h.send(Msg::Scheme(Some(dark)));
        assert_eq!(h.app().scheme.name, "Luna Dark");
        assert!(h.app().scheme.is_dark());

        h.send(Msg::Theme(ThemeChoice::Vista));
        let names = h.app().scheme_names.clone();
        let dark = names
            .iter()
            .position(|name| name == "Aero Dark")
            .expect("Aero Dark in the list");
        h.send(Msg::Scheme(Some(dark)));
        assert_eq!(h.app().scheme.name, "Aero Dark");
        assert!(h.app().scheme.is_dark());
    }

    #[test]
    fn save_then_load_round_trips() {
        let mut scheme = Scheme::windows_classic();
        scheme.active_caption = Color::rgb(0x123456);
        scheme.gradient_active_caption = Color::rgb(0x654321);
        scheme.metrics.caption_height = 23;
        scheme
            .roles
            .insert("custom_role".to_owned(), Color::rgb(0x0a0b0c));
        let path = std::env::temp_dir().join(format!(
            "bevel-appearance-{}-roundtrip.ron",
            std::process::id()
        ));
        save_scheme(&path, &scheme).expect("the scheme saves");
        let loaded = load_scheme(&path).expect("the scheme loads");
        let _ = std::fs::remove_file(&path);
        assert_eq!(scheme, loaded);
    }

    #[test]
    fn editing_a_color_updates_the_scheme_and_ron() {
        let mut h = harness();
        h.send(Msg::Element(Some(0)));
        h.send(Msg::ColorText(0, "#123456".to_owned()));
        assert_eq!(h.app().scheme.active_caption, Color::rgb(0x123456));
        assert!(h.app().scheme.to_ron().contains("#123456"));
        let ron = h.app().ron;
        assert!(h.ui()[ron].text().contains("#123456"));
        let status = h.app().status;
        assert!(
            h.ui()[status].text(1).unwrap_or("").contains("Color 1"),
            "the status line reports the edit"
        );
    }

    #[test]
    fn palette_sets_the_first_color() {
        let mut h = harness();
        // Color 1 of "Active Title Bar" is the first element.
        h.send(Msg::Palette(Color::rgb(0xff0000)));
        assert_eq!(h.app().scheme.active_caption, Color::rgb(0xff0000));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
