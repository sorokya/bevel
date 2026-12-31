//! Bevel Setup: an original 2002-era installer wizard built from bevel's widgets.
//!
//! One fixed 503×385 dialog carries eight pages: Welcome, License Agreement, Customer
//! Information, Setup Type, Custom Setup, Ready to Install, Installing and Finish. The layout
//! follows the Windows Installer wizards of 2000–2002 (a 58 px white banner on interior pages,
//! a 164 px left graphic on Welcome and Finish, and a 75×23 button row), but the artwork,
//! license text, product name and every glyph are original.
//!
//! The wizard has no menu bar, so the theme cycle is a hidden Ctrl+Shift+T accelerator (and a
//! command-line or URL option); see the README.

mod glyphs;

use std::time::Duration;

use bevel::{
    Align, Alignment, Anchors, Application, Bevel, BorderStyle, Button, Canvas, CheckBox, Color,
    Column, CommandBarStyle, Edit, FormId, Handle, Image, Key, Label, ListBox, ListItem, ListView,
    Memo, Menu, MenuItem, MessageButtons, MessageIcon, ModalResult, MouseButton, MouseKind, NodeId,
    Panel, Point, ProgressBar, RadioButton, Rect, ScrollBars, Span, Theme, TimerId, TreeNode,
    TreeView, Ui,
};

use glyphs::{Banner, Option as OptionGlyph};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");

/// The standard Windows Installer wizard window at 96 DPI: 503×385 outer pixels.
const OUTER: (i32, i32) = (503, 385);
/// The white banner's height on an interior page.
const BANNER_HEIGHT: i32 = 58;
/// The full-height Welcome and Finish graphic's width.
const LEFT_WIDTH: i32 = 164;
/// The navigation row's button size and spacing.
const BUTTON: (i32, i32) = (75, 23);
const BUTTON_GAP: i32 = 7;
const BUTTON_RIGHT: i32 = 9;
const BUTTON_BOTTOM: i32 = 8;
/// The etched line sits this far above the client's bottom edge; the buttons below it.
const SEPARATOR: i32 = 40;

const INK: Color = Color::rgb(0x000000);
const WHITE: Color = Color::rgb(0xffffff);

const LICENSE: &str = "\
BEVEL SETUP LICENSE TERMS

1. Grant of license

Bevel Setup and the bevel library are supplied under the MIT license. You may use, copy,
modify and distribute them, including for commercial programs, provided that the copyright
notice and this permission notice are included in all copies or substantial portions.

2. The software is provided as is

The software is provided \"as is\", without warranty of any kind, express or implied,
including but not limited to the warranties of merchantability, fitness for a particular
purpose and non-infringement. In no event shall the authors be liable for any claim, damages
or other liability arising from the software or its use.

3. What this demo installs

This wizard is a demonstration built with bevel. It writes no files, changes no registry
values and starts no services. The feature sizes, drive volumes and destination folders are
sample data chosen to exercise the dialog.

4. Fonts and theme art

The theme faces shipped with the examples are covered by their own licenses (Apache-2.0 and
the SIL Open Font License); see assets/fonts/README.md. The XP and Vista theme art is drawn
from original recipes in the bevel crate. No Microsoft, Borland or InstallShield bitmap, icon
or logo is included.

If you agree to these terms, choose \"I accept\" and click Next.";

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

