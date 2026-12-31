//! # bevel
//!
//! bevel is a cross-platform GUI library for Rust that builds desktop and WebAssembly apps
//! with the look and feel of classic 2002-era Win32 programs. Classic, XP and Vista themes
//! are included.
//!
//! - [User guide](https://sorokya.github.io/bevel/guide/)
//! - [Website and examples](https://sorokya.github.io/bevel)
//! - [Source code and issue tracker](https://github.com/sorokya/bevel)
//!
//! bevel keeps a tree of widgets in a [`Ui`]. [`Application::init`] builds the forms and
//! widgets, user actions become messages, and [`Application::update`] handles each message
//! by reaching the widgets through typed [`Handle`]s. Layout is explicit (bounds, anchors,
//! align and autosize), drawing is bevel's own, and nothing repaints or animates unless an
//! event, a change or an explicit request asks it to.
//!
//! ## Hello
//!
//! ```no_run
//! // A small counter: one form, a label showing the count, and an Increment button that
//! // changes it.
//!
//! use bevel::{Application, Button, Handle, Label, Ui};
//!
//! #[derive(Debug, Clone)]
//! enum Msg {
//!     Increment,
//! }
//!
//! struct App {
//!     count: i32,
//!     label: Handle<Label>,
//! }
//!
//! impl Application for App {
//!     type Message = Msg;
//!
//!     fn init(ui: &mut Ui<Msg>) -> Self {
//!         let mut form = ui.form().caption("Hello").size(300, 200);
//!         let label = form.add(Label::new("0").bounds(10, 10, 100, 20));
//!         form.add(
//!             Button::new("&Increment")
//!                 .bounds(10, 40, 75, 23)
//!                 .on_click(Msg::Increment),
//!         );
//!         App { count: 0, label }
//!     }
//!
//!     fn update(&mut self, msg: Msg, ui: &mut Ui<Msg>) {
//!         match msg {
//!             Msg::Increment => {
//!                 self.count += 1;
//!                 ui[self.label].set_caption(self.count.to_string());
//!             }
//!         }
//!     }
//! }
//!
//! fn main() -> Result<(), bevel::Error> {
//!     bevel::run::<App>()
//! }
//! ```
//!
//! Add `bevel = "0.1"` to a Cargo project and run it with `cargo run`.
//!
//! ## Features
//!
//! | Feature | Default | What it enables |
//! | --- | --- | --- |
//! | `theme-classic` | yes | The Classic theme's color schemes and metrics. |
//! | `bundled-fonts` | yes | Free `.bvf` font faces for the compiled-in themes, from [`bevel-fonts`](https://crates.io/crates/bevel-fonts), for apps that set no font. |
//! | `theme-xp` | no | The XP Luna theme data and [`Theme::try_xp`]. |
//! | `theme-vista` | no | The Vista Aero Basic theme data and [`Theme::try_vista`]. |
//! | `native-dialogs` | no | System Open, Save and folder dialogs on Windows, macOS and Linux. [`FileDialog`] and [`FolderDialog`] fall back to bevel's own dialogs when the feature is off, on the web, or when no system picker is available. |
//! | `accessibility` | no | AccessKit screen-reader support on desktop (about 3.95 MB native on Linux; not wired on macOS). |
//!
//! With `default-features = false` bevel embeds no font data, and an app supplies its own
//! `.bvf` faces with [`Ui::set_font`] and [`Ui::set_theme_font`].
//!
//! # Messages and handles
//!
//! Every event a widget reports is a value of the app's [`Application::Message`] type. An
//! [`Application`] has one `update` method and no callbacks: widgets are built with
//! `on_click`, `on_change` and the like, which carry messages, and `update` decides what a
//! message means. Long work never happens inside `update`.
//!
//! Widgets are addressed by [`Handle<W>`](Handle), a copyable, typed key returned by
//! [`Ui::add`] (or [`FormBuilder::add`]). `ui[handle]` borrows the widget; programmatic
//! setters on it change state without sending a message, so an `update` that sets a caption
//! can never loop back into itself.
//!
//! ```no_run
//! use bevel::{Application, Button, Handle, Label, Ui};
//!
//! #[derive(Clone)]
//! enum Msg {
//!     Increment,
//! }
//!
//! struct Counter {
//!     count: i32,
//!     label: Handle<Label>,
//! }
//!
//! impl Application for Counter {
//!     type Message = Msg;
//!
//!     fn init(ui: &mut Ui<Msg>) -> Self {
//!         let mut form = ui.form().caption("Counter").size(300, 200);
//!         let label = form.add(Label::new("0").bounds(10, 10, 100, 20));
//!         form.add(
//!             Button::new("&Increment")
//!                 .bounds(10, 40, 75, 23)
//!                 .on_click(Msg::Increment),
//!         );
//!         Counter { count: 0, label }
//!     }
//!
//!     fn update(&mut self, message: Msg, ui: &mut Ui<Msg>) {
//!         match message {
//!             Msg::Increment => {
//!                 self.count += 1;
//!                 // A setter: changes the label, sends no message.
//!                 ui[self.label].set_caption(self.count.to_string());
//!             }
//!         }
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! # Layout
//!
//! A widget is placed by its bounds (`x`, `y`, width, height) in the parent's logical
//! pixels, then kept in place by [`Anchors`]: a widget anchored left and top stays put, one
//! anchored to opposite edges stretches with its parent. [`Align`] instead docks a widget to
//! an edge and takes its space from what is left: `Top`, `Bottom`, `Left` and `Right` share
//! the parent's client area in creation order and `Client` fills the rest. `auto_size(true)`
//! sizes a widget to its content and [`Constraints`] clamps it. Layout runs only when
//! something changes; it never runs per frame.
//!
//! ```no_run
//! # use bevel::{Align, Anchors, Button, Panel, Ui};
//! # fn build(ui: &mut Ui<()>) {
//! let mut form = ui.form().caption("Layout").size(400, 300);
//! form.add(Panel::new().align(Align::Top).bounds(0, 0, 0, 25));
//! form.add(Panel::new().align(Align::Client));
//! form.add(
//!     Button::new("Stretch")
//!         .anchors(Anchors::LEFT | Anchors::RIGHT)
//!         .bounds(8, 8, 100, 23),
//! );
//! # }
//! ```
//!
//! # Themes and schemes
//!
//! Classic is drawn in code from a [`Scheme`]: a table of Win32 system colors plus
//! [`Metrics`]. [`Ui::set_scheme`] switches colors and relayouts. The `theme-xp` and
//! `theme-vista` features compile in data-driven themes (`Theme::try_xp`, `Theme::try_vista`),
//! which the app turns on with [`Ui::set_theme`]. A data theme recolors
//! its atlas once per distinct palette and falls back to Classic for parts it does not
//! define.
//!
//! By default (`bundled-fonts`, on by default) bevel embeds the free faces of the
//! compiled-in themes from the [`bevel-fonts`](https://crates.io/crates/bevel-fonts) crate,
//! so an app that sets no font draws readable text in Classic, XP and Vista and follows a
//! runtime [`Ui::set_theme`] switch. The free Classic face replaces MS Sans Serif; the XP
//! and Vista faces are built from Droid Sans, Selawik, Fira Sans and Liberation Sans. An
//! app can supply its own `.bvf` strikes with [`Ui::set_font`] and [`Ui::set_theme_font`]
//! (and then ships their licenses), or turn `default-features` off to embed no font data.
//! Without a font and without the feature, bevel logs how to supply one and draws no text.
//!
//! ```no_run
//! # use bevel::{Font, Theme, Ui};
//! # fn fonts(ui: &mut Ui<()>, bytes: &[u8]) -> Result<(), bevel::Error> {
//! ui.set_font(Font::from_bytes(bytes)?);
//! #[cfg(feature = "theme-xp")]
//! ui.set_theme(Theme::try_xp()?);
//! # Ok(())
//! # }
//! ```
//!
//! # Built-in strings and locale
//!
//! Apps translate their own captions. bevel's built-in interface text (the system and edit
//! menus, message box buttons, common dialogs, MDI/customize/palette menus and the date
//! controls' month and day names) comes from one replaceable [`Strings`] table, installed
//! with [`Ui::set_strings`]. [`Locale`] sets the MonthCalendar's first weekday and the
//! DateTimePicker's short-date order, separator and 24-hour clock through
//! [`Ui::set_locale`]. Both default to the original English text and US date/week layout.
//! The bundled fonts cover WGL4 only; bevel adds no fonts or scripts and does no bidi.
//!
//! ```no_run
//! # use bevel::{DateOrder, Locale, Strings, Ui, Weekday};
//! # fn translate<M: Send + 'static>(ui: &mut Ui<M>) {
//! let mut strings = Strings::default();
//! strings.system_menu.close = "&Fermer".into();
//! strings.buttons.ok = "Valider".into();
//! ui.set_strings(strings);
//!
//! ui.set_locale(
//!     Locale::default()
//!         .first_weekday(Weekday::Monday)
//!         .date_order(DateOrder::Dmy)
//!         .date_separator("."),
//! );
//! # }
//! ```
//!
//! # Timers and background work
//!
//! [`Ui::set_timer`] sends a message every interval and [`Ui::kill_timer`] stops it.
//! [`Ui::spawn`] runs a future in the background (on its own thread on desktop, on the page's
//! event loop in the browser) and delivers its output as a message; the returned [`Task`]
//! can be aborted. [`Ui::sender`] gives a thread-safe [`Sender`] for work that is not a
//! future. Ticks do not pile up and tasks do not keep the app alive after its last form
//! closes.
//!
//! ```no_run
//! # use std::time::Duration;
//! # use bevel::{Ui, Sender};
//! # #[derive(Clone)] enum Msg { Tick, Loaded(Vec<u8>) }
//! # fn work(ui: &mut Ui<Msg>) {
//! let timer = ui.set_timer(Duration::from_millis(250), Msg::Tick);
//! ui.kill_timer(timer);
//!
//! let task = ui.spawn(async { Msg::Loaded(std::fs::read("data.bin").unwrap_or_default()) });
//! task.abort();
//!
//! let sender: Sender<Msg> = ui.sender();
//! std::thread::spawn(move || sender.send(Msg::Tick));
//! # }
//! ```
//!
//! # Canvas and Viewport
//!
//! [`Canvas`] is a GDI-shaped drawing surface: [`Canvas::draw`] records fills, lines, text,
//! images and edges in logical pixels, and mouse and key handlers turn input into messages.
//! For GPU content, [`Viewport`] owns a [`ViewportRenderer`] and shows its texture in the
//! widget tree, clipped and covered like any other widget; bevel re-exports the matching
//! [`wgpu`] so versions cannot drift. Neither redraws continuously unless asked:
//! [`Viewport::animate`] and [`Viewport::on_frame`] opt in to animation.
//!
//! ```no_run
//! # use bevel::{Canvas, Color, Point, Rect, Ui};
//! # fn paint(ui: &mut Ui<()>) {
//! let canvas = ui.form().add(Canvas::new().bounds(0, 0, 200, 100));
//! ui[canvas].draw(|draw| {
//!     draw.fill_rect(Rect::new(0, 0, 200, 100), Color::rgb(0xffffff));
//!     draw.line(Point::new(0, 0), Point::new(200, 100), Color::rgb(0x000080));
//! });
//! # }
//! ```
//!
//! # Testing
//!
//! With `cfg(not(target_arch = "wasm32"))`, the [`testing`] module runs an app without a
//! display: [`Harness`](testing::Harness) lays out the forms, injects pointer, keyboard,
//! timer and clipboard input, and renders frames through a real GPU adapter (or the
//! software fallback) for [`assert_snapshot`](testing::Harness::assert_snapshot) comparisons.
//! Set `BEVEL_UPDATE_SNAPSHOTS=1` to write changed snapshots; review the new images before
//! committing them.
//!
//! ```no_run
//! # use bevel::{Application, Button, Ui};
//! # use bevel::testing::Harness;
//! # use bevel::Point;
//! # #[derive(Clone)] enum Msg { Clicked }
//! # struct App;
//! # impl Application for App {
//! #     type Message = Msg;
//! #     fn init(ui: &mut Ui<Msg>) -> Self {
//! #         ui.form().add(Button::new("&Go").bounds(10, 10, 75, 25).on_click(Msg::Clicked));
//! #         App
//! #     }
//! #     fn update(&mut self, _: Msg, _: &mut Ui<Msg>) {}
//! # }
//! let mut harness = Harness::<App>::new(320, 240).expect("a GPU adapter");
//! harness.click(Point::new(50, 50));
//! harness.assert_snapshot("app");
//! ```
//!
//! # Module map
//!
//! Most types are re-exported at the crate root; the modules add the data-driven theme
//! loader and the testing harness.
//!
//! - [`widgets`]: all widgets. Containers and layout: [`Panel`], [`GroupBox`],
//!   [`ScrollBox`], [`Splitter`]. Buttons and input: [`Button`], [`CheckBox`],
//!   [`RadioButton`], [`Edit`], [`SpinEdit`], [`Memo`], [`ComboBox`], [`ScrollBar`],
//!   [`TrackBar`], [`DateTimePicker`], [`MonthCalendar`], [`LinkLabel`]. Lists and tables:
//!   [`ListBox`], [`PickList`], [`ListView`], [`TreeView`], [`Grid`], [`PropertyGrid`],
//!   [`Header`]. Shell: [`Menu`],
//!   [`MenuItem`], [`ToolBar`], [`ToolButton`], [`StatusBar`], [`TabControl`],
//!   [`PageControl`], [`ToolBand`]. Partitioning: [`DockHost`], [`DockPanel`], [`MdiHost`],
//!   [`MdiChild`]. Drawing: [`Canvas`], [`ImageView`], [`Viewport`], [`ViewportRenderer`],
//!   [`ProgressBar`]. Design: [`DesignSurface`], [`MenuBarPreview`].
//! - [`theme`]: [`Theme`], [`ThemePart`], [`PartState`], [`ThemeMetrics`], [`FontRole`],
//!   [`FontRoles`], [`PartMargins`], and Classic's [`Scheme`] and [`Metrics`].
//! - [`testing`]: [`Harness`](testing::Harness) and its rendered [`Screenshot`](testing::Screenshot).
//! - Application: [`Application`], [`Ui`], [`FormBuilder`], [`FormId`], [`TimerId`],
//!   [`Sender`], [`Parent`], [`KeyboardCues`], [`WidgetId`].
//! - Geometry and input: [`Point`], [`Rect`], [`Size`], [`Color`], [`Key`], [`KeyEvent`],
//!   [`Modifiers`], [`MouseButton`], [`MouseButtons`], [`MouseEvent`], [`MouseKind`],
//!   [`GesturePhase`], [`Cursor`].
//! - Widget model: [`Handle`], [`Widget`], [`Container`], [`Align`], [`Anchors`],
//!   [`Constraints`], [`Role`], [`Accessible`].
//! - Shell and dialogs: [`Menu`], [`MenuItem`], [`Shortcut`], [`MessageButtons`],
//!   [`MessageIcon`], [`ModalResult`], [`FileDialog`], [`FileDialogOptions`],
//!   [`FolderDialog`], [`FolderDialogOptions`], [`FindDialog`], [`ColorDialog`],
//!   [`FontDialog`], [`Tooltip`], [`TooltipOptions`], [`TooltipImagePosition`],
//!   [`CommandBarStyle`].
//! - Images and text: [`Image`], [`ImageList`], [`Font`], [`TextStyle`], [`TextRole`],
//!   [`StrikeInfo`].
//! - Strings and locale: [`Strings`], [`Locale`], [`DateOrder`].

