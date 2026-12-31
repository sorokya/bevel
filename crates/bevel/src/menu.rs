//! Menus: a form's menu bar and popup (context) menus.
//!
//! Menus are plain data the app builds ([`Menu`], [`MenuItem`]) and hands to the UI with
//! [`FormBuilder::menu`](crate::FormBuilder::menu), [`Ui::set_menu`] or [`Ui::popup_menu`].
//! While a menu is open the UI runs Win32's menu loop: it tracks the pointer, opens submenus
//! after a short hover, and takes the keyboard (arrows, letters, Enter, Esc) away from the
//! form until the menu closes. Choosing an item sends its message.

use std::{fmt, rc::Rc, time::Duration};

use web_time::Instant;

use crate::{
    app::{FormId, Ui},
    color::Color,
    command_bar::{self, FlatColors, flat_colors},
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent, Modifiers},
    paint::PaintCx,
    popup::{Placement, PopupId, PopupOwner},
    text::{self, Font, TextStyle, mnemonic_char, parse_mnemonic},
    theme::ThemeMetrics,
    theme::classic::{Edge, Scheme, frame_rect},
    widget::WidgetId,
};

/// How long the pointer rests on an item with a submenu before it opens
/// (`SPI_GETMENUSHOWDELAY`'s default).
pub(crate) const SUBMENU_DELAY: Duration = Duration::from_millis(400);

/// A list of menu items: a form's menu bar, a submenu, or a popup menu.
pub struct Menu<M> {
    pub(crate) items: Vec<MenuItem<M>>,
}

/// A small caption button at the right end of a form's menu bar (Win32 draws an MDI
/// child's minimize, restore and close there while the child is maximized).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuBarButtonKind {
    /// Minimize the MDI child.
    Minimize,
    /// Maximize the MDI child.
    Maximize,
    /// Restore the MDI child to its previous size.
    Restore,
    /// Close the MDI child.
    Close,
}

/// [`MenuBarButtonKind`] with the message choosing it sends.
pub struct MenuBarButton<M> {
    pub(crate) kind: MenuBarButtonKind,
    pub(crate) message: Box<dyn Fn() -> M>,
}

impl<M> MenuBarButton<M> {
    /// A button of `kind` that sends `message` when clicked.
    pub fn new(kind: MenuBarButtonKind, message: M) -> Self
    where
        M: Clone + 'static,
    {
        Self {
            kind,
            message: Box::new(move || message.clone()),
        }
    }

    /// A button of `kind` that sends the message `message()` computes when clicked.
    pub fn new_with(kind: MenuBarButtonKind, message: impl Fn() -> M + 'static) -> Self {
        Self {
            kind,
            message: Box::new(message),
        }
    }

    /// What the button does.
    pub fn kind(&self) -> MenuBarButtonKind {
        self.kind
    }

    pub(crate) fn message(&self) -> M {
        (self.message)()
    }
}

/// The menu bar cell that holds a 16×16 icon: two pixels of padding either side.
pub(crate) const MENU_ICON_CELL: i32 = 20;
/// A menu-bar caption button's size and the gap before the next one.
pub(crate) const MENU_BUTTON: i32 = 16;
const MENU_BUTTON_GAP: i32 = 1;
const MENU_BUTTON_PAD: i32 = 2;

/// How much room the menu bar's caption buttons take at its right end.
pub(crate) fn menu_bar_buttons_width(count: usize) -> i32 {
    if count == 0 {
        return 0;
    }
    count as i32 * MENU_BUTTON + (count as i32 - 1) * MENU_BUTTON_GAP + MENU_BUTTON_PAD
}

/// The rectangles of `count` menu-bar caption buttons at the bar's right end, relative to
/// the bar.
pub(crate) fn bar_button_rects(bar: Rect, count: usize) -> Vec<Rect> {
    let height = (bar.height - 2).clamp(10, MENU_BUTTON);
    let mut right = bar.right() - MENU_BUTTON_PAD;
    let mut rects = Vec::with_capacity(count);
    for _ in 0..count {
        rects.push(Rect::new(
            right - MENU_BUTTON,
            bar.y + (bar.height - height) / 2,
            MENU_BUTTON,
            height,
        ));
        right -= MENU_BUTTON + MENU_BUTTON_GAP;
    }
    rects.reverse();
    rects
}

impl<M> Clone for Menu<M> {
    fn clone(&self) -> Self {
        Self {
            items: self.items.clone(),
        }
    }
}

impl<M> Clone for MenuItem<M> {
    fn clone(&self) -> Self {
        Self {
            caption: self.caption.clone(),
            shortcut: self.shortcut,
            checked: self.checked,
            radio: self.radio,
            enabled: self.enabled,
            default: self.default,
            image: self.image,
            action: match &self.action {
                Action::None => Action::None,
                Action::Message(message) => Action::Message(message.clone()),
                Action::Command(command) => Action::Command(*command),
                Action::System(item) => Action::System(*item),
                Action::Submenu(menu) => Action::Submenu(menu.clone()),
                Action::Separator => Action::Separator,
            },
        }
    }
}

impl<M> Default for Menu<M> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

/// A separator item for widget menus that assemble their item lists.
pub(crate) fn separator_item<M>() -> MenuItem<M> {
    MenuItem {
        action: Action::Separator,
        ..MenuItem::new("")
    }
}

impl<M> Menu<M> {
    /// An empty menu.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an item.
    pub fn item(mut self, item: MenuItem<M>) -> Self {
        self.items.push(item);
        self
    }

    /// Adds a separator line.
    pub fn separator(mut self) -> Self {
        self.items.push(separator_item());
        self
    }

    /// Adds an item that opens `menu`.
    pub fn submenu(mut self, caption: impl Into<String>, menu: Menu<M>) -> Self {
        self.items.push(MenuItem {
            action: Action::Submenu(menu),
            ..MenuItem::new(caption)
        });
        self
    }

    /// The menu's items, in display order.
    pub fn items(&self) -> &[MenuItem<M>] {
        &self.items
    }

    /// The menu's items, to change in place.
    pub fn items_mut(&mut self) -> &mut [MenuItem<M>] {
        &mut self.items
    }

    /// Finds the item with a `shortcut`, in this menu or its submenus. Disabled items and
    /// items in disabled submenus don't count.
    pub(crate) fn find_shortcut(&self, shortcut: Shortcut) -> Option<&MenuItem<M>> {
        for item in self.items.iter().filter(|item| item.enabled) {
            if item.shortcut == Some(shortcut) && matches!(item.action, Action::Message(_)) {
                return Some(item);
            }
            if let Action::Submenu(menu) = &item.action
                && let Some(found) = menu.find_shortcut(shortcut)
            {
                return Some(found);
            }
        }
        None
    }
}

pub(crate) enum Action<M> {
    None,
    Message(Rc<dyn Fn() -> M>),
    /// A command reported to the widget that opened the menu.
    Command(u64),
    /// A window command from the built-in system menu. The platform layer carries it out on
    /// the form that owns the menu.
    System(crate::frame::SystemMenuItem),
    Submenu(Menu<M>),
    Separator,
}

/// One entry of a [`Menu`] (VCL `TMenuItem`).
pub struct MenuItem<M> {
    pub(crate) caption: String,
    pub(crate) shortcut: Option<Shortcut>,
    pub(crate) checked: bool,
    pub(crate) radio: bool,
    pub(crate) enabled: bool,
    pub(crate) default: bool,
    /// An index in the app's shared menu image list ([`Ui::set_menu_images`]).
    pub(crate) image: Option<usize>,
    pub(crate) action: Action<M>,
}

impl<M> MenuItem<M> {
    /// An item with a caption; `&` marks its accelerator letter.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            shortcut: None,
            checked: false,
            radio: false,
            enabled: true,
            default: false,
            image: None,
            action: Action::None,
        }
    }

    /// A separator line for menus built outside this crate (widget menus).
    pub fn separator() -> Self {
        separator_item()
    }

    /// The message choosing the item sends.
    #[doc(alias = "OnClick")]
    pub fn on_click(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.action = Action::Message(Rc::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when the item is chosen.
    #[doc(alias = "OnClick")]
    pub fn on_click_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.action = Action::Message(Rc::new(message));
        self
    }

    /// Reports `command` to the widget that opened the menu (see
    /// `EventCx::popup_widget_menu`) instead of sending a message. Widget-owned menus use
    /// this so a widget can act on its own item without the app relaying a message.
    pub fn command(mut self, command: u64) -> Self {
        self.action = Action::Command(command);
        self
    }

    /// An item of the built-in window system menu.
    pub(crate) fn system(mut self, item: crate::frame::SystemMenuItem) -> Self {
        self.action = Action::System(item);
        self
    }

    /// A key combination that chooses the item even while the menu is closed. It is shown
    /// at the right of the item.
    pub fn with_shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Shows a check mark.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Shows a bullet instead of a check mark when checked (`RadioItem`).
    pub fn radio(mut self, radio: bool) -> Self {
        self.radio = radio;
        self
    }

    /// Chooses whether the item can be picked.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Shows an image in the icon gutter; `index` addresses the app's shared menu image
    /// list ([`Ui::set_menu_images`](crate::Ui::set_menu_images)). Flat command bars reserve
    /// the gutter for every item, whether or not it has an image.
    pub fn image(mut self, index: usize) -> Self {
        self.image = Some(index);
        self
    }

    /// The index of the item's image in the app's menu image list.
    pub fn image_index(&self) -> Option<usize> {
        self.image
    }

    /// Draws the item in bold: what double-clicking the thing the menu is for does.
    pub fn default(mut self, default: bool) -> Self {
        self.default = default;
        self
    }

    /// The item's caption, with its `&` accelerator marker.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Whether the item shows a check mark (or, for a radio item, a bullet).
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Shows or clears the item's check mark.
    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    /// Chooses whether the item can be picked.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Whether the item can be picked.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// The shortcut shown at the right of the item, if it has one.
    pub fn shortcut(&self) -> Option<Shortcut> {
        self.shortcut
    }

    /// A separator (its caption is `-`).
    pub fn is_separator(&self) -> bool {
        matches!(self.action, Action::Separator)
    }

    /// The item's submenu, if it opens one.
    pub fn submenu(&self) -> Option<&Menu<M>> {
        match &self.action {
            Action::Submenu(menu) => Some(menu),
            _ => None,
        }
    }

    /// Makes the item open `menu`.
    pub fn set_submenu(&mut self, menu: Menu<M>) {
        self.action = Action::Submenu(menu);
    }

    /// The item's submenu, to change it.
    pub fn submenu_mut(&mut self) -> Option<&mut Menu<M>> {
        match &mut self.action {
            Action::Submenu(menu) => Some(menu),
            _ => None,
        }
    }

    /// Whether the keyboard and pointer can highlight it (Win32 highlights disabled items too).
    fn selectable(&self) -> bool {
        !self.is_separator()
    }
}

