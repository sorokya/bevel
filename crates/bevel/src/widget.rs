//! The widget model (DESIGN.md §3.2, §4): retained widgets addressed by typed handles, laid
//! out with bounds, anchors, align and autosize.

use std::{any::Any, fmt, hash::Hash, marker::PhantomData, ops::BitOr};

use crate::{
    command_bar::CommandBarStyle,
    geometry::{Point, Rect, Size},
    input::KeyEvent,
    text::Font,
    theme::ThemeMetrics,
};

slotmap::new_key_type! {
    /// Identifies a widget in the [`Ui`](crate::Ui). Obtain it from [`Handle::id`], or from
    /// [`Ui::focused`](crate::Ui::focused) and [`Ui::hovered`](crate::Ui::hovered), to compare
    /// against widget handles.
    pub struct WidgetId;
}

/// A typed reference to a widget in the [`Ui`](crate::Ui). Use it with `ui[handle]` to read or
/// change the widget.
pub struct Handle<W> {
    pub(crate) id: WidgetId,
    marker: PhantomData<fn() -> W>,
}

impl<W> Handle<W> {
    pub(crate) fn new(id: WidgetId) -> Self {
        Self {
            id,
            marker: PhantomData,
        }
    }

    /// The widget's untyped id, for comparing with [`Ui::focused`](crate::Ui::focused) or
    /// [`Ui::hovered`](crate::Ui::hovered).
    pub fn id(&self) -> WidgetId {
        self.id
    }
}

impl<W> From<Handle<W>> for WidgetId {
    fn from(handle: Handle<W>) -> Self {
        handle.id
    }
}

impl<W> Clone for Handle<W> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<W> Copy for Handle<W> {}
impl<W> PartialEq for Handle<W> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<W> Eq for Handle<W> {}
impl<W> Hash for Handle<W> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}
impl<W> fmt::Debug for Handle<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Handle<{}>({:?})", std::any::type_name::<W>(), self.id)
    }
}

/// Which edges of its parent a widget keeps a fixed distance to when the parent resizes
/// (VCL's `Anchors`). Combine with `|`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Anchors(u8);

impl Anchors {
    /// Anchored to no edge: the widget keeps its size and relative position.
    pub const NONE: Anchors = Anchors(0);
    /// Keeps the distance to the parent's left edge.
    pub const LEFT: Anchors = Anchors(1);
    /// Keeps the distance to the parent's top edge.
    pub const TOP: Anchors = Anchors(2);
    /// Keeps the distance to the parent's right edge.
    pub const RIGHT: Anchors = Anchors(4);
    /// Keeps the distance to the parent's bottom edge.
    pub const BOTTOM: Anchors = Anchors(8);
    /// All four edges: the widget resizes with its parent.
    pub const ALL: Anchors = Anchors(15);

    /// Whether every edge in `other` is anchored.
    pub const fn contains(self, other: Anchors) -> bool {
        self.0 & other.0 == other.0
    }
}

impl Default for Anchors {
    /// `LEFT | TOP`: the widget stays put.
    fn default() -> Self {
        Anchors::LEFT | Anchors::TOP
    }
}

impl BitOr for Anchors {
    type Output = Anchors;
    fn bitor(self, other: Anchors) -> Anchors {
        Anchors(self.0 | other.0)
    }
}

/// Docks a widget to an edge of its parent (VCL's `Align`).
///
/// Aligned widgets take their space from what is left of the parent's client area, in
/// creation order: first every `Top` widget, then `Bottom`, `Left`, `Right`, and finally
/// `Client`, which fills the rest. Anchors don't apply to aligned widgets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// Positioned by its bounds and anchors.
    #[default]
    None,
    /// Full width at the top; keeps its height.
    Top,
    /// Full width at the bottom; keeps its height.
    Bottom,
    /// Full height at the left; keeps its width.
    Left,
    /// Full height at the right; keeps its width.
    Right,
    /// Fills the space the other aligned widgets leave.
    Client,
}

/// Limits on a widget's size (VCL's `Constraints`). Zero means no limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Constraints {
    /// The smallest width, in logical pixels.
    pub min_width: i32,
    /// The smallest height, in logical pixels.
    pub min_height: i32,
    /// The largest width, in logical pixels; zero means no limit.
    pub max_width: i32,
    /// The largest height, in logical pixels; zero means no limit.
    pub max_height: i32,
}

impl Constraints {
    pub(crate) fn apply(&self, size: Size) -> Size {
        let clamp = |value: i32, min: i32, max: i32| {
            let value = if max > 0 { value.min(max) } else { value };
            value.max(min)
        };
        Size::new(
            clamp(size.width, self.min_width, self.max_width),
            clamp(size.height, self.min_height, self.max_height),
        )
    }
}

/// State every widget has.
#[derive(Debug, Clone)]
pub struct Base {
    pub(crate) bounds: Rect,
    pub(crate) anchors: Anchors,
    /// The parent's client size when the bounds were set: anchors keep distances relative to
    /// it. `None` until the next layout fills it in.
    pub(crate) design_parent: Option<Size>,
    pub(crate) align: Align,
    pub(crate) auto_size: bool,
    pub(crate) constraints: Constraints,
    pub(crate) enabled: bool,
    pub(crate) visible: bool,
    /// Whether mouse input passes through this widget to whatever is beneath it.
    pub(crate) mouse_transparent: bool,
    /// Position among the siblings in tab order; `None` keeps creation order.
    pub(crate) tab_order: Option<i32>,
    /// Whether Tab stops at the widget; `None` uses the widget's default.
    pub(crate) tab_stop: Option<bool>,
    /// Whether this widget is a focus scope: Tab stays inside its subtree.
    pub(crate) focus_scope: bool,
    /// Order siblings by their laid-out position for Tab navigation.
    pub(crate) visual_tab_order: bool,
    /// The accessible name, overriding the widget's caption-derived name.
    pub(crate) accessible_name: Option<String>,
    /// The accessible description, shown to assistive technology without being a tooltip.
    pub(crate) accessible_description: Option<String>,
    /// Starts a new keyboard group for the arrow keys (Win32's `WS_GROUP`): the plain
    /// arrow keys move the focus among the controls from here to the next group.
    pub(crate) group: bool,
    /// The size of the last layout, which align, anchors and constraints may make differ
    /// from the bounds'.
    pub(crate) laid_out: Option<Size>,
    /// A face this widget draws its text with, instead of the app/theme UI face. Fonts are
    /// app-supplied (DESIGN.md §9.2); a memo in an editor uses a fixed-width face here.
    pub(crate) font: Option<Font>,
    /// The point size for [`font`](Self::font); `None` keeps the theme's UI size.
    pub(crate) font_size: Option<u16>,
    /// Whether this widget prefers the bundled fixed-width face when `font` is unset
    /// (`Memo::monospace`). With `bundled-fonts` and no app font it selects the bundled mono
    /// role at 10 pt; an app-supplied font keeps the normal inheritance.
    pub(crate) monospace: bool,
    /// The tooltip text shown after the pointer rests on the widget (`TTM`'s tool text).
    pub(crate) hint: String,
    /// Rich tooltip content (lines and an optional picture). Overrides `hint`.
    pub(crate) tooltip: Option<crate::tooltip::Tooltip>,
    /// A pointer shape the app set for this widget, overriding the widget's own choice.
    pub(crate) cursor: Option<Cursor>,
}

impl Default for Base {
    fn default() -> Self {
        Self {
            bounds: Rect::new(0, 0, 75, 25),
            anchors: Anchors::default(),
            design_parent: None,
            align: Align::None,
            auto_size: false,
            constraints: Constraints::default(),
            enabled: true,
            visible: true,
            mouse_transparent: false,
            tab_order: None,
            tab_stop: None,
            focus_scope: false,
            visual_tab_order: false,
            accessible_name: None,
            accessible_description: None,
            group: false,
            laid_out: None,
            font: None,
            font_size: None,
            monospace: false,
            hint: String::new(),
            tooltip: None,
            cursor: None,
        }
    }
}

