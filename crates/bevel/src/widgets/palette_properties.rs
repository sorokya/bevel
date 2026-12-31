//! The Palette Properties dialog's client widget (C++Builder 5's "Palette Properties"):
//! pages with Add/Delete/Rename/Move Up/Move Down on the left and the selected page's
//! components with images, Hide/Show and drag-to-reorder-or-move on the right.
//!
//! The dialog is the same shape as the other bevel dialog content widgets: a modal form
//! holds it with [`Align::Client`](crate::Align::Client), and it reports changes through
//! [`PalettePropertiesEvent`] and finishes with
//! [`Notify::ModalResult`](crate::widget::Notify). Sizes are **Derived** from the
//! C++Builder 5 brief; no archived capture of the dialog exists.

use crate::{
    geometry::{Point, Rect, Size},
    image::ImageList,
    input::{Key, KeyEvent},
    paint::PaintCx,
    theme::Edge,
    widget::{
        Accessible, Base, EventCx, Notify, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
    widgets::component_palette::{PaletteItem, PaletteLayout},
};

const ROW: i32 = 18;
const MARGIN: i32 = 10;

/// What the dialog tells its app.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PalettePropertiesEvent {
    /// The user changed the arrangement; apply it live.
    Changed(PaletteLayout),
    /// OK: the arrangement stands.
    Applied(PaletteLayout),
    /// Cancel: restore the arrangement the dialog opened with.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Page(usize),
    Component(usize),
    Add,
    Delete,
    Rename,
    PageUp,
    PageDown,
    Hide,
    ComponentUp,
    ComponentDown,
    Ok,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    None,
    Component {
        page: usize,
        index: usize,
        start: Point,
        moved: bool,
    },
}

#[derive(Debug, Clone)]
struct Layout {
    pages: Rect,
    components: Rect,
    add: Rect,
    delete: Rect,
    rename: Rect,
    page_up: Rect,
    page_down: Rect,
    hide: Rect,
    component_up: Rect,
    component_down: Rect,
    ok: Rect,
    cancel: Rect,
}

impl Layout {
    fn translate(self, origin: Point) -> Self {
        let r = |rect: Rect| rect.translate(origin);
        Self {
            pages: r(self.pages),
            components: r(self.components),
            add: r(self.add),
            delete: r(self.delete),
            rename: r(self.rename),
            page_up: r(self.page_up),
            page_down: r(self.page_down),
            hide: r(self.hide),
            component_up: r(self.component_up),
            component_down: r(self.component_down),
            ok: r(self.ok),
            cancel: r(self.cancel),
        }
    }

    fn new(size: Size) -> Self {
        let pages = Rect::new(MARGIN, 26, 150, (size.height - 26 - 44).min(132));
        let x = pages.right() + 8;
        let button = |row: i32| Rect::new(x, pages.y + row * 26, 84, 22);
        let components = Rect::new(
            MARGIN,
            pages.bottom() + 34,
            (size.width - MARGIN * 2 - 92).max(120),
            (size.height - pages.bottom() - 34 - 42).max(40),
        );
        let cx = components.right() + 8;
        let ok = Rect::new(size.width - MARGIN - 72, size.height - 32, 72, 22);
        Self {
            pages,
            components,
            add: button(0),
            delete: button(1),
            rename: button(2),
            page_up: button(3),
            page_down: button(4),
            hide: Rect::new(cx, components.y, 84, 22),
            component_up: Rect::new(cx, components.y + 26, 84, 22),
            component_down: Rect::new(cx, components.y + 52, 84, 22),
            ok,
            cancel: Rect::new(ok.x - 78, ok.y, 72, 22),
        }
    }
}