/// A key combination for a menu item, such as Ctrl+S.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// The key to press.
    pub key: Key,
    /// The modifiers held with it.
    pub modifiers: Modifiers,
}

impl Shortcut {
    /// A shortcut of `key` with `modifiers` held.
    pub const fn new(key: Key, modifiers: Modifiers) -> Self {
        Self { key, modifiers }
    }

    /// A key without modifiers, such as F5 or Del.
    pub const fn key(key: Key) -> Self {
        Self::new(key, Modifiers::NONE)
    }

    /// Ctrl and a letter.
    pub fn ctrl(c: char) -> Self {
        Self::new(Key::Char(c.to_ascii_lowercase()), Modifiers::CTRL)
    }

    /// The platform's command key and a letter: Cmd on macOS, Ctrl elsewhere.
    pub fn command(c: char) -> Self {
        Self::new(
            Key::Char(c.to_ascii_lowercase()),
            Modifiers::command_modifier(),
        )
    }

    /// The shortcut a key press makes, if it can be one.
    pub(crate) fn from_event(event: &KeyEvent) -> Self {
        Self::new(event.key, event.modifiers)
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.modifiers;
        if m.logo {
            f.write_str(if crate::is_macos() { "Cmd+" } else { "Win+" })?;
        }
        // VCL's order (`ShortCutToText`): Shift, Ctrl, Alt.
        if m.shift {
            f.write_str("Shift+")?;
        }
        if m.ctrl {
            f.write_str("Ctrl+")?;
        }
        if m.alt {
            f.write_str("Alt+")?;
        }
        match self.key {
            Key::Char(c) => write!(f, "{}", c.to_ascii_uppercase()),
            Key::F(n) => write!(f, "F{n}"),
            Key::Delete => f.write_str("Del"),
            Key::Insert => f.write_str("Ins"),
            Key::Enter => f.write_str("Enter"),
            Key::Escape => f.write_str("Esc"),
            Key::Tab => f.write_str("Tab"),
            Key::Space => f.write_str("Space"),
            Key::Backspace => f.write_str("Backspace"),
            Key::Home => f.write_str("Home"),
            Key::End => f.write_str("End"),
            Key::PageUp => f.write_str("PgUp"),
            Key::PageDown => f.write_str("PgDn"),
            Key::Left => f.write_str("Left"),
            Key::Right => f.write_str("Right"),
            Key::Up => f.write_str("Up"),
            Key::Down => f.write_str("Down"),
            other => write!(f, "{other:?}"),
        }
    }
}

// --- Geometry (Classic, 8-point MS Sans Serif) ----------------------------------------------
// Measured on Windows 98 screenshots; see docs/themes.md.

/// A popup menu's frame: a raised edge and one pixel of face.
pub(crate) const POPUP_BORDER: i32 = 3;
/// Where the check mark's 7×7 cell is in the item.
const CHECK_ORIGIN: Point = Point::new(6, 5);
/// Space right of the shortcut, where submenu arrows go.
const ARROW_COLUMN: i32 = 21;

fn item_style(base: TextStyle, item_default: bool) -> TextStyle {
    TextStyle {
        bold: item_default,
        ..base
    }
}

/// The item rectangles of a popup menu, relative to the popup, and its size.
pub(crate) fn popup_layout<M>(
    menu: &Menu<M>,
    font: Option<&Font>,
    style: TextStyle,
    metrics: &ThemeMetrics,
    flat: bool,
) -> (Vec<Rect>, Size) {
    let border = if flat {
        command_bar::POPUP_BORDER
    } else {
        metrics.menu_popup_border
    };
    let check_column = if flat {
        command_bar::CHECK_COLUMN
    } else {
        metrics.menu_check_column
    };
    let arrow_column = metrics.menu_arrow_column;
    let item_height = if flat {
        command_bar::ITEM_HEIGHT
    } else {
        metrics.menu_item_height
    };
    let separator_height = if flat {
        command_bar::SEPARATOR_HEIGHT
    } else {
        metrics.menu_separator_height
    };
    let mut caption_width = 0;
    let mut shortcut_width = 0;
    for item in &menu.items {
        if item.is_separator() {
            continue;
        }
        let (text, _) = parse_mnemonic(&item.caption);
        caption_width =
            caption_width.max(text::measure(font, &text, item_style(style, item.default)).width);
        if let Some(shortcut) = item.shortcut {
            let text = shortcut.to_string();
            shortcut_width = shortcut_width.max(text::measure(font, &text, style).width);
        }
    }
    let gap = if shortcut_width > 0 || metrics.menu_shortcut_gap_always || flat {
        metrics.menu_shortcut_gap
    } else {
        0
    };
    let inner = check_column + caption_width + gap + shortcut_width + arrow_column;
    let mut y = border;
    let rects = menu
        .items
        .iter()
        .map(|item| {
            let height = if item.is_separator() {
                separator_height
            } else {
                item_height
            };
            let rect = Rect::new(border, y, inner, height);
            y += height;
            rect
        })
        .collect();
    (rects, Size::new(inner + 2 * border, y + border))
}

/// The item rectangles of a menu bar `width` wide, relative to the bar, and the bar's
/// height. Items wrap onto more lines when the bar is too narrow, as in Win32.
pub(crate) fn bar_layout<M>(
    menu: &Menu<M>,
    width: i32,
    line_height: i32,
    font: Option<&Font>,
    style: TextStyle,
    metrics: &ThemeMetrics,
) -> (Vec<Rect>, i32) {
    let mut rects = Vec::with_capacity(menu.items.len());
    let (mut x, mut y) = (0, 0);
    let padding = metrics.menu_bar_padding;
    let inset = metrics
        .menu_bar_item_inset
        .clamp(0, (line_height - 1).max(0));
    for item in &menu.items {
        let (text, _) = parse_mnemonic(&item.caption);
        let w = text::measure(font, &text, style).width + 2 * padding;
        if x > 0 && x + w > width {
            x = 0;
            y += line_height;
        }
        // Classic and Vista inset the item a pixel below the line's top; XP's flat
        // highlight fills the whole line.
        rects.push(Rect::new(x, y + inset, w, line_height - inset));
        x += w;
    }
    let lines = if menu.items.is_empty() {
        0
    } else {
        y / line_height + 1
    };
    (rects, lines * line_height + metrics.menu_bar_extra)
}

// --- The menu loop ---------------------------------------------------------------------------

/// Where the open menu came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The form's menu bar.
    Bar,
    /// `Ui::popup_menu`: the menu is in `Ui::context_menu`.
    Context,
}

/// An open popup level of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Level {
    pub popup: PopupId,
    /// The highlighted item.
    pub hot: Option<usize>,
}

/// The state of the menu loop while a menu is active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuMode {
    pub form: FormId,
    pub source: Source,
    /// The highlighted menu bar item, and whether its menu is open.
    pub bar: Option<usize>,
    pub bar_open: bool,
    pub levels: Vec<Level>,
    /// The widget that opened the menu, when its items carry `command`s. Choosing one is
    /// reported to that widget instead of sending a message.
    pub owner: Option<WidgetId>,
    /// The menu was opened from the keyboard: underlines show, and the first item of a
    /// newly opened menu is highlighted.
    pub keyboard: bool,
    /// The left button went down on the bar or in a menu and is still down: releasing it
    /// over an item chooses the item (press, drag, release).
    pub dragging: bool,
    /// A submenu waiting to open: when, for which level and item.
    pub pending: Option<(Instant, usize, usize)>,
    /// An open submenu waiting to close because the pointer left its item: when, which
    /// level's highlight changes, and the new highlight. Windows keeps the submenu open for
    /// `SPI_GETMENUSHOWDELAY` so a diagonal move into it does not close it.
    pub closing: Option<PendingClose>,
}

/// A delayed submenu close (see [`MenuMode::closing`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingClose {
    pub when: Instant,
    /// The level whose highlight changes once the delay passes.
    pub level: usize,
    /// The highlight to set (the sibling item under the pointer, or `None` off the menu).
    pub hot: Option<usize>,
}

/// Where the pointer is, for the menu loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuHit {
    /// Over item `item` (or no item) of popup level `level`.
    Popup { level: usize, item: Option<usize> },
    /// Over menu bar item `item` of the menu's form, or the bar's empty part.
    Bar(Option<usize>),
    /// Over menu-bar caption button `button` (an MDI child's controls).
    BarButton(usize),
    /// Somewhere else.
    Outside,
}

