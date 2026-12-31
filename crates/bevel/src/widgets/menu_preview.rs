//! A static menu bar with one or more open drop panels, painted with the runtime menu code.
//!
//! Two 2002 IDEs edit a menu in place: VS.NET 2002 shows a "Type Here" slot on the designed
//! form, and C++Builder 5 opens a Menu Designer window with dotted empty slots. Both paint
//! the same bar, items, separators and popups the running program would show. This widget is
//! that shared painter: it holds a [`Menu`], the open path and the selected item, paints with
//! [`menu::paint_bar_state`](crate::menu) and
//! [`menu::paint_popup_state`](crate::menu), and sends the user's edits as
//! [`MenuPreviewEvent`]s. The app keeps the model; the widget keeps only the transient open
//! path and in-place edit.

use std::any::Any;

use crate::{
    command_bar,
    geometry::{Point, Rect, Size},
    input::{Key, KeyEvent},
    menu::{self, Action, BarLayout, Menu, MenuItem, PopupState},
    paint::PaintCx,
    text::{Font, TextStyle, measure, parse_mnemonic},
    theme::ThemeMetrics,
    widget::{
        Accessible, Base, EventCx, PointerEvent, PointerKind, Role, Wants, Widget,
        common_widget_methods, sealed::WidgetImpl,
    },
};

/// How the designer draws its empty slots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MenuPreviewStyle {
    /// VS.NET 2002: a gray-bordered "Type Here" box after the last item and beside each item.
    #[default]
    Windows,
    /// C++Builder 5: a dotted empty slot at the end of each list.
    Vcl,
}

/// A user edit in a [`MenuBarPreview`]. The app changes its own model and calls
/// [`MenuBarPreview::set_menu`] and [`MenuBarPreview::set_state`] with the result.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MenuPreviewEvent {
    /// The selected item changed. A path is a list of item indices from the root menu.
    Select(Option<Vec<usize>>),
    /// A new item should be inserted at `index` in `parent` with `text` (empty when the app
    /// should insert a blank placeholder, as C++Builder's Menu Designer does).
    Create {
        /// The path of the menu that should get the item.
        parent: Vec<usize>,
        /// Where in that menu the item goes.
        index: usize,
        /// The typed text (empty for a blank placeholder).
        text: String,
    },
    /// An item's caption changed.
    Rename {
        /// The path of the renamed item.
        path: Vec<usize>,
        /// Its new caption.
        text: String,
    },
    /// A blank item should be inserted before `path`.
    Insert(Vec<usize>),
    /// `path` and its children should be removed.
    Delete(Vec<usize>),
    /// The user selected an empty slot: the app should create a blank placeholder and let its
    /// Object Inspector/Properties window edit the caption, as C++Builder 5 does.
    SelectEmpty {
        /// The path of the menu whose slot was clicked.
        parent: Vec<usize>,
        /// The slot's index.
        index: usize,
    },
    /// The user activated an item with the pointer or Enter (double click).
    Activate(Vec<usize>),
}

#[derive(Debug, Clone)]
enum EditKind {
    New { parent: Vec<usize>, index: usize },
    Rename { path: Vec<usize> },
}

#[derive(Debug, Clone)]
struct Edit {
    kind: EditKind,
    text: String,
    /// The first typed character replaces the old caption (F2/typing on an item).
    select_all: bool,
}

/// One clickable part of the preview.
#[derive(Debug, Clone)]
enum Hit {
    Select(Vec<usize>),
    New {
        parent: Vec<usize>,
        index: usize,
        inline: bool,
    },
    Submenu(Vec<usize>),
}

#[derive(Debug, Clone)]
struct Slot {
    rect: Rect,
    hit: Hit,
}

#[derive(Debug, Clone, Default)]
struct Panel {
    parent: Vec<usize>,
    /// The whole popup frame, including the extra "Type Here" columns.
    rect: Rect,
    item_rects: Vec<Rect>,
    slots: Vec<Slot>,
}

#[derive(Debug, Clone, Default)]
struct Layout {
    bar: Rect,
    bar_items: Vec<Rect>,
    slots: Vec<Slot>,
    panels: Vec<Panel>,
}

/// A static 2002 menu designer strip: the runtime menu bar plus open drop panels.
pub struct MenuBarPreview {
    base: Base,
    /// The message-free shape of the painted menu. Item messages are never dispatched by
    /// the preview; edits go through [`MenuBarPreview::on_event`].
    menu: Menu<()>,
    /// The deepest open panel: a path to a submenu (`[0]` is the first top-level item's
    /// submenu, `[0, 1]` its second item's submenu).
    open: Vec<usize>,
    selection: Option<Vec<usize>>,
    edit: Option<Edit>,
    style: MenuPreviewStyle,
    type_here: Option<String>,
    strings: crate::strings::MenuDesignerStrings,
    /// Show the designer's empty slots (and accept presses on them).
    show_slots: bool,
    /// Show the open drop panels.
    show_panels: bool,
    hover: Option<Vec<usize>>,
    /// The type-erased `Box<dyn Fn(MenuPreviewEvent) -> M>` installed by `on_event`. A
    /// `WidgetImpl<M>` downcasts it to its own message type when an edit is emitted.
    on_event: Option<Box<dyn Any>>,
    layout_cache: Option<Layout>,
}