impl Base {
    /// The widget's text style: `base` with the widget's own point size when it has one.
    pub(crate) fn text_style(&self, base: crate::text::TextStyle) -> crate::text::TextStyle {
        match self.font_size {
            Some(size) => crate::text::TextStyle { size, ..base },
            None => base,
        }
    }

    /// The widget's size: as laid out, or its bounds' before the first layout. Use it
    /// rather than the bounds for anything the widget computes from its size.
    pub(crate) fn size(&self) -> Size {
        self.laid_out.unwrap_or(self.bounds.size())
    }

    pub(crate) fn with_size(width: i32, height: i32) -> Self {
        Self {
            bounds: Rect::new(0, 0, width, height),
            ..Self::default()
        }
    }

    /// The widget's rectangle inside a parent client area of `parent` size, from its bounds
    /// (with `size` in place of the bounds' size) and anchors.
    pub(crate) fn anchored(&self, parent: Size, size: Size) -> Rect {
        let design = self.design_parent.unwrap_or(parent);
        let (dw, dh) = (parent.width - design.width, parent.height - design.height);
        let b = self.bounds;
        let a = self.anchors;
        let (x, width) = axis(
            b.x,
            size.width,
            dw,
            a.contains(Anchors::LEFT),
            a.contains(Anchors::RIGHT),
        );
        let (y, height) = axis(
            b.y,
            size.height,
            dh,
            a.contains(Anchors::TOP),
            a.contains(Anchors::BOTTOM),
        );
        Rect::new(x, y, width.max(0), height.max(0))
    }
}

/// Applies anchoring along one axis: `delta` is how much the parent grew.
fn axis(position: i32, size: i32, delta: i32, near: bool, far: bool) -> (i32, i32) {
    match (near, far) {
        (true, true) => (position, size + delta),
        (false, true) => (position + delta, size),
        // Anchored to neither edge: keep the same relative position (VCL behavior).
        (false, false) => (position + delta / 2, size),
        (true, false) => (position, size),
    }
}

/// Adds the builder and setter methods every widget shares.
macro_rules! common_widget_methods {
    () => {
        /// Position and size in logical pixels, relative to the parent's top-left corner.
        pub fn bounds(mut self, x: i32, y: i32, width: i32, height: i32) -> Self {
            self.base.bounds = $crate::geometry::Rect::new(x, y, width, height);
            self
        }

        /// Which parent edges the widget follows when the parent resizes.
        pub fn anchors(mut self, anchors: $crate::widget::Anchors) -> Self {
            self.base.anchors = anchors;
            self
        }

        /// Docks the widget to an edge of its parent.
        pub fn align(mut self, align: $crate::widget::Align) -> Self {
            self.base.align = align;
            self
        }

        /// Sizes the widget to its content.
        pub fn auto_size(mut self, auto_size: bool) -> Self {
            self.base.auto_size = auto_size;
            self
        }

        /// Minimum and maximum size.
        pub fn constraints(mut self, constraints: $crate::widget::Constraints) -> Self {
            self.base.constraints = constraints;
            self
        }

        /// Enables or disables the widget: a disabled widget ignores input and draws grayed.
        pub fn enabled(mut self, enabled: bool) -> Self {
            self.base.enabled = enabled;
            self
        }

        /// Shows or hides the widget.
        pub fn visible(mut self, visible: bool) -> Self {
            self.base.visible = visible;
            self
        }

        /// Lets mouse input pass through this widget to the widget beneath it.
        /// The widget still paints normally.
        pub fn mouse_transparent(mut self, transparent: bool) -> Self {
            self.base.mouse_transparent = transparent;
            self
        }

        /// Position among its siblings when tabbing; lower comes first. Widgets without one
        /// keep creation order.
        pub fn tab_order(mut self, tab_order: i32) -> Self {
            self.base.tab_order = Some(tab_order);
            self
        }

        /// Whether the Tab key stops at the widget.
        pub fn tab_stop(mut self, tab_stop: bool) -> Self {
            self.base.tab_stop = Some(tab_stop);
            self
        }

        /// Makes this widget a focus scope: Tab cycles inside its subtree.
        pub fn focus_scope(mut self, focus_scope: bool) -> Self {
            self.base.focus_scope = focus_scope;
            self
        }

        /// Orders descendants by their laid-out position for Tab navigation.
        pub fn visual_tab_order(mut self, visual: bool) -> Self {
            self.base.visual_tab_order = visual;
            self
        }

        /// Sets an accessible name that overrides the widget's caption-derived name.
        pub fn with_accessible_name(mut self, name: impl Into<String>) -> Self {
            self.base.accessible_name = Some(name.into());
            self
        }

        /// Sets an accessible description for assistive technology, separate from the
        /// tooltip. A widget can have help for screen readers without showing a tooltip.
        pub fn with_accessible_description(mut self, description: impl Into<String>) -> Self {
            self.base.accessible_description = Some(description.into());
            self
        }

        /// Starts a new keyboard group for the plain arrow keys (Win32's `WS_GROUP`): they
        /// move the focus among the controls from here to the next group, not across
        /// groups. Tab still crosses groups. The first control of a form or container
        /// starts a group implicitly.
        pub fn start_group(mut self, group: bool) -> Self {
            self.base.group = group;
            self
        }

        /// Whether the widget starts a new arrow-key group (`WS_GROUP`).
        pub fn starts_group(&self) -> bool {
            self.base.group
        }

        /// [`start_group`](Self::start_group) without a builder.
        pub fn set_start_group(&mut self, group: bool) {
            self.base.group = group;
        }

        /// Moves and resizes the widget. Anchors then keep its distances relative to the
        /// parent's current size, as in VCL.
        pub fn set_bounds(&mut self, x: i32, y: i32, width: i32, height: i32) {
            self.base.bounds = $crate::geometry::Rect::new(x, y, width, height);
            self.base.design_parent = None;
        }

        /// Sets which parent edges the widget follows when the parent resizes.
        pub fn set_anchors(&mut self, anchors: $crate::widget::Anchors) {
            self.base.anchors = anchors;
            self.base.design_parent = None;
        }

        /// Sets the parent edge the widget docks to.
        pub fn set_align(&mut self, align: $crate::widget::Align) {
            self.base.align = align;
        }

        /// Sets whether the widget is sized to its content.
        pub fn set_auto_size(&mut self, auto_size: bool) {
            self.base.auto_size = auto_size;
        }

        /// Sets the minimum and maximum sizes the layout may give the widget.
        pub fn set_constraints(&mut self, constraints: $crate::widget::Constraints) {
            self.base.constraints = constraints;
        }

        /// Enables or disables the widget.
        pub fn set_enabled(&mut self, enabled: bool) {
            self.base.enabled = enabled;
        }

        /// Whether the widget is enabled.
        pub fn is_enabled(&self) -> bool {
            self.base.enabled
        }

        /// Shows or hides the widget.
        pub fn set_visible(&mut self, visible: bool) {
            self.base.visible = visible;
        }

        /// Whether mouse input passes through this widget.
        pub fn is_mouse_transparent(&self) -> bool {
            self.base.mouse_transparent
        }

        /// Sets whether mouse input passes through this widget.
        pub fn set_mouse_transparent(&mut self, transparent: bool) {
            self.base.mouse_transparent = transparent;
        }

        /// Whether the widget is visible.
        pub fn is_visible(&self) -> bool {
            self.base.visible
        }

        /// Sets the widget's position among its siblings when tabbing.
        pub fn set_tab_order(&mut self, tab_order: i32) {
            self.base.tab_order = Some(tab_order);
        }

        /// Sets whether the Tab key stops at the widget.
        pub fn set_tab_stop(&mut self, tab_stop: bool) {
            self.base.tab_stop = Some(tab_stop);
        }

        /// Sets whether this widget is a focus scope.
        pub fn set_focus_scope(&mut self, focus_scope: bool) {
            self.base.focus_scope = focus_scope;
        }

        /// Sets whether descendants are ordered by laid-out position for Tab navigation.
        pub fn set_visual_tab_order(&mut self, visual: bool) {
            self.base.visual_tab_order = visual;
        }

        /// Sets an accessible name that overrides the widget's caption-derived name.
        pub fn set_accessible_name(&mut self, name: impl Into<String>) {
            self.base.accessible_name = Some(name.into());
        }

        /// The accessible name override, if any.
        pub fn accessible_name(&self) -> Option<&str> {
            self.base.accessible_name.as_deref()
        }

        /// Sets an accessible description separate from the tooltip.
        pub fn set_accessible_description(&mut self, description: impl Into<String>) {
            self.base.accessible_description = Some(description.into());
        }

        /// The accessible description override, if any.
        pub fn accessible_description(&self) -> Option<&str> {
            self.base.accessible_description.as_deref()
        }

        /// Draws this widget's text with `font` instead of the app/theme UI face, for
        /// example a fixed-width face in a code editor. The app supplies and licenses the
        /// font (DESIGN.md §9.2).
        pub fn font(mut self, font: $crate::Font) -> Self {
            self.base.font = Some(font);
            self
        }

        /// The point size of [`font`](Self::font); the theme's UI size when not set.
        pub fn font_size(mut self, size: u16) -> Self {
            self.base.font_size = Some(size);
            self
        }

        /// Draws this widget's text with `font` instead of the app or theme UI face.
        pub fn set_font(&mut self, font: $crate::Font) {
            self.base.font = Some(font);
        }

        /// Sets the point size of the widget's own font.
        pub fn set_font_size(&mut self, size: u16) {
            self.base.font_size = Some(size);
        }

        /// The tooltip text shown after the pointer rests on the widget.
        pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
            self.base.hint = hint.into();
            self
        }

        /// Sets the tooltip text without sending a message.
        pub fn set_hint(&mut self, hint: impl Into<String>) {
            self.base.hint = hint.into();
        }

        /// The widget's tooltip text.
        pub fn hint(&self) -> &str {
            &self.base.hint
        }

        /// A rich tooltip with text lines and an optional picture, shown after the pointer
        /// rests on the widget. It overrides [`with_hint`](Self::with_hint).
        pub fn with_tooltip(mut self, tooltip: $crate::Tooltip) -> Self {
            self.base.tooltip = Some(tooltip);
            self
        }

        /// Sets or clears the widget's rich tooltip without sending a message. Changes show
        /// on the next hover.
        pub fn set_tooltip(&mut self, tooltip: Option<$crate::Tooltip>) {
            self.base.tooltip = tooltip;
        }

        /// The widget's rich tooltip, if one is set.
        pub fn tooltip(&self) -> Option<&$crate::Tooltip> {
            self.base.tooltip.as_ref()
        }

        /// Sets the pointer shape shown while the pointer is over this widget, overriding
        /// the widget's own choice. Use [`Canvas::set_cursor`](crate::Canvas::set_cursor)
        /// or this setter to change it while the app runs.
        pub fn cursor_shape(mut self, cursor: $crate::Cursor) -> Self {
            self.base.cursor = Some(cursor);
            self
        }

        /// Sets the pointer shape shown over this widget without sending a message.
        pub fn set_cursor_shape(&mut self, cursor: $crate::Cursor) {
            self.base.cursor = Some(cursor);
        }
    };
}
pub(crate) use common_widget_methods;