impl<M: Send + 'static> Ui<M> {
    /// The menu of popup level `level` of the open menu.
    pub(crate) fn level_menu(&self, level: usize) -> Option<&Menu<M>> {
        let mode = self.menu.as_ref()?;
        let mut menu = match mode.source {
            Source::Bar => self.forms.get(mode.form)?.menu.as_ref()?.items[mode.bar?].submenu()?,
            Source::Context => self.context_menu.as_ref()?,
        };
        for parent in &mode.levels[..level] {
            menu = menu.items.get(parent.hot?)?.submenu()?;
        }
        Some(menu)
    }

    /// Ends the menu loop and closes its popups.
    pub(crate) fn end_menu(&mut self) {
        if let Some(mode) = self.menu.take() {
            self.request_redraw(mode.form);
            self.popups
                .retain(|p| !matches!(p.owner, PopupOwner::Menu(_)));
            self.context_menu = None;
        }
    }

    /// Shows a popup menu with its top-left corner at `point` in `form`'s client area
    /// (the right-click position, usually). Any other menu or popup closes first.
    pub fn popup_menu(&mut self, form: FormId, menu: Menu<M>, point: Point) {
        self.open_menu(
            form,
            menu,
            Rect::from_origin_size(point, Size::new(0, 0)),
            Placement::At,
            None,
        );
    }

    /// Shows a popup menu directly below `anchor` in `form`'s client area, or directly
    /// above it when there is no room below. Use the caret line's rectangle so the menu
    /// opens under the caret's line rather than overlapping it.
    pub fn popup_menu_below(&mut self, form: FormId, menu: Menu<M>, anchor: Rect) {
        self.open_menu(form, menu, anchor, Placement::Below, None);
    }

    /// The system-menu icon's bottom-left corner in `form`'s client coordinates, or the
    /// caption's left edge when the form shows no icon (Alt+Space still opens the menu).
    pub(crate) fn system_menu_anchor(&self, form: FormId) -> Option<Point> {
        let f = self.forms.get(form)?;
        let layout = f.frame_layout(
            Rect::from_origin_size(Point::default(), f.bounds.size()),
            f.state,
            &self.scheme,
            self.theme.as_ref(),
            self.ui_font(),
            self.menu_text_style(),
        );
        let origin = layout.client.origin();
        Some(match layout.icon_rect() {
            Some(icon) => Point::new(icon.x - origin.x, icon.bottom() - origin.y),
            None => Point::new(
                layout.caption.x - origin.x,
                layout.caption.bottom() - origin.y,
            ),
        })
    }

    /// Opens `form`'s window system menu below its icon (or at `at` for a caption
    /// right-click). Items enable by the window state and its `WS_MINIMIZEBOX` /
    /// `WS_MAXIMIZEBOX` style bits, as the real window menu does.
    pub(crate) fn open_system_menu(&mut self, form: FormId, at: Option<Point>) {
        let Some(f) = self.forms.get(form) else {
            return;
        };
        if !f.has_system_menu() {
            return;
        }
        let state = f.state;
        let buttons = f.caption_button_set();
        let resizable = f.border == crate::frame::BorderStyle::Sizeable;
        let close_enabled = f.on_result.is_none() || f.close_result.is_some();
        let normal = matches!(state, crate::frame::WindowState::Normal);
        let minimized = matches!(state, crate::frame::WindowState::Minimized);
        let maximized = matches!(state, crate::frame::WindowState::Maximized);
        let s = &self.strings.system_menu;

        let menu = Menu::new()
            .item(
                MenuItem::new(s.restore.as_ref())
                    .system(crate::frame::SystemMenuItem::Restore)
                    .enabled(!normal),
            )
            .item(
                MenuItem::new(s.move_item.as_ref())
                    .system(crate::frame::SystemMenuItem::Move)
                    .enabled(normal),
            )
            .item(
                MenuItem::new(s.size.as_ref())
                    .system(crate::frame::SystemMenuItem::Size)
                    .enabled(normal && resizable),
            )
            .item(
                MenuItem::new(s.minimize.as_ref())
                    .system(crate::frame::SystemMenuItem::Minimize)
                    .enabled(buttons.minimize && !minimized),
            )
            .item(
                MenuItem::new(s.maximize.as_ref())
                    .system(crate::frame::SystemMenuItem::Maximize)
                    .enabled(buttons.maximize && !maximized),
            )
            .separator()
            .item(
                MenuItem::new(s.close.as_ref())
                    .system(crate::frame::SystemMenuItem::Close)
                    .with_shortcut(Shortcut::new(Key::F(4), Modifiers::ALT))
                    .default(true)
                    .enabled(close_enabled),
            );

        let anchor = match at {
            Some(point) => Rect::from_origin_size(point, Size::new(0, 0)),
            None => match self.system_menu_anchor(form) {
                Some(point) => Rect::from_origin_size(point, Size::new(0, 0)),
                None => return,
            },
        };
        self.open_menu(form, menu, anchor, Placement::Below, None);
    }

    /// Opens the system menu below the icon, as Alt+Space and a click on the icon do.
    pub(crate) fn open_system_menu_at_icon(&mut self, form: FormId) {
        self.open_system_menu(form, None);
    }

    /// Takes the system-menu commands chosen since the last call.
    pub(crate) fn take_window_commands(&mut self) -> Vec<(FormId, crate::frame::SystemMenuItem)> {
        std::mem::take(&mut self.window_commands)
    }

    /// Shows a popup menu against `anchor` for `owner`. The items carry
    /// [`MenuItem::command`](crate::MenuItem::command) values; choosing one calls the
    /// widget's `menu_command` instead of sending a message.
    pub(crate) fn open_widget_menu(
        &mut self,
        form: FormId,
        owner: WidgetId,
        menu: Menu<M>,
        anchor: Rect,
        placement: Placement,
    ) {
        self.open_menu(form, menu, anchor, placement, Some(owner));
    }

    pub(crate) fn open_menu(
        &mut self,
        form: FormId,
        menu: Menu<M>,
        anchor: Rect,
        placement: Placement,
        owner: Option<WidgetId>,
    ) {
        self.close_all_popups();
        if !self.forms.contains_key(form) || menu.items.is_empty() {
            return;
        }
        self.context_menu = Some(menu);
        self.menu = Some(MenuMode {
            form,
            source: Source::Context,
            bar: None,
            bar_open: false,
            levels: Vec::new(),
            owner,
            keyboard: false,
            dragging: false,
            pending: None,
            closing: None,
        });
        self.open_level(anchor, placement);
    }

    /// Replaces a form's menu bar (`None` removes it).
    pub fn set_menu(&mut self, form: FormId, menu: Option<Menu<M>>) {
        if self.menu.as_ref().is_some_and(|m| m.form == form) {
            self.close_all_popups();
        }
        if let Some(f) = self.forms.get_mut(form) {
            f.menu = menu;
            f.laid_out = None;
            self.dirty = true;
        }
    }

    /// The form's menu bar, to change items in place (check marks, enabled state).
    pub fn menu_mut(&mut self, form: FormId) -> Option<&mut Menu<M>> {
        self.request_redraw(form);
        self.forms.get_mut(form)?.menu.as_mut()
    }

    /// Opens the next popup level for the menu `level_menu(levels.len())`.
    fn open_level(&mut self, anchor: Rect, placement: Placement) {
        let level = self.menu.as_ref().map_or(0, |m| m.levels.len());
        let Some(menu) = self.level_menu(level) else {
            return;
        };
        let keyboard = self.menu.as_ref().is_some_and(|m| m.keyboard);
        let first = keyboard
            .then(|| menu.items.iter().position(MenuItem::selectable))
            .flatten();
        let (_, size) = popup_layout(
            menu,
            self.menu_font(),
            self.menu_text_style(),
            &self.metrics(),
            self.command_bar_style.is_flat(),
        );
        let form = self.menu.as_ref().expect("menu is open").form;
        let popup = self.push_popup(form, anchor, placement, size, PopupOwner::Menu(level));
        let mode = self.menu.as_mut().expect("menu is open");
        mode.levels.push(Level { popup, hot: first });
    }

    /// Opens the submenu of the highlighted item of `level`, if it has one and isn't open.
    fn open_submenu(&mut self, level: usize) {
        let Some(mode) = &self.menu else { return };
        if mode.levels.len() != level + 1 {
            return;
        }
        let Some(hot) = mode.levels[level].hot else {
            return;
        };
        let Some(menu) = self.level_menu(level) else {
            return;
        };
        let Some(item) = menu.items.get(hot) else {
            return;
        };
        if item.submenu().is_none_or(|m| m.items.is_empty()) || !item.enabled {
            return;
        }
        let (rects, _) = popup_layout(
            menu,
            self.menu_font(),
            self.menu_text_style(),
            &self.metrics(),
            self.command_bar_style.is_flat(),
        );
        // The submenu overlaps the parent by its frame width, with its first item level
        // with the parent's (measured on Windows 98). A flat popup's frame is 1 px.
        let border = if self.command_bar_style.is_flat() {
            command_bar::POPUP_BORDER
        } else {
            POPUP_BORDER
        };
        let anchor = rects[hot].translate(Point::new(-border, -border));
        if let Some(mode) = self.menu.as_mut() {
            mode.pending = None;
            mode.closing = None;
        }
        self.open_level(anchor, Placement::Right);
    }

    /// Delays changing `level`'s highlight (and so closing its submenu) until the pointer
    /// has had `SUBMENU_DELAY` to travel into the submenu. The first deadline wins: moving
    /// across several siblings still closes the submenu one delay after leaving it.
    fn schedule_close(&mut self, level: usize, hot: Option<usize>) {
        let now = self.now();
        let Some(mode) = self.menu.as_mut() else {
            return;
        };
        match &mut mode.closing {
            Some(closing) => {
                closing.level = level;
                closing.hot = hot;
            }
            None => {
                mode.closing = Some(PendingClose {
                    when: now + SUBMENU_DELAY,
                    level,
                    hot,
                });
            }
        }
    }

    /// Cancels a delayed submenu close: the pointer came back to the item or entered the
    /// submenu.
    fn cancel_close(&mut self) {
        if let Some(mode) = self.menu.as_mut() {
            mode.closing = None;
        }
    }

    /// Closes the popup levels above `keep`.
    fn close_levels_above(&mut self, keep: usize) {
        let Some(mode) = self.menu.as_mut() else {
            return;
        };
        if mode.levels.len() > keep {
            let popup = mode.levels[keep].popup;
            mode.levels.truncate(keep);
            self.close_popups_from(popup);
        }
    }

    /// Opens bar item `index`'s menu (or just highlights it, `open: false`).
    pub(crate) fn select_bar_item(
        &mut self,
        form: FormId,
        index: usize,
        open: bool,
        keyboard: bool,
    ) {
        let Some(f) = self.forms.get(form) else {
            return;
        };
        let Some(bar) = &f.menu else { return };
        if index >= bar.items.len() {
            return;
        }
        // Close what's open, keeping the menu loop.
        self.popups
            .retain(|p| !matches!(p.owner, PopupOwner::Menu(_)));
        let mode = self.menu.get_or_insert(MenuMode {
            form,
            source: Source::Bar,
            bar: None,
            bar_open: false,
            levels: Vec::new(),
            owner: None,
            keyboard,
            dragging: false,
            pending: None,
            closing: None,
        });
        mode.levels.clear();
        mode.bar = Some(index);
        mode.bar_open = false;
        mode.pending = None;
        mode.closing = None;
        mode.keyboard |= keyboard;
        self.request_redraw(form);
        let item = &self.forms[form].menu.as_ref().expect("checked above").items[index];
        let has_menu = item.submenu().is_some_and(|m| !m.items.is_empty());
        if open && item.enabled {
            if has_menu {
                self.menu.as_mut().expect("just set").bar_open = true;
                if let Some(rect) = self.bar_item_rect(form, index) {
                    self.open_level(rect, Placement::Below);
                }
            } else if !has_menu && matches!(item.action, Action::Message(_)) {
                // A bar item without a menu is chosen directly.
                self.choose_bar_item(form, index);
            }
        }
    }

    fn choose_bar_item(&mut self, form: FormId, index: usize) {
        let message = match &self.forms[form].menu.as_ref().expect("has a bar").items[index].action
        {
            Action::Message(message) => Some(message()),
            _ => None,
        };
        self.close_all_popups();
        if let Some(message) = message {
            self.queue.push_back(message);
        }
    }

    /// A menu bar item's rectangle in its form's client coordinates.
    pub(crate) fn bar_item_rect(&self, form: FormId, index: usize) -> Option<Rect> {
        let f = self.forms.get(form)?;
        let width = f.laid_out.map_or(f.bounds.width, |size| size.width);
        let bar = f.menu_bar(
            width,
            &self.metrics(),
            self.menu_font(),
            self.menu_text_style(),
        )?;
        let rect = *bar.items.get(index)?;
        Some(rect.translate(Point::new(0, -bar.height)))
    }

    /// The menu bar item of `form` at `point`, relative to the bar.
    pub(crate) fn bar_item_at(&self, form: FormId, width: i32, point: Point) -> Option<usize> {
        let f = self.forms.get(form)?;
        let bar = f.menu_bar(
            width,
            &self.metrics(),
            self.menu_font(),
            self.menu_text_style(),
        )?;
        bar.items.iter().position(|rect| rect.contains(point))
    }

    /// The menu-bar caption button of `form` at `point`, relative to the bar `bar`.
    pub(crate) fn bar_button_at(&self, form: FormId, bar: Rect, point: Point) -> Option<usize> {
        let count = self.forms.get(form)?.menu_bar_buttons.len();
        bar_button_rects(Rect::from_origin_size(Point::default(), bar.size()), count)
            .iter()
            .position(|rect| rect.contains(point))
    }

    /// Chooses menu-bar caption button `index` of `form`: closes any menu and sends its
    /// message.
    fn choose_bar_button(&mut self, form: FormId, index: usize) {
        let message = self
            .forms
            .get(form)
            .and_then(|f| f.menu_bar_buttons.get(index))
            .map(MenuBarButton::message);
        self.close_all_popups();
        if let Some(message) = message {
            self.queue.push_back(message);
            self.request_redraw(form);
        }
    }

    /// The item of popup level `level` at `point`, relative to the popup.
    pub(crate) fn popup_item_at(&self, level: usize, point: Point) -> Option<usize> {
        let menu = self.level_menu(level)?;
        let (rects, _) = popup_layout(
            menu,
            self.menu_font(),
            self.menu_text_style(),
            &self.metrics(),
            self.command_bar_style.is_flat(),
        );
        rects.iter().position(|rect| rect.contains(point))
    }

    /// Chooses the highlighted item of `level`: opens its submenu, or closes the menu and
    /// sends its message. Disabled items do nothing.
    fn choose(&mut self, level: usize) {
        let Some(hot) = self.menu.as_ref().and_then(|m| m.levels.get(level)?.hot) else {
            return;
        };
        let Some(item) = self.level_menu(level).and_then(|m| m.items.get(hot)) else {
            return;
        };
        if !item.enabled || item.is_separator() {
            return;
        }
        match &item.action {
            Action::Submenu(_) => {
                self.close_levels_above(level + 1);
                if let Some(mode) = self.menu.as_mut() {
                    mode.keyboard = true;
                }
                self.open_submenu(level);
            }
            Action::Message(message) => {
                let message = message();
                self.close_all_popups();
                self.queue.push_back(message);
            }
            Action::Command(command) => {
                let command = *command;
                let owner = self.menu.as_ref().and_then(|mode| mode.owner);
                self.close_all_popups();
                if let Some(owner) = owner {
                    self.with_widget(owner, |widget, cx| widget.menu_command(command, cx));
                }
            }
            Action::System(item) => {
                let item = *item;
                let form = self.menu.as_ref().map(|mode| mode.form);
                self.close_all_popups();
                if let Some(form) = form {
                    self.window_commands.push((form, item));
                }
            }
            Action::None | Action::Separator => self.close_all_popups(),
        }
    }

    /// Chooses a top-level item of `form`'s menu bar for an accessibility Click/Expand:
    /// opens a submenu like a click on the bar, or sends a direct item's message.
    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    pub(crate) fn accessible_bar_menu_item(&mut self, form: FormId, index: usize) -> bool {
        let Some(item) = self
            .forms
            .get(form)
            .and_then(|f| f.menu.as_ref())
            .and_then(|m| m.items.get(index))
        else {
            return false;
        };
        if !item.enabled || item.is_separator() {
            return false;
        }
        let has_submenu = item.submenu().is_some_and(|m| !m.items.is_empty());
        if has_submenu {
            self.select_bar_item(form, index, true, true);
            return true;
        }
        let message = match &item.action {
            Action::Message(message) => Some(message()),
            _ => None,
        };
        self.close_all_popups();
        if let Some(message) = message {
            self.queue.push_back(message);
        }
        true
    }

    /// Chooses menu item `item` of the open popup `level` for an accessibility Click.
    #[cfg(all(feature = "accessibility", not(target_arch = "wasm32")))]
    pub(crate) fn accessible_open_menu_item(&mut self, level: usize, item: usize) -> bool {
        enum Act<M> {
            Submenu,
            Message(M),
            Command(u64),
            System(crate::frame::SystemMenuItem),
            None,
        }
        let act = {
            let Some(menu) = self.level_menu(level) else {
                return false;
            };
            let Some(entry) = menu.items.get(item) else {
                return false;
            };
            if !entry.enabled || entry.is_separator() {
                return false;
            }
            match &entry.action {
                Action::Submenu(_) => Act::Submenu,
                Action::Message(message) => Act::Message(message()),
                Action::Command(command) => Act::Command(*command),
                Action::System(item) => Act::System(*item),
                Action::None | Action::Separator => Act::None,
            }
        };
        match act {
            Act::Submenu => {
                if let Some(mode) = self.menu.as_mut()
                    && let Some(entry) = mode.levels.get_mut(level)
                {
                    entry.hot = Some(item);
                    mode.keyboard = true;
                    self.open_submenu(level);
                    return true;
                }
                false
            }
            Act::Message(message) => {
                self.close_all_popups();
                self.queue.push_back(message);
                true
            }
            Act::Command(command) => {
                let owner = self.menu.as_ref().and_then(|mode| mode.owner);
                self.close_all_popups();
                if let Some(owner) = owner {
                    self.with_widget(owner, |widget, cx| widget.menu_command(command, cx));
                }
                true
            }
            Act::System(item) => {
                let form = self.menu.as_ref().map(|mode| mode.form);
                self.close_all_popups();
                if let Some(form) = form {
                    self.window_commands.push((form, item));
                }
                true
            }
            Act::None => {
                self.close_all_popups();
                true
            }
        }
    }

    /// Runs a menu shortcut (Ctrl+S) of `form`'s menu bar. Returns whether one matched.
    pub(crate) fn menu_shortcut(&mut self, form: FormId, event: &KeyEvent) -> bool {
        let shortcut = Shortcut::from_event(event);
        let Some(item) = self
            .forms
            .get(form)
            .and_then(|f| f.menu.as_ref())
            .and_then(|menu| menu.find_shortcut(shortcut))
        else {
            return false;
        };
        if let Action::Message(message) = &item.action {
            let message = message();
            self.queue.push_back(message);
        }
        true
    }

    /// Handles a key while the menu loop runs. Returns `false` if the key isn't for the menu.
    pub(crate) fn menu_key(&mut self, event: &KeyEvent) -> bool {
        let Some(mode) = self.menu.clone() else {
            return false;
        };
        if !event.pressed {
            return true;
        }
        let form = mode.form;
        let m = event.modifiers;
        if let Some(top) = mode.levels.len().checked_sub(1) {
            let level = top;
            let menu_len = self.level_menu(level).map_or(0, |m| m.items.len());
            match event.key {
                Key::Up | Key::Down => {
                    let back = event.key == Key::Up;
                    let next = self.next_item(level, back);
                    self.set_hot(level, next);
                }
                Key::Home => {
                    let first = self.next_from(level, None, false);
                    self.set_hot(level, first);
                }
                Key::End => {
                    let last = self.next_from(level, None, true);
                    self.set_hot(level, last);
                }
                Key::Right => {
                    let has_sub = self.hot_item(level).is_some_and(|i| {
                        i.enabled && i.submenu().is_some_and(|m| !m.items.is_empty())
                    });
                    if has_sub {
                        if let Some(mode) = self.menu.as_mut() {
                            mode.keyboard = true;
                        }
                        self.open_submenu(level);
                    } else if mode.source == Source::Bar {
                        self.step_bar(form, 1);
                    }
                }
                Key::Left => {
                    if level > 0 {
                        self.close_levels_above(level);
                    } else if mode.source == Source::Bar {
                        self.step_bar(form, -1);
                    }
                }
                Key::Enter | Key::Space => self.choose(level),
                Key::Escape => {
                    if level > 0 {
                        self.close_levels_above(level);
                    } else if mode.source == Source::Bar {
                        // Back to the highlighted bar item, as Win32 does.
                        self.close_levels_above(0);
                        if let Some(mode) = self.menu.as_mut() {
                            mode.bar_open = false;
                            mode.keyboard = true;
                        }
                        self.request_redraw(form);
                    } else {
                        self.close_all_popups();
                    }
                }
                Key::Alt | Key::F(10) => self.close_all_popups(),
                Key::Char(c) if !m.ctrl && !m.logo => {
                    self.menu_letter(level, c, menu_len);
                }
                _ => {}
            }
            return true;
        }

        // Only the menu bar is highlighted (after Alt or F10).
        let Some(bar) = mode.bar else {
            self.end_menu();
            return false;
        };
        match event.key {
            Key::Left => self.step_bar(form, -1),
            Key::Right => self.step_bar(form, 1),
            Key::Down | Key::Up | Key::Enter | Key::Space => {
                self.select_bar_item(form, bar, true, true);
            }
            Key::Escape | Key::Alt | Key::F(10) | Key::Tab => self.end_menu(),
            Key::Char(c) if !m.ctrl && !m.logo => {
                // Win32 beeps when nothing matches; bevel ignores the key. Duplicate
                // mnemonics cycle the highlight without opening a menu.
                self.menu_bar_letter(form, c);
            }
            _ => {}
        }
        true
    }

    /// A letter in an open menu: the items with that `&` letter. One match is chosen;
    /// several are highlighted in turn.
    fn menu_letter(&mut self, level: usize, c: char, len: usize) {
        let Some(menu) = self.level_menu(level) else {
            return;
        };
        let matches: Vec<usize> = (0..len)
            .filter(|i| mnemonic_char(&menu.items[*i].caption) == Some(c))
            .collect();
        match matches.as_slice() {
            [] => {}
            [only] => {
                self.set_hot(level, Some(*only));
                self.choose(level);
            }
            several => {
                let hot = self.menu.as_ref().and_then(|m| m.levels[level].hot);
                let next = several
                    .iter()
                    .copied()
                    .find(|i| hot.is_none_or(|hot| *i > hot))
                    .unwrap_or(several[0]);
                self.set_hot(level, Some(next));
            }
        }
    }

    /// Moves along the menu bar by `step`, keeping the menu open if one was.
    fn step_bar(&mut self, form: FormId, step: i32) {
        let Some(mode) = &self.menu else { return };
        let Some(bar) = mode.bar else { return };
        let open = mode.bar_open;
        let len = self.forms[form].menu.as_ref().map_or(0, |m| m.items.len()) as i32;
        if len == 0 {
            return;
        }
        let next = (bar as i32 + step).rem_euclid(len) as usize;
        self.select_bar_item(form, next, open, true);
    }

    fn hot_item(&self, level: usize) -> Option<&MenuItem<M>> {
        let hot = self.menu.as_ref()?.levels.get(level)?.hot?;
        self.level_menu(level)?.items.get(hot)
    }

    /// The next selectable item after the highlighted one, wrapping around.
    fn next_item(&self, level: usize, back: bool) -> Option<usize> {
        let hot = self.menu.as_ref().and_then(|m| m.levels.get(level)?.hot);
        self.next_from(level, hot, back)
    }

    fn next_from(&self, level: usize, from: Option<usize>, back: bool) -> Option<usize> {
        let menu = self.level_menu(level)?;
        let len = menu.items.len();
        if len == 0 {
            return None;
        }
        let start = match (from, back) {
            (Some(i), false) => i + 1,
            (Some(i), true) => i + len - 1,
            (None, false) => 0,
            (None, true) => len - 1,
        };
        (0..len)
            .map(|step| {
                if back {
                    (start + len - step) % len
                } else {
                    (start + step) % len
                }
            })
            .find(|i| menu.items[*i].selectable())
    }

    /// Highlights item `hot` of `level`, closing submenus of the item that was highlighted.
    fn set_hot(&mut self, level: usize, hot: Option<usize>) {
        let Some(mode) = self.menu.as_mut() else {
            return;
        };
        let Some(entry) = mode.levels.get_mut(level) else {
            return;
        };
        if entry.hot == hot {
            return;
        }
        entry.hot = hot;
        mode.pending = None;
        mode.closing = None;
        let form = mode.form;
        self.close_levels_above(level + 1);
        self.request_redraw(form);
    }

    /// Fires a pending submenu open or delayed close that is due. Returns the next deadline.
    pub(crate) fn menu_timer(&mut self, now: Instant) -> Option<Instant> {
        let mut next = None;
        if let Some((when, level, item)) = self.menu.as_ref().and_then(|m| m.pending) {
            if now < when {
                next = Some(when);
            } else {
                if let Some(mode) = self.menu.as_mut() {
                    mode.pending = None;
                }
                let still_hot = self
                    .menu
                    .as_ref()
                    .and_then(|m| m.levels.get(level))
                    .is_some_and(|l| l.hot == Some(item));
                if still_hot {
                    self.open_submenu(level);
                }
            }
        }
        if let Some(closing) = self.menu.as_ref().and_then(|m| m.closing) {
            if now < closing.when {
                next = Some(next.map_or(closing.when, |when| when.min(closing.when)));
            } else {
                if let Some(mode) = self.menu.as_mut() {
                    mode.closing = None;
                }
                self.set_hot(closing.level, closing.hot);
            }
        }
        next
    }

    /// The pointer moved to `hit` during the menu loop.
    pub(crate) fn menu_pointer_move(&mut self, hit: MenuHit) {
        let Some(mode) = self.menu.clone() else {
            return;
        };
        match hit {
            MenuHit::Popup { level, item } => {
                let selectable = item.filter(|i| {
                    self.level_menu(level)
                        .and_then(|m| m.items.get(*i))
                        .is_some_and(MenuItem::selectable)
                });
                // Entering the open submenu cancels a delayed close: the pointer no longer
                // has to race the timer.
                let closing = self.menu.as_ref().and_then(|m| m.closing);
                if closing.is_some_and(|closing| level > closing.level) {
                    self.cancel_close();
                }
                let current = mode.levels.get(level).and_then(|l| l.hot);
                let deepest = mode.levels.len().saturating_sub(1);
                if selectable == current {
                    // Back on the item whose submenu is open (or the same empty cell):
                    // keep the submenu up.
                    self.cancel_close();
                } else if level < deepest {
                    // Another item in a popup that has a submenu open. Windows keeps that
                    // submenu while the pointer travels diagonally toward it, so delay the
                    // highlight change (and the close) instead of doing it on the move.
                    self.schedule_close(level, selectable);
                } else {
                    self.set_hot(level, selectable);
                    // A submenu opens after the pointer rests on its item.
                    let now = self.now();
                    if let Some(i) = selectable
                        && self
                            .hot_item(level)
                            .is_some_and(|it| it.submenu().is_some())
                        && let Some(mode) = self.menu.as_mut()
                    {
                        mode.pending = Some((now + SUBMENU_DELAY, level, i));
                    }
                }
                if let Some(mode) = self.menu.as_mut() {
                    mode.keyboard = false;
                }
            }
            MenuHit::Bar(Some(index)) if mode.source == Source::Bar => {
                // Moving along the bar switches menus while one is open (or the button is
                // down on the bar).
                if mode.bar != Some(index) && (mode.bar_open || mode.dragging) {
                    self.select_bar_item(mode.form, index, true, false);
                    if let Some(m) = self.menu.as_mut() {
                        m.keyboard = false;
                        m.dragging = mode.dragging;
                    }
                }
            }
            _ => {
                // Off the menus: the deepest level loses its highlight (the levels below it
                // keep theirs, since their submenus are open). With a submenu open, wait
                // one menu-show delay first: a diagonal move into the submenu often clips
                // the parent popup's edge.
                if let Some(top) = mode.levels.len().checked_sub(1)
                    && !mode.keyboard
                {
                    if mode.levels.len() > 1 {
                        self.schedule_close(top, None);
                    } else {
                        self.set_hot(top, None);
                    }
                }
            }
        }
    }

    /// The left button went down at `hit` during the menu loop (or on a menu bar item
    /// with no menu open). Returns whether the press belongs to the menu.
    pub(crate) fn menu_pointer_down(&mut self, form: FormId, hit: MenuHit) -> bool {
        let mode = self.menu.clone();
        match hit {
            MenuHit::Bar(Some(index)) => {
                let same_open = mode
                    .as_ref()
                    .is_some_and(|m| m.form == form && m.bar == Some(index) && m.bar_open);
                if same_open {
                    // Clicking the open item closes its menu.
                    self.close_all_popups();
                } else {
                    self.close_all_popups();
                    self.select_bar_item(form, index, true, false);
                    if let Some(m) = self.menu.as_mut() {
                        m.dragging = true;
                    }
                }
                true
            }
            MenuHit::Bar(None) => {
                self.close_all_popups();
                true
            }
            MenuHit::BarButton(index) => {
                self.close_all_popups();
                self.choose_bar_button(form, index);
                true
            }
            MenuHit::Popup { .. } => {
                if let Some(m) = self.menu.as_mut() {
                    m.dragging = true;
                }
                self.menu_pointer_move(hit);
                true
            }
            MenuHit::Outside => {
                if mode.is_some() {
                    self.close_all_popups();
                    true
                } else {
                    false
                }
            }
        }
    }

    /// The left button came up at `hit` during the menu loop.
    pub(crate) fn menu_pointer_up(&mut self, hit: MenuHit) {
        if let Some(m) = self.menu.as_mut() {
            m.dragging = false;
        }
        if let MenuHit::Popup {
            level,
            item: Some(item),
        } = hit
        {
            let Some(it) = self.level_menu(level).and_then(|m| m.items.get(item)) else {
                return;
            };
            if it.is_separator() {
                return;
            }
            let has_submenu = it.submenu().is_some();
            self.set_hot(level, Some(item));
            if has_submenu {
                self.open_submenu(level);
            } else {
                self.choose(level);
            }
        }
    }

    /// Alt (pressed and released alone) or F10: highlights the first menu bar item, or
    /// leaves the menu bar.
    pub(crate) fn toggle_menu_bar(&mut self, form: FormId) -> bool {
        if self.menu.is_some() {
            self.end_menu();
            return true;
        }
        let has_bar = self
            .forms
            .get(form)
            .and_then(|f| f.menu.as_ref())
            .is_some_and(|m| !m.items.is_empty());
        if has_bar {
            // An editor's completion list or hint must not stay under the menu loop.
            self.close_all_popups();
            self.select_bar_item(form, 0, false, true);
        }
        has_bar
    }

    /// Alt+letter: opens the menu bar item with that `&` letter. Returns whether one did.
    /// With several items sharing the letter, each press moves the highlight to the next
    /// one without opening a menu, as Win32's menu loop does.
    pub(crate) fn menu_bar_accelerator(&mut self, form: FormId, c: char) -> bool {
        self.menu_bar_letter(form, c)
    }

    /// The menu bar's letter `c`: one match opens its menu; several cycle the highlight
    /// without opening anything.
    fn menu_bar_letter(&mut self, form: FormId, c: char) -> bool {
        let matches: Vec<usize> = self
            .forms
            .get(form)
            .and_then(|f| f.menu.as_ref())
            .map(|menu| {
                menu.items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| mnemonic_char(&item.caption) == Some(c))
                    .map(|(index, _)| index)
                    .collect()
            })
            .unwrap_or_default();
        match matches.as_slice() {
            [] => false,
            [only] => {
                self.close_all_popups();
                self.select_bar_item(form, *only, true, true);
                true
            }
            several => {
                let current = self
                    .menu
                    .as_ref()
                    .filter(|mode| mode.form == form)
                    .and_then(|mode| mode.bar);
                let next = several
                    .iter()
                    .copied()
                    .find(|index| current.is_none_or(|current| *index > current))
                    .unwrap_or(several[0]);
                self.select_bar_item(form, next, false, true);
                true
            }
        }
    }
}

