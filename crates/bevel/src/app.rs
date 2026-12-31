//! The application model (DESIGN.md §3): a retained set of forms changed through `Ui`, with
//! events delivered to the app as messages.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    ops::{Index, IndexMut},
    rc::Rc,
    sync::{Arc, Mutex},
};

use slotmap::SlotMap;
use winit::event_loop::EventLoopProxy;

use crate::{
    color::Color,
    command_bar::CommandBarStyle,
    dnd::{DragData, DropEffect},
    frame::{FrameLayout, FrameSizes, WindowState},
    geometry::{Point, Rect, Size},
    image::{Image, ImageList},
    input::{KeyEvent, LockKeys},
    layout,
    text::Font,
    theme::{Theme, ThemeMetrics, classic::Scheme},
    widget::{
        Align, Container, EditAction, EventCx, Handle, Notify, Widget, WidgetId, downcast_mut,
        downcast_ref, sealed::WidgetImpl,
    },
};

/// A bevel application.
///
/// `init` builds the initial forms; `update` reacts to each message.
pub trait Application: Sized + 'static {
    /// The app's message type: everything that can happen, as values.
    type Message: Send + 'static;

    /// Builds the app: creates its forms and widgets and returns its state.
    fn init(ui: &mut Ui<Self::Message>) -> Self;

    /// Handles one message, usually from a widget the app wired to it.
    fn update(&mut self, message: Self::Message, ui: &mut Ui<Self::Message>);

    /// The application's desktop id, such as `"eostudio"`; `None` (the default) leaves it
    /// unset. On Linux it is the Wayland `xdg_toplevel` app id and both parts of X11
    /// `WM_CLASS`. Name the packaged `.desktop` file and its `Icon=` entry after the same id
    /// so panels, taskbars and launchers find the application's icon and entry.
    fn app_id() -> Option<&'static str> {
        None
    }
}

slotmap::new_key_type! {
    /// Identifies a form (a top-level window).
    pub struct FormId;
}

/// When `&` underlines and focus rectangles are drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum KeyboardCues {
    /// Hidden until the keyboard is used in the form: underlines after Alt is pressed, focus
    /// rectangles after Tab or an arrow key (Windows 2000 and later).
    #[default]
    WhenUsed,
    /// Always drawn (Windows 98).
    Always,
}

/// Where a widget goes: a form, or a container widget such as a
/// [`Panel`](crate::widgets::Panel) or [`GroupBox`](crate::widgets::GroupBox).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parent(pub(crate) ParentKind);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParentKind {
    Form(FormId),
    Widget(WidgetId),
}

impl From<FormId> for Parent {
    fn from(form: FormId) -> Self {
        Parent(ParentKind::Form(form))
    }
}

impl<W: Container> From<Handle<W>> for Parent {
    fn from(handle: Handle<W>) -> Self {
        Parent(ParentKind::Widget(handle.id))
    }
}

/// Gives access to the user interface from `init` and `update`.
pub struct Ui<M> {
    pub(crate) forms: SlotMap<FormId, Form<M>>,
    /// Forms in creation order (slotmap iteration order is not creation order).
    pub(crate) order: Vec<FormId>,
    /// Messages produced by the UI itself (for example close requests).
    pub(crate) queue: VecDeque<M>,
    pub(crate) inbox: Arc<Mutex<VecDeque<M>>>,
    /// Wakes the event loop; `None` in tests, where there is no event loop.
    pub(crate) proxy: Option<EventLoopProxy>,
    pub(crate) widgets: SlotMap<WidgetId, WidgetEntry<M>>,
    /// The `DockHost` widgets in the tree, kept so pointer and timer sync does not scan
    /// every widget in the app. Maintained on add and remove.
    pub(crate) dock_hosts: Vec<WidgetId>,
    pub(crate) scheme: Scheme,
    /// The built-in strings apps can translate with [`Ui::set_strings`].
    pub(crate) strings: crate::strings::Strings,
    /// The date controls' locale, set with [`Ui::set_locale`].
    pub(crate) locale: crate::strings::Locale,
    /// The active data theme; `None` means Classic drawing (the default).
    pub(crate) theme: Option<Theme>,
    pub(crate) font: Option<Font>,
    /// Fonts supplied for theme font families, e.g. `"bevel XP Sans"`. The app's `font`
    /// remains the fallback when a theme asks for a family that is not here.
    pub(crate) theme_fonts: Vec<(String, Font)>,
    /// Set by `set_font` or `set_theme_font`: the app supplies its own fonts, so the
    /// bundled defaults stay out of the way and keep today's fallback behaviour.
    app_fonts: bool,
    /// Font families already warned about; a missing face logs once, never per frame.
    warned_fonts: HashSet<String>,
    /// Whether the "no font is available" warning was logged.
    warned_no_font: bool,
    /// How many missing-font warnings have been logged (tests only).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    font_warnings: u64,
    /// Set by `set_font`; the platform layer drops its cached glyphs and clears it.
    pub(crate) font_changed: bool,
    /// Set by `set_theme` and by `set_scheme` for a data theme; the platform layer recolors
    /// the atlas if needed, re-uploads the theme texture and clears it.
    pub(crate) theme_changed: bool,
    /// Theme textures uploaded (or cleared) so far; tests prove frames do no upload work.
    pub(crate) theme_uploads: u64,
    pub(crate) keyboard_cues: KeyboardCues,
    /// Whether a focused text control's caret blinks. Apps can turn the blink off for
    /// deterministic screenshots; the caret then stays on.
    pub(crate) caret_blink: bool,
    /// Lines (or columns) one mouse-wheel notch scrolls; 3 by default, or the OS setting
    /// where one is available. Set with [`Ui::set_wheel_lines`].
    pub(crate) wheel_lines: i32,
    /// Where the pointer currently is, in the form client area or over an open popup. The
    /// platform layer updates it; dock flyouts use it to keep open over child widgets and
    /// popups.
    pub(crate) pointer_target: PointerTarget,
    /// Flat command bars, or the theme's native menus and toolbars (the default).
    pub(crate) command_bar_style: CommandBarStyle,
    /// The images menu items address with [`MenuItem::image`](crate::MenuItem::image).
    pub(crate) menu_images: Option<ImageList>,
    /// Set whenever something visible in every window changed; the platform layer repaints
    /// and clears it.
    pub(crate) dirty: bool,
    /// Forms with a changed widget, to repaint.
    pub(crate) redraw: Vec<FormId>,
    /// Text a widget put on the clipboard; the platform layer writes it out.
    pub(crate) clipboard_out: Option<String>,
    /// Whether the clipboard had text when the current context menu was opened: the
    /// built-in text menus enable Paste from it.
    pub(crate) clipboard_has_text: bool,
    /// The last clipboard text the UI copied, wrote or read (empty when unknown).
    pub(crate) clipboard_text: String,
    /// A picture the UI put on the clipboard; the platform writes it out after this update.
    pub(crate) clipboard_image_out: Option<Image>,
    /// The last clipboard picture the UI copied, wrote or read.
    pub(crate) clipboard_image: Option<Image>,
    /// Whether the clipboard had a picture when the UI last read or wrote it.
    pub(crate) clipboard_has_image: bool,
    /// The platform clipboard, shared with [`Ui`] so a picture can be read on demand.
    pub(crate) clipboard: Rc<RefCell<crate::platform::clipboard::Clipboard>>,
    /// A widget that asked for the clipboard's text.
    pub(crate) paste_request: Option<WidgetId>,
    /// The caret moved or the focus changed: restart the caret blink and update the IME.
    pub(crate) caret_moved: bool,
    /// Caps Lock, Num Lock and Scroll Lock, as well as bevel can tell (see [`LockKeys`]).
    pub(crate) lock_keys: LockKeys,
    /// A left-button press that might become an in-app drag.
    pub(crate) drag_press: Option<DragPress>,
    /// The in-app drag in progress.
    pub(crate) drag: Option<DragSession>,
    /// Open popups, bottom first (`crate::popup`).
    pub(crate) popups: Vec<crate::popup::PopupEntry>,
    pub(crate) next_popup: u64,
    /// The open menu, if any (`crate::menu`).
    pub(crate) menu: Option<crate::menu::MenuMode>,
    /// Fixed clock used by headless captures instead of the wall clock.
    pub(crate) clock_override: Option<web_time::Instant>,
    /// Widget timers: when each fires.
    pub(crate) timers: Vec<(web_time::Instant, WidgetId)>,
    /// The hovered widget's tooltip, pending or shown (`crate::tooltip`).
    pub(crate) tooltip: Option<crate::tooltip::TooltipState>,
    pub(crate) tooltip_options: crate::tooltip::TooltipOptions,
    pub(crate) tooltips_enabled: bool,
    /// The widget under the pointer, for [`Ui::hovered`].
    pub(crate) hovered_widget: Option<WidgetId>,
    /// The popup menu `popup_menu` showed, while it is open.
    pub(crate) context_menu: Option<crate::menu::Menu<M>>,
    /// The menu bar item under the pointer while no menu is open (hot tracking).
    pub(crate) menu_hover: Option<(FormId, usize)>,
    /// The menu bar caption button under the pointer (an MDI child's buttons).
    pub(crate) menu_button_hover: Option<(FormId, usize)>,
    /// Where a dragged splitter would go, in its form's client coordinates.
    pub(crate) drag_bar: Option<(FormId, Rect)>,
    /// Esc canceled the splitter drag in progress.
    pub(crate) drag_canceled: bool,
    /// The app's timers (`set_timer`).
    pub(crate) app_timers: SlotMap<TimerId, AppTimer<M>>,
    /// Whether forms are virtual windows inside one host (web, tests and
    /// `BEVEL_VIRTUAL_WINDOWS=1`). Their bounds origin is their desktop position.
    pub(crate) virtual_desktop: bool,
    /// Native forms' outer origins on the desktop, in logical pixels, as the platform
    /// reports them. Used to translate drags between a floating tool window and its host.
    pub(crate) form_origins: HashMap<FormId, Point>,
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    pub(crate) parent_windows: HashMap<FormId, crate::commdlg::native::PickerParent>,
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    pub(crate) native_pickers: crate::commdlg::native::NativePickerRegistry<M>,
    /// Native forms whose bounds the platform has to apply (a floated pane moved by the
    /// programmatic API or a restored layout).
    pub(crate) window_moves: Vec<FormId>,
    /// System-menu commands chosen since the platform last carried them out.
    pub(crate) window_commands: Vec<(FormId, crate::frame::SystemMenuItem)>,
}

slotmap::new_key_type! {
    /// Identifies a timer started with [`Ui::set_timer`].
    pub struct TimerId;
}

pub(crate) struct AppTimer<M> {
    interval: web_time::Duration,
    next: web_time::Instant,
    message: Box<dyn Fn() -> M>,
}

/// The shortest timer interval, as in Win32 (`USER_TIMER_MINIMUM`).
const TIMER_MINIMUM: web_time::Duration = web_time::Duration::from_millis(10);

/// The bundled monospace role's point size: Courier New's 10 pt document default.
pub(crate) const MONO_POINT_SIZE: u16 = 10;

pub(crate) struct WidgetEntry<M> {
    pub form: FormId,
    pub parent: Option<WidgetId>,
    /// Children, in creation order.
    pub children: Vec<WidgetId>,
    pub widget: Box<dyn Widget<M>>,
    /// Where the layout put the widget, relative to the form's client area.
    pub rect: Rect,
    /// An app-set context menu for this widget, which replaces a widget's built-in one.
    pub context_menu: Option<crate::menu::Menu<M>>,
}

/// A left-button press in a widget that may become a drag once the pointer moves past
/// [`DRAG_THRESHOLD`](crate::DRAG_THRESHOLD).
#[derive(Debug, Clone, Copy)]
pub(crate) struct DragPress {
    pub widget: WidgetId,
}

/// An in-app drag (OLE's drag loop) that is under way.
pub(crate) struct DragSession {
    pub form: FormId,
    /// The widget the drag started in.
    pub source: WidgetId,
    /// The widget that showed the drop target, if any.
    pub target: Option<WidgetId>,
    pub data: DragData,
    /// What the current target would do with the payload.
    pub effect: DropEffect,
}

/// Where the pointer is for widgets that track hover across child widgets and popups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PointerTarget {
    /// No form client area or popup is under the pointer.
    None,
    /// The pointer is in `form`'s client area at `point` (form client coordinates).
    Form { form: FormId, point: Point },
    /// The pointer is over the open popup `id`.
    Popup(crate::popup::PopupId),
}

/// How a widget got the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FocusReason {
    /// A click.
    Mouse,
    /// Tab, an arrow key or an accelerator: shows the focus rectangle.
    Keyboard,
    /// The app, or the form opening.
    Program,
}

/// Which keyboard cues a form shows because the keyboard was used in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Cues {
    pub accel: bool,
    pub focus: bool,
}

pub(crate) struct Form<M> {
    pub caption: String,
    /// The caption icon, drawn in the system-menu cell.
    pub icon: Option<Image>,
    /// The OS taskbar/Alt+Tab icon, given to the OS at its own size.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub taskbar_icon: Option<Image>,
    /// Outer bounds. The position is only used for virtual windows and as a placement hint for
    /// native ones.
    pub bounds: Rect,
    /// The outer size the app asked for: widgets' bounds and anchors refer to it.
    pub design_size: Size,
    pub positioned: bool,
    pub state: WindowState,
    pub on_close: Option<Box<dyn Fn() -> M>>,
    pub closed: bool,
    /// Top-level widgets, in creation order.
    pub children: Vec<WidgetId>,
    /// The widget with the keyboard focus.
    pub focus: Option<WidgetId>,
    /// The client size the widgets were last laid out for; `None` forces a layout.
    pub laid_out: Option<Size>,
    /// Whether the form was ever laid out (see `Ui::ensure_layout`).
    pub was_laid_out: bool,
    /// Whether the form got its initial focus.
    pub focus_initialized: bool,
    pub cues: Cues,
    /// The menu bar.
    pub menu: Option<crate::menu::Menu<M>>,
    /// A 16×16 icon at the menu bar's left edge (an MDI child's system-menu icon while it
    /// is maximized).
    pub menu_bar_icon: Option<Image>,
    /// Small caption buttons at the menu bar's right edge (an MDI child's minimize,
    /// restore and close while it is maximized).
    pub menu_bar_buttons: Vec<crate::menu::MenuBarButton<M>>,
    /// Alt went down with no other key since: releasing it highlights the menu bar.
    pub alt_alone: bool,
    /// Builds the message for a right click or the context-menu key, from the point in
    /// client coordinates.
    pub on_context_menu: Option<Box<dyn Fn(Point) -> M>>,
    /// A form-level key handler for accelerators a tool window needs even while one of its
    /// controls has the focus. It runs after the focused widget declines the key, unless
    /// `accelerators_first` is set.
    pub on_key: Option<KeyHandler<M>>,
    /// A form-level key handler that runs before menu shortcuts and the focused widget.
    pub on_key_first: Option<KeyHandler<M>>,
    /// Whether menu shortcuts and `on_key` run before a focused text control's keys (see
    /// [`FormBuilder::accelerators_first`]). Off by default.
    pub accelerators_first: bool,
    /// Sends a message when user input changes which widget has the focus.
    pub on_focus_change: Option<FocusChangeHandler<M>>,
    /// Also send the focus-change message for programmatic focus changes.
    pub notify_programmatic_focus: bool,
    /// Sends a message when a mouse Back/Forward side button is pressed over the form's
    /// client area; the bool is `true` for Forward.
    pub on_nav_button: Option<Box<dyn Fn(bool) -> M>>,
    /// Sends a message when Caps Lock, Num Lock or Scroll Lock changes from user input.
    pub on_lock_keys: Option<LockKeysHandler<M>>,
    pub border: crate::frame::BorderStyle,
    /// Whether the dialog frame has a help button (XP property sheets do).
    pub show_help: bool,
    /// App-overridden caption buttons (a designed dialog's DS_MODALFRAME style bits), or
    /// `None` for the border's default set.
    pub caption_buttons: Option<crate::frame::CaptionButtons>,
    /// The form this one is modal to: the owner takes no input while this is open.
    pub owner: Option<FormId>,
    /// Opens centered on the screen (VCL's `poScreenCenter`).
    pub centered: bool,
    /// Sends how a modal form ended.
    pub on_result: Option<Box<dyn Fn(crate::dialog::ModalResult) -> M>>,
    /// What the close button gives a modal form; `None` grays it.
    pub close_result: Option<crate::dialog::ModalResult>,
    /// The dock panel this form shows while it floats (a tool window).
    pub(crate) dock_panel: Option<WidgetId>,
    /// The main form that owns a floating dock window (it stays above it).
    pub(crate) dock_owner: Option<FormId>,
}

/// Builds the message for a form-level key handler (see [`FormBuilder::on_key`]).
pub type KeyHandler<M> = Box<dyn Fn(&KeyEvent) -> Option<M>>;

/// Builds the message for a focus change (see [`FormBuilder::on_focus_change`]).
pub type FocusChangeHandler<M> = Box<dyn Fn(Option<WidgetId>, Option<WidgetId>) -> M>;

/// Builds the message for a lock-key change (see [`FormBuilder::on_lock_keys`]).
pub type LockKeysHandler<M> = Box<dyn Fn(LockKeys) -> M>;

impl<M> Form<M> {
    /// The caption buttons the form shows: its style-bit override, or the border's defaults.
    pub(crate) fn caption_button_set(&self) -> crate::frame::CaptionButtons {
        self.caption_buttons.unwrap_or(match self.border {
            crate::frame::BorderStyle::Sizeable => crate::frame::CaptionButtons {
                system_menu: true,
                minimize: true,
                maximize: true,
                context_help: false,
            },
            crate::frame::BorderStyle::ResizableDialog => crate::frame::CaptionButtons {
                system_menu: true,
                minimize: false,
                maximize: false,
                context_help: false,
            },
            crate::frame::BorderStyle::Dialog | crate::frame::BorderStyle::ToolWindow => {
                crate::frame::CaptionButtons {
                    system_menu: true,
                    minimize: false,
                    maximize: false,
                    context_help: false,
                }
            }
        })
    }

    /// Whether the caption shows the system-menu icon. Win32 hides it on dialog and tool
    /// window frames (`DS_MODALFRAME`) and when `WS_SYSMENU` is clear.
    pub(crate) fn shows_caption_icon(&self) -> bool {
        self.icon.is_some()
            && self.border == crate::frame::BorderStyle::Sizeable
            && self.caption_button_set().system_menu
    }

    /// Whether the window has a system menu at all (`WS_SYSMENU`).
    pub(crate) fn has_system_menu(&self) -> bool {
        self.caption_button_set().system_menu
    }
    /// The client size for an outer size, ignoring the window state (Classic geometry).
    #[allow(dead_code)] // Part of the form API; `Ui` uses the theme-aware variant below.
    pub fn client_size_for(&self, outer: Size, scheme: &Scheme, font: Option<&Font>) -> Size {
        self.client_size_for_theme(outer, scheme, None, font, crate::TextStyle::default())
    }

    /// The client size for an outer size using the active theme's frame sizes.
    pub(crate) fn client_size_for_theme(
        &self,
        outer: Size,
        scheme: &Scheme,
        theme: Option<&crate::Theme>,
        font: Option<&Font>,
        style: crate::TextStyle,
    ) -> Size {
        self.frame_layout(
            Rect::from_origin_size(Point::default(), outer),
            WindowState::Normal,
            scheme,
            theme,
            font,
            style,
        )
        .client
        .size()
    }

    /// The frame of the form at `outer`, with its menu bar.
    pub(crate) fn frame_layout(
        &self,
        outer: Rect,
        state: WindowState,
        scheme: &Scheme,
        theme: Option<&crate::Theme>,
        font: Option<&Font>,
        style: crate::TextStyle,
    ) -> FrameLayout {
        let sizes = FrameSizes::resolve(scheme, theme);
        let mut layout = FrameLayout::new(outer, state, &sizes, self.border);
        layout.icon = self.shows_caption_icon();
        layout.close_enabled = self.on_result.is_none() || self.close_result.is_some();
        if let Some(buttons) = self.caption_buttons {
            layout.set_caption_buttons(&sizes, buttons);
        } else if self.show_help
            && matches!(
                self.border,
                crate::frame::BorderStyle::Dialog | crate::frame::BorderStyle::ResizableDialog
            )
        {
            layout.add_help_button();
        }
        let metrics = theme.map_or_else(
            || ThemeMetrics::from(scheme.metrics),
            |theme| *theme.metrics(),
        );
        let bar = self.menu_bar(layout.client.width, &metrics, font, style);
        layout.with_menu_bar(bar.map_or(0, |bar| bar.height))
    }

    /// The menu bar's layout for a client area `width` wide.
    pub(crate) fn menu_bar(
        &self,
        width: i32,
        metrics: &ThemeMetrics,
        font: Option<&Font>,
        style: crate::TextStyle,
    ) -> Option<crate::menu::BarLayout> {
        let menu = self.menu.as_ref().filter(|m| !m.items.is_empty())?;
        let left = if self.menu_bar_icon.is_some() {
            crate::menu::MENU_ICON_CELL
        } else {
            0
        };
        let right = crate::menu::menu_bar_buttons_width(self.menu_bar_buttons.len());
        let (mut items, height) = crate::menu::bar_layout(
            menu,
            (width - left - right).max(1),
            metrics.menu_height,
            font,
            style,
            metrics,
        );
        for item in &mut items {
            item.x += left;
        }
        Some(crate::menu::BarLayout {
            width,
            items,
            height,
        })
    }
}