impl Default for MenuBarPreview {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBarPreview {
    /// An empty Windows-style menu preview.
    pub fn new() -> Self {
        Self {
            base: Base::with_size(300, 220),
            menu: Menu::new(),
            open: Vec::new(),
            selection: None,
            edit: None,
            style: MenuPreviewStyle::Windows,
            type_here: None,
            strings: crate::strings::MenuDesignerStrings::default(),
            show_slots: true,
            show_panels: true,
            hover: None,
            on_event: None,
            layout_cache: None,
        }
    }

    common_widget_methods!();

    fn effective_type_here(&self) -> &str {
        self.type_here
            .as_deref()
            .unwrap_or(self.strings.type_here.as_ref())
    }

    /// The empty-slot drawing style.
    pub fn with_style(mut self, style: MenuPreviewStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets the empty-slot drawing style.
    pub fn set_style(&mut self, style: MenuPreviewStyle) {
        self.style = style;
    }

    /// The empty-slot drawing style.
    pub fn style(&self) -> MenuPreviewStyle {
        self.style
    }

    /// The text in the Windows-style empty slot ("Type Here", localised by the app).
    pub fn type_here(mut self, text: impl Into<String>) -> Self {
        self.type_here = Some(text.into());
        self
    }

    /// Sets the text in the Windows-style empty slot.
    pub fn set_type_here(&mut self, text: impl Into<String>) {
        self.type_here = Some(text.into());
    }

    /// Shows or hides the empty slots. A designed form shows only the real menu bar; the
    /// Menu Designer window shows the slots.
    pub fn set_slots_visible(&mut self, visible: bool) {
        self.show_slots = visible;
    }

    /// Whether the empty slots show.
    pub fn slots_visible(&self) -> bool {
        self.show_slots
    }

    /// Shows or hides the open drop panels.
    pub fn set_panels_visible(&mut self, visible: bool) {
        self.show_panels = visible;
    }

    /// Whether the open drop panels show.
    pub fn panels_visible(&self) -> bool {
        self.show_panels
    }

    /// Whether the preview reserves a bar row: a non-empty menu always does, and an empty
    /// one only while its designer slots are shown (VS.NET's "Type Here" strip).
    pub fn wants_bar(&self) -> bool {
        !self.menu.items().is_empty() || self.show_slots
    }

    /// The editable designer: slots and panels. Off is the display-only bar a designed form
    /// shows (C++Builder) or a bar whose slots stay in the form (VS.NET).
    pub fn set_slots_and_panels(&mut self, slots: bool, panels: bool) {
        self.show_slots = slots;
        self.show_panels = panels;
    }

    /// The message-free menu model the preview paints.
    pub fn menu(&self) -> &Menu<()> {
        &self.menu
    }

    /// Replaces the painted menu, keeping only its captions, shortcuts, states and shape.
    /// Silent, like the other programmatic setters.
    pub fn set_menu<M>(&mut self, menu: Menu<M>) {
        self.menu = preview_menu(&menu);
    }

    /// The open panel path and selected item path.
    pub fn state(&self) -> (&[usize], Option<&[usize]>) {
        (&self.open, self.selection.as_deref())
    }

    /// Sets the open panel and selection without sending a message.
    pub fn set_state(&mut self, open: Vec<usize>, selection: Option<Vec<usize>>) {
        self.open = open;
        self.selection = selection;
    }

    /// The path of open panels.
    pub fn open_path(&self) -> &[usize] {
        &self.open
    }

    /// The path of the selected item.
    pub fn selection(&self) -> Option<&[usize]> {
        self.selection.as_deref()
    }

    /// Opens the panels at `open`, silently.
    pub fn set_open(&mut self, open: Vec<usize>) {
        self.open = open;
    }

    /// Selects the item at `selection`, silently.
    pub fn set_selection(&mut self, selection: Option<Vec<usize>>) {
        self.selection = selection;
    }

    /// Sends every edit as a [`MenuPreviewEvent`].
    pub fn on_event<M: 'static>(
        mut self,
        handler: impl Fn(MenuPreviewEvent) -> M + 'static,
    ) -> Self {
        self.on_event = Some(Box::new(
            Box::new(handler) as Box<dyn Fn(MenuPreviewEvent) -> M>
        ));
        self
    }