// --- Painting --------------------------------------------------------------------------------

/// The state a static popup painting needs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PopupState {
    pub hot: Option<usize>,
    pub selected: Option<usize>,
    pub keyboard: bool,
    /// The open bar item a flat popup joins to.
    pub join: Option<Rect>,
}

/// Paints popup level `level` of the open menu into `cx.rect`.
pub(crate) fn paint_popup<M: Send + 'static>(cx: &mut PaintCx<'_>, ui: &Ui<M>, level: usize) {
    let Some(menu) = ui.level_menu(level) else {
        return;
    };
    let Some(mode) = &ui.menu else { return };
    let join = (mode.source == Source::Bar && mode.bar_open && level == 0)
        .then(|| {
            mode.bar
                .and_then(|index| ui.bar_item_rect(mode.form, index))
        })
        .flatten();
    let state = PopupState {
        hot: mode.levels.get(level).and_then(|l| l.hot),
        selected: None,
        keyboard: mode.keyboard,
        join,
    };
    let show_accel = cx.show_accel;
    cx.show_accel = show_accel || state.keyboard;
    paint_popup_state(
        cx,
        menu,
        cx.rect,
        state,
        ui.menu_font(),
        ui.menu_text_style(),
        &|index| ui.menu_image(index),
    );
    cx.show_accel = show_accel;
}

