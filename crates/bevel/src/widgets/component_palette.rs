//! The component palette (C++Builder 5's `TComponentPalette`): a row of page tabs above
//! a strip of 28×28 component buttons with the fixed pointer at the left.
//!
//! Measured on the Windows 98 Display Properties dialog for the tabs (the same
//! [`TabStrip`](crate::widgets::tabs::TabStrip) they share) and on Bevel Studio's archived
//! 2002 frames for the strip: 28×28 flat buttons in a flat toolbar, a 16×16 image centered,
//! the toolbar's 2 px etched top line and 3 px of face under the buttons. The strip scroll
//! arrows and the pointer's pressed frame are **Derived** from the C++Builder 5 brief; no
//! archived capture shows them.

use serde::{Deserialize, Serialize};

use crate::{
    geometry::{Point, Rect, Size},
    image::ImageList,
    input::{Key, KeyEvent},
    menu::{Menu, MenuItem},
    paint::PaintCx,
    scroll::{LEFT, RIGHT, arrow_button},
    text::{Font, TextStyle},
    theme::{Edge, ThemeMetrics},
    widget::{
        Accessible, Align, Base, EventCx, Notify, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::tabs::TabStrip,
};

/// One component button's data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteItem {
    /// The component's name, shown by the properties dialog and accessibility.
    pub name: String,
    /// An index in the palette's image list.
    #[serde(default)]
    pub image: Option<usize>,
    /// The tooltip (C++Builder's `THintInfo` is the component name by default).
    #[serde(default)]
    pub hint: String,
    /// Whether the component shows in the strip (the properties dialog's Hide/Show).
    #[serde(default = "yes")]
    pub visible: bool,
}

impl PaletteItem {
    /// A visible component named `name`, with `name` as its hint and no image.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            hint: name.clone(),
            name,
            image: None,
            visible: true,
        }
    }

    /// Sets the index of the component's image in the palette's image list.
    pub fn image(mut self, index: usize) -> Self {
        self.image = Some(index);
        self
    }

    /// Sets the component's tooltip text.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Shows or hides the component in the strip.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// One palette page: its tab caption and component buttons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PalettePage {
    /// The page's tab caption.
    pub caption: String,
    /// The page's components, in strip order.
    pub components: Vec<PaletteItem>,
    /// Whether the page's tab shows. Hidden pages keep their components.
    #[serde(default = "yes")]
    pub visible: bool,
}

impl PalettePage {
    /// A visible, empty page with the tab caption `caption`.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            components: Vec::new(),
            visible: true,
        }
    }

    /// Adds one component to the page.
    pub fn component(mut self, item: PaletteItem) -> Self {
        self.components.push(item);
        self
    }

    /// Adds components to the page.
    pub fn components(mut self, items: impl IntoIterator<Item = PaletteItem>) -> Self {
        self.components.extend(items);
        self
    }

    /// Shows or hides the page.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

fn yes() -> bool {
    true
}

/// The persisted palette arrangement (RON, like [`DockLayout`](crate::DockLayout) and
/// [`ToolBandLayout`](crate::ToolBandLayout)): pages and their components in order, with
/// hidden ones kept, plus the row count and the palette's visibility and hint setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteLayout {
    /// The pages, in tab order, including hidden pages.
    pub pages: Vec<PalettePage>,
    /// The palette strip's row count (1–8).
    #[serde(default = "one")]
    pub rows: i32,
    /// Whether the palette itself shows.
    #[serde(default = "yes")]
    pub visible: bool,
    /// Whether hovering a component shows its hint.
    #[serde(default = "yes")]
    pub show_hints: bool,
}

fn one() -> i32 {
    1
}

impl PaletteLayout {
    /// A layout with `pages`, one row, visible and showing hints.
    pub fn new(pages: impl IntoIterator<Item = PalettePage>) -> Self {
        Self {
            pages: pages.into_iter().collect(),
            rows: 1,
            visible: true,
            show_hints: true,
        }
    }

    /// The layout as pretty-printed RON text (a `//` comment if serialization fails).
    pub fn save(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .unwrap_or_else(|error| format!("// the palette layout could not be saved: {error}"))
    }

    /// Parses a layout saved with [`save`](Self::save).
    pub fn load(text: &str) -> Result<Self, crate::Error> {
        ron::from_str(text).map_err(|error| {
            crate::Error::new(crate::ErrorKind::Layout, format!("palette layout: {error}"))
        })
    }

    /// Hides or shows a page without deleting its components.
    pub fn hide_page(&mut self, page: usize, hidden: bool) -> bool {
        let Some(page) = self.pages.get_mut(page) else {
            return false;
        };
        if page.visible == !hidden {
            return false;
        }
        page.visible = !hidden;
        true
    }

    /// Moves a page by `delta` places (the properties dialog's Move Up/Down).
    pub fn move_page(&mut self, page: usize, delta: i32) -> bool {
        if page >= self.pages.len() {
            return false;
        }
        let to = (page as i32 + delta).clamp(0, self.pages.len() as i32 - 1) as usize;
        if to == page {
            return false;
        }
        let moved = self.pages.remove(page);
        self.pages.insert(to, moved);
        true
    }

    /// Hides or shows one component.
    pub fn hide_component(&mut self, page: usize, component: usize, hidden: bool) -> bool {
        let Some(item) = self
            .pages
            .get_mut(page)
            .and_then(|page| page.components.get_mut(component))
        else {
            return false;
        };
        if item.visible == !hidden {
            return false;
        }
        item.visible = !hidden;
        true
    }

    /// Moves a component within its page, or to another page (the properties dialog's
    /// drag). `to` is the insertion index in the destination page, before removal.
    pub fn move_component(
        &mut self,
        from_page: usize,
        from: usize,
        to_page: usize,
        to: usize,
    ) -> bool {
        if from_page >= self.pages.len() || to_page >= self.pages.len() {
            return false;
        }
        if from >= self.pages[from_page].components.len() {
            return false;
        }
        let mut index = to.min(self.pages[to_page].components.len());
        if from_page == to_page {
            if from == index || from + 1 == index {
                return false;
            }
            if index > from {
                index -= 1;
            }
        }
        let item = self.pages[from_page].components.remove(from);
        self.pages[to_page].components.insert(index, item);
        true
    }