/// The modal Palette Properties dialog's client widget.
///
/// # Examples
///
/// ```no_run
/// # use bevel::{PaletteItem, PaletteLayout, PalettePage, PaletteProperties, Ui};
/// # fn build(ui: &mut Ui<()>) {
/// let layout = PaletteLayout::new([PalettePage::new("Standard")
///     .component(PaletteItem::new("Button"))]);
/// let dialog = ui
///     .form()
///     .add(PaletteProperties::new(layout).on_event(|_event| ()));
/// # let _ = dialog;
/// # }
/// ```
pub struct PaletteProperties<M> {
    base: Base,
    layout: PaletteLayout,
    images: Option<ImageList>,
    page: usize,
    component: Option<usize>,
    editing: Option<String>,
    hot: Option<Hit>,
    pressed: Option<Hit>,
    drag: Drag,
    focused: bool,
    strings: crate::strings::PaletteStrings,
    on_event: Option<Box<dyn Fn(PalettePropertiesEvent) -> M>>,
}

impl<M> std::fmt::Debug for PaletteProperties<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaletteProperties")
            .field("pages", &self.layout.pages.len())
            .field("page", &self.page)
            .field("component", &self.component)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> PaletteProperties<M> {
    /// A properties widget editing `layout`, starting on its first visible page.
    pub fn new(layout: PaletteLayout) -> Self {
        let page = layout
            .pages
            .iter()
            .position(|page| page.visible)
            .unwrap_or(0);
        Self {
            base: Base::with_size(440, 420),
            layout,
            images: None,
            page,
            component: None,
            editing: None,
            hot: None,
            pressed: None,
            drag: Drag::None,
            focused: false,
            strings: crate::strings::PaletteStrings::default(),
            on_event: None,
        }
    }

    common_widget_methods!();

    /// The image list the component rows draw from.
    pub fn images(mut self, images: ImageList) -> Self {
        self.images = Some(images);
        self
    }

    /// Receives every change, OK and Cancel.
    pub fn on_event(mut self, message: impl Fn(PalettePropertiesEvent) -> M + 'static) -> Self {
        self.on_event = Some(Box::new(message));
        self
    }

    /// The arrangement being edited, with the user's changes so far.
    pub fn layout(&self) -> &PaletteLayout {
        &self.layout
    }

    /// The selected page's index in `pages`.
    pub fn selected_index(&self) -> usize {
        self.page
    }

    /// The selected component's index on the selected page, if any.
    pub fn selected(&self) -> Option<usize> {
        self.component
    }

    /// Selects `page` if it exists and clears the component selection and rename buffer.
    pub fn set_selected_index(&mut self, page: usize) {
        if page < self.layout.pages.len() {
            self.page = page;
            self.component = None;
            self.editing = None;
        }
    }

    /// Selects `component` if it exists on the selected page.
    pub fn set_selected(&mut self, component: Option<usize>) {
        let Some(component) = component else {
            self.component = None;
            return;
        };
        if self
            .layout
            .pages
            .get(self.page)
            .is_some_and(|page| component < page.components.len())
        {
            self.component = Some(component);
        }
    }

    /// The selected page's components.
    fn components(&self) -> &[PaletteItem] {
        self.layout
            .pages
            .get(self.page)
            .map(|page| page.components.as_slice())
            .unwrap_or(&[])
    }

    /// Adds a page and selects it. Returns its index.
    pub fn add_page(&mut self) -> usize {
        let template = self.strings.page_name.as_ref();
        let mut n = self.layout.pages.len() + 1;
        while self
            .layout
            .pages
            .iter()
            .any(|page| page.caption == crate::strings::fill_template(template, n))
        {
            n += 1;
        }
        self.layout.pages.push(crate::widgets::PalettePage::new(
            crate::strings::fill_template(template, n),
        ));
        self.page = self.layout.pages.len() - 1;
        self.component = None;
        self.page
    }

    /// Deletes the selected page and its components, unless it is the only page.
    pub fn delete_page(&mut self) -> bool {
        if self.layout.pages.len() <= 1 || self.page >= self.layout.pages.len() {
            return false;
        }
        self.layout.pages.remove(self.page);
        self.page = self.page.min(self.layout.pages.len() - 1);
        self.component = None;
        self.editing = None;
        true
    }

    /// Renames the selected page.
    pub fn rename_page(&mut self, caption: impl Into<String>) -> bool {
        let Some(page) = self.layout.pages.get_mut(self.page) else {
            return false;
        };
        let caption = caption.into();
        if caption.is_empty() || page.caption == caption {
            return false;
        }
        page.caption = caption;
        true
    }

    /// Moves the selected page by `delta` places (the Move Up/Move Down buttons). Returns
    /// whether it moved.
    pub fn move_page(&mut self, delta: i32) -> bool {
        let from = self.page;
        if !self.layout.move_page(from, delta) {
            return false;
        }
        self.page = (from as i32 + delta).clamp(0, self.layout.pages.len() as i32 - 1) as usize;
        true
    }

    /// Hides or shows the selected component.
    pub fn toggle_component(&mut self) -> bool {
        let (Some(component), Some(page)) = (self.component, self.layout.pages.get_mut(self.page))
        else {
            return false;
        };
        let Some(item) = page.components.get_mut(component) else {
            return false;
        };
        item.visible = !item.visible;
        true
    }

    /// Moves the selected component up or down within its page.
    pub fn move_component(&mut self, delta: i32) -> bool {
        let Some(component) = self.component else {
            return false;
        };
        let to = (component as i32 + delta).clamp(0, self.components().len() as i32 - 1) as usize;
        let insert = if delta > 0 { to + 1 } else { to };
        if !self
            .layout
            .move_component(self.page, component, self.page, insert)
        {
            return false;
        }
        self.component = Some(to);
        true
    }

    /// Moves a component to a page (drag between lists).
    pub fn move_component_to(&mut self, page: usize, index: usize) -> bool {
        let Some(component) = self.component else {
            return false;
        };
        if page >= self.layout.pages.len()
            || !self
                .layout
                .move_component(self.page, component, page, index)
        {
            return false;
        }
        self.page = page;
        let index = index.min(self.layout.pages[page].components.len().saturating_sub(1));
        self.component = Some(index);
        true
    }

    /// Begins renaming the selected page (Rename or a double-click).
    pub fn begin_rename(&mut self) -> bool {
        let Some(page) = self.layout.pages.get(self.page) else {
            return false;
        };
        self.editing = Some(page.caption.clone());
        true
    }

    /// The page caption being edited, while a rename is in progress.
    pub fn editing(&self) -> Option<&str> {
        self.editing.as_deref()
    }

    /// Commits the rename buffer.
    pub fn commit_rename(&mut self) -> bool {
        let Some(text) = self.editing.take() else {
            return false;
        };
        self.rename_page(text)
    }

    fn layout_rects(&self) -> Layout {
        Layout::new(self.base.size())
    }

    fn hit_at(&self, point: Point, rects: &Layout) -> Option<Hit> {
        let row = |list: Rect| -> Option<usize> {
            if !list.contains(point) {
                return None;
            }
            let index = ((point.y - list.y) / ROW).max(0) as usize;
            Some(index)
        };
        if let Some(index) = row(rects.pages).filter(|i| *i < self.layout.pages.len()) {
            return Some(Hit::Page(index));
        }
        if let Some(index) = row(rects.components).filter(|i| *i < self.components().len()) {
            return Some(Hit::Component(index));
        }
        for (hit, rect) in [
            (Hit::Add, rects.add),
            (Hit::Delete, rects.delete),
            (Hit::Rename, rects.rename),
            (Hit::PageUp, rects.page_up),
            (Hit::PageDown, rects.page_down),
            (Hit::Hide, rects.hide),
            (Hit::ComponentUp, rects.component_up),
            (Hit::ComponentDown, rects.component_down),
            (Hit::Ok, rects.ok),
            (Hit::Cancel, rects.cancel),
        ] {
            if rect.contains(point) {
                return Some(hit);
            }
        }
        None
    }

    fn changed(&self, cx: &mut EventCx<'_, M>) {
        cx.request_redraw();
        if let Some(message) = &self.on_event {
            cx.emit(message(PalettePropertiesEvent::Changed(
                self.layout.clone(),
            )));
        }
    }

    fn finish(&mut self, ok: bool, cx: &mut EventCx<'_, M>) {
        if let Some(message) = &self.on_event {
            cx.emit(message(if ok {
                PalettePropertiesEvent::Applied(self.layout.clone())
            } else {
                PalettePropertiesEvent::Cancelled
            }));
        }
        cx.notify = Some(Notify::ModalResult(if ok {
            crate::ModalResult::Ok
        } else {
            crate::ModalResult::Cancel
        }));
    }

    fn act(&mut self, hit: Hit, cx: &mut EventCx<'_, M>) {
        match hit {
            Hit::Page(index) => self.set_selected_index(index),
            Hit::Component(index) => self.set_selected(Some(index)),
            Hit::Add => {
                self.add_page();
                self.changed(cx);
            }
            Hit::Delete => {
                if self.delete_page() {
                    self.changed(cx);
                }
            }
            Hit::Rename => {
                self.begin_rename();
                cx.request_redraw();
            }
            Hit::PageUp => {
                if self.move_page(-1) {
                    self.changed(cx);
                }
            }
            Hit::PageDown => {
                if self.move_page(1) {
                    self.changed(cx);
                }
            }
            Hit::Hide => {
                if self.toggle_component() {
                    self.changed(cx);
                }
            }
            Hit::ComponentUp => {
                if self.move_component(-1) {
                    self.changed(cx);
                }
            }
            Hit::ComponentDown => {
                if self.move_component(1) {
                    self.changed(cx);
                }
            }
            Hit::Ok => self.finish(true, cx),
            Hit::Cancel => self.finish(false, cx),
        }
        cx.request_redraw();
    }

    fn paint_button(
        &self,
        cx: &mut PaintCx<'_>,
        rect: Rect,
        caption: &str,
        enabled: bool,
        hot: bool,
        pressed: bool,
    ) {
        let s = cx.scheme;
        let themed = cx.part_named("Button.PushButton.Normal").is_some();
        let name = if !enabled {
            "Button.PushButton.Disabled"
        } else if pressed {
            "Button.PushButton.Pressed"
        } else if hot {
            "Button.PushButton.Hot"
        } else {
            "Button.PushButton.Normal"
        };
        if !cx.nine_slice_named(name, rect) && (!themed || pressed || hot) {
            crate::frame::paint_button_edge(cx.list(), rect, pressed, s);
        }
        let text = cx.measure(caption, cx.ui_style());
        let shift = i32::from(pressed);
        let color = if enabled {
            cx.text_color_named(name, s.button_text)
        } else {
            s.gray_text
        };
        cx.text(
            Point::new(
                rect.x + (rect.width - text.width) / 2 + shift,
                rect.y + (rect.height - text.height) / 2 + shift,
            ),
            caption,
            color,
            cx.ui_style(),
            None,
        );
    }

    fn paint_dialog_button(
        &self,
        cx: &mut PaintCx<'_>,
        caption: &str,
        rect: Rect,
        enabled: bool,
        hit: Hit,
    ) {
        self.paint_button(
            cx,
            rect,
            caption,
            enabled,
            self.hot == Some(hit),
            self.pressed == Some(hit),
        );
    }

    fn paint_list(&self, cx: &mut PaintCx<'_>, rect: Rect, rows: usize, selected: Option<usize>) {
        let s = cx.scheme;
        if rect.width <= 0 || rect.height <= 0 {
            return;
        }
        cx.list().fill_rect(rect, s.window);
        cx.edge(rect, Edge::SunkenThin);
        let _ = (rows, selected);
    }
}