/// The client area of the 503×385 fixed dialog in each theme's frame. The Classic frame has a
/// 3 px border, an 18 px caption and its one-pixel client separator; XP's fixed caption is
/// 29 px; Vista's frame is 8 px with a 28 px caption.
fn client_size(theme: ThemeChoice) -> (i32, i32) {
    match theme {
        ThemeChoice::Classic => (OUTER.0 - 6, OUTER.1 - 3 - 18 - 1 - 3),
        ThemeChoice::Xp => (OUTER.0 - 6, OUTER.1 - 3 - 29 - 3),
        ThemeChoice::Vista => (OUTER.0 - 16, OUTER.1 - 8 - 28 - 8),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Welcome,
    License,
    Customer,
    SetupType,
    Custom,
    Ready,
    Installing,
    Finish,
}

impl Page {
    fn index(self) -> usize {
        match self {
            Page::Welcome => 0,
            Page::License => 1,
            Page::Customer => 2,
            Page::SetupType => 3,
            Page::Custom => 4,
            Page::Ready => 5,
            Page::Installing => 6,
            Page::Finish => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupType {
    Typical,
    Complete,
    Custom,
}

impl SetupType {
    fn name(self) -> &'static str {
        match self {
            SetupType::Typical => "Typical",
            SetupType::Complete => "Complete",
            SetupType::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    AllUsers,
    OnlyMe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureState {
    Local,
    All,
    Unavailable,
}

/// One feature in the Custom Setup tree.
struct Feature {
    key: &'static str,
    name: &'static str,
    size: i32,
    description: &'static str,
    state: FeatureState,
    /// 0 for a root feature, 1 for a subfeature.
    depth: i32,
    parent: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Next,
    Back,
    Cancel,
    Accept(bool),
    Scope(Scope),
    SetupType(SetupType),
    FeaturePicked(Option<NodeId>),
    FeatureMenu(usize),
    FeatureState(usize, FeatureState),
    InstallTyped(String),
    ChangeFolder,
    DestinationPicked(Option<usize>),
    DestinationDone(ModalResult),
    Space,
    SpaceDone(ModalResult),
    Help,
    Launch(bool),
    Tick,
    CancelAnswer(ModalResult),
    NextTheme,
    Theme(ThemeChoice),
    Ignore,
    Exit,
}

/// The example-owned folder picker. bevel has no folder-browser common dialog, so this is the
/// small "Change Current Destination Folder" dialog the old wizards showed.
struct DestinationDialog {
    #[allow(dead_code)] // read by the harness tests
    form: FormId,
    #[allow(dead_code)] // read by the harness tests
    list: Handle<ListBox<Msg>>,
    edit: Handle<Edit<Msg>>,
    folders: Vec<&'static str>,
}

/// The 48×48 banner and 32×32 option art, built once (clones share their pixels).
struct Art {
    banner: [Image; 6],
    option: [Image; 3],
    drive: [Image; 3],
}

impl Art {
    fn new() -> Self {
        Self {
            banner: [
                glyphs::banner(Banner::License),
                glyphs::banner(Banner::Customer),
                glyphs::banner(Banner::SetupType),
                glyphs::banner(Banner::Custom),
                glyphs::banner(Banner::Ready),
                glyphs::banner(Banner::Installing),
            ],
            option: [
                glyphs::setup_type(OptionGlyph::Typical),
                glyphs::setup_type(OptionGlyph::Complete),
                glyphs::setup_type(OptionGlyph::Custom),
            ],
            drive: [
                glyphs::drive(true),
                glyphs::drive(false),
                glyphs::drive_stack(),
            ],
        }
    }
}

pub struct Setup {
    main: FormId,
    panels: [Handle<Panel>; 8],
    page: Page,
    back: Handle<Button<Msg>>,
    next: Handle<Button<Msg>>,
    cancel: Handle<Button<Msg>>,

    welcome_text: Handle<Canvas<Msg>>,
    finish_text: Handle<Canvas<Msg>>,
    banners: [Handle<Canvas<Msg>>; 6],

    #[allow(dead_code)] // read by the harness tests
    license_memo: Handle<Memo<Msg>>,
    accept: Handle<RadioButton<Msg>>,
    #[allow(dead_code)] // clicked by the harness tests
    decline: Handle<RadioButton<Msg>>,
    accepted: bool,

    name_edit: Handle<Edit<Msg>>,
    #[allow(dead_code)] // read by the harness tests
    org_edit: Handle<Edit<Msg>>,
    scope_all: Handle<RadioButton<Msg>>,
    scope_me: Handle<RadioButton<Msg>>,
    scope: Scope,

    typical: Handle<RadioButton<Msg>>,
    complete: Handle<RadioButton<Msg>>,
    custom_type: Handle<RadioButton<Msg>>,
    setup_type: SetupType,

    tree: Handle<TreeView<Msg>>,
    feature_buttons: Vec<Handle<Canvas<Msg>>>,
    feature_desc: Handle<Label>,
    required_label: Handle<Label>,
    total_label: Handle<Label>,
    install_edit: Handle<Edit<Msg>>,
    install_to: String,
    features: Vec<Feature>,
    selected_feature: usize,

    ready_type: Handle<Label>,
    ready_dest: Handle<Label>,
    ready_space: Handle<Label>,

    bar: Handle<ProgressBar>,
    install_status: Handle<Label>,
    install_file: Handle<Label>,
    progress: i32,
    file_index: usize,
    timer: Option<TimerId>,

    launch: Handle<CheckBox<Msg>>,

    destination: Option<DestinationDialog>,
    space_form: Option<FormId>,
    space_list: Option<Handle<ListView<Msg>>>,
    confirm_form: Option<FormId>,

    theme: ThemeChoice,
    design: (i32, i32),
    art: Art,
}

fn initial_features() -> Vec<Feature> {
    vec![
        Feature {
            key: "core",
            name: "Core Files",
            size: 12,
            description: "The Bevel Setup program, its runtime library and the command-line tools.",
            state: FeatureState::Local,
            depth: 0,
            parent: None,
        },
        Feature {
            key: "help",
            name: "Help Files",
            size: 3,
            description: "The user guide, API reference and the help viewer's compiled topics.",
            state: FeatureState::Local,
            depth: 0,
            parent: None,
        },
        Feature {
            key: "themes",
            name: "Themes and Fonts",
            size: 3,
            description: "The Classic, XP and Vista theme data and the pre-drawn font strikes.",
            state: FeatureState::Local,
            depth: 0,
            parent: None,
        },
        Feature {
            key: "examples",
            name: "Examples",
            size: 0,
            description: "Sample projects that show bevel's widgets, painting and docking.",
            state: FeatureState::Local,
            depth: 0,
            parent: None,
        },
        Feature {
            key: "hello",
            name: "Hello Window",
            size: 1,
            description: "The smallest sample: one form and a counter.",
            state: FeatureState::Local,
            depth: 1,
            parent: Some(3),
        },
        Feature {
            key: "mapper",
            name: "Mapper",
            size: 1,
            description: "A custom-painted map viewport with background tasks and animation.",
            state: FeatureState::Unavailable,
            depth: 1,
            parent: Some(3),
        },
    ]
}

impl Application for Setup {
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

        let theme = initial_theme();
        ui.set_theme(theme.build());
        // The feature drop-down carries 16×16 item icons; the flat 2002 command-bar menu
        // style is the one that draws them in bevel.
        ui.set_command_bar_style(CommandBarStyle::Flat);
        ui.set_menu_images(glyphs::menu_images());
        let (w, h) = client_size(theme);
        let art = Art::new();
        let features = initial_features();

        let mut form = ui
            .form()
            .caption("Bevel Setup")
            .icon(glyphs::app_icon())
            .size(OUTER.0, OUTER.1)
            .border(BorderStyle::Dialog)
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

        let panels = std::array::from_fn(|_| {
            form.add(Panel::new().align(Align::Client).bevel_outer(Bevel::None))
        });

        // --- Welcome and Finish: the full-height left graphic and white text side. ---
        let welcome_left = form.add_to(
            panels[0],
            Canvas::new()
                .bounds(0, 0, LEFT_WIDTH, h)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::BOTTOM),
        );
        let welcome_text = form.add_to(
            panels[0],
            Canvas::new()
                .bounds(LEFT_WIDTH, 0, w - LEFT_WIDTH, h - SEPARATOR)
                .anchors(Anchors::ALL),
        );
        let welcome_sep = form.add_to(
            panels[0],
            Canvas::new()
                .bounds(LEFT_WIDTH, h - SEPARATOR, w - LEFT_WIDTH, 2)
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM),
        );

        let finish_left = form.add_to(
            panels[7],
            Canvas::new()
                .bounds(0, 0, LEFT_WIDTH, h)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::BOTTOM),
        );
        let finish_text = form.add_to(
            panels[7],
            Canvas::new()
                .bounds(LEFT_WIDTH, 0, w - LEFT_WIDTH, h - SEPARATOR)
                .anchors(Anchors::ALL),
        );
        let finish_sep = form.add_to(
            panels[7],
            Canvas::new()
                .bounds(LEFT_WIDTH, h - SEPARATOR, w - LEFT_WIDTH, 2)
                .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM),
        );
        let launch = form.add_to(
            panels[7],
            CheckBox::new("&Launch the program")
                .checked(true)
                .bounds(LEFT_WIDTH + 24, h - 96, 220, 17)
                .anchors(Anchors::LEFT | Anchors::BOTTOM)
                .on_change(Msg::Launch),
        );

        // --- Interior pages: the white banner with its glyph. ---
        let banner = |form: &mut bevel::FormBuilder<'_, Msg>, panel: Handle<Panel>| {
            form.add_to(
                panel,
                Canvas::new()
                    .bounds(0, 0, w, BANNER_HEIGHT)
                    .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
            )
        };
        let banners = [
            banner(&mut form, panels[1]),
            banner(&mut form, panels[2]),
            banner(&mut form, panels[3]),
            banner(&mut form, panels[4]),
            banner(&mut form, panels[5]),
            banner(&mut form, panels[6]),
        ];
        let mut separators = Vec::new();
        for panel in &panels[1..] {
            separators.push(
                form.add_to(
                    *panel,
                    Canvas::new()
                        .bounds(0, h - SEPARATOR, w, 2)
                        .anchors(Anchors::LEFT | Anchors::RIGHT | Anchors::BOTTOM),
                ),
            );
        }

        // --- License Agreement. ---
        let license_memo = form.add_to(
            panels[1],
            Memo::new(LICENSE)
                .read_only(true)
                .word_wrap(true)
                .with_scroll_bars(ScrollBars::Vertical)
                .highlighter(license_highlighter)
                .bounds(16, 70, w - 32, 190)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let accept = form.add_to(
            panels[1],
            RadioButton::new("I &accept the terms in the license agreement")
                .bounds(16, h - 82, 420, 17)
                .anchors(Anchors::LEFT | Anchors::BOTTOM)
                .on_select(Msg::Accept(true)),
        );
        let decline = form.add_to(
            panels[1],
            RadioButton::new("I &do not accept the terms in the license agreement")
                .bounds(16, h - 64, 420, 17)
                .anchors(Anchors::LEFT | Anchors::BOTTOM)
                .on_select(Msg::Accept(false)),
        );

        // --- Customer Information. ---
        form.add_to(panels[2], Label::new("&User Name:").bounds(16, 78, 105, 14));
        let name_edit = form.add_to(
            panels[2],
            Edit::new("Alice Example")
                .bounds(130, 76, w - 146, 21)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        form.add_to(
            panels[2],
            Label::new("&Organization:").bounds(16, 110, 105, 14),
        );
        let org_edit = form.add_to(
            panels[2],
            Edit::new("Bevel Workshop")
                .bounds(130, 108, w - 146, 21)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        form.add_to(
            panels[2],
            Label::new(
                "Please enter your name and the name of the company you work for. \
                 The settings apply to everyone who uses this computer.",
            )
            .show_accel_char(false)
            .word_wrap(true)
            .auto_size(false)
            .bounds(16, 150, w - 32, 44)
            .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let scope_all = form.add_to(
            panels[2],
            RadioButton::new("&Anyone who uses this computer (all users)")
                .checked(true)
                .bounds(16, h - 82, 420, 17)
                .anchors(Anchors::LEFT | Anchors::BOTTOM)
                .on_select(Msg::Scope(Scope::AllUsers)),
        );
        let scope_me = form.add_to(
            panels[2],
            RadioButton::new("Only for &me")
                .bounds(16, h - 64, 420, 17)
                .anchors(Anchors::LEFT | Anchors::BOTTOM)
                .on_select(Msg::Scope(Scope::OnlyMe)),
        );

        // --- Setup Type. ---
        let typical = form.add_to(
            panels[3],
            RadioButton::new("&Typical")
                .checked(true)
                .bounds(60, 76, 200, 17)
                .on_select(Msg::SetupType(SetupType::Typical)),
        );
        form.add_to(
            panels[3],
            bevel::ImageView::new(art.option[0].clone()).bounds(16, 72, 32, 32),
        );
        form.add_to(
            panels[3],
            Label::new("Installs the most common program features. Recommended for most users.")
                .show_accel_char(false)
                .word_wrap(true)
                .auto_size(false)
                .bounds(60, 96, w - 76, 30)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let complete = form.add_to(
            panels[3],
            RadioButton::new("C&omplete")
                .bounds(60, 148, 200, 17)
                .on_select(Msg::SetupType(SetupType::Complete)),
        );
        form.add_to(
            panels[3],
            bevel::ImageView::new(art.option[1].clone()).bounds(16, 144, 32, 32),
        );
        form.add_to(
            panels[3],
            Label::new("Installs all program features. This requires the most disk space.")
                .show_accel_char(false)
                .word_wrap(true)
                .auto_size(false)
                .bounds(60, 168, w - 76, 30)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let custom_type = form.add_to(
            panels[3],
            RadioButton::new("C&ustom")
                .bounds(60, 220, 200, 17)
                .on_select(Msg::SetupType(SetupType::Custom)),
        );
        form.add_to(
            panels[3],
            bevel::ImageView::new(art.option[2].clone()).bounds(16, 216, 32, 32),
        );
        form.add_to(
            panels[3],
            Label::new(
                "Lets you choose the program features to install and where to install them.",
            )
            .show_accel_char(false)
            .word_wrap(true)
            .auto_size(false)
            .bounds(60, 240, w - 76, 30)
            .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );

        // --- Custom Setup. ---
        let tree = form.add_to(
            panels[4],
            TreeView::new()
                .show_lines(false)
                .show_buttons(false)
                .with_images(glyphs::tree_images())
                .bounds(16, 70, w - 32, 112)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT)
                .on_change(Msg::FeaturePicked),
        );
        let mut feature_buttons = Vec::new();
        for index in 0..features.len() {
            feature_buttons.push(
                form.add_to(
                    panels[4],
                    Canvas::new()
                        .bounds(16, 70 + index as i32 * 16, 16, 16)
                        .on_mouse(move |event| {
                            (event.kind == MouseKind::Up(MouseButton::Left))
                                .then_some(Msg::FeatureMenu(index))
                        }),
                ),
            );
        }
        let description = form.add_to(
            panels[4],
            bevel::GroupBox::new("Feature Description")
                .bounds(16, 188, w - 32, 44)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let feature_desc = form.add_to(
            description,
            Label::new("")
                .show_accel_char(false)
                .word_wrap(true)
                .auto_size(false)
                .bounds(8, 15, w - 32 - 16, 26),
        );
        form.add_to(
            panels[4],
            Label::new("Install &to:").bounds(16, 240, 60, 14),
        );
        let install_edit = form.add_to(
            panels[4],
            Edit::new("")
                .bounds(78, 238, w - 78 - 16 - BUTTON.0 - BUTTON_GAP, 21)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT)
                .on_change(Msg::InstallTyped),
        );
        form.add_to(
            panels[4],
            Button::new("C&hange...")
                .bounds(w - 16 - BUTTON.0, 237, BUTTON.0, BUTTON.1)
                .anchors(Anchors::RIGHT | Anchors::TOP)
                .on_click(Msg::ChangeFolder),
        );
        let required_label = form.add_to(
            panels[4],
            Label::new("This feature requires 12MB on your hard drive.")
                .show_accel_char(false)
                .bounds(16, 266, w - 32, 14)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let total_label = form.add_to(
            panels[4],
            Label::new("")
                .show_accel_char(false)
                .bounds(16, 280, 290, 14),
        );
        form.add_to(
            panels[4],
            Button::new("&Help")
                .bounds(
                    w - 16 - BUTTON.0 - BUTTON_GAP - BUTTON.0,
                    h - SEPARATOR - 31,
                    BUTTON.0,
                    BUTTON.1,
                )
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .on_click(Msg::Help),
        );
        form.add_to(
            panels[4],
            Button::new("&Space")
                .bounds(w - 16 - BUTTON.0, h - SEPARATOR - 31, BUTTON.0, BUTTON.1)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .on_click(Msg::Space),
        );

        // --- Ready to Install. ---
        form.add_to(
            panels[5],
            Label::new("The wizard is ready to begin the installation.")
                .show_accel_char(false)
                .word_wrap(true)
                .auto_size(false)
                .bounds(16, 76, w - 32, 18)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let ready_type = form.add_to(
            panels[5],
            Label::new("")
                .show_accel_char(false)
                .bounds(16, 112, w - 32, 14)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let ready_dest = form.add_to(
            panels[5],
            Label::new("")
                .show_accel_char(false)
                .bounds(16, 132, w - 32, 14)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let ready_space = form.add_to(
            panels[5],
            Label::new("")
                .show_accel_char(false)
                .bounds(16, 152, w - 32, 14)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        form.add_to(
            panels[5],
            Label::new(
                "If you want to review or change any of your installation settings, click Back. \
                 Click Cancel to exit the wizard.",
            )
            .show_accel_char(false)
            .word_wrap(true)
            .auto_size(false)
            .bounds(16, 190, w - 32, 44)
            .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );

        // --- Installing. ---
        form.add_to(
            panels[6],
            Label::new("Please wait while Bevel Setup installs Bevel Setup on your computer.")
                .show_accel_char(false)
                .word_wrap(true)
                .auto_size(false)
                .bounds(16, 76, w - 32, 30)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let bar = form.add_to(
            panels[6],
            ProgressBar::horizontal()
                .bounds(16, 116, w - 32, 16)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        form.add_to(panels[6], Label::new("Status:").bounds(16, 148, 44, 14));
        let install_status = form.add_to(
            panels[6],
            Label::new("Copying new files")
                .show_accel_char(false)
                .bounds(64, 148, w - 80, 14)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );
        let install_file = form.add_to(
            panels[6],
            Label::new("")
                .show_accel_char(false)
                .word_wrap(true)
                .auto_size(false)
                .bounds(16, 168, w - 32, 32)
                .anchors(Anchors::LEFT | Anchors::TOP | Anchors::RIGHT),
        );

        // --- The navigation row, shared by every page. ---
        let row = BUTTON.0 * 3 + BUTTON_GAP * 2;
        let y = h - BUTTON_BOTTOM - BUTTON.1;
        let cancel = form.add(
            Button::new("&Cancel")
                .cancel(true)
                .bounds(w - BUTTON_RIGHT - BUTTON.0, y, BUTTON.0, BUTTON.1)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .on_click(Msg::Cancel),
        );
        let next = form.add(
            Button::new("&Next >")
                .default(true)
                .bounds(
                    w - BUTTON_RIGHT - row + BUTTON.0 + BUTTON_GAP,
                    y,
                    BUTTON.0,
                    BUTTON.1,
                )
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .on_click(Msg::Next),
        );
        let back = form.add(
            Button::new("< &Back")
                .bounds(w - BUTTON_RIGHT - row, y, BUTTON.0, BUTTON.1)
                .anchors(Anchors::RIGHT | Anchors::BOTTOM)
                .on_click(Msg::Back),
        );

        let mut app = Setup {
            main,
            panels,
            page: Page::Welcome,
            back,
            next,
            cancel,
            welcome_text,
            finish_text,
            banners,
            license_memo,
            accept,
            decline,
            accepted: false,
            name_edit,
            org_edit,
            scope_all,
            scope_me,
            scope: Scope::AllUsers,
            typical,
            complete,
            custom_type,
            setup_type: SetupType::Typical,
            tree,
            feature_buttons,
            feature_desc,
            required_label,
            total_label,
            install_edit,
            install_to: r"C:\Program Files\Bevel Setup".to_owned(),
            features,
            selected_feature: 0,
            ready_type,
            ready_dest,
            ready_space,
            bar,
            install_status,
            install_file,
            progress: 0,
            file_index: 0,
            timer: None,
            launch,
            destination: None,
            space_form: None,
            space_list: None,
            confirm_form: None,
            theme,
            design: (w, h),
            art,
        };

        app.draw_left(ui, welcome_left);
        app.draw_left(ui, finish_left);
        app.draw_welcome_text(ui, welcome_text);
        app.draw_finish_text(ui, finish_text);
        app.draw_separator(ui, welcome_sep);
        app.draw_separator(ui, finish_sep);
        for separator in separators {
            app.draw_separator(ui, separator);
        }
        app.rebuild_tree(ui);
        app.reposition_feature_buttons(ui);
        ui[app.install_edit].set_text(app.install_to.clone());
        app.redraw_visuals(ui);
        app.refresh_custom(ui);
        app.show_page(ui, Page::Welcome);
        app
    }

    fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
        log::info!("{message:?}");
        match message {
            Msg::Next => self.next(ui),
            Msg::Back => self.back(ui),
            Msg::Cancel => self.cancel(ui),
            Msg::Accept(accepted) => {
                self.accepted = accepted;
                self.refresh_buttons(ui);
            }
            Msg::Scope(scope) => {
                self.scope = scope;
                ui[self.scope_all].set_checked(scope == Scope::AllUsers);
                ui[self.scope_me].set_checked(scope == Scope::OnlyMe);
            }
            Msg::SetupType(kind) => {
                self.setup_type = kind;
                ui[self.typical].set_checked(kind == SetupType::Typical);
                ui[self.complete].set_checked(kind == SetupType::Complete);
                ui[self.custom_type].set_checked(kind == SetupType::Custom);
                self.refresh_ready(ui);
            }
            Msg::FeaturePicked(node) => {
                if let Some(key) = node
                    .and_then(|node| ui[self.tree].key(node))
                    .map(str::to_owned)
                    && let Some(index) = self.features.iter().position(|f| f.key == key)
                {
                    self.selected_feature = index;
                    self.refresh_custom(ui);
                }
            }
            Msg::FeatureMenu(index) => self.open_feature_menu(ui, index),
            Msg::FeatureState(index, state) => {
                let targets = if state == FeatureState::Local {
                    vec![index]
                } else {
                    self.subtree(index)
                };
                for target in targets {
                    if let Some(feature) = self.features.get_mut(target) {
                        feature.state = state;
                    }
                }
                self.rebuild_tree(ui);
                self.refresh_custom(ui);
                self.refresh_ready(ui);
            }
            Msg::InstallTyped(path) => {
                self.install_to = path;
                self.refresh_ready(ui);
            }
            Msg::ChangeFolder => self.show_folder_dialog(ui),
            Msg::DestinationPicked(row) => self.destination_picked(ui, row),
            Msg::DestinationDone(result) => self.destination_done(ui, result),
            Msg::Space => self.show_space_dialog(ui),
            Msg::SpaceDone(_) => {
                self.space_form = None;
                self.space_list = None;
            }
            Msg::Help => {
                ui.message_dialog(
                    self.main,
                    "Use the feature menu beside each feature to choose whether it is installed. \
                     Select a feature to read its description. The Space button shows the disk \
                     space requirements.",
                    "Bevel Setup Help",
                    MessageIcon::Information,
                    MessageButtons::Ok,
                    |_| Msg::Ignore,
                );
            }
            Msg::Launch(_) => {}
            Msg::Tick => self.tick(ui),
            Msg::CancelAnswer(result) => self.cancel_answer(ui, result),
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

impl Setup {
    fn next(&mut self, ui: &mut Ui<Msg>) {
        match self.page {
            Page::Welcome => self.show_page(ui, Page::License),
            Page::License => {
                if self.accepted {
                    self.show_page(ui, Page::Customer);
                }
            }
            Page::Customer => self.show_page(ui, Page::SetupType),
            Page::SetupType => {
                if self.setup_type == SetupType::Custom {
                    self.show_page(ui, Page::Custom);
                } else {
                    self.show_page(ui, Page::Ready);
                }
            }
            Page::Custom => self.show_page(ui, Page::Ready),
            Page::Ready => self.start_install(ui),
            Page::Installing => {}
            Page::Finish => self.finish(ui),
        }
    }

    fn back(&mut self, ui: &mut Ui<Msg>) {
        match self.page {
            Page::License => self.show_page(ui, Page::Welcome),
            Page::Customer => self.show_page(ui, Page::License),
            Page::SetupType => self.show_page(ui, Page::Customer),
            Page::Custom => self.show_page(ui, Page::SetupType),
            Page::Ready => {
                if self.setup_type == SetupType::Custom {
                    self.show_page(ui, Page::Custom);
                } else {
                    self.show_page(ui, Page::SetupType);
                }
            }
            Page::Welcome | Page::Installing | Page::Finish => {}
        }
    }

    fn cancel(&mut self, ui: &mut Ui<Msg>) {
        if self.page == Page::Installing {
            if self.confirm_form.is_none() {
                self.confirm_form = Some(ui.message_dialog(
                    self.main,
                    "Are you sure you want to cancel Bevel Setup installation?",
                    "Bevel Setup",
                    MessageIcon::Question,
                    MessageButtons::YesNo,
                    Msg::CancelAnswer,
                ));
            }
        } else {
            ui.close(self.main);
        }
    }

    fn finish(&mut self, ui: &mut Ui<Msg>) {
        if ui[self.launch].is_checked() {
            log::info!("Bevel Editor would start now");
        }
        ui.close(self.main);
    }

    fn cancel_answer(&mut self, ui: &mut Ui<Msg>, result: ModalResult) {
        self.confirm_form = None;
        if result == ModalResult::Yes {
            if let Some(timer) = self.timer.take() {
                ui.kill_timer(timer);
            }
            ui.close(self.main);
        }
    }

    fn start_install(&mut self, ui: &mut Ui<Msg>) {
        if self.timer.is_some() {
            return;
        }
        self.progress = 0;
        self.file_index = 0;
        ui[self.bar].set_position(0);
        ui[self.install_file].set_caption("Preparing the installation...");
        self.show_page(ui, Page::Installing);
        self.timer = Some(ui.set_timer(Duration::from_millis(80), Msg::Tick));
    }

    fn tick(&mut self, ui: &mut Ui<Msg>) {
        if self.page != Page::Installing {
            if let Some(timer) = self.timer.take() {
                ui.kill_timer(timer);
            }
            return;
        }
        self.progress = (self.progress + 4).min(100);
        ui[self.bar].set_position(self.progress);
        self.file_index = self.file_index.wrapping_add(1);
        let file = INSTALL_FILES[self.file_index % INSTALL_FILES.len()];
        ui[self.install_file].set_caption(format!("Copying new files:  {file}"));
        if self.progress >= 100 {
            if let Some(timer) = self.timer.take() {
                ui.kill_timer(timer);
            }
            ui[self.install_status].set_caption("Completing the installation");
            self.show_page(ui, Page::Finish);
        }
    }

    fn show_page(&mut self, ui: &mut Ui<Msg>, page: Page) {
        self.page = page;
        for (index, panel) in self.panels.iter().enumerate() {
            ui[*panel].set_visible(index == page.index());
        }
        self.refresh_buttons(ui);
        match page {
            Page::Welcome => ui.focus(self.next),
            Page::License => ui.focus(self.accept),
            Page::Customer => ui.focus(self.name_edit),
            Page::SetupType => ui.focus(self.typical),
            Page::Custom => {
                self.refresh_custom(ui);
                ui.focus(self.tree);
            }
            Page::Ready => {
                self.refresh_ready(ui);
                ui.focus(self.next);
            }
            Page::Installing => ui.focus(self.cancel),
            Page::Finish => ui.focus(self.next),
        }
    }

    fn refresh_buttons(&mut self, ui: &mut Ui<Msg>) {
        let caption = match self.page {
            Page::Ready => "&Install",
            Page::Finish => "&Finish",
            _ => "&Next >",
        };
        ui[self.next].set_caption(caption);
        let next_enabled = match self.page {
            Page::License => self.accepted,
            Page::Installing => false,
            _ => true,
        };
        ui[self.next].set_enabled(next_enabled);
        ui[self.next].set_default(true);
        ui[self.back].set_enabled(!matches!(self.page, Page::Welcome | Page::Installing));
        ui[self.cancel].set_enabled(true);
    }

    fn rebuild_tree(&mut self, ui: &mut Ui<Msg>) {
        ui[self.tree].clear();
        let mut nodes: Vec<Option<NodeId>> = vec![None; self.features.len()];
        for index in 0..self.features.len() {
            let feature = &self.features[index];
            let image = if feature.state == FeatureState::Unavailable {
                1
            } else if self.has_children(index) {
                2
            } else {
                0
            };
            let node = TreeNode::new(feature.name).key(feature.key).image(image);
            nodes[index] = match feature.parent {
                Some(parent) => {
                    nodes[parent].and_then(|parent| ui[self.tree].add_child(parent, node))
                }
                None => Some(ui[self.tree].add_root(node)),
            };
        }
        for (index, node) in nodes.iter().enumerate() {
            if self.has_children(index)
                && let Some(node) = node
            {
                ui[self.tree].expand(*node);
            }
        }
        if self.selected_feature >= nodes.len() {
            self.selected_feature = 0;
        }
        if let Some(node) = nodes.get(self.selected_feature).copied().flatten() {
            ui[self.tree].set_selected(Some(node));
        }
    }

    fn has_children(&self, index: usize) -> bool {
        self.features
            .iter()
            .any(|feature| feature.parent == Some(index))
    }

    fn subtree(&self, index: usize) -> Vec<usize> {
        let mut out = vec![index];
        let mut at = 0;
        while at < out.len() {
            let parent = out[at];
            for (child, feature) in self.features.iter().enumerate() {
                if feature.parent == Some(parent) && !out.contains(&child) {
                    out.push(child);
                }
            }
            at += 1;
        }
        out
    }

    fn subtree_size(&self, index: usize) -> i32 {
        self.subtree(index)
            .into_iter()
            .filter_map(|i| self.features.get(i))
            .filter(|f| f.state != FeatureState::Unavailable)
            .map(|f| f.size)
            .sum()
    }

    fn required_mb(&self) -> i32 {
        self.features
            .iter()
            .filter(|f| f.state != FeatureState::Unavailable)
            .map(|f| f.size)
            .sum()
    }

    fn refresh_custom(&mut self, ui: &mut Ui<Msg>) {
        let Some(feature) = self.features.get(self.selected_feature) else {
            return;
        };
        let container = self.has_children(self.selected_feature);
        let instal = feature.state != FeatureState::Unavailable;
        let description = if container {
            format!("{} (see the subfeatures below)", feature.description)
        } else {
            format!(
                "{} ({} MB, {})",
                feature.description,
                feature.size,
                if instal {
                    "will be installed"
                } else {
                    "not installed"
                }
            )
        };
        ui[self.feature_desc].set_caption(description);
        let line = if container {
            if instal {
                format!(
                    "This feature and its subfeatures require {}MB on your hard drive.",
                    self.subtree_size(self.selected_feature)
                )
            } else {
                "This feature will not be installed.".to_owned()
            }
        } else if instal {
            format!(
                "This feature requires {}MB on your hard drive.",
                feature.size
            )
        } else {
            "This feature will not be installed.".to_owned()
        };
        ui[self.required_label].set_caption(line);
        ui[self.total_label].set_caption(format!(
            "Total space required on drive C: {} MB",
            self.required_mb()
        ));
        self.redraw_feature_buttons(ui);
    }

    fn refresh_ready(&mut self, ui: &mut Ui<Msg>) {
        ui[self.ready_type].set_caption(format!("Setup type:  {}", self.setup_type.name()));
        ui[self.ready_dest].set_caption(format!("Destination folder:  {}", self.install_to));
        ui[self.ready_space].set_caption(format!("Space required:  {} MB", self.required_mb()));
    }

    fn open_feature_menu(&mut self, ui: &mut Ui<Msg>, index: usize) {
        if self.features.get(index).is_none() {
            return;
        }
        let menu = Menu::new()
            .item(
                MenuItem::new("This feature will be installed on &local hard drive")
                    .image(0)
                    .on_click(Msg::FeatureState(index, FeatureState::Local)),
            )
            .item(
                MenuItem::new(
                    "This feature, and all &subfeatures, will be installed on local hard drive",
                )
                .image(1)
                .on_click(Msg::FeatureState(index, FeatureState::All)),
            )
            .item(
                MenuItem::new("This feature will &not be available")
                    .image(2)
                    .on_click(Msg::FeatureState(index, FeatureState::Unavailable)),
            );
        let origin = ui
            .form_client_origin(self.main)
            .unwrap_or_else(|| Point::new(0, 0));
        let point = ui
            .widget_rect(self.feature_buttons[index])
            .map(|rect| Point::new(rect.x - origin.x, rect.bottom() + 2 - origin.y))
            .unwrap_or_else(|| Point::new(0, 0));
        ui.popup_menu(self.main, menu, point);
    }

    fn show_folder_dialog(&mut self, ui: &mut Ui<Msg>) {
        if self.destination.is_some() {
            return;
        }
        let folders = vec![
            r"C:\Program Files\Bevel Setup",
            r"C:\Apps\Bevel Setup",
            r"D:\Tools\Bevel Setup",
        ];
        let mut form = ui
            .form()
            .caption("Change Current Destination Folder")
            .size(380, 360)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::DestinationDone);
        let form_id = form.id();
        form.add(
            Label::new("Select the folder to install Bevel Setup into:")
                .show_accel_char(false)
                .bounds(12, 14, 350, 14),
        );
        let list = form.add(
            ListBox::new()
                .items(folders.iter().copied())
                .bounds(12, 40, 350, 150)
                .on_change(Msg::DestinationPicked),
        );
        form.add(Label::new("Folder &name:").bounds(12, 202, 100, 14));
        let edit = form.add(Edit::new(self.install_to.clone()).bounds(12, 218, 350, 21));
        form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .bounds(205, 280, BUTTON.0, BUTTON.1),
        );
        form.add(
            Button::new("&Cancel")
                .modal_result(ModalResult::Cancel)
                .cancel(true)
                .bounds(287, 280, BUTTON.0, BUTTON.1),
        );
        self.destination = Some(DestinationDialog {
            form: form_id,
            list,
            edit,
            folders,
        });
    }

    fn destination_picked(&mut self, ui: &mut Ui<Msg>, row: Option<usize>) {
        let Some(dialog) = &self.destination else {
            return;
        };
        if let Some(folder) = row.and_then(|row| dialog.folders.get(row)).copied() {
            ui[dialog.edit].set_text(folder);
        }
    }

    fn destination_done(&mut self, ui: &mut Ui<Msg>, result: ModalResult) {
        if result == ModalResult::Ok
            && let Some(dialog) = &self.destination
            && let Some(edit) = ui.get(dialog.edit)
        {
            let path = edit.text().to_owned();
            if !path.trim().is_empty() {
                self.install_to = path;
                ui[self.install_edit].set_text(self.install_to.clone());
                self.refresh_ready(ui);
            }
        }
        self.destination = None;
    }

    fn show_space_dialog(&mut self, ui: &mut Ui<Msg>) {
        if self.space_form.is_some() {
            return;
        }
        let required = self.required_mb();
        let required_text = format!("{required} MB");
        let need = required_text.as_str();
        let mut form = ui
            .form()
            .caption("Disk Space Requirements")
            .size(480, 320)
            .border(BorderStyle::Dialog)
            .modal(self.main)
            .centered()
            .on_result(Msg::SpaceDone);
        let form_id = form.id();
        form.add(
            Label::new("The list below shows the space required on each drive.")
                .show_accel_char(false)
                .bounds(12, 10, 440, 14),
        );
        let rows = [
            ("C:", "20.0 GB", "12.4 GB", need, "12.3 GB"),
            ("D:", "40.0 GB", "35.1 GB", "0 MB", "35.1 GB"),
            ("E:", "80.0 GB", "61.7 GB", "0 MB", "61.7 GB"),
        ];
        let items: Vec<ListItem> = rows
            .iter()
            .map(|(volume, size, free, need, left)| {
                ListItem::new(*volume)
                    .image(0)
                    .subitem(*size)
                    .subitem(*free)
                    .subitem(*need)
                    .subitem(*left)
            })
            .collect();
        let columns = [
            ("Volume", 86, Alignment::Left),
            ("Disk Size", 88, Alignment::Right),
            ("Available", 88, Alignment::Right),
            ("Required", 88, Alignment::Right),
            ("Difference", 88, Alignment::Right),
        ];
        let mut list = ListView::new()
            .row_select(true)
            .with_images(glyphs::drive_images())
            .items(items);
        for (caption, width, alignment) in columns {
            list = list.column(
                Column::new(caption)
                    .with_width(width)
                    .with_alignment(alignment),
            );
        }
        let list = form.add(list.bounds(12, 32, 436, 170));
        form.add(
            Button::new("&OK")
                .modal_result(ModalResult::Ok)
                .default(true)
                .cancel(true)
                .bounds(373, 214, BUTTON.0, BUTTON.1),
        );
        self.space_list = Some(list);
        self.space_form = Some(form_id);
    }

    fn apply_theme(&mut self, ui: &mut Ui<Msg>, choice: ThemeChoice) {
        self.theme = choice;
        ui.set_theme(choice.build());
        self.design = client_size(choice);
        self.redraw_visuals(ui);
        self.reposition_feature_buttons(ui);
        self.refresh_custom(ui);
        self.refresh_ready(ui);
    }

    fn redraw_visuals(&mut self, ui: &mut Ui<Msg>) {
        let w = self.design.0;
        let texts = [
            (
                "License Agreement",
                "Please read the following license agreement carefully.",
            ),
            ("Customer Information", "Please enter your information."),
            (
                "Setup Type",
                "Choose the setup type that best suits your needs.",
            ),
            (
                "Custom Setup",
                "Select the program features you want to install.",
            ),
            (
                "Ready to Install the Program",
                "The wizard is ready to begin installation.",
            ),
            (
                "Installing Bevel Setup",
                "Please wait while Bevel Setup is installed.",
            ),
        ];
        for (index, (title, description)) in texts.into_iter().enumerate() {
            let art = self.art.banner[index].clone();
            let title = title.to_owned();
            let description = description.to_owned();
            ui[self.banners[index]].draw(move |d| {
                d.fill_rect(Rect::new(0, 0, w, BANNER_HEIGHT), WHITE);
                d.bold_text(Point::new(16, 11), &title, INK);
                d.text(Point::new(40, 32), &description, INK);
                d.image(Point::new(w - 16 - 48, 5), &art);
                d.fill_rect(Rect::new(0, 56, w, 1), Color::rgb(0x808080));
                d.fill_rect(Rect::new(0, 57, w, 1), WHITE);
            });
        }
        self.draw_welcome_text(ui, self.welcome_text);
        self.draw_finish_text(ui, self.finish_text);
        self.redraw_feature_buttons(ui);
    }

    fn draw_left(&self, ui: &mut Ui<Msg>, canvas: Handle<Canvas<Msg>>) {
        ui[canvas].draw(|d| {
            for y in 0..420 {
                let t = (y as f32 / 360.0).clamp(0.0, 1.0);
                let color = mix(Color::rgb(0x0a2a5a), Color::rgb(0x2f6fb0), t);
                d.fill_rect(Rect::new(0, y, LEFT_WIDTH, 1), color);
            }
            // An original abstract shape: a pale disc and two diagonal bands.
            for y in 60..180 {
                let dy = y as f32 - 120.0;
                let half = (58.0f32 * 58.0 - dy * dy).max(0.0).sqrt() as i32;
                if half > 0 {
                    d.fill_rect(Rect::new(112 - half, y, half * 2, 1), Color::rgb(0x4f8cc8));
                }
            }
            for i in 0..8 {
                let x = 14 + i * 6;
                d.fill_rect(Rect::new(x, 250 - i * 6, 3, 90), Color::rgb(0x6fa2d2));
            }
            d.fill_rect(Rect::new(12, 30, 44, 4), Color::rgb(0xb8d2ea));
            d.fill_rect(Rect::new(12, 38, 30, 4), Color::rgb(0x86b0d8));
            d.bold_text(Point::new(96, 246), "bevel", WHITE);
            d.text(Point::new(96, 264), "setup", Color::rgb(0xd6e6f6));
            d.text(Point::new(96, 280), "2002", Color::rgb(0xd6e6f6));
        });
    }

    fn draw_welcome_text(&self, ui: &mut Ui<Msg>, canvas: Handle<Canvas<Msg>>) {
        ui[canvas].draw(|d| {
            d.fill_rect(Rect::new(0, 0, 400, 340), WHITE);
            d.bold_text(Point::new(24, 26), "Welcome to the Bevel Setup Wizard", INK);
            for (index, line) in [
                "This wizard will guide you through the installation of",
                "Bevel Setup, an original installer demo built with bevel.",
                "",
                "It is recommended that you close all other applications",
                "before starting Setup. This will make it possible to update",
                "system files without having to reboot your computer.",
                "",
                "Click Next to continue.",
            ]
            .into_iter()
            .enumerate()
            {
                d.text(Point::new(24, 62 + index as i32 * 17), line, INK);
            }
        });
    }

    fn draw_finish_text(&self, ui: &mut Ui<Msg>, canvas: Handle<Canvas<Msg>>) {
        ui[canvas].draw(|d| {
            d.fill_rect(Rect::new(0, 0, 400, 340), WHITE);
            d.bold_text(Point::new(24, 26), "Completing the Bevel Setup Wizard", INK);
            for (index, line) in [
                "Bevel Setup has finished installing Bevel Setup on your",
                "computer. The application may be launched by selecting the",
                "installed program.",
                "",
                "Click Finish to close this wizard.",
            ]
            .into_iter()
            .enumerate()
            {
                d.text(Point::new(24, 62 + index as i32 * 17), line, INK);
            }
        });
    }

    fn draw_separator(&self, ui: &mut Ui<Msg>, canvas: Handle<Canvas<Msg>>) {
        ui[canvas].draw(|d| {
            d.fill_rect(Rect::new(0, 0, 800, 1), Color::rgb(0x808080));
            d.fill_rect(Rect::new(0, 1, 800, 1), WHITE);
        });
    }

    fn reposition_feature_buttons(&mut self, ui: &mut Ui<Msg>) {
        let metrics = ui.theme_metrics();
        let row = if metrics.tree_row_height > 0 {
            metrics.tree_row_height
        } else {
            ui.text_size("Ag", false).height + 3
        }
        .max(16);
        let border = metrics.field_border.max(0);
        let y = 70 + border + (row - 16) / 2;
        for (index, button) in self.feature_buttons.iter().enumerate() {
            let depth = self.features.get(index).map_or(0, |feature| feature.depth);
            let x = 16 + border + depth * 19;
            ui[*button].set_bounds(x, y + index as i32 * row, 16, 16);
        }
    }

    fn redraw_feature_buttons(&mut self, ui: &mut Ui<Msg>) {
        for (index, button) in self.feature_buttons.iter().enumerate() {
            let image = self
                .features
                .get(index)
                .map(|feature| {
                    if feature.state == FeatureState::Unavailable {
                        1
                    } else if self.has_children(index) {
                        2
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            let image = self.art.drive[image].clone();
            ui[*button].draw(move |d| {
                d.image(Point::default(), &image);
            });
        }
    }
}

const INSTALL_FILES: [&str; 8] = [
    r"C:\Program Files\Bevel Setup\bevel.exe",
    r"C:\Program Files\Bevel Setup\bevel.dll",
    r"C:\Program Files\Bevel Setup\themes\classic.ron",
    r"C:\Program Files\Bevel Setup\themes\xp.ron",
    r"C:\Program Files\Bevel Setup\themes\vista.ron",
    r"C:\Program Files\Bevel Setup\samples\hello\main.rs",
    r"C:\Program Files\Bevel Setup\docs\readme.txt",
    r"C:\Program Files\Bevel Setup\docs\license.txt",
];

/// The first line of every license section is bold and blue, and the title is too.
fn license_highlighter(line: &str, spans: &mut Vec<Span>) {
    let heading = line.starts_with("BEVEL SETUP")
        || line
            .split_once(". ")
            .is_some_and(|(number, _)| number.chars().all(|c| c.is_ascii_digit()));
    if heading {
        spans.push(Span::new(0, line.chars().count(), Color::rgb(0x24559b)).bold());
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color::new(f(a.r, b.r), f(a.g, b.g), f(a.b, b.b), 255)
}

fn theme_named(name: &str) -> Option<ThemeChoice> {
    match name.trim().to_ascii_lowercase().as_str() {
        "classic" | "98" | "2000" => Some(ThemeChoice::Classic),
        "xp" | "luna" => Some(ThemeChoice::Xp),
        "vista" | "aero" => Some(ThemeChoice::Vista),
        _ => None,
    }
}

/// The theme named by `BEVEL_SETUP_THEME`, `--theme=<name>` or (in the browser) `?theme=`.
fn initial_theme() -> ThemeChoice {
    if let Ok(name) = std::env::var("BEVEL_SETUP_THEME")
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
fn main() -> Result<(), bevel::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn"))
        .init();
    bevel::run::<Setup>()
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let element = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("app"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the page has a #app element");
    if let Err(error) = bevel::run_in::<Setup>(element) {
        web_sys::console::error_1(&format!("{error}").into());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod site;
