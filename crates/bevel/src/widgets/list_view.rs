//! List views in report, large-icon, small-icon and list modes (comctl32's `SysListView32`,
//! VCL's `TListView`). Report mode is the default; the icon modes lay out images and labels
//! and move the caret in two dimensions as Win32 does.
//!
//! Measured on Windows 2000 Task Manager: 17 px rows with 16×16 images (14 without), the
//! image 2 px in, the label right after it with the text 2 px further, the selection over
//! the label only (or the whole row with `row_select`), the selected image blended with the
//! highlight color, and subitems 6 px into their column.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
};

use crate::{
    color::Color,
    geometry::{Point, Rect, Size},
    image::{Image, ImageList},
    input::{Key, KeyEvent, Modifiers},
    paint::PaintCx,
    scroll::{Orientation, Scroll},
    text::{Font, TextStyle, ellipsize},
    theme::{Edge, ThemeMetrics},
    tooltip::Tooltip,
    widget::{
        AccessibilityCx, Accessible, AccessibleChild, Base, Cursor, EventCx, PointerEvent,
        PointerKind, Role, Wants, Widget, common_widget_methods, sealed::WidgetImpl,
    },
    widgets::{
        Alignment,
        header::{Column, HeaderAction, HeaderCore},
        list::{Changed, ListCore, Rows, row_height},
    },
};

/// A file drop handler: the item under the drop point (or `None`) and the files.
type FilesDropHandler<M> = Box<dyn Fn(Option<usize>, &[crate::DroppedFile]) -> Option<M>>;
type ToggleModifiersHandler<M> = Box<dyn Fn(usize, bool, Modifiers) -> M>;

/// The first column's image starts this far in.
const IMAGE_X: i32 = 2;
/// Text inside the label rectangle.
const LABEL_TEXT: i32 = 2;
/// Subitem text inside its column.
const CELL_LEFT: i32 = 6;
const CELL_RIGHT: i32 = 6;
/// Pixels an arrow click or Left/Right scrolls sideways.
const H_LINE: i32 = 8;
/// Win32's large-icon item spacing at 96 DPI (`SM_CXICONSPACING`/`SM_CYICONSPACING`).
const LARGE_CELL: i32 = 75;
/// The smallest small-icon column: Win32's `SM_CXSMICONSPACING`.
const SMALL_CELL_MIN: i32 = 75;
/// Space between an icon and the wrapped label under it.
const ICON_LABEL_GAP: i32 = 2;
/// Side of a report-view include check box (Win32 checkbox size at 96 DPI).
const CHECK_SIZE: i32 = 13;
/// Horizontal room reserved for the include check box before the first caption.
const CHECK_SPACE: i32 = 19;
/// The check drawn inside a check box (an original 7×7 mark).
const CHECK: [&str; 7] = [
    "......#", ".....##", "....##.", "#..##..", "##.##..", ".####..", "..###..",
];

/// How a [`ListView`] shows its rows (VCL's `TListView.ViewStyle`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ListViewStyle {
    /// Rows with column headers (VCL's `vsReport`).
    #[default]
    Report,
    /// A grid of 32×32 images with wrapped labels (VCL's `vsIcon`).
    LargeIcon,
    /// Sixteen-pixel images in columns of labels (VCL's `vsSmallIcon`).
    SmallIcon,
    /// A single column of sixteen-pixel images and labels (VCL's `vsList`).
    List,
}

/// One row of a [`ListView`] (VCL's `TListItem`): a caption with an image in the first
/// column, and text for the other columns. A row can be bold (an unread message) and a
/// subitem column can carry an image (a paperclip or priority mark) without an app-side
/// custom paint pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListItem {
    pub(crate) caption: String,
    pub(crate) image: Option<usize>,
    pub(crate) subitems: Vec<String>,
    /// Images for the subitem columns, indexed from column 1.
    pub(crate) subitem_images: Vec<Option<usize>>,
    /// Draws the row bold (an unread message in a mail client).
    pub(crate) bold: bool,
    /// Optional report-view include check box state (`None` draws no box).
    pub(crate) checked: Option<bool>,
    pub(crate) hint: String,
    pub(crate) tooltip: Option<Tooltip>,
}

impl ListItem {
    /// A row whose first column reads `caption`.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            ..Self::default()
        }
    }

    /// The index of its image in the list view's image list.
    pub fn image(mut self, index: usize) -> Self {
        self.image = Some(index);
        self
    }

    /// Adds the text of the next column.
    pub fn subitem(mut self, text: impl Into<String>) -> Self {
        self.subitems.push(text.into());
        self
    }

    /// An image for a subitem column, drawn before its text. `column` is 1 or more: the
    /// caption's image is [`image`](Self::image).
    pub fn subitem_image(mut self, column: usize, index: usize) -> Self {
        if column == 0 {
            return self.image(index);
        }
        let slot = column - 1;
        if self.subitem_images.len() <= slot {
            self.subitem_images.resize(slot + 1, None);
        }
        self.subitem_images[slot] = Some(index);
        self
    }

    /// Shows a report-view check box in the first column with this state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// The row's include check box state, when it has one.
    pub fn is_checked(&self) -> Option<bool> {
        self.checked
    }

    /// Draws the row's text bold (an unread message in a mail client).
    pub fn bold(mut self, bold: bool) -> Self {
        self.bold = bold;
        self
    }

    /// The plain tooltip text shown while the pointer rests on the row. A richer
    /// [`tooltip`](Self::tooltip) or [`ListView::tooltip_for`] takes precedence.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Rich tooltip content (text lines and an optional picture) for the row.
    /// [`ListView::tooltip_for`] is asked first when both are set.
    pub fn tooltip(mut self, tooltip: Tooltip) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    /// The row's first-column text.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// The text of column `column` (0 is the caption).
    pub fn text(&self, column: usize) -> &str {
        match column {
            0 => &self.caption,
            n => self.subitems.get(n - 1).map_or("", String::as_str),
        }
    }
}

/// A group of contiguous rows with a heading (VCL's `TListGroup`). Groups are opt-in:
/// without [`ListView::groups`] the list draws every row the same way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListGroup {
    caption: String,
    items: usize,
}

impl ListGroup {
    /// A group heading with no rows yet.
    pub fn new(caption: impl Into<String>) -> Self {
        Self {
            caption: caption.into(),
            items: 0,
        }
    }

    /// The number of following rows that belong to this group.
    pub fn items(mut self, items: usize) -> Self {
        self.items = items;
        self
    }

    /// The group's heading.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// How many rows the group holds.
    pub fn len(&self) -> usize {
        self.items
    }

    /// Whether the group holds no rows.
    pub fn is_empty(&self) -> bool {
        self.items == 0
    }
}

/// One row of the list's display: a group heading or an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DisplayRow {
    Group(usize),
    Item(usize),
}

enum Items {
    Owned(Vec<ListItem>),
    Virtual {
        count: usize,
        item: Box<dyn Fn(usize) -> ListItem>,
    },
}

impl Items {
    fn len(&self) -> usize {
        match self {
            Items::Owned(items) => items.len(),
            Items::Virtual { count, .. } => *count,
        }
    }

    fn get(&self, row: usize) -> Cow<'_, ListItem> {
        match self {
            Items::Owned(items) => items
                .get(row)
                .map_or_else(|| Cow::Owned(ListItem::default()), Cow::Borrowed),
            Items::Virtual { count, item } if row < *count => Cow::Owned(item(row)),
            Items::Virtual { .. } => Cow::Owned(ListItem::default()),
        }
    }

    fn get_mut(&mut self, row: usize) -> Option<&mut ListItem> {
        match self {
            Items::Owned(items) => items.get_mut(row),
            Items::Virtual { .. } => None,
        }
    }
}

/// Where the parts of a list view are, in widget coordinates.
struct Layout {
    header: Rect,
    rows: Rect,
    vbar: Option<Rect>,
    hbar: Option<Rect>,
    corner: Option<Rect>,
}

/// Rows with columns of text and an image (VCL's `TListView` in report style). Give it rows
/// with [`items`](Self::items), or let the app produce them on demand with
/// [`virtual_rows`](Self::virtual_rows).
pub struct ListView<M> {
    base: Base,
    header: HeaderCore,
    items: Items,
    /// Optional group headings, in display order.
    groups: Vec<ListGroup>,
    /// The display order when groups are present (heading and item rows); empty for a
    /// plain list, where a display row is the item row with the same index.
    display: Vec<DisplayRow>,
    /// A display index for each item row (only built when groups are present).
    item_rows: Vec<usize>,
    /// Selection, caret and vertical scrolling (display rows).
    core: ListCore,
    /// Sideways scrolling, in pixels.
    hscroll: Scroll,
    style: ListViewStyle,
    images: Option<ImageList>,
    /// The 16×16 images for small-icon, list and report views when a separate list is set.
    small_images: Option<ImageList>,
    row_select: bool,
    hide_selection: bool,
    /// Whether selected row images blend with the highlight (ILD_BLEND50).
    blend_selected_images: bool,
    show_header: bool,
    /// A fixed report-row height; `None` derives it from the font and small images.
    fixed_row_height: Option<i32>,
    /// Optional large-icon grid cell `(width, height)` override.
    large_cell: Option<(i32, i32)>,
    focused: bool,
    /// The last font and theme metrics the layout used, so programmatic selection can fit
    /// the scroll range and reveal a row without waiting for a key or paint.
    cached_font: RefCell<Option<Font>>,
    cached_metrics: Cell<ThemeMetrics>,
    /// Sends `message(top_row)` when vertical scrolling changes the top visible row.
    on_scroll: Option<Box<dyn Fn(usize) -> M>>,
    /// The item under the pointer (Vista hot tracking; XP has no list hot state).
    hovered: Option<usize>,
    /// The header has the mouse (a press or a divider drag started there).
    header_mouse: bool,
    on_change: Option<Box<dyn Fn(Option<usize>) -> M>>,
    on_click: Option<Box<dyn Fn(usize) -> M>>,
    on_activate: Option<Box<dyn Fn(usize) -> M>>,
    on_column_click: Option<Box<dyn Fn(usize) -> M>>,
    on_context_menu: Option<Box<dyn Fn(usize, Point) -> M>>,
    on_hover: Option<Box<dyn Fn(Option<usize>) -> M>>,
    /// Evaluates a row's tooltip on hover, for lazily built rich content.
    tooltip_for: Option<Box<dyn Fn(usize) -> Option<Tooltip>>>,
    /// Sends `(row, new_state)` when a report-view include check box is clicked
    /// or toggled with Space.
    on_toggle: Option<Box<dyn Fn(usize, bool) -> M>>,
    /// Like `on_toggle`, also reporting the modifier keys held for the click or key.
    on_toggle_modifiers: Option<ToggleModifiersHandler<M>>,
    /// Whether the selected rows can be dragged (the app supplies the drop targets).
    draggable: bool,
    /// Sends a message when files dropped from the OS land on the list, with the item under
    /// the drop point (`None` for empty space, a header, a scroll bar or a group heading).
    on_files_drop: Option<FilesDropHandler<M>>,
    /// The item highlighted as the file drop target while a file drag is over the list.
    file_hover: Option<usize>,
    /// Whether a file drag is over the list (the drop target may be empty space).
    file_hovering: bool,
}

impl<M> std::fmt::Debug for ListView<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListView")
            .field("base", &self.base)
            .field("columns", &self.header.columns)
            .field("rows", &self.items.len())
            .field("selected", &self.core.selected)
            .finish_non_exhaustive()
    }
}

/// A 13×13 sunken check box with an original check mark.
fn paint_check(cx: &mut PaintCx<'_>, rect: Rect, checked: bool, color: Color, background: Color) {
    cx.list().fill_rect(rect, background);
    cx.edge(rect, Edge::Sunken);
    if checked {
        let x = rect.x + (rect.width - 7) / 2;
        let y = rect.y + (rect.height - 7) / 2;
        cx.list().pattern(Point::new(x, y), &CHECK, color);
    }
}

/// Blends `tint` into `base` for the classic large-icon selection fill.
fn blend_selection(
    base: crate::color::Color,
    tint: crate::color::Color,
    weight: f32,
) -> crate::color::Color {
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * weight).round() as u8;
    crate::color::Color::new(
        mix(base.r, tint.r),
        mix(base.g, tint.g),
        mix(base.b, tint.b),
        0xff,
    )
}