/// Paints a popup from a state, shared by the live menu loop and the design-time preview.
/// The caller has already set `cx.show_accel`.
pub(crate) fn paint_popup_state<'a, M>(
    cx: &mut PaintCx<'_>,
    menu: &Menu<M>,
    rect: Rect,
    state: PopupState,
    font: Option<&Font>,
    style: TextStyle,
    image_for: &dyn Fn(usize) -> Option<&'a crate::image::Image>,
) {
    let s = cx.scheme;
    // The soft shadow both XP and Vista draw to the right and below a menu (the Windows
    // "show shadows under menus" effect). The alpha ramp is the measured 5-pixel falloff
    // over white: 113, 84, 43, 14, 3 of 255. Classic has no shadow, but the opt-in flat
    // command-bar look draws one at every theme, as VS2002 did on XP.
    let shadow = if cx.command_bar_style.is_flat() {
        command_bar::SHADOW
    } else {
        cx.metrics().menu_shadow.max(0)
    };
    if shadow > 0 {
        let alphas = [113u8, 84, 43, 14, 3];
        for d in 0..shadow {
            let alpha = alphas[(d as usize).min(alphas.len() - 1)];
            let color = Color::new(0, 0, 0, alpha);
            // The strips are inset by their own width at the far ends, following the
            // frame's rounded corners. The right strip runs through the bottom corner;
            // the bottom strip stops at the frame so the corner is not blended twice.
            cx.list().fill_rect(
                Rect::new(rect.right() + d, rect.y + shadow, 1, rect.height),
                color,
            );
            cx.list().fill_rect(
                Rect::new(rect.x + shadow, rect.bottom() + d, rect.width - shadow, 1),
                color,
            );
        }
    }
    if cx.command_bar_style.is_flat() {
        paint_flat_popup(cx, menu, rect, state, font, style, image_for);
        return;
    }
    if !cx.nine_slice_named("Menu.PopupFrame.Normal", rect) {
        cx.list().fill_rect(rect, s.menu);
        cx.edge(rect, Edge::Raised);
    }
    let (rects, _) = popup_layout(menu, font, style, &cx.metrics, false);
    for (i, (item, item_rect)) in menu.items.iter().zip(&rects).enumerate() {
        let r = item_rect.translate(rect.origin());
        paint_item(cx, item, r, state.hot == Some(i));
    }
    // Vista reserves a 32 px icon/check gutter and separates it from the captions with a
    // two-pixel etched line (dark then white). XP has no gutter line.
    if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
        let x = rect.x + cx.metrics().menu_popup_border + cx.metrics().menu_check_column - 6;
        let top = rect.y + first.y;
        let bottom = rect.y + last.bottom();
        cx.nine_slice_named("Menu.Gutter.Normal", Rect::new(x, top, 2, bottom - top));
    }
    if let Some(index) = state.selected
        && let Some(item_rect) = rects.get(index)
    {
        designer_focus(cx, item_rect.translate(rect.origin()).inset(1));
    }
}