    /// Replaces the event handler without consuming the widget.
    pub fn set_on_event<M: 'static>(&mut self, handler: impl Fn(MenuPreviewEvent) -> M + 'static) {
        self.on_event = Some(Box::new(
            Box::new(handler) as Box<dyn Fn(MenuPreviewEvent) -> M>
        ));
    }

    /// The editing text, for tests and the app's status line.
    pub fn editing_text(&self) -> Option<&str> {
        self.edit.as_ref().map(|edit| edit.text.as_str())
    }

    /// Whether `point` (widget coordinates) is over the bar or an open panel, so the preview
    /// should get the press instead of a designed control below it.
    pub fn interactive(
        &self,
        point: Point,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> bool {
        let layout = self.layout_for_event(font, style, metrics);
        layout.bar.contains(point)
            || layout.slots.iter().any(|slot| slot.rect.contains(point))
            || layout.panels.iter().any(|panel| {
                panel.rect.contains(point)
                    || panel.slots.iter().any(|slot| slot.rect.contains(point))
            })
    }

    fn emit<M: 'static>(&self, event: MenuPreviewEvent, cx: &mut EventCx<'_, M>) {
        if let Some(any) = &self.on_event
            && let Some(handler) = any.downcast_ref::<Box<dyn Fn(MenuPreviewEvent) -> M>>()
        {
            cx.emit(handler(event));
        }
    }

    fn line_height(metrics: &ThemeMetrics) -> i32 {
        metrics.menu_height.max(1)
    }