impl<M: 'static> ListView<M> {
    /// An empty 250×150 list view (VCL's default size).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use bevel::{Column, ListItem, ListView, Ui};
    /// # fn build(ui: &mut Ui<()>) {
    /// ui.form().add(
    ///     ListView::new()
    ///         .column(Column::new("Name").with_width(160))
    ///         .column(Column::new("Size"))
    ///         .items([ListItem::new("readme.txt").subitem("1 KB")]),
    /// );
    /// # }
    /// ```
    pub fn new() -> Self {
        Self {
            base: Base::with_size(250, 150),
            header: HeaderCore::default(),
            items: Items::Owned(Vec::new()),
            groups: Vec::new(),
            display: Vec::new(),
            item_rows: Vec::new(),
            core: ListCore::new(Rows::Count(0)),
            hscroll: Scroll::new(Orientation::Horizontal),
            style: ListViewStyle::Report,
            images: None,
            small_images: None,
            row_select: false,
            hide_selection: true,
            blend_selected_images: true,
            show_header: true,
            fixed_row_height: None,
            large_cell: None,
            focused: false,
            cached_font: RefCell::new(None),
            cached_metrics: Cell::new(ThemeMetrics::default()),
            hovered: None,
            header_mouse: false,
            on_change: None,
            on_scroll: None,
            on_click: None,
            on_activate: None,
            on_column_click: None,
            on_context_menu: None,
            on_hover: None,
            tooltip_for: None,
            on_toggle: None,
            on_toggle_modifiers: None,
            draggable: false,
            on_files_drop: None,
            file_hover: None,
            file_hovering: false,
        }
    }

    common_widget_methods!();

    /// Adds a column.
    pub fn column(mut self, column: Column) -> Self {
        self.header.columns.push(column);
        self
    }

    /// Sets the rows.
    pub fn items(mut self, items: impl IntoIterator<Item = ListItem>) -> Self {
        self.set_items(items);
        self
    }

    /// Adds group headings. Each group owns the next `items` rows, in order; rows left
    /// over after the last group stay ungrouped. Headings are painted in the theme's group
    /// style (XP's black bold heading and blue rule, Vista's blue heading) and are not
    /// selectable.
    pub fn groups(mut self, groups: impl IntoIterator<Item = ListGroup>) -> Self {
        self.set_groups(groups);
        self
    }

    /// Replaces the group headings, keeping the selection where the rows still exist.
    pub fn set_groups(&mut self, groups: impl IntoIterator<Item = ListGroup>) {
        let selected: Vec<usize> = self.selected_rows();
        self.groups = groups.into_iter().collect();
        self.rebuild_display();
        let display: Vec<usize> = selected
            .into_iter()
            .filter_map(|item| self.display_of_item(item))
            .collect();
        self.core.selected = display.iter().copied().collect();
        self.core.caret = display.first().copied();
        self.core.clamp();
    }

    /// The group headings, in order.
    pub fn group_list(&self) -> &[ListGroup] {
        &self.groups
    }

    /// Rows the app produces on demand: `item(row)` is called only for rows being shown
    /// or searched, so the list can have millions.
    pub fn virtual_rows(
        mut self,
        count: usize,
        item: impl Fn(usize) -> ListItem + 'static,
    ) -> Self {
        let selected: Vec<usize> = self.selected_rows();
        let caret = self.selected();
        self.items = Items::Virtual {
            count,
            item: Box::new(item),
        };
        self.rebuild_display();
        let mapped: Vec<usize> = selected
            .into_iter()
            .filter_map(|item| self.display_of_item(item))
            .collect();
        self.core.selected = mapped.into_iter().collect();
        let careted = caret.and_then(|item| self.display_of_item(item));
        self.core.caret = careted;
        self.core.clamp();
        self
    }

    /// The images the rows show (VCL's `LargeImages` in icon view, `SmallImages` otherwise).
    pub fn with_images(mut self, images: ImageList) -> Self {
        self.images = Some(images);
        self
    }

    /// Replaces the row images without rebuilding the rows or changing the selection or
    /// scroll position. Reports, list, small-icon and large-icon views all address the new
    /// list by the image indices already on their rows. Silent.
    pub fn set_images(&mut self, images: ImageList) {
        self.images = Some(images);
    }

    /// Replaces one image in the row image list in place, keeping every row's image
    /// index, the selection and the scroll position. Silent; returns whether `index` existed.
    pub fn set_image(&mut self, index: usize, image: Image) -> bool {
        self.images
            .as_mut()
            .is_some_and(|images| images.set(index, image))
    }

    /// The row image list, if one is set.
    pub fn images(&self) -> Option<&ImageList> {
        self.images.as_ref()
    }

    /// The 16×16 images for report, list and small-icon views when they differ from the large
    /// icon list (VCL's `SmallImages`).
    pub fn small_images(mut self, images: ImageList) -> Self {
        self.small_images = Some(images);
        self
    }

    /// Sets the 16×16 images used by the report, list and small-icon views.
    pub fn set_small_images(&mut self, images: ImageList) {
        self.small_images = Some(images);
    }

    /// How the rows show: report, large icons, small icons or a plain list.
    pub fn with_style(mut self, style: ListViewStyle) -> Self {
        self.set_style(style);
        self
    }

    /// Switches the view without sending a message. The scroll positions go back to the top,
    /// as Win32's view switch does.
    pub fn set_style(&mut self, style: ListViewStyle) {
        if self.style == style {
            return;
        }
        self.style = style;
        self.header.offset = 0;
        self.hscroll.set_pos(0);
        self.core.scroll.set_pos(0);
    }

    /// How the rows show: report, large icons, small icons or a plain list.
    pub fn style(&self) -> ListViewStyle {
        self.style
    }

    /// Selects whole rows instead of the first column's label (VCL's `RowSelect`).
    pub fn row_select(mut self, row_select: bool) -> Self {
        self.row_select = row_select;
        self
    }

    /// Hides the selection while the list view doesn't have the focus (VCL's
    /// `HideSelection`, on by default). Off, it shows in the face color.
    pub fn hide_selection(mut self, hide: bool) -> Self {
        self.hide_selection = hide;
        self
    }

    /// Whether selected row images blend 50% with the highlight color (Windows'
    /// `ILD_BLEND50`, on by default). Turn off to keep a color swatch its true color in a
    /// selected row.
    pub fn blend_selected_images(mut self, blend: bool) -> Self {
        self.blend_selected_images = blend;
        self
    }

    /// Fixes the report-row height in pixels (VCL's `TListRowHeight`). Without it a
    /// report row is tall enough for its font and small images. Use this to align a report
    /// list with the app's 18 px text-grid rows. Silent; layout, hit testing, keyboard
    /// navigation and scroll ranges use the new height on the next layout.
    pub fn row_height(mut self, height: i32) -> Self {
        self.set_row_height(height);
        self
    }

    /// Fixes the report-row height in pixels, silently. See [`ListView::row_height`].
    pub fn set_row_height(&mut self, height: i32) {
        self.fixed_row_height = Some(height.max(1));
    }

    /// The fixed report-row height, if one was set with [`ListView::row_height`].
    pub fn fixed_row_height(&self) -> Option<i32> {
        self.fixed_row_height
    }

    /// Sets the large-icon grid cell size in pixels so captions can wrap over more lines.
    pub fn large_cell_size(mut self, width: i32, height: i32) -> Self {
        self.set_large_cell_size(width, height);
        self
    }

    /// Sets the large-icon grid cell size silently.
    pub fn set_large_cell_size(&mut self, width: i32, height: i32) {
        self.large_cell = Some((width.max(1), height.max(1)));
    }

    /// The large-icon grid cell size, if one was set with [`ListView::large_cell_size`].
    pub fn fixed_large_cell(&self) -> Option<(i32, i32)> {
        self.large_cell
    }

    /// Shows or hides the column headers.
    pub fn show_header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    /// Shows or hides the column headers (List view versus Details view).
    pub fn set_show_header(&mut self, show: bool) {
        self.show_header = show;
    }

    /// Lets more than one row be selected.
    pub fn multi_select(mut self, multi: bool) -> Self {
        self.core.multi = multi;
        self
    }

    /// Sends `message(row)` when the selection changes (the first selected row).
    pub fn on_change(mut self, message: impl Fn(Option<usize>) -> M + 'static) -> Self {
        self.on_change = Some(Box::new(message));
        self
    }

    /// Sends `message(row)` when the pointer enters a row or moves to another one, and
    /// `message(None)` when it leaves the rows (over a header, scroll bar or empty area, or
    /// out of the list). It runs on the same pointer event that moves the hover. For the
    /// row's tooltip itself, [`tooltip_for`](Self::tooltip_for) is evaluated synchronously
    /// when the tooltip is read.
    pub fn on_hover(mut self, message: impl Fn(Option<usize>) -> M + 'static) -> Self {
        self.on_hover = Some(Box::new(message));
        self
    }

    /// Sends `message(top_row)` when the view scrolls vertically to a new top row
    /// (wheel, scroll bar, keyboard or keeping a selection visible). For the
    /// large-icon grid, `top_row` is the top visible band.
    pub fn on_scroll(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_scroll = Some(Box::new(message));
        self
    }

    /// Sends `message(row)` when a row is single-clicked with the left button (the first
    /// press of a double-click too, before [`on_activate`](Self::on_activate)).
    #[doc(alias = "OnClick")]
    pub fn on_click(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_click = Some(Box::new(message));
        self
    }

    /// Sends `message(row)` when a row is double-clicked or Enter is pressed on it
    /// (`LVN_ITEMACTIVATE`).
    pub fn on_activate(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_activate = Some(Box::new(message));
        self
    }

    /// Sends `message(column)` when a column header is clicked (VCL's `OnColumnClick`).
    pub fn on_column_click(mut self, message: impl Fn(usize) -> M + 'static) -> Self {
        self.on_column_click = Some(Box::new(message));
        self
    }

    /// Sends `message(row, point)` when the user asks for a context menu on a row: a right
    /// click on it, or the context-menu key / Shift+F10 while a row has the caret. `point`
    /// is in the list view's own coordinates. Clicking outside a row does nothing and is
    /// not reported.
    pub fn on_context_menu(mut self, message: impl Fn(usize, Point) -> M + 'static) -> Self {
        self.on_context_menu = Some(Box::new(message));
        self
    }

    /// Supplies a row's tooltip when the pointer rests on it. The callback is evaluated on
    /// hover (not stored per row), so an app can build rich content lazily or from its
    /// model without sending a message; `None` falls back to the row's
    /// [`ListItem::tooltip`] / [`ListItem::hint`], then the list's own hint. Text lines are
    /// word-wrapped by [`TooltipOptions::max_width`](crate::TooltipOptions::max_width).
    pub fn tooltip_for(mut self, tooltip: impl Fn(usize) -> Option<Tooltip> + 'static) -> Self {
        self.tooltip_for = Some(Box::new(tooltip));
        self
    }

    /// Sends `(row, new_state)` when a row's report-view check box is clicked or toggled
    /// with Space. Add a check box with [`ListItem::checked`].
    pub fn on_toggle(mut self, message: impl Fn(usize, bool) -> M + 'static) -> Self {
        self.on_toggle = Some(Box::new(message));
        self
    }

    /// Like [`on_toggle`](Self::on_toggle), also passing the modifier keys held
    /// when the check box was clicked or Space was pressed.
    pub fn on_toggle_modifiers(
        mut self,
        message: impl Fn(usize, bool, Modifiers) -> M + 'static,
    ) -> Self {
        self.on_toggle_modifiers = Some(Box::new(message));
        self
    }

    /// Sets a row's check box state silently. Does nothing for a row without a check box or
    /// for a virtual row.
    pub fn set_row_checked(&mut self, row: usize, checked: bool) -> bool {
        if let Some(item) = self.items.get_mut(row)
            && item.checked.is_some()
        {
            item.checked = Some(checked);
            return true;
        }
        false
    }

    /// The check box state of `row`, when it has one.
    pub fn row_checked(&self, row: usize) -> Option<bool> {
        (row < self.len())
            .then(|| self.items.get(row).checked)
            .flatten()
    }

    /// Lets the selected rows start an in-app drag. The payload's
    /// [`ListViewDrag`](crate::ListViewDrag) has the rows and their captions; a tree view or
    /// another drop target takes it. Off by default.
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.draggable = draggable;
        self
    }

    /// [`draggable`](Self::draggable) without a builder.
    pub fn set_draggable(&mut self, draggable: bool) {
        self.draggable = draggable;
    }

    /// Sends a message when files are dropped on the list, with the item under the drop
    /// point (`None` for empty space, the header, a scroll bar or a group heading) and the
    /// files. A handler also makes the list a drop target, and the item under a file drag
    /// is highlighted while the drag is over it.
    pub fn on_files_dropped(
        mut self,
        handler: impl Fn(Option<usize>, &[crate::DroppedFile]) -> Option<M> + 'static,
    ) -> Self {
        self.on_files_drop = Some(Box::new(handler));
        self
    }

    /// Replaces the rows, keeping the selection where it still fits.
    pub fn set_items(&mut self, items: impl IntoIterator<Item = ListItem>) {
        let selected: Vec<usize> = self.selected_rows();
        let caret = self.selected();
        let items: Vec<ListItem> = items.into_iter().collect();
        self.items = Items::Owned(items);
        self.rebuild_display();
        let mapped: Vec<usize> = selected
            .into_iter()
            .filter_map(|item| self.display_of_item(item))
            .collect();
        self.core.selected = mapped.into_iter().collect();
        let careted = caret.and_then(|item| self.display_of_item(item));
        self.core.caret = careted;
        self.core.clamp();
    }

    /// Switches to rows produced on demand (see [`ListView::virtual_rows`]), keeping the
    /// selection where it still fits.
    pub fn set_virtual_rows(&mut self, count: usize, item: impl Fn(usize) -> ListItem + 'static) {
        let selected: Vec<usize> = self.selected_rows();
        let caret = self.selected();
        self.items = Items::Virtual {
            count,
            item: Box::new(item),
        };
        self.rebuild_display();
        let mapped: Vec<usize> = selected
            .into_iter()
            .filter_map(|item| self.display_of_item(item))
            .collect();
        self.core.selected = mapped.into_iter().collect();
        let careted = caret.and_then(|item| self.display_of_item(item));
        self.core.caret = careted;
        self.core.clamp();
    }

    /// Changes the number of virtual rows (after the app's data changed).
    pub fn set_count(&mut self, count: usize) {
        let selected: Vec<usize> = self.selected_rows();
        let caret = self.selected();
        if let Items::Virtual { count: c, .. } = &mut self.items {
            *c = count;
            self.rebuild_display();
            let mapped: Vec<usize> = selected
                .into_iter()
                .filter_map(|item| self.display_of_item(item))
                .collect();
            self.core.selected = mapped.into_iter().collect();
            let careted = caret.and_then(|item| self.display_of_item(item));
            self.core.caret = careted;
            self.core.clamp();
        }
    }

    /// How many rows the list holds.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the list holds no rows.
    pub fn is_empty(&self) -> bool {
        self.items.len() == 0
    }

    /// The row at `row`, or an empty one past the end.
    pub fn item(&self, row: usize) -> ListItem {
        self.items.get(row).into_owned()
    }

    /// The header's columns.
    pub fn columns(&self) -> &[Column] {
        &self.header.columns
    }

    /// Sets a column's width without sending a message.
    pub fn set_column_width(&mut self, column: usize, width: i32) {
        if let Some(c) = self.header.columns.get_mut(column) {
            c.width = width.max(0);
        }
    }

    /// Sets a column's caption without sending a message.
    pub fn set_column_caption(&mut self, column: usize, caption: impl Into<String>) {
        if let Some(c) = self.header.columns.get_mut(column) {
            c.caption = caption.into();
        }
    }

    /// Shows the sort arrow on `column`, pointing up when `ascending` (or hides it with
    /// `None`). XP and later draw the arrow; Classic ignores it, like comctl32 5.
    pub fn sort_indicator(mut self, sort: Option<(usize, bool)>) -> Self {
        self.header.sort = sort;
        self
    }

    /// Sets the sort arrow silently.
    pub fn set_sort_indicator(&mut self, sort: Option<(usize, bool)>) {
        self.header.sort = sort;
    }

    /// The selected row, if exactly one is selected.
    pub fn selected(&self) -> Option<usize> {
        self.core
            .selection()
            .and_then(|display| self.item_of_display(display))
    }

    /// Every selected row, in display order.
    pub fn selected_rows(&self) -> Vec<usize> {
        self.core
            .selected
            .iter()
            .filter_map(|display| self.item_of_display(*display))
            .collect()
    }

    /// Adds `row` to the selection or takes it out (a multi-select list), without sending
    /// a message.
    pub fn set_selected_row(&mut self, row: usize, selected: bool) {
        if row >= self.len() {
            return;
        }
        let Some(display) = self.display_of_item(row) else {
            return;
        };
        if selected {
            if !self.core.multi {
                self.core.selected.clear();
            }
            self.core.selected.insert(display);
            self.core.caret.get_or_insert(display);
        } else {
            self.core.selected.remove(&display);
        }
    }

    /// Whether the selection covers the whole row (see [`ListView::row_select`]).
    pub fn set_row_select(&mut self, row_select: bool) {
        self.row_select = row_select;
    }

    /// Whether the selection covers whole rows.
    pub fn is_row_select(&self) -> bool {
        self.row_select
    }

    /// Selects `row` alone (or nothing) and scrolls to it immediately, without sending a
    /// message.
    pub fn set_selected(&mut self, row: Option<usize>) {
        let row = row.filter(|r| *r < self.len());
        let display = row.and_then(|row| self.display_of_item(row));
        self.core.select(display);
        if let Some(row) = row {
            self.ensure_visible(row);
        }
    }

    /// Scrolls item `row` into view immediately, without changing the selection or sending a
    /// message. Returns whether the scroll position changed. Works in every view style; rows
    /// past the end are ignored.
    pub fn ensure_visible(&mut self, row: usize) -> bool {
        if row >= self.len() {
            return false;
        }
        let font = self.cached_font.borrow().clone();
        let metrics = self.cached_metrics.get();
        let before = (self.core.scroll.pos(), self.hscroll.pos());
        let layout = self.sync(font.as_ref(), &metrics);
        self.ensure_icon_visible(row, layout.rows, font.as_ref());
        before != (self.core.scroll.pos(), self.hscroll.pos())
    }

    /// The first visible row.
    pub fn top_row(&self) -> usize {
        self.item_of_display(self.core.top()).unwrap_or(0)
    }

    /// The row under the pointer, if any.
    pub fn hovered_row(&self) -> Option<usize> {
        self.hovered
    }

    /// Sets a row's plain tooltip text silently. Changes show on the next hover.
    pub fn set_row_hint(&mut self, row: usize, hint: impl Into<String>) {
        if let Items::Owned(items) = &mut self.items
            && let Some(item) = items.get_mut(row)
        {
            item.hint = hint.into();
        }
    }

    /// Sets or clears a row's rich tooltip silently. Changes show on the next hover;
    /// [`tooltip_for`](Self::tooltip_for) still takes precedence when it returns `Some`.
    pub fn set_row_tooltip(&mut self, row: usize, tooltip: Option<Tooltip>) {
        if let Items::Owned(items) = &mut self.items
            && let Some(item) = items.get_mut(row)
        {
            item.tooltip = tooltip;
        }
    }

    /// The row under a widget-relative point, for a context menu. `font` and `metrics` are
    /// the form's ([`Ui::font`](crate::Ui::font),
    /// [`Ui::theme_metrics`](crate::Ui::theme_metrics)), as with
    /// [`TreeView::hit_test`](crate::TreeView::hit_test). Returns `None` over a header,
    /// scroll bar, group heading or empty area.
    pub fn hit_test(
        &self,
        point: Point,
        font: Option<&Font>,
        metrics: &ThemeMetrics,
    ) -> Option<usize> {
        let layout = self.layout(font, metrics);
        if self.style == ListViewStyle::Report {
            if !layout.rows.contains(point) {
                return None;
            }
            let row = self.report_row_height(font);
            if row <= 0 {
                return None;
            }
            let index = self.core.top() + ((point.y - layout.rows.y) / row).max(0) as usize;
            self.item_of_display(index)
        } else {
            self.item_at(layout.rows, point, font)
        }
    }

    /// The number of display rows (items plus group headings).
    fn display_len(&self) -> usize {
        if self.groups.is_empty() {
            self.items.len()
        } else {
            self.display.len()
        }
    }

    fn display_row(&self, index: usize) -> Option<DisplayRow> {
        if self.groups.is_empty() {
            (index < self.items.len()).then_some(DisplayRow::Item(index))
        } else {
            self.display.get(index).copied()
        }
    }

    fn item_of_display(&self, display: usize) -> Option<usize> {
        match self.display_row(display)? {
            DisplayRow::Item(item) => Some(item),
            DisplayRow::Group(_) => None,
        }
    }

    fn display_of_item(&self, item: usize) -> Option<usize> {
        if item >= self.items.len() {
            return None;
        }
        if self.groups.is_empty() {
            Some(item)
        } else {
            self.item_rows.get(item).copied()
        }
    }

    /// Rebuilds the display order after the rows or groups change.
    fn rebuild_display(&mut self) {
        self.display.clear();
        self.item_rows.clear();
        let count = self.items.len();
        self.core.rows = Rows::Count(if self.groups.is_empty() {
            count
        } else {
            let mut item = 0;
            for (group, heading) in self.groups.iter().enumerate() {
                self.display.push(DisplayRow::Group(group));
                let end = (item + heading.items).min(count);
                while item < end {
                    self.item_rows.push(self.display.len());
                    self.display.push(DisplayRow::Item(item));
                    item += 1;
                }
            }
            while item < count {
                self.item_rows.push(self.display.len());
                self.display.push(DisplayRow::Item(item));
                item += 1;
            }
            self.display.len()
        });
    }

    fn report_row_height(&self, font: Option<&Font>) -> i32 {
        if let Some(height) = self.fixed_row_height {
            return height;
        }
        let image = self
            .active_images()
            .map_or(0, |list| list.image_size().height);
        (row_height(font) + 1).max(image + 1)
    }

    /// The image list the current view draws from: the large icons for large-icon view, the
    /// small list (or the only list) otherwise.
    fn active_images(&self) -> Option<&ImageList> {
        if self.style == ListViewStyle::LargeIcon {
            self.images.as_ref()
        } else {
            self.small_images.as_ref().or(self.images.as_ref())
        }
    }

    /// A large-icon cell's width: Win32's 75 px spacing, widened for bigger images.
    fn large_cell_width(&self) -> i32 {
        let image = self
            .images
            .as_ref()
            .map_or(0, |list| list.image_size().width);
        let width = self
            .large_cell
            .map_or(LARGE_CELL, |(width, _)| width.max(LARGE_CELL));
        width.max(image + 8)
    }

    fn large_cell_height(&self) -> i32 {
        let height = self
            .large_cell
            .map_or(LARGE_CELL, |(_, height)| height.max(LARGE_CELL));
        height.max(self.small_icon_height() + 8)
    }

    fn small_icon_height(&self) -> i32 {
        self.active_images()
            .map_or(16, |list| list.image_size().height)
    }

    /// A small-icon or list row's height: the icon or the text line, whichever is taller.
    fn small_row_height(&self, font: Option<&Font>) -> i32 {
        (row_height(font) + 1).max(self.small_icon_height() + 1)
    }

    /// A small-icon column's width, wide enough for the longest label in the list.
    fn small_cell_width(&self, font: Option<&Font>) -> i32 {
        let icon = self
            .active_images()
            .map_or(0, |list| list.image_size().width);
        let sample = self.items.len().min(200);
        let label = (0..sample)
            .map(|item| {
                crate::text::measure(font, &self.items.get(item).caption, TextStyle::default())
                    .width
            })
            .max()
            .unwrap_or(0);
        SMALL_CELL_MIN.max(icon + 2 * LABEL_TEXT + label + 8)
    }

    /// The large-icon grid's column count for an area `width` wide.
    fn icon_columns(&self, width: i32) -> usize {
        (width / self.large_cell_width().max(1)).max(1) as usize
    }

    fn icon_bands(&self, width: i32) -> i32 {
        let columns = self.icon_columns(width);
        let count = self.items.len();
        i32::try_from(count.div_ceil(columns)).unwrap_or(i32::MAX)
    }

    fn layout(&self, font: Option<&Font>, metrics: &ThemeMetrics) -> Layout {
        self.cached_font.replace(font.cloned());
        self.cached_metrics.set(*metrics);
        let size = self.base.size();
        let bar = metrics.scrollbar_size;
        let inner =
            Rect::from_origin_size(Point::default(), size).inset(metrics.field_border.max(0));
        let header_h = if self.show_header && self.style == ListViewStyle::Report {
            HeaderCore::height(font, metrics)
        } else {
            0
        };
        let row = self.report_row_height(font);
        let small_row = self.small_row_height(font);
        let cell_h = self.large_cell_height();
        let small_w = self.small_cell_width(font);
        let count = self.display_len();
        let (mut vbar, mut hbar) = (false, false);
        // Each bar takes room from the other direction: settle in two passes.
        for _ in 0..2 {
            let w = inner.width - if vbar { bar } else { 0 };
            let h = inner.height - header_h - if hbar { bar } else { 0 };
            let (content_w, content_h) = match self.style {
                ListViewStyle::Report => (
                    i64::from(self.header.width()),
                    count as i64 * i64::from(row),
                ),
                ListViewStyle::List => (0i64, count as i64 * i64::from(small_row)),
                ListViewStyle::LargeIcon => {
                    (0i64, i64::from(self.icon_bands(w)) * i64::from(cell_h))
                }
                ListViewStyle::SmallIcon => {
                    let per_column = (h / small_row.max(1)).max(1) as usize;
                    let columns = count.div_ceil(per_column);
                    (columns as i64 * i64::from(small_w), 0i64)
                }
            };
            hbar = content_w > i64::from(w);
            vbar = content_h > i64::from(h);
        }
        let client_w = inner.width - if vbar { bar } else { 0 };
        let client_h = inner.height - if hbar { bar } else { 0 };
        Layout {
            header: Rect::new(inner.x, inner.y, client_w, header_h),
            rows: Rect::new(inner.x, inner.y + header_h, client_w, client_h - header_h),
            vbar: vbar.then(|| {
                Rect::new(
                    inner.x + client_w,
                    inner.y + header_h,
                    bar,
                    (client_h - header_h).max(0),
                )
            }),
            hbar: hbar.then(|| Rect::new(inner.x, inner.y + client_h, client_w, bar)),
            corner: (vbar && hbar)
                .then(|| Rect::new(inner.x + client_w, inner.y + client_h, bar, bar)),
        }
    }

    /// The scroll ranges the current style and size need, from the stored positions.
    fn scroll_ranges(&self, layout: &Layout, font: Option<&Font>) -> (Scroll, Scroll) {
        let mut v = self.core.scroll;
        let mut h = self.hscroll;
        h.line = H_LINE;
        match self.style {
            ListViewStyle::Report => {
                v.set_range(
                    self.display_len() as i32,
                    ListCore::page(layout.rows.height, self.report_row_height(font)),
                );
                h.set_range(self.header.width(), layout.rows.width);
            }
            ListViewStyle::List => {
                v.set_range(
                    self.display_len() as i32,
                    ListCore::page(layout.rows.height, self.small_row_height(font)),
                );
                h.set_range(0, 0);
            }
            ListViewStyle::LargeIcon => {
                let bands = self.icon_bands(layout.rows.width);
                let cell_h = self.large_cell_height();
                v.set_range(bands, ListCore::page(layout.rows.height, cell_h));
                h.set_range(0, 0);
            }
            ListViewStyle::SmallIcon => {
                let per_column = (layout.rows.height / self.small_row_height(font)).max(1) as usize;
                let columns = self.items.len().div_ceil(per_column);
                let width =
                    i32::try_from(columns).unwrap_or(i32::MAX) * self.small_cell_width(font);
                h.set_range(width, layout.rows.width);
                v.set_range(1, 1);
            }
        }
        (v, h)
    }

    /// Updates both scroll ranges for the current size.
    fn sync(&mut self, font: Option<&Font>, metrics: &ThemeMetrics) -> Layout {
        let layout = self.layout(font, metrics);
        let (v, h) = self.scroll_ranges(&layout, font);
        self.core.scroll = v;
        self.hscroll = h;
        self.header.offset = h.pos();
        layout
    }

    /// The item under a point in an icon or list view.
    fn item_at(&self, area: Rect, point: Point, font: Option<&Font>) -> Option<usize> {
        if !area.contains(point) {
            return None;
        }
        let x = point.x - area.x;
        let y = point.y - area.y;
        let index = match self.style {
            ListViewStyle::LargeIcon => {
                let cell_w = self.large_cell_width();
                let cell_h = self.large_cell_height();
                let columns = self.icon_columns(area.width);
                let column = (x / cell_w).max(0) as usize;
                if column >= columns {
                    return None;
                }
                (self.core.scroll.pos().max(0) as usize + (y / cell_h).max(0) as usize) * columns
                    + column
            }
            ListViewStyle::SmallIcon => {
                let row = self.small_row_height(font);
                let per_column = (area.height / row).max(1) as usize;
                let column =
                    ((x + self.hscroll.pos()) / self.small_cell_width(font).max(1)).max(0) as usize;
                column * per_column + (y / row).max(0) as usize
            }
            ListViewStyle::List => {
                self.core.scroll.pos().max(0) as usize
                    + (y / self.small_row_height(font)).max(0) as usize
            }
            ListViewStyle::Report => return None,
        };
        (index < self.items.len()).then_some(index)
    }

    /// Scrolls an item into view in an icon view.
    fn ensure_icon_visible(&mut self, item: usize, area: Rect, font: Option<&Font>) {
        match self.style {
            ListViewStyle::LargeIcon => {
                let columns = self.icon_columns(area.width);
                let band = item / columns;
                let page = (area.height / self.large_cell_height()).max(1);
                let top = self.core.scroll.pos() as usize;
                if band < top {
                    self.core.scroll.set_pos(band as i32);
                } else if band >= top + page as usize {
                    self.core.scroll.set_pos((band + 1 - page as usize) as i32);
                }
            }
            ListViewStyle::SmallIcon => {
                let row = self.small_row_height(font);
                let per_column = (area.height / row).max(1) as usize;
                let column = item / per_column;
                let left = self.hscroll.pos() / self.small_cell_width(font).max(1);
                if column < left as usize {
                    self.hscroll
                        .set_pos(column as i32 * self.small_cell_width(font));
                } else {
                    let cell = self.small_cell_width(font);
                    let visible = (area.width / cell).max(1) as usize;
                    if column >= left as usize + visible {
                        self.hscroll.set_pos((column + 1 - visible) as i32 * cell);
                    }
                }
            }
            ListViewStyle::List | ListViewStyle::Report => {
                if let Some(display) = self.display_of_item(item) {
                    self.core.ensure_visible(display);
                }
            }
        }
    }

    fn report(&self, changed: Changed, cx: &mut EventCx<'_, M>) {
        if changed.selection
            && let Some(message) = &self.on_change
        {
            cx.emit(message(self.selected()));
        }
        if changed.selection || changed.redraw {
            cx.request_redraw();
        }
    }

    fn notify_scroll(&self, before_top: usize, cx: &mut EventCx<'_, M>) {
        let after = self.top_row();
        if after != before_top
            && let Some(message) = &self.on_scroll
        {
            cx.emit(message(after));
        }
    }

    /// The first column's image and label rectangles for a row at `y`, relative to the
    /// rows' area's left edge (before sideways scrolling).
    fn label_rect(
        &self,
        item: &ListItem,
        y: i32,
        row: i32,
        font: Option<&Font>,
    ) -> (Option<Rect>, Rect) {
        let first = self.header.columns.first().map_or(0, |c| c.width);
        let image = self.active_images().map(|list| {
            let size = list.image_size();
            Rect::new(
                IMAGE_X,
                y + (row - size.height) / 2,
                size.width,
                size.height,
            )
        });
        let mut left = image.map_or(IMAGE_X, |r| r.right());
        if item.checked.is_some() {
            left += CHECK_SPACE;
        }
        let style = TextStyle {
            bold: item.bold,
            ..TextStyle::default()
        };
        let text = crate::text::measure(font, &item.caption, style).width;
        let width = (text + 2 * LABEL_TEXT + 1).min(first - left).max(0);
        (image, Rect::new(left, y, width, row))
    }

    fn paint_rows(&self, cx: &mut PaintCx<'_>, area: Rect, row: i32) {
        let s = cx.scheme;
        let font = cx.text.font;
        let style = cx.ui_style();
        let show = self.focused || !self.hide_selection;
        let (sel_back, sel_text) = if self.focused {
            (s.highlight, s.highlight_text)
        } else {
            (s.button_face, s.button_text)
        };
        let sel_text = cx.text_color_named("ListView.Item.Selected", sel_text);
        let drop_text = cx.text_color_named("ListView.Item.Selected", s.highlight_text);
        let text_color = if self.base.enabled {
            s.window_text
        } else {
            s.gray_text
        };
        let edges = self.header.edges();
        let total = self.header.width();
        let mut scroll = self.core.scroll;
        scroll.set_range(
            i32::try_from(self.display_len()).unwrap_or(i32::MAX),
            ListCore::page(area.height, row),
        );
        let top = scroll.pos() as usize;
        let visible = (area.height + row - 1) / row;
        cx.list().push_clip(area);
        let x0 = area.x - self.header.offset;
        for i in 0..visible.max(0) as usize {
            let index = top + i;
            let Some(display) = self.display_row(index) else {
                break;
            };
            let y = area.y + i as i32 * row;
            let item_index = match display {
                DisplayRow::Group(group) => {
                    let heading = &self.groups[group];
                    let mut group_style = style;
                    group_style.bold = true;
                    let color = cx.text_color_named("ListView.Group", s.list_group_text());
                    let x = area.x + 8;
                    cx.list().push_clip(Rect::new(area.x, y, area.width, row));
                    cx.text(
                        Point::new(x, y + (row - row_height(font)) / 2),
                        &heading.caption,
                        color,
                        group_style,
                        None,
                    );
                    if let Some(rule) = cx.role_color("list_group_rule").or(Some(s.active_border)) {
                        let width = cx.measure(&heading.caption, group_style).width;
                        let start = (x + width + 8).min(area.right());
                        let end = area.right() - 4;
                        if start < end {
                            let line = Rect::new(start, y + row - 3, end - start, 1);
                            // XP's measured rule fades out to the window color.
                            cx.list().fill_gradient_h(line, rule, s.window);
                        }
                    }
                    cx.list().pop_clip();
                    continue;
                }
                DisplayRow::Item(item) => item,
            };
            let item = self.items.get(item_index);
            let mut row_style = style;
            row_style.bold = style.bold || item.bold;
            let selected = show && self.core.selected.contains(&index);
            let drop_here = self.file_hovering && self.file_hover == Some(item_index);
            let highlighted = selected || drop_here;
            let (back, fore) = if drop_here {
                (s.highlight, drop_text)
            } else {
                (sel_back, sel_text)
            };
            let (image, label) = self.label_rect(&item, y, row, font);
            let label = label.translate(Point::new(x0, 0));
            // Full-row selection covers the whole visible list width, including empty space
            // to the right of the last column, as Explorer's details view does.
            let full = Rect::new(
                x0,
                y,
                total.max(area.width + self.header.offset.max(0)),
                row,
            );
            // Vista Explorer highlights the whole first-column cell (and has a hot
            // row); XP highlights the icon and label and has no hot row. The theme's
            // `ListView.Item.Hot` part marks the Vista behavior.
            let vista_cell = !self.row_select && cx.part_named("ListView.Item.Hot").is_some();
            let themed = cx.part_named("ListView.Item.Selected").is_some();
            let cell = if self.row_select {
                full
            } else if vista_cell {
                Rect::new(
                    x0,
                    y,
                    self.header.columns.first().map_or(total, |c| c.width),
                    row,
                )
            } else if themed {
                Rect::new(
                    image.map_or(label.x, |r| r.x + x0),
                    label.y,
                    label.right() - image.map_or(label.x, |r| r.x + x0),
                    label.height,
                )
            } else {
                // Classic keeps its existing label-only fill rect.
                label
            };
            let hovered = !highlighted && self.hovered == Some(item_index);
            if highlighted && !cx.nine_slice_named("ListView.Item.Selected", cell) {
                cx.list().fill_rect(cell, back);
            } else if hovered && !cx.nine_slice_named("ListView.Item.Hot", cell) {
                // No hot art in this theme: leave the row normal.
            }
            if let (Some(image_rect), Some(list), Some(index)) =
                (image, self.active_images(), item.image)
                && let Some(picture) = list.get(index)
            {
                let dest = image_rect.translate(Point::new(x0, 0));
                cx.image(dest, picture);
                if highlighted && (self.focused || drop_here) && self.blend_selected_images {
                    // ILD_BLEND50: the icon half covered by the highlight color.
                    let mask = picture.silhouette().clone();
                    let source = Rect::from_origin_size(Point::default(), mask.size());
                    let tint = Color::new(back.r, back.g, back.b, 0x80);
                    cx.image_part(dest, &mask, source, tint);
                }
            }
            for (column, (c, (left, right))) in self.header.columns.iter().zip(&edges).enumerate() {
                let cell = Rect::new(area.x + left, y, right - left, row);
                if cell.width <= 0 || cell.right() < area.x || cell.x >= area.right() {
                    continue;
                }
                let (text, bounds) = if column == 0 {
                    let room = label.width - 2 * LABEL_TEXT;
                    (
                        item.caption.as_str(),
                        Rect::new(label.x + LABEL_TEXT, y, room, row),
                    )
                } else {
                    let room = cell.width - CELL_LEFT - CELL_RIGHT;
                    (
                        item.text(column),
                        Rect::new(cell.x + CELL_LEFT, y, room, row),
                    )
                };
                let subitem_icon = if column > 0
                    && let Some(index) = item.subitem_images.get(column - 1).copied().flatten()
                    && let Some(list) = self.active_images()
                    && let Some(picture) = list.get(index)
                {
                    Some((list.image_size(), picture))
                } else {
                    None
                };
                let icon_room = subitem_icon.map_or(0, |(size, _)| size.width + 2);
                // An empty cell keeps the old centered icon; a cell with text puts the icon
                // at the content edge before the text. In a column too narrow for the icon,
                // reduce the left padding so the icon keeps every pixel it can show.
                let empty_text = text.is_empty();
                let text = ellipsize(font, text, (bounds.width - icon_room).max(0), row_style);
                let width = cx.measure(&text, row_style).width;
                let (x, icon_x) = if column == 0 {
                    (bounds.x, None)
                } else if let Some((size, _)) = subitem_icon {
                    let icon_min = cell.x;
                    let icon_max = cell.x + (cell.width - size.width).max(0);
                    if empty_text {
                        let icon_x = cell.x + ((cell.width - size.width) / 2).max(0);
                        let x = match c.alignment {
                            Alignment::Left => bounds.x + icon_room,
                            Alignment::Center => bounds.x + (bounds.width - width) / 2,
                            Alignment::Right => bounds.right() - width,
                        };
                        (x, Some(icon_x))
                    } else {
                        match c.alignment {
                            Alignment::Left => {
                                let start = bounds.x.clamp(icon_min, icon_max);
                                (start + icon_room, Some(start))
                            }
                            Alignment::Center => {
                                let group = icon_room + width;
                                let start = (bounds.x + (bounds.width - group).max(0) / 2)
                                    .clamp(icon_min, icon_max);
                                (start + icon_room, Some(start))
                            }
                            Alignment::Right => {
                                let start =
                                    (bounds.right() - width - icon_room).clamp(icon_min, icon_max);
                                (start + icon_room, Some(start))
                            }
                        }
                    }
                } else {
                    let x = match c.alignment {
                        Alignment::Left => bounds.x,
                        Alignment::Center => bounds.x + (bounds.width - width) / 2,
                        Alignment::Right => bounds.right() - width,
                    };
                    (x, None)
                };
                if let (Some(icon_x), Some((size, picture))) = (icon_x, subitem_icon) {
                    let dest =
                        Rect::new(icon_x, y + (row - size.height) / 2, size.width, size.height);
                    cx.list().push_clip(cell);
                    cx.image(dest, picture);
                    if highlighted && (self.focused || drop_here) && self.blend_selected_images {
                        let mask = picture.silhouette().clone();
                        let source = Rect::from_origin_size(Point::default(), mask.size());
                        let tint = Color::new(back.r, back.g, back.b, 0x80);
                        cx.image_part(dest, &mask, source, tint);
                    }
                    cx.list().pop_clip();
                }
                let color = if highlighted && (column == 0 || self.row_select || drop_here) {
                    fore
                } else {
                    text_color
                };
                cx.list().push_clip(cell);
                cx.text(
                    Point::new(x, y + (row - row_height(font)) / 2),
                    &text,
                    color,
                    row_style,
                    None,
                );
                cx.list().pop_clip();
            }
            if let Some(checked) = item.checked {
                let check = Rect::new(
                    label.x - CHECK_SPACE + 1,
                    y + (row - CHECK_SIZE) / 2,
                    CHECK_SIZE,
                    CHECK_SIZE,
                );
                paint_check(cx, check, checked, s.window_text, s.window);
            }
            let caret = self.core.caret.map_or(index == 0, |c| c == index);
            if self.focused && caret {
                let ring = if self.row_select { full } else { label };
                let background = if highlighted { back } else { s.window };
                cx.focus_rect_over(ring, background);
            }
        }
        cx.list().pop_clip();
    }
    fn paint_large_icons(&self, cx: &mut PaintCx<'_>, area: Rect) {
        let s = cx.scheme;
        let font = cx.text.font;
        let style = cx.ui_style();
        let row = crate::text::measure(font, "Ag", TextStyle::default())
            .height
            .max(1);
        let cell_w = self.large_cell_width();
        let cell_h = self.large_cell_height();
        let columns = self.icon_columns(area.width);
        let top = self.core.scroll.pos().max(0) as usize;
        let show = self.focused || !self.hide_selection;
        let (sel_back, sel_text) = if self.focused {
            (s.highlight, s.highlight_text)
        } else {
            (s.button_face, s.button_text)
        };
        let drop_text = cx.text_color_named("ListView.Item.Selected", s.highlight_text);
        let text_color = if self.base.enabled {
            s.window_text
        } else {
            s.gray_text
        };
        let icon_size = self
            .images
            .as_ref()
            .map_or(32, |list| list.image_size().height);
        let label_top = icon_size + ICON_LABEL_GAP;
        let max_lines = ((cell_h - label_top - 2) / row).max(1) as usize;
        cx.list().push_clip(area);
        for item in 0..self.items.len() {
            let band = item / columns;
            if band < top {
                continue;
            }
            let y = area.y + (band - top) as i32 * cell_h;
            if y >= area.bottom() {
                break;
            }
            let column = item % columns;
            let x = area.x + column as i32 * cell_w;
            let entry = self.items.get(item);
            let selected = show && self.core.selected.contains(&item);
            let drop_here = self.file_hovering && self.file_hover == Some(item);
            let highlighted = selected || drop_here;
            let (back, fore) = if drop_here {
                (s.highlight, drop_text)
            } else {
                (sel_back, sel_text)
            };
            let caret = self.focused && self.core.caret.map_or(item == 0, |c| c == item);
            if highlighted {
                // Classic large-icon selection: a soft fill and outline around
                // the whole cell, not just the caption text.
                let cell = Rect::new(x + 1, y + 1, (cell_w - 2).max(0), (cell_h - 2).max(0));
                let strong = self.focused || drop_here;
                let fill = if strong {
                    blend_selection(s.window, s.highlight, 0.20)
                } else {
                    s.button_face
                };
                cx.list().fill_rect(cell, fill);
                cx.frame_rect(cell, if strong { s.highlight } else { s.button_shadow });
            }
            if let (Some(list), Some(index)) = (self.images.as_ref(), entry.image) {
                let size = list.image_size();
                let dest = Rect::new(
                    x + (cell_w - size.width) / 2,
                    y + 2,
                    size.width,
                    size.height,
                );
                if let Some(picture) = list.get(index) {
                    cx.image(dest, picture);
                    if highlighted && (self.focused || drop_here) && self.blend_selected_images {
                        let mask = picture.silhouette().clone();
                        let source = Rect::from_origin_size(Point::default(), mask.size());
                        let tint = Color::new(back.r, back.g, back.b, 0x80);
                        cx.image_part(dest, &mask, source, tint);
                    }
                }
            }
            let label_width = (cell_w - 6).max(1);
            let label = crate::widgets::Label::new(entry.caption.as_str())
                .show_accel_char(false)
                .word_wrap(true);
            let lines = label.lines(&entry.caption, font, style, label_width);
            let shown = lines.len().min(max_lines);
            let mut block = Rect::new(x + 2, y + label_top, cell_w - 4, 0);
            let cell_clip = Rect::new(x, y, cell_w, cell_h);
            for (n, (_, line)) in lines.iter().enumerate().take(shown) {
                let last = n + 1 == lines.len().min(max_lines);
                let text = if last && lines.len() > max_lines {
                    ellipsize(font, line, label_width, style)
                } else {
                    Cow::Borrowed(line.as_str())
                };
                let width = cx.measure(&text, style).width.min(label_width);
                let left = x + (cell_w - width) / 2;
                let line_rect = Rect::new(left, y + label_top + n as i32 * row, width, row);
                if highlighted {
                    let bounds = Rect::new(left, line_rect.y, width.max(1), row + 2);
                    if !cx.nine_slice_named("ListView.Item.Selected", bounds) {
                        cx.list().fill_rect(bounds, back);
                    }
                }
                cx.list().push_clip(cell_clip);
                cx.text(
                    Point::new(left, line_rect.y + if highlighted { 1 } else { 0 }),
                    &text,
                    if highlighted { fore } else { text_color },
                    style,
                    None,
                );
                cx.list().pop_clip();
                block.height += row;
            }
            if caret {
                let ring = Rect::new(block.x - 2, block.y - 1, block.width + 4, block.height + 2);
                cx.focus_rect_over(ring, if highlighted { back } else { s.window });
            }
        }
        cx.list().pop_clip();
    }

    /// The icon, label and selected label rectangle for a compact (small-icon or list) row.
    fn small_item_rects(
        &self,
        item: usize,
        bounds: Rect,
        font: Option<&Font>,
    ) -> (Option<Rect>, Rect) {
        let entry = self.items.get(item);
        let size = self
            .active_images()
            .map_or(Size::default(), |list| list.image_size());
        let icon = (size.width > 0).then(|| {
            Rect::new(
                bounds.x + 2,
                bounds.y + (bounds.height - size.height) / 2,
                size.width,
                size.height,
            )
        });
        let left = icon.map_or(bounds.x + 2, |r| r.right() + LABEL_TEXT);
        let text = crate::text::measure(font, &entry.caption, TextStyle::default()).width;
        let width = (text + 2 * LABEL_TEXT + 1)
            .min(bounds.right() - left)
            .max(0);
        (icon, Rect::new(left, bounds.y, width, bounds.height))
    }

    fn paint_compact(&self, cx: &mut PaintCx<'_>, area: Rect, small_icons: bool) {
        let s = cx.scheme;
        let font = cx.text.font;
        let style = cx.ui_style();
        let show = self.focused || !self.hide_selection;
        let (sel_back, sel_text) = if self.focused {
            (s.highlight, s.highlight_text)
        } else {
            (s.button_face, s.button_text)
        };
        let drop_text = cx.text_color_named("ListView.Item.Selected", s.highlight_text);
        let text_color = if self.base.enabled {
            s.window_text
        } else {
            s.gray_text
        };
        let row = self.small_row_height(font);
        let cell_w = self.small_cell_width(font);
        let per_column = if small_icons {
            (area.height / row).max(1) as usize
        } else {
            self.items.len().max(1)
        };
        let x_offset = if small_icons { self.hscroll.pos() } else { 0 };
        let first = if small_icons {
            (x_offset / cell_w).max(0) as usize
        } else {
            self.core.scroll.pos().max(0) as usize
        };
        cx.list().push_clip(area);
        for index in first.. {
            if index >= self.items.len() {
                break;
            }
            let (column, line) = if small_icons {
                (index / per_column, index % per_column)
            } else {
                (0, index - first)
            };
            let x = area.x + column as i32 * cell_w - x_offset;
            let y = area.y + line as i32 * row;
            if small_icons {
                if x >= area.right() {
                    break;
                }
                if x + cell_w <= area.x {
                    continue;
                }
            } else if y >= area.bottom() {
                break;
            }
            let bounds = Rect::new(x, y, if small_icons { cell_w } else { area.width }, row);
            let (icon, label) = self.small_item_rects(index, bounds, font);
            let selected = show && self.core.selected.contains(&index);
            let drop_here = self.file_hovering && self.file_hover == Some(index);
            let highlighted = selected || drop_here;
            let (back, fore) = if drop_here {
                (s.highlight, drop_text)
            } else {
                (sel_back, sel_text)
            };
            if highlighted {
                let highlight = Rect::new(label.x - LABEL_TEXT, label.y, label.width + 1, row);
                if !cx.nine_slice_named("ListView.Item.Selected", highlight) {
                    cx.list().fill_rect(highlight, back);
                }
            }
            if let (Some(dest), Some(list), Some(image)) =
                (icon, self.active_images(), self.items.get(index).image)
                && let Some(picture) = list.get(image)
            {
                cx.image(dest, picture);
                if highlighted && (self.focused || drop_here) && self.blend_selected_images {
                    let mask = picture.silhouette().clone();
                    let source = Rect::from_origin_size(Point::default(), mask.size());
                    let tint = Color::new(back.r, back.g, back.b, 0x80);
                    cx.image_part(dest, &mask, source, tint);
                }
            }
            let caption = self.items.get(index).caption.clone();
            let text = ellipsize(font, &caption, (label.width - 2 * LABEL_TEXT).max(0), style);
            cx.list().push_clip(label);
            cx.text(
                Point::new(
                    label.x + LABEL_TEXT,
                    y + (row - crate::text::measure(font, "Ag", style).height) / 2,
                ),
                &text,
                if highlighted { fore } else { text_color },
                style,
                None,
            );
            cx.list().pop_clip();
            let caret = self.focused && self.core.caret.map_or(index == 0, |c| c == index);
            if caret {
                let ring = Rect::new(label.x - LABEL_TEXT, label.y, label.width + 1, row);
                cx.focus_rect_over(ring, if highlighted { back } else { s.window });
            }
        }
        cx.list().pop_clip();
    }
}