fn paint_flat_popup<'a, M>(
    cx: &mut PaintCx<'_>,
    menu: &Menu<M>,
    rect: Rect,
    state: PopupState,
    font: Option<&Font>,
    style: TextStyle,
    image_for: &dyn Fn(usize) -> Option<&'a crate::image::Image>,
) {
    let colors = flat_colors(cx.scheme);
    cx.list().fill_rect(rect, colors.body);
    frame_rect(cx.list(), rect, colors.border);
    let body = rect.inset(command_bar::POPUP_BORDER);
    if body.is_empty() {
        return;
    }
    // The icon column, in the command bar's tint, runs the body's full height.
    cx.list().fill_rect(
        Rect::new(
            body.x,
            body.y,
            command_bar::GUTTER.min(body.width),
            body.height,
        ),
        colors.gutter,
    );
    // An open menu bar title joins the popup: its fill continues through the frame's top
    // row under the title, so the title has no bottom border.
    if let Some(item) = state.join {
        let width = (item.width - 1).clamp(0, (rect.width - 2).max(0));
        cx.list()
            .fill_rect(Rect::new(rect.x + 1, rect.y, width, 1), colors.gutter);
    }
    let (rects, _) = popup_layout(menu, font, style, &cx.metrics, true);
    for (index, (item, item_rect)) in menu.items.iter().zip(&rects).enumerate() {
        let r = item_rect.translate(rect.origin());
        let image = item.image.and_then(image_for);
        paint_flat_item(cx, item, r, state.hot == Some(index), &colors, image);
    }
    if let Some(index) = state.selected
        && let Some(item_rect) = rects.get(index)
    {
        designer_focus(cx, item_rect.translate(rect.origin()).inset(1));
    }
}