#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]

mod app;
#[cfg(feature = "bundled-fonts")]
mod bundled;
mod color;
mod color_dialog;
mod command_bar;
mod commdlg;
mod date;
mod dialog;
mod dnd;
mod error;
mod font_dialog;
mod frame;
mod geometry;
mod gesture;
mod image;
mod input;
mod keyboard;
mod layout;
mod menu;
mod paint;
mod platform;
mod popup;
mod render;
mod scroll;
mod strings;
mod task;
mod text;
pub mod theme;
mod tooltip;
mod widget;
pub mod widgets;

/// The AccessKit version bevel's accessibility integration builds.
#[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
#[cfg_attr(docsrs, doc(cfg(feature = "accessibility")))]
pub use accesskit;
pub use app::{Application, FormBuilder, FormId, KeyboardCues, Parent, Sender, TimerId, Ui};
pub use color::{Color, ColorRole, TextColor, color_to_hsl, hsl_to_color};
pub use color_dialog::ColorDialog;
pub use command_bar::CommandBarStyle;
#[cfg(not(target_arch = "wasm32"))]
pub use commdlg::StdFileSystem;
#[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
#[cfg_attr(docsrs, doc(cfg(feature = "native-dialogs")))]
pub use commdlg::native::{
    FakePicker, PickerBackend, PickerFuture, PickerOutcome, PickerParent, PickerRequest,
};
pub use commdlg::{
    FileDialog, FileDialogAction, FileDialogMode, FileDialogOptions, FileDialogResult, FileEntry,
    FileFilter, FileSystem, FileView, FindAction, FindDialog, FindDialogOptions, FindDirection,
    FindMatch, FindRequest, FolderDialog, FolderDialogAction, FolderDialogOptions,
    FolderDialogResult, MemoryFileSystem, Place, PlacesBar, find_next, replace_all,
};
pub use date::{Date, Time, Weekday, days_in_month, is_leap_year, month_name};
pub use dialog::{MessageButtons, MessageIcon, ModalResult};
pub use dnd::{DRAG_THRESHOLD, DragData, DropEffect, DroppedFile, ListViewDrag, TextDrag};
pub use error::{Error, ErrorKind};
pub use font_dialog::{FontChoice, FontDialog, FontFamily};
pub use frame::BorderStyle;
pub use geometry::{Point, Rect, Size};
pub use gesture::{ScrollZoom, ScrollZoomAction};
pub use image::{Image, ImageList};
pub use input::{
    GesturePhase, Key, KeyEvent, LockKeyState, LockKeys, Modifiers, MouseButton, MouseButtons,
    MouseEvent, MouseKind, ScrollSource,
};
pub use menu::{Menu, MenuBarButton, MenuBarButtonKind, MenuItem, Shortcut};
pub use platform::run;
#[cfg(target_arch = "wasm32")]
pub use platform::run_in;
pub use scroll::Orientation;
pub use strings::{
    ButtonStrings, CalendarStrings, ColorDialogStrings, ColorStrings, CustomizeStrings, DateOrder,
    EditMenuStrings, FileDialogStrings, FindDialogStrings, FontDialogStrings, Locale, MdiStrings,
    MenuDesignerStrings, PaletteStrings, PropertyGridStrings, Strings, SystemMenuStrings,
};
pub use task::{MaybeSend, Task};
pub use text::{Font, StrikeInfo, TextRole, TextStyle};
pub use theme::classic::{Metrics, Scheme};
pub use theme::{
    BuiltinTheme, FontRole, FontRoles, PartMargins, PartState, Theme, ThemeMetrics, ThemePart,
    builtin_themes,
};
pub use tooltip::{TOOLTIP_IMAGE_MAX, Tooltip, TooltipImagePosition, TooltipOptions};
/// The wgpu version bevel draws with, for [`ViewportRenderer`]s.
pub use wgpu;
pub use widget::{
    Accessible, Align, Anchors, Constraints, Container, Cursor, EditAction, Handle, Role, Widget,
    WidgetId,
};
pub use widgets::{
    Alignment, BadgeKind, Bevel, Button, Canvas, CheckBox, CheckState, Chip, ChipEvent, Column,
    ComboBox, ComboStyle, CompletionContext, CompletionItem, CompletionKind, CompletionStyle,
    CompletionTrigger, ComponentPalette, DateTimePicker, DateTimeValue, Decoration,
    DecorationStyle, DesignAlignment, DesignChange, DesignCreate, DesignEvent, DesignId,
    DesignItem, DesignKeyboard, DesignSurface, DirtyMarker, DockBadge, DockGroupLayout, DockHost,
    DockLayout, DockPanel, DockPanelLayout, DockPanelState, DockRect, DockSide, DockSizes, Drawing,
    DropDownPanel, DropPosition, DtpStyle, EdgeStyle, Edit, Grid, GridColumn, GridEdit,
    GridRowDetail, GroupBox, HandleStyle, Header, Highlighter, ImageView, Label, LinkLabel,
    ListBox, ListGroup, ListItem, ListView, ListViewStyle, MarkId, MdiChild, MdiHost, MdiWindowId,
    MdiWindowInfo, MdiWindowState, Memo, MemoMenuInfo, MenuBarPreview, MenuPreviewEvent,
    MenuPreviewStyle, MonthCalendar, NodeId, OutlineStyle, PageControl, PaletteItem, PaletteLayout,
    PalettePage, PaletteProperties, PalettePropertiesEvent, Panel, PanelBevel, PanelWidth,
    PickList, PickRow, PointerStyle, ProgressBar, ProgressStyle, PropertyGrid, PropertyId,
    PropertyKind, PropertyRow, PropertySort, RadioButton, ScrollBar, ScrollBars, ScrollBox,
    Signature, SignatureContext, Span, SpinEdit, Splitter, StatusBar, StatusPanel, TabControl,
    TabSheet, TickMarks, ToolBand, ToolBandCommand, ToolBandCustomize, ToolBandCustomizeModel,
    ToolBandCustomizeResult, ToolBandEntry, ToolBandLayout, ToolBar, ToolButton, TrackBar,
    TreeNode, TreeNodeDrag, TreeView, Value, Viewport, ViewportCx, ViewportRenderer, align_bottom,
    align_center, align_items, align_left, align_middle, align_right, align_top, area_downscale,
    same_height, same_size, same_width, space_horizontally, space_vertically,
};