/// What happened with the pointer, relative to one widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerKind {
    Enter,
    Leave,
    Down,
    Up,
    Move,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerEvent {
    pub kind: PointerKind,
    /// Position relative to the widget's top-left corner.
    pub position: Point,
    /// Whether the position is inside the widget (and not clipped away by a parent).
    pub inside: bool,
    /// For `Down`: 1 for a single click, 2 for a double click, 3 for a triple click.
    pub clicks: u8,
    /// Whether Shift was held.
    pub shift: bool,
    /// Whether Ctrl was held.
    pub ctrl: bool,
    /// Whether Alt was held.
    pub alt: bool,
    /// Whether the Windows, Command or Super key was held.
    pub logo: bool,
    /// For `Down` and `Up`: the button. Widgets other than Canvas and Viewport only get the
    /// left button's.
    pub button: crate::input::MouseButton,
}

impl PointerEvent {
    /// The platform command modifier was held: Command on macOS, Ctrl elsewhere.
    pub fn command(&self) -> bool {
        crate::input::Modifiers {
            shift: self.shift,
            ctrl: self.ctrl,
            alt: self.alt,
            logo: self.logo,
        }
        .command()
    }
}

/// A turn of the mouse wheel, or a touchpad's two-finger scroll, as widgets get it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WheelEvent {
    /// Lines (or, sideways, columns) to scroll, already converted from notches using
    /// [`Ui::wheel_lines`](crate::Ui::wheel_lines) and with fractional high-resolution
    /// deltas accumulated across events. The vertical wheel is positive away from the
    /// user, which scrolls up (`WM_MOUSEWHEEL`); the horizontal one is positive to the
    /// right, which scrolls right (`WM_MOUSEHWHEEL`).
    pub lines: i32,
    /// Whether this is the horizontal wheel: a tilt wheel, a sideways swipe, or Shift and
    /// the wheel on macOS, where the system turns it sideways.
    pub horizontal: bool,
    pub modifiers: crate::input::Modifiers,
}

/// Lets a widget send messages, ask for a repaint and use the clipboard while handling an
/// event.
pub struct EventCx<'a, M> {
    pub(crate) queue: &'a mut std::collections::VecDeque<M>,
    pub(crate) redraw: bool,
    /// Text to put on the clipboard.
    pub(crate) copy: Option<String>,
    /// The widget asked for the clipboard's text, delivered through `WidgetImpl::paste`.
    pub(crate) paste: bool,
    /// Messages for other widgets in the same form (radio button groups).
    pub(crate) notify: Option<Notify>,
    /// The font text is drawn with, for measuring.
    pub(crate) font: Option<&'a Font>,
    /// The active theme's UI text style (face role, point size, weight).
    pub(crate) style: crate::text::TextStyle,
    /// The active theme's menu text style, for a widget that measures menu items.
    pub(crate) menu_style: crate::text::TextStyle,
    /// What the widget asked for about its popup.
    pub(crate) popup: Option<crate::popup::PopupRequest>,
    /// A timer to start (`Some(None)` stops it).
    pub(crate) timer: Option<Option<std::time::Duration>>,
    /// A popup menu to show at a widget-relative point.
    pub(crate) menu: Option<(crate::menu::Menu<M>, Point)>,
    /// A menu owned by this widget: its items carry commands, and choosing one calls the
    /// widget's `menu_command`.
    pub(crate) widget_menu: Option<(crate::menu::Menu<M>, Rect, crate::popup::Placement)>,
    /// Whether the clipboard has text, for a built-in menu's Paste item.
    pub(crate) clipboard_has_text: bool,
    /// Lines one mouse-wheel notch scrolls, copied from `Ui::wheel_lines` for widgets that
    /// step by notches (a closed combo box).
    pub(crate) wheel_lines: i32,
    /// Whether the active theme is Vista's; its edit controls have Ctrl+A, XP's do not.
    pub(crate) vista: bool,
    /// The active theme's layout metrics, or Classic's when no data theme is set.
    pub(crate) metrics: ThemeMetrics,
    /// The widget's rectangle origin relative to its form's client area.
    pub(crate) widget_origin: Point,
    /// The active frame geometry, for a widget that draws or hit-tests a window frame.
    pub(crate) frame: crate::frame::FrameSizes,
    /// Flat command bars, or the theme's native menus and toolbars.
    pub(crate) command_bar_style: CommandBarStyle,
    /// The app's built-in string table.
    pub(crate) strings: &'a crate::strings::Strings,
    /// The date controls' locale.
    pub(crate) locale: &'a crate::strings::Locale,
    /// Whether an ancestor can scroll (a scroll box with active bars), for widgets that pan
    /// their own content and prefer scrolling the container when it can.
    pub(crate) can_scroll_parent: bool,
    /// A scroll delta for the widget's nearest scrollable ancestor, applied after its event.
    pub(crate) scroll_parent: Point,
}