fn paint_flat_item<M>(
    cx: &mut PaintCx<'_>,
    item: &MenuItem<M>,
    r: Rect,
    hot: bool,
    colors: &FlatColors,
    image: Option<&crate::image::Image>,
) {
    if item.is_separator() {
        let y = r.y + (r.height / 2).max(0);
        let x = r.x + command_bar::SEPARATOR_INDENT;
        let width = (r.right() - x - 1).max(1);
        cx.list()
            .fill_rect(Rect::new(x, y, width, 1), colors.separator);
        return;
    }
    if hot {
        let highlight = Rect::new(r.x + 1, r.y, (r.width - 2).max(1), r.height);
        cx.list().fill_rect(highlight, colors.hot);
        frame_rect(cx.list(), highlight, colors.hot_border);
    }
    let enabled = item.enabled;
    let box_rect = Rect::new(r.x + 3, r.y + (r.height - 18).max(0) / 2, 18, 18);
    if item.checked {
        cx.list().fill_rect(box_rect, colors.checked);
        frame_rect(cx.list(), box_rect, colors.hot_border);
    }
    let cell = Rect::new(r.x + 4, r.y + (r.height - 16).max(0) / 2, 16, 16);
    if let Some(image) = image {
        if enabled {
            cx.image(cell, image);
        } else {
            cx.disabled_image(cell.origin(), image);
        }
    } else if item.checked {
        let color = if enabled {
            colors.hot_border
        } else {
            colors.disabled
        };
        let (pattern, size) = if item.radio {
            (&BULLET[..], 5)
        } else {
            (&CHECK[..], 7)
        };
        let origin = Point::new(
            box_rect.x + (box_rect.width - size) / 2,
            box_rect.y + (box_rect.height - size) / 2,
        );
        paint_pattern(cx, origin, pattern, Some(color), false);
    }
    let color = if !enabled {
        colors.disabled
    } else if hot {
        colors.hot_text
    } else {
        colors.text
    };
    let (text, underline) = parse_mnemonic(&item.caption);
    let st = cx.menu_style();
    let height = text::measure(cx.text.font, "Wg", st).height;
    let y = r.y + (r.height - height) / 2;
    let origin = Point::new(r.x + command_bar::CHECK_COLUMN, y);
    let item_style = item_style(st, item.default);
    cx.text(origin, &text, color, item_style, underline);
    if let Some(shortcut) = item.shortcut {
        let text = shortcut.to_string();
        let width = cx.measure(&text, st).width;
        let origin = Point::new(r.right() - cx.metrics().menu_arrow_column - width, y);
        cx.text(origin, &text, color, st, None);
    }
    if item.submenu().is_some() {
        let arrow_column = cx.metrics().menu_arrow_column;
        let origin = Point::new(
            r.right() - arrow_column + (arrow_column - 4).max(0) / 2,
            r.y + (r.height - 7) / 2,
        );
        paint_pattern(cx, origin, &ARROW, Some(color), false);
    }
}

fn paint_item<M>(cx: &mut PaintCx<'_>, item: &MenuItem<M>, r: Rect, hot: bool) {
    let s: &Scheme = cx.scheme;
    let metrics = *cx.metrics();
    let themed = cx.part_named("Menu.PopupItem.Normal").is_some();
    if item.is_separator() {
        let y = r.y + r.height / 2 - 1 + metrics.menu_separator_offset;
        let indent = metrics.menu_separator_indent;
        let line = Rect::new(r.x + indent, y, (r.width - indent - 1).max(1), 1);
        if !cx.nine_slice_named("Menu.Separator.Normal", Rect::new(line.x, y, line.width, 2)) {
            cx.list().fill_rect(line, s.button_shadow);
            cx.list()
                .fill_rect(line.translate(Point::new(0, 1)), s.button_highlight);
        }
        return;
    }
    if hot {
        if !cx.nine_slice_named("Menu.PopupItem.Hot", r) {
            cx.list().fill_rect(r, s.highlight);
        }
    } else if themed {
        cx.nine_slice_named("Menu.PopupItem.Normal", r);
    }
    let text_color = if hot {
        cx.scheme
            .roles
            .get("menu_hot_text")
            .copied()
            .unwrap_or_else(|| cx.text_color_named("Menu.PopupItem.Hot", s.highlight_text))
    } else {
        cx.text_color_named("Menu.PopupItem.Normal", s.menu_text)
    };
    // Disabled items: embossed on Classic, flat gray in the XP look.
    let embossed = !item.enabled && !hot && !themed;
    let color = if item.enabled {
        text_color
    } else {
        s.gray_text
    };
    let (text, underline) = parse_mnemonic(&item.caption);
    let st = cx.menu_style();
    let height = text::measure(cx.text.font, "Wg", st).height;
    // Measured on Windows 98: the text cell is a pixel above the middle of the item. XP's
    // taller items center it.
    let y = if themed {
        r.y + (r.height - height) / 2
    } else {
        r.y + (r.height - height) / 2 - 1
    };
    let origin = Point::new(r.x + metrics.menu_check_column, y);
    let item_style = item_style(st, item.default);
    if embossed {
        cx.embossed_text(origin, &text, item_style, underline);
    } else {
        cx.text(origin, &text, color, item_style, underline);
    }
    if let Some(shortcut) = item.shortcut {
        let text = shortcut.to_string();
        let w = cx.measure(&text, st).width;
        let origin = Point::new(r.right() - metrics.menu_arrow_column - w, y);
        if embossed {
            cx.embossed_text(origin, &text, st, None);
        } else {
            cx.text(origin, &text, color, st, None);
        }
    }
    if item.checked {
        let mark = if embossed { None } else { Some(color) };
        if themed {
            let cell = Rect::new(
                r.x + (metrics.menu_check_column - 13).max(0) / 2,
                r.y + (r.height - 13).max(0) / 2,
                13,
                13,
            );
            let name = match (item.radio, hot) {
                (true, true) => "Menu.RadioMark.Hot",
                (true, false) => "Menu.RadioMark.Normal",
                (false, true) => "Menu.CheckMark.Hot",
                (false, false) => "Menu.CheckMark.Normal",
            };
            cx.nine_slice_named(name, cell);
        } else {
            let cell = r.origin() + CHECK_ORIGIN;
            if item.radio {
                paint_pattern(cx, cell + Point::new(1, 1), &BULLET, mark, embossed);
            } else {
                paint_pattern(cx, cell, &CHECK, mark, embossed);
            }
        }
    }
    if item.submenu().is_some() {
        let arrow = Rect::new(
            r.right() - metrics.menu_arrow_column + (metrics.menu_arrow_column - 5).max(0) / 2,
            r.y + (r.height - 9).max(0) / 2,
            5,
            9,
        );
        if !cx.nine_slice_named("Menu.SubmenuArrow.Normal", arrow) {
            let origin = Point::new(r.right() - ARROW_COLUMN + 11, r.y + 4);
            let mark = if embossed { None } else { Some(color) };
            paint_pattern(cx, origin, &ARROW, mark, embossed);
        }
    }
}

/// A 7×7 check mark, as Win32's `DFCS_MENUCHECK`.
const CHECK: [&str; 7] = [
    "......#", ".....##", "#...###", "##.###.", "#####..", ".###...", "..#....",
];
/// A round bullet, as `DFCS_MENUBULLET`.
const BULLET: [&str; 5] = [".###.", "#####", "#####", "#####", ".###."];
/// A submenu arrow, as `DFCS_MENUARROW`.
const ARROW: [&str; 7] = ["#...", "##..", "###.", "####", "###.", "##..", "#..."];

/// Draws a pixel pattern with its top-left corner at `origin`, in `color`, or embossed
/// when disabled.
fn paint_pattern(
    cx: &mut PaintCx<'_>,
    origin: Point,
    rows: &[&str],
    color: Option<Color>,
    embossed: bool,
) {
    let s = cx.scheme;
    let draw = |offset: Point, color: Color, list: &mut crate::render::DrawList| {
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.bytes().enumerate() {
                if c == b'#' {
                    let p = origin + offset + Point::new(x as i32, y as i32);
                    list.fill_rect(Rect::new(p.x, p.y, 1, 1), color);
                }
            }
        }
    };
    if embossed {
        draw(Point::new(1, 1), s.button_highlight, cx.list());
        draw(Point::default(), s.button_shadow, cx.list());
    } else if let Some(color) = color {
        draw(Point::default(), color, cx.list());
    }
}

/// The state a static menu-bar painting needs: the hot item, the open item, an optional
/// designer selection, and whether accel underlines show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BarState {
    pub hot: Option<usize>,
    pub open: Option<usize>,
    pub selected: Option<usize>,
    pub keyboard: bool,
}

/// Paints `form`'s menu bar into `bar` (host coordinates).
pub(crate) fn paint_bar<M: Send + 'static>(
    cx: &mut PaintCx<'_>,
    ui: &Ui<M>,
    form: FormId,
    bar: Rect,
) {
    let Some(f) = ui.forms.get(form) else { return };
    let (Some(menu), Some(layout)) = (
        &f.menu,
        f.menu_bar(
            bar.width,
            &ui.metrics(),
            ui.menu_font(),
            ui.menu_text_style(),
        ),
    ) else {
        return;
    };
    let mode = ui
        .menu
        .as_ref()
        .filter(|m| m.form == form && m.source == Source::Bar);
    let hover = ui
        .menu_hover
        .filter(|(hover_form, _)| *hover_form == form)
        .map(|(_, index)| index)
        .filter(|_| ui.menu.is_none());
    let state = BarState {
        hot: mode.and_then(|m| m.bar).or(hover),
        open: mode.filter(|m| m.bar_open).and_then(|m| m.bar),
        selected: None,
        keyboard: mode.is_some_and(|m| m.keyboard),
    };
    let show_accel = cx.show_accel;
    cx.show_accel = show_accel || state.keyboard;
    paint_bar_state(cx, menu, &layout, bar, state);
    cx.show_accel = show_accel;
    // A maximized MDI child shows its system-menu icon and caption buttons in the bar, as
    // Win32 does: the icon before the first title, the buttons at the right end.
    if let Some(icon) = &f.menu_bar_icon {
        let cell = MENU_ICON_CELL.min(bar.height.max(0));
        let size = icon.size();
        let icon_rect = Rect::new(
            bar.x + (cell - size.width.min(cell)) / 2,
            bar.y + (bar.height - size.height) / 2,
            size.width,
            size.height,
        );
        cx.image(icon_rect, icon);
    }
    if !f.menu_bar_buttons.is_empty() {
        let hover = ui
            .menu_button_hover
            .filter(|(hover_form, _)| *hover_form == form)
            .map(|(_, index)| index);
        for (index, (button, rect)) in f
            .menu_bar_buttons
            .iter()
            .zip(bar_button_rects(bar, f.menu_bar_buttons.len()))
            .enumerate()
        {
            let caption = match button.kind {
                MenuBarButtonKind::Minimize => crate::frame::CaptionButton::Minimize,
                MenuBarButtonKind::Maximize => crate::frame::CaptionButton::Maximize,
                MenuBarButtonKind::Restore => crate::frame::CaptionButton::Restore,
                MenuBarButtonKind::Close => crate::frame::CaptionButton::Close,
            };
            crate::frame::paint_caption_button(
                cx,
                rect,
                caption,
                caption.part(),
                false,
                hover == Some(index),
                true,
                true,
            );
        }
    }
}