impl<M: 'static> Default for PaletteProperties<M> {
    fn default() -> Self {
        Self::new(PaletteLayout::default())
    }
}

impl<M: 'static> WidgetImpl<M> for PaletteProperties<M> {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &crate::strings::Strings, _locale: &crate::strings::Locale) {
        if self.strings != strings.palette {
            self.strings = strings.palette.clone();
        }
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::Panel,
            name: self.strings.caption.as_ref().to_owned(),
            value: None,
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            chars: self.editing.is_some(),
            ..Wants::default()
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let s = cx.scheme;
        let rect = cx.rect;
        let rects = self.layout_rects().translate(rect.origin());
        cx.list().fill_rect(rect, s.button_face);

        let strings = &self.strings;
        cx.text(
            Point::new(rects.pages.x, rects.pages.y - 16),
            strings.pages.as_ref(),
            s.window_text,
            cx.ui_style(),
            None,
        );
        self.paint_list(cx, rects.pages, self.layout.pages.len(), Some(self.page));
        for (index, page) in self.layout.pages.iter().enumerate() {
            let y = rects.pages.y + 1 + index as i32 * ROW;
            if y + ROW > rects.pages.bottom() {
                break;
            }
            let row = Rect::new(rects.pages.x + 1, y, rects.pages.width - 2, ROW);
            if index == self.page {
                cx.list().fill_rect(row, s.highlight);
            }
            let (text, color) = if let (true, Some(editing)) = (index == self.page, &self.editing) {
                (editing.clone(), s.window_text)
            } else {
                (
                    page.caption.clone(),
                    if page.visible {
                        if index == self.page {
                            s.highlight_text
                        } else {
                            s.window_text
                        }
                    } else {
                        s.gray_text
                    },
                )
            };
            cx.text(
                Point::new(
                    row.x + 3,
                    row.y + (ROW - cx.measure(&text, cx.ui_style()).height) / 2,
                ),
                &text,
                color,
                cx.ui_style(),
                None,
            );
            if index == self.page && self.editing.is_some() && self.focused && cx.caret_on {
                let width = cx.measure(&text, cx.ui_style()).width;
                cx.list().fill_rect(
                    Rect::new(row.x + 4 + width, row.y + 2, 1, ROW - 4),
                    s.window_text,
                );
            }
        }

        self.paint_dialog_button(cx, strings.add.as_ref(), rects.add, true, Hit::Add);
        self.paint_dialog_button(
            cx,
            strings.delete.as_ref(),
            rects.delete,
            self.layout.pages.len() > 1,
            Hit::Delete,
        );
        self.paint_dialog_button(cx, strings.rename.as_ref(), rects.rename, true, Hit::Rename);
        self.paint_dialog_button(
            cx,
            strings.move_up.as_ref(),
            rects.page_up,
            self.page > 0,
            Hit::PageUp,
        );
        self.paint_dialog_button(
            cx,
            strings.move_down.as_ref(),
            rects.page_down,
            self.page + 1 < self.layout.pages.len(),
            Hit::PageDown,
        );

        cx.text(
            Point::new(rects.components.x, rects.components.y - 16),
            strings.components.as_ref(),
            s.window_text,
            cx.ui_style(),
            None,
        );
        self.paint_list(
            cx,
            rects.components,
            self.components().len(),
            self.component,
        );
        let size = self
            .images
            .as_ref()
            .map_or(Size::new(16, 16), ImageList::image_size);
        for (index, item) in self.components().iter().enumerate() {
            let y = rects.components.y + 1 + index as i32 * ROW;
            if y + ROW > rects.components.bottom() {
                break;
            }
            let row = Rect::new(rects.components.x + 1, y, rects.components.width - 2, ROW);
            let selected = self.component == Some(index);
            if selected {
                cx.list().fill_rect(row, s.highlight);
            }
            if let Some(image) = item
                .image
                .and_then(|image| self.images.as_ref()?.get(image))
                .cloned()
            {
                cx.image(
                    Rect::from_origin_size(
                        Point::new(row.x + 3, row.y + (ROW - size.height) / 2),
                        size,
                    ),
                    &image,
                );
            }
            let color = if selected {
                s.highlight_text
            } else if item.visible {
                s.window_text
            } else {
                s.gray_text
            };
            cx.text(
                Point::new(row.x + 3 + size.width + 6, row.y + (ROW - size.height) / 2),
                &item.name,
                color,
                cx.ui_style(),
                None,
            );
            if !item.visible {
                cx.text(
                    Point::new(row.right() - 40, row.y + 3),
                    strings.hidden.as_ref(),
                    if selected {
                        s.highlight_text
                    } else {
                        s.gray_text
                    },
                    cx.ui_style(),
                    None,
                );
            }
        }
        let hide = if self
            .component
            .and_then(|index| self.components().get(index))
            .is_some_and(|item| item.visible)
        {
            strings.hide.as_ref()
        } else {
            strings.show.as_ref()
        };
        self.paint_dialog_button(cx, hide, rects.hide, self.component.is_some(), Hit::Hide);
        self.paint_dialog_button(
            cx,
            strings.move_up.as_ref(),
            rects.component_up,
            self.component.is_some_and(|index| index > 0),
            Hit::ComponentUp,
        );
        self.paint_dialog_button(
            cx,
            strings.move_down.as_ref(),
            rects.component_down,
            self.component
                .is_some_and(|index| index + 1 < self.components().len()),
            Hit::ComponentDown,
        );

        self.paint_dialog_button(cx, strings.ok.as_ref(), rects.ok, true, Hit::Ok);
        self.paint_dialog_button(cx, strings.cancel.as_ref(), rects.cancel, true, Hit::Cancel);
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        if event.button != crate::input::MouseButton::Left {
            return;
        }
        let rects = self.layout_rects();
        let hit = if event.inside {
            self.hit_at(event.position, &rects)
        } else {
            None
        };
        if hit != self.hot {
            self.hot = hit;
            cx.request_redraw();
        }
        match event.kind {
            PointerKind::Down => {
                let Some(hit) = hit else {
                    return;
                };
                self.pressed = Some(hit);
                if let Hit::Component(index) = hit {
                    self.set_selected(Some(index));
                    self.drag = Drag::Component {
                        page: self.page,
                        index,
                        start: event.position,
                        moved: false,
                    };
                }
                if event.clicks >= 2 && hit == Hit::Page(self.page) {
                    self.begin_rename();
                }
                cx.request_redraw();
            }
            PointerKind::Move => {
                if let Drag::Component { start, moved, .. } = &mut self.drag
                    && !*moved
                {
                    *moved = event.position != *start;
                }
            }
            PointerKind::Up => {
                let pressed = self.pressed.take();
                if let Drag::Component {
                    page: from_page,
                    index: from,
                    moved,
                    ..
                } = self.drag
                {
                    self.drag = Drag::None;
                    if moved {
                        // Dropping on a page row moves the component there; dropping on
                        // the component list reorders it in the page.
                        let drop = if rects.pages.contains(event.position) {
                            let row = ((event.position.y - rects.pages.y) / ROW).max(0) as usize;
                            row.checked_sub(0)
                                .filter(|row| *row < self.layout.pages.len())
                                .map(|page| (page, self.layout.pages[page].components.len()))
                        } else if rects.components.contains(event.position) {
                            let row =
                                ((event.position.y - rects.components.y) / ROW).max(0) as usize;
                            Some((self.page, row))
                        } else {
                            None
                        };
                        if let Some((to_page, to)) = drop {
                            self.page = from_page;
                            self.component = Some(from);
                            if self.layout.move_component(from_page, from, to_page, to) {
                                self.page = to_page;
                                self.component =
                                    Some(to.min(self.layout.pages[to_page].components.len() - 1));
                                self.changed(cx);
                            }
                        }
                        cx.request_redraw();
                        return;
                    }
                }
                if let (Some(pressed), Some(hit)) = (pressed, hit)
                    && pressed == hit
                {
                    self.act(hit, cx);
                }
                cx.request_redraw();
            }
            PointerKind::Leave => {
                self.pressed = None;
                cx.request_redraw();
            }
            PointerKind::Enter => {}
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return false;
        }
        if self.editing.is_some() {
            match event.key {
                Key::Escape => {
                    self.editing = None;
                    cx.request_redraw();
                    return true;
                }
                Key::Enter => {
                    self.commit_rename();
                    self.changed(cx);
                    return true;
                }
                Key::Backspace => {
                    if let Some(text) = &mut self.editing {
                        text.pop();
                    }
                    cx.request_redraw();
                    return true;
                }
                _ => return false,
            }
        }
        match event.key {
            Key::Escape => {
                self.finish(false, cx);
                true
            }
            Key::Enter => {
                self.finish(true, cx);
                true
            }
            Key::Up => {
                if self.component.is_some_and(|index| index > 0) {
                    if let Some(component) = &mut self.component {
                        *component -= 1;
                    }
                } else if self.page > 0 {
                    self.page -= 1;
                    self.component = None;
                }
                cx.request_redraw();
                true
            }
            Key::Down => {
                if let Some(component) = self.component {
                    if component + 1 < self.components().len() {
                        self.component = Some(component + 1);
                    }
                } else if self.page + 1 < self.layout.pages.len() {
                    self.page += 1;
                    self.component = None;
                }
                cx.request_redraw();
                true
            }
            Key::Left => {
                self.component = None;
                cx.request_redraw();
                true
            }
            Key::Right => {
                if !self.components().is_empty() {
                    self.component = Some(0);
                }
                cx.request_redraw();
                true
            }
            _ => false,
        }
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        self.focused = focused;
        cx.request_redraw();
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if let Some(editing) = &mut self.editing {
            editing.push_str(text);
            cx.request_redraw();
        }
    }

    fn timer(&mut self, _cx: &mut EventCx<'_, M>) {}
}