    /// The page at `index` in [`pages`](Self::pages).
    pub fn page(&self, index: usize) -> Option<&PalettePage> {
        self.pages.get(index)
    }

    /// The first page that shows, if any.
    pub fn first_visible_page(&self) -> Option<usize> {
        self.pages.iter().position(|page| page.visible)
    }
}

impl Default for PaletteLayout {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

/// How the fixed pointer looks when no component is chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointerStyle {
    /// Drawn pressed (sunken), as C++Builder 5 draws it.
    #[default]
    Pressed,
    /// Drawn like an ordinary flat button at rest. Bevel Studio uses this so its archived
    /// 2002 frames stay pixel-identical; the button still acts as the pointer.
    Flat,
}

/// The width of a component button and the pointer (the IDE's measured 28 px buttons).
const BUTTON: i32 = 28;
/// The width of a strip scroll arrow. **Derived**: C++Builder's palette arrows are narrow
/// (about a third of a button) and 16 px tall.
const ARROW: i32 = 11;
/// The toolbar's top etched line plus the 3 px of face under the buttons.
const STRIP_BORDER: i32 = 2;
const STRIP_FOOT: i32 = 3;
/// The height of one palette row at its default 64 px palette.
const ROW_HEIGHT: i32 = BUTTON;
/// The default palette height (one row), matching the IDE's pre-widget frame.
const DEFAULT_HEIGHT: i32 = 64;

const PROPERTIES: u64 = 1;
const SHOW_HINTS: u64 = 2;
const HIDE: u64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Pointer,
    Item(usize),
    Less,
    More,
}

/// The strip's geometry for one size.
#[derive(Debug, Clone)]
struct StripLayout {
    /// The page frame's content area.
    #[allow(dead_code)]
    page: Rect,
    /// The toolbar-like strip.
    strip: Rect,
    pointer: Rect,
    /// Visible component rectangles by their index in the page.
    items: Vec<(usize, Rect)>,
    less: Option<Rect>,
    more: Option<Rect>,
    cols: usize,
    /// The first component shown.
    first: usize,
    /// How many components fit in the strip.
    capacity: usize,
}

/// The component palette: tabs over a flat strip of component buttons.
///
/// # Examples
///
/// ```no_run
/// # use bevel::{ComponentPalette, PaletteItem, PalettePage, Ui};
/// # fn build(ui: &mut Ui<()>) {
/// let palette = ui.form().add(
///     ComponentPalette::new().pages([
///         PalettePage::new("Standard")
///             .component(PaletteItem::new("Button"))
///             .component(PaletteItem::new("Edit")),
///         PalettePage::new("Dialogs"),
///     ]),
/// );
/// # let _ = palette;
/// # }
/// ```
pub struct ComponentPalette<M> {
    base: Base,
    pages: Vec<PalettePage>,
    images: Option<ImageList>,
    /// The fixed pointer's image index (the IDE's original arrow glyph).
    pointer_image: Option<usize>,
    pointer_style: PointerStyle,
    tabs: TabStrip,
    /// The first component in the active page's strip.
    first: usize,
    /// The chosen component in the active page.
    picked: Option<usize>,
    /// The keyboard cursor in the strip (an index in the active page).
    cursor: Option<usize>,
    /// A Shift+click keeps the pick after a placement.
    sticky: bool,
    /// The row count; `auto_rows` follows the widget's height (a splitter drag).
    rows: i32,
    auto_rows: bool,
    show_hints: bool,
    /// The arrangement first shown, for [`reset_layout`](Self::reset_layout).
    initial: Option<PaletteLayout>,
    hovered: Option<Hit>,
    pressed: Option<Hit>,
    focused: bool,
    /// A bottom-edge drag: the height at the start and the pointer's y then.
    resize: Option<(i32, i32)>,
    on_pick: Option<Box<dyn Fn(usize, usize) -> M>>,
    on_clear: Option<Box<dyn Fn() -> M>>,
    on_page: Option<Box<dyn Fn(usize) -> M>>,
    on_properties: Option<Box<dyn Fn() -> M>>,
    on_hide: Option<Box<dyn Fn() -> M>>,
    on_changed: Option<Box<dyn Fn(PaletteLayout) -> M>>,
}