impl<'a, M> EventCx<'a, M> {
    pub(crate) fn new(queue: &'a mut std::collections::VecDeque<M>) -> Self {
        Self {
            queue,
            redraw: false,
            copy: None,
            paste: false,
            notify: None,
            font: None,
            style: crate::text::TextStyle::default(),
            menu_style: crate::text::TextStyle::default(),
            popup: None,
            timer: None,
            menu: None,
            widget_menu: None,
            clipboard_has_text: false,
            wheel_lines: crate::scroll::DEFAULT_WHEEL_LINES,
            vista: false,
            metrics: ThemeMetrics::default(),
            widget_origin: Point::default(),
            frame: crate::frame::FrameSizes::from_metrics(&ThemeMetrics::default()),
            command_bar_style: CommandBarStyle::Native,
            strings: crate::strings::default_strings(),
            locale: crate::strings::default_locale(),
            can_scroll_parent: false,
            scroll_parent: Point::default(),
        }
    }

    pub fn emit(&mut self, message: M) {
        self.queue.push_back(message);
    }

    pub fn request_redraw(&mut self) {
        self.redraw = true;
    }

    /// Whether an ancestor scroll box can currently scroll (its content is larger than
    /// its client area). Pan widgets use this to scroll the container instead of moving
    /// their own view.
    pub(crate) fn can_scroll_parent(&self) -> bool {
        self.can_scroll_parent
    }

    /// Asks the widget's nearest scrollable ancestor to scroll by a screen delta: positive
    /// `dx`/`dy` moves the content right/down (the scroll position decreases), as dragging
    /// the content does. The ancestor scrolls after the widget's event returns.
    pub(crate) fn scroll_parent_by(&mut self, dx: i32, dy: i32) {
        self.scroll_parent.x += dx;
        self.scroll_parent.y += dy;
    }

    pub(crate) fn copy(&mut self, text: String) {
        self.copy = Some(text);
    }

    pub(crate) fn request_paste(&mut self) {
        self.paste = true;
    }

    /// Opens the widget's popup below `anchor` (widget-relative), replacing the widget's
    /// earlier popup and dismissing any tooltip.
    pub(crate) fn open_popup(&mut self, anchor: Rect, size: crate::geometry::Size) {
        self.popup = Some(crate::popup::PopupRequest::Open {
            anchor,
            size,
            placement: crate::popup::Placement::Below,
        });
    }

    /// Opens the widget's annotation popup (a parameter hint) under `anchor`
    /// (widget-relative), flipping above near the bottom of the window.
    pub(crate) fn open_hint(&mut self, anchor: Rect, size: crate::geometry::Size) {
        self.popup = Some(crate::popup::PopupRequest::OpenHint { anchor, size });
    }

    /// Closes the widget's annotation popup.
    pub(crate) fn close_hint(&mut self) {
        if self.popup.is_none() {
            self.popup = Some(crate::popup::PopupRequest::CloseHint);
        }
    }

    /// Closes every open popup: the widget lost the focus, so its own list or hint may be
    /// under another popup.
    pub(crate) fn close_popups(&mut self) {
        self.popup = Some(crate::popup::PopupRequest::CloseAll);
    }

    /// Shows `menu` with its top-left corner at `point` (widget-relative), like a toolbar
    /// button's drop-down menu.
    pub(crate) fn popup_menu(&mut self, menu: crate::menu::Menu<M>, point: Point) {
        self.menu = Some((menu, point));
    }

    /// Shows a menu whose items carry [`MenuItem::command`](crate::MenuItem::command)
    /// values. When one is chosen, `WidgetImpl::menu_command` gets its command; the menu
    /// uses the normal menu loop (gutter, padding, hot tracking, keyboard and the active
    /// command-bar style).
    pub(crate) fn popup_widget_menu(
        &mut self,
        menu: crate::menu::Menu<M>,
        anchor: Rect,
        placement: crate::popup::Placement,
    ) {
        self.widget_menu = Some((menu, anchor, placement));
    }

    pub(crate) fn close_popup(&mut self) {
        self.popup = Some(crate::popup::PopupRequest::Close);
    }

    /// Repaints the widget's popup.
    pub(crate) fn redraw_popup(&mut self) {
        if self.popup.is_none() {
            self.popup = Some(crate::popup::PopupRequest::Redraw);
        }
    }

    /// Resizes the widget's open popup (keeps its anchor, placement and focus).
    pub(crate) fn resize_popup(&mut self, size: crate::geometry::Size) {
        self.popup = Some(crate::popup::PopupRequest::Resize { size });
    }

    /// Calls [`timer`](sealed::WidgetImpl::timer) after `delay`, replacing an earlier timer.
    pub(crate) fn set_timer(&mut self, delay: std::time::Duration) {
        self.timer = Some(Some(delay));
    }

    pub(crate) fn stop_timer(&mut self) {
        self.timer = Some(None);
    }

    /// The font text is drawn with.
    pub(crate) fn font(&self) -> Option<&'a Font> {
        self.font
    }

    /// The active menu text style, for measuring menu items.
    pub(crate) fn menu_style(&self) -> crate::text::TextStyle {
        self.menu_style
    }
}

/// Something a widget asks the UI to do to related widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notify {
    /// A radio button was checked: uncheck its siblings.
    RadioChecked,
    /// Focus the widget (an accelerator chose one of its tabs).
    Focus,
    /// A page control's page changed: show it.
    Page,
    /// ...and move the focus to the new page's first control (Ctrl+Tab).
    PageFocus,
    /// ...and focus the page control (a tab's accelerator).
    PageAndControl,
    /// A splitter is dragged `delta` pixels: show where it would go, or resize its
    /// neighbor at the end. Neither side gets smaller than `min`; with `snap` the
    /// neighbor collapses instead.
    Split {
        delta: i32,
        min: i32,
        snap: bool,
        phase: DragPhase,
    },
    /// A dock panel's caption or tab is dragged. The point is widget-relative; the UI
    /// translates it to the dock host's coordinates before the host sees it.
    Dock(crate::widgets::dock::DockEvent),
    /// A dock panel's title changed: the UI updates its host's tab, caption and floating
    /// window title.
    DockTitle,
    /// A toolbar's band gripper or overflow button asked its [`ToolBand`](crate::ToolBand)
    /// host to act.
    Band(crate::widgets::tool_band::BandEvent),
    /// The widget's children moved (a scroll box scrolled): lay them out again.
    Layout,
    /// A dock panel was activated: lay the form out now so the newly active panel is
    /// visible before the queued activation message runs.
    DockActivate,
    /// A button with a modal result was clicked: close its modal form with it.
    ModalResult(crate::dialog::ModalResult),
    /// An MDI child's frame or content sent an event to its host.
    Mdi(crate::widgets::mdi::MdiEvent),
}

/// Where a drag is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragPhase {
    Start,
    Move,
    End,
}

/// Where a container's custom layout put one child (see
/// [`WidgetImpl::custom_layout`](sealed::WidgetImpl::custom_layout)).
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub struct ChildPlacement {
    /// Position and size in the parent's coordinates.
    pub rect: Rect,
    pub visible: bool,
    /// Whether the child is the active one in its group (the active dock panel).
    pub active: bool,
    /// Whether the child is a document pane (no tool caption).
    pub document: bool,
    /// Whether a tool panel is pinned (the caption's pushpin points down).
    pub pinned: bool,
    /// Whether a tab strip below the child already shows its title and badge, so the
    /// tool caption omits the badge.
    pub tabbed: bool,
    /// For an MDI host's child: its window state.
    pub mdi: Option<crate::widgets::mdi::MdiWindowState>,
}