impl<M: Send + 'static> Ui<M> {
    pub(crate) fn new(proxy: Option<EventLoopProxy>) -> Self {
        Self {
            forms: SlotMap::with_key(),
            order: Vec::new(),
            queue: VecDeque::new(),
            inbox: Arc::default(),
            proxy,
            widgets: SlotMap::with_key(),
            dock_hosts: Vec::new(),
            scheme: Scheme::default(),
            strings: crate::strings::Strings::default(),
            locale: crate::strings::Locale::default(),
            theme: None,
            font: None,
            theme_fonts: Vec::new(),
            app_fonts: false,
            warned_fonts: HashSet::new(),
            warned_no_font: false,
            #[cfg(all(test, not(target_arch = "wasm32")))]
            font_warnings: 0,
            font_changed: false,
            theme_changed: false,
            theme_uploads: 0,
            keyboard_cues: KeyboardCues::default(),
            caret_blink: true,
            wheel_lines: crate::scroll::os_wheel_lines()
                .unwrap_or(crate::scroll::DEFAULT_WHEEL_LINES),
            pointer_target: PointerTarget::None,
            command_bar_style: CommandBarStyle::Native,
            menu_images: None,
            dirty: true,
            redraw: Vec::new(),
            clipboard_out: None,
            clipboard_has_text: false,
            clipboard_text: String::new(),
            clipboard_image_out: None,
            clipboard_image: None,
            clipboard_has_image: false,
            clipboard: Rc::new(RefCell::new(crate::platform::clipboard::Clipboard::system())),
            paste_request: None,
            caret_moved: false,
            lock_keys: LockKeys::default(),
            drag_press: None,
            drag: None,
            popups: Vec::new(),
            next_popup: 0,
            menu: None,
            context_menu: None,
            menu_hover: None,
            menu_button_hover: None,
            drag_bar: None,
            drag_canceled: false,
            clock_override: None,
            timers: Vec::new(),
            tooltip: None,
            tooltip_options: crate::tooltip::TooltipOptions::default(),
            tooltips_enabled: true,
            hovered_widget: None,
            app_timers: SlotMap::with_key(),
            virtual_desktop: true,
            form_origins: HashMap::new(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            parent_windows: HashMap::new(),
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            native_pickers: Default::default(),
            window_moves: Vec::new(),
            window_commands: Vec::new(),
        }
    }

    /// Creates a new form. Configure it with the returned builder.
    pub fn form(&mut self) -> FormBuilder<'_, M> {
        let size = Size::new(400, 300);
        let id = self.forms.insert(Form {
            caption: String::new(),
            icon: None,
            taskbar_icon: None,
            bounds: Rect::from_origin_size(Point::default(), size),
            design_size: size,
            positioned: false,
            state: WindowState::Normal,
            on_close: None,
            closed: false,
            children: Vec::new(),
            focus: None,
            laid_out: None,
            was_laid_out: false,
            focus_initialized: false,
            cues: Cues::default(),
            menu: None,
            menu_bar_icon: None,
            menu_bar_buttons: Vec::new(),
            alt_alone: false,
            on_context_menu: None,
            on_key: None,
            on_key_first: None,
            accelerators_first: false,
            on_focus_change: None,
            notify_programmatic_focus: false,
            on_nav_button: None,
            on_lock_keys: None,
            border: crate::frame::BorderStyle::default(),
            show_help: false,
            caption_buttons: None,
            owner: None,
            centered: false,
            on_result: None,
            close_result: Some(crate::dialog::ModalResult::Cancel),
            dock_panel: None,
            dock_owner: None,
        });
        self.order.push(id);
        self.dirty = true;
        FormBuilder { ui: self, id }
    }

    /// Closes a form. When the last form closes, the app exits.
    pub fn close(&mut self, form: FormId) {
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        self.picker_watch_closing(form);
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        self.close_native_picker_for(form);
        if let Some(form) = self.forms.get_mut(form) {
            form.closed = true;
            self.dirty = true;
        }
        // A main window closes its floating dock tool windows with it.
        for (_, child) in self.forms.iter_mut() {
            if child.dock_owner == Some(form) {
                child.closed = true;
            }
        }
    }

    /// Sets a form's caption.
    #[doc(alias = "title")]
    pub fn set_caption(&mut self, form: FormId, caption: impl Into<String>) {
        if let Some(form) = self.forms.get_mut(form) {
            form.caption = caption.into();
            self.dirty = true;
        }
    }

    /// Resizes a form's outer rectangle, keeping its position, and lays it out again, as a
    /// window resize does.
    pub fn set_form_size(&mut self, form: FormId, width: i32, height: i32) {
        let size = Size::new(width.max(80), height.max(60));
        if let Some(f) = self.forms.get_mut(form) {
            f.bounds = Rect::from_origin_size(f.bounds.origin(), size);
            self.invalidate(form);
            self.dirty = true;
        }
    }

    /// Moves and resizes a form's outer rectangle and lays it out again, as a window
    /// move/resize does. [`set_form_size`](Self::set_form_size) is the size-only shorthand.
    pub fn set_form_bounds(&mut self, form: FormId, x: i32, y: i32, width: i32, height: i32) {
        let origin = Point::new(x, y);
        let bounds = Rect::from_origin_size(origin, Size::new(width.max(80), height.max(60)));
        if let Some(f) = self.forms.get_mut(form) {
            if f.bounds.origin() != origin {
                f.positioned = true;
            }
            f.bounds = bounds;
            self.invalidate(form);
            self.dirty = true;
        }
    }

    /// A form's caption, or `None` if the form was closed.
    pub fn form_caption(&self, form: FormId) -> Option<&str> {
        self.forms.get(form).map(|form| form.caption.as_str())
    }

    /// Caps Lock, Num Lock and Scroll Lock. See [`LockKeys`] for how exact each is on a
    /// platform: the browser reports them; elsewhere bevel tracks the lock keys from startup.
    pub fn lock_keys(&self) -> LockKeys {
        self.lock_keys
    }

    /// Puts `text` on the system clipboard (the platform writes it out after this update).
    /// Apps use it for Edit-menu commands over their own text; a text widget's Ctrl+C goes
    /// through its own copy path.
    pub fn set_clipboard_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.clipboard_has_text = !text.is_empty();
        self.clipboard_text = text.clone();
        self.clipboard_out = Some(text);
        self.clipboard_has_image = false;
        self.clipboard_image = None;
    }

    /// Puts an RGBA picture on the system clipboard (the platform writes it out after this
    /// update). The picture is copied pixel for pixel on desktop platforms.
    pub fn set_clipboard_image(&mut self, image: Image) {
        self.clipboard_has_image = true;
        self.clipboard_image = Some(image.clone());
        self.clipboard_image_out = Some(image);
        self.clipboard_has_text = false;
        self.clipboard_text.clear();
    }

    /// The clipboard's picture, if it has one that can be read right now. On the web the
    /// clipboard is asynchronous, so this returns the last picture copied through the UI.
    pub fn clipboard_image(&mut self) -> Option<Image> {
        let image = self.clipboard.borrow_mut().get_image();
        self.clipboard_has_image = image.is_some();
        if image.is_some() {
            self.clipboard_image = image.clone();
        }
        image
    }

    /// Whether the clipboard had a picture when the UI last read or wrote it.
    pub fn clipboard_has_image(&self) -> bool {
        self.clipboard_has_image
    }

    /// The clipboard text last copied, written or read through the UI (empty when unknown).
    pub fn clipboard_text(&self) -> &str {
        &self.clipboard_text
    }

    /// Whether the clipboard had text when the UI last read or wrote it.
    pub fn clipboard_has_text(&self) -> bool {
        self.clipboard_has_text
    }

    /// Whether a standard editing command can act on the focused widget right now.
    pub fn edit_action_enabled(&self, action: EditAction) -> bool {
        let Some(id) = self.focused() else {
            return false;
        };
        self.widgets.get(id).is_some_and(|entry| {
            entry.widget.edit_action_enabled(
                action,
                self.clipboard_has_text || !self.clipboard_text.is_empty(),
            )
        })
    }

    /// Commits the focused control's pending edit exactly as leaving it would, without
    /// moving focus, caret or selection. Returns `false` when the control kept an invalid
    /// value for correction.
    pub fn commit_focused_edit(&mut self) -> bool {
        let Some(id) = self.focused() else {
            return true;
        };
        if !self.can_focus(id) {
            return true;
        }
        self.with_widget(id, |widget, cx| widget.commit_pending_edit(cx))
            .unwrap_or(true)
    }

    /// Removes and returns all UI-queued messages that have not reached the app yet.
    /// Apps calling [`commit_focused_edit`](Self::commit_focused_edit) process these before
    /// continuing the shortcut action that triggered the commit.
    pub fn take_pending_messages(&mut self) -> Vec<M> {
        self.queue.drain(..).collect()
    }

    /// Sends a standard editing command to the focused widget, like Win32's `WM_CUT`,
    /// `WM_COPY`, `WM_PASTE`, `WM_CLEAR` and the Select All menu command. Returns whether
    /// the focused widget took it.
    pub fn perform_edit_action(&mut self, action: EditAction) -> bool {
        let Some(id) = self.focused() else {
            return false;
        };
        if !self.edit_action_enabled(action) {
            return false;
        }
        if action == EditAction::Paste {
            self.paste_request = Some(id);
            return true;
        }
        self.with_widget(id, |widget, cx| {
            let handled = widget.edit_action(action, cx);
            if handled {
                cx.request_redraw();
            }
            handled
        })
        .unwrap_or(false)
    }

    /// Asks the platform to read the system clipboard and deliver it to `target`'s
    /// `paste`, as Ctrl+V does for a focused text widget.
    pub fn paste_into<W: Widget<M>>(&mut self, target: Handle<W>) {
        self.paste_request = Some(target.id);
    }

    /// A lock-key press from the platform. Locks the platform reports exactly (the browser)
    /// are not toggled this way.
    pub(crate) fn note_lock_key(&mut self, key: crate::input::Key) {
        let mut locks = self.lock_keys;
        if !locks.toggle(key) {
            return;
        }
        // Never downgrade a lock the browser reported.
        if key == crate::input::Key::CapsLock
            && self.lock_keys.caps_state == crate::LockKeyState::Known
        {
            return;
        }
        if key == crate::input::Key::NumLock
            && self.lock_keys.num_state == crate::LockKeyState::Known
        {
            return;
        }
        if key == crate::input::Key::ScrollLock
            && self.lock_keys.scroll_state == crate::LockKeyState::Known
        {
            return;
        }
        self.apply_lock_keys(locks);
    }

    /// The browser's exact lock state.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) fn report_lock_keys(&mut self, caps: bool, num: bool, scroll: bool) {
        let mut locks = self.lock_keys;
        locks.report(caps, num, scroll);
        self.apply_lock_keys(locks);
    }

    fn apply_lock_keys(&mut self, locks: LockKeys) {
        if locks == self.lock_keys {
            return;
        }
        self.lock_keys = locks;
        let messages: Vec<M> = self
            .forms
            .iter()
            .filter_map(|(_, form)| form.on_lock_keys.as_ref().map(|handler| handler(locks)))
            .collect();
        self.queue.extend(messages);
        self.dirty = true;
    }

    /// Sets (or clears) the icon at the left end of `form`'s menu bar.
    pub fn set_menu_bar_icon(&mut self, form: FormId, icon: Option<Image>) {
        if let Some(form) = self.forms.get_mut(form) {
            form.menu_bar_icon = icon;
            form.laid_out = None;
            self.dirty = true;
        }
    }

    /// Sets the caption buttons at the right end of `form`'s menu bar.
    pub fn set_menu_bar_buttons(
        &mut self,
        form: FormId,
        buttons: Vec<crate::menu::MenuBarButton<M>>,
    ) {
        if let Some(form) = self.forms.get_mut(form) {
            form.menu_bar_buttons = buttons;
            form.laid_out = None;
            self.dirty = true;
        }
    }

    /// How many caption buttons `form` shows at the right end of its menu bar.
    pub fn menu_bar_button_count(&self, form: FormId) -> usize {
        self.forms
            .get(form)
            .map_or(0, |form| form.menu_bar_buttons.len())
    }

    /// Whether `form` shows an icon at the left end of its menu bar.
    pub fn menu_bar_has_icon(&self, form: FormId) -> bool {
        self.forms
            .get(form)
            .is_some_and(|form| form.menu_bar_icon.is_some())
    }

    /// Switches the color scheme for the whole app.
    ///
    /// With a data theme active its atlas is recolored for the new scheme's roles (once per
    /// distinct palette, cached) and uploaded on the next platform update. For Classic this is
    /// only a repaint.
    pub fn set_scheme(&mut self, scheme: Scheme) {
        self.scheme = scheme;
        // The neutral atlas is scheme-independent; a data theme's texture is not.
        if self
            .theme
            .as_ref()
            .is_some_and(|theme| theme.atlas().is_some())
        {
            self.theme_changed = true;
        }
        self.dirty = true;
        for form in self.forms.values_mut() {
            form.laid_out = None;
        }
    }

    /// Replaces the built-in strings (menu items, buttons, common-dialog labels, date
    /// names). The default is today's English text. Changing the table relayouts and
    /// repaints every form, like [`Ui::set_scheme`].
    pub fn set_strings(&mut self, strings: crate::strings::Strings) {
        self.strings = strings;
        let Self {
            widgets,
            strings,
            locale,
            ..
        } = self;
        for entry in widgets.values_mut() {
            entry.widget.localize(strings, locale);
        }
        self.dirty = true;
        for form in self.forms.values_mut() {
            form.laid_out = None;
        }
    }

    /// The active built-in string table.
    pub fn strings(&self) -> &crate::strings::Strings {
        &self.strings
    }

    /// Sets the date controls' locale (first weekday, short-date order, hour clock). The
    /// month and day names come from [`Strings`](crate::Strings). Changing the locale
    /// relayouts and repaints every form.
    pub fn set_locale(&mut self, locale: crate::strings::Locale) {
        self.locale = locale;
        let Self {
            widgets,
            strings,
            locale,
            ..
        } = self;
        for entry in widgets.values_mut() {
            entry.widget.localize(strings, locale);
        }
        self.dirty = true;
        for form in self.forms.values_mut() {
            form.laid_out = None;
        }
    }

    /// The active date-control locale.
    pub fn locale(&self) -> &crate::strings::Locale {
        &self.locale
    }

    /// Switches the whole app to a data-driven theme and applies its default scheme.
    ///
    /// The theme's metrics, fonts and parts become available through [`Ui::theme`]; this
    /// relayouts and repaints because a theme may change sizes. Its atlas is recolored for the
    /// theme's default scheme (cached by palette) and uploaded once on the next platform
    /// update, replacing (and freeing) the previous theme texture. Classic stays the default:
    /// [`Theme::classic`] is a data-less theme whose missing parts fall back to Classic
    /// drawing, and an app that never calls this method is unaffected.
    pub fn set_theme(&mut self, theme: Theme) {
        self.scheme = theme.default_scheme().clone();
        self.theme = Some(theme);
        self.theme_changed = true;
        // A different theme selects different faces: drop the cached glyphs.
        self.font_changed = true;
        self.dirty = true;
        self.warn_missing_fonts();
        for form in self.forms.values_mut() {
            form.laid_out = None;
        }
    }

    /// The active theme, or `None` when the app has never called [`Ui::set_theme`] (Classic
    /// drawing).
    pub fn theme(&self) -> Option<&Theme> {
        self.theme.as_ref()
    }

    /// The active theme's layout metrics, or Classic's when no data theme is set.
    pub(crate) fn metrics(&self) -> ThemeMetrics {
        let mut metrics = self.theme.as_ref().map_or_else(
            || ThemeMetrics::from(self.scheme.metrics),
            |theme| *theme.metrics(),
        );
        // A theme without frame art keeps Classic's frame, as `FrameSizes::resolve` decides;
        // widgets that only get metrics (MDI children) must pick the same geometry.
        metrics.classic_frame = self.theme.as_ref().is_none_or(|theme| {
            theme.resolve("Window.Frame.Resizable").is_none()
                && theme.resolve("Window.Frame.Fixed").is_none()
        });
        metrics
    }

    /// How many times the active theme recolored its atlas (tests only).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn theme_recolor_count(&self) -> u64 {
        self.theme.as_ref().map_or(0, Theme::recolor_count)
    }

    /// How many theme textures have been uploaded or cleared (tests only).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn theme_upload_count(&self) -> u64 {
        self.theme_uploads
    }

    /// The size of `text` on one line in the UI font (VCL `TextWidth` and `TextHeight`),
    /// for laying out what a [`Canvas`](crate::Canvas) draws. The active theme's UI face,
    /// point size and weight are used.
    pub fn text_size(&self, text: &str, bold: bool) -> Size {
        let style = crate::text::TextStyle {
            bold,
            ..self.text_style(crate::TextRole::Ui)
        };
        crate::text::measure(self.ui_font(), text, style)
    }

    /// Measures `text` in an app-supplied face at `size` points, for a widget given its own
    /// font (a code editor's gutter, say). The theme's UI role supplies the rest of the
    /// style.
    pub fn text_size_with(&self, font: &Font, text: &str, size: u16, bold: bool) -> Size {
        let style = crate::text::TextStyle {
            size,
            bold,
            ..self.text_style(crate::TextRole::Ui)
        };
        crate::text::measure(Some(font), text, style)
    }

    /// The theme's text style for `role`: face family, point size and weight. Classic uses
    /// the 8-point MS Sans Serif face (bold for captions).
    pub fn text_style(&self, role: crate::TextRole) -> crate::TextStyle {
        match &self.theme {
            Some(theme) => theme.text_style(role),
            None => crate::TextStyle {
                role,
                bold: role == crate::TextRole::Caption,
                ..crate::TextStyle::CLASSIC
            },
        }
    }

    /// The color the theme's `role` names in the active scheme, or `classic` when the role
    /// names none.
    pub fn text_color(&self, role: crate::TextRole, classic: Color) -> Color {
        self.theme
            .as_ref()
            .and_then(|theme| theme.text_color(role, &self.scheme))
            .unwrap_or(classic)
    }

    /// The font the theme's `role` asks for, or the app's default font when that family was
    /// not supplied (Classic face), as `set_theme_font` documents.
    ///
    /// With the default `bundled-fonts` feature, an app that sets no font gets the free
    /// face for the active theme: Classic's UI/menu/caption face, XP's menu and caption
    /// faces (with the free Classic face for its MS Sans Serif UI), and Vista's UI, menu and
    /// caption faces. A runtime [`Ui::set_theme`] switches them with the theme. An app that
    /// calls [`Ui::set_font`] or [`Ui::set_theme_font`] keeps the historical behaviour, and
    /// with `default-features = false` nothing is bundled.
    pub fn font_for(&self, role: crate::TextRole) -> Option<&Font> {
        if let Some(theme) = &self.theme
            && let Some(font) = self.theme_font(theme.fonts().get(role).family.as_str())
        {
            return Some(font);
        }
        #[cfg(feature = "bundled-fonts")]
        if !self.app_fonts {
            return Some(crate::bundled::font_for(self.theme.as_ref(), role));
        }
        self.font.as_ref()
    }

    /// The bundled fixed-width face when the app set no fonts, or `None` when the app
    /// supplies its own fonts or the feature is off (the `Memo::monospace` face).
    pub(crate) fn default_mono_font(&self) -> Option<&'static Font> {
        #[cfg(feature = "bundled-fonts")]
        {
            if !self.app_fonts {
                return Some(crate::bundled::mono(self.theme.as_ref()));
            }
        }
        None
    }

    /// The face and point-size override a widget's `base` draws with. An explicit widget
    /// font wins; a `Memo` with `monospace` enabled gets the bundled monospace face at 10 pt
    /// when the app set no fonts.
    pub(crate) fn widget_font<'b>(
        &self,
        base: &'b crate::widget::Base,
    ) -> (Option<&'b Font>, Option<u16>) {
        if let Some(font) = &base.font {
            return (Some(font), base.font_size);
        }
        if base.monospace
            && let Some(font) = self.default_mono_font()
        {
            return (Some(font), Some(base.font_size.unwrap_or(MONO_POINT_SIZE)));
        }
        (None, base.font_size)
    }

    /// The UI face, for layout measurements.
    pub(crate) fn ui_font(&self) -> Option<&Font> {
        self.font_for(crate::TextRole::Ui)
    }

    /// The menu face, for menu geometry.
    pub(crate) fn menu_font(&self) -> Option<&Font> {
        self.font_for(crate::TextRole::Menu)
    }

    pub(crate) fn ui_text_style(&self) -> crate::TextStyle {
        self.text_style(crate::TextRole::Ui)
    }

    pub(crate) fn menu_text_style(&self) -> crate::TextStyle {
        self.text_style(crate::TextRole::Menu)
    }

    /// The fonts the paint and measurement paths select from.
    pub(crate) fn paint_fonts(&self) -> crate::text::TextFonts<'_> {
        crate::text::TextFonts {
            default: self.font.as_ref(),
            ui: self.font_for(crate::TextRole::Ui),
            menu: self.font_for(crate::TextRole::Menu),
            caption: self.font_for(crate::TextRole::Caption),
        }
    }

    fn theme_font(&self, family: &str) -> Option<&Font> {
        self.theme_fonts
            .iter()
            .find(|(name, _)| name == family)
            .map(|(_, font)| font)
    }

    /// Logs each theme font family the app has not supplied, once per family.
    fn warn_missing_fonts(&mut self) {
        let Some(theme) = &self.theme else { return };
        let name = theme.name().to_owned();
        let missing: Vec<String> = crate::TextRole::ALL
            .into_iter()
            .map(|role| theme.fonts().get(role).family.clone())
            .filter(|family| self.theme_font(family).is_none())
            .filter(|family| {
                #[cfg(feature = "bundled-fonts")]
                {
                    !(!self.app_fonts && crate::bundled::provides(Some(theme), family))
                }
                #[cfg(not(feature = "bundled-fonts"))]
                {
                    let _ = family;
                    true
                }
            })
            // The app's default face may be that family already; using it is not a fallback
            // worth warning about (Classic's roles name "MS Sans Serif", the usual default).
            .filter(|family| {
                self.font
                    .as_ref()
                    .is_none_or(|font| font.name() != family.as_str())
            })
            .collect();
        for family in missing {
            if self.warned_fonts.insert(family.clone()) {
                #[cfg(all(test, not(target_arch = "wasm32")))]
                {
                    self.font_warnings += 1;
                }
                log::warn!(
                    "theme {name:?}: no font supplied for family {family:?}; using the app's default font"
                );
            }
        }
    }

    /// Logs once when no text can be drawn at all and says how to supply a face. Called
    /// before painting, after the app's `init` has had its chance to set a font.
    pub(crate) fn warn_no_font(&mut self) {
        if self.warned_no_font || self.ui_font().is_some() {
            return;
        }
        self.warned_no_font = true;
        log::warn!(
            "bevel: no font is available, so no text will be drawn; embed a .bvf face (for \
             example from the bevel-fonts crate) and call Ui::set_font(Font::from_bytes(..)), \
             or enable bevel's default `bundled-fonts` feature"
        );
    }

    /// Supplies a font for a theme font family, for example `"bevel XP Sans"`. Call it after
    /// [`Ui::set_theme`] or before; the theme's `fonts` roles name the family they need.
    ///
    /// A theme whose family is not supplied falls back to the font from [`Ui::set_font`]
    /// (Classic's face) and logs a warning once. An app that calls this (or [`Ui::set_font`])
    /// supplies its own fonts, so bevel's default bundled faces are not used; embed the
    /// strike files you are licensed for (the `bevel-fonts` crate has the free ones).
    pub fn set_theme_font(&mut self, family: impl Into<String>, font: Font) {
        let family = family.into();
        if let Some((_, existing)) = self
            .theme_fonts
            .iter_mut()
            .find(|(name, _)| *name == family)
        {
            *existing = font;
        } else {
            self.theme_fonts.push((family, font));
        }
        self.app_fonts = true;
        self.font_changed = true;
        self.dirty = true;
        self.warn_missing_fonts();
        for form in self.forms.values_mut() {
            form.laid_out = None;
        }
    }

    /// Removes a theme font family, restoring the default-font fallback.
    pub fn remove_theme_font(&mut self, family: &str) {
        self.theme_fonts.retain(|(name, _)| name != family);
        self.font_changed = true;
        self.dirty = true;
        for form in self.forms.values_mut() {
            form.laid_out = None;
        }
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn missing_font_warning_count(&self) -> u64 {
        self.font_warnings
    }

    /// The active theme's layout metrics, or Classic's when no data theme is set. Apps pass
    /// this to a widget's hit test (for example `TreeView::hit_test`).
    pub fn theme_metrics(&self) -> ThemeMetrics {
        self.metrics()
    }

    /// The active color scheme.
    pub fn scheme(&self) -> &Scheme {
        &self.scheme
    }

    /// Sets the fallback font all text is drawn with when the active theme's family is not
    /// supplied. Calling this supplies the app's own font, so the default `bundled-fonts`
    /// faces are not mixed in. Without `bundled-fonts` and without a font set, no text is
    /// drawn and bevel logs what to do.
    pub fn set_font(&mut self, font: Font) {
        self.font = Some(font);
        self.app_fonts = true;
        self.font_changed = true;
        self.dirty = true;
        self.warn_missing_fonts();
        for form in self.forms.values_mut() {
            form.laid_out = None;
        }
    }

    /// The fallback font set with [`Ui::set_font`], if any, or with the default
    /// `bundled-fonts` feature the Classic/active-theme UI face when the app set none.
    pub fn font(&self) -> Option<&Font> {
        if let Some(font) = &self.font {
            return Some(font);
        }
        #[cfg(feature = "bundled-fonts")]
        if !self.app_fonts {
            return Some(crate::bundled::font_for(
                self.theme.as_ref(),
                crate::TextRole::Ui,
            ));
        }
        None
    }

    /// The faces available to a font chooser, with the point sizes their `.bvf` strikes
    /// contain: the faces the app supplied (its default face and every theme font), or
    /// with the default `bundled-fonts` feature and no app fonts the bundled faces of the
    /// compiled-in themes.
    pub fn font_families(&self) -> Vec<crate::font_dialog::FontFamily> {
        let mut out: Vec<crate::font_dialog::FontFamily> = Vec::new();
        let mut add = |name: &str, font: &Font| {
            let sizes: Vec<u16> = font.sizes().collect();
            let bold = font.strikes().any(|strike| strike.weight >= 700);
            if let Some(existing) = out.iter_mut().find(|family| family.name == name) {
                existing.sizes.extend(sizes);
                existing.sizes.sort_unstable();
                existing.sizes.dedup();
                existing.bold |= bold;
            } else {
                out.push(crate::font_dialog::FontFamily::new(
                    name,
                    font.clone(),
                    sizes,
                    bold,
                ));
            }
        };
        if self.app_fonts {
            if let Some(font) = &self.font {
                add(font.name(), font);
            }
            for (name, font) in &self.theme_fonts {
                add(name, font);
            }
        } else {
            #[cfg(feature = "bundled-fonts")]
            for (name, font) in crate::bundled::families() {
                add(name, font);
            }
        }
        out
    }

    /// Chooses when `&` underlines and focus rectangles are drawn.
    pub fn set_keyboard_cues(&mut self, cues: KeyboardCues) {
        self.keyboard_cues = cues;
        self.dirty = true;
    }

    /// Turns the caret blink on (the default) or off. With it off the caret stays visible
    /// while a text control has the focus, which makes screenshots deterministic.
    pub fn set_caret_blink(&mut self, blink: bool) {
        self.caret_blink = blink;
    }

    /// Whether the caret blinks while a text control has the focus.
    pub fn caret_blink(&self) -> bool {
        self.caret_blink
    }

    /// How many lines (or rows) one mouse-wheel notch scrolls. The default is 3, or the
    /// system setting (`SPI_GETWHEELSCROLLLINES`) on Windows where the OS exposes one.
    pub fn wheel_lines(&self) -> i32 {
        self.wheel_lines
    }

    /// Sets how many lines one mouse-wheel notch scrolls, silently. Values below 1 are
    /// clamped to 1. High-resolution and touchpad wheel deltas accumulate fractionally and
    /// are converted to these lines before they reach a widget.
    ///
    /// This is an app-wide setting: every scrolling widget (ListBox, ListView, TreeView,
    /// Grid, Memo, ScrollBox, ComboBox, PickList, ScrollBar) uses it for a whole notch.
    pub fn set_wheel_lines(&mut self, lines: i32) {
        self.wheel_lines = lines.max(1);
    }

    /// Whether menu shortcuts and a form's `on_key` handler run before a focused text
    /// control's keys in `form` (see [`FormBuilder::accelerators_first`]). Off by default.
    pub fn accelerators_first(&self, form: FormId) -> bool {
        self.forms
            .get(form)
            .is_some_and(|form| form.accelerators_first)
    }

    /// Sets whether menu shortcuts and the form's `on_key` handler run before a focused
    /// text control's keys in `form`, silently. See [`FormBuilder::accelerators_first`].
    pub fn set_accelerators_first(&mut self, form: FormId, enabled: bool) {
        if let Some(form) = self.forms.get_mut(form) {
            form.accelerators_first = enabled;
        }
    }

    /// The active theme's menu-bar height: a designed form's content starts below it.
    pub fn menu_bar_height(&self) -> i32 {
        let metrics = self.metrics();
        metrics.menu_height.max(1) + metrics.menu_bar_extra
    }

    /// Chooses how the app's menus and toolbars are drawn.
    ///
    /// The default is [`CommandBarStyle::Native`], the active theme's own drawing. The
    /// opt-in [`CommandBarStyle::Flat`] gives the 2001–2002 flat command-bar look to every
    /// form's menu bar, every popup menu and every [`ToolBar`](crate::ToolBar): a flat menu
    /// bar with an attached open title, a near-white popup with an icon gutter and a hot
    /// highlight, flat toolbar buttons and a dotted gripper. Colors are derived from the
    /// active [`Scheme`], so it follows Classic schemes and the XP/Vista themes.
    ///
    /// Menu items show their icon when the app also supplies a shared image list with
    /// [`Ui::set_menu_images`] and the item calls
    /// [`MenuItem::image`](crate::MenuItem::image).
    pub fn set_command_bar_style(&mut self, style: CommandBarStyle) {
        if self.command_bar_style == style {
            return;
        }
        self.command_bar_style = style;
        self.dirty = true;
        // A toolbar's gripper is part of its layout; relayout every form.
        for form in self.forms.values_mut() {
            form.laid_out = None;
        }
    }

    /// The active command-bar style.
    pub fn command_bar_style(&self) -> CommandBarStyle {
        self.command_bar_style
    }

    /// Sets an existing form's context-menu message (a floating tool window's, say).
    pub fn set_form_context_menu(&mut self, form: FormId, message: impl Fn(Point) -> M + 'static) {
        if let Some(f) = self.forms.get_mut(form) {
            f.on_context_menu = Some(Box::new(message));
        }
    }

    /// Sets or clears a widget's own context menu, replacing a widget's built-in one (an
    /// edit's Undo/Cut/Copy/Paste/Delete/Select All). The items' `on_click` messages go to
    /// the app, as with any other menu. A right click, the Apps key or Shift+F10 over the
    /// widget opens it.
    pub fn set_widget_context_menu<W: Widget<M>>(
        &mut self,
        widget: Handle<W>,
        menu: Option<crate::menu::Menu<M>>,
    ) {
        if let Some(entry) = self.widgets.get_mut(widget.id) {
            entry.context_menu = menu;
        }
    }

    /// The image list menu items address by index (`MenuItem::image`). Cloning shares the
    /// pictures.
    pub fn set_menu_images(&mut self, images: ImageList) {
        self.menu_images = Some(images);
        self.dirty = true;
        let forms: Vec<FormId> = self.order.clone();
        for form in forms {
            self.request_redraw(form);
        }
    }

    /// The menu image at `index`, if the app supplied a list.
    pub(crate) fn menu_image(&self, index: usize) -> Option<&Image> {
        self.menu_images.as_ref()?.get(index)
    }

    /// Adds a widget to a form or a container widget. Its bounds are relative to the parent's
    /// top-left corner (for a form, its client area).
    ///
    /// # Panics
    ///
    /// If the parent was closed or removed.
    pub fn add<W: Widget<M>>(&mut self, parent: impl Into<Parent>, widget: W) -> Handle<W> {
        let (form, parent) = match parent.into().0 {
            ParentKind::Form(form) => (form, None),
            ParentKind::Widget(id) => {
                let entry = self.widgets.get(id).expect("the parent widget was removed");
                (entry.form, Some(id))
            }
        };
        assert!(self.forms.contains_key(form), "the form was closed");
        let any: &dyn std::any::Any = &widget;
        let band = any
            .downcast_ref::<crate::ToolBar<M>>()
            .and_then(crate::ToolBar::band_spec);
        let is_dock_host = any.is::<crate::DockHost<M>>();
        let id = self.widgets.insert(WidgetEntry {
            form,
            parent,
            children: Vec::new(),
            widget: Box::new(widget),
            rect: Rect::default(),
            context_menu: None,
        });
        if is_dock_host {
            self.dock_hosts.push(id);
        }
        {
            let Self {
                widgets,
                strings,
                locale,
                ..
            } = self;
            widgets[id].widget.localize(strings, locale);
        }
        match parent {
            Some(parent) => {
                self.widgets[parent].children.push(id);
                if let Some(band) = band
                    && let Some(host) =
                        downcast_mut::<M, crate::ToolBand<M>>(&mut *self.widgets[parent].widget)
                {
                    host.register_band(id, band);
                }
            }
            None => self.forms[form].children.push(id),
        }
        self.invalidate(form);
        Handle::new(id)
    }

    /// The widget behind `handle`, or `None` if it was removed. Like `ui[handle]`, this
    /// repaints the widget's window and lays out its form again.
    pub fn get<W: Widget<M>>(&mut self, handle: Handle<W>) -> Option<&mut W> {
        let form = self.widgets.get(handle.id)?.form;
        self.invalidate(form);
        downcast_mut(&mut *self.widgets.get_mut(handle.id)?.widget)
    }

    /// Removes a widget and its children. Their handles become stale: [`Ui::get`] returns
    /// `None` for them and indexing with `ui[handle]` panics, as for any removed widget.
    ///
    /// Popups, menus, timers and drags owned by the subtree are closed or canceled, a
    /// removed dock panel is taken out of its host and floating window, and the keyboard
    /// focus moves to the form's next tab stop (or clears when none is left).
    pub fn remove<W: Widget<M>>(&mut self, handle: Handle<W>) {
        let Some(entry) = self.widgets.get(handle.id) else {
            return;
        };
        let (form, parent) = (entry.form, entry.parent);
        match parent {
            Some(parent) => self.widgets[parent].children.retain(|id| *id != handle.id),
            None => {
                if let Some(form) = self.forms.get_mut(form) {
                    form.children.retain(|id| *id != handle.id);
                }
            }
        }
        let mut removed = Vec::new();
        let mut stack = vec![handle.id];
        while let Some(id) = stack.pop() {
            if let Some(entry) = self.widgets.get(id) {
                removed.push(id);
                stack.extend(entry.children.iter().copied());
            }
        }
        let removed_set: HashSet<WidgetId> = removed.iter().copied().collect();

        // Dock panels own entries inside their host (and possibly a floating form).
        let mut extra_forms = Vec::new();
        for &id in &removed {
            let is_panel = self
                .widgets
                .get(id)
                .is_some_and(|entry| downcast_ref::<M, crate::DockPanel>(&*entry.widget).is_some());
            if !is_panel {
                continue;
            }
            if let Some(host) = self.host_owning(id)
                && !removed_set.contains(&host)
            {
                let host_form = self.widgets.get(host).map(|entry| entry.form);
                if let Some(entry) = self.widgets.get_mut(host)
                    && let Some(host_widget) =
                        downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
                {
                    host_widget.remove_panel(id);
                }
                if let Some(host_form) = host_form {
                    extra_forms.push(host_form);
                }
            }
            for (floating, f) in self.forms.iter_mut() {
                if f.dock_panel == Some(id) {
                    f.dock_panel = None;
                    f.closed = true;
                    extra_forms.push(floating);
                }
            }
        }

        for id in &removed {
            self.widgets.remove(*id);
        }
        self.dock_hosts.retain(|id| !removed_set.contains(id));
        if self
            .hovered_widget
            .is_some_and(|hovered| removed_set.contains(&hovered))
        {
            self.hovered_widget = None;
        }

        // Move the focus away from anything destroyed.
        let mut refocus = Vec::new();
        for (id, form) in self.forms.iter_mut() {
            if form.focus.is_some_and(|focus| removed_set.contains(&focus)) {
                form.focus = None;
                refocus.push(id);
            }
        }
        // Close popups owned by the subtree (and everything above the first one).
        let mut popup_cut = None;
        for (index, popup) in self.popups.iter().enumerate() {
            let owned = match popup.owner {
                crate::popup::PopupOwner::Widget(widget)
                | crate::popup::PopupOwner::Hint(widget) => removed_set.contains(&widget),
                crate::popup::PopupOwner::Menu(_) | crate::popup::PopupOwner::Tooltip => false,
            };
            if owned {
                popup_cut = Some(popup_cut.map_or(index, |cut: usize| cut.min(index)));
            }
        }
        if let Some(index) = popup_cut {
            self.truncate_popups(index);
        }
        if self
            .menu
            .as_ref()
            .and_then(|menu| menu.owner)
            .is_some_and(|owner| removed_set.contains(&owner))
        {
            self.end_menu();
        }
        if self
            .tooltip
            .as_ref()
            .is_some_and(|tooltip| removed_set.contains(&tooltip.widget))
        {
            self.dismiss_tooltip();
        }
        self.timers
            .retain(|(_, widget)| !removed_set.contains(widget));
        if self
            .drag_press
            .is_some_and(|press| removed_set.contains(&press.widget))
        {
            self.drag_press = None;
        }
        if let Some(session) = self.drag.take() {
            let affected = removed_set.contains(&session.source)
                || session
                    .target
                    .is_some_and(|target| removed_set.contains(&target));
            if !affected {
                self.drag = Some(session);
            }
        }
        if self
            .paste_request
            .is_some_and(|widget| removed_set.contains(&widget))
        {
            self.paste_request = None;
        }

        self.invalidate(form);
        for extra in extra_forms {
            self.invalidate(extra);
        }
        for form in refocus {
            if self.forms.get(form).is_some_and(|f| !f.closed) {
                let next = self.next_tab_stop(form, None, false);
                self.set_focus(form, next, FocusReason::Program);
            }
        }
    }

    /// Adds a tool window to a dock host as a child panel and makes `content` fill it. The
    /// content widget is aligned `Client` inside the panel. Returns both handles.
    pub fn dock_tool<W: Widget<M>>(
        &mut self,
        host: Handle<crate::DockHost<M>>,
        panel: crate::DockPanel,
        side: crate::DockSide,
        content: W,
    ) -> (Handle<crate::DockPanel>, Handle<W>) {
        self.dock_add(host, panel, side, false, content)
    }

    /// Adds a document pane: a tab in the central group, without a tool caption.
    pub fn dock_document<W: Widget<M>>(
        &mut self,
        host: Handle<crate::DockHost<M>>,
        panel: crate::DockPanel,
        content: W,
    ) -> (Handle<crate::DockPanel>, Handle<W>) {
        self.dock_add(host, panel, crate::DockSide::Center, true, content)
    }

    fn dock_add<W: Widget<M>>(
        &mut self,
        host: Handle<crate::DockHost<M>>,
        panel: crate::DockPanel,
        side: crate::DockSide,
        document: bool,
        content: W,
    ) -> (Handle<crate::DockPanel>, Handle<W>) {
        let title = panel.caption().to_owned();
        let hint = panel.hint().to_owned();
        let badge = panel.badge_content().cloned();
        let id = panel.panel_id().to_owned();
        let closable = panel.is_closable();
        let pinnable = panel.is_pinnable();
        let dirty = panel.is_dirty();
        let preview = panel.is_preview();
        let tab_pinned = panel.is_tab_pinned();
        let document = document || panel.is_document();
        let panel = self.add(host, panel);
        if let Some(entry) = self.widgets.get_mut(panel.id) {
            let base = entry.widget.base_mut();
            base.focus_scope = true;
            base.visual_tab_order = true;
        }
        let content = self.add(panel, content);
        if let Some(entry) = self.widgets.get_mut(content.id) {
            entry.widget.base_mut().align = Align::Client;
        }
        self.with_dock(host, |host| {
            host.insert(
                panel.id,
                crate::widgets::dock::PanelSpec {
                    id: id.clone(),
                    title,
                    hint,
                    side,
                    document,
                    closable,
                    pinnable,
                    dirty,
                    preview,
                    tab_pinned,
                    badge,
                },
            );
        });
        // A saved layout applied before this lazily created panel was registered may have
        // restored its pinned-tab flag; copy that back into the panel widget.
        let host_pinned = self
            .widgets
            .get(host.id)
            .and_then(|entry| downcast_ref::<M, crate::DockHost<M>>(&*entry.widget))
            .and_then(|host| host.is_panel_tab_pinned(&id));
        if let Some(pinned) = host_pinned
            && let Some(entry) = self.widgets.get_mut(panel.id)
            && let Some(widget) = downcast_mut::<M, crate::DockPanel>(&mut *entry.widget)
        {
            widget.set_tab_pinned(pinned);
        }
        (panel, content)
    }

    /// Moves a dock panel into a new group appended to `side`'s zone. A left/right zone
    /// stacks its groups with a splitter between; a top/bottom zone places them side by side.
    /// Silent. Use it to build VS2002's two right-hand groups: the second call puts the
    /// pane below the first group.
    pub fn dock_new_group(&mut self, panel: Handle<crate::DockPanel>, side: crate::DockSide) {
        let Some(host) = self.host_owning(panel.id) else {
            return;
        };
        let Some(entry) = self.widgets.get_mut(host) else {
            return;
        };
        if let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget) {
            host.new_group(panel.id, side);
        }
        let form = entry.form;
        self.invalidate(form);
    }

    /// Moves a dock panel to `target`'s group or to an edge. `DockSide::Tabbed` joins the
    /// target panel's group; `DockSide::Center` makes it a document. Silent.
    pub fn dock_to(
        &mut self,
        panel: Handle<crate::DockPanel>,
        target: Option<Handle<crate::DockPanel>>,
        side: crate::DockSide,
    ) {
        let anchor = target.unwrap_or(panel);
        let host = self
            .widgets
            .get(anchor.id)
            .and_then(|entry| entry.parent)
            .and_then(|parent| {
                let entry = self.widgets.get(parent)?;
                downcast_ref::<M, crate::DockHost<M>>(&*entry.widget).map(|_| parent)
            })
            .or_else(|| self.host_owning(panel.id));
        let Some(host) = host else {
            return;
        };
        let form = self.widgets[host].form;
        if let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host.dock_panel(panel.id, target.map(|target| target.id), side);
        }
        self.invalidate(form);
    }

    /// Closes a dock panel without sending its `on_close` message.
    pub fn close_panel(&mut self, panel: Handle<crate::DockPanel>) {
        let host = self.host_owning(panel.id);
        if let Some(host) = host
            && let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host.close_panel(panel.id);
            let form = entry.form;
            self.invalidate(form);
        }
        // A floating pane's window disappears with it; showing the pane creates it again.
        if let Some(form) = self.detach_floating(panel.id)
            && let Some(form) = self.forms.get_mut(form)
        {
            form.closed = true;
        }
    }

    /// Reparents a floating pane back under its host and clears its window, returning the
    /// form to close. Keeps the pane's widgets alive for View → Show.
    fn detach_floating(&mut self, panel: WidgetId) -> Option<FormId> {
        let form = self.find_floating_form(panel)?;
        let host = self
            .band_owning(panel)
            .or_else(|| self.host_owning(panel))?;
        let host_form = self.widgets.get(host).map(|entry| entry.form)?;
        self.reparent_widget(panel, Some(host), host_form);
        if let Some(form_entry) = self.forms.get_mut(form) {
            form_entry.dock_panel = None;
        }
        if let Some(entry) = self.widgets.get_mut(panel) {
            entry.widget.base_mut().align = crate::Align::None;
        }
        Some(form)
    }

    /// Destroys a dock panel and its content widget subtree, removing it from its host
    /// (and closing its floating window, if it has one). Silent; unlike
    /// [`close_panel`](Self::close_panel), the panel cannot be shown again and its handles
    /// become stale. Returns whether the panel existed.
    ///
    /// Pair this with [`DockHost::on_close_requested`](crate::DockHost::on_close_requested)
    /// for a close the app may refuse (for example "Save changes?"): the request leaves the
    /// panel open and the app calls this method to accept it.
    pub fn remove_panel(&mut self, panel: Handle<crate::DockPanel>) -> bool {
        if !self.widgets.contains_key(panel.id) {
            return false;
        }
        self.remove(panel);
        true
    }

    /// Shows a panel closed with [`close_panel`](Self::close_panel). Silent.
    pub fn show_panel(&mut self, panel: Handle<crate::DockPanel>) {
        let host = self.host_owning(panel.id);
        if let Some(host) = host
            && let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host.show_panel(panel.id);
            let form = entry.form;
            self.invalidate(form);
        }
    }

    /// Temporarily hides a panel without closing it. Its docked, auto-hidden
    /// or floating state, tab order and group membership are kept for
    /// [`unhide_panel`](Self::unhide_panel).
    pub fn hide_panel(&mut self, panel: Handle<crate::DockPanel>) {
        let host = self.host_owning(panel.id);
        let mut changed = false;
        if let Some(host) = host
            && let Some(entry) = self.widgets.get_mut(host)
            && let Some(host_widget) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            changed = host_widget.hide_panel(panel.id);
            let form = entry.form;
            if changed {
                self.invalidate(form);
            }
        }
        if changed
            && let Some(form) = self.detach_floating(panel.id)
            && let Some(form) = self.forms.get_mut(form)
        {
            form.closed = true;
        }
    }

    /// Shows a panel hidden with [`hide_panel`](Self::hide_panel), restoring
    /// its previous dock state.
    pub fn unhide_panel(&mut self, panel: Handle<crate::DockPanel>) {
        let host = self.host_owning(panel.id);
        if let Some(host) = host
            && let Some(entry) = self.widgets.get_mut(host)
            && let Some(host_widget) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
            && host_widget.unhide_panel(panel.id)
        {
            let form = entry.form;
            self.invalidate(form);
        }
    }

    /// Collapses a docked tool panel to its edge's auto-hide strip, or docks
    /// it back to its previous side and group. Silent; returns whether the
    /// state changed.
    pub fn set_panel_auto_hidden(&mut self, panel: Handle<crate::DockPanel>, hidden: bool) -> bool {
        let Some(host) = self.host_owning(panel.id) else {
            return false;
        };
        let Some(entry) = self.widgets.get_mut(host) else {
            return false;
        };
        let form = entry.form;
        let changed = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
            .is_some_and(|host| host.set_panel_auto_hidden(panel.id, hidden));
        if changed {
            self.invalidate(form);
        }
        changed
    }

    /// Makes a panel or document the active one. Silent.
    pub fn activate_panel(&mut self, panel: Handle<crate::DockPanel>) {
        let host = self.host_owning(panel.id);
        if let Some(host) = host
            && let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host.activate_panel(panel.id);
            let form = entry.form;
            self.invalidate(form);
        }
    }

    /// Changes a panel's title/caption everywhere it appears: the panel widget, the host's
    /// tool caption, bottom/auto-hide tabs, document tab (with any dirty marker) and the
    /// floating tool window's caption. Silent, like every programmatic setter.
    ///
    /// [`DockPanel::set_caption`](crate::DockPanel::set_caption) also updates the host on the
    /// next sync; this method does it immediately.
    pub fn set_panel_caption(&mut self, panel: Handle<crate::DockPanel>, title: impl Into<String>) {
        let title = title.into();
        let Some(entry) = self.widgets.get_mut(panel.id) else {
            return;
        };
        if let Some(widget) = downcast_mut::<M, crate::DockPanel>(&mut *entry.widget) {
            if widget.caption() == title {
                // A repeated title must not invalidate the form and force a
                // full relayout while the user types in a record field.
                return;
            }
            widget.set_caption(title);
        }
        let form = entry.form;
        self.invalidate(form);
        self.sync_panel_title(panel.id);
    }

    /// Copies a dock panel widget's title into its host entry and floating window caption.
    fn sync_panel_title(&mut self, panel: WidgetId) {
        let Some((title, preview, tab_pinned, badge, panel_form)) =
            self.widgets.get(panel).and_then(|entry| {
                downcast_ref::<M, crate::DockPanel>(&*entry.widget).map(|widget| {
                    (
                        widget.caption().to_owned(),
                        widget.is_preview(),
                        widget.is_tab_pinned(),
                        widget.badge_content().cloned(),
                        entry.form,
                    )
                })
            })
        else {
            return;
        };
        let mut forms = vec![panel_form];
        if let Some(host) = self.host_owning(panel) {
            let host_form = self.widgets.get(host).map(|entry| entry.form);
            if let Some(entry) = self.widgets.get_mut(host)
                && let Some(host_widget) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
            {
                host_widget.set_panel_caption(panel, title.clone());
                host_widget.set_panel_preview(panel, preview);
                host_widget.set_panel_tab_pinned(panel, tab_pinned);
                host_widget.set_panel_badge(panel, badge);
            }
            if let Some(host_form) = host_form {
                forms.push(host_form);
            }
        }
        if let Some(form) = self.find_floating_form(panel) {
            if let Some(form_entry) = self.forms.get_mut(form) {
                form_entry.caption = title;
            }
            forms.push(form);
            // Native windows pick up caption changes on the next platform update.
            self.dirty = true;
        }
        for form in forms {
            self.invalidate(form);
        }
    }

    /// Changes a dock panel's tab/caption tooltip immediately. Silent.
    pub fn set_panel_hint(&mut self, panel: Handle<crate::DockPanel>, hint: impl Into<String>) {
        let hint = hint.into();
        let Some(entry) = self.widgets.get_mut(panel.id) else {
            return;
        };
        if let Some(widget) = downcast_mut::<M, crate::DockPanel>(&mut *entry.widget) {
            widget.set_hint(hint.clone());
        }
        let form = entry.form;
        self.invalidate(form);
        if let Some(host) = self.host_owning(panel.id)
            && let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host.set_panel_hint(panel.id, hint);
            let form = entry.form;
            self.invalidate(form);
        }
    }

    /// Shows, changes or clears a dock panel's count badge. Silent, like every programmatic
    /// setter; the widget, every host tab, auto-hide tab and accessible name follow at once.
    pub fn set_panel_badge(
        &mut self,
        panel: Handle<crate::DockPanel>,
        badge: Option<crate::DockBadge>,
    ) {
        let Some(entry) = self.widgets.get_mut(panel.id) else {
            return;
        };
        if let Some(widget) = downcast_mut::<M, crate::DockPanel>(&mut *entry.widget) {
            widget.set_badge(badge.clone());
        }
        let form = entry.form;
        self.invalidate(form);
        if let Some(host) = self.host_owning(panel.id)
            && let Some(entry) = self.widgets.get_mut(host)
            && let Some(host_widget) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host_widget.set_panel_badge(panel.id, badge);
            let host_form = entry.form;
            self.invalidate(host_form);
        }
    }

    /// Marks a panel modified or saved. The host draws its configured
    /// [`DirtyMarker`](crate::DirtyMarker)
    /// (a " *" suffix with [`DirtyMarker::Star`](crate::DirtyMarker::Star)). Silent.
    pub fn set_dirty(&mut self, panel: Handle<crate::DockPanel>, dirty: bool) {
        if let Some(entry) = self.widgets.get_mut(panel.id) {
            if let Some(widget) = downcast_mut::<M, crate::DockPanel>(&mut *entry.widget) {
                widget.set_dirty(dirty);
            }
            let form = entry.form;
            self.invalidate(form);
        }
        let Some(host) = self.host_owning(panel.id) else {
            return;
        };
        if let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host.set_panel_dirty(panel.id, dirty);
            let form = entry.form;
            self.invalidate(form);
        }
    }

    /// Marks a document tab as a preview (italic title) or a persistent tab. Silent.
    pub fn set_panel_preview(&mut self, panel: Handle<crate::DockPanel>, preview: bool) {
        if let Some(entry) = self.widgets.get_mut(panel.id) {
            if let Some(widget) = downcast_mut::<M, crate::DockPanel>(&mut *entry.widget) {
                widget.set_preview(preview);
            }
            let form = entry.form;
            self.invalidate(form);
        }
        let Some(host) = self.host_owning(panel.id) else {
            return;
        };
        if let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host.set_panel_preview(panel.id, preview);
            let form = entry.form;
            self.invalidate(form);
        }
    }

    /// Pins or unpins a document tab (silent): pinned tabs move to the left of their
    /// group's strip, keep their order, show a pin marker and never become previews.
    /// Pinning a preview tab promotes it.
    pub fn set_panel_tab_pinned(&mut self, panel: Handle<crate::DockPanel>, pinned: bool) {
        if let Some(entry) = self.widgets.get_mut(panel.id) {
            if let Some(widget) = downcast_mut::<M, crate::DockPanel>(&mut *entry.widget) {
                widget.set_tab_pinned(pinned);
                if pinned {
                    widget.set_preview(false);
                }
            }
            let form = entry.form;
            self.invalidate(form);
        }
        let Some(host) = self.host_owning(panel.id) else {
            return;
        };
        if let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
        {
            host.set_panel_tab_pinned(panel.id, pinned);
            let form = entry.form;
            self.invalidate(form);
        }
    }

    /// Splits the active document area into a second side-by-side group, moving the
    /// active document into the right-hand group. Silent; returns whether it changed.
    pub fn split_document_area(&mut self, host: Handle<crate::DockHost<M>>) -> bool {
        let mut changed = false;
        self.with_dock(host, |host| {
            changed = host.split_document_area();
        });
        changed
    }

    /// Closes the document split by merging the right-hand group back into the left.
    /// Silent; returns whether it changed.
    pub fn unsplit_document_area(&mut self, host: Handle<crate::DockHost<M>>) -> bool {
        let mut changed = false;
        self.with_dock(host, |host| {
            changed = host.unsplit_document_area();
        });
        changed
    }

    /// Moves a document tab to the other side-by-side group, creating a split if needed
    /// and closing it if its source group becomes empty. Silent.
    pub fn move_document_to_other_group(&mut self, panel: Handle<crate::DockPanel>) -> bool {
        let Some(host) = self.host_owning(panel.id) else {
            return false;
        };
        let Some(entry) = self.widgets.get_mut(host) else {
            return false;
        };
        let form = entry.form;
        let changed = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
            .is_some_and(|host| host.move_document_to_other_group(panel.id));
        if changed {
            self.invalidate(form);
        }
        changed
    }

    /// The host's current arrangement.
    pub fn dock_layout(&self, host: Handle<crate::DockHost<M>>) -> Option<crate::DockLayout> {
        let entry = self.widgets.get(host.id)?;
        downcast_ref::<M, crate::DockHost<M>>(&*entry.widget).map(crate::DockHost::layout)
    }

    /// Applies a saved arrangement. Silent.
    pub fn apply_dock_layout(
        &mut self,
        host: Handle<crate::DockHost<M>>,
        layout: &crate::DockLayout,
    ) -> bool {
        let changed = self
            .with_dock(host, |host| host.apply_layout(layout))
            .unwrap_or(false);
        let flags = self
            .widgets
            .get(host.id)
            .and_then(|entry| downcast_ref::<M, crate::DockHost<M>>(&*entry.widget))
            .map(|host| host.widget_tab_pinned_flags())
            .unwrap_or_default();
        for (id, pinned) in flags {
            if let Some(entry) = self.widgets.get_mut(id)
                && let Some(widget) = downcast_mut::<M, crate::DockPanel>(&mut *entry.widget)
            {
                widget.set_tab_pinned(pinned);
                if pinned {
                    widget.set_preview(false);
                }
            }
        }
        changed
    }

    /// The host's arrangement as RON (see [`DockLayout::save`](crate::DockLayout::save)).
    pub fn save_dock_layout(&self, host: Handle<crate::DockHost<M>>) -> Option<String> {
        self.dock_layout(host).map(|layout| layout.save())
    }

    /// Restores the arrangement at the host's first layout. Silent. Returns whether
    /// anything changed.
    pub fn reset_dock_layout(&mut self, host: Handle<crate::DockHost<M>>) -> bool {
        self.with_dock(host, |host| host.reset_layout())
            .unwrap_or(false)
    }

    /// The band host's current arrangement.
    pub fn tool_band_layout(
        &self,
        host: Handle<crate::ToolBand<M>>,
    ) -> Option<crate::ToolBandLayout> {
        let entry = self.widgets.get(host.id)?;
        downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget).map(crate::ToolBand::layout)
    }

    /// Applies a saved band arrangement. Silent. Returns whether anything changed.
    pub fn apply_tool_band_layout(
        &mut self,
        host: Handle<crate::ToolBand<M>>,
        layout: &crate::ToolBandLayout,
    ) -> bool {
        let form = self.widgets.get(host.id).map(|entry| entry.form);
        let Some(entry) = self.widgets.get_mut(host.id) else {
            return false;
        };
        let mut changed = false;
        if let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget) {
            changed = host.apply_layout(layout);
        }
        // Push the saved flags into the toolbars (the host cannot see their buttons).
        for saved in &layout.bands {
            let (widget, slots) = {
                let Some(entry) = self.widgets.get(host.id) else {
                    break;
                };
                let Some(host) = downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget) else {
                    break;
                };
                (host.band_widget(&saved.id), host.button_slots(&saved.id))
            };
            let Some(widget) = widget else { continue };
            if let Some(entry) = self.widgets.get_mut(widget)
                && let Some(bar) = downcast_mut::<M, crate::ToolBar<M>>(&mut *entry.widget)
            {
                bar.set_band_caption(saved.caption.clone());
                bar.base_mut().visible = saved.visible;
                for (visible, slot) in saved.buttons.iter().zip(slots) {
                    bar.set_button_visible(slot, *visible);
                }
            }
        }
        if let Some(form) = form {
            self.invalidate(form);
        }
        changed
    }

    /// The band host's arrangement as RON.
    pub fn save_tool_band_layout(&self, host: Handle<crate::ToolBand<M>>) -> Option<String> {
        self.tool_band_layout(host).map(|layout| layout.save())
    }

    /// Restores the band arrangement at the host's first layout. Silent. Returns whether
    /// anything changed.
    pub fn reset_tool_band_layout(&mut self, host: Handle<crate::ToolBand<M>>) -> bool {
        let form = self.widgets.get(host.id).map(|entry| entry.form);
        let Some(entry) = self.widgets.get_mut(host.id) else {
            return false;
        };
        let changed = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget)
            .is_some_and(crate::ToolBand::reset_layout);
        if let Some(form) = form {
            self.invalidate(form);
        }
        changed
    }

    /// Shows or hides a band and keeps the host's layout in step.
    pub fn set_band_visible(&mut self, band: Handle<crate::ToolBar<M>>, visible: bool) {
        let Some(host) = self.band_parent(band.id) else {
            if let Some(entry) = self.widgets.get_mut(band.id) {
                entry.widget.base_mut().visible = visible;
            }
            return;
        };
        let form = self.widgets.get(host).map(|entry| entry.form);
        let band_id = self
            .widgets
            .get(band.id)
            .and_then(|entry| downcast_ref::<M, crate::ToolBar<M>>(&*entry.widget))
            .and_then(|bar| bar.band_id().map(str::to_owned));
        if let Some(entry) = self.widgets.get_mut(host)
            && let Some(id) = &band_id
            && let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget)
        {
            host.set_band_visible(id, visible);
        }
        if let Some(entry) = self.widgets.get_mut(band.id) {
            entry.widget.base_mut().visible = visible;
        }
        if let Some(form) = form {
            self.invalidate(form);
        }
    }

    /// Shows or hides one of a band's buttons and keeps the host's saved flags in step.
    pub fn set_band_button_visible(
        &mut self,
        band: Handle<crate::ToolBar<M>>,
        index: usize,
        visible: bool,
    ) {
        let band_id = self
            .widgets
            .get(band.id)
            .and_then(|entry| downcast_ref::<M, crate::ToolBar<M>>(&*entry.widget))
            .and_then(|bar| bar.band_id().map(str::to_owned));
        if let Some(host) = self.band_parent(band.id)
            && let Some(id) = &band_id
            && let Some(entry) = self.widgets.get_mut(host)
            && let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget)
        {
            host.set_button_visible(id, index, visible);
        }
        if let Some(entry) = self.widgets.get_mut(band.id)
            && let Some(bar) = downcast_mut::<M, crate::ToolBar<M>>(&mut *entry.widget)
        {
            bar.set_button_visible(index, visible);
            let form = entry.form;
            self.invalidate(form);
        }
    }

    fn band_parent(&self, band: WidgetId) -> Option<WidgetId> {
        let mut current = self.widgets.get(band).and_then(|entry| entry.parent);
        while let Some(id) = current {
            let entry = self.widgets.get(id)?;
            if downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget).is_some() {
                return Some(id);
            }
            current = entry.parent;
        }
        None
    }

    /// The component palette's current arrangement.
    pub fn palette_layout(
        &self,
        palette: Handle<crate::ComponentPalette<M>>,
    ) -> Option<crate::PaletteLayout> {
        let entry = self.widgets.get(palette.id)?;
        downcast_ref::<M, crate::ComponentPalette<M>>(&*entry.widget).map(|p| p.layout())
    }

    /// Applies a saved palette arrangement. Silent. Returns whether anything changed.
    pub fn apply_palette_layout(
        &mut self,
        palette: Handle<crate::ComponentPalette<M>>,
        layout: &crate::PaletteLayout,
    ) -> bool {
        let form = self.widgets.get(palette.id).map(|entry| entry.form);
        let Some(entry) = self.widgets.get_mut(palette.id) else {
            return false;
        };
        let changed = downcast_mut::<M, crate::ComponentPalette<M>>(&mut *entry.widget)
            .is_some_and(|palette| palette.apply_layout(layout));
        if let Some(form) = form {
            self.invalidate(form);
        }
        changed
    }

    /// Restores the palette arrangement it first had. Silent. Returns whether anything
    /// changed.
    pub fn reset_palette_layout(&mut self, palette: Handle<crate::ComponentPalette<M>>) -> bool {
        let form = self.widgets.get(palette.id).map(|entry| entry.form);
        let Some(entry) = self.widgets.get_mut(palette.id) else {
            return false;
        };
        let changed = downcast_mut::<M, crate::ComponentPalette<M>>(&mut *entry.widget)
            .is_some_and(crate::ComponentPalette::reset_layout);
        if let Some(form) = form {
            self.invalidate(form);
        }
        changed
    }

    /// The palette's arrangement as RON (see [`PaletteLayout::save`](crate::PaletteLayout::save)).
    pub fn save_palette_layout(
        &self,
        palette: Handle<crate::ComponentPalette<M>>,
    ) -> Option<String> {
        self.palette_layout(palette).map(|layout| layout.save())
    }

    /// Shows the modal Palette Properties dialog for `palette`. Every edit sends
    /// `PalettePropertiesEvent::Changed` through `message`; Cancel sends `Canceled` so the
    /// app can restore the arrangement the palette had.
    pub fn palette_properties(
        &mut self,
        owner: FormId,
        palette: Handle<crate::ComponentPalette<M>>,
        message: impl Fn(crate::PalettePropertiesEvent) -> M + 'static,
    ) -> FormId {
        let layout = self.palette_layout(palette).unwrap_or_default();
        let images = self
            .widgets
            .get(palette.id)
            .and_then(|entry| downcast_ref::<M, crate::ComponentPalette<M>>(&*entry.widget))
            .and_then(|palette| palette.images().cloned());
        let mut dialog = crate::PaletteProperties::new(layout)
            .align(Align::Client)
            .on_event(message);
        if let Some(images) = images {
            dialog = dialog.images(images);
        }
        let caption = self.strings.palette.caption.as_ref().to_owned();
        let mut form = self
            .form()
            .caption(caption)
            .size(456, 480)
            .border(crate::frame::BorderStyle::Dialog)
            .modal(owner)
            .centered();
        form.add(dialog);
        form.id()
    }

    /// Shows the modal two-tab Customize dialog for `host`. OK sends the edits through
    /// `message`; apply them with [`apply_tool_band_customization`](Self::apply_tool_band_customization).
    pub fn customize_tool_band(
        &mut self,
        owner: FormId,
        host: Handle<crate::ToolBand<M>>,
        message: impl Fn(crate::ToolBandCustomizeResult) -> M + 'static,
    ) -> FormId {
        let model = self
            .widgets
            .get(host.id)
            .and_then(|entry| downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget))
            .map(crate::ToolBand::customize_model)
            .unwrap_or(crate::ToolBandCustomizeModel {
                bands: Vec::new(),
                commands: Vec::new(),
                images: None,
            });
        let caption = self.strings.customize.caption.as_ref().to_owned();
        let mut form = self
            .form()
            .caption(caption)
            .size(466, 350)
            .border(crate::frame::BorderStyle::Dialog)
            .modal(owner)
            .centered();
        form.add(
            crate::ToolBandCustomize::new(model)
                .align(Align::Client)
                .on_ok(message),
        );
        form.id()
    }

    /// Applies a Customize dialog's result: new/deleted bands, titles and visibility,
    /// command additions, and Reset.
    pub fn apply_tool_band_customization(
        &mut self,
        host: Handle<crate::ToolBand<M>>,
        result: crate::ToolBandCustomizeResult,
    ) {
        if result.reset {
            self.reset_tool_band_layout(host);
        }
        let images = self
            .widgets
            .get(host.id)
            .and_then(|entry| downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget))
            .and_then(crate::ToolBand::image_list);
        for deleted in &result.deleted {
            let id = self
                .widgets
                .get(host.id)
                .and_then(|entry| downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget))
                .and_then(|host| host.band_widget(deleted));
            let Some(id) = id else { continue };
            if let Some(form) = self.find_floating_form(id) {
                self.close(form);
            }
            self.remove(Handle::<crate::ToolBar<M>>::new(id));
            if let Some(entry) = self.widgets.get_mut(host.id)
                && let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget)
            {
                host.unregister_band(id);
            }
        }
        for saved in &result.bands {
            let existing = self
                .widgets
                .get(host.id)
                .and_then(|e| downcast_ref::<M, crate::ToolBand<M>>(&*e.widget))
                .and_then(|host| host.band_widget(&saved.id));
            match existing {
                Some(id) => {
                    if let Some(widget) = self.widgets.get_mut(id)
                        && let Some(bar) = downcast_mut::<M, crate::ToolBar<M>>(&mut *widget.widget)
                    {
                        bar.set_band_caption(saved.caption.clone());
                        bar.base_mut().visible = saved.visible;
                    }
                    if let Some(host_entry) = self.widgets.get_mut(host.id)
                        && let Some(host) =
                            downcast_mut::<M, crate::ToolBand<M>>(&mut *host_entry.widget)
                    {
                        host.set_band_caption(&saved.id, saved.caption.clone());
                        host.set_band_visible(&saved.id, saved.visible);
                    }
                }
                None => {
                    let mut bar = crate::ToolBar::new()
                        .band(saved.id.clone(), saved.caption.clone())
                        .band_row(saved.row)
                        .band_offset(saved.offset)
                        .visible(saved.visible);
                    if let Some(images) = images.clone() {
                        bar = bar.with_images(images);
                    }
                    bar.base_mut().align = Align::None;
                    self.add(host, bar);
                }
            }
        }
        for (band, command) in &result.additions {
            let id = self
                .widgets
                .get(host.id)
                .and_then(|entry| downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget))
                .and_then(|host| host.band_widget(band));
            let Some(id) = id else { continue };
            let button = self
                .widgets
                .get(host.id)
                .and_then(|entry| downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget))
                .and_then(|host| host.command_button(command));
            let Some(button) = button else { continue };
            let slot = self
                .widgets
                .get(id)
                .and_then(|entry| downcast_ref::<M, crate::ToolBar<M>>(&*entry.widget))
                .map(crate::ToolBar::button_count)
                .unwrap_or(0);
            if let Some(entry) = self.widgets.get_mut(id)
                && let Some(bar) = downcast_mut::<M, crate::ToolBar<M>>(&mut *entry.widget)
            {
                bar.insert_button(slot, button);
            }
            if let Some(entry) = self.widgets.get_mut(host.id)
                && let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget)
            {
                host.push_button(band, slot, true);
            }
        }
        if let Some(form) = self.widgets.get(host.id).map(|entry| entry.form) {
            self.invalidate(form);
        }
    }

    /// Floats a dock panel in its own tool window at `rect` (host client coordinates; the
    /// rectangle includes the tool-window frame). Silent.
    pub fn float(&mut self, panel: Handle<crate::DockPanel>, rect: Rect) {
        let Some(host) = self.host_owning(panel.id) else {
            return;
        };
        self.with_dock(Handle::new(host), |host| {
            host.float_panel(panel.id, rect);
        });
        self.sync_dock_windows();
    }

    /// Re-docks a floating panel where it was docked. Silent.
    pub fn redock(&mut self, panel: Handle<crate::DockPanel>) {
        let Some(host) = self.host_owning(panel.id) else {
            return;
        };
        self.with_dock(Handle::new(host), |host| host.redock_panel(panel.id));
        self.sync_dock_windows();
    }

    /// The tool-window form a floating panel lives in.
    pub fn floating_form(&self, panel: Handle<crate::DockPanel>) -> Option<FormId> {
        self.find_floating_form(panel.id)
    }

    /// The tool-window form a floating toolbar band lives in.
    pub fn floating_band_form(&self, band: Handle<crate::ToolBar<M>>) -> Option<FormId> {
        self.find_floating_form(band.id)
    }

    fn find_floating_form(&self, panel: WidgetId) -> Option<FormId> {
        self.forms
            .iter()
            .find(|(_, form)| form.dock_panel == Some(panel))
            .map(|(id, _)| id)
    }

    /// The dock host that owns a panel, whether it is docked or floating.
    pub(crate) fn host_owning(&self, panel: WidgetId) -> Option<WidgetId> {
        self.widgets.iter().find_map(|(id, entry)| {
            let host = downcast_ref::<M, crate::DockHost<M>>(&*entry.widget)?;
            host.owns_panel(panel).then_some(id)
        })
    }

    /// A form's last placed outer rectangle on the desktop, in logical pixels. On Wayland,
    /// which does not report window positions, it is the placement hint the window was
    /// created with.
    pub fn form_rect(&self, form: FormId) -> Option<Rect> {
        self.forms.get(form).map(|form| form.bounds)
    }

    /// A widget's rectangle inside its form's window, in logical pixels: the origin is the
    /// window's outer top-left corner. `None` if the widget or a parent is hidden.
    ///
    /// Tests and test helpers use it to click what a widget actually draws instead of
    /// guessing the layout: `dock pin` + [`DockHost::pin_rect`](crate::DockHost::pin_rect)
    /// gives a pane's pushpin in the same coordinates.
    pub fn widget_rect<W: Widget<M>>(&self, widget: Handle<W>) -> Option<Rect> {
        let entry = self.widgets.get(widget.id)?;
        if !self.is_shown(widget.id) {
            return None;
        }
        let f = self.forms.get(entry.form)?;
        let outer = Rect::from_origin_size(Point::default(), f.bounds.size());
        let layout = f.frame_layout(
            outer,
            f.state,
            &self.scheme,
            self.theme.as_ref(),
            self.ui_font(),
            self.menu_text_style(),
        );
        Some(entry.rect.translate(layout.client.origin()))
    }

    /// The desktop position of a form's client area, in logical pixels. A context menu's
    /// point ([`Msg`](crate)'s `ContextMenu`) is client-relative, so an app subtracts this to
    /// compare it with [`widget_rect`](Self::widget_rect).
    pub fn form_client_origin(&self, form: FormId) -> Option<Point> {
        let f = self.forms.get(form)?;
        let origin = if self.virtual_desktop {
            f.bounds.origin()
        } else {
            // Wayland does not report window positions: fall back to the form's placement
            // hint so the window is still created (the compositor picks its place).
            self.form_origins
                .get(&form)
                .copied()
                .unwrap_or_else(|| f.bounds.origin())
        };
        let outer = Rect::from_origin_size(origin, f.bounds.size());
        let layout = f.frame_layout(
            outer,
            f.state,
            &self.scheme,
            self.theme.as_ref(),
            self.ui_font(),
            self.menu_text_style(),
        );
        Some(layout.client.origin())
    }

    /// Records a native form's outer origin, as the platform reports it.
    pub(crate) fn set_form_origin(&mut self, form: FormId, origin: Point) {
        self.form_origins.insert(form, origin);
        if let Some(f) = self.forms.get_mut(form)
            && !self.virtual_desktop
        {
            f.bounds = Rect::from_origin_size(origin, f.bounds.size());
        }
    }

    /// Applies the host actions that move panes between windows. Called by the platform
    /// after events and by the test harness.
    pub(crate) fn sync_dock_windows(&mut self) {
        let ids: Vec<WidgetId> = self.widgets.keys().collect();
        let mut actions = Vec::new();
        let mut band_actions = Vec::new();
        let mut mdi_actions = Vec::new();
        for id in ids {
            let Some(entry) = self.widgets.get_mut(id) else {
                continue;
            };
            if let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget) {
                actions.extend(host.take_actions().into_iter().map(|action| (id, action)));
            }
            if let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget) {
                band_actions.extend(host.take_actions().into_iter().map(|action| (id, action)));
            }
            if let Some(host) = downcast_mut::<M, crate::MdiHost<M>>(&mut *entry.widget) {
                mdi_actions.extend(host.take_actions());
            }
        }
        for (host, action) in actions {
            match action {
                crate::widgets::dock::DockAction::Float { panel, rect } => {
                    self.float_window(host, panel, rect);
                }
                crate::widgets::dock::DockAction::Redock { panel } => {
                    self.redock_window(host, panel);
                }
                crate::widgets::dock::DockAction::Raise { panel } => {
                    self.raise_widget(panel);
                }
            }
        }
        for (host, action) in band_actions {
            match action {
                crate::widgets::tool_band::ToolBandAction::Float { band, rect } => {
                    self.float_window(host, band, rect);
                }
                crate::widgets::tool_band::ToolBandAction::Redock { band } => {
                    self.redock_window(host, band);
                }
            }
        }
        for action in mdi_actions {
            match action {
                crate::widgets::mdi::MdiAction::Raise { child } => self.raise_widget(child),
            }
        }
    }

    /// The band host that owns `band`, if it floats or is docked in one.
    pub(crate) fn band_owning(&self, band: WidgetId) -> Option<WidgetId> {
        self.widgets.iter().find_map(|(id, entry)| {
            downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget)
                .filter(|host| host.owns_band(band))
                .map(|_| id)
        })
    }

    /// Hides every open auto-hide flyout (the app or window lost the focus).
    pub(crate) fn close_dock_flyouts(&mut self) {
        let ids: Vec<WidgetId> = self.widgets.keys().collect();
        let mut forms = Vec::new();
        for id in ids {
            let Some(entry) = self.widgets.get_mut(id) else {
                continue;
            };
            let form = entry.form;
            if let Some(host) = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget)
                && host.has_flyout()
            {
                host.close_flyout();
                forms.push(form);
            }
        }
        for form in forms {
            self.invalidate(form);
        }
    }

    fn float_window(&mut self, host: WidgetId, panel: WidgetId, rect: Rect) {
        let Some(host_entry) = self.widgets.get(host) else {
            return;
        };
        let main = host_entry.form;
        let host_rect = host_entry.rect;
        let Some(client) = self.form_client_origin(main) else {
            return;
        };
        let title = self
            .widgets
            .get(panel)
            .map(|entry| entry.widget.accessible_info().name)
            .unwrap_or_else(|| "Tool window".to_owned());
        let bounds = Rect::from_origin_size(
            Point::new(
                client.x + host_rect.x + rect.x,
                client.y + host_rect.y + rect.y,
            ),
            rect.size(),
        );
        if let Some(existing) = self.find_floating_form(panel) {
            if let Some(form) = self.forms.get_mut(existing) {
                form.bounds = bounds;
                form.caption.clone_from(&title);
                form.positioned = true;
                form.laid_out = None;
                form.closed = false;
            }
            self.window_moves.push(existing);
            self.request_redraw(existing);
            return;
        }
        let id = {
            let mut builder = self.form();
            builder = builder
                .caption(title)
                .border(crate::BorderStyle::ToolWindow)
                .size(bounds.width, bounds.height)
                .position(bounds.x, bounds.y);
            builder.id()
        };
        if let Some(form) = self.forms.get_mut(id) {
            form.dock_panel = Some(panel);
            form.dock_owner = Some(main);
        }
        self.reparent_widget(panel, None, id);
        if let Some(entry) = self.widgets.get_mut(panel) {
            let base = entry.widget.base_mut();
            base.align = crate::Align::Client;
            // The host layout may already have hidden a pane or band that queued its float
            // action; its own tool window shows it.
            base.visible = true;
            entry.widget.set_dock_hint(true, true, true, false);
        }
        self.invalidate(main);
        self.invalidate(id);
        self.dirty = true;
    }

    fn redock_window(&mut self, host: WidgetId, panel: WidgetId) {
        let Some(host_form) = self.widgets.get(host).map(|entry| entry.form) else {
            return;
        };
        let Some(form) = self
            .forms
            .iter()
            .find(|(_, form)| form.dock_panel == Some(panel))
            .map(|(id, _)| id)
        else {
            return;
        };
        self.reparent_widget(panel, Some(host), host_form);
        if let Some(entry) = self.widgets.get_mut(panel) {
            entry.widget.set_dock_hint(true, false, true, false);
        }
        if let Some(form) = self.forms.get_mut(form) {
            form.dock_panel = None;
            form.closed = true;
        }
        let main = self.widgets.get(host).map(|entry| entry.form);
        if let Some(main) = main {
            self.invalidate(main);
        }
        self.dirty = true;
    }

    /// Moves a widget (with its children) into a form, optionally under a container.
    /// Internal: floating dock panes.
    fn reparent_widget(&mut self, id: WidgetId, new_parent: Option<WidgetId>, form: FormId) {
        let Some(entry) = self.widgets.get(id) else {
            return;
        };
        let old_form = entry.form;
        let parent = entry.parent;
        if let Some(parent) = parent {
            if let Some(entry) = self.widgets.get_mut(parent) {
                entry.children.retain(|child| *child != id);
            }
        } else if let Some(old) = self.forms.get_mut(old_form) {
            old.children.retain(|child| *child != id);
        }
        if let Some(entry) = self.widgets.get_mut(id) {
            entry.parent = new_parent;
            entry.rect = Rect::default();
        }
        match new_parent {
            Some(parent) => {
                if let Some(entry) = self.widgets.get_mut(parent) {
                    entry.children.push(id);
                }
            }
            None => {
                if let Some(target) = self.forms.get_mut(form) {
                    target.children.push(id);
                }
            }
        }
        let mut stack = vec![id];
        while let Some(id) = stack.pop() {
            let Some(entry) = self.widgets.get_mut(id) else {
                continue;
            };
            entry.form = form;
            stack.extend(entry.children.iter().copied());
        }
        self.invalidate(old_form);
        self.invalidate(form);
    }

    /// Moves a widget to the end of its parent's children, so it paints (and is hit) last.
    fn raise_widget(&mut self, id: WidgetId) {
        let Some(entry) = self.widgets.get(id) else {
            return;
        };
        let (form, parent) = (entry.form, entry.parent);
        if let Some(parent) = parent {
            if let Some(entry) = self.widgets.get_mut(parent) {
                entry.children.retain(|child| *child != id);
                entry.children.push(id);
            }
        } else if let Some(form) = self.forms.get_mut(form) {
            form.children.retain(|child| *child != id);
            form.children.push(id);
        }
        self.invalidate(form);
    }

    /// Routes a drag from a floating pane's frame caption to its host. `point` is in desktop
    /// logical pixels.
    pub(crate) fn floating_dock_drag(
        &mut self,
        panel: WidgetId,
        kind: crate::widgets::dock::DockPointerKind,
        point: Point,
    ) {
        let Some(host) = self.host_owning(panel) else {
            return;
        };
        let Some(host_entry) = self.widgets.get(host) else {
            return;
        };
        let Some(client) = self.form_client_origin(host_entry.form) else {
            return;
        };
        let local = point - client;
        log::debug!(
            "dock external {:?} at screen {point:?} -> host {local:?}",
            kind
        );
        let form = host_entry.form;
        self.with_widget(host, |widget, cx| {
            if let Some(host) = downcast_mut::<M, crate::DockHost<M>>(widget) {
                host.dock_external(panel, kind, local, cx);
            }
        });
        self.invalidate(form);
    }

    /// Re-docks a floating pane after a user double-clicked its title bar.
    pub(crate) fn user_redock(&mut self, panel: WidgetId) {
        if let Some(host) = self.band_owning(panel) {
            let form = self.widgets.get(host).map(|entry| entry.form);
            self.with_widget(host, |widget, cx| {
                if let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(widget) {
                    host.redock_user(panel, cx);
                }
            });
            if let Some(form) = form {
                self.invalidate(form);
            }
            self.sync_dock_windows();
            return;
        }
        let Some(host) = self.host_owning(panel) else {
            return;
        };
        let form = self.widgets.get(host).map(|entry| entry.form);
        self.with_widget(host, |widget, cx| {
            if let Some(host) = downcast_mut::<M, crate::DockHost<M>>(widget) {
                host.redock_user(panel, cx);
            }
        });
        if let Some(form) = form {
            self.invalidate(form);
        }
        self.sync_dock_windows();
    }

    /// Updates a floating pane's saved rectangle after the user moved or resized its window.
    pub(crate) fn sync_floating_rect(&mut self, panel: WidgetId) {
        let Some(form_id) = self
            .forms
            .iter()
            .find(|(_, form)| form.dock_panel == Some(panel))
            .map(|(id, _)| id)
        else {
            return;
        };
        let host = self.band_owning(panel).or_else(|| self.host_owning(panel));
        let Some(host) = host else {
            return;
        };
        let Some(host_entry) = self.widgets.get(host) else {
            return;
        };
        let Some(client) = self.form_client_origin(host_entry.form) else {
            return;
        };
        let Some(form) = self.forms.get(form_id) else {
            return;
        };
        let origin = if self.virtual_desktop {
            form.bounds.origin()
        } else {
            self.form_origins
                .get(&form_id)
                .copied()
                .unwrap_or(form.bounds.origin())
        };
        let rect = Rect::from_origin_size(origin - client, form.bounds.size());
        let host_form = host_entry.form;
        let band_host = self.band_owning(panel);
        match band_host {
            Some(band_host) => {
                if let Some(entry) = self.widgets.get_mut(band_host)
                    && let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget)
                {
                    host.set_floating_rect(panel, rect);
                }
            }
            None => {
                self.with_dock(Handle::new(host), |host| {
                    host.set_floating_rect(panel, rect);
                });
            }
        }
        self.request_redraw(host_form);
    }

    fn with_dock<R>(
        &mut self,
        host: Handle<crate::DockHost<M>>,
        f: impl FnOnce(&mut crate::DockHost<M>) -> R,
    ) -> Option<R> {
        let entry = self.widgets.get_mut(host.id)?;
        let form = entry.form;
        let result = downcast_mut::<M, crate::DockHost<M>>(&mut *entry.widget).map(f);
        self.invalidate(form);
        result
    }

    fn with_mdi<R>(
        &mut self,
        host: Handle<crate::MdiHost<M>>,
        f: impl FnOnce(&mut crate::MdiHost<M>) -> R,
    ) -> Option<R> {
        let entry = self.widgets.get_mut(host.id)?;
        let form = entry.form;
        let result = downcast_mut::<M, crate::MdiHost<M>>(&mut *entry.widget).map(f);
        self.invalidate(form);
        result
    }

    /// Adds an MDI child window to `host` with `content` filling its client area. Returns the
    /// child frame and the content widget.
    pub fn mdi_add<W: Widget<M>>(
        &mut self,
        host: Handle<crate::MdiHost<M>>,
        window: crate::MdiChild,
        content: W,
    ) -> (Handle<crate::MdiChild>, Handle<W>) {
        let title = window.caption().to_owned();
        let child = self.add(host, window);
        let content = self.add(child, content);
        if let Some(entry) = self.widgets.get_mut(content.id) {
            entry.widget.base_mut().align = Align::Client;
        }
        self.with_mdi(host, |host| host.insert(child.id, title));
        (child, content)
    }

    /// Removes an MDI child and its content; silent (the app decided the close).
    pub fn mdi_close(&mut self, host: Handle<crate::MdiHost<M>>, window: crate::MdiWindowId) {
        let child = self
            .with_mdi(host, |host| host.remove_window(window))
            .flatten();
        if let Some(child) = child {
            self.remove(Handle::<crate::MdiChild>::new(child));
        }
        self.sync_dock_windows();
    }

    /// Activates an MDI child and raises it; silent.
    pub fn mdi_activate(
        &mut self,
        host: Handle<crate::MdiHost<M>>,
        window: crate::MdiWindowId,
    ) -> bool {
        let activated = self
            .with_mdi(host, |host| host.activate(window))
            .unwrap_or(false);
        self.sync_dock_windows();
        activated
    }

    /// Sets an MDI child's state without sending a message.
    pub fn mdi_set_window_state(
        &mut self,
        host: Handle<crate::MdiHost<M>>,
        window: crate::MdiWindowId,
        state: crate::MdiWindowState,
    ) -> bool {
        let changed = self
            .with_mdi(host, |host| host.set_window_state(window, state))
            .unwrap_or(false);
        self.sync_dock_windows();
        changed
    }

    /// Renames an MDI child; silent.
    pub fn mdi_set_caption(
        &mut self,
        host: Handle<crate::MdiHost<M>>,
        window: crate::MdiWindowId,
        title: impl Into<String>,
    ) {
        let title = title.into();
        let child = self
            .with_mdi(host, |host| {
                host.set_window_title(window, title.clone());
                host.child(window)
            })
            .flatten();
        if let Some(child) = child
            && let Some(entry) = self.widgets.get_mut(child)
            && let Some(child) = downcast_mut::<M, crate::MdiChild>(&mut *entry.widget)
        {
            child.set_caption(title);
        }
    }

    /// The host's children, in creation order.
    pub fn mdi_windows(&self, host: Handle<crate::MdiHost<M>>) -> Vec<crate::MdiWindowInfo> {
        self.widgets
            .get(host.id)
            .and_then(|entry| downcast_ref::<M, crate::MdiHost<M>>(&*entry.widget))
            .map(crate::MdiHost::windows)
            .unwrap_or_default()
    }

    /// Gives the keyboard focus to a widget (if it can take it), and makes it the widget its
    /// form focuses when the form is activated.
    pub fn focus<W: Widget<M>>(&mut self, handle: Handle<W>) {
        if let Some(entry) = self.widgets.get(handle.id) {
            let form = entry.form;
            if self.can_focus(handle.id) {
                self.set_focus(form, Some(handle.id), FocusReason::Program);
            }
        }
    }

    /// Moves focus from the currently focused widget to the next tab stop in its focus
    /// scope. Returns whether another control took focus.
    pub fn focus_next(&mut self) -> bool {
        let Some(id) = self.focused() else {
            return false;
        };
        let Some(form) = self.widgets.get(id).map(|entry| entry.form) else {
            return false;
        };
        let Some(next) = self.next_tab_stop(form, Some(id), false) else {
            return false;
        };
        self.set_focus(form, Some(next), FocusReason::Keyboard);
        next != id
    }

    /// Gives the keyboard focus back to a widget by its stable id (for example the
    /// control that opened a popup). Returns whether the widget could take focus.
    pub fn focus_widget_id(&mut self, id: WidgetId) -> bool {
        let Some(entry) = self.widgets.get(id) else {
            return false;
        };
        let form = entry.form;
        if !self.can_focus(id) {
            return false;
        }
        self.set_focus(form, Some(id), FocusReason::Program);
        true
    }

    /// Lays `form` out again now, without waiting for the next platform update. Apps
    /// call this after programmatically activating a dock panel so the newly shown
    /// widgets can receive focus immediately.
    /// Outer size that gives `form` a client area of `width × height` under the current
    /// theme, scheme and font.
    fn outer_size_for_client(&self, form: FormId, width: i32, height: i32) -> (i32, i32) {
        let font = self.ui_font().cloned();
        let style = self.ui_text_style();
        let Some(form_state) = self.forms.get(form) else {
            return (width, height);
        };
        let probe = Size::new(width.max(1), height.max(1));
        let client = form_state.client_size_for_theme(
            probe,
            &self.scheme,
            self.theme.as_ref(),
            font.as_ref(),
            style,
        );
        (
            width.max(1) + (width.max(1) - client.width).max(0),
            height.max(1) + (height.max(1) - client.height).max(0),
        )
    }

    /// Sizes `form` so its client area is `width × height`, without changing the widget
    /// bounds laid out inside it.
    pub fn set_form_client_size(&mut self, form: FormId, width: i32, height: i32) {
        let (outer_w, outer_h) = self.outer_size_for_client(form, width, height);
        self.set_form_size(form, outer_w, outer_h);
        self.relayout(form);
    }

    /// Lays out `form` again for its current outer size (for example after a theme change).
    pub fn relayout(&mut self, form: FormId) {
        let Some(f) = self.forms.get(form) else {
            return;
        };
        let font = self.font.clone();
        let style = self.ui_text_style();
        let client = f.client_size_for_theme(
            f.bounds.size(),
            &self.scheme,
            self.theme.as_ref(),
            font.as_ref(),
            style,
        );
        self.ensure_layout(form, client);
    }

    /// The direct child widgets of `form` that are currently shown, with their accessible
    /// names and rectangles relative to the form's client area, in creation order.
    pub fn form_child_rects(&self, form: FormId) -> Vec<(String, Rect)> {
        let Some(form_state) = self.forms.get(form) else {
            return Vec::new();
        };
        form_state
            .children
            .iter()
            .filter_map(|id| {
                let entry = self.widgets.get(*id)?;
                if !self.is_shown(*id) {
                    return None;
                }
                let base = entry.widget.base();
                let name = base
                    .accessible_name
                    .clone()
                    .unwrap_or_else(|| entry.widget.accessible_info().name);
                Some((name, entry.rect))
            })
            .collect()
    }

    /// Moves the focus to the first tab stop inside `container`, in its current tab
    /// order, as a user keyboard action. Returns whether a stop was found.
    pub fn focus_first_in<W: Widget<M>>(&mut self, container: Handle<W>) -> bool {
        let Some(form) = self.form_of(container) else {
            return false;
        };
        let Some(id) = self.first_tab_stop(form, container.id) else {
            return false;
        };
        self.set_focus(form, Some(id), FocusReason::Keyboard);
        true
    }

    /// The widget with the keyboard focus in the newest open form that has one, or `None`.
    /// Compare it with a handle using [`Handle::id`] (`ui.focused() == Some(handle.id())`).
    /// Apps use this to read the current field's help text without polling; pair it with
    /// [`FormBuilder::on_focus_change`] to hear about changes.
    pub fn focused(&self) -> Option<WidgetId> {
        self.order
            .iter()
            .rev()
            .filter_map(|form| self.forms.get(*form))
            .filter(|form| !form.closed)
            .find_map(|form| form.focus)
    }

    /// Whether the focused widget has a text caret (an edit, memo or other
    /// text-entry control). Used to keep text-local shortcuts such as Ctrl+A
    /// from falling through to the form's menu command.
    pub fn focused_has_caret(&self) -> bool {
        self.focused()
            .and_then(|id| self.widgets.get(id))
            .is_some_and(|entry| entry.widget.has_caret())
    }

    /// The widget under the pointer in the active form, or `None` over an empty area, a
    /// popup or outside the window. Compare it with a handle using [`Handle::id`].
    pub fn hovered(&self) -> Option<WidgetId> {
        self.hovered_widget
    }

    /// Whether the widget has its form's keyboard focus.
    pub fn has_focus<W: Widget<M>>(&self, handle: Handle<W>) -> bool {
        self.widgets
            .get(handle.id)
            .and_then(|entry| self.forms.get(entry.form))
            .is_some_and(|form| form.focus == Some(handle.id))
    }

    /// Whether the focused widget is `container` or one of its descendants.
    pub fn contains_focus<W: Widget<M>>(&self, container: Handle<W>) -> bool {
        let Some(mut id) = self.focused() else {
            return false;
        };
        loop {
            if id == container.id {
                return true;
            }
            let Some(entry) = self.widgets.get(id) else {
                return false;
            };
            match entry.parent {
                Some(parent) => id = parent,
                None => return false,
            }
        }
    }

    /// Shows a [`PickList`](crate::PickList) popup anchored to `anchor` in its form's client
    /// coordinates (a widget's rectangle, for example). The popup opens below the rectangle
    /// and flips above when there is no room, keeps the keyboard focus in its filter edit,
    /// and is dismissed by a pick, Esc or a click outside. Opening sends no message.
    pub fn open_pick_list(&mut self, pick: Handle<crate::PickList<M>>, anchor: Rect) {
        let Some((form, origin)) = self
            .widgets
            .get(pick.id)
            .map(|entry| (entry.form, entry.rect.origin()))
        else {
            return;
        };
        let relative = anchor.translate(Point::default() - origin);
        // Reopening while the list is already open or focused must not report a cancel just
        // because we clear the focus before focusing it again.
        if let Some(entry) = self.widgets.get_mut(pick.id)
            && let Some(pick_list) = downcast_mut::<M, crate::PickList<M>>(&mut *entry.widget)
        {
            pick_list.close_silent();
        }
        // Re-focusing the list after clearing the focus calls its `focus(true)` even when it
        // already had the focus from a previous opening.
        if self
            .forms
            .get(form)
            .is_some_and(|form| form.focus == Some(pick.id))
        {
            self.set_focus(form, None, FocusReason::Program);
        }
        self.dismiss_tooltip();
        let opened = self
            .with_widget(pick.id, |widget, cx| {
                let Some(pick) = downcast_mut::<M, crate::PickList<M>>(widget) else {
                    return false;
                };
                let size = pick.prepare_open(cx);
                cx.open_popup(relative, size);
                true
            })
            .unwrap_or(false);
        if opened && self.can_focus(pick.id) {
            self.set_focus(form, Some(pick.id), FocusReason::Program);
        }
    }

    /// Refits an open pick list's popup height after its rows or filter changed.
    /// Call after `PickList::set_rows`/`set_filter` while the list is open.
    pub fn update_pick_list(&mut self, pick: Handle<crate::PickList<M>>) {
        let Some(size) = self
            .widgets
            .get_mut(pick.id)
            .and_then(|entry| downcast_mut::<M, crate::PickList<M>>(&mut *entry.widget))
            .and_then(|pick| pick.open_popup_size())
        else {
            return;
        };
        let Some(id) = self.widget_popup(pick.id) else {
            return;
        };
        let Some(entry) = self.popups.iter_mut().find(|popup| popup.id == id) else {
            return;
        };
        if entry.size != size {
            entry.size = size;
            let form = entry.form;
            self.request_redraw(form);
        }
    }

    /// Shows a [`PickList`](crate::PickList) popup with its top-left at `point` in its form's
    /// client coordinates, flipping above/left when there is no room. Opening sends no
    /// message.
    pub fn open_pick_list_at(&mut self, pick: Handle<crate::PickList<M>>, point: Point) {
        self.open_pick_list(pick, Rect::from_origin_size(point, Size::new(0, 0)));
    }

    /// Shows a [`PickList`](crate::PickList) popup anchored to `target`'s rectangle in the
    /// same form, as [`open_pick_list`](Self::open_pick_list) does. Opening sends no message.
    pub fn open_pick_list_below<W: Widget<M>>(
        &mut self,
        pick: Handle<crate::PickList<M>>,
        target: Handle<W>,
    ) {
        let Some(rect) = self.widgets.get(target.id).map(|entry| entry.rect) else {
            return;
        };
        self.open_pick_list(pick, rect);
    }

    /// Closes a [`PickList`](crate::PickList) popup without sending a message.
    pub fn close_pick_list(&mut self, pick: Handle<crate::PickList<M>>) {
        if let Some(id) = self.widget_popup(pick.id) {
            if let Some(entry) = self.widgets.get_mut(pick.id)
                && let Some(pick_list) = downcast_mut::<M, crate::PickList<M>>(&mut *entry.widget)
            {
                pick_list.close_silent();
            }
            self.remove_popup(id);
            if let Some(form) = self.widgets.get(pick.id).map(|entry| entry.form) {
                self.request_redraw(form);
            }
        }
    }

    /// The form a widget belongs to.
    pub fn form_of<W: Widget<M>>(&self, handle: Handle<W>) -> Option<FormId> {
        self.widgets.get(handle.id).map(|entry| entry.form)
    }

    /// Returns a sender that other threads can use to deliver messages to `update`.
    pub fn sender(&self) -> Sender<M> {
        Sender::new(self.inbox.clone(), self.proxy.clone())
    }

    /// Replaces the native picker backend (for tests or an app-provided picker).
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "native-dialogs")))]
    pub fn set_native_picker(&mut self, picker: Box<dyn crate::commdlg::native::PickerBackend>) {
        self.native_pickers.backend = Some(picker);
    }

    /// Restores the default system picker backend.
    #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
    #[cfg_attr(docsrs, doc(cfg(feature = "native-dialogs")))]
    pub fn clear_native_picker(&mut self) {
        self.native_pickers.backend = None;
    }

    /// Runs `future` in the background and delivers its output to `update` as a message.
    ///
    /// On desktop the future runs on a thread of its own, so it may block (read a file,
    /// compute) and must be `Send`. In the browser it runs on the page's event loop and may
    /// await JavaScript promises. Messages from tasks, [`Sender`]s and timers arrive in the
    /// order they were sent. Running tasks don't keep the app alive once its last form has
    /// closed.
    ///
    /// ```no_run
    /// # use bevel::Ui;
    /// # enum Msg { Loaded(usize) }
    /// # fn f(ui: &mut Ui<Msg>) {
    /// let task = ui.spawn(async { Msg::Loaded(std::fs::read("map.dat").map_or(0, |b| b.len())) });
    /// // Later, to stop it: its message is never sent.
    /// task.abort();
    /// # }
    /// ```
    pub fn spawn<F>(&self, future: F) -> crate::task::Task
    where
        F: std::future::Future<Output = M> + crate::task::MaybeSend + 'static,
    {
        crate::task::spawn(future, self.sender())
    }

    /// The current time: a fixed virtual clock when a headless harness set one, else
    /// the real clock.
    pub(crate) fn now(&self) -> web_time::Instant {
        self.clock_override.unwrap_or_else(web_time::Instant::now)
    }

    /// Sets the fixed clock used by the headless harness (or clears it).
    pub fn set_clock_override_for_test(&mut self, now: Option<web_time::Instant>) {
        self.clock_override = now;
    }

    /// Starts a timer that sends `message` every `interval` (Win32 `SetTimer`, VCL
    /// `TTimer`), until [`kill_timer`](Self::kill_timer). Intervals below 10 ms count as
    /// 10 ms. Ticks don't pile up: if the app was busy past several ticks, one message is
    /// sent and the next tick comes a full interval later, as `WM_TIMER` does.
    pub fn set_timer(&mut self, interval: web_time::Duration, message: M) -> TimerId
    where
        M: Clone + 'static,
    {
        let interval = interval.max(TIMER_MINIMUM);
        self.app_timers.insert(AppTimer {
            interval,
            next: self.now() + interval,
            message: Box::new(move || message.clone()),
        })
    }

    /// Stops a timer. Returns false if it was already stopped.
    pub fn kill_timer(&mut self, timer: TimerId) -> bool {
        self.app_timers.remove(timer).is_some()
    }

    /// Repaints `form` and lays it out again.
    pub(crate) fn invalidate(&mut self, form: FormId) {
        if let Some(f) = self.forms.get_mut(form) {
            f.laid_out = None;
        }
        self.request_redraw(form);
    }

    pub(crate) fn request_redraw(&mut self, form: FormId) {
        if !self.redraw.contains(&form) {
            self.redraw.push(form);
        }
    }

    /// Notes a left-button press in a widget, which may become an in-app drag.
    pub(crate) fn note_drag_press(&mut self, widget: WidgetId) {
        self.drag_press = Some(DragPress { widget });
    }

    /// Whether an in-app drag is under way.
    pub(crate) fn drag_active(&self) -> bool {
        self.drag.is_some()
    }

    /// What the drop target under the pointer would do, for the drag cursor.
    pub(crate) fn drag_effect(&self) -> DropEffect {
        self.drag.as_ref().map_or(DropEffect::None, |d| d.effect)
    }

    /// A captured pointer move over `source`: starts its drag once the pointer passes
    /// [`DRAG_THRESHOLD`](crate::DRAG_THRESHOLD) or keeps the drag going. `press` and
    /// `point` are in the form's client coordinates; `target` is the widget under the
    /// pointer and the point relative to it. Returns whether the move belongs to a drag (the
    /// source then gets no ordinary move).
    pub(crate) fn drag_move(
        &mut self,
        form: FormId,
        source: WidgetId,
        press: Point,
        point: Point,
        modifiers: crate::input::Modifiers,
        target: Option<(WidgetId, Point)>,
    ) -> bool {
        if self.drag.is_some() {
            self.drag_hover(target, modifiers);
            return true;
        }
        let Some(press_info) = self.drag_press else {
            return false;
        };
        if press_info.widget != source {
            return false;
        }
        if (point.x - press.x).abs() <= crate::DRAG_THRESHOLD
            && (point.y - press.y).abs() <= crate::DRAG_THRESHOLD
        {
            return false;
        }
        let origin = self
            .widgets
            .get(source)
            .map_or(Point::default(), |entry| entry.rect.origin());
        let data = self
            .with_widget(source, |widget, _| widget.drag_source(press - origin))
            .flatten();
        self.drag_press = None;
        let Some(data) = data else {
            return false;
        };
        self.drag = Some(DragSession {
            form,
            source,
            target: None,
            data,
            effect: DropEffect::None,
        });
        self.drag_hover(target, modifiers);
        self.request_redraw(form);
        true
    }

    /// Routes the dragged payload to `target` (widget and widget-relative point).
    fn drag_hover(
        &mut self,
        target: Option<(WidgetId, Point)>,
        modifiers: crate::input::Modifiers,
    ) {
        let Some(mut session) = self.drag.take() else {
            return;
        };
        let effect = match target {
            Some((widget, point)) if self.widgets.contains_key(widget) => {
                let accepted = self
                    .with_widget(widget, |target, _| target.can_drop(&session.data, point))
                    .unwrap_or(false);
                if accepted {
                    if modifiers.drag_copy() {
                        DropEffect::Copy
                    } else {
                        DropEffect::Move
                    }
                } else {
                    DropEffect::None
                }
            }
            _ => DropEffect::None,
        };
        let changed =
            session.target != target.map(|(widget, _)| widget) || session.effect != effect;
        if let Some(old) = session.target
            && target.map(|(widget, _)| widget) != Some(old)
        {
            self.with_widget(old, |widget, cx| widget.drag_leave(cx));
        }
        if let Some((widget, point)) = target
            && self.widgets.contains_key(widget)
        {
            self.with_widget(widget, |target, cx| {
                target.drag_move(&session.data, point, effect, cx);
            });
        }
        session.target = target.map(|(widget, _)| widget);
        session.effect = effect;
        if changed {
            self.request_redraw(session.form);
        }
        self.drag = Some(session);
    }

    /// Finishes a drag at `target`, delivering the payload when the target accepts it.
    pub(crate) fn drag_drop(&mut self, target: Option<(WidgetId, Point)>) {
        let Some(session) = self.drag.take() else {
            return;
        };
        self.drag_press = None;
        let effect = session.effect;
        if let Some((widget, point)) = target
            && effect.is_allowed()
        {
            let source = session.source;
            self.with_widget(widget, |target, cx| {
                target.drop_data(&session.data, point, effect, Some(source), cx);
            });
            self.request_redraw(session.form);
        }
        if let Some(old) = session.target {
            self.with_widget(old, |widget, cx| widget.drag_leave(cx));
        }
        self.request_redraw(session.form);
    }

    /// Esc cancels the drag in progress. Returns whether one was under way.
    pub(crate) fn cancel_drag(&mut self) -> bool {
        let Some(session) = self.drag.take() else {
            return false;
        };
        self.drag_press = None;
        if let Some(target) = session.target {
            self.with_widget(target, |widget, cx| widget.drag_leave(cx));
        }
        self.request_redraw(session.form);
        true
    }

    /// While files from the OS are over a widget: tells it so, so it can show a drop look.
    pub(crate) fn files_hover(&mut self, widget: WidgetId, point: Point, hovered: bool) {
        self.with_widget(widget, |target, cx| {
            if hovered && !target.accepts_files() {
                return;
            }
            target.files_hover_at(point, hovered, cx);
        });
    }

    /// Whether a widget takes files dropped from the OS.
    pub(crate) fn accepts_files(&self, widget: WidgetId) -> bool {
        self.widgets
            .get(widget)
            .is_some_and(|entry| entry.widget.accepts_files())
    }

    /// Delivers files dropped from the OS to the widget under the pointer. Returns whether
    /// the widget took them.
    pub(crate) fn files_dropped(
        &mut self,
        widget: WidgetId,
        point: Point,
        files: &[crate::DroppedFile],
    ) -> bool {
        self.with_widget(widget, |target, cx| {
            if !target.accepts_files() {
                return false;
            }
            target.files_dropped(files, point, cx);
            true
        })
        .unwrap_or(false)
    }

    /// Asks to close `form`: sends its close message if it has one, otherwise closes it.
    pub(crate) fn request_close(&mut self, id: FormId) {
        // A form waiting for a system picker abandons it rather than becoming a dead end.
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        if self.native_picker_blocks(id) {
            self.cancel_native_picker(id);
        }
        let Some(form) = self.forms.get(id) else {
            return;
        };
        // Closing a floating tool window closes its dock panel, as VS2002 does; a floating
        // toolbar band just hides.
        if let Some(panel) = form.dock_panel {
            if let Some(host) = self.band_owning(panel) {
                if let Some(entry) = self.widgets.get_mut(host)
                    && let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(&mut *entry.widget)
                {
                    host.clear_floating(panel);
                    host.set_band_visible_by_widget(panel, false);
                }
                self.detach_floating(panel);
                self.close(id);
                return;
            }
            let host = self.host_owning(panel);
            let closed = match host {
                Some(host) => {
                    let form = self.widgets.get(host).map(|entry| entry.form);
                    let closed = self
                        .with_widget(host, |widget, cx| {
                            downcast_mut::<M, crate::DockHost<M>>(widget)
                                .map(|host| host.close_user_panel(panel, cx))
                        })
                        .flatten()
                        .unwrap_or(true);
                    if let Some(form) = form {
                        self.invalidate(form);
                    }
                    closed
                }
                None => true,
            };
            if closed {
                self.detach_floating(panel);
                self.close(id);
            }
            return;
        }
        match (&form.on_close, form.on_result.is_some()) {
            (Some(message), _) => {
                let message = message();
                self.queue.push_back(message);
            }
            // A modal form's close button gives its close result, or does nothing if grayed.
            (None, true) => {
                if let Some(result) = form.close_result {
                    self.end_modal(id, result);
                }
            }
            (None, false) => self.close(id),
        }
    }

    /// Closes a modal form with `result`, sending its `on_result` message (VCL's
    /// `ModalResult`). Forms that aren't modal ignore it, as in VCL.
    pub(crate) fn end_modal(&mut self, id: FormId, result: crate::dialog::ModalResult) {
        let Some(form) = self.forms.get(id) else {
            return;
        };
        if form.owner.is_none() || form.closed {
            return;
        }
        if let Some(message) = form.on_result.as_ref().map(|make| make(result)) {
            self.queue.push_back(message);
        }
        self.close(id);
    }

    /// Whether any open modal dialog currently blocks `form`'s input.
    pub fn has_modal(&self, form: FormId) -> bool {
        self.modal_for(form).is_some()
    }

    /// The form whose native window owns `form`: its modal owner, or the main window of a
    /// floating dock window (`dock_owner`).
    pub fn form_parent(&self, form: FormId) -> Option<FormId> {
        let form = self.forms.get(form)?;
        form.owner.or(form.dock_owner)
    }

    /// Open forms that belong to `form` (its modal dialogs and floating tool windows), in
    /// creation order.
    pub fn form_children(&self, form: FormId) -> Vec<FormId> {
        self.open_forms()
            .filter(|id| self.form_parent(*id) == Some(form))
            .collect()
    }

    /// The modal form that blocks `form`'s input: the innermost one if modal forms are
    /// stacked.
    pub(crate) fn modal_for(&self, form: FormId) -> Option<FormId> {
        let modal = self.order.iter().copied().find(|id| {
            *id != form
                && self
                    .forms
                    .get(*id)
                    .is_some_and(|f| !f.closed && f.owner == Some(form))
        })?;
        Some(self.modal_for(modal).unwrap_or(modal))
    }

    /// Takes the next pending message, UI messages first.
    pub(crate) fn next_message(&mut self) -> Option<M> {
        self.queue.pop_front().or_else(|| {
            self.inbox
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .pop_front()
        })
    }

    /// Forms that are open, in creation order.
    pub(crate) fn open_forms(&self) -> impl Iterator<Item = FormId> + '_ {
        self.order
            .iter()
            .copied()
            .filter(|id| self.forms.get(*id).is_some_and(|form| !form.closed))
    }

    /// Removes closed forms, and the modal forms of closed owners, and returns their ids and
    /// owners.
    pub(crate) fn remove_closed(&mut self) -> Vec<(FormId, Option<FormId>)> {
        loop {
            let orphans: Vec<FormId> = self
                .forms
                .iter()
                .filter(|(_, f)| {
                    !f.closed
                        && f.owner
                            .is_some_and(|o| self.forms.get(o).is_none_or(|o| o.closed))
                })
                .map(|(id, _)| id)
                .collect();
            if orphans.is_empty() {
                break;
            }
            for id in orphans {
                self.forms[id].closed = true;
            }
        }
        // Children before their owners: native child windows must be destroyed before the
        // parent window they are attached to (xdg-shell requires children to go first).
        let closed: Vec<_> = self
            .order
            .iter()
            .rev()
            .copied()
            .filter(|id| self.forms.get(*id).is_some_and(|form| form.closed))
            .collect();
        let closed: Vec<_> = closed
            .into_iter()
            .map(|id| (id, self.forms.get(id).and_then(|f| f.owner)))
            .collect();
        if !closed.is_empty() {
            #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
            for (id, _) in &closed {
                self.close_native_picker_for(*id);
            }
            let closed_forms: HashSet<FormId> = closed.iter().map(|(id, _)| *id).collect();
            let mut removed_widgets = HashSet::new();
            self.widgets.retain(|id, entry| {
                if closed_forms.contains(&entry.form) {
                    removed_widgets.insert(id);
                    false
                } else {
                    true
                }
            });
            self.timers
                .retain(|(_, widget)| !removed_widgets.contains(widget));
            self.dock_hosts.retain(|id| !removed_widgets.contains(id));
            if self
                .drag_press
                .is_some_and(|press| removed_widgets.contains(&press.widget))
            {
                self.drag_press = None;
            }
            if let Some(session) = self.drag.take() {
                let affected = closed_forms.contains(&session.form)
                    || removed_widgets.contains(&session.source)
                    || session
                        .target
                        .is_some_and(|target| removed_widgets.contains(&target));
                if !affected {
                    self.drag = Some(session);
                }
            }
            if self
                .paste_request
                .is_some_and(|widget| removed_widgets.contains(&widget))
            {
                self.paste_request = None;
            }
            if self
                .hovered_widget
                .is_some_and(|hovered| removed_widgets.contains(&hovered))
            {
                self.hovered_widget = None;
            }
            let mut popup_cut = None;
            for (index, popup) in self.popups.iter().enumerate() {
                let owned = match popup.owner {
                    crate::popup::PopupOwner::Widget(widget)
                    | crate::popup::PopupOwner::Hint(widget) => removed_widgets.contains(&widget),
                    _ => false,
                };
                if closed_forms.contains(&popup.form) || owned {
                    popup_cut = Some(popup_cut.map_or(index, |cut: usize| cut.min(index)));
                }
            }
            if let Some(index) = popup_cut {
                self.truncate_popups(index);
            }
            if self.menu.as_ref().is_some_and(|menu| {
                closed_forms.contains(&menu.form)
                    || menu
                        .owner
                        .is_some_and(|owner| removed_widgets.contains(&owner))
            }) {
                self.end_menu();
            }
            if self.tooltip.as_ref().is_some_and(|tooltip| {
                closed_forms.contains(&tooltip.form) || removed_widgets.contains(&tooltip.widget)
            }) {
                self.dismiss_tooltip();
            }
            self.form_origins
                .retain(|form, _| !closed_forms.contains(form));
            self.window_moves
                .retain(|form| !closed_forms.contains(form));
            for (id, _) in &closed {
                self.forms.remove(*id);
            }
            self.redraw.retain(|form| !closed_forms.contains(form));
        }
        self.order.retain(|id| self.forms.contains_key(*id));
        closed
    }

    /// Lays out `form` for a client area of `client` size, if anything changed since the
    /// last layout.
    pub(crate) fn ensure_layout(&mut self, form: FormId, client: Size) {
        let Some(f) = self.forms.get(form) else {
            return;
        };
        if f.laid_out == Some(client) {
            return;
        }
        // The first layout runs at the size the app designed the form for, so anchors refer
        // to it even if the window opened at another size (a tiling window manager).
        if !f.was_laid_out && f.children.iter().any(|id| self.needs_design(*id)) {
            let font = self.ui_font().cloned();
            let style = self.ui_text_style();
            let design = f.client_size_for_theme(
                f.design_size,
                &self.scheme,
                self.theme.as_ref(),
                font.as_ref(),
                style,
            );
            if design != client {
                self.layout_at(form, design);
            }
        }
        self.layout_at(form, client);
        // Widgets that report their size (`on_resize`) hear about the new one.
        let reporting: Vec<WidgetId> = self
            .widgets
            .iter()
            .filter(|(_, entry)| entry.form == form && entry.widget.reports_size())
            .map(|(id, _)| id)
            .collect();
        for id in reporting {
            self.with_widget(id, |widget, cx| widget.after_layout(cx));
        }
    }

    /// Whether a widget (or one of its children) hasn't recorded its parent's design size.
    fn needs_design(&self, id: WidgetId) -> bool {
        self.widgets.get(id).is_some_and(|entry| {
            entry.widget.base().design_parent.is_none()
                || entry.children.iter().any(|child| self.needs_design(*child))
        })
    }

    /// Lays out `form` for a client area of `client` size.
    pub(crate) fn layout_at(&mut self, form: FormId, client: Size) {
        let Some(f) = self.forms.get_mut(form) else {
            return;
        };
        f.laid_out = Some(client);
        f.was_laid_out = true;
        let children = f.children.clone();
        let metrics = self.metrics();
        let font = self.ui_font().cloned();
        let style = self.ui_text_style();
        layout::layout_children(
            &mut self.widgets,
            &children,
            Point::default(),
            client,
            Rect::from_origin_size(Point::default(), client),
            crate::text::TextLayout {
                font: font.as_ref(),
                style,
            },
            &metrics,
            None,
        );
    }

    /// Lays out `form` at its design size (tests).
    #[cfg(test)]
    pub(crate) fn layout(&mut self, form: FormId) {
        let f = &self.forms[form];
        let font = self.ui_font().cloned();
        let style = self.ui_text_style();
        let client = f.client_size_for_theme(
            f.design_size,
            &self.scheme,
            self.theme.as_ref(),
            font.as_ref(),
            style,
        );
        self.layout_at(form, client);
    }

    /// The widget showing `form`'s size grip: a shown one that wants it whose bottom-right
    /// corner is the client area's, in a form that can be resized (VCL's
    /// `ValidateSizeGrip`).
    pub(crate) fn size_grip_widget(
        &self,
        form: FormId,
        client: Size,
        resizable: bool,
    ) -> Option<WidgetId> {
        if !resizable {
            return None;
        }
        self.widgets.iter().find_map(|(id, entry)| {
            (entry.form == form
                && entry.widget.size_grip()
                && entry.rect.right() == client.width
                && entry.rect.bottom() == client.height
                && self.is_shown(id))
            .then_some(id)
        })
    }

    /// Whether the widget and all of its parents are visible.
    pub(crate) fn is_shown(&self, id: WidgetId) -> bool {
        self.ancestry(id).all(|entry| entry.widget.base().visible)
    }

    /// Whether the widget and all of its parents are visible and enabled.
    pub(crate) fn is_usable(&self, id: WidgetId) -> bool {
        self.ancestry(id).all(|entry| {
            let base = entry.widget.base();
            base.visible && base.enabled
        })
    }

    /// Whether the widget can take the keyboard focus now.
    pub(crate) fn can_focus(&self, id: WidgetId) -> bool {
        self.widgets
            .get(id)
            .is_some_and(|entry| entry.widget.focusable())
            && self.is_usable(id)
    }

    /// The widget and its parents, innermost first.
    pub(crate) fn ancestry(&self, id: WidgetId) -> impl Iterator<Item = &WidgetEntry<M>> {
        let mut next = self.widgets.get(id);
        std::iter::from_fn(move || {
            let entry = next?;
            next = entry.parent.and_then(|parent| self.widgets.get(parent));
            Some(entry)
        })
    }

    /// The widget's rectangle clipped by its parents, relative to the form's client area.
    pub(crate) fn visible_rect(&self, id: WidgetId) -> Rect {
        self.ancestry(id)
            .map(|entry| entry.rect)
            .reduce(crate::render::intersect)
            .unwrap_or_default()
    }

    /// Moves `form`'s focus to `id`, telling both widgets.
    pub(crate) fn set_focus(&mut self, form: FormId, id: Option<WidgetId>, reason: FocusReason) {
        let keyboard = reason == FocusReason::Keyboard;
        // Edit boxes select their text unless the focus came from a click (VCL's AutoSelect).
        let select = reason != FocusReason::Mouse;
        let Some(f) = self.forms.get_mut(form) else {
            return;
        };
        let old = f.focus;
        if old == id {
            // Tab or an accelerator onto the focused widget still selects an edit box's
            // text, as the Win32 dialog manager does (DLGC_HASSETSEL).
            if keyboard && let Some(id) = id {
                f.cues.focus = true;
                self.with_widget(id, |widget, cx| widget.focus(true, true, cx));
                self.request_redraw(form);
            }
            return;
        }
        f.focus = id;
        if keyboard {
            f.cues.focus = true;
        }
        if let Some(old) = old {
            self.with_widget(old, |widget, cx| widget.focus(false, false, cx));
        }
        if let Some(new) = id {
            self.with_widget(new, |widget, cx| widget.focus(true, select, cx));
            self.scroll_into_view(form, new);
        }
        self.caret_moved = true;
        self.request_redraw(form);
        // User focus changes notify the form; programmatic sets stay silent unless the
        // form opted in (setters never send messages by default).
        let notify = reason != FocusReason::Program
            || self
                .forms
                .get(form)
                .is_some_and(|f| f.notify_programmatic_focus);
        if notify {
            let message = self
                .forms
                .get(form)
                .and_then(|f| f.on_focus_change.as_ref())
                .map(|make| make(old, id));
            if let Some(message) = message {
                self.queue.push_back(message);
            }
        }
        // A flyout stays open while the keyboard focus is inside it and closes when the
        // focus leaves it for another widget.
        self.sync_dock_flyouts(false);
    }

    /// Scrolls the widget's scroll box parents to show it (VCL's `AutoScrollInView`).
    pub(crate) fn scroll_into_view(&mut self, form: FormId, id: WidgetId) {
        let Some(mut rect) = self.widgets.get(id).map(|e| e.rect) else {
            return;
        };
        let mut parent = self.widgets[id].parent;
        while let Some(p) = parent {
            let entry = &mut self.widgets[p];
            let relative = rect.translate(Point::default() - entry.rect.origin());
            let before = entry.widget.scroll_offset();
            if entry.widget.scroll_into_view(relative) {
                // Later scroll boxes see the widget where it will be.
                rect = rect.translate(before - entry.widget.scroll_offset());
                self.invalidate(form);
            }
            parent = self.widgets[p].parent;
        }
    }

    /// Runs the timers due at `now` (widget timers and the menu's submenu delay). Returns
    /// when the next one is due.
    pub(crate) fn fire_timers(&mut self, now: web_time::Instant) -> Option<web_time::Instant> {
        self.sync_dock_flyouts(false);
        self.fire_tooltip_timers(now);
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        self.fire_native_picker_watch(now);
        let menu = self.menu_timer(now);
        let due: Vec<WidgetId> = self
            .timers
            .iter()
            .filter(|(when, _)| *when <= now)
            .map(|(_, id)| *id)
            .collect();
        self.timers.retain(|(when, _)| *when > now);
        for id in due {
            self.with_widget(id, |widget, cx| widget.timer(cx));
        }
        // The next tick is a full interval from the real time, not from `now` (the harness
        // passes a time far ahead to fire everything once).
        let real_now = self.now();
        for timer in self.app_timers.values_mut() {
            if timer.next <= now {
                self.queue.push_back((timer.message)());
                timer.next = real_now + timer.interval;
            }
        }
        self.next_timer().into_iter().chain(menu).min()
    }

    /// When the next timer is due.
    pub(crate) fn next_timer(&self) -> Option<web_time::Instant> {
        let menu = self.menu.as_ref().and_then(|m| {
            let open = m.pending.map(|(when, ..)| when);
            let close = m.closing.map(|closing| closing.when);
            open.into_iter().chain(close).min()
        });
        #[cfg(all(feature = "native-dialogs", not(target_arch = "wasm32")))]
        let picker_watch = self.native_picker_watch_next();
        #[cfg(not(all(feature = "native-dialogs", not(target_arch = "wasm32"))))]
        let picker_watch: Option<web_time::Instant> = None;
        self.timers
            .iter()
            .map(|(when, _)| *when)
            .chain(menu)
            .chain(self.tooltip_next())
            .chain(self.app_timers.values().map(|timer| timer.next))
            .chain(picker_watch)
            .min()
    }

    /// Tells the hovered widget that the modifier keys changed (Ctrl hover links, for
    /// example), without changing focus or the pointer.
    pub(crate) fn pointer_modifiers_changed(&mut self, modifiers: crate::input::Modifiers) {
        let Some(widget) = self.hovered_widget else {
            return;
        };
        if self.widgets.contains_key(widget) {
            self.with_widget(widget, |widget, cx| widget.modifiers_changed(modifiers, cx));
        }
    }

    /// Sends the form's context-menu message for `point` (client coordinates). Returns
    /// whether the app has a handler; when it doesn't, a widget's own or built-in menu is
    /// used.
    pub(crate) fn context_menu_request(&mut self, form: FormId, point: Point) -> bool {
        let message = self
            .forms
            .get(form)
            .and_then(|f| f.on_context_menu.as_ref())
            .map(|make| make(point));
        match message {
            Some(message) => {
                self.queue.push_back(message);
                true
            }
            None => false,
        }
    }

    /// Opens the context menu of the topmost visible widget of `form` under `point`
    /// (form-client coordinates). Returns whether a widget opened a menu, so an app's
    /// form-level context-menu hook can defer to text boxes, grids and lists.
    pub fn show_widget_context_menu_at(&mut self, form: FormId, point: Point) -> bool {
        fn find<M: Send + 'static>(ui: &Ui<M>, ids: &[WidgetId], point: Point) -> Option<WidgetId> {
            for id in ids.iter().rev() {
                let entry = ui.widgets.get(*id)?;
                let base = entry.widget.base();
                if !base.visible
                    || base.mouse_transparent
                    || !entry.rect.contains(point)
                    || !base.enabled
                {
                    continue;
                }
                let clip = entry
                    .widget
                    .children_clip(entry.rect.size())
                    .translate(entry.rect.origin());
                if clip.contains(point)
                    && let Some(child) = find(ui, &entry.children, point)
                {
                    return Some(child);
                }
                return Some(*id);
            }
            None
        }
        let widget = {
            let Some(form) = self.forms.get(form) else {
                return false;
            };
            find(self, &form.children, point)
        };
        let Some(widget) = widget else {
            return false;
        };
        let Some(origin) = self.widgets.get(widget).map(|entry| entry.rect.origin()) else {
            return false;
        };
        self.show_widget_context_menu(form, widget, point - origin)
    }

    /// Opens the context menu for `widget` at `point` (widget coordinates): the app's menu
    /// set with [`set_widget_context_menu`](Self::set_widget_context_menu) if there is one,
    /// else the widget's own built-in menu. Returns whether a menu opened.
    pub(crate) fn show_widget_context_menu(
        &mut self,
        form: FormId,
        widget: WidgetId,
        point: Point,
    ) -> bool {
        if let Some(menu) = self
            .widgets
            .get(widget)
            .and_then(|entry| entry.context_menu.clone())
        {
            let origin = self.widgets[widget].rect.origin();
            self.open_menu(
                form,
                menu,
                Rect::from_origin_size(origin + point, Size::new(0, 0)),
                crate::popup::Placement::At,
                None,
            );
            return true;
        }
        self.with_widget(widget, |widget, cx| widget.context_menu(point, cx))
            .unwrap_or(false)
    }

    /// Runs `f` on a widget with an event context, then carries out what it asked for.
    pub(crate) fn with_widget<R>(
        &mut self,
        id: WidgetId,
        f: impl FnOnce(&mut dyn Widget<M>, &mut EventCx<'_, M>) -> R,
    ) -> Option<R> {
        let metrics = self.metrics();
        let ui_font = self.ui_font().cloned();
        let ui_style = self.ui_text_style();
        let menu_style = self.menu_text_style();
        let parent = self.widgets.get(id)?.parent;
        let can_scroll_parent = parent.is_some_and(|parent| {
            let mut next = Some(parent);
            while let Some(id) = next {
                let Some(entry) = self.widgets.get(id) else {
                    break;
                };
                if entry.widget.can_scroll() {
                    return true;
                }
                next = entry.parent;
            }
            false
        });
        let mono_font = self.default_mono_font().cloned();
        let entry = self.widgets.get_mut(id)?;
        let (form, parent) = (entry.form, entry.parent);
        let widget_origin = entry.rect.origin();
        let (font, style) = {
            let base = entry.widget.base();
            if let Some(font) = &base.font {
                (Some(font.clone()), base.text_style(ui_style))
            } else if base.monospace && mono_font.is_some() {
                let size = base.font_size.unwrap_or(MONO_POINT_SIZE);
                (
                    mono_font.clone(),
                    base.text_style(crate::text::TextStyle { size, ..ui_style }),
                )
            } else {
                (ui_font.clone(), base.text_style(ui_style))
            }
        };
        let mut cx = EventCx::new(&mut self.queue);
        cx.font = font.as_ref();
        cx.style = style;
        cx.menu_style = menu_style;
        cx.metrics = metrics;
        cx.widget_origin = widget_origin;
        cx.frame = FrameSizes::resolve(&self.scheme, self.theme.as_ref());
        cx.command_bar_style = self.command_bar_style;
        cx.strings = &self.strings;
        cx.locale = &self.locale;
        cx.clipboard_has_text = self.clipboard_has_text;
        cx.wheel_lines = self.wheel_lines;
        cx.vista = self
            .theme
            .as_ref()
            .is_some_and(|theme| theme.name().contains("Vista"));
        cx.can_scroll_parent = can_scroll_parent;
        let result = f(&mut *entry.widget, &mut cx);
        let EventCx {
            redraw,
            copy,
            paste,
            notify,
            popup,
            timer,
            menu,
            widget_menu,
            scroll_parent,
            ..
        } = cx;
        if let Some(request) = popup {
            self.apply_popup_request(id, request);
        }
        if let Some((menu, point)) = menu {
            let origin = self.widgets[id].rect.origin();
            self.popup_menu(form, menu, point + origin);
        }
        if let Some((menu, anchor, placement)) = widget_menu {
            let origin = self.widgets[id].rect.origin();
            self.open_widget_menu(form, id, menu, anchor.translate(origin), placement);
        }
        if let Some(timer) = timer {
            self.timers.retain(|(_, widget)| *widget != id);
            if let Some(delay) = timer {
                self.timers.push((self.now() + delay, id));
            }
        }
        if scroll_parent != Point::default() {
            let mut parent = self.widgets.get(id).and_then(|entry| entry.parent);
            while let Some(p) = parent {
                let (moved, next) = match self.widgets.get_mut(p) {
                    Some(entry) => {
                        let moved = entry.widget.scroll_by(scroll_parent.x, scroll_parent.y);
                        (moved, entry.parent)
                    }
                    None => break,
                };
                if moved {
                    self.invalidate(form);
                    break;
                }
                parent = next;
            }
        }
        if redraw {
            self.request_redraw(form);
            self.caret_moved = true;
        }
        if let Some(copy) = copy {
            self.clipboard_has_text = !copy.is_empty();
            self.clipboard_text = copy.clone();
            self.clipboard_out = Some(copy);
            self.clipboard_has_image = false;
            self.clipboard_image = None;
        }
        if paste {
            self.paste_request = Some(id);
        }
        if let Some(notify) = notify {
            self.notify(id, form, parent, notify);
        }
        Some(result)
    }

    fn notify(&mut self, id: WidgetId, form: FormId, parent: Option<WidgetId>, notify: Notify) {
        match notify {
            Notify::Split {
                delta,
                min,
                snap,
                phase,
            } => {
                use crate::widget::DragPhase;
                if phase == DragPhase::Start {
                    self.drag_canceled = false;
                }
                // Esc ended the drag: ignore the rest of it.
                if self.drag_canceled {
                    self.drag_bar = None;
                    self.request_redraw(form);
                    return;
                }
                match self.split(id, delta, min, snap) {
                    Some((neighbor, size, _, horizontal)) if phase == DragPhase::End => {
                        let bounds = &mut self.widgets[neighbor].widget.base_mut().bounds;
                        if horizontal {
                            bounds.height = size;
                        } else {
                            bounds.width = size;
                        }
                        self.drag_bar = None;
                        self.invalidate(form);
                    }
                    Some((.., bar, _)) => {
                        self.drag_bar = Some((form, bar));
                        self.request_redraw(form);
                    }
                    None => self.drag_bar = None,
                }
            }
            Notify::Layout => self.invalidate(form),
            Notify::DockActivate => {
                // Lay the form out at its current client size before the activation message
                // is delivered, so the handler can focus a widget in the newly active panel.
                let client = self.forms.get(form).and_then(|f| f.laid_out);
                self.invalidate(form);
                if let Some(client) = client {
                    self.ensure_layout(form, client);
                }
            }
            Notify::Dock(event) => self.dock_notify(id, event),
            Notify::DockTitle => self.sync_panel_title(id),
            Notify::Band(event) => self.band_notify(id, event),
            Notify::Mdi(event) => self.mdi_notify(id, event),
            Notify::ModalResult(result) => self.end_modal(form, result),
            Notify::Focus => {
                if self.can_focus(id) {
                    self.set_focus(form, Some(id), FocusReason::Keyboard);
                }
            }
            Notify::Page | Notify::PageFocus | Notify::PageAndControl => {
                let page = crate::layout::sync_pages(&mut self.widgets, id);
                self.invalidate(form);
                self.validate_focus();
                if notify == Notify::PageAndControl && self.can_focus(id) {
                    self.set_focus(form, Some(id), FocusReason::Keyboard);
                } else if notify == Notify::PageFocus
                    && let Some(page) = page
                {
                    // VCL's SelectFirst: the page's first tab stop, else the page control.
                    let first = self.first_tab_stop(form, page).unwrap_or(id);
                    self.set_focus(form, Some(first), FocusReason::Keyboard);
                }
            }
            Notify::RadioChecked => {
                let siblings = match parent {
                    Some(parent) => self.widgets[parent].children.clone(),
                    None => self.forms[form].children.clone(),
                };
                for sibling in siblings.into_iter().filter(|s| *s != id) {
                    if let Some(entry) = self.widgets.get_mut(sibling)
                        && entry.widget.radio_checked() == Some(true)
                    {
                        entry.widget.set_radio_checked(false);
                    }
                }
                self.request_redraw(form);
            }
        }
    }

    /// Routes a band's gripper, overflow and context events to its
    /// [`ToolBand`](crate::ToolBand) parent.
    fn band_notify(&mut self, band: WidgetId, event: crate::widgets::tool_band::BandEvent) {
        let mut current = self.widgets.get(band).and_then(|entry| entry.parent);
        let mut host = None;
        while let Some(id) = current {
            let Some(entry) = self.widgets.get(id) else {
                break;
            };
            if downcast_ref::<M, crate::ToolBand<M>>(&*entry.widget).is_some() {
                host = Some(id);
                break;
            }
            current = entry.parent;
        }
        let Some(host) = host else {
            return;
        };
        let form = self.widgets.get(host).map(|entry| entry.form);
        self.with_widget(host, |widget, cx| {
            if let Some(host) = downcast_mut::<M, crate::ToolBand<M>>(widget) {
                host.band_event(band, event, cx);
            }
        });
        if let Some(form) = form {
            self.request_redraw(form);
        }
    }

    /// Routes a dock panel's caption/tab drag to its [`DockHost`](crate::DockHost),
    /// translating the pointer from the panel to the host's coordinates. A floating panel's
    /// form is not inside the host, so the host is found by ownership and the point crosses
    /// the two windows.
    fn dock_notify(&mut self, panel: WidgetId, event: crate::widgets::dock::DockEvent) {
        let mut current = Some(panel);
        let mut host = None;
        while let Some(id) = current {
            let Some(entry) = self.widgets.get(id) else {
                break;
            };
            if entry.widget.is_dock_host() {
                host = Some(id);
                break;
            }
            current = entry.parent;
        }
        let host_id = host.or_else(|| self.host_owning(panel));
        let Some(host_id) = host_id else {
            return;
        };
        let (Some(host_entry), Some(panel_entry)) =
            (self.widgets.get(host_id), self.widgets.get(panel))
        else {
            return;
        };
        let form = host_entry.form;
        let panel_form = panel_entry.form;
        let host_client = self.form_client_origin(form).unwrap_or_default();
        let panel_client = self.form_client_origin(panel_form).unwrap_or(host_client);
        let point = panel_client - host_client + panel_entry.rect.origin()
            - host_entry.rect.origin()
            + event.point;
        let event = crate::widgets::dock::DockEvent {
            kind: event.kind,
            point,
            clicks: event.clicks,
        };
        self.with_widget(host_id, |widget, cx| {
            if let Some(host) = downcast_mut::<M, crate::DockHost<M>>(widget) {
                host.dock_drag(panel, event, cx);
            }
        });
        self.invalidate(form);
    }

    /// Routes an MDI child's frame or content event to its host.
    fn mdi_notify(&mut self, child: WidgetId, event: crate::widgets::mdi::MdiEvent) {
        let mut current = self.widgets.get(child).and_then(|entry| entry.parent);
        let mut host = None;
        while let Some(id) = current {
            let Some(entry) = self.widgets.get(id) else {
                break;
            };
            if downcast_ref::<M, crate::MdiHost<M>>(&*entry.widget).is_some() {
                host = Some(id);
                break;
            }
            current = entry.parent;
        }
        let Some(host_id) = host else {
            return;
        };
        let form = self.widgets[host_id].form;
        self.with_widget(host_id, |widget, cx| {
            if let Some(host) = downcast_mut::<M, crate::MdiHost<M>>(widget) {
                host.mdi_event(child, event, cx);
            }
        });
        self.invalidate(form);
        self.sync_dock_windows();
    }

    /// Tells a chain of ancestors that a descendant received a pointer press. An MDI child
    /// makes its window active when its content is clicked.
    pub(crate) fn descendant_pointer_down(&mut self, widget: WidgetId) {
        let mut current = self.widgets.get(widget).and_then(|entry| entry.parent);
        let mut dock_panel: Option<WidgetId> = None;
        while let Some(id) = current {
            let parent = self.widgets.get(id).and_then(|entry| entry.parent);
            let (is_mdi, is_dock_panel, is_dock_host) = match self.widgets.get(id) {
                Some(entry) => (
                    entry.widget.is_mdi_child(),
                    downcast_ref::<M, crate::DockPanel>(&*entry.widget).is_some(),
                    entry.widget.is_dock_host(),
                ),
                None => break,
            };
            if is_mdi {
                self.with_widget(id, |widget, cx| widget.descendant_pointer(cx));
            }
            if dock_panel.is_none() && is_dock_panel {
                dock_panel = Some(id);
            }
            if is_dock_host {
                if let Some(panel) = dock_panel {
                    self.with_widget(id, |widget, cx| {
                        if let Some(host) = downcast_mut::<M, crate::DockHost<M>>(widget) {
                            host.activate_document_on_click(panel, cx);
                        }
                    });
                }
                break;
            }
            current = parent;
        }
    }

    /// For a splitter dragged `delta` pixels: the widget it resizes, that widget's new size,
    /// where the splitter goes and whether it is horizontal (VCL's `TSplitter`: the
    /// neighbor with the same alignment touching it, kept at least `min` or, with `snap`,
    /// collapsed to nothing below that, leaving at least `min` to the client-aligned one).
    fn split(
        &self,
        id: WidgetId,
        delta: i32,
        min: i32,
        snap: bool,
    ) -> Option<(WidgetId, i32, Rect, bool)> {
        let entry = self.widgets.get(id)?;
        let align = entry.widget.base().align;
        let r = entry.rect;
        let siblings = match entry.parent {
            Some(parent) => &self.widgets.get(parent)?.children,
            None => &self.forms.get(entry.form)?.children,
        };
        let shown = |s: &WidgetId| {
            *s != id
                && self
                    .widgets
                    .get(*s)
                    .is_some_and(|e| e.widget.base().visible)
        };
        let neighbor = siblings.iter().copied().filter(shown).find(|s| {
            let e = &self.widgets[*s];
            e.widget.base().align == align
                && match align {
                    Align::Left => e.rect.right() == r.x,
                    Align::Right => e.rect.x == r.right(),
                    Align::Top => e.rect.bottom() == r.y,
                    Align::Bottom => e.rect.y == r.bottom(),
                    _ => false,
                }
        })?;
        let horizontal = matches!(align, Align::Top | Align::Bottom);
        let along = |rect: Rect| if horizontal { rect.height } else { rect.width };
        let current = along(self.widgets[neighbor].rect);
        let room = siblings
            .iter()
            .filter(|s| shown(s) && self.widgets[**s].widget.base().align == Align::Client)
            .map(|s| along(self.widgets[*s].rect))
            .max()
            .unwrap_or(i32::MAX / 4);
        let sign = if matches!(align, Align::Left | Align::Top) {
            1
        } else {
            -1
        };
        let wanted = current + sign * delta;
        let size = if snap && wanted < min {
            0
        } else {
            wanted.clamp(min, (current + room - min).max(min))
        };
        let moved = sign * (size - current);
        let bar = if horizontal {
            r.translate(Point::new(0, moved))
        } else {
            r.translate(Point::new(moved, 0))
        };
        Some((neighbor, size, bar, horizontal))
    }

    /// Carries out what the app's changes to widgets require of related widgets, such as
    /// unchecking the siblings of a radio button it checked.
    pub(crate) fn process_notifies(&mut self) {
        if self.redraw.is_empty() && !self.dirty {
            return;
        }
        let ids: Vec<WidgetId> = self.widgets.keys().collect();
        for id in ids {
            let Some(entry) = self.widgets.get_mut(id) else {
                continue;
            };
            if let Some(notify) = entry.widget.take_notify() {
                let (form, parent) = (entry.form, entry.parent);
                self.notify(id, form, parent, notify);
            }
        }
    }

    /// Focuses the first tab stop of each new form, as a Win32 dialog does when it opens.
    pub(crate) fn initial_focus(&mut self) {
        let new: Vec<FormId> = self
            .forms
            .iter()
            .filter(|(_, form)| !form.focus_initialized)
            .map(|(id, _)| id)
            .collect();
        for form in new {
            self.forms[form].focus_initialized = true;
            if self.forms[form].focus.is_none() {
                let first = self.next_tab_stop(form, None, false);
                self.set_focus(form, first, FocusReason::Program);
            }
        }
    }

    /// Drops the focus from widgets that can no longer take it (hidden, disabled, removed).
    pub(crate) fn validate_focus(&mut self) {
        let stale: Vec<FormId> = self
            .forms
            .iter()
            .filter(|(_, form)| form.focus.is_some_and(|id| !self.can_focus(id)))
            .map(|(id, _)| id)
            .collect();
        for form in stale {
            self.set_focus(form, None, FocusReason::Program);
        }
    }

    /// Whether the cues are drawn in `form`.
    pub(crate) fn cues(&self, form: FormId) -> Cues {
        match self.keyboard_cues {
            KeyboardCues::Always => Cues {
                accel: true,
                focus: true,
            },
            KeyboardCues::WhenUsed => self.forms.get(form).map(|f| f.cues).unwrap_or_default(),
        }
    }

    /// Hides the focus rectangles and accelerators after the mouse is used in `form`
    /// (`WM_UPDATEUISTATE` with `UISF_HIDEFOCUS` and `UISF_HIDEACCEL`, Windows 2000 and
    /// later). They come back with the next Tab, arrow key or Alt.
    pub(crate) fn hide_focus_cues(&mut self, form: FormId) {
        let Some(f) = self.forms.get_mut(form) else {
            return;
        };
        if f.cues != Cues::default() {
            f.cues = Cues::default();
            self.request_redraw(form);
        }
    }
}