    fn bar_layout(
        &self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> (BarLayout, i32) {
        let line = Self::line_height(metrics);
        // A form with no menu items shows no menu bar and its client area starts at the top;
        // the VS.NET editor's "Type Here" slot is the one exception, controlled by
        // `show_slots`.
        if !self.wants_bar() {
            return (
                BarLayout {
                    width,
                    items: Vec::new(),
                    height: 0,
                },
                0,
            );
        }
        let (items, height) = menu::bar_layout(&self.menu, width, line, font, style, metrics);
        let height = height.max(line + metrics.menu_bar_extra);
        (
            BarLayout {
                width,
                items,
                height,
            },
            height,
        )
    }

    /// The bar/popup layout in widget coordinates.
    fn layout(
        &self,
        width: i32,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Layout {
        let (bar_layout, bar_height) = self.bar_layout(width, font, style, metrics);
        let bar = Rect::new(0, 0, width, bar_height);
        let mut out = Layout {
            bar,
            bar_items: bar_layout.items.clone(),
            slots: Vec::new(),
            panels: Vec::new(),
        };
        let type_width = measure(font, self.effective_type_here(), style).width + 12;
        let item_height = if self.style == MenuPreviewStyle::Windows {
            command_bar::ITEM_HEIGHT
        } else {
            metrics.menu_item_height
        };
        if self.show_slots {
            // The bar's empty slot, after the last top-level item (or at the left when
            // empty).
            let x = out.bar_items.last().map_or(2, |rect| rect.right().max(2));
            let slot = Rect::new(x + 2, 1, type_width.max(64), (bar_height - 2).max(1));
            out.slots.push(Slot {
                rect: slot,
                hit: Hit::New {
                    parent: Vec::new(),
                    index: self.menu.items().len(),
                    inline: self.style == MenuPreviewStyle::Windows,
                },
            });
        }
        if !self.show_panels {
            return out;
        }

        // Each prefix of `open` is a visible panel.
        let mut parent_rect: Option<Rect> = None;
        let empty = Menu::new();
        for depth in 1..=self.open.len() {
            let path = &self.open[..depth];
            let Some(submenu) = submenu_at(&self.menu, path).or_else(|| {
                // A top-level item with no children still shows an empty drop panel.
                let exists = if path.len() == 1 {
                    path[0] < self.menu.items().len()
                } else {
                    item_at(&self.menu, &path[..path.len() - 1]).is_some()
                };
                exists.then_some(&empty)
            }) else {
                break;
            };
            let (item_rects, popup_size) = menu::popup_layout(
                submenu,
                font,
                style,
                metrics,
                self.style == MenuPreviewStyle::Windows,
            );
            let origin = if let Some(parent) = parent_rect {
                Point::new(parent.right(), parent.y)
            } else {
                let bar_item = out.bar_items.get(path[0]).copied().unwrap_or_default();
                Point::new(bar_item.x, bar_height)
            };
            let border = if self.style == MenuPreviewStyle::Windows {
                command_bar::POPUP_BORDER
            } else {
                metrics.menu_popup_border
            };
            let bottom = if self.show_slots { item_height } else { 0 };
            let width = popup_size.width.max(2 * border + 1);
            let rect = Rect::new(origin.x, origin.y, width, popup_size.height + bottom);
            let mut panel = Panel {
                parent: path.to_vec(),
                rect,
                item_rects: item_rects
                    .iter()
                    .map(|rect| rect.translate(origin))
                    .collect(),
                slots: Vec::new(),
            };
            if self.show_slots {
                let bottom_slot = Rect::new(
                    origin.x + border,
                    origin.y + popup_size.height - border,
                    (width - 2 * border).max(1),
                    item_height,
                );
                panel.slots.push(Slot {
                    rect: bottom_slot,
                    hit: Hit::New {
                        parent: path.to_vec(),
                        index: submenu.items().len(),
                        inline: self.style == MenuPreviewStyle::Windows,
                    },
                });
                // VS.NET puts the selected item's submenu slot immediately to the right of
                // the item, outside the panel, as the submenu would open there.
                if self.style == MenuPreviewStyle::Windows
                    && let Some(selection) = &self.selection
                    && selection.len() == path.len() + 1
                    && selection.starts_with(path)
                    && !self.open.starts_with(selection)
                    && let Some(item_rect) = panel.item_rects.get(selection[path.len()])
                {
                    let slot_rect = Rect::new(
                        rect.right() + 2,
                        item_rect.y,
                        type_width.max(64),
                        item_rect.height,
                    );
                    panel.slots.push(Slot {
                        rect: slot_rect,
                        hit: Hit::Submenu(selection.clone()),
                    });
                }
            }
            out.panels.push(panel);
            parent_rect = out.panels.last().map(|panel| panel.rect);
        }
        out
    }

    fn path_has_children(&self, path: &[usize]) -> bool {
        item_at(&self.menu, path).is_some_and(|item| item.submenu().is_some())
    }

    fn select<M: 'static>(&mut self, path: Vec<usize>, cx: &mut EventCx<'_, M>) {
        self.selection = Some(path.clone());
        if path.len() == 1 || self.path_has_children(&path) {
            // Selecting a top-level item drops its panel even before it has children, so
            // the panel's bottom Type Here can create the first one (as VS.NET does). An
            // item with a submenu opens that submenu too.
            self.open = path.clone();
        } else if path.len() > 1 {
            self.open = path[..path.len() - 1].to_vec();
        }
        self.emit(MenuPreviewEvent::Select(Some(path)), cx);
        cx.request_redraw();
    }

    fn begin_edit(&mut self, kind: EditKind, text: String, select_all: bool) {
        self.edit = Some(Edit {
            kind,
            text,
            select_all,
        });
    }

    /// The caption of an item from the last committed model, and its selected state.
    fn caption(&self, path: &[usize]) -> String {
        item_at(&self.menu, path)
            .map(|item| item.caption().to_owned())
            .unwrap_or_default()
    }

    fn commit_edit<M: 'static>(&mut self, cx: &mut EventCx<'_, M>) {
        let Some(edit) = self.edit.take() else {
            return;
        };
        let text = edit.text.clone();
        if text.is_empty() {
            return;
        }
        match edit.kind {
            EditKind::New { parent, index } => {
                self.emit(
                    MenuPreviewEvent::Create {
                        parent: parent.clone(),
                        index,
                        text,
                    },
                    cx,
                );
                self.selection = Some({
                    let mut path = parent;
                    path.push(index);
                    path
                });
            }
            EditKind::Rename { path } => {
                self.emit(
                    MenuPreviewEvent::Rename {
                        path: path.clone(),
                        text,
                    },
                    cx,
                );
            }
        }
        cx.request_redraw();
    }