/// A standard text-editing command an app's Edit menu sends to the focused control
/// (Win32's `WM_CUT`/`WM_COPY`/`WM_PASTE`/`WM_CLEAR`/`EM_SETSEL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditAction {
    /// Cut the selection to the clipboard.
    Cut,
    /// Copy the selection to the clipboard.
    Copy,
    /// Paste the clipboard over the selection.
    Paste,
    /// Delete the selection without touching the clipboard.
    Delete,
    /// Select all text in the control.
    SelectAll,
}

/// Which keys a widget handles itself, instead of the dialog navigation (Win32's
/// `WM_GETDLGCODE`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wants {
    pub arrows: bool,
    pub chars: bool,
    /// Enter and Esc too, instead of the default and cancel buttons (`DLGC_WANTALLKEYS`:
    /// an open combo box).
    pub all_keys: bool,
    /// Enter, but not Esc, instead of the default button: a multiline edit with
    /// `WantReturns` inserts a line break rather than closing a dialog.
    pub enter: bool,
    /// Tab, instead of moving to the next control: a multiline edit with `WantTabs`.
    pub tabs: bool,
    /// Keys reach this widget before matching menu shortcuts, like a text control's editing
    /// keys. Canvas and Viewport set this when they have an `on_key` handler, so tool keys
    /// and Ctrl+C/X/V reach a focused map view instead of being eaten by the menu bar.
    pub keys_first: bool,
}

/// What a widget's accelerator (`&` letter) does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mnemonic {
    /// Focus the widget and click it (buttons, check boxes, radio buttons).
    Click,
    /// Focus the next widget in tab order (labels, group boxes).
    FocusNext,
}

/// What a widget is, for accessibility (DESIGN.md §11) and for finding widgets in tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    /// Static text.
    Label,
    /// A hyperlink-style label.
    Link,
    /// A push button.
    Button,
    /// A check box.
    CheckBox,
    /// A radio button.
    RadioButton,
    /// A group box around related controls.
    GroupBox,
    /// A plain container.
    Panel,
    /// A single-line text input (Win32 `ES_EDIT`).
    Edit,
    /// A number edit with an up-down buddy.
    SpinButton,
    /// A multiline text input (Win32 `ES_MULTILINE`, VCL's `TMemo`).
    Memo,
    /// A scroll bar with a thumb.
    ScrollBar,
    /// A track bar (Win32's trackbar common control).
    Slider,
    /// A progress bar.
    ProgressBar,
    /// A single-column list box.
    List,
    /// An edit with a drop-down list (Win32's combo box).
    ComboBox,
    /// A tab control or page control.
    Tabs,
    /// A bar that resizes two neighbors.
    Splitter,
    /// A bitmap.
    Image,
    /// A row of command buttons (Win32's toolbar common control).
    ToolBar,
    /// A toolbar band's drag gripper.
    ToolBarGrip,
    /// A row of status panels at a form's foot.
    StatusBar,
    /// A column header above a table or list.
    Header,
    /// A tabular data grid.
    Table,
    /// A tree view.
    Tree,
    /// A two-column name/value property grid (the Object Inspector's grid).
    PropertyGrid,
    /// A client-area docking container.
    DockHost,
    /// A docked tool window or document tab.
    DockPanel,
    /// The client area that holds MDI child windows.
    MdiClient,
    /// An MDI child window's frame.
    Window,
    /// A form-design surface.
    DesignSurface,
    /// A month calendar (Win32's `SysMonthCal32`).
    Calendar,
    /// A date or time field with a drop-down calendar or an up-down buddy (Win32's
    /// `SysDateTimePick32`).
    DateTimePicker,
    /// A row of a list box or list view.
    ListItem,
    /// A visible node of a tree view.
    TreeItem,
    /// One tab of a tab or page control.
    Tab,
    /// One cell of a data grid or property grid.
    Cell,
    /// A form's menu bar.
    MenuBar,
    /// A popup or submenu menu.
    Menu,
    /// One item of a menu bar, menu or submenu.
    MenuItem,
}

/// The mouse pointer's shape over a widget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Cursor {
    /// The default arrow pointer.
    #[default]
    Arrow,
    /// The I-beam over text (`IDC_IBEAM`).
    Text,
    /// Over a divider that resizes left and right (header columns, splitters).
    ResizeHorizontal,
    /// Over a divider that resizes up and down.
    ResizeVertical,
    /// Over a corner that resizes both ways, north-west to south-east.
    ResizeNorthWestSouthEast,
    /// Over a corner that resizes both ways, north-east to south-west.
    ResizeNorthEastSouthWest,
    /// Over a drop target that will copy the dragged item (Ctrl is held).
    DragCopy,
    /// Over a drop target that will move the dragged item.
    DragMove,
    /// Over a target that refuses the dragged item.
    NoDrop,
    /// A hand over a hyperlink or other clickable link (`IDC_HAND`).
    Hand,
    /// A crosshair for picking a tile or drawing (`IDC_CROSS`).
    Crosshair,
    /// Four-way move arrows (`IDC_SIZEALL`).
    Move,
    /// An open hand over something that can be dragged (`IDC_HAND` / grab).
    Grab,
    /// A closed hand while dragging (`IDC_HAND` / grabbing).
    Grabbing,
}

/// How a widget presents itself to assistive technology.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessible {
    /// What the widget is, for accessibility.
    pub role: Role,
    /// The caption without its `&`, or the text of a label next to an edit box.
    pub name: String,
    /// An edit box's text (empty for password boxes).
    pub value: Option<String>,
    /// A check box's or radio button's state.
    pub checked: Option<crate::widgets::CheckState>,
    /// The widget's tooltip, used as its accessible description.
    pub description: Option<String>,
}

impl Accessible {
    /// The accessible data with the widget's hint as its description when it has no other
    /// description (an explicit accessible description or a widget's own state text wins).
    #[cfg_attr(
        not(all(feature = "accessibility", not(target_arch = "wasm32"))),
        allow(dead_code)
    )]
    pub(crate) fn with_hint(mut self, hint: &str) -> Self {
        if self.description.is_none() {
            self.description = (!hint.is_empty()).then(|| hint.to_owned());
        }
        self
    }
}

/// Layout data a composite widget needs to describe its accessible children (rows, tree
/// nodes, tabs, cells, toolbar buttons).
#[derive(Clone, Copy)]
pub struct AccessibilityCx<'a> {
    pub font: Option<&'a Font>,
    pub style: crate::text::TextStyle,
    pub metrics: &'a ThemeMetrics,
    pub command_bar: CommandBarStyle,
    /// Whether the caller is building a widget's popup window rather than the widget's own
    /// node in its form.
    pub in_popup: bool,
}

/// One child of a composite widget in the accessible tree. Bounds are relative to the
/// widget (or, in a popup window, to the popup) in logical pixels.
#[derive(Debug, Clone)]
pub struct AccessibleChild {
    pub role: Role,
    pub name: String,
    pub value: Option<String>,
    pub checked: Option<crate::widgets::CheckState>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub disabled: bool,
    pub bounds: Rect,
    /// The widget's own identifier for the child (a row, a tree node key, a tab index, an
    /// encoded grid cell, a toolbar button). Action requests pass it back to the widget.
    pub id: u64,
}

pub(crate) mod sealed {
    use super::{
        AccessibilityCx, Accessible, AccessibleChild, Base, ChildPlacement, EditAction, EventCx,
        Font, KeyEvent, Mnemonic, Notify, PointerEvent, Rect, Size, Wants, WidgetId,
    };
    use crate::command_bar::CommandBarStyle;
    use crate::paint::PaintCx;
    use crate::text::TextStyle;
    use crate::theme::ThemeMetrics;