/// Paints a menu bar from a state, shared by the live menu loop and the design-time
/// preview. The caller has already set `cx.show_accel`.
pub(crate) fn paint_bar_state<M>(
    cx: &mut PaintCx<'_>,
    menu: &Menu<M>,
    layout: &BarLayout,
    bar: Rect,
    state: BarState,
) {
    if cx.command_bar_style.is_flat() {
        paint_flat_bar(cx, menu, layout, bar, state);
        return;
    }
    let s = cx.scheme;
    let themed_bar = cx.nine_slice_named("Menu.Bar.Normal", bar);
    if !themed_bar {
        cx.list().fill_rect(bar, s.menu);
    }
    let bar_text = cx.text_color_named("Menu.Bar.Normal", s.menu_text);
    let metrics = *cx.metrics();
    for (i, (item, rect)) in menu.items.iter().zip(&layout.items).enumerate() {
        let r = rect.translate(bar.origin());
        let hot = state.hot == Some(i);
        let open = state.open == Some(i);
        // Win98/2000: a thin raised frame on the hot item, sunken while its menu is open.
        // XP paints the measured flat blue highlight over the item. Vista shows the
        // rounded light-blue glow on hover and a pressed box while the menu is open.
        let part = if open {
            "Menu.BarItem.Pressed"
        } else {
            "Menu.BarItem.Hot"
        };
        if hot && !cx.nine_slice_named(part, r) {
            if open {
                cx.edge(r, Edge::SunkenThin);
            } else {
                cx.edge(r, Edge::RaisedThin);
            }
        }
        let (text, underline) = parse_mnemonic(&item.caption);
        let shift = i32::from(open && !themed_bar);
        // Classic's two menu-line measurements place the 13 px text cell 3 px into an
        // open item and 2 px into a cold one; themed bars keep their measured offset.
        let text_y = if themed_bar { 1 } else { 2 };
        let origin = Point::new(r.x + metrics.menu_bar_padding + shift, r.y + text_y + shift);
        let color = if !item.enabled {
            s.gray_text
        } else if hot && themed_bar {
            cx.scheme
                .roles
                .get("menu_hot_text")
                .copied()
                // XP's selected menu title uses the scheme's highlight text: white in Blue
                // and Olive Green, black in Silver (measured on the Notepad File menus).
                .unwrap_or_else(|| cx.text_color_named(part, s.highlight_text))
        } else {
            bar_text
        };
        // A themed bar measures and draws every item in the menu font. Using the UI font
        // for the cold state and the menu font for the hot one (Vista's are 8 pt and 9 pt)
        // made the label change size and drop a pixel when hovered.
        if themed_bar {
            cx.text(origin, &text, color, cx.menu_style(), underline);
        } else {
            cx.caption_text(origin, &text, color, item.enabled, underline);
        }
    }
    if let Some(index) = state.selected
        && let Some(rect) = layout.items.get(index)
    {
        designer_focus(cx, rect.translate(bar.origin()));
    }
}

/// Paints a flat menu bar: a command-bar tint, a pale highlight with a selection border on
/// the hot item, and an open title framed on three sides and joined to its popup.
fn paint_flat_bar<M>(
    cx: &mut PaintCx<'_>,
    menu: &Menu<M>,
    layout: &BarLayout,
    bar: Rect,
    state: BarState,
) {
    let colors = flat_colors(cx.scheme);
    cx.list().fill_rect(bar, colors.bar);
    let metrics = *cx.metrics();
    for (index, (item, rect)) in menu.items.iter().zip(&layout.items).enumerate() {
        let r = rect.translate(bar.origin());
        let hot = state.hot == Some(index);
        let open = state.open == Some(index);
        if open {
            let body = Rect::new(r.x, r.y, r.width, (bar.bottom() - r.y).max(1));
            cx.list().fill_rect(body, colors.gutter);
            cx.list()
                .fill_rect(Rect::new(body.x, body.y, body.width, 1), colors.border);
            cx.list()
                .fill_rect(Rect::new(body.x, body.y, 1, body.height), colors.border);
            cx.list().fill_rect(
                Rect::new(body.right() - 1, body.y, 1, body.height),
                colors.border,
            );
        } else if hot {
            cx.list().fill_rect(r, colors.hot);
            frame_rect(cx.list(), r, colors.hot_border);
        }
        let (text, underline) = parse_mnemonic(&item.caption);
        let st = cx.menu_style();
        let height = text::measure(cx.text.font, "Wg", st).height;
        let origin = Point::new(
            r.x + metrics.menu_bar_padding,
            r.y + (r.height - height) / 2,
        );
        let color = if item.enabled {
            colors.text
        } else {
            colors.disabled
        };
        cx.text(origin, &text, color, st, underline);
    }
    if let Some(index) = state.selected
        && let Some(rect) = layout.items.get(index)
    {
        designer_focus(cx, rect.translate(bar.origin()));
    }
}

/// A dotted designer selection outline, drawn even when the window is not showing focus
/// rectangles.
fn designer_focus(cx: &mut PaintCx<'_>, rect: Rect) {
    let show = cx.show_focus;
    cx.show_focus = true;
    cx.focus_rect(rect);
    cx.show_focus = show;
}

/// A form's menu bar layout, cached per width.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BarLayout {
    pub width: i32,
    pub items: Vec<Rect>,
    pub height: i32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tiny_font;

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Open,
        Save,
        Exit,
        Recent,
    }

    fn file_menu() -> Menu<Msg> {
        Menu::new()
            .item(
                MenuItem::new("&Open...")
                    .with_shortcut(Shortcut::ctrl('o'))
                    .on_click(Msg::Open),
            )
            .item(
                MenuItem::new("&Save")
                    .with_shortcut(Shortcut::ctrl('S'))
                    .on_click(Msg::Save),
            )
            .submenu(
                "&Recent",
                Menu::new().item(MenuItem::new("&1 a.txt").on_click(Msg::Recent)),
            )
            .separator()
            .item(MenuItem::new("E&xit").on_click(Msg::Exit))
    }

    #[test]
    fn shortcuts_are_found_in_submenus_and_print_like_windows() {
        let menu = Menu::new().submenu("&File", file_menu());
        let found = menu.find_shortcut(Shortcut::ctrl('s')).unwrap();
        assert_eq!(found.caption(), "&Save");
        assert_eq!(Shortcut::ctrl('s').to_string(), "Ctrl+S");
        assert_eq!(Shortcut::key(Key::F(5)).to_string(), "F5");
        assert_eq!(
            Shortcut::new(Key::Delete, Modifiers::SHIFT).to_string(),
            "Shift+Del"
        );
    }

    #[test]
    fn disabled_items_have_no_shortcut() {
        let menu = Menu::new().item(
            MenuItem::new("&Save")
                .with_shortcut(Shortcut::ctrl('s'))
                .enabled(false)
                .on_click(Msg::Save),
        );
        assert!(menu.find_shortcut(Shortcut::ctrl('s')).is_none());
    }

    #[test]
    fn popup_layout_stacks_items_and_separators() {
        let font = tiny_font();
        let (rects, size) = popup_layout(
            &file_menu(),
            Some(&font),
            TextStyle::default(),
            &ThemeMetrics::default(),
            false,
        );
        assert_eq!(rects.len(), 5);
        assert_eq!(rects[0].y, POPUP_BORDER);
        let m = ThemeMetrics::default();
        assert_eq!(rects[1].y, POPUP_BORDER + m.menu_item_height);
        assert_eq!(rects[3].height, m.menu_separator_height);
        assert_eq!(
            size.height,
            2 * POPUP_BORDER + 4 * m.menu_item_height + m.menu_separator_height
        );
        assert!(rects.iter().all(|r| r.width == rects[0].width));
    }

    #[test]
    fn the_bar_wraps_when_narrow() {
        let font = tiny_font();
        let bar: Menu<Msg> = Menu::new()
            .submenu("&File", Menu::new())
            .submenu("&Edit", Menu::new())
            .submenu("&View", Menu::new());
        let (wide, h1) = bar_layout(
            &bar,
            500,
            18,
            Some(&font),
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        assert!(wide.iter().all(|r| r.y == 0 && r.height == 18));
        assert_eq!(h1, 19);
        let width = wide[0].width + wide[1].width;
        let (narrow, h2) = bar_layout(
            &bar,
            width,
            18,
            Some(&font),
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        assert_eq!(narrow[2].y, 18);
        assert_eq!(narrow[2].x, 0);
        assert_eq!(h2, 37);
    }
}