    fn key_edit<M: 'static>(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if !event.pressed {
            return true;
        }
        match event.key {
            Key::Escape => {
                self.edit = None;
                cx.request_redraw();
                return true;
            }
            Key::Enter => {
                self.commit_edit(cx);
                return true;
            }
            Key::Backspace => {
                if let Some(edit) = &mut self.edit {
                    if edit.select_all {
                        edit.text.clear();
                        edit.select_all = false;
                    } else {
                        edit.text.pop();
                    }
                    cx.request_redraw();
                }
                return true;
            }
            _ => {}
        }
        if let Some(text) = &event.text
            && let Some(edit) = &mut self.edit
        {
            if edit.select_all {
                edit.text.clear();
                edit.select_all = false;
            }
            edit.text.push_str(text);
            cx.request_redraw();
            return true;
        }
        true
    }

    fn navigate<M: 'static>(&mut self, key: Key, cx: &mut EventCx<'_, M>) -> bool {
        let Some(path) = self.selection.clone() else {
            if key == Key::Down || key == Key::Enter {
                if let Some(first) = self.menu.items().first() {
                    let path = vec![0];
                    if !first.is_separator() {
                        self.select(path, cx);
                    }
                }
                return true;
            }
            return false;
        };
        let path = match key {
            Key::Left => {
                if path.len() > 1 {
                    path[..path.len() - 1].to_vec()
                } else if path[0] > 0 {
                    vec![path[0] - 1]
                } else {
                    path
                }
            }
            Key::Right => {
                if path.len() == 1 && self.path_has_children(&path) {
                    path
                } else {
                    let mut next = path.clone();
                    let last = next.len() - 1;
                    next[last] += 1;
                    if item_at(&self.menu, &next).is_some() {
                        next
                    } else {
                        path
                    }
                }
            }
            Key::Up => {
                let mut next = path.clone();
                let last = next.len() - 1;
                if next[last] > 0 {
                    next[last] -= 1;
                    next
                } else {
                    path
                }
            }
            Key::Down => {
                let mut next = path.clone();
                let last = next.len() - 1;
                next[last] += 1;
                if item_at(&self.menu, &next).is_some() {
                    next
                } else if path.len() == 1 && self.path_has_children(&path) {
                    // Enter the submenu.
                    let mut child = path;
                    child.push(0);
                    if item_at(&self.menu, &child).is_some() {
                        child
                    } else {
                        next
                    }
                } else {
                    path
                }
            }
            _ => return false,
        };
        if path != self.selection.clone().unwrap_or_default() {
            self.select(path, cx);
        }
        true
    }

    fn pointer_down<M: 'static>(&mut self, event: &PointerEvent, cx: &mut EventCx<'_, M>) {
        let Some(layout) = self.layout_cache.clone() else {
            return;
        };
        let point = event.position;
        let hit = layout
            .slots
            .iter()
            .chain(layout.panels.iter().flat_map(|panel| panel.slots.iter()))
            .find(|slot| slot.rect.contains(point))
            .map(|slot| slot.hit.clone())
            .or_else(|| {
                layout
                    .bar_items
                    .iter()
                    .position(|rect| rect.contains(point))
                    .map(|index| Hit::Select(vec![index]))
            })
            .or_else(|| {
                layout.panels.iter().find_map(|panel| {
                    panel
                        .item_rects
                        .iter()
                        .position(|rect| rect.contains(point))
                        .filter(|index| {
                            submenu_at(&self.menu, &panel.parent)
                                .and_then(|menu| menu.items().get(*index))
                                .is_some_and(|item| !item.is_separator())
                        })
                        .map(|index| {
                            let mut path = panel.parent.clone();
                            path.push(index);
                            Hit::Select(path)
                        })
                })
            });
        let Some(hit) = hit else { return };
        match hit {
            Hit::Select(path) => {
                let activate = event.clicks >= 2;
                self.select(path.clone(), cx);
                if activate {
                    self.emit(MenuPreviewEvent::Activate(path), cx);
                }
            }
            Hit::New {
                parent,
                index,
                inline,
            } => {
                if inline {
                    self.begin_edit(EditKind::New { parent, index }, String::new(), false);
                    cx.request_redraw();
                } else {
                    self.emit(MenuPreviewEvent::SelectEmpty { parent, index }, cx);
                }
            }
            Hit::Submenu(path) => {
                self.begin_edit(
                    EditKind::New {
                        parent: path,
                        index: 0,
                    },
                    String::new(),
                    false,
                );
                cx.request_redraw();
            }
        }
        cx.request_redraw();
    }

    fn pointer_move<M: 'static>(&mut self, event: &PointerEvent, cx: &mut EventCx<'_, M>) {
        let Some(layout) = self.layout_cache.as_ref() else {
            return;
        };
        let point = event.position;
        let hover = layout
            .bar_items
            .iter()
            .position(|rect| rect.contains(point))
            .map(|index| vec![index])
            .or_else(|| {
                layout.panels.iter().find_map(|panel| {
                    panel
                        .item_rects
                        .iter()
                        .position(|rect| rect.contains(point))
                        .map(|index| {
                            let mut path = panel.parent.clone();
                            path.push(index);
                            path
                        })
                })
            });
        if hover != self.hover {
            self.hover = hover;
            cx.request_redraw();
        }
    }
}

impl MenuBarPreview {
    /// The layout in widget coordinates. Kept as a hidden field through interior mutability
    /// is not possible with `paint(&self)`, so this is recomputed on demand; the caches are
    /// filled by [`WidgetImpl::paint`] before events in the same frame.
    fn layout_for_event(
        &self,
        font: Option<&Font>,
        style: TextStyle,
        metrics: &ThemeMetrics,
    ) -> Layout {
        self.layout(self.base.size().width, font, style, metrics)
    }
}