impl<M: 'static> Default for ListView<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: 'static> WidgetImpl<M> for ListView<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: if self.style == ListViewStyle::Report {
                Role::Table
            } else {
                Role::List
            },
            name: String::new(),
            value: self
                .selected()
                .map(|row| self.items.get(row).caption.clone()),
            checked: None,
            description: None,
        }
    }

    fn accessible_children(&self, cx: &AccessibilityCx<'_>) -> Vec<AccessibleChild> {
        let layout = self.layout(cx.font, cx.metrics);
        let mut out = Vec::new();
        let push = |out: &mut Vec<AccessibleChild>, item: usize, bounds: Rect, selected: bool| {
            let data = self.items.get(item);
            out.push(AccessibleChild {
                role: Role::ListItem,
                name: data.caption.clone(),
                value: None,
                checked: data.checked.map(|checked| {
                    if checked {
                        crate::widgets::check::CheckState::Checked
                    } else {
                        crate::widgets::check::CheckState::Unchecked
                    }
                }),
                selected: Some(selected),
                expanded: None,
                disabled: false,
                bounds,
                id: item as u64,
            });
        };
        match self.style {
            ListViewStyle::Report => {
                let row = self.report_row_height(cx.font);
                let top = self.core.top();
                let visible = ((layout.rows.height + row - 1) / row).max(0) as usize;
                let count = self.display_len();
                for display in top..(top + visible).min(count) {
                    if let Some(DisplayRow::Item(item)) = self.display_row(display) {
                        let bounds = Rect::new(
                            layout.rows.x,
                            layout.rows.y + (display - top) as i32 * row,
                            layout.rows.width,
                            row,
                        );
                        push(
                            &mut out,
                            item,
                            bounds,
                            self.core.selected.contains(&display),
                        );
                    }
                }
            }
            ListViewStyle::List => {
                let row = self.small_row_height(cx.font);
                let top = self.core.top();
                let visible = ((layout.rows.height + row - 1) / row).max(0) as usize;
                let count = self.display_len();
                for display in top..(top + visible).min(count) {
                    if let Some(DisplayRow::Item(item)) = self.display_row(display) {
                        let bounds = Rect::new(
                            layout.rows.x,
                            layout.rows.y + (display - top) as i32 * row,
                            layout.rows.width,
                            row,
                        );
                        push(
                            &mut out,
                            item,
                            bounds,
                            self.core.selected.contains(&display),
                        );
                    }
                }
            }
            ListViewStyle::LargeIcon => {
                let cell_h = self.large_cell_height();
                let cell_w = self.large_cell_width();
                let columns = self.icon_columns(layout.rows.width).max(1);
                let top = self.core.scroll.pos().max(0) as usize;
                let bands = ((layout.rows.height + cell_h - 1) / cell_h).max(0) as usize;
                let count = self.items.len();
                for band in top..top + bands {
                    for column in 0..columns {
                        let item = band * columns + column;
                        if item >= count {
                            break;
                        }
                        let bounds = Rect::new(
                            layout.rows.x + column as i32 * cell_w,
                            layout.rows.y + (band - top) as i32 * cell_h,
                            cell_w,
                            cell_h,
                        );
                        push(&mut out, item, bounds, self.core.selected.contains(&item));
                    }
                }
            }
            ListViewStyle::SmallIcon => {
                let row = self.small_row_height(cx.font);
                let cell_w = self.small_cell_width(cx.font).max(1);
                let per_column = (layout.rows.height / row).max(1) as usize;
                let left = (self.hscroll.pos() / cell_w).max(0) as usize;
                let visible_cols = (layout.rows.width / cell_w + 1).max(1) as usize;
                let count = self.items.len();
                for column in left..left + visible_cols {
                    for r in 0..per_column {
                        let item = column * per_column + r;
                        if item >= count {
                            break;
                        }
                        let bounds = Rect::new(
                            layout.rows.x + column as i32 * cell_w - self.hscroll.pos(),
                            layout.rows.y + r as i32 * row,
                            cell_w,
                            row,
                        );
                        push(&mut out, item, bounds, self.core.selected.contains(&item));
                    }
                }
            }
        }
        out
    }

    fn a11y_click(&mut self, id: u64, cx: &mut EventCx<'_, M>) -> bool {
        let item = id as usize;
        if item >= self.items.len() {
            return false;
        }
        let Some(display) = self.display_of_item(item) else {
            return false;
        };
        let changed = self.core.go_to(display, false, false, false);
        let layout = self.layout(cx.font(), &cx.metrics);
        self.ensure_icon_visible(item, layout.rows, cx.font());
        self.report(
            Changed {
                selection: changed,
                redraw: true,
            },
            cx,
        );
        true
    }

    fn a11y_scroll_into_view(&mut self, id: u64) -> bool {
        let item = id as usize;
        if item >= self.items.len() {
            return false;
        }
        let metrics = crate::theme::ThemeMetrics::default();
        let layout = self.layout(None, &metrics);
        self.ensure_icon_visible(item, layout.rows, None);
        true
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            keys_first: false,
            arrows: true,
            chars: true,
            all_keys: false,
            enter: false,
            tabs: false,
        }
    }

    fn has_caret(&self) -> bool {
        false
    }

    fn context_menu_point(
        &self,
        font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Option<Point> {
        let item = self.item_of_display(self.core.caret?)?;
        let layout = self.layout(font, metrics);
        let area = layout.rows;
        match self.style {
            ListViewStyle::Report | ListViewStyle::List => {
                let row = if self.style == ListViewStyle::Report {
                    self.report_row_height(font)
                } else {
                    self.small_row_height(font)
                };
                let display = self.display_of_item(item)?;
                let top = self.core.top();
                let y = area.y
                    + (display.saturating_sub(top) as i32)
                        .saturating_mul(row)
                        .saturating_add(row / 2);
                Some(Point::new(area.x + 12.min(area.width / 2), y))
            }
            ListViewStyle::LargeIcon => {
                let columns = self.icon_columns(area.width).max(1);
                let cell_w = self.large_cell_width();
                let cell_h = self.large_cell_height();
                let band = item / columns;
                let column = item % columns;
                let top = self.core.scroll.pos().max(0) as usize;
                Some(Point::new(
                    area.x
                        + (column as i32)
                            .saturating_mul(cell_w)
                            .saturating_add(cell_w / 2),
                    area.y
                        + (band.saturating_sub(top) as i32)
                            .saturating_mul(cell_h)
                            .saturating_add(cell_h / 2),
                ))
            }
            ListViewStyle::SmallIcon => {
                let row = self.small_row_height(font).max(1);
                let per_column = (area.height / row).max(1) as usize;
                let cell_w = self.small_cell_width(font);
                let column = item / per_column;
                let line = item % per_column;
                Some(Point::new(
                    area.x
                        + (column as i32)
                            .saturating_mul(cell_w)
                            .saturating_sub(self.hscroll.pos())
                        + cell_w / 2,
                    area.y + (line as i32).saturating_mul(row).saturating_add(row / 2),
                ))
            }
        }
    }

    fn context_menu(&mut self, at: Point, cx: &mut EventCx<'_, M>) -> bool {
        let Some(row) = self.hit_test(at, cx.font(), &cx.metrics) else {
            return false;
        };
        let Some(message) = &self.on_context_menu else {
            return false;
        };
        let message = message(row, at);
        cx.emit(message);
        true
    }

    fn cursor(&self, point: Point) -> Cursor {
        let layout = self.layout(None, &ThemeMetrics::default());
        if self.style == ListViewStyle::Report
            && self.show_header
            && (self.header_mouse || layout.header.contains(point))
        {
            self.header.cursor(point - layout.header.origin())
        } else {
            Cursor::Arrow
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let metrics = *cx.metrics();
        let rect = cx.rect;
        let font = cx.text.font;
        if !cx.nine_slice_named("ListView.Field.Normal", rect) {
            cx.list().fill_rect(rect, s.window);
            cx.edge(rect, Edge::Sunken);
        }
        let layout = self.layout(font, &metrics);
        let origin = rect.origin();
        if self.show_header && self.style == ListViewStyle::Report {
            // Continue the header face over the top of the vertical scrollbar so there is
            // no blank corner above it; the scrollbar starts below the header, leaving its
            // hit rect and the header's own hit rects unchanged.
            let paint_header = Rect::new(
                layout.header.x,
                layout.header.y,
                layout.header.width + layout.vbar.map_or(0, |bar| bar.width),
                layout.header.height,
            );
            self.header.paint(cx, paint_header.translate(origin));
        }
        let area = layout.rows.translate(origin);
        match self.style {
            ListViewStyle::Report => self.paint_rows(cx, area, self.report_row_height(font)),
            ListViewStyle::LargeIcon => self.paint_large_icons(cx, area),
            ListViewStyle::SmallIcon => self.paint_compact(cx, area, true),
            ListViewStyle::List => self.paint_compact(cx, area, false),
        }
        let (vscroll, hscroll) = self.scroll_ranges(&layout, font);
        if let Some(bar) = layout.vbar {
            let mut scroll = vscroll;
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        if let Some(bar) = layout.hbar {
            let mut scroll = hscroll;
            scroll.enabled = self.base.enabled;
            scroll.paint(cx, bar.translate(origin));
        }
        if let Some(corner) = layout.corner {
            let corner = corner.translate(origin);
            cx.list().fill_rect(corner, s.button_face);
            crate::frame::paint_scroll_corner_grip(cx, corner);
        }
    }

    fn accepts_files(&self) -> bool {
        self.on_files_drop.is_some()
    }

    fn files_hover_at(&mut self, point: Point, hovered: bool, cx: &mut EventCx<'_, M>) {
        if self.on_files_drop.is_none() {
            return;
        }
        let target = if hovered {
            self.hit_test(point, cx.font(), &cx.metrics)
        } else {
            None
        };
        if self.file_hover != target || self.file_hovering != hovered {
            self.file_hover = target;
            self.file_hovering = hovered;
            cx.request_redraw();
        }
    }

    fn files_dropped(
        &mut self,
        files: &[crate::DroppedFile],
        point: Point,
        cx: &mut EventCx<'_, M>,
    ) {
        if self.on_files_drop.is_none() {
            return;
        }
        let item = self.hit_test(point, cx.font(), &cx.metrics);
        if self.file_hover.take().is_some() || self.file_hovering {
            self.file_hovering = false;
            cx.request_redraw();
        }
        if let Some(handler) = &self.on_files_drop
            && let Some(message) = handler(item, files)
        {
            cx.emit(message);
        }
    }

    fn drag_source(&self, _point: Point) -> Option<crate::DragData> {
        if !self.draggable || !self.base.enabled {
            return None;
        }
        let rows = self.selected_rows();
        if rows.is_empty() {
            return None;
        }
        let text = rows
            .iter()
            .map(|row| self.item(*row).caption().to_owned())
            .collect::<Vec<_>>()
            .join("\n");
        Some(crate::DragData::text(text.clone()).custom(crate::ListViewDrag { rows, text }))
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let scroll_before = self.top_row();
        let font = cx.font();
        let metrics = cx.metrics;
        let row = self.report_row_height(font);
        let layout = self.sync(font, &metrics);
        let down = event.kind == PointerKind::Down;
        // Update the hovered row before any header or scroll-bar early return, so moving
        // from a row onto the header (or a bar) clears the row hover and reports `None`.
        if matches!(
            event.kind,
            PointerKind::Enter | PointerKind::Move | PointerKind::Leave
        ) {
            let hovered = if event.kind != PointerKind::Leave && event.inside {
                if self.style == ListViewStyle::Report {
                    if layout.rows.contains(event.position) {
                        let y = event.position.y - layout.rows.y;
                        let index = self.core.top() + (y / row.max(1)).max(0) as usize;
                        self.item_of_display(index)
                    } else {
                        None
                    }
                } else {
                    self.item_at(layout.rows, event.position, font)
                }
            } else {
                None
            };
            if hovered != self.hovered {
                self.hovered = hovered;
                cx.request_redraw();
                if let Some(message) = &self.on_hover {
                    cx.emit(message(hovered));
                }
            }
        }
        for (bar, vertical) in [(layout.vbar, true), (layout.hbar, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.core.scroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() || (down && bar.contains(event.position)) {
                if scroll.pointer(bar, event, cx) {
                    self.header.offset = self.hscroll.pos();
                    cx.request_redraw();
                }
                self.notify_scroll(scroll_before, cx);
                return;
            }
        }
        let over_header = self.style == ListViewStyle::Report
            && self.show_header
            && layout.header.contains(event.position);
        if self.header_mouse
            || (over_header
                && (down || matches!(event.kind, PointerKind::Enter | PointerKind::Move)))
            || (matches!(event.kind, PointerKind::Leave) && self.header.hovered.is_some())
        {
            if down && over_header {
                self.header_mouse = true;
            } else if event.kind == PointerKind::Up || (!down && !self.header_mouse && !over_header)
            {
                self.header_mouse = false;
            }
            let mut local = event;
            local.position = event.position - layout.header.origin();
            let hovered = self.header.hovered;
            let action = self.header.pointer(local, layout.header.height);
            if hovered != self.header.hovered {
                cx.request_redraw();
            }
            if let Some(HeaderAction::Click(column)) = action
                && let Some(message) = &self.on_column_click
            {
                cx.emit(message(column));
            }
            if matches!(
                action,
                Some(HeaderAction::Resize(_) | HeaderAction::ResizeEnd(_))
            ) {
                self.sync(font, &metrics);
            }
            if self.header_mouse || down || over_header {
                return;
            }
        }
        if self.style != ListViewStyle::Report {
            if !down {
                return;
            }
            if let Some(item) = self.item_at(layout.rows, event.position, font) {
                let changed = self.core.go_to(item, event.shift, event.command(), true);
                self.ensure_icon_visible(item, layout.rows, font);
                self.report(
                    Changed {
                        selection: changed,
                        redraw: true,
                    },
                    cx,
                );
                if event.clicks == 1
                    && let Some(message) = &self.on_click
                {
                    cx.emit(message(item));
                }
                if event.clicks == 2
                    && let Some(message) = &self.on_activate
                {
                    cx.emit(message(item));
                }
                self.notify_scroll(scroll_before, cx);
            } else if layout.rows.contains(event.position) {
                // A click past the last item clears the selection.
                let had = !self.core.selected.is_empty();
                self.core.selected.clear();
                self.core.caret = None;
                self.report(
                    Changed {
                        selection: had,
                        redraw: true,
                    },
                    cx,
                );
            }
            return;
        }
        // A click below the last row clears the selection; a group heading does nothing.
        if down && layout.rows.contains(event.position) {
            let y = event.position.y - layout.rows.y;
            let index = self.core.top() + (y / row) as usize;
            match self.display_row(index) {
                None => {
                    let had = !self.core.selected.is_empty();
                    self.core.selected.clear();
                    self.report(
                        Changed {
                            selection: had,
                            redraw: true,
                        },
                        cx,
                    );
                    return;
                }
                Some(DisplayRow::Group(_)) => return,
                Some(DisplayRow::Item(_)) => {}
            }
        }
        let clicked_item = if down && event.clicks == 1 && layout.rows.contains(event.position) {
            let y = event.position.y - layout.rows.y;
            let index = self.core.top() + (y / row.max(1)).max(0) as usize;
            self.item_of_display(index)
        } else {
            None
        };
        if down
            && event.clicks == 1
            && layout.rows.contains(event.position)
            && let Some(item_index) = clicked_item
        {
            let item = self.items.get(item_index);
            if let Some(checked) = item.checked {
                let image_right = self
                    .active_images()
                    .map(|list| IMAGE_X + list.image_size().width);
                let check_x =
                    layout.rows.x - self.header.offset + image_right.unwrap_or(IMAGE_X) + 1;
                let y = event.position.y - layout.rows.y;
                let display = self.core.top() + (y / row.max(1)).max(0) as usize;
                let row_y = layout.rows.y + (display.saturating_sub(self.core.top()) as i32) * row;
                let check = Rect::new(
                    check_x,
                    row_y + (row - CHECK_SIZE) / 2,
                    CHECK_SIZE,
                    CHECK_SIZE,
                );
                if check.contains(event.position) {
                    if let Some(message) = &self.on_toggle_modifiers {
                        let modifiers = Modifiers {
                            shift: event.shift,
                            ctrl: event.ctrl,
                            alt: event.alt,
                            logo: event.logo,
                        };
                        cx.emit(message(item_index, !checked, modifiers));
                    } else if let Some(message) = &self.on_toggle {
                        cx.emit(message(item_index, !checked));
                    }
                    let before = (self.core.selected.clone(), self.core.caret);
                    self.core.select(Some(display));
                    let changed = before != (self.core.selected.clone(), self.core.caret);
                    self.report(
                        Changed {
                            selection: changed,
                            redraw: true,
                        },
                        cx,
                    );
                    return;
                }
            }
        }
        let (changed, double) = self.core.pointer(layout.rows, row, event, false, cx);
        self.report(changed, cx);
        if let (Some(item), Some(message)) = (clicked_item, &self.on_click) {
            cx.emit(message(item));
        }
        if let (Some(row), Some(message)) = (double, &self.on_activate)
            && let Some(item) = self.item_of_display(row)
        {
            cx.emit(message(item));
        }
        self.notify_scroll(scroll_before, cx);
    }

    fn timer(&mut self, cx: &mut EventCx<'_, M>) {
        let scroll_before = self.top_row();
        let metrics = cx.metrics;
        let layout = self.sync(cx.font(), &metrics);
        for (bar, vertical) in [(layout.vbar, true), (layout.hbar, false)] {
            let Some(bar) = bar else { continue };
            let scroll = if vertical {
                &mut self.core.scroll
            } else {
                &mut self.hscroll
            };
            if scroll.is_pressed() {
                if scroll.timer(bar, cx) {
                    self.header.offset = self.hscroll.pos();
                    cx.request_redraw();
                }
                self.notify_scroll(scroll_before, cx);
                return;
            }
        }
        let changed = self.core.timer(layout.rows, cx);
        self.report(changed, cx);
        self.notify_scroll(scroll_before, cx);
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        // Keys with Alt are system keys (WM_SYSKEYDOWN): Alt+Enter is for the menus.
        if !event.pressed || event.modifiers.alt || event.key == Key::Escape {
            return false;
        }
        let scroll_before = self.top_row();
        let metrics = cx.metrics;
        self.sync(cx.font(), &metrics);
        match event.key {
            Key::Space if self.style == ListViewStyle::Report => {
                if let Some(display) = self.core.caret
                    && let Some(item_index) = self.item_of_display(display)
                {
                    let checked = self.items.get(item_index).checked;
                    if let Some(checked) = checked {
                        if let Some(message) = &self.on_toggle_modifiers {
                            cx.emit(message(item_index, !checked, event.modifiers));
                        } else if let Some(message) = &self.on_toggle {
                            cx.emit(message(item_index, !checked));
                        }
                        return true;
                    }
                }
            }
            Key::Enter => {
                if let (Some(row), Some(message)) = (self.core.caret, &self.on_activate)
                    && let Some(item) = self.item_of_display(row)
                {
                    cx.emit(message(item));
                }
                return true;
            }
            Key::Left | Key::Right if self.style == ListViewStyle::Report => {
                let step = if event.key == Key::Left {
                    -H_LINE
                } else {
                    H_LINE
                };
                if self.hscroll.set_pos(self.hscroll.pos() + step) {
                    self.header.offset = self.hscroll.pos();
                    cx.request_redraw();
                }
                return true;
            }
            _ => {}
        }
        if self.style != ListViewStyle::Report {
            if self.style == ListViewStyle::List {
                return match self.core.key(event) {
                    Some(changed) => {
                        self.report(changed, cx);
                        self.notify_scroll(scroll_before, cx);
                        true
                    }
                    None => false,
                };
            }
            let font = cx.font();
            let layout = self.layout(font, &cx.metrics);
            let area = layout.rows;
            let len = self.items.len();
            if len == 0 {
                return false;
            }
            let last = len - 1;
            let no_caret = self.core.caret.is_none();
            let caret = self.core.caret.unwrap_or(0).min(last);
            let target = match self.style {
                ListViewStyle::LargeIcon => {
                    let columns = self.icon_columns(area.width);
                    let page = (area.height / self.large_cell_height()).max(1) as usize;
                    if no_caret
                        && !matches!(
                            event.key,
                            Key::Home | Key::End | Key::PageUp | Key::PageDown
                        )
                    {
                        Some(0)
                    } else {
                        match event.key {
                            Key::Left if !caret.is_multiple_of(columns) => Some(caret - 1),
                            Key::Right if caret % columns + 1 < columns && caret < last => {
                                Some(caret + 1)
                            }
                            Key::Up => Some(caret.saturating_sub(columns)),
                            Key::Down => Some((caret + columns).min(last)),
                            Key::Home => Some(0),
                            Key::End => Some(last),
                            Key::PageUp => Some(caret.saturating_sub(columns * page)),
                            Key::PageDown => Some((caret + columns * page).min(last)),
                            _ => None,
                        }
                    }
                }
                ListViewStyle::SmallIcon => {
                    let row = self.small_row_height(font);
                    let per_column = (area.height / row).max(1) as usize;
                    if no_caret
                        && !matches!(
                            event.key,
                            Key::Home | Key::End | Key::PageUp | Key::PageDown
                        )
                    {
                        Some(0)
                    } else {
                        match event.key {
                            Key::Up if !caret.is_multiple_of(per_column) => Some(caret - 1),
                            Key::Down if caret % per_column + 1 < per_column && caret < last => {
                                Some(caret + 1)
                            }
                            Key::Left => Some(caret.saturating_sub(per_column)),
                            Key::Right => Some((caret + per_column).min(last)),
                            Key::Home => Some(0),
                            Key::End => Some(last),
                            Key::PageUp => Some(caret.saturating_sub(per_column)),
                            Key::PageDown => Some((caret + per_column).min(last)),
                            _ => None,
                        }
                    }
                }
                _ => None,
            };
            let Some(target) = target else {
                return false;
            };
            let changed = self.core.go_to(
                target,
                event.modifiers.shift,
                event.modifiers.command(),
                false,
            );
            self.ensure_icon_visible(target, area, font);
            self.report(
                Changed {
                    selection: changed,
                    redraw: true,
                },
                cx,
            );
            self.notify_scroll(scroll_before, cx);
            return true;
        }
        match self.core.key(event) {
            Some(mut changed) => {
                let current = self.core.selection();
                if current.is_some_and(|row| self.item_of_display(row).is_none()) {
                    let up = matches!(event.key, Key::Up | Key::PageUp | Key::Home);
                    let target = current.and_then(|row| {
                        if up {
                            (0..row).rev().find_map(|r| self.item_of_display(r))
                        } else {
                            ((row + 1)..self.display_len()).find_map(|r| self.item_of_display(r))
                        }
                    });
                    self.core.select(target);
                    changed.selection = true;
                }
                self.report(changed, cx);
                self.notify_scroll(scroll_before, cx);
                true
            }
            None => false,
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        let metrics = cx.metrics;
        self.sync(cx.font(), &metrics);
        let items = &self.items;
        let display = &self.display;
        let grouped = !self.groups.is_empty();
        let changed = self.core.type_letter_with(text, |row| {
            let item = if grouped {
                match display.get(row) {
                    Some(DisplayRow::Item(item)) => Some(*item),
                    _ => None,
                }
            } else {
                Some(row)
            };
            item.map_or_else(String::new, |item| items.get(item).caption.clone())
        });
        self.report(changed, cx);
    }

    fn wheel(&mut self, event: crate::widget::WheelEvent, cx: &mut EventCx<'_, M>) -> bool {
        let scroll_before = self.top_row();
        let metrics = cx.metrics;
        self.sync(cx.font(), &metrics);
        let horizontal = event.horizontal || self.style == ListViewStyle::SmallIcon;
        let scrolled = if horizontal {
            let step = if event.horizontal {
                event.lines * self.hscroll.line
            } else {
                event.lines * self.small_cell_width(cx.font())
            };
            let pos = self.hscroll.pos();
            let scrolled = self.hscroll.set_pos(pos + step);
            self.header.offset = self.hscroll.pos();
            scrolled
        } else {
            let pos = self.core.scroll.pos();
            self.core.scroll.set_pos(pos - event.lines)
        };
        if scrolled {
            cx.request_redraw();
            self.notify_scroll(scroll_before, cx);
        }
        scrolled
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        cx.request_redraw();
    }

    fn tooltip_at(
        &self,
        point: Point,
        font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Tooltip> {
        if let Some(row) = self.hit_test(point, font, metrics) {
            if let Some(lookup) = &self.tooltip_for
                && let Some(tooltip) = lookup(row).filter(|tooltip| !tooltip.is_empty())
            {
                return Some(tooltip);
            }
            let item = self.items.get(row);
            if let Some(tooltip) = &item.tooltip
                && !tooltip.is_empty()
            {
                return Some(tooltip.clone());
            }
            if !item.hint.is_empty() {
                return Some(Tooltip::new(item.hint.clone()));
            }
        }
        if let Some(tooltip) = &self.base.tooltip
            && !tooltip.is_empty()
        {
            return Some(tooltip.clone());
        }
        (!self.base.hint.is_empty()).then(|| Tooltip::new(self.base.hint.clone()))
    }

    fn tooltip_part_at(
        &self,
        point: Point,
        font: Option<&Font>,
        _style: TextStyle,
        metrics: &ThemeMetrics,
        _command_bar: crate::command_bar::CommandBarStyle,
    ) -> Option<Rect> {
        let layout = self.layout(font, metrics);
        self.hit_test(point, font, metrics)?;
        match self.style {
            ListViewStyle::Report => {
                if !layout.rows.contains(point) {
                    return None;
                }
                let row = self.report_row_height(font);
                if row <= 0 {
                    return None;
                }
                let offset = ((point.y - layout.rows.y) / row).max(0);
                Some(Rect::new(
                    layout.rows.x,
                    layout.rows.y + offset * row,
                    layout.rows.width,
                    row,
                ))
            }
            ListViewStyle::List => {
                let row = self.small_row_height(font).max(1);
                let offset = ((point.y - layout.rows.y) / row).max(0);
                Some(Rect::new(
                    layout.rows.x,
                    layout.rows.y + offset * row,
                    layout.rows.width,
                    row,
                ))
            }
            ListViewStyle::LargeIcon => {
                let cell_w = self.large_cell_width().max(1);
                let cell_h = self.large_cell_height().max(1);
                let col = ((point.x - layout.rows.x) / cell_w).max(0);
                let row = ((point.y - layout.rows.y) / cell_h).max(0);
                Some(Rect::new(
                    layout.rows.x + col * cell_w,
                    layout.rows.y + row * cell_h,
                    cell_w,
                    cell_h,
                ))
            }
            ListViewStyle::SmallIcon => {
                let cell_w = self.small_cell_width(font).max(1);
                let row_h = self.small_row_height(font).max(1);
                let local_x = point.x - layout.rows.x + self.hscroll.pos();
                let col = (local_x / cell_w).max(0);
                let row = ((point.y - layout.rows.y) / row_h).max(0);
                Some(Rect::new(
                    layout.rows.x + col * cell_w - self.hscroll.pos(),
                    layout.rows.y + row * row_h,
                    cell_w,
                    row_h,
                ))
            }
        }
    }
}

impl<M: 'static> Widget<M> for ListView<M> {}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ListView<u8> {
        ListView::new()
            .column(Column::new("Name").with_width(150))
            .column(Column::new("Size").with_width(80))
            .items((0..20).map(|i| ListItem::new(format!("File {i}")).subitem("1 KB")))
            .bounds(0, 0, 250, 150)
    }

    #[test]
    fn bars_appear_as_needed() {
        let v = view();
        let layout = v.layout(None, &ThemeMetrics::default());
        assert_eq!(layout.header, Rect::new(2, 2, 230, 17));
        assert!(layout.vbar.is_some(), "20 rows of 14 px don't fit");
        assert!(layout.hbar.is_none(), "230 px of columns fit");
        let wide = view().column(Column::new("Type").with_width(100));
        let layout = wide.layout(None, &ThemeMetrics::default());
        assert!(layout.hbar.is_some() && layout.corner.is_some());
        assert_eq!(view().report_row_height(None), 14);
        assert_eq!(
            view()
                .with_images(ImageList::new(16, 16))
                .report_row_height(None),
            17
        );
    }

    #[test]
    fn report_header_height_follows_the_font() {
        let font = crate::text::test_font_with_height(24);
        let layout = view().layout(Some(&font), &ThemeMetrics::default());
        assert_eq!(
            layout.header.height, 28,
            "24 px text plus 2 px above and below"
        );
        assert!(
            layout.header.height > 17,
            "a larger font grows the report header"
        );
        assert_eq!(
            view().layout(None, &ThemeMetrics::default()).header.height,
            17,
            "the default 13 px font keeps the classic 17 px header"
        );
    }

    #[test]
    fn fixed_row_height_drives_layout_hit_testing_and_scrolling() {
        let metrics = ThemeMetrics::default();
        let mut v = ListView::<u8>::new()
            .column(Column::new("Name").with_width(150))
            .column(Column::new("Size").with_width(80))
            .items((0..20).map(|i| ListItem::new(format!("File {i}")).subitem("1 KB")))
            .row_height(18)
            .bounds(0, 0, 250, 150);
        assert_eq!(v.fixed_row_height(), Some(18));
        assert_eq!(v.report_row_height(None), 18);
        let layout = v.layout(None, &metrics);
        // 20 rows of 18 px overflow the 131 px rows area, so the bar fits below the header.
        let vbar = layout
            .vbar
            .expect("the fixed row height overflows the view");
        assert_eq!(vbar.y, layout.header.bottom());
        assert_eq!(vbar.height, layout.rows.height);
        assert_eq!(
            v.hit_test(Point::new(10, layout.rows.y + 17), None, &metrics),
            Some(0)
        );
        assert_eq!(
            v.hit_test(Point::new(10, layout.rows.y + 18), None, &metrics),
            Some(1)
        );
        assert_eq!(
            v.hit_test(Point::new(vbar.x + 2, layout.header.y + 5), None, &metrics),
            None,
            "the header fills the corner above the scrollbar"
        );
        // The scroll page and keyboard navigation use the fixed height too: 131 / 18 = 7.
        v.set_selected(Some(19));
        assert_eq!(v.top_row(), 13);
        v.set_row_height(30);
        assert_eq!(v.fixed_row_height(), Some(30));
        let layout = v.layout(None, &metrics);
        assert_eq!(
            v.hit_test(Point::new(10, layout.rows.y + 29), None, &metrics),
            Some(v.top_row())
        );
        assert_eq!(
            v.hit_test(Point::new(10, layout.rows.y + 30), None, &metrics),
            Some(v.top_row() + 1)
        );
    }

    #[test]
    fn items_read_their_columns() {
        let item = ListItem::new("a").subitem("b");
        assert_eq!((item.text(0), item.text(1), item.text(5)), ("a", "b", ""));
    }

    #[test]
    fn groups_keep_item_indexes_at_the_api() {
        let mut v = ListView::<u8>::new()
            .column(Column::new("Name").with_width(150))
            .items((0..6).map(|i| ListItem::new(format!("Item {i}"))))
            .groups([
                ListGroup::new("First").items(3),
                ListGroup::new("Second").items(3),
            ]);
        assert_eq!(v.len(), 6);
        v.set_selected(Some(4));
        assert_eq!(v.selected(), Some(4));
        assert_eq!(v.selected_rows(), vec![4]);
        v.set_selected_row(1, true);
        assert_eq!(
            v.selected_rows(),
            vec![1],
            "single-select replaces the selection"
        );
        let mut v = v.multi_select(true);
        v.set_selected_row(4, true);
        assert_eq!(v.selected_rows(), vec![1, 4]);
        assert_eq!(v.top_row(), 0);
    }

    #[test]
    fn groups_beyond_the_rows_are_clamped() {
        let mut v = ListView::<u8>::new()
            .column(Column::new("Name").with_width(150))
            .items((0..2).map(|i| ListItem::new(format!("Item {i}"))))
            .groups([ListGroup::new("Many").items(9)]);
        v.set_selected(Some(1));
        assert_eq!(v.selected(), Some(1));
        assert_eq!(v.group_list().len(), 1);
    }

    #[test]
    fn check_boxes_are_per_item_and_settable() {
        let mut view = ListView::<u8>::new()
            .column(Column::new("Name").with_width(120))
            .items([
                ListItem::new("a").checked(true),
                ListItem::new("b").checked(false),
                ListItem::new("c"),
            ]);
        assert_eq!(view.row_checked(0), Some(true));
        assert_eq!(view.row_checked(1), Some(false));
        assert_eq!(view.row_checked(2), None);
        assert!(view.set_row_checked(1, true));
        assert_eq!(view.row_checked(1), Some(true));
        assert!(!view.set_row_checked(2, true));
    }

    #[test]
    fn set_image_replaces_one_list_image_in_place() {
        let mut list = ListView::<u8>::new()
            .with_style(ListViewStyle::LargeIcon)
            .with_images(ImageList::new(2, 2))
            .items([ListItem::new("a").image(0), ListItem::new("b").image(0)]);
        let red = Image::from_rgba(2, 2, [255, 0, 0, 255].repeat(4)).expect("red");
        let blue = Image::from_rgba(2, 2, [0, 0, 255, 255].repeat(4)).expect("blue");
        let slot = list.images().map(|list| list.len()).unwrap_or(0);
        assert_eq!(slot, 0);
        assert!(!list.set_image(0, red.clone()), "no image list entries yet");
        let mut images = ImageList::new(2, 2);
        let index = images.push(red);
        list.set_images(images);
        assert!(list.set_image(index, blue.clone()));
        assert_eq!(
            list.images().and_then(|images| images.get(index)),
            Some(&blue)
        );
        assert_eq!(list.selected(), None, "in-place update keeps selection");
    }

    #[test]
    fn icon_view_hit_tests_follow_the_grid() {
        let mut v = ListView::<u8>::new()
            .with_style(ListViewStyle::LargeIcon)
            .items((0..7).map(|i| ListItem::new(format!("Item {i}"))));
        // The default 250 px width fits three 75 px cells.
        assert_eq!(v.icon_columns(250), 3);
        let area = Rect::new(0, 0, 250, 150);
        assert_eq!(v.item_at(area, Point::new(10, 10), None), Some(0));
        assert_eq!(v.item_at(area, Point::new(80, 10), None), Some(1));
        assert_eq!(v.item_at(area, Point::new(160, 10), None), Some(2));
        assert_eq!(v.item_at(area, Point::new(230, 10), None), None);
        assert_eq!(v.item_at(area, Point::new(10, 80), None), Some(3));
        assert_eq!(v.item_at(area, Point::new(10, 160), None), None);
        v.core.scroll.set_range(3, 2);
        v.core.scroll.set_pos(1);
        assert_eq!(v.item_at(area, Point::new(10, 10), None), Some(3));

        v.set_style(ListViewStyle::SmallIcon);
        assert_eq!(v.style(), ListViewStyle::SmallIcon);
        assert_eq!(v.item_at(area, Point::new(10, 10), None), Some(0));
        assert_eq!(v.item_at(area, Point::new(10, 140), None), None);
        v.set_style(ListViewStyle::List);
        assert_eq!(v.item_at(area, Point::new(10, 40), None), Some(2));
    }
}