/// Configures a form created by [`Ui::form`].
pub struct FormBuilder<'a, M> {
    ui: &'a mut Ui<M>,
    id: FormId,
}

impl<M: Send + 'static> FormBuilder<'_, M> {
    fn form(&mut self) -> &mut Form<M> {
        &mut self.ui.forms[self.id]
    }

    /// The text in the form's caption bar.
    #[doc(alias = "title")]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.form().caption = caption.into();
        self
    }

    /// The form's caption icon, drawn into the system-menu cell at the caption's left edge
    /// (16×16; pass 16×16 art to draw it 1:1). bevel ships no application icons, so the app
    /// supplies original art. Clicking the cell opens the window system menu;
    /// double-clicking closes the window. On native windows this art is also the OS window
    /// icon (taskbar and Alt+Tab) when no [`taskbar_icon`](Self::taskbar_icon) is set,
    /// doubled to 32×32 if it is smaller than that. Tool and dialog frames show no icon,
    /// as Win32's do.
    pub fn icon(mut self, icon: Image) -> Self {
        self.form().icon = Some(icon);
        self
    }

    /// The picture given to the OS as the taskbar and Alt+Tab icon, at its own size and
    /// unscaled. On Windows this is the large (`ICON_BIG`) icon, which takes up to 256×256;
    /// X11's `_NET_WM_ICON` and Wayland's `xdg-toplevel-icon` have one window icon, so they
    /// receive this picture instead of the caption fallback and scale it. Without this, the
    /// caption [`icon`](Self::icon) is the OS icon as before (art under 32 px doubled). It
    /// does not change the 16×16 picture drawn in the caption.
    pub fn taskbar_icon(mut self, icon: Image) -> Self {
        self.form().taskbar_icon = Some(icon);
        self
    }

    /// The form's outer size in logical pixels, including its frame (like VCL's
    /// `Width`/`Height`). Widgets' anchors keep their distances from the edges of this size.
    pub fn size(mut self, width: i32, height: i32) -> Self {
        let size = Size::new(width, height);
        let form = self.form();
        form.bounds = Rect::from_origin_size(form.bounds.origin(), size);
        form.design_size = size;
        form.laid_out = None;
        // The widgets were added for this size: forget the old reference.
        for entry in self.ui.widgets.values_mut() {
            if entry.form == self.id {
                entry.widget.base_mut().design_parent = None;
            }
        }
        self
    }

    /// Sets the outer size so the client area (where widget bounds live) is
    /// `width × height`, following the active theme's frame and caption sizes. Unlike
    /// [`size`](Self::size), this keeps fixed-layout dialogs inside the window at any font
    /// or theme.
    pub fn client_size(self, width: i32, height: i32) -> Self {
        let (outer_w, outer_h) = self.ui.outer_size_for_client(self.id, width, height);
        self.size(outer_w, outer_h)
    }

    /// Adds a widget to the form. Its bounds are relative to the form's client area.
    pub fn add<W: Widget<M>>(&mut self, widget: W) -> Handle<W> {
        self.ui.add(self.id, widget)
    }

    /// Adds a widget to a container widget in this form, such as a
    /// [`Panel`](crate::widgets::Panel). Its bounds are relative to the container.
    pub fn add_to<W: Widget<M>>(&mut self, parent: impl Into<Parent>, widget: W) -> Handle<W> {
        self.ui.add(parent, widget)
    }

    /// Sends a message when the user asks for a context menu: a right click in the client
    /// area, the context-menu key or Shift+F10. The point is in client coordinates (for the
    /// keys, the middle of the focused widget). Show one with [`Ui::popup_menu`].
    pub fn on_context_menu(self, message: impl Fn(Point) -> M + 'static) -> Self {
        self.ui.forms[self.id].on_context_menu = Some(Box::new(message));
        self
    }

    /// Sends a message for keys none of the form's controls took: the accelerators a tool
    /// window needs even while one of its panes holds the focus (a debugger's F7 and F8).
    /// Menu shortcuts run first; this handler runs only when they decline the key. It also
    /// receives key releases, so the handler should check `KeyEvent::pressed` if it cares.
    ///
    /// With [`accelerators_first`](Self::accelerators_first) enabled, this handler and the
    /// form's menu shortcuts run before a focused text control's keys as well.
    pub fn on_key(self, handler: impl Fn(&KeyEvent) -> Option<M> + 'static) -> Self {
        self.ui.forms[self.id].on_key = Some(Box::new(handler));
        self
    }

    /// Runs `handler` before menu shortcuts, the focused widget and [`on_key`](Self::on_key).
    /// Use this for an app-wide key that must depend on the current focus (for example
    /// Ctrl+Enter only inside one dock panel).
    pub fn on_key_first(self, handler: impl Fn(&KeyEvent) -> Option<M> + 'static) -> Self {
        self.ui.forms[self.id].on_key_first = Some(Box::new(handler));
        self
    }

    /// Runs the form's menu shortcuts and [`on_key`](Self::on_key) handler before a focused
    /// text control's keys, like Win32's `TranslateAccelerator` running before the control
    /// gets the key. Off by default: text controls keep their editing keys first.
    ///
    /// The text controls' local clipboard and select-all shortcuts (`Ctrl/Cmd+A`, `C`, `X`,
    /// `V`, Shift+Delete, Ctrl+Insert and Shift+Insert) and plain typing always stay with
    /// the focused control. Undo and redo (`Ctrl/Cmd+Z`, `Ctrl+Y`) go to the menu shortcut
    /// or `on_key` when one matches, so a focused [`Edit`](crate::Edit) or
    /// [`Memo`](crate::Memo) can drive a document's undo stack; when no accelerator matches,
    /// the control's own undo still runs.
    pub fn accelerators_first(mut self, enabled: bool) -> Self {
        self.form().accelerators_first = enabled;
        self
    }

    /// Sends `message(old, new)` when the user moves the focus within this form: Tab,
    /// Shift+Tab, a click on a focusable widget, an arrow key or an accelerator. `old` is
    /// `None` when nothing had the focus. Programmatic [`Ui::focus`] and a form's initial
    /// focus stay silent, like every programmatic setter; read [`Ui::focused`] to show help
    /// for the field that starts focused.
    pub fn on_focus_change(
        self,
        message: impl Fn(Option<WidgetId>, Option<WidgetId>) -> M + 'static,
    ) -> Self {
        self.ui.forms[self.id].on_focus_change = Some(Box::new(message));
        self
    }

    /// Also sends the [`on_focus_change`](Self::on_focus_change) message when the app
    /// changes focus programmatically (default off, keeping programmatic setters silent).
    pub fn notify_programmatic_focus(self, notify: bool) -> Self {
        self.ui.forms[self.id].notify_programmatic_focus = notify;
        self
    }

    /// Sends `message(forward)` when the mouse Back (`false`) or Forward (`true`) side
    /// button is pressed over the form's client area. When set, it takes precedence over
    /// a Canvas/Viewport's own button events.
    pub fn on_nav_button(self, message: impl Fn(bool) -> M + 'static) -> Self {
        self.ui.forms[self.id].on_nav_button = Some(Box::new(message));
        self
    }

    /// Sends a message when Caps Lock, Num Lock or Scroll Lock changes from user input (a
    /// lock-key press, or the browser reporting its state). The form starts with
    /// [`Ui::lock_keys`]; read the current value again there.
    pub fn on_lock_keys(self, handler: impl Fn(LockKeys) -> M + 'static) -> Self {
        self.ui.forms[self.id].on_lock_keys = Some(Box::new(handler));
        self
    }

    /// Gives the form a menu bar.
    pub fn menu(self, menu: crate::menu::Menu<M>) -> Self {
        self.ui.forms[self.id].menu = Some(menu);
        self
    }

    /// Draws a 16×16 icon at the left end of the menu bar, before the first title (Win32's
    /// maximized MDI child system-menu icon).
    pub fn menu_bar_icon(self, icon: Image) -> Self {
        self.ui.forms[self.id].menu_bar_icon = Some(icon);
        self
    }

    /// Puts small caption buttons at the right end of the menu bar (Win32's minimize,
    /// restore and close for a maximized MDI child).
    pub fn menu_bar_buttons(self, buttons: Vec<crate::menu::MenuBarButton<M>>) -> Self {
        self.ui.forms[self.id].menu_bar_buttons = buttons;
        self
    }

    /// The form's outer rectangle (position and size) in logical pixels. The rectangle
    /// API; [`position`](Self::position) and [`size`](Self::size) are shorthands for its
    /// two halves.
    pub fn bounds(mut self, x: i32, y: i32, width: i32, height: i32) -> Self {
        let size = Size::new(width, height);
        let bounds = Rect::from_origin_size(Point::new(x, y), size);
        let form = self.form();
        form.bounds = bounds;
        form.design_size = size;
        form.positioned = true;
        form.laid_out = None;
        for entry in self.ui.widgets.values_mut() {
            if entry.form == self.id {
                entry.widget.base_mut().design_parent = None;
            }
        }
        self
    }

    /// The form's position in logical pixels. Without one, the platform places it.
    pub fn position(mut self, x: i32, y: i32) -> Self {
        let form = self.form();
        form.bounds = Rect::from_origin_size(Point::new(x, y), form.bounds.size());
        form.positioned = true;
        self
    }

    /// Sends `message` when the user asks to close the form (close button, Alt+F4, ...), instead
    /// of closing it. Call [`Ui::close`] from `update` to actually close it.
    pub fn on_close(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.form().on_close = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when the user asks to close the form.
    pub fn on_close_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.form().on_close = Some(Box::new(message));
        self
    }

    /// Shows a help button left of the close button on a dialog frame. Clicking it does
    /// nothing yet; the art and hit test are in place for a help handler in a later item.
    pub fn help(mut self, show: bool) -> Self {
        self.form().show_help = show;
        self
    }

    /// Overrides a dialog frame's caption buttons, for a form that mirrors a designed
    /// dialog's `DS_MODALFRAME` style bits. No system menu hides the close button too.
    pub fn caption_buttons(
        mut self,
        system_menu: bool,
        minimize: bool,
        maximize: bool,
        context_help: bool,
    ) -> Self {
        self.form().caption_buttons = Some(crate::frame::CaptionButtons {
            system_menu,
            minimize,
            maximize,
            context_help,
        });
        self
    }

    /// The form's frame: resizable (the default) or a fixed dialog frame.
    pub fn border(mut self, border: crate::frame::BorderStyle) -> Self {
        self.form().border = border;
        self
    }

    /// Makes the form open maximized (VCL's `WindowState = wsMaximized`), covering its
    /// monitor's work area. On the headless and virtual desktops it fills the desktop.
    pub fn maximized(mut self) -> Self {
        self.form().state = crate::frame::WindowState::Maximized;
        self
    }

    /// Makes the form modal to `owner` (VCL's `ShowModal`): the owner takes no input until
    /// this form closes, and clicking it brings this one forward. Closing the owner closes
    /// this form too. Buttons with a [`Button::modal_result`](crate::widgets::Button::modal_result)
    /// close it; see [`FormBuilder::on_result`].
    pub fn modal(mut self, owner: FormId) -> Self {
        if owner != self.id {
            // A dialog opened from the keyboard shows the cues its owner shows.
            let cues = self.ui.forms.get(owner).map(|f| f.cues).unwrap_or_default();
            self.form().owner = Some(owner);
            self.form().cues = cues;
            // The owner's menus and dropdowns close.
            self.ui.end_menu();
            self.ui.close_all_popups();
        }
        self
    }

    /// Opens the form centered on the screen (VCL's `poScreenCenter`).
    pub fn centered(mut self) -> Self {
        self.form().centered = true;
        self
    }

    /// Sends `message(result)` when a modal form closes: the modal result of the button
    /// that closed it, or [`ModalResult::Cancel`](crate::ModalResult::Cancel) for the close
    /// button, Alt+F4 or a cancel button.
    pub fn on_result(
        mut self,
        message: impl Fn(crate::dialog::ModalResult) -> M + 'static,
    ) -> Self {
        self.form().on_result = Some(Box::new(message));
        self
    }

    /// The UI, for example to focus a widget while building the form.
    pub fn ui(&mut self) -> &mut Ui<M> {
        self.ui
    }

    /// The new form's id.
    pub fn id(&self) -> FormId {
        self.id
    }
}