/// Testing apps without a display: simulated input and snapshot tests.
#[cfg(not(target_arch = "wasm32"))]
pub mod testing {
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "native-dialogs")))]
    pub use crate::commdlg::native::FakePicker;
    pub use crate::platform::headless::{Harness, Screenshot, command_modifiers};
    pub use crate::theme::coverage::record_requests;
}

/// Whether platform conventions are macOS's.
///
/// This is the single switch for the command modifier (`Cmd` instead of Ctrl), Option
/// text motion, Control+click as a context click and `Cmd+` shortcut names. Release and
/// shipped builds answer with the compile-time target; debug/test builds also read
/// `BEVEL_TEST_PLATFORM=macos` once so the macOS rules can be exercised on any CI host.
#[inline]
pub fn is_macos() -> bool {
    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    {
        static MACOS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *MACOS.get_or_init(|| match std::env::var("BEVEL_TEST_PLATFORM").as_deref() {
            Ok(value) if value.eq_ignore_ascii_case("macos") => true,
            Ok(value)
                if value.eq_ignore_ascii_case("windows")
                    || value.eq_ignore_ascii_case("linux")
                    || value.eq_ignore_ascii_case("other") =>
            {
                false
            }
            _ => cfg!(target_os = "macos"),
        })
    }
    #[cfg(not(all(debug_assertions, not(target_arch = "wasm32"))))]
    {
        cfg!(target_os = "macos")
    }
}

/// The version of bevel this app was built with.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