impl<M: 'static> WidgetImpl<M> for MenuBarPreview {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn localize(&mut self, strings: &crate::strings::Strings, _locale: &crate::strings::Locale) {
        if self.strings != strings.menu_designer {
            self.strings = strings.menu_designer.clone();
        }
    }

    fn accessible(&self) -> Accessible {
        Accessible {
            role: Role::DesignSurface,
            name: "Menu designer".to_owned(),
            value: self.selection.as_ref().map(|path| format!("{path:?}")),
            checked: None,
            description: None,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants(&self) -> Wants {
        Wants {
            arrows: true,
            chars: true,
            ..Wants::default()
        }
    }

    fn cursor(&self, _point: Point) -> crate::widget::Cursor {
        crate::widget::Cursor::Arrow
    }

    fn preferred_size(&self, font: Option<&Font>, style: TextStyle) -> Option<Size> {
        let metrics = ThemeMetrics::default();
        let layout = self.layout(self.base.size().width, font, style, &metrics);
        let bottom = layout
            .panels
            .iter()
            .map(|panel| panel.rect.bottom())
            .max()
            .unwrap_or(layout.bar.bottom());
        Some(Size::new(self.base.size().width, bottom))
    }

    fn paint(&self, cx: &mut PaintCx<'_>) {
        let area = cx.rect;
        let style = cx.menu_style();
        let metrics = *cx.metrics();
        let layout = self.layout(area.width, cx.text.font, style, &metrics);
        let origin = area.origin();
        let bar = layout.bar.translate(origin);
        let editing = self.show_slots || self.show_panels;
        let hot_bar = editing
            .then(|| {
                self.hover
                    .as_ref()
                    .filter(|path| path.len() == 1)
                    .map(|path| path[0])
                    .or_else(|| {
                        self.selection
                            .as_ref()
                            .filter(|path| path.len() == 1)
                            .map(|path| path[0])
                    })
            })
            .flatten();
        let open_bar = editing.then(|| self.open.first().copied()).flatten();
        let show_accel = cx.show_accel;
        cx.show_accel = true;
        menu::paint_bar_state(
            cx,
            &self.menu,
            &BarLayout {
                width: area.width,
                items: layout.bar_items.clone(),
                height: layout.bar.height,
            },
            bar,
            menu::BarState {
                hot: hot_bar,
                open: open_bar,
                selected: None,
                keyboard: true,
            },
        );
        // Empty slots.
        for slot in &layout.slots {
            let rect = slot.rect.translate(origin);
            match self.style {
                MenuPreviewStyle::Windows => self.paint_type_here(cx, rect),
                MenuPreviewStyle::Vcl => {
                    let show = cx.show_focus;
                    cx.show_focus = true;
                    cx.focus_rect(rect);
                    cx.show_focus = show;
                }
            }
        }
        // Open panels, outermost first.
        let empty = Menu::new();
        for panel in &layout.panels {
            let Some(menu) = submenu_at(&self.menu, &panel.parent).or_else(|| {
                let exists = if panel.parent.len() == 1 {
                    panel.parent[0] < self.menu.items().len()
                } else {
                    item_at(&self.menu, &panel.parent[..panel.parent.len() - 1]).is_some()
                };
                exists.then_some(&empty)
            }) else {
                continue;
            };
            let rect = panel.rect.translate(origin);
            let selection = self
                .selection
                .as_ref()
                .filter(|path| {
                    path.len() == panel.parent.len() + 1 && path.starts_with(&panel.parent)
                })
                .map(|path| path[panel.parent.len()]);
            let hover = self
                .hover
                .as_ref()
                .filter(|path| path.len() == panel.parent.len() + 1)
                .map(|path| path[panel.parent.len()]);
            let join = (panel.parent.len() == 1)
                .then(|| layout.bar_items.get(panel.parent[0]))
                .flatten()
                .map(|rect| rect.translate(origin));
            menu::paint_popup_state(
                cx,
                menu,
                rect,
                PopupState {
                    hot: selection.or(hover),
                    selected: None,
                    keyboard: true,
                    join,
                },
                cx.text.font,
                style,
                &|_| None,
            );
            for slot in &panel.slots {
                let slot_rect = slot.rect.translate(origin);
                match self.style {
                    MenuPreviewStyle::Windows => self.paint_type_here(cx, slot_rect),
                    MenuPreviewStyle::Vcl => {
                        let show = cx.show_focus;
                        cx.show_focus = true;
                        cx.focus_rect(slot_rect);
                        cx.show_focus = show;
                    }
                }
            }
        }
        // The in-place editor's box, over the item or empty slot.
        if let Some(edit) = &self.edit
            && let Some(rect) = self.edit_rect(&layout, edit, origin)
        {
            self.paint_edit(cx, rect, edit);
        }
        cx.show_accel = show_accel;
    }

    fn pointer(&mut self, event: PointerEvent, cx: &mut EventCx<'_, M>) {
        let font = cx.font().cloned();
        let style = cx.menu_style();
        let metrics = cx.metrics;
        self.layout_cache =
            Some(self.layout(self.base.size().width, font.as_ref(), style, &metrics));
        if event.kind == PointerKind::Down {
            if self.layout_cache.as_ref().is_some_and(|layout| {
                layout.bar.contains(event.position)
                    || layout
                        .slots
                        .iter()
                        .any(|slot| slot.rect.contains(event.position))
                    || layout.panels.iter().any(|panel| {
                        panel.rect.contains(event.position)
                            || panel
                                .slots
                                .iter()
                                .any(|slot| slot.rect.contains(event.position))
                    })
            }) {
                self.pointer_down(&event, cx);
            }
        } else if event.kind == PointerKind::Move {
            self.pointer_move(&event, cx);
        } else if event.kind == PointerKind::Leave {
            self.hover = None;
            cx.request_redraw();
        }
    }

    fn key(&mut self, event: &KeyEvent, cx: &mut EventCx<'_, M>) -> bool {
        if self.edit.is_some() {
            return self.key_edit(event, cx);
        }
        if !event.pressed {
            return false;
        }
        let Some(path) = self.selection.clone() else {
            if let Some(text) = &event.text {
                // Typing on an empty selection starts the first item.
                self.begin_edit(
                    EditKind::New {
                        parent: Vec::new(),
                        index: 0,
                    },
                    text.clone(),
                    false,
                );
                return true;
            }
            return self.navigate(event.key, cx);
        };
        match event.key {
            Key::Delete => {
                self.emit(MenuPreviewEvent::Delete(path), cx);
                true
            }
            Key::Insert => {
                self.emit(MenuPreviewEvent::Insert(path.clone()), cx);
                true
            }
            Key::F(2) => {
                let text = self.caption(&path);
                self.begin_edit(EditKind::Rename { path }, text, true);
                cx.request_redraw();
                true
            }
            Key::Enter => {
                if self.path_has_children(&path) {
                    self.open = path.clone();
                    self.emit(MenuPreviewEvent::Activate(path), cx);
                    cx.request_redraw();
                }
                true
            }
            Key::Left | Key::Right | Key::Up | Key::Down => self.navigate(event.key, cx),
            _ => {
                if let Some(text) = &event.text {
                    self.begin_edit(EditKind::Rename { path }, text.clone(), false);
                    cx.request_redraw();
                    true
                } else {
                    false
                }
            }
        }
    }

    fn text(&mut self, text: &str, cx: &mut EventCx<'_, M>) {
        if let Some(edit) = &mut self.edit {
            if edit.select_all {
                edit.text.clear();
                edit.select_all = false;
            }
            edit.text.push_str(text);
            cx.request_redraw();
            return;
        }
        if let Some(path) = self.selection.clone() {
            self.begin_edit(EditKind::Rename { path }, text.to_owned(), false);
        } else {
            self.begin_edit(
                EditKind::New {
                    parent: Vec::new(),
                    index: 0,
                },
                text.to_owned(),
                false,
            );
        }
        cx.request_redraw();
    }

    fn focus(&mut self, focused: bool, _select: bool, cx: &mut EventCx<'_, M>) {
        if !focused {
            self.edit = None;
            self.hover = None;
            cx.request_redraw();
        }
    }
}

impl<M: 'static> Widget<M> for MenuBarPreview {}

impl MenuBarPreview {
    fn edit_rect(&self, layout: &Layout, edit: &Edit, origin: Point) -> Option<Rect> {
        match &edit.kind {
            EditKind::New { parent, index } => layout
                .slots
                .iter()
                .chain(layout.panels.iter().flat_map(|panel| panel.slots.iter()))
                .find(|slot| {
                    matches!(&slot.hit, Hit::New { parent: p, index: i, .. } if p == parent && i == index)
                })
                .map(|slot| slot.rect.translate(origin))
                .or_else(|| {
                    panel_item(layout, parent, *index)
                        .map(|rect| rect.translate(origin))
                }),
            EditKind::Rename { path } => {
                if path.len() == 1 {
                    layout
                        .bar_items
                        .get(path[0])
                        .map(|rect| rect.translate(origin))
                } else {
                    let parent = &path[..path.len() - 1];
                    panel_item(layout, parent, path[path.len() - 1])
                        .map(|rect| rect.translate(origin))
                }
            }
        }
    }

    fn paint_type_here(&self, cx: &mut PaintCx<'_>, rect: Rect) {
        let s = cx.scheme;
        cx.list().fill_rect(rect, s.window);
        cx.frame_rect(rect, s.button_shadow);
        let style = cx.menu_style();
        let (text, _) = parse_mnemonic(self.effective_type_here());
        let width = measure(cx.text.font, &text, style).width;
        let height = measure(cx.text.font, "Wg", style).height;
        let origin = Point::new(
            rect.x + (rect.width - width).max(2) / 2,
            rect.y + (rect.height - height) / 2,
        );
        cx.text(origin, &text, s.gray_text, style, None);
    }

    fn paint_edit(&self, cx: &mut PaintCx<'_>, rect: Rect, edit: &Edit) {
        let s = cx.scheme;
        let style = cx.menu_style();
        cx.list().fill_rect(rect, s.window);
        cx.frame_rect(rect, s.highlight);
        let height = measure(cx.text.font, "Wg", style).height;
        let origin = Point::new(rect.x + 3, rect.y + (rect.height - height) / 2);
        if edit.select_all {
            let width = measure(cx.text.font, &edit.text, style).width;
            cx.list()
                .fill_rect(Rect::new(origin.x, origin.y, width, height), s.highlight);
        }
        cx.text(origin, &edit.text, s.window_text, style, None);
        let width = measure(cx.text.font, &edit.text, style).width;
        cx.list().fill_rect(
            Rect::new(origin.x + width, origin.y, 1, height),
            s.window_text,
        );
    }
}

fn preview_menu<M>(menu: &Menu<M>) -> Menu<()> {
    let mut out = Menu::new();
    for item in &menu.items {
        let mut preview = MenuItem::new(item.caption.clone());
        preview.shortcut = item.shortcut;
        preview.checked = item.checked;
        preview.radio = item.radio;
        preview.enabled = item.enabled;
        preview.default = item.default;
        preview.image = item.image;
        preview.action = match &item.action {
            Action::Submenu(submenu) => Action::Submenu(preview_menu(submenu)),
            Action::Separator => Action::Separator,
            Action::Message(_) | Action::Command(_) | Action::System(_) | Action::None => {
                Action::None
            }
        };
        out.items.push(preview);
    }
    out
}

fn panel_item(layout: &Layout, parent: &[usize], index: usize) -> Option<Rect> {
    layout
        .panels
        .iter()
        .find(|panel| panel.parent == parent)
        .and_then(|panel| panel.item_rects.get(index).copied())
}

fn submenu_at<'a, M>(menu: &'a Menu<M>, path: &[usize]) -> Option<&'a Menu<M>> {
    let mut current = menu;
    for &index in path {
        current = current.items().get(index)?.submenu()?;
    }
    Some(current)
}