    /// The widget interface. Sealed for now: it will open up for custom widgets once it
    /// settles.
    pub trait WidgetImpl<M>: std::any::Any {
        fn base(&self) -> &Base;
        fn base_mut(&mut self) -> &mut Base;
        fn accessible(&self) -> Accessible;
        /// Whether the widget can carry out a standard editing command. Text controls use
        /// this for the Edit menu and command palette; `clipboard` says whether there is
        /// text to paste.
        fn edit_action_enabled(&self, _action: EditAction, _clipboard: bool) -> bool {
            false
        }
        /// Carries out a standard editing command on the widget. Returns whether it acted.
        fn edit_action(&mut self, _action: EditAction, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// Commits the widget's pending edit exactly as leaving it would, without
        /// moving focus, caret or selection. Returns `false` when the pending value
        /// is invalid and kept in the control for correction.
        fn commit_pending_edit(&mut self, _cx: &mut EventCx<'_, M>) -> bool {
            true
        }
        /// The accessible data with the widget's [`Base::accessible_name`] override applied.
        fn accessible_info(&self) -> Accessible {
            let mut accessible = self.accessible();
            if let Some(name) = &self.base().accessible_name {
                accessible.name = name.clone();
            }
            if let Some(description) = &self.base().accessible_description {
                accessible.description = Some(description.clone());
            }
            accessible
        }
        /// The accessible children of a composite widget (list rows, tree nodes, tabs,
        /// cells, toolbar buttons). Simple widgets return none.
        fn accessible_children(&self, _cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
            Vec::new()
        }
        /// Performs an accessibility Click on one of [`accessible_children`](Self::accessible_children):
        /// selects or activates it as user input does, emitting the widget's messages.
        fn a11y_click(&mut self, _id: u64, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// Replaces a text/number value as user input does (SetValue action).
        fn a11y_set_value(&mut self, _value: &str, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// Expands or collapses a child (Expand/Collapse actions on tree items).
        fn a11y_expand(&mut self, _id: u64, _expand: bool, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// Scrolls a composite widget so child `id` is visible, without changing selection.
        fn a11y_scroll_into_view(&mut self, _id: u64) -> bool {
            false
        }
        /// The tooltip text for the pointer at `point` (widget-relative), with the active
        /// font, text style and theme metrics. The default is the widget's [`Base`] hint; a
        /// toolbar returns its button's hint.
        fn hint_at(
            &self,
            _point: crate::geometry::Point,
            _font: Option<&Font>,
            _style: TextStyle,
            _metrics: &ThemeMetrics,
            _command_bar: CommandBarStyle,
        ) -> Option<&str> {
            let hint = &self.base().hint;
            (!hint.is_empty()).then_some(hint.as_str())
        }
        /// [`hint_at`](Self::hint_at) for a widget that computes its hint text (a memo's
        /// per-word tooltip, say) and cannot lend it from a field.
        fn hint_at_owned(
            &self,
            point: crate::geometry::Point,
            font: Option<&Font>,
            style: TextStyle,
            metrics: &ThemeMetrics,
            command_bar: CommandBarStyle,
        ) -> Option<String> {
            self.hint_at(point, font, style, metrics, command_bar)
                .map(str::to_owned)
        }
        /// The rich tooltip for the pointer at `point` (widget-relative), with the active
        /// font, text style and theme metrics. The default uses the widget's
        /// [`Base`] tooltip, else [`hint_at_owned`](Self::hint_at_owned) as plain text; a
        /// tree view and list view add per-node and per-row tooltips.
        fn tooltip_at(
            &self,
            point: crate::geometry::Point,
            font: Option<&Font>,
            style: TextStyle,
            metrics: &ThemeMetrics,
            command_bar: CommandBarStyle,
        ) -> Option<crate::tooltip::Tooltip> {
            if let Some(tooltip) = &self.base().tooltip {
                return (!tooltip.is_empty()).then(|| tooltip.clone());
            }
            self.hint_at_owned(point, font, style, metrics, command_bar)
                .filter(|hint| !hint.is_empty())
                .map(crate::tooltip::Tooltip::new)
        }
        /// The part of the widget under the pointer, in widget-relative coordinates, for
        /// the tooltip to stand next to. `None` means the whole widget (a plain button or
        /// label); a list returns the hovered row, a grid its cell, a tree its node, a
        /// toolbar its tool, and so on. A large part (a canvas, a tall row) keeps the
        /// tooltip near the pointer instead of outside the whole part.
        fn tooltip_part_at(
            &self,
            _point: crate::geometry::Point,
            _font: Option<&Font>,
            _style: TextStyle,
            _metrics: &ThemeMetrics,
            _command_bar: CommandBarStyle,
        ) -> Option<crate::geometry::Rect> {
            None
        }
        /// Paints the widget into `cx.rect`.
        fn paint(&self, cx: &mut PaintCx<'_>);
        /// Paints over the widget's children, still clipped to the widget. The dock host
        /// draws its drag guides here so they show over the docked panes.
        fn paint_overlay(&self, _cx: &mut PaintCx<'_>) {}
        /// Whether the widget can take the keyboard focus.
        fn focusable(&self) -> bool {
            false
        }
        /// Whether Tab stops here unless the app says otherwise.
        fn default_tab_stop(&self) -> bool {
            self.focusable()
        }
        /// Whether the widget can hold children.
        fn is_container(&self) -> bool {
            false
        }
        /// The area aligned children share, in the widget's own coordinates.
        fn align_rect(&self, size: Size, _font: Option<&Font>, _style: TextStyle) -> Rect {
            Rect::new(0, 0, size.width, size.height)
        }
        /// The smallest size this widget gives its `Align::None` children. A scroll box with
        /// [`fill_viewport`](crate::ScrollBox::fill_viewport) returns its client size, so a
        /// small design surface still paints its workspace over the whole pane.
        fn min_child_size(&self, _size: Size) -> Option<Size> {
            None
        }
        /// [`align_rect`](Self::align_rect) with the active theme's metrics. Widgets whose
        /// content area depends on a themed size override this; Classic uses the same
        /// geometry because its metrics are the defaults.
        fn align_rect_themed(
            &self,
            size: Size,
            font: Option<&Font>,
            style: TextStyle,
            _metrics: &ThemeMetrics,
        ) -> Rect {
            self.align_rect(size, font, style)
        }
        /// Places the widget's children itself instead of the normal align/anchors pass.
        /// The dock host uses this for its zone rectangles; `rect` is the host's size and
        /// `children` its children in creation order. Return one placement per child, or
        /// `None` to use the standard layout.
        fn custom_layout(
            &mut self,
            _size: Size,
            _children: &[WidgetId],
            _font: Option<&Font>,
            _style: TextStyle,
            _metrics: &ThemeMetrics,
        ) -> Option<Vec<ChildPlacement>> {
            None
        }
        /// Whether [`custom_layout_sized`](Self::custom_layout_sized) wants every child's
        /// preferred size. The modern toolbar band host sizes its rows from them.
        fn needs_child_sizes(&self) -> bool {
            false
        }
        /// [`custom_layout`](Self::custom_layout) with each child's preferred size in the
        /// same order. The default calls `custom_layout`.
        fn custom_layout_sized(
            &mut self,
            size: Size,
            children: &[WidgetId],
            _sizes: &[Size],
            font: Option<&Font>,
            style: TextStyle,
            metrics: &ThemeMetrics,
        ) -> Option<Vec<ChildPlacement>> {
            self.custom_layout(size, children, font, style, metrics)
        }
        /// The custom layout made `active` the child's group state (a dock panel's active
        /// caption), `document` its pane kind, `pinned` its pushpin state and `tabbed`
        /// whether a tab strip below already shows the panel's title and badge; the layout
        /// also sets the child's visibility from the placement.
        fn set_dock_hint(&mut self, _active: bool, _document: bool, _pinned: bool, _tabbed: bool) {}
        /// An MDI host's layout: whether this child is the active window and its state. The
        /// host also sets the child's visibility from the placement.
        fn set_mdi_hint(&mut self, _active: bool, _state: crate::widgets::mdi::MdiWindowState) {}
        /// Adopts the active built-in string table and date-control locale. Called when the
        /// app changes [`Ui::set_strings`](crate::Ui::set_strings) or
        /// [`Ui::set_locale`](crate::Ui::set_locale) and once when the widget is added. A
        /// widget that keeps a copy for paths without a paint/event context (accessibility,
        /// public getters and hit tests) updates it here; the default does nothing.
        fn localize(
            &mut self,
            _strings: &crate::strings::Strings,
            _locale: &crate::strings::Locale,
        ) {
        }
        /// Whether this widget is an MDI child window (its content clicks activate it).
        fn is_mdi_child(&self) -> bool {
            false
        }
        /// A descendant received a pointer press; an MDI child activates its window.
        fn descendant_pointer(&mut self, _cx: &mut EventCx<'_, M>) {}
        /// Whether this widget is a dock host, for routing a panel's drag notifications.
        fn is_dock_host(&self) -> bool {
            false
        }
        /// The size AutoSize gives the widget.
        fn preferred_size(&self, _font: Option<&Font>, _style: TextStyle) -> Option<Size> {
            None
        }
        /// [`preferred_size`](Self::preferred_size) with the active theme's metrics.
        fn preferred_size_themed(
            &self,
            font: Option<&Font>,
            style: TextStyle,
            _metrics: &ThemeMetrics,
        ) -> Option<Size> {
            self.preferred_size(font, style)
        }
        fn wants(&self) -> Wants {
            Wants::default()
        }
        /// The widget's accelerator letter, lowercase.
        fn mnemonic(&self) -> Option<(char, Mnemonic)> {
            None
        }
        /// Clicks the widget: from its accelerator, Enter or Esc.
        fn activate(&mut self, _cx: &mut EventCx<'_, M>) {}
        /// Whether this is a push button, which takes over the default outline when focused.
        fn is_push_button(&self) -> bool {
            false
        }
        /// Whether Enter clicks this button.
        fn is_default(&self) -> bool {
            false
        }
        /// Whether Esc clicks this button.
        fn is_cancel(&self) -> bool {
            false
        }
        /// Where the children show, widget-relative: they are clipped to it, and clicks
        /// outside it go to the widget (a scroll box's bars).
        fn children_clip(&self, size: Size) -> Rect {
            Rect::new(0, 0, size.width, size.height)
        }
        /// How far the children are scrolled.
        fn scroll_offset(&self) -> crate::geometry::Point {
            crate::geometry::Point::default()
        }
        /// After a layout at `size`: how far the children reach from the top-left of the
        /// area they are aligned in. Returns whether that changed the area (scroll bars
        /// came or went), so the children are laid out again.
        fn set_content_size(&mut self, _size: Size, _content: Size) -> bool {
            false
        }
        /// Scrolls so that `rect` (widget-relative, where a child is now) shows. Returns
        /// whether it scrolled.
        fn scroll_into_view(&mut self, _rect: Rect) -> bool {
            false
        }
        /// Whether this widget can scroll its content right now (a scroll box whose content
        /// is larger than its client area).
        fn can_scroll(&self) -> bool {
            false
        }
        /// Scrolls the content by a screen delta: positive moves the content right/down,
        /// decreasing the scroll position. Returns whether it moved.
        fn scroll_by(&mut self, _dx: i32, _dy: i32) -> bool {
            false
        }
        /// A page's tab caption (a tab sheet).
        fn tab_caption(&self) -> Option<String> {
            None
        }
        /// Takes the tab captions of the widget's children and returns the index of the
        /// child to show (a page control); the others are hidden.
        fn set_tab_captions(&mut self, _captions: Vec<String>) -> Option<usize> {
            None
        }
        /// A key offered to the focused widget's containers before anything else (VCL's
        /// `CM_DIALOGKEY`): Ctrl+Tab for a page control.
        fn dialog_key(&mut self, _event: &KeyEvent, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// An accelerator letter offered before the widgets' own (VCL's `CM_DIALOGCHAR`):
        /// tab captions.
        fn dialog_char(&mut self, _c: char, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// Whether Tab with `shift` held should be offered to this widget instead of moving
        /// focus. By default `Wants::tabs` only claims plain Tab; controls such as an
        /// entry-mode grid claim Shift+Tab too.
        fn takes_tab(&self, shift: bool) -> bool {
            self.wants().tabs && !shift
        }
        /// The pointer's shape at `point` (widget-relative).
        fn cursor(&self, _point: crate::geometry::Point) -> super::Cursor {
            super::Cursor::Arrow
        }
        /// Whether the widget shows the window's size grip when it sits in the client
        /// area's bottom-right corner (a status bar).
        fn size_grip(&self) -> bool {
            false
        }
        /// A radio button that is checked.
        fn radio_checked(&self) -> Option<bool> {
            None
        }
        fn set_radio_checked(&mut self, _checked: bool) {}
        /// Something the app's changes require of related widgets, collected after `update`.
        /// Whether the widget gets the right and middle buttons too (Canvas, Viewport).
        fn wants_all_buttons(&self) -> bool {
            false
        }
        /// The app-rendered texture a Viewport shows.
        fn viewport(&mut self) -> Option<&mut dyn crate::widgets::ViewportSlot> {
            None
        }
        /// Whether the widget wants [`after_layout`](Self::after_layout) calls.
        fn reports_size(&self) -> bool {
            false
        }
        /// Its form was just laid out: `base().size()` may have changed.
        fn after_layout(&mut self, _cx: &mut EventCx<'_, M>) {}
        /// An animation frame is about to be drawn, `since` after the last one.
        fn frame(&mut self, _since: std::time::Duration, _cx: &mut EventCx<'_, M>) {}
        fn take_notify(&mut self) -> Option<Notify> {
            None
        }
        /// What a press at `point` (widget-relative) can drag, once the pointer moves past
        /// [`DRAG_THRESHOLD`](crate::DRAG_THRESHOLD). `None` for a widget that is not a drag
        /// source (the default). A list view drags its selected rows; a memo its selection.
        fn drag_source(&self, _point: crate::geometry::Point) -> Option<crate::dnd::DragData> {
            None
        }
        /// Whether dropping `data` at `point` is accepted. The cursor shows Copy with Ctrl
        /// held and Move otherwise; a refusal shows NoDrop. The default refuses everything.
        fn can_drop(&self, _data: &crate::dnd::DragData, _point: crate::geometry::Point) -> bool {
            false
        }
        /// The dragged payload came over the widget at `point` (or moved within it). The
        /// widget shows its drop target (a highlighted tree node, an insertion caret).
        fn drag_move(
            &mut self,
            _data: &crate::dnd::DragData,
            _point: crate::geometry::Point,
            _effect: crate::dnd::DropEffect,
            _cx: &mut EventCx<'_, M>,
        ) {
        }
        /// The drag left the widget or was canceled.
        fn drag_leave(&mut self, _cx: &mut EventCx<'_, M>) {}
        /// The payload was dropped on the widget at `point`. `from` is the widget the drag
        /// started in, so a text control can move its own selection rather than copy it.
        fn drop_data(
            &mut self,
            _data: &crate::dnd::DragData,
            _point: crate::geometry::Point,
            _effect: crate::dnd::DropEffect,
            _from: Option<WidgetId>,
            _cx: &mut EventCx<'_, M>,
        ) {
        }
        /// Whether files dropped from the operating system are accepted.
        fn accepts_files(&self) -> bool {
            false
        }
        /// A file drag entered the widget (`true`) or left it (`false`).
        fn files_hover(&mut self, _hovered: bool, _cx: &mut EventCx<'_, M>) {}
        /// A file drag moved over the widget at `point` (widget-relative), entered it or left
        /// it. The default calls [`files_hover`](Self::files_hover) without the point; a
        /// widget that highlights the item under the pointer overrides this.
        fn files_hover_at(
            &mut self,
            _point: crate::geometry::Point,
            hovered: bool,
            cx: &mut EventCx<'_, M>,
        ) {
            self.files_hover(hovered, cx);
        }
        /// Files were dropped on the widget. Desktop platforms give paths, the browser gives
        /// names and bytes (see [`DroppedFile`](crate::DroppedFile)).
        fn files_dropped(
            &mut self,
            _files: &[crate::DroppedFile],
            _point: crate::geometry::Point,
            _cx: &mut EventCx<'_, M>,
        ) {
        }
        fn pointer(&mut self, _event: PointerEvent, _cx: &mut EventCx<'_, M>) {}
        /// A key went down or up while the widget had the focus. Returns whether it used it.
        fn key(&mut self, _event: &KeyEvent, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// The modifier keys held changed on the window, for the hovered widget (hover
        /// feedback that depends on Ctrl, Alt or Shift). Widgets normally ignore this.
        fn modifiers_changed(
            &mut self,
            _modifiers: crate::input::Modifiers,
            _cx: &mut EventCx<'_, M>,
        ) {
        }
        /// Typed text (only for widgets that want characters).
        fn text(&mut self, _text: &str, _cx: &mut EventCx<'_, M>) {}
        /// IME composition text, empty when it ends.
        fn preedit(&mut self, _text: &str, _cx: &mut EventCx<'_, M>) {}
        /// The clipboard's text, after the widget asked for it.
        fn paste(&mut self, _text: &str, _cx: &mut EventCx<'_, M>) {}
        /// The widget got (`true`) or lost the focus. `select` is true unless a click gave it
        /// the focus: edit boxes then select their text.
        fn focus(&mut self, _focused: bool, _select: bool, _cx: &mut EventCx<'_, M>) {}
        /// Where the widget's caret is, while focused (for the IME's candidate window).
        fn caret(&self) -> Option<Rect> {
            None
        }
        /// Whether the widget has a blinking caret and takes IME input while focused.
        fn has_caret(&self) -> bool {
            self.wants().chars
        }
        /// A timer the widget set with [`EventCx::set_timer`] fired.
        fn timer(&mut self, _cx: &mut EventCx<'_, M>) {}
        /// The mouse wheel turned over the widget. Returns whether the widget scrolled; if
        /// not, its parent gets the chance.
        fn wheel(&mut self, _event: super::WheelEvent, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// A smooth pixel scroll (touchpad) over the widget, in logical pixels with positive
        /// `x` to the right and positive `y` away from the user. Returns whether the widget
        /// took it; when no widget does, the platform converts the delta into wheel lines
        /// for the scrolling widgets. Canvas and Viewport send [`MouseKind::WheelPixels`].
        fn pixel_scroll(
            &mut self,
            _dx: f64,
            _dy: f64,
            _source: crate::input::ScrollSource,
            _modifiers: crate::input::Modifiers,
            _cx: &mut EventCx<'_, M>,
        ) -> bool {
            false
        }
        /// A pinch gesture over the widget. Returns whether the widget took it; Canvas and
        /// Viewport send [`MouseKind::Zoom`].
        fn zoom(
            &mut self,
            _delta: f64,
            _phase: crate::input::GesturePhase,
            _modifiers: crate::input::Modifiers,
            _cx: &mut EventCx<'_, M>,
        ) -> bool {
            false
        }
        /// Paints the widget's open popup (see [`EventCx::open_popup`]) into `cx.rect`.
        fn paint_popup(&self, _cx: &mut PaintCx<'_>) {}
        /// Paints the widget's annotation popup (a parameter hint) into `cx.rect`. The popup
        /// takes no pointer input; it is anchored under the widget's caret.
        fn paint_hint(&self, _cx: &mut PaintCx<'_>) {}
        /// A pointer event over the widget's open popup, relative to the popup. While a
        /// popup is open its owner gets these instead of its own pointer events, from the
        /// button press that opened it until it closes.
        fn popup_pointer(&mut self, _event: PointerEvent, _cx: &mut EventCx<'_, M>) {}
        /// The widget's popup closed: chosen, dismissed by an outside click, Esc, or the
        /// window losing focus.
        fn popup_closed(&mut self, _cx: &mut EventCx<'_, M>) {}
        /// A command of a menu this widget opened with `EventCx::popup_widget_menu` was
        /// chosen ([`MenuItem::command`](crate::MenuItem::command)).
        fn menu_command(&mut self, _command: u64, _cx: &mut EventCx<'_, M>) {}
        /// Where the context-menu key/Shift+F10 anchors inside this widget (widget
        /// coordinates), with the active font, text style and theme metrics. `None` keeps
        /// the default: the widget's caret or its center.
        fn context_menu_point(
            &self,
            _font: Option<&Font>,
            _style: TextStyle,
            _metrics: &ThemeMetrics,
        ) -> Option<crate::geometry::Point> {
            None
        }
        /// The user asked for this widget's context menu at `at` (widget coordinates):
        /// a right click at the pointer, or the context-menu key/Shift+F10 at the caret.
        /// Open a menu with `cx.popup_widget_menu` (a widget menu's commands come back to
        /// [`menu_command`](Self::menu_command)) or `cx.popup_menu` (app messages), and
        /// return `true`. The default returns `false`, so the form's handler gets it.
        fn context_menu(&mut self, _at: crate::geometry::Point, _cx: &mut EventCx<'_, M>) -> bool {
            false
        }
        /// The widget's annotation popup closed: the caret left the call, `)` was typed,
        /// Esc, or another popup replaced it.
        fn hint_closed(&mut self, _cx: &mut EventCx<'_, M>) {}
    }
}

/// A widget that can be added to a form with [`FormBuilder::add`](crate::FormBuilder::add).
pub trait Widget<M>: sealed::WidgetImpl<M> {}

/// A widget that can hold other widgets: pass its handle to [`Ui::add`](crate::Ui::add).
pub trait Container {}

pub(crate) fn downcast_ref<M: 'static, W: Widget<M>>(widget: &dyn Widget<M>) -> Option<&W> {
    let any: &dyn Any = widget;
    any.downcast_ref()
}

pub(crate) fn downcast_mut<M: 'static, W: Widget<M>>(widget: &mut dyn Widget<M>) -> Option<&mut W> {
    let any: &mut dyn Any = widget;
    any.downcast_mut()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(anchors: Anchors) -> Base {
        Base {
            bounds: Rect::new(10, 20, 100, 30),
            anchors,
            design_parent: Some(Size::new(300, 200)),
            ..Base::default()
        }
    }

    fn layout(base: &Base, parent: Size) -> Rect {
        base.anchored(parent, base.bounds.size())
    }

    #[test]
    fn default_anchors_keep_position_and_size() {
        let rect = layout(&base(Anchors::default()), Size::new(400, 260));
        assert_eq!(rect, Rect::new(10, 20, 100, 30));
    }

    #[test]
    fn right_and_bottom_anchors_follow_the_far_edges() {
        let rect = layout(&base(Anchors::RIGHT | Anchors::BOTTOM), Size::new(400, 260));
        assert_eq!(rect, Rect::new(110, 80, 100, 30));
    }

    #[test]
    fn opposite_anchors_stretch() {
        let rect = layout(&base(Anchors::ALL), Size::new(400, 260));
        assert_eq!(rect, Rect::new(10, 20, 200, 90));
    }

    #[test]
    fn no_anchors_keep_relative_position() {
        let rect = layout(&base(Anchors::NONE), Size::new(400, 260));
        assert_eq!(rect, Rect::new(60, 50, 100, 30));
    }

    #[test]
    fn shrinking_never_gives_negative_sizes() {
        let rect = layout(&base(Anchors::ALL), Size::new(50, 50));
        assert_eq!(rect.size(), Size::new(0, 0));
    }

    #[test]
    fn constraints_clamp_and_zero_means_unlimited() {
        let c = Constraints {
            min_width: 50,
            max_height: 20,
            ..Constraints::default()
        };
        assert_eq!(c.apply(Size::new(10, 100)), Size::new(50, 20));
        assert_eq!(c.apply(Size::new(500, 5)), Size::new(500, 5));
    }
}