impl<M> std::fmt::Debug for ComponentPalette<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComponentPalette")
            .field("base", &self.base)
            .field("pages", &self.pages.len())
            .field("picked", &self.picked)
            .field("rows", &self.rows)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> ComponentPalette<M> {
    /// A 289×64 single-row palette.
    pub fn new() -> Self {
        let mut base = Base::with_size(289, DEFAULT_HEIGHT);
        base.align = Align::Top;
        Self {
            base,
            pages: Vec::new(),
            images: None,
            pointer_image: None,
            pointer_style: PointerStyle::Pressed,
            tabs: TabStrip::default(),
            first: 0,
            picked: None,
            cursor: None,
            sticky: false,
            rows: 1,
            auto_rows: true,
            show_hints: true,
            initial: None,
            hovered: None,
            pressed: None,
            focused: false,
            resize: None,
            on_pick: None,
            on_clear: None,
            on_page: None,
            on_properties: None,
            on_hide: None,
            on_changed: None,
        }
    }

    common_widget_methods!();

    /// The pages and their components.
    pub fn pages(mut self, pages: impl IntoIterator<Item = PalettePage>) -> Self {
        self.pages = pages.into_iter().collect();
        self.sync_tabs();
        self
    }

    /// The images the component buttons draw.
    pub fn with_images(mut self, images: ImageList) -> Self {
        self.images = Some(images);
        self
    }

    /// The fixed pointer arrow's image index in the image list.
    pub fn pointer_image(mut self, index: usize) -> Self {
        self.pointer_image = Some(index);
        self
    }

    /// How the pointer looks while no component is chosen.
    pub fn pointer_style(mut self, style: PointerStyle) -> Self {
        self.pointer_style = style;
        self
    }

    /// Lays the strip out in `rows` rows, wrapping components instead of scrolling.
    pub fn rows(mut self, rows: i32) -> Self {
        self.set_rows(rows);
        self
    }

    /// Sends `message(page, component)` when the user chooses a component.
    pub fn on_pick(mut self, message: impl Fn(usize, usize) -> M + 'static) -> Self {
        self.on_pick = Some(Box::new(message));
        self
    }

    /// Sends `message` when the pointer clears the pick.
    pub fn on_clear(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_clear = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when the pointer clears the pick.
    pub fn on_clear_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_clear = Some(Box::new(message));
        self
    }

    /// Sends the new page index when the user changes pages.
    pub fn on_page(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_page = Some(Box::new(message));
        self
    }

    /// Sends `message` for the context menu's Properties….
    pub fn on_properties(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_properties = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes for the context menu's Properties….
    pub fn on_properties_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_properties = Some(Box::new(message));
        self
    }

    /// Sends `message` when the context menu hides the palette.
    pub fn on_hide(mut self, message: M) -> Self
    where
        M: Clone + 'static,
    {
        self.on_hide = Some(Box::new(move || message.clone()));
        self
    }

    /// Sends the message `message()` computes when the context menu hides the palette.
    pub fn on_hide_with(mut self, message: impl Fn() -> M + 'static) -> Self {
        self.on_hide = Some(Box::new(message));
        self
    }

    /// Sends the layout whenever the user changes it (hidden/shown, rows, hints).
    pub fn on_changed(mut self, message: impl Fn(PaletteLayout) -> M + 'static) -> Self {
        self.on_changed = Some(Box::new(message));
        self
    }

    /// The image list supplied with [`with_images`](Self::with_images), if any.
    pub fn images(&self) -> Option<&ImageList> {
        self.images.as_ref()
    }

    /// The page at `index`, or `None` if there is none.
    pub fn page(&self, index: usize) -> Option<&PalettePage> {
        self.pages.get(index)
    }

    /// All pages, including hidden ones, in tab order.
    pub fn pages_ref(&self) -> &[PalettePage] {
        &self.pages
    }

    /// The strip's toolbar node, for an accessibility tree that can show more than one node
    /// per widget (the current one exposes only the palette).
    pub fn strip_accessibility(&self) -> Accessible {
        Accessible {
            role: Role::ToolBar,
            name: "Components".to_owned(),
            value: None,
            checked: None,
            description: None,
        }
    }

    /// A component button's node.
    pub fn button_accessibility(&self, component: usize) -> Option<Accessible> {
        let item = self
            .pages
            .get(self.selected_index())?
            .components
            .get(component)?;
        Some(Accessible {
            role: Role::Button,
            name: item.name.clone(),
            value: None,
            checked: (self.picked == Some(component))
                .then_some(crate::widgets::CheckState::Checked),
            description: (!item.hint.is_empty()).then(|| item.hint.clone()),
        })
    }

    /// The selected page's index in `pages` (hidden pages are skipped).
    pub fn selected_index(&self) -> usize {
        self.visible_pages()
            .get(self.tabs.active)
            .copied()
            .unwrap_or(0)
    }

    /// Shows a page (an index in `pages`) without sending a message.
    pub fn set_selected_index(&mut self, page: usize) {
        if let Some(index) = self
            .visible_pages()
            .iter()
            .position(|visible| *visible == page)
        {
            self.tabs.active = index;
            self.first = 0;
            self.cursor = self.picked;
        }
    }

    /// The chosen component in the active page.
    pub fn selected(&self) -> Option<usize> {
        self.picked
    }

    /// Whether the pointer (no component) is the current tool.
    pub fn pointer_pressed(&self) -> bool {
        self.picked.is_none()
    }

    /// Whether the last pick was a Shift+click (it survives `clear_pick`).
    pub fn sticky(&self) -> bool {
        self.sticky
    }

    /// Chooses a component in the active page without sending a message.
    pub fn pick(&mut self, component: usize) {
        if self
            .pages
            .get(self.selected_index())
            .is_some_and(|page| component < page.components.len())
        {
            self.picked = Some(component);
            self.sticky = false;
            self.cursor = Some(component);
        }
    }

    /// Clears the pick after a placement, without sending a message. A Shift+click's pick
    /// stays for repeated placement.
    pub fn clear_pick(&mut self) {
        if !self.sticky {
            self.picked = None;
        }
    }

    /// The strip's configured row count.
    pub fn row_count(&self) -> i32 {
        self.rows
    }

    /// Sets the strip's row count (clamped to 1–8), resizes the palette to match and stops it
    /// following its height. Sends no message.
    pub fn set_rows(&mut self, rows: i32) {
        self.rows = rows.clamp(1, 8);
        self.auto_rows = false;
        self.base.bounds.height = DEFAULT_HEIGHT + (self.rows - 1) * ROW_HEIGHT;
    }

    /// The strip's scroll arrows (left, right), when it overflows.
    pub fn scroll_arrows(&self) -> (Option<Rect>, Option<Rect>) {
        let layout = self.strip_layout(
            self.base.size(),
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        (layout.less, layout.more)
    }

    /// The tab row's two scroll-arrow cells (the right-hand 2 × 16 px block).
    pub fn tab_arrows(&self) -> Rect {
        TabStrip::arrows(self.base.size().width, &ThemeMetrics::default())
    }

    /// The first tab shown when the tab row overflows.
    pub fn tab_first(&self) -> usize {
        self.tabs.first
    }

    /// The first component shown in the active page's strip.
    pub fn first_component(&self) -> usize {
        self.first
    }

    /// Scrolls the strip to start at component `first` (clamped so the last screenful stays
    /// shown).
    pub fn set_first_component(&mut self, first: usize) {
        self.first = first.min(self.max_first());
    }

    /// Whether hovering the palette shows component hints.
    pub fn show_hints(&self) -> bool {
        self.show_hints
    }

    /// Shows or hides hover hints without sending a message.
    pub fn set_show_hints(&mut self, show: bool) {
        self.show_hints = show;
    }

    /// The page and component indices of the point, when it is on a component button.
    pub fn item_at(&self, point: Point) -> Option<(usize, usize)> {
        let layout = self.strip_layout(
            self.base.size(),
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        layout
            .items
            .iter()
            .find(|(_, rect)| rect.contains(point))
            .map(|(index, _)| (self.selected_index(), *index))
    }

    /// A component button's rectangle in the palette's coordinates.
    pub fn button_rect(&self, page: usize, component: usize) -> Option<Rect> {
        if page != self.selected_index() {
            return None;
        }
        self.strip_layout(
            self.base.size(),
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
        )
        .items
        .iter()
        .find(|(index, _)| *index == component)
        .map(|(_, rect)| *rect)
    }

    /// The page and component under a keyboard cursor, or the pick.
    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    /// The persisted arrangement.
    pub fn layout(&self) -> PaletteLayout {
        PaletteLayout {
            pages: self.pages.clone(),
            rows: self.rows,
            visible: self.base.visible,
            show_hints: self.show_hints,
        }
    }

    /// Applies a saved arrangement without sending messages. Returns whether anything
    /// changed.
    pub fn apply_layout(&mut self, layout: &PaletteLayout) -> bool {
        if self.initial.is_none() {
            self.initial = Some(self.layout());
        }
        let before = self.layout();
        self.pages = layout.pages.clone();
        self.rows = layout.rows.clamp(1, 8);
        self.auto_rows = false;
        self.base.visible = layout.visible;
        self.show_hints = layout.show_hints;
        self.base.bounds.height = DEFAULT_HEIGHT + (self.rows - 1) * ROW_HEIGHT;
        self.picked = None;
        self.sticky = false;
        self.first = 0;
        self.cursor = None;
        self.sync_tabs();
        self.layout() != before
    }

    /// Restores the arrangement the palette first had. Returns whether anything changed.
    pub fn reset_layout(&mut self) -> bool {
        let Some(initial) = self.initial.clone() else {
            return false;
        };
        self.apply_layout(&initial)
    }

    fn visible_pages(&self) -> Vec<usize> {
        self.pages
            .iter()
            .enumerate()
            .filter(|(_, page)| page.visible)
            .map(|(index, _)| index)
            .collect()
    }

    /// The visible components of the active page: `(index in page, item)`.
    fn visible_items(&self) -> Vec<(usize, &PaletteItem)> {
        self.pages
            .get(self.selected_index())
            .map(|page| {
                page.components
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| item.visible)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn sync_tabs(&mut self) {
        let active_caption = self
            .pages
            .get(self.selected_index())
            .map(|page| page.caption.clone());
        self.tabs.captions = self
            .pages
            .iter()
            .filter(|page| page.visible)
            .map(|page| page.caption.clone())
            .collect();
        self.tabs.active = active_caption
            .and_then(|caption| self.tabs.captions.iter().position(|c| *c == caption))
            .unwrap_or(0)
            .min(self.tabs.captions.len().saturating_sub(1));
        self.tabs.first = self.tabs.first.min(self.tabs.active);
    }

    fn change_page(&mut self, visible_index: usize, cx: &mut EventCx<'_, M>) {
        if visible_index >= self.tabs.captions.len() || visible_index == self.tabs.active {
            return;
        }
        self.tabs.active = visible_index;
        self.tabs
            .reveal(self.base.size().width, cx.font(), cx.style, &cx.metrics);
        self.first = 0;
        self.picked = None;
        self.sticky = false;
        self.cursor = None;
        cx.request_redraw();
        cx.notify = Some(Notify::Layout);
        if let Some(message) = &self.on_page {
            cx.emit(message(self.selected_index()));
        }
    }

    fn max_first(&self) -> usize {
        let layout = self.strip_layout(
            self.base.size(),
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        self.visible_items().len().saturating_sub(layout.capacity)
    }

    fn rows_for_height(height: i32) -> i32 {
        1 + (height.max(DEFAULT_HEIGHT) - DEFAULT_HEIGHT) / ROW_HEIGHT
    }

    fn strip_layout(
        &self,
        size: Size,
        _font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> StripLayout {
        let page = TabStrip::page_area(size, metrics);
        let rows = self.rows.max(1);
        let strip = Rect::new(
            page.x,
            page.y,
            page.width,
            STRIP_BORDER + rows * ROW_HEIGHT + STRIP_FOOT,
        );
        let pointer = Rect::new(page.x, page.y + STRIP_BORDER, BUTTON, BUTTON);
        let items = self.visible_items();
        let count = items.len();
        let after_pointer = page.x + BUTTON;
        let avail = (page.width - BUTTON).max(BUTTON);
        let mut less = None;
        let mut more = None;
        let mut inner = avail;
        let mut cols = (avail / BUTTON).max(1) as usize;
        let capacity = cols * rows as usize;
        let first = self.first.min(count.saturating_sub(capacity));
        if count > capacity {
            // A narrow strip shows the scroll arrows at both ends of the button area.
            let room = avail - 2 * ARROW;
            if room >= BUTTON {
                cols = (room / BUTTON).max(1) as usize;
                inner = room;
                let y = page.y + STRIP_BORDER;
                less = Some(Rect::new(after_pointer, y, ARROW, ROW_HEIGHT));
                more = Some(Rect::new(page.right() - ARROW, y, ARROW, ROW_HEIGHT));
            }
        }
        let x0 = after_pointer + if less.is_some() { ARROW } else { 0 };
        let capacity = (cols * rows as usize).max(1);
        let shown = count.saturating_sub(first).min(capacity);
        let mut rects = Vec::with_capacity(shown);
        for n in 0..shown {
            let col = (n % cols) as i32;
            let row = (n / cols) as i32;
            rects.push((
                items[first + n].0,
                Rect::new(
                    x0 + col * BUTTON,
                    page.y + STRIP_BORDER + row * ROW_HEIGHT,
                    BUTTON,
                    ROW_HEIGHT,
                ),
            ));
        }
        let _ = inner;
        StripLayout {
            page,
            strip,
            pointer,
            items: rects,
            less,
            more,
            cols,
            first,
            capacity,
        }
    }

    fn hit_at(&self, point: Point, layout: &StripLayout) -> Option<Hit> {
        if layout.less.is_some_and(|rect| rect.contains(point)) {
            return Some(Hit::Less);
        }
        if layout.more.is_some_and(|rect| rect.contains(point)) {
            return Some(Hit::More);
        }
        if layout.pointer.contains(point) {
            return Some(Hit::Pointer);
        }
        layout
            .items
            .iter()
            .find(|(_, rect)| rect.contains(point))
            .map(|(index, _)| Hit::Item(*index))
    }

    fn scroll(&mut self, less: bool, cx: &mut EventCx<'_, M>) {
        let first = if less {
            self.first.saturating_sub(1)
        } else {
            (self.first + 1).min(self.max_first())
        };
        if first != self.first {
            self.first = first;
            cx.request_redraw();
        }
    }

    /// Chooses a component as the user did.
    fn choose(&mut self, component: usize, shift: bool, cx: &mut EventCx<'_, M>) {
        self.picked = Some(component);
        self.sticky = shift;
        self.cursor = Some(component);
        self.reveal(component);
        cx.request_redraw();
        if let Some(message) = &self.on_pick {
            cx.emit(message(self.selected_index(), component));
        }
    }

    fn reveal(&mut self, component: usize) {
        let layout = self.strip_layout(
            self.base.size(),
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        let position = self
            .visible_items()
            .iter()
            .position(|(index, _)| *index == component);
        let Some(position) = position else {
            return;
        };
        if position < layout.first {
            self.first = position;
        } else if position >= layout.first + layout.capacity {
            self.first = position + 1 - layout.capacity;
        }
    }

    fn changed(&self, cx: &mut EventCx<'_, M>) {
        cx.notify = Some(Notify::Layout);
        if let Some(message) = &self.on_changed {
            cx.emit(message(self.layout()));
        }
    }

    fn set_pointer_pressed(&mut self, pressed: bool, cx: &mut EventCx<'_, M>) {
        if pressed {
            if self.picked.is_some() || self.sticky {
                self.picked = None;
                self.sticky = false;
                self.cursor = None;
                cx.request_redraw();
                if let Some(message) = &self.on_clear {
                    cx.emit(message());
                }
            }
        } else {
            // Choosing the pointer again keeps the cursor tool armed.
            self.cursor = None;
        }
    }

    fn open_menu(&mut self, point: Point, cx: &mut EventCx<'_, M>) {
        let strings = &cx.strings.palette;
        let menu = Menu::new()
            .item(MenuItem::new(strings.menu_properties.as_ref()).command(PROPERTIES))
            .separator()
            .item(
                MenuItem::new(strings.menu_show_hints.as_ref())
                    .checked(self.show_hints)
                    .command(SHOW_HINTS),
            )
            .item(MenuItem::new(strings.menu_hide.as_ref()).command(HIDE));
        cx.popup_widget_menu(
            menu,
            Rect::new(point.x, point.y, 1, 1),
            crate::popup::Placement::At,
        );
        cx.request_redraw();
    }

    fn toggle_hints(&mut self, cx: &mut EventCx<'_, M>) {
        self.show_hints = !self.show_hints;
        cx.request_redraw();
        self.changed(cx);
    }

    fn hide(&mut self, cx: &mut EventCx<'_, M>) {
        if !self.base.visible {
            return;
        }
        self.base.visible = false;
        cx.request_redraw();
        cx.notify = Some(Notify::Layout);
        if let Some(message) = &self.on_hide {
            cx.emit(message());
        }
        if let Some(message) = &self.on_changed {
            cx.emit(message(self.layout()));
        }
    }

    fn paint_item(
        &self,
        cx: &mut PaintCx<'_>,
        rect: Rect,
        image: Option<usize>,
        selected: bool,
        hot: bool,
        held: bool,
    ) {
        let sunken = selected || held;
        if (sunken || hot)
            && !cx.nine_slice_named(
                if held || selected {
                    "ToolBar.Button.Pressed"
                } else {
                    "ToolBar.Button.Hot"
                },
                rect,
            )
        {
            cx.edge(
                rect,
                if sunken {
                    Edge::SunkenThin
                } else {
                    Edge::RaisedThin
                },
            );
        }
        let shift = i32::from(sunken);
        let image = image
            .and_then(|index| self.images.as_ref()?.get(index))
            .cloned();
        if let Some(image) = &image {
            let size = self
                .images
                .as_ref()
                .map_or(Size::new(16, 16), ImageList::image_size);
            cx.image(
                Rect::from_origin_size(
                    Point::new(
                        rect.x + (rect.width - size.width) / 2 + shift,
                        rect.y + (rect.height - size.height) / 2 + shift,
                    ),
                    size,
                ),
                image,
            );
        }
    }

    fn paint_strip(&self, cx: &mut PaintCx<'_>, rect: Rect, metrics: &ThemeMetrics) {
        let layout = self.strip_layout(rect.size(), cx.text.font, cx.ui_style(), metrics);
        let strip = layout.strip.translate(rect.origin());
        if !cx.nine_slice_named("ToolBar.Background.Normal", strip) {
            let s = cx.scheme;
            cx.list().fill_rect(strip, s.button_face);
            cx.list()
                .fill_rect(Rect::new(strip.x, strip.y, strip.width, 1), s.button_shadow);
            cx.list().fill_rect(
                Rect::new(strip.x, strip.y + 1, strip.width, 1),
                s.button_highlight,
            );
        }
        let item_at = |index: usize| {
            self.pages
                .get(self.selected_index())
                .and_then(|page| page.components.get(index))
        };
        let pointer_hot = self.hovered == Some(Hit::Pointer);
        let pointer_held = self.pressed == Some(Hit::Pointer) && pointer_hot;
        self.paint_item(
            cx,
            layout.pointer.translate(rect.origin()),
            self.pointer_image,
            self.picked.is_none() && self.pointer_style == PointerStyle::Pressed,
            pointer_hot,
            pointer_held,
        );
        for (index, item_rect) in &layout.items {
            let Some(item) = item_at(*index) else {
                continue;
            };
            let hot = self.hovered == Some(Hit::Item(*index));
            self.paint_item(
                cx,
                item_rect.translate(rect.origin()),
                item.image,
                self.picked == Some(*index),
                hot,
                self.pressed == Some(Hit::Item(*index)) && hot,
            );
            if self.focused && self.picked == Some(*index) {
                cx.focus_rect(item_rect.inset(3).translate(rect.origin()));
            }
        }
        if let Some(less) = layout.less {
            let less = less.translate(rect.origin());
            let held = self.pressed == Some(Hit::Less) && self.hovered == Some(Hit::Less);
            arrow_button(cx, less, &LEFT, held, layout.first > 0);
        }
        if let Some(more) = layout.more {
            let more = more.translate(rect.origin());
            let held = self.pressed == Some(Hit::More) && self.hovered == Some(Hit::More);
            let count = self.visible_items().len();
            arrow_button(
                cx,
                more,
                &RIGHT,
                held,
                layout.first + layout.capacity < count,
            );
        }
    }
}

impl<M: 'static> Default for ComponentPalette<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for ComponentPalette<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Tabs,
            name: "Component palette".to_owned(),
            value: self
                .pages
                .get(self.selected_index())
                .map(|page| page.caption.clone()),
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants_all_buttons(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            keys_first: false,
            arrows: true,
            chars: false,
            all_keys: false,
            enter: false,
            tabs: false,
        }
    }

    fn hint_at(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<&str> {
        if !self.show_hints {
            return None;
        }
        let layout = self.strip_layout(self.base.size(), font, style, metrics);
        if layout.pointer.contains(point) {
            return Some("Pointer");
        }
        layout
            .items
            .iter()
            .find(|(_, rect)| rect.contains(point))
            .and_then(|(index, _)| {
                self.pages
                    .get(self.selected_index())?
                    .components
                    .get(*index)
            })
            .map(|item| {
                if item.hint.is_empty() {
                    item.name.as_str()
                } else {
                    item.hint.as_str()
                }
            })
    }

    fn tooltip_part_at(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Rect> {
        if !self.show_hints {
            return None;
        }
        let layout = self.strip_layout(self.base.size(), font, style, metrics);
        if layout.pointer.contains(point) {
            return Some(layout.pointer);
        }
        layout
            .items
            .iter()
            .find(|(_, rect)| rect.contains(point))
            .map(|(_, rect)| *rect)
    }

    fn preferred_size(&self, _font: Option<&Font>, _style: TextStyle) -> Option<Size> {
        Some(Size::new(
            self.base.bounds.width,
            DEFAULT_HEIGHT + (self.rows - 1) * ROW_HEIGHT,
        ))
    }

    fn cursor(&self, point: Point) -> crate::widget::Cursor {
        let bottom = self.base.size().height - 4;
        if self.base.enabled && self.base.size().height > DEFAULT_HEIGHT && point.y >= bottom {
            crate::widget::Cursor::ResizeVertical
        } else {
            crate::widget::Cursor::Arrow
        }
    }

    fn after_layout(&mut self, _cx: &mut EventCx<'_, M>) {
        if self.auto_rows {
            let rows = Self::rows_for_height(self.base.size().height);
            if rows != self.rows {
                self.rows = rows;
                self.first = self.first.min(self.max_first());
            }
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect;
        let metrics = *cx.metrics();
        self.tabs.paint(cx, rect, self.base.enabled);
        // The old page control's tab sheet covered the page frame's inside with the button
        // face; the palette draws that face itself (Vista's pane part is white inside).
        let face = cx.scheme.button_face;
        cx.list().fill_rect(
            TabStrip::page_area(rect.size(), &metrics).translate(rect.origin()),
            face,
        );
        cx.list().push_clip(rect);
        self.paint_strip(cx, rect, &metrics);
        cx.list().pop_clip();
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if event.button == crate::input::MouseButton::Right {
            if event.kind == PointerKind::Down && event.inside {
                self.open_menu(event.position, cx);
            }
            return;
        }
        let width = self.base.size().width;
        let metrics = cx.metrics;
        let font = cx.font();
        let style = cx.style;

        // The tabs and their scroll arrows.
        let tab_hot = self
            .tabs
            .hover(event.position, width, font, style, &metrics, event.inside);
        if event.kind == PointerKind::Down
            && event.inside
            && let Some(index) = self
                .tabs
                .pointer(event.position, width, font, style, &metrics)
        {
            self.change_page(index, cx);
        }
        if tab_hot {
            cx.request_redraw();
        }

        // The palette's bottom edge grows it to another row (the splitter drag).
        if self.base.enabled && event.kind == PointerKind::Down && event.inside {
            let bottom = self.base.size().height - 4;
            if event.position.y >= bottom {
                self.resize = Some((self.base.size().height, event.position.y));
                return;
            }
        }
        if let Some((height, start)) = self.resize {
            match event.kind {
                PointerKind::Move => {
                    let new = (height + event.position.y - start).max(DEFAULT_HEIGHT);
                    if new != self.base.size().height {
                        self.base.bounds.height = new;
                        self.rows = Self::rows_for_height(new);
                        self.first = self.first.min(self.max_first());
                        cx.notify = Some(Notify::Layout);
                        cx.request_redraw();
                    }
                }
                PointerKind::Up | PointerKind::Leave => {
                    self.resize = None;
                    self.auto_rows = true;
                    self.changed(cx);
                }
                _ => {}
            }
            return;
        }

        let layout = self.strip_layout(self.base.size(), font, style, &metrics);
        let hovered = if event.inside {
            self.hit_at(event.position, &layout)
        } else {
            None
        };
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.request_redraw();
        }
        match event.kind {
            PointerKind::Down => {
                self.pressed = hovered;
                cx.request_redraw();
            }
            PointerKind::Up => {
                let pressed = self.pressed.take();
                if pressed.is_some() && pressed == hovered {
                    match hovered {
                        Some(Hit::Pointer) => self.set_pointer_pressed(true, cx),
                        Some(Hit::Item(index)) => self.choose(index, event.shift, cx),
                        Some(Hit::Less) => self.scroll(true, cx),
                        Some(Hit::More) => self.scroll(false, cx),
                        None => {}
                    }
                }
                cx.request_redraw();
            }
            PointerKind::Leave => {
                self.pressed = None;
                cx.request_redraw();
            }
            PointerKind::Enter | PointerKind::Move => {}
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        // Ctrl+Tab cycles pages, as a page control does.
        if event.key == Key::Tab && event.modifiers.ctrl && !event.modifiers.alt {
            let count = self.tabs.captions.len();
            if count > 1 {
                let next = if event.modifiers.shift {
                    (self.tabs.active + count - 1) % count
                } else {
                    (self.tabs.active + 1) % count
                };
                self.change_page(next, cx);
                return true;
            }
            return false;
        }
        let items = self.visible_items();
        if items.is_empty() {
            return false;
        }
        let layout = self.strip_layout(self.base.size(), cx.font(), cx.style, &cx.metrics);
        let current = self
            .cursor
            .or(self.picked)
            .and_then(|index| items.iter().position(|(i, _)| *i == index))
            .unwrap_or(0);
        let next = match event.key {
            Key::Left => Some(current.saturating_sub(1)),
            Key::Right => (current + 1 < items.len()).then_some(current + 1),
            Key::Up => current.checked_sub(layout.cols),
            Key::Down => (current + layout.cols < items.len()).then_some(current + layout.cols),
            Key::Home => Some(0),
            Key::End => Some(items.len() - 1),
            Key::Enter | Key::Space => {
                let (index, _) = items[current];
                self.choose(index, event.modifiers.shift, cx);
                return true;
            }
            _ => None,
        };
        if let Some(next) = next {
            let (index, _) = items[next];
            self.cursor = Some(index);
            self.reveal(index);
            cx.request_redraw();
            return true;
        }
        false
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        if focused && self.cursor.is_none() {
            self.cursor = self
                .picked
                .or_else(|| self.visible_items().first().map(|(index, _)| *index));
        }
        cx.request_redraw();
    }

    fn menu_command(&mut self, command: u64, cx: &mut EventCx<'_, M>) {
        match command {
            PROPERTIES => {
                if let Some(message) = &self.on_properties {
                    cx.emit(message());
                }
            }
            SHOW_HINTS => self.toggle_hints(cx),
            HIDE => self.hide(cx),
            _ => {}
        }
    }
}

impl<M: 'static> Widget<M> for ComponentPalette<M> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Modifiers;
    use std::collections::VecDeque;

    fn palette(pages: usize, items: usize) -> ComponentPalette<u8> {
        let pages: Vec<PalettePage> = (0..pages)
            .map(|page| {
                PalettePage::new(format!("Page {page}"))
                    .components((0..items).map(|item| PaletteItem::new(format!("Item {item}"))))
            })
            .collect();
        ComponentPalette::new()
            .pages(pages)
            .on_pick(|page, item| (page * 100 + item) as u8)
            .on_clear(200)
    }

    fn press(
        palette: &mut ComponentPalette<u8>,
        kind: PointerKind,
        x: i32,
        y: i32,
        shift: bool,
    ) -> (Vec<u8>, bool) {
        let mut queue = VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        let event = PointerEvent {
            kind,
            position: Point::new(x, y),
            inside: true,
            clicks: 1,
            shift,
            ctrl: false,
            alt: false,
            logo: false,
            button: crate::input::MouseButton::Left,
        };
        palette.pointer(event, &mut cx);
        let redraw = cx.redraw;
        (queue.into_iter().collect(), redraw)
    }

    fn key(palette: &mut ComponentPalette<u8>, key: Key) -> Vec<u8> {
        let mut queue = VecDeque::new();
        let mut cx = EventCx::new(&mut queue);
        palette.key(&KeyEvent::press(key, Modifiers::NONE), &mut cx);
        queue.into_iter().collect()
    }

    #[test]
    fn choosing_a_component_and_the_pointer() {
        let mut p = palette(2, 3);
        // The first button is after the fixed 28 px pointer, 2 px down.
        let (messages, _) = press(&mut p, PointerKind::Down, 37, 29, false);
        assert!(messages.is_empty());
        let (messages, _) = press(&mut p, PointerKind::Up, 37, 29, false);
        assert_eq!(messages, vec![0]);
        assert_eq!(p.selected(), Some(0));
        assert!(!p.pointer_pressed());
        // The pointer clears it and sends the clear message.
        press(&mut p, PointerKind::Down, 9, 29, false);
        let (messages, _) = press(&mut p, PointerKind::Up, 9, 29, false);
        assert_eq!(messages, vec![200]);
        assert_eq!(p.selected(), None);
        assert!(p.pointer_pressed());
    }

    #[test]
    fn shift_keeps_the_pick_for_repeated_placement() {
        let mut p = palette(1, 3);
        press(&mut p, PointerKind::Down, 37, 29, true);
        press(&mut p, PointerKind::Up, 37, 29, true);
        assert!(p.sticky());
        p.clear_pick();
        assert_eq!(p.selected(), Some(0), "Shift+click stays armed");
        // A plain pick clears the sticky state, and then clear_pick resets.
        press(&mut p, PointerKind::Down, 65, 29, false);
        press(&mut p, PointerKind::Up, 65, 29, false);
        assert_eq!(p.selected(), Some(1));
        assert!(!p.sticky());
        p.clear_pick();
        assert_eq!(p.selected(), None);
    }

    #[test]
    fn a_narrow_strip_scrolls_by_one_button() {
        let mut p = palette(1, 20);
        p.base.bounds.width = 28 + 3 * BUTTON;
        p.base.bounds.height = DEFAULT_HEIGHT;
        let layout = p.strip_layout(
            p.base.size(),
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        assert!(layout.more.is_some(), "the strip overflows");
        let more = layout.more.unwrap();
        let y = more.y + more.height / 2;
        press(&mut p, PointerKind::Down, more.x + 3, y, false);
        press(&mut p, PointerKind::Up, more.x + 3, y, false);
        assert_eq!(p.first_component(), 1);
        let less = layout.less.unwrap();
        press(&mut p, PointerKind::Down, less.x + 3, y, false);
        press(&mut p, PointerKind::Up, less.x + 3, y, false);
        assert_eq!(p.first_component(), 0);
    }

    #[test]
    fn narrow_tabs_scroll_with_their_arrows() {
        let mut p = palette(12, 1);
        p.base.bounds.width = 120;
        let layout = p.strip_layout(
            p.base.size(),
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        let _ = layout;
        assert!(
            p.tabs
                .overflows(120, None, TextStyle::default(), &ThemeMetrics::default())
        );
        let arrows = TabStrip::arrows(120, &ThemeMetrics::default());
        let y = arrows.y + 3;
        // The right arrow is the second 16 px cell.
        press(&mut p, PointerKind::Down, arrows.x + 16 + 3, y, false);
        press(&mut p, PointerKind::Up, arrows.x + 16 + 3, y, false);
        assert!(p.tabs.first > 0, "the tab row scrolled");
    }

    #[test]
    fn rows_wrap_the_buttons() {
        let mut p = palette(1, 10);
        p.base.bounds.width = 28 + 6 * BUTTON;
        p.set_rows(2);
        let layout = p.strip_layout(
            p.base.size(),
            None,
            TextStyle::default(),
            &ThemeMetrics::default(),
        );
        assert_eq!(layout.cols, 5);
        assert_eq!(layout.items.len(), 10);
        assert_eq!(layout.items[0].1.y, layout.items[5].1.y - BUTTON);
        assert_eq!(layout.items[0].1.x, 32);
        assert_eq!(layout.items[5].1.x, 32);
        assert!(layout.less.is_none(), "wrapping replaces scrolling");
    }

    #[test]
    fn layout_round_trips_and_edits_pages_and_components() {
        let p = palette(2, 2);
        let layout = p.layout();
        let text = layout.save();
        let loaded = PaletteLayout::load(&text).expect("the RON loads");
        assert_eq!(loaded, layout);
        assert!(PaletteLayout::load("not ron").is_err());

        let mut edited = layout;
        assert!(edited.move_page(0, 1));
        assert_eq!(edited.pages[0].caption, "Page 1");
        assert!(edited.hide_page(1, true));
        assert!(!edited.pages[1].visible);
        assert!(edited.hide_component(0, 0, true));
        assert!(!edited.pages[0].components[0].visible);
        assert!(edited.move_component(0, 0, 1, 0));
        assert_eq!(edited.pages[1].components.len(), 3);
        assert!(edited.pages[1].components[2].visible);
    }

    #[test]
    fn hiding_a_page_or_a_component_removes_it_from_the_strip() {
        let mut p = palette(2, 3);
        let mut layout = p.layout();
        assert!(layout.hide_component(0, 1, true));
        assert!(layout.hide_page(1, true));
        assert!(p.apply_layout(&layout));
        assert_eq!(p.tabs.captions, vec!["Page 0".to_owned()]);
        assert_eq!(p.selected_index(), 0);
        assert_eq!(p.visible_items().len(), 2);
        assert!(
            p.button_rect(0, 1).is_none(),
            "the hidden component has no button"
        );
        assert!(p.button_rect(0, 2).is_some());
        assert!(p.pages_ref()[1].components.iter().all(|item| item.visible));
    }

    #[test]
    fn hint_text_comes_from_the_component_under_the_pointer() {
        let p = palette(1, 2);
        let metrics = ThemeMetrics::default();
        let hint = |p: &ComponentPalette<u8>, x, y| {
            p.hint_at(
                Point::new(x, y),
                None,
                TextStyle::default(),
                &metrics,
                crate::command_bar::CommandBarStyle::Native,
            )
            .map(str::to_owned)
        };
        assert_eq!(hint(&p, 37, 29), Some("Item 0".to_owned()));
        assert_eq!(hint(&p, 9, 29), Some("Pointer".to_owned()));
        assert_eq!(hint(&p, 600, 5), None);
        let mut hidden = p;
        hidden.set_show_hints(false);
        assert_eq!(hint(&hidden, 37, 29), None);
    }

    #[test]
    fn the_keyboard_moves_between_buttons_and_picks() {
        let mut p = palette(1, 3);
        p.base.bounds.width = 200;
        assert_eq!(key(&mut p, Key::Right), vec![]);
        assert_eq!(p.cursor(), Some(1));
        assert_eq!(key(&mut p, Key::Enter), vec![1]);
        assert_eq!(p.selected(), Some(1));
    }
}