fn item_at<'a, M>(menu: &'a Menu<M>, path: &[usize]) -> Option<&'a MenuItem<M>> {
    let (last, parent) = path.split_last()?;
    submenu_at(menu, parent)?.items().get(*last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tiny_font;

    fn file_menu() -> Menu<()> {
        Menu::new().submenu("&File", Menu::new().item(MenuItem::new("E&xit")))
    }

    fn preview() -> MenuBarPreview {
        let mut preview = MenuBarPreview::new().bounds(0, 0, 300, 200);
        preview.set_menu(file_menu());
        preview.set_state(vec![0], Some(vec![0, 0]));
        preview
    }

    #[test]
    fn items_use_the_runtime_left_indent_and_the_submenu_slot_is_outside() {
        let font = tiny_font();
        let style = TextStyle::default();
        let metrics = ThemeMetrics::default();
        let preview = preview();
        let layout = preview.layout(300, Some(&font), style, &metrics);
        let panel = layout.panels.first().expect("File's drop panel");
        assert_eq!(panel.parent, vec![0]);
        // The item starts at the popup frame, not centered in the panel.
        assert_eq!(
            panel.item_rects[0].x,
            panel.rect.x + command_bar::POPUP_BORDER
        );
        // Its text indent is the flat style's icon gutter, left of the panel middle.
        let text_x = panel.item_rects[0].x + command_bar::CHECK_COLUMN;
        assert!(text_x < panel.rect.right());
        let slot = panel
            .slots
            .iter()
            .find(|slot| matches!(slot.hit, Hit::Submenu(_)))
            .expect("the selected item's submenu slot");
        assert!(
            slot.rect.x >= panel.rect.right(),
            "the submenu slot is outside the panel: {slot:?} vs {panel:?}"
        );
        assert_eq!(slot.rect.y, panel.item_rects[0].y, "same row as the item");
    }

    #[test]
    fn display_only_hides_the_designer_slots() {
        let font = tiny_font();
        let style = TextStyle::default();
        let metrics = ThemeMetrics::default();
        let mut preview = preview();
        preview.set_slots_and_panels(false, false);
        let layout = preview.layout(300, Some(&font), style, &metrics);
        assert!(layout.slots.is_empty());
        assert!(layout.panels.is_empty());
        assert_eq!(layout.bar_items.len(), 1);
    }

    #[test]
    fn the_caption_underlines_its_access_key() {
        let (text, underline) = parse_mnemonic("E&xit");
        assert_eq!(text, "Exit");
        assert_eq!(underline, Some(1));
    }
}