impl<M: Send + 'static, W: Widget<M>> Index<Handle<W>> for Ui<M> {
    type Output = W;

    /// # Panics
    ///
    /// If the widget was removed; use [`Ui::get`] for handles that may be stale.
    fn index(&self, handle: Handle<W>) -> &W {
        self.widgets
            .get(handle.id)
            .and_then(|entry| downcast_ref(&*entry.widget))
            .expect("the widget was removed")
    }
}

impl<M: Send + 'static, W: Widget<M>> IndexMut<Handle<W>> for Ui<M> {
    /// Gives mutable access to a widget, and repaints and lays out its window.
    ///
    /// # Panics
    ///
    /// If the widget was removed; use [`Ui::get`] for handles that may be stale.
    fn index_mut(&mut self, handle: Handle<W>) -> &mut W {
        self.get(handle).expect("the widget was removed")
    }
}

/// Delivers messages to the app's `update` from any thread. Created by [`Ui::sender`].
pub struct Sender<M> {
    inbox: Arc<Mutex<VecDeque<M>>>,
    proxy: Option<EventLoopProxy>,
}

impl<M> Clone for Sender<M> {
    fn clone(&self) -> Self {
        Self {
            inbox: self.inbox.clone(),
            proxy: self.proxy.clone(),
        }
    }
}