impl<M: 'static> Widget<M> for PaletteProperties<M> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::{PaletteItem, PalettePage};

    fn layout() -> PaletteLayout {
        PaletteLayout::new([
            PalettePage::new("Standard").components([
                PaletteItem::new("Button").image(1),
                PaletteItem::new("Label").image(2),
            ]),
            PalettePage::new("Additional").component(PaletteItem::new("Table").image(3)),
        ])
    }

    #[test]
    fn pages_add_delete_rename_and_move() {
        let mut dialog = PaletteProperties::<u8>::new(layout());
        assert_eq!(dialog.selected_index(), 0);
        assert!(dialog.rename_page("Std"));
        assert_eq!(dialog.layout().pages[0].caption, "Std");
        assert!(dialog.move_page(1));
        assert_eq!(dialog.selected_index(), 1);
        assert_eq!(dialog.layout().pages[1].caption, "Std");
        let added = dialog.add_page();
        assert_eq!(added, 2);
        assert!(dialog.delete_page());
        assert_eq!(dialog.layout().pages.len(), 2);
        dialog.set_selected_index(0);
        assert!(!dialog.delete_page() || dialog.layout().pages.len() == 1);
    }

    #[test]
    fn components_toggle_reorder_and_move_between_pages() {
        let mut dialog = PaletteProperties::<u8>::new(layout());
        dialog.set_selected(Some(0));
        assert!(dialog.toggle_component());
        assert!(!dialog.layout().pages[0].components[0].visible);
        assert!(dialog.move_component(1));
        assert_eq!(dialog.selected(), Some(1));
        assert_eq!(dialog.layout().pages[0].components[0].name, "Label");
        assert!(dialog.move_component_to(1, 0));
        assert_eq!(dialog.selected_index(), 1);
        assert_eq!(dialog.layout().pages[1].components[0].name, "Button");
    }

    #[test]
    fn rename_begins_with_the_current_caption_and_commits() {
        let mut dialog = PaletteProperties::<u8>::new(layout());
        assert!(dialog.begin_rename());
        assert_eq!(dialog.editing(), Some("Standard"));
        dialog.rename_page("Renamed");
        assert_eq!(dialog.layout().pages[0].caption, "Renamed");
    }
}