impl<M> Sender<M> {
    pub(crate) fn new(inbox: Arc<Mutex<VecDeque<M>>>, proxy: Option<EventLoopProxy>) -> Self {
        Self { inbox, proxy }
    }

    /// Queues `message` and wakes the UI thread.
    pub fn send(&self, message: M) {
        self.inbox
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push_back(message);
        if let Some(proxy) = &self.proxy {
            proxy.wake_up();
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[cfg(not(feature = "bundled-fonts"))]
    #[test]
    fn a_missing_theme_font_falls_back_and_warns_once() {
        let mut ui = Ui::<()>::new(None);
        // Classic's three roles all name the same family, so it warns once for that family.
        ui.set_theme(Theme::classic());
        assert_eq!(ui.missing_font_warning_count(), 1);
        assert!(ui.font_for(crate::TextRole::Ui).is_none());
        ui.set_font(crate::text::tiny_font());
        // The warning was already recorded; supplying the font does not log again.
        ui.set_theme_font("MS Sans Serif", crate::text::tiny_font());
        assert_eq!(ui.missing_font_warning_count(), 1);
        assert!(ui.font_for(crate::TextRole::Ui).is_some());
        ui.set_theme(Theme::classic());
        assert_eq!(ui.missing_font_warning_count(), 1);
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn bundled_fonts_fill_every_role_and_follow_theme_switches() {
        use crate::TextRole;

        let mut ui = Ui::<()>::new(None);
        assert_eq!(
            ui.font_for(TextRole::Ui).unwrap().name(),
            "bevel Classic Sans"
        );
        assert_eq!(
            ui.font_for(TextRole::Menu).unwrap().name(),
            "bevel Classic Sans"
        );
        assert_eq!(
            ui.font_for(TextRole::Caption).unwrap().name(),
            "bevel Classic Sans"
        );
        assert_eq!(ui.default_mono_font().unwrap().name(), "bevel Mono");
        assert_eq!(ui.font().unwrap().name(), "bevel Classic Sans");
        ui.set_theme(Theme::classic());
        assert_eq!(
            ui.font_for(TextRole::Ui).unwrap().name(),
            "bevel Classic Sans"
        );
        assert_eq!(ui.missing_font_warning_count(), 0);

        #[cfg(feature = "theme-xp")]
        {
            ui.set_theme(Theme::try_xp().expect("the embedded XP theme loads"));
            assert_eq!(
                ui.font_for(TextRole::Ui).unwrap().name(),
                "bevel Classic Sans",
                "XP's MS Sans Serif UI role uses the free Classic face"
            );
            assert_eq!(ui.font_for(TextRole::Menu).unwrap().name(), "bevel XP Sans");
            assert_eq!(
                ui.font_for(TextRole::Caption).unwrap().name(),
                "bevel Caption Sans"
            );
            assert_eq!(ui.default_mono_font().unwrap().name(), "bevel Mono");
            assert_eq!(ui.missing_font_warning_count(), 0);
        }

        #[cfg(feature = "theme-vista")]
        {
            ui.set_theme(Theme::try_vista().expect("the embedded Vista theme loads"));
            assert_eq!(
                ui.font_for(TextRole::Ui).unwrap().name(),
                "bevel Vista UI Sans"
            );
            assert_eq!(ui.font_for(TextRole::Menu).unwrap().name(), "bevel UI Sans");
            assert_eq!(
                ui.font_for(TextRole::Caption).unwrap().name(),
                "bevel UI Sans"
            );
            assert_eq!(ui.default_mono_font().unwrap().name(), "bevel Mono Smooth");
            assert_eq!(ui.missing_font_warning_count(), 0);
        }

        // A runtime switch back to Classic selects the Classic faces again.
        ui.set_theme(Theme::classic());
        assert_eq!(
            ui.font_for(TextRole::Ui).unwrap().name(),
            "bevel Classic Sans"
        );
        assert_eq!(
            ui.font_for(TextRole::Caption).unwrap().name(),
            "bevel Classic Sans"
        );
        assert_eq!(ui.default_mono_font().unwrap().name(), "bevel Mono");
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn bundled_faces_are_listed_for_a_font_chooser_until_the_app_sets_fonts() {
        let mut ui = Ui::<()>::new(None);
        let names: Vec<String> = ui
            .font_families()
            .into_iter()
            .map(|family| family.name)
            .collect();
        assert!(names.iter().any(|name| name == "bevel Classic Sans"));
        assert!(names.iter().any(|name| name == "bevel Mono"));
        #[cfg(feature = "theme-xp")]
        {
            assert!(names.iter().any(|name| name == "bevel XP Sans"));
            assert!(names.iter().any(|name| name == "bevel Caption Sans"));
        }
        #[cfg(feature = "theme-vista")]
        {
            assert!(names.iter().any(|name| name == "bevel Vista UI Sans"));
            assert!(names.iter().any(|name| name == "bevel UI Sans"));
            assert!(names.iter().any(|name| name == "bevel Mono Smooth"));
        }

        ui.set_font(crate::text::tiny_font());
        let names: Vec<String> = ui
            .font_families()
            .into_iter()
            .map(|family| family.name)
            .collect();
        assert_eq!(
            names,
            ["Tiny"],
            "an app font keeps the chooser to app faces"
        );
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn bundled_mono_is_opt_in_for_a_memo_until_the_app_sets_a_font() {
        use crate::widget::Base;

        let ui_default = Ui::<()>::new(None);
        let plain = Base::default();
        let (font, size) = ui_default.widget_font(&plain);
        assert!(font.is_none(), "a plain memo uses the UI face");
        assert_eq!(size, None);

        let base = Base {
            monospace: true,
            ..Base::default()
        };
        let mut ui = Ui::<()>::new(None);
        let (font, size) = ui.widget_font(&base);
        assert_eq!(font.unwrap().name(), "bevel Mono");
        assert_eq!(size, Some(crate::app::MONO_POINT_SIZE));

        let own = Base {
            font: Some(crate::text::tiny_font()),
            font_size: Some(9),
            ..base.clone()
        };
        let (font, size) = ui.widget_font(&own);
        assert_eq!(font.unwrap().name(), "Tiny");
        assert_eq!(size, Some(9), "an explicit widget font wins over monospace");

        ui.set_font(crate::text::tiny_font());
        let (font, size) = ui.widget_font(&base);
        assert!(font.is_none(), "an app font keeps the UI inheritance");
        assert_eq!(size, None);
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn an_app_font_keeps_the_historical_fallback_behaviour() {
        use crate::TextRole;

        let mut ui = Ui::<()>::new(None);
        ui.set_font(crate::text::tiny_font());
        assert_eq!(ui.font_for(TextRole::Ui).unwrap().name(), "Tiny");
        assert!(
            ui.default_mono_font().is_none(),
            "no bundled mono for app fonts"
        );
        ui.set_theme(Theme::classic());
        assert_eq!(ui.font_for(TextRole::Ui).unwrap().name(), "Tiny");
        assert_eq!(ui.missing_font_warning_count(), 1);
    }

    struct DefaultAppId;
    impl Application for DefaultAppId {
        type Message = ();
        fn init(_ui: &mut Ui<()>) -> Self {
            DefaultAppId
        }
        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
    }

    struct NamedApp;
    impl Application for NamedApp {
        type Message = ();
        fn init(_ui: &mut Ui<()>) -> Self {
            NamedApp
        }
        fn update(&mut self, _message: (), _ui: &mut Ui<()>) {}
        fn app_id() -> Option<&'static str> {
            Some("named-app")
        }
    }

    #[test]
    fn application_app_id_defaults_to_none_and_can_be_set() {
        assert_eq!(DefaultAppId::app_id(), None);
        assert_eq!(NamedApp::app_id(), Some("named-app"));
    }

    #[test]
    fn classic_text_styles_are_the_same_eight_point_face() {
        let ui = Ui::<()>::new(None);
        assert_eq!(ui.text_style(crate::TextRole::Ui).size, 8);
        assert!(!ui.text_style(crate::TextRole::Ui).bold);
        assert!(ui.text_style(crate::TextRole::Caption).bold);
    }

    #[test]
    fn ownership_bookkeeping_closes_children_first_and_reparents_reopened_forms() {
        let mut ui = Ui::<()>::new(None);
        let main = ui.form().caption("Main").id();
        let dialog = ui.form().caption("Dialog").modal(main).id();
        let nested = ui.form().caption("Nested").modal(dialog).id();
        assert_eq!(ui.form_parent(dialog), Some(main));
        assert_eq!(ui.form_parent(nested), Some(dialog));
        assert_eq!(ui.form_children(main), vec![dialog]);
        assert_eq!(ui.form_children(dialog), vec![nested]);

        // Closing an owner closes its nested modals; removal takes children before owners.
        ui.close(dialog);
        let closed: Vec<FormId> = ui.remove_closed().into_iter().map(|(id, _)| id).collect();
        assert_eq!(closed, vec![nested, dialog]);
        assert!(ui.form_caption(dialog).is_none());
        assert!(ui.form_caption(nested).is_none());
        assert_eq!(ui.form_children(main), Vec::<FormId>::new());

        // Reopening a dialog under the same owner gives fresh ownership with no stale link.
        let reopened = ui.form().caption("Dialog").modal(main).id();
        assert_ne!(reopened, dialog);
        assert_eq!(ui.form_parent(reopened), Some(main));
        assert_eq!(ui.form_children(main), vec![reopened]);
    }

    #[test]
    fn a_default_font_that_is_the_theme_family_is_not_a_warning() {
        // Classic's roles name "MS Sans Serif"; an app whose fallback face is that same
        // family is using the requested face, not a fallback, so switching to Classic must
        // not log "no font supplied".
        const CLASSIC: &[u8] = include_bytes!("../../../assets/fonts/wine-ms-sans-serif.bvf");
        let mut ui = Ui::<()>::new(None);
        ui.set_font(Font::from_bytes(CLASSIC).expect("the Classic strike"));
        assert_eq!(ui.missing_font_warning_count(), 0);
        ui.set_theme(Theme::classic());
        assert_eq!(ui.missing_font_warning_count(), 0);
        assert!(ui.font_for(crate::TextRole::Ui).is_some());
    }
}
